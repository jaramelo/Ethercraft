//! Background discovery and meshing of the non-voxel objects around the player.
use super::scene::{props_mesh, Mesh};
use crate::universe::props::{discover, Prop};
use glam::DVec3;
use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
};

pub struct PropRequest {
    pub terrain: super::terrain_jobs::Snapshot,
    pub terrain_version: u64,
    pub planet: u64,
    pub radius: f64,
    pub center: (i64, i64, i64),
    pub origin: DVec3,
    pub basis: (DVec3, DVec3, DVec3),
    pub harvested: HashSet<u64>,
    pub sprouts: HashSet<u64>,
    pub cover_version: usize,
    /// Year of the world: how far the patches have grown back.
    pub year: f64,
    /// Share of the plants in flower.
    pub bloom: f64,
    /// What living storms left: newcomers, and the share that shines.
    pub sown: std::sync::Arc<[crate::universe::livestorm::Sown]>,
    pub shine: f64,
    /// Land that crops of old laboratories hold.
    pub fields: std::sync::Arc<[crate::universe::feral::Field]>,
    /// A forest held by a parasite, and when its root was cut.
    pub held: Option<(crate::universe::strangler::Region, Option<f64>)>,
    /// Plants of the ship's garden that went back to the ground.
    pub stands: std::sync::Arc<[crate::memorial::Stand]>,
    /// Land that restoration stations look after, and what they planted.
    pub tended: std::sync::Arc<[crate::restoration::Care]>,
    /// Land that a disease crosses.
    pub sick: std::sync::Arc<[crate::universe::succession::Scar]>,
    pub greens: std::sync::Arc<[crate::game::restoration::Green]>,
}

/// Site, planet, frame, cover version and terrain version of a request.
pub type RequestKey = ((i64, i64, i64), u64, DVec3, usize, u64);

/// What grows and rises around one site before anything that changes with
/// time or with the player. Arriving terrain asks for the same site many
/// times, and a step away most of the ground is the same.
#[derive(Default)]
struct Nature {
    site: Option<(u64, u64, (i64, i64, i64))>,
    props: Vec<Prop>,
    springs: Vec<DVec3>,
    ground: crate::universe::ground_cover::Memo,
    seabed: crate::universe::marine::Memo,
}

impl Nature {
    fn visit(&mut self, planet: u64, radius: f64, center: (i64, i64, i64)) {
        let site = Some((planet, radius.to_bits(), center));
        if self.site == site {
            return;
        }
        self.site = site;
        let anchor = anchor(center);
        self.props = discover(planet, radius, center);
        if !crate::universe::formation::is_flesh_world(planet) {
            self.props.extend(crate::universe::ground_cover::discover_with(&mut self.ground, planet, radius, anchor));
        }
        self.props.extend(crate::universe::marine::decor_with(&mut self.seabed, planet, radius, anchor));
        let generator = crate::universe::planet::PlanetGenerator::new(planet);
        self.springs = crate::universe::formations::discover(&generator, radius, anchor)
            .into_iter()
            .filter(|f| f.spring)
            .map(|f| f.center)
            .collect();
        // v8 fumarole chimneys and geysers vent through the same steam
        // emitter as hot springs.
        self.springs.extend(crate::universe::minerals::vents(&generator, radius, anchor));
    }
}

fn anchor(center: (i64, i64, i64)) -> DVec3 {
    (DVec3::new(center.0 as f64, center.1 as f64, center.2 as f64) + DVec3::splat(0.5)) * 10.0
}

pub struct PropResult {
    pub cover_version: usize,
    pub terrain_version: u64,
    pub cover: crate::voxel::vertex::TexturedMesh,
    pub planet: u64,
    pub origin: DVec3,
    pub props: Vec<Prop>,
    pub mesh: Mesh,
    pub springs: Vec<DVec3>,
}

pub struct PropField {
    input: mpsc::SyncSender<PropRequest>,
    output: mpsc::Receiver<PropResult>,
    last: Option<RequestKey>,
    /// A request still waits for the worker.
    queued: Arc<AtomicBool>,
}

impl PropField {
    pub fn new() -> Self {
        let (input, requests) = mpsc::sync_channel::<PropRequest>(1);
        let (done, output) = mpsc::sync_channel(1);
        let queued = Arc::new(AtomicBool::new(false));
        let waiting = queued.clone();
        thread::Builder::new()
            .name("prop-field".into())
            .spawn(move || {
                crate::core::threads::lower_current_priority();
                let mut nature = Nature::default();
                while let Ok(request) = requests.recv() {
                    waiting.store(false, Ordering::Release);
                    nature.visit(request.planet, request.radius, request.center);
                    let mut props = nature.props.clone();
                    let anchor = anchor(request.center);
                    let mut scars = crate::universe::succession::near(request.planet, request.radius, anchor, 150.0);
                    scars.extend(request.sick.iter().filter(|s| s.touches(anchor, 150.0)));
                    crate::universe::succession::grow_back(&mut props, &scars, &request.tended, request.year);
                    props.extend(crate::game::restoration::sward(request.planet, request.radius, &request.greens, anchor, &props));
                    crate::universe::livestorm::sow(&mut props, request.planet, &request.sown);
                    crate::memorial::settle(&mut props, &request.stands);
                    crate::universe::heavens::flower(&mut props, request.planet, request.bloom);
                    crate::universe::feral::overrun(&mut props, &request.fields, &request.tended);
                    crate::universe::petrify::smother(&mut props, request.planet, request.radius, anchor, request.year);
                    crate::universe::strangler::shade(&mut props, request.held, request.year);
                    crate::universe::livestorm::light(&mut props, request.shine);
                    let grid = crate::voxel::cubesphere::Grid::new(request.radius);
                    // Every object, solid rocks included, sits on the real
                    // voxel surface; unsupported ones (floating over a dig or
                    // quantized slope) are dropped until their ground loads.
                    props.retain_mut(|p| anchor_cover(p, grid, &request.terrain));
                    let cover = super::ground_cover::mesh(
                        &props,
                        &request.harvested,
                        &request.sprouts,
                        request.origin,
                        request.basis,
                    );
                    let mesh =
                        props_mesh(&props, &request.harvested, request.origin, request.basis);
                    if done
                        .send(PropResult {
                            cover_version: request.cover_version,
                            terrain_version: request.terrain_version,
                            cover,
                            planet: request.planet,
                            origin: request.origin,
                            props,
                            mesh,
                            springs: nature.springs.clone(),
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .expect("prop worker");
        Self {
            input,
            output,
            last: None,
            queued,
        }
    }

    /// Asks again only when the site, frame or harvested set really changed
    /// and the worker has room: only then is the request put together.
    pub fn request(&mut self, key: RequestKey, build: impl FnOnce() -> PropRequest) {
        if self.last == Some(key) || self.queued.swap(true, Ordering::AcqRel) {
            return;
        }
        if self.input.try_send(build()).is_ok() {
            self.last = Some(key);
        } else {
            self.queued.store(false, Ordering::Release);
        }
    }

    pub fn ready(&self) -> Option<PropResult> {
        self.output.try_recv().ok()
    }
}

pub(crate) fn supported(
    prop: &Prop,
    grid: crate::voxel::cubesphere::Grid,
    chunks: &super::terrain_jobs::Snapshot,
) -> bool {
    let sample = |p: DVec3| {
        let cell = crate::voxel::interaction::Cell::at(grid, p);
        chunks.get(&cell.chunk).map(|chunk| {
            let voxel = chunk.get(
                cell.xyz[0] as usize,
                cell.xyz[1] as usize,
                cell.xyz[2] as usize,
            );
            if voxel.is_solid()
                && p.length()
                    >= cell.center(grid).length() - 0.5 + f64::from(voxel.quarters()) * 0.25
            {
                crate::voxel::block::Voxel::AIR
            } else {
                voxel
            }
        })
    };
    let up = prop.position.normalize();
    use crate::universe::props::PropKind as K;
    let marine = matches!(prop.kind, K::Coral | K::Kelp | K::Seagrass);
    let free = |id| if marine { id == 270 } else { id == 0 };
    sample(prop.position - up * 0.12).is_some_and(|v| v.is_solid() && !matches!(v.id, 130..=132))
        && sample(prop.position + up * 0.10).is_some_and(|v| free(v.id))
        && sample(prop.position + up * f64::from(prop.params.height * prop.scale))
            .is_some_and(|v| free(v.id))
}

/// Resolve the analytic anchor against the actual radial voxel/slab surface.
/// Search only the immediate soil skin: never lift a tuft onto a tree canopy
/// or move it metres down into a player-dug mine.
fn anchor_cover(
    prop: &mut Prop,
    grid: crate::voxel::cubesphere::Grid,
    chunks: &super::terrain_jobs::Snapshot,
) -> bool {
    let original = prop.position;
    let up = original.normalize();
    for step in 0..=12 {
        for sign in [1.0, -1.0] {
            prop.position = original + up * (f64::from(step) * 0.125 * sign);
            if supported(prop, grid, chunks) {
                return true;
            }
        }
    }
    prop.position = original;
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{ground_cover, marine, planet::PlanetGenerator, vegetation};

    /// Grassy land, shallow sea and land of other generators.
    fn sites() -> Vec<(u64, f64, DVec3)> {
        let (mut grassy, mut wet, mut old) = (None, None, None);
        for sector in 0..60 {
            for p in crate::navigation::MothershipNavigationController::new(4242 + sector).planets() {
                if !crate::universe::ecology::biosphere(p.seed) {
                    continue;
                }
                let g = PlanetGenerator::new(p.seed);
                for n in 0..40 {
                    let d = crate::rendering::planet_scanner::direction(0.02 + f64::from(n) * 0.024, 0.45);
                    let core = crate::core::math::Vec3d::new(d.x, d.y, d.z);
                    let here = d * g.surface_radius(core, p.radius_m);
                    if g.liquid_over(core, p.radius_m).is_some() {
                        if wet.is_none() && !marine::decor(p.seed, p.radius_m, here).is_empty() {
                            wet = Some((p.seed, p.radius_m, here));
                        }
                    } else if grassy.is_none()
                        && !vegetation::footprints_near(&g, p.radius_m, here, 60.0).is_empty()
                        && ground_cover::discover(p.seed, p.radius_m, here).len() > 1500
                    {
                        grassy = Some((p.seed, p.radius_m, here));
                        // The same land under the generator of older worlds.
                        let seed = p.seed & 0xffff_ffff_ffff | (0xA370 + 8) << 48;
                        let r = PlanetGenerator::new(seed).surface_radius(core, p.radius_m);
                        old = Some((seed, p.radius_m, d * r));
                    }
                }
                if let (Some(a), Some(b), Some(c)) = (grassy, wet, old) {
                    return vec![a, b, c];
                }
            }
        }
        panic!("no living land and sea found");
    }

    #[test]
    fn what_was_remembered_equals_what_is_found_afresh() {
        let mut nature = Nature::default();
        for (planet, radius, at) in sites() {
            let side = at.normalize().cross(DVec3::Z).normalize();
            // A few steps, a jump and the way back.
            for metres in [0.0, 9.0, 18.0, 23.0, 400.0, 23.0] {
                let center = crate::universe::props::site_key(at + side * metres);
                nature.visit(planet, radius, center);
                let mut fresh = discover(planet, radius, center);
                fresh.extend(ground_cover::discover(planet, radius, anchor(center)));
                fresh.extend(marine::decor(planet, radius, anchor(center)));
                assert!(nature.props == fresh, "{planet:x} at {metres} m: {} against {}", nature.props.len(), fresh.len());
            }
        }
    }

    #[test]
    #[ignore = "speed only"]
    fn nature_speed() {
        for (planet, radius, at) in sites() {
            let side = at.normalize().cross(DVec3::Z).normalize();
            let mut nature = Nature::default();
            let mut line = String::new();
            for metres in [0.0, 10.0, 20.0, 20.0] {
                let t = std::time::Instant::now();
                nature.visit(planet, radius, crate::universe::props::site_key(at + side * metres));
                line += &format!(" {metres} m {:.1} ms,", t.elapsed().as_secs_f64() * 1e3);
            }
            eprintln!("{planet:x}: {} objects;{line}", nature.props.len());
        }
    }

    #[test]
    #[ignore = "generates the real emissive landing neighbourhood"]
    fn cover_anchors_recover_buried_tufts() {
        use crate::voxel::chunk::{ChunkData, ChunkPos};
        let nav = crate::navigation::MothershipNavigationController::new(4242);
        let planet = nav.planets()[0].clone();
        let generator = crate::universe::planet::PlanetGenerator::new(planet.seed);
        let grid = crate::voxel::cubesphere::Grid::new(planet.radius_m);
        let site = DVec3::new(-5939210.842166, -835480.332944, 813200.537905);
        let base = grid.chunk(site);
        let mut terrain = super::super::terrain_jobs::Snapshot::new();
        for dx in -2..=2 {
            for dy in -2..=2 {
                for dz in -1..=1 {
                    let pos = grid.wrap(ChunkPos::new(base.x + dx, base.y + dy, base.z + dz));
                    terrain.insert(
                        pos,
                        std::sync::Arc::new(ChunkData::generate(pos, &generator, planet.radius_m)),
                    );
                }
            }
        }
        let props = crate::universe::ground_cover::discover(planet.seed, planet.radius_m, site);
        let before = props
            .iter()
            .filter(|p| supported(p, grid, &terrain))
            .count();
        let mut after = 0;
        for mut prop in props {
            let original = prop.position;
            if anchor_cover(&mut prop, grid, &terrain) {
                assert!(supported(&prop, grid, &terrain));
                assert!(prop.position.distance(original) <= 1.501);
                after += 1;
            } else {
                assert_eq!(prop.position, original);
            }
        }
        eprintln!("supported before={before}, anchored={after}");
        assert!(after > before, "must recover buried ground cover");
    }
}
