//! Background discovery and meshing of the non-voxel objects around the player.
use super::scene::{props_mesh, Mesh};
use crate::universe::props::{discover, Prop};
use glam::DVec3;
use std::{collections::HashSet, sync::mpsc, thread};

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
    /// Land that restoration stations look after, and what they planted.
    pub tended: std::sync::Arc<[crate::restoration::Care]>,
    /// Land that a disease crosses.
    pub sick: std::sync::Arc<[crate::universe::succession::Scar]>,
    pub greens: std::sync::Arc<[crate::game::restoration::Green]>,
}

type RequestKey = ((i64, i64, i64), u64, DVec3, usize, u64);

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
}

impl PropField {
    pub fn new() -> Self {
        let (input, requests) = mpsc::sync_channel::<PropRequest>(1);
        let (done, output) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("prop-field".into())
            .spawn(move || {
                crate::core::threads::lower_current_priority();
                while let Ok(mut request) = requests.recv() {
                    while let Ok(newer) = requests.try_recv() {
                        request = newer;
                    }
                    let mut props = discover(request.planet, request.radius, request.center);
                    let anchor = (DVec3::new(
                        request.center.0 as f64,
                        request.center.1 as f64,
                        request.center.2 as f64,
                    ) + DVec3::splat(0.5))
                        * 10.0;
                    if !crate::universe::formation::is_flesh_world(request.planet) {
                        props.extend(crate::universe::ground_cover::discover(
                            request.planet,
                            request.radius,
                            anchor,
                        ));
                    }
                    props.extend(crate::universe::marine::decor(
                        request.planet,
                        request.radius,
                        anchor,
                    ));
                    let mut scars = crate::universe::succession::near(request.planet, request.radius, anchor, 150.0);
                    scars.extend(request.sick.iter().filter(|s| s.touches(anchor, 150.0)));
                    crate::universe::succession::grow_back(&mut props, &scars, &request.tended, request.year);
                    props.extend(crate::game::restoration::sward(request.planet, request.radius, &request.greens, anchor, &props));
                    crate::universe::livestorm::sow(&mut props, request.planet, &request.sown);
                    crate::universe::heavens::flower(&mut props, request.planet, request.bloom);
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
                    let generator = crate::universe::planet::PlanetGenerator::new(request.planet);
                    let center = (DVec3::new(
                        request.center.0 as f64,
                        request.center.1 as f64,
                        request.center.2 as f64,
                    ) + DVec3::splat(0.5))
                        * 10.0;
                    let mut springs: Vec<DVec3> =
                        crate::universe::formations::discover(&generator, request.radius, center)
                            .into_iter()
                            .filter(|f| f.spring)
                            .map(|f| f.center)
                            .collect();
                    // v8 fumarole chimneys and geysers vent through the same
                    // steam emitter as hot springs.
                    springs.extend(crate::universe::minerals::vents(
                        &generator,
                        request.radius,
                        center,
                    ));
                    if done
                        .send(PropResult {
                            cover_version: request.cover_version,
                            terrain_version: request.terrain_version,
                            cover,
                            planet: request.planet,
                            origin: request.origin,
                            props,
                            mesh,
                            springs,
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
        }
    }

    /// Asks again only when the site, frame or harvested set really changed.
    pub fn request(&mut self, request: PropRequest) {
        let key = (
            request.center,
            request.planet,
            request.origin,
            request.cover_version,
            request.terrain_version,
        );
        if self.last != Some(key) && self.input.try_send(request).is_ok() {
            self.last = Some(key);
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
