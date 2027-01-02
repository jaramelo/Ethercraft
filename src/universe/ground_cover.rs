//! Collectible ground cover, anchored to a stable grid on all six faces.
use super::{
    ecology::{self, SubBiome},
    planet::PlanetGenerator,
    props::{self, Prop, PropKind},
};
use crate::{
    core::{
        math::Vec3d,
        seed::{mix64, spatial_seed, unit_float},
    },
    voxel::cubesphere::Grid,
};
use glam::DVec3;
use std::collections::HashMap;
pub const RANGE: f64 = 56.0;
pub const MAX_TUFTS: usize = 7600;
/// Anchor spacing: one candidate per square metre, so fertile ground can
/// carry a closed carpet of tufts instead of isolated plants.
const STEP: f64 = 1.0;

/// What the land itself says about one anchor of the grid. Nothing here
/// depends on where the player stands, so a step only reads the new anchors.
struct Ground {
    surface: f64,
    community: ecology::Community,
    layout: Option<super::landscape::Composition>,
    /// Steepest metre around the anchor, read when a plant first asks.
    slope: Option<f64>,
}

/// The anchors of the last `discover_with`; `None` where nothing may grow.
#[derive(Default)]
pub struct Memo {
    planet: (u64, u64),
    known: HashMap<(usize, i64, i64), Option<Ground>>,
}

pub fn discover(seed: u64, radius: f64, anchor: DVec3) -> Vec<Prop> {
    discover_with(&mut Memo::default(), seed, radius, anchor)
}

/// `discover` for a caller that asks again and again around a moving player.
pub fn discover_with(memo: &mut Memo, seed: u64, radius: f64, anchor: DVec3) -> Vec<Prop> {
    if !super::formation::subbiomes(seed) {
        return Vec::new();
    }
    let life = ecology::biosphere(seed);
    let generator = PlanetGenerator::new(seed);
    let grid = Grid::new(radius);
    let cells = grid.chunks_per_edge() * 32;
    let span = (RANGE / STEP).ceil() as i64 + 2;
    let formations = super::formations::discover(&generator, radius, anchor);
    let canopies = super::vegetation::footprints_near(&generator, radius, anchor, RANGE + 8.0);
    let mut known = std::mem::take(&mut memo.known);
    if std::mem::replace(&mut memo.planet, (seed, radius.to_bits())) != memo.planet {
        known.clear();
    }
    let scenic = super::formation::scenic(seed);
    let mut found = Vec::new();
    for face in grid.patches_near(anchor, RANGE) {
        let Some((a, b)) = grid.project_to_face(face, anchor) else {
            continue;
        };
        if a < -RANGE || b < -RANGE || a > cells as f64 + RANGE || b > cells as f64 + RANGE {
            continue;
        }
        let (ca, cb) = ((a / STEP).floor() as i64, (b / STEP).floor() as i64);
        for i in ca - span..=ca + span {
            for j in cb - span..=cb + span {
                if i < 0
                    || j < 0
                    || i as f64 * STEP >= cells as f64
                    || j as f64 * STEP >= cells as f64
                {
                    continue;
                }
                let hash = spatial_seed(seed, 0x4752_4f55 + face as u64, i, j, 0);
                let u = unit_float(mix64(hash));
                let v = unit_float(mix64(hash ^ 7));
                let d = grid
                    .world(
                        face,
                        ((i as f64 + 0.2 + u * 0.6) * STEP).min(cells as f64 - 0.05),
                        ((j as f64 + 0.2 + v * 0.6) * STEP).min(cells as f64 - 0.05),
                        radius,
                    )
                    .normalize();
                let projected = d * anchor.length();
                if projected.distance_squared(anchor) > RANGE * RANGE {
                    continue;
                }
                let core = Vec3d::new(d.x, d.y, d.z);
                let key = (face, i, j);
                let read = || {
                    let surface = generator.surface_radius(core, radius);
                    let home = d * surface;
                    if grid.owner(home) != face || super::resonance::claims(&generator, radius, home) || super::terragarden::claims(&generator, radius, home) || super::tell::claims(&generator, radius, home) || super::lodestone::claims(&generator, radius, home) || super::hulk::claims(&generator, radius, home) || super::warren::claims(&generator, radius, home) || super::metropolis::claims(&generator, radius, home) {
                        return None;
                    }
                    Some(Ground {
                        surface,
                        community: ecology::community(&generator, radius, home),
                        layout: scenic
                            .then(|| super::landscape::sample(seed, Vec3d::new(home.x, home.y, home.z))),
                        slope: None,
                    })
                };
                let ground = memo.known.entry(key).or_insert_with(|| known.remove(&key).unwrap_or_else(read));
                let Some(ground) = ground else {
                    continue;
                };
                let (surface, c, layout) = (ground.surface, ground.community, ground.layout);
                let home = d * surface;
                if formations
                    .iter()
                    .any(|f| f.center.distance(home) < f.radius * 1.4)
                {
                    continue;
                }
                // Damp forests and jungles carry a closed sward, so they are
                // denser than the global one-in-four skip. The hierarchical
                // variant then thins or thickens it per cell.
                let mut base_skip = if c.kind.is_damp() { 86.0 } else { 90.0 };
                if let Some(l) = layout {
                    base_skip *= 0.78 + l.clearing * 0.35;
                    if l.grove > 0.55 {
                        base_skip *= 0.85;
                    }
                }
                let skip = (base_skip * c.variant.flora_density).clamp(8.0, 97.0) as u64;
                if hash % 100 > skip {
                    continue;
                }
                // Lifeless and bare ground still carries loose stones: never
                // an empty plain.
                let bare = !life
                    || matches!(
                        c.kind,
                        SubBiome::Barren
                            | SubBiome::IcePlateau
                            | SubBiome::SnowCrystals
                            | SubBiome::SulfurCaldera
                            | SubBiome::ScoriaFields
                            | SubBiome::AshDunes
                            | SubBiome::SaltFlat
                            | SubBiome::DuneSea
                    );
                if bare && hash % 10 != 0 {
                    continue;
                }
                // Minimalism: two in five variants are quiet ground with only
                // occasional tufts; one in five is half-dressed. Stable per
                // variant cell, so whole regions read as calm, not speckled.
                // Scenic worlds trade uniform speckle for composed patches.
                let keep = if scenic {
                    if layout.is_some_and(|l| l.flowers > 0.40 || l.grove > 0.55) {
                        1.0
                    } else if layout.is_some_and(|l| l.clearing > 0.70) {
                        0.55
                    } else {
                        0.85
                    }
                } else {
                    match c.variant.slot % 5 {
                        0 | 1 => 0.45,
                        2 => 0.75,
                        _ => 1.0,
                    }
                };
                if !bare && unit_float(mix64(hash ^ 0x4d49_4e49)) > keep {
                    continue;
                }
                let patch = (super::planet::value_noise(
                    seed,
                    0x5455_4654,
                    Vec3d::new(home.x, home.y, home.z),
                    1.0 / 11.0,
                ) + 1.0)
                    * 0.5;
                let mut cover_chance = c.cover * (0.45 + patch * 0.55) * (0.8 + c.moisture * 0.2);
                if let Some(l) = layout {
                    cover_chance *= 0.55 + l.grove * 0.55 + l.flowers * 0.35;
                    cover_chance += l.clearing * 0.20;
                }
                if !bare && unit_float(mix64(hash ^ 0x434f_5645)) > cover_chance.min(1.0) {
                    continue;
                }
                // Fungus rings: a ~7 m noise marks damp, shaded spots, and
                // inside one most anchors become caps, so they grow in
                // clusters of a few units instead of lone mushrooms.
                let shade = (super::planet::value_noise(
                    seed,
                    0x4655_4e47,
                    Vec3d::new(home.x, home.y, home.z),
                    1.0 / 7.0,
                ) + 1.0)
                    * 0.5;
                let damp = c.kind.is_damp();
                let slope = if !scenic {
                    0.0
                } else if let Some(known) = ground.slope {
                    known
                } else {
                    let east = d
                        .cross(if d.z.abs() > 0.95 { DVec3::X } else { DVec3::Z })
                        .normalize();
                    let north = d.cross(east);
                    *ground.slope.insert([east, -east, north, -north]
                        .into_iter()
                        .map(|side| {
                            (generator.surface_radius(
                                Vec3d::new(home.x + side.x, home.y + side.y, home.z + side.z),
                                radius,
                            ) - surface)
                                .abs()
                        })
                        .fold(0.0, f64::max))
                };
                // Exact canopy relation: check whether this ground point sits
                // directly beneath a real tree (and whether that tree is in bloom).
                let mut canopy_shade = 0.0_f64;
                let mut blossom_drip = 0.0_f64;
                for tree in &canopies {
                    let dist = tree.root.distance(home);
                    let reach = tree.radius_m * 1.32;
                    if dist < reach {
                        let closeness = (1.0 - dist / reach).clamp(0.0, 1.0);
                        canopy_shade = canopy_shade.max(closeness);
                        if tree.blossom {
                            blossom_drip = blossom_drip.max(closeness);
                        }
                    }
                }
                let blossom_carpet = blossom_drip > 0.08;
                let flower_patch = layout.is_some_and(|l| l.flowers > 0.40 && l.grove < 0.62)
                    && canopy_shade < 0.45;
                let flower_family = scenic.then(|| {
                    let family = (super::planet::value_noise(
                        seed,
                        0x464c_464d,
                        Vec3d::new(home.x, home.y, home.z),
                        1.0 / 28.0,
                    ) + 1.0)
                        * 0.5;
                    if blossom_carpet || family > 0.52 {
                        5
                    } else {
                        props::WILDFLOWER_CUTOUT
                    }
                });
                let petal_roll = unit_float(mix64(hash ^ 0x5045_5441));
                let (mut kind, mut cutout) = if bare {
                    (PropKind::Boulder, props::LITTER_CUTOUT)
                } else if scenic && slope > 1.35 && hash % 5 < 4 {
                    // Exposed stone on steep ground, a key cue from real biomes.
                    (PropKind::Boulder, props::LITTER_CUTOUT)
                } else if scenic && damp && canopy_shade > 0.38 && shade > 0.68 && hash % 4 != 0 {
                    // Fungi genuinely in the damp shade beneath a real tree crown.
                    (PropKind::Fungus, props::FUNGUS_CUTOUT)
                } else if !scenic && damp && shade > 0.80 && hash % 5 != 0 {
                    (PropKind::Fungus, props::FUNGUS_CUTOUT)
                } else if blossom_carpet && petal_roll < 0.18 + blossom_drip * 0.68 {
                    // Fallen blossom petals deposited right beneath the flowering tree's crown.
                    (
                        PropKind::Flower,
                        if hash % 11 == 0 {
                            5
                        } else {
                            props::PETAL_CUTOUT
                        },
                    )
                } else if scenic && canopy_shade > 0.52 && !blossom_carpet && hash % 9 == 0 {
                    // Root twigs and leaf litter concentrated near tree trunks.
                    (PropKind::Boulder, props::LITTER_CUTOUT)
                } else if hash % 29 == 0 {
                    // Occasional loose stone and twigs on open ground.
                    (PropKind::Boulder, props::LITTER_CUTOUT)
                } else if scenic && flower_patch && hash % 5 < 3 {
                    (PropKind::Flower, flower_family.unwrap_or(5))
                } else {
                    match c.kind {
                        SubBiome::Barren
                        | SubBiome::IcePlateau
                        | SubBiome::SnowCrystals
                        | SubBiome::SulfurCaldera
                        | SubBiome::ScoriaFields
                        | SubBiome::AshDunes
                        | SubBiome::SaltFlat
                        | SubBiome::DuneSea => continue,
                        SubBiome::Reedbed | SubBiome::Riparian | SubBiome::Mangrove
                            if (!scenic || slope < 0.48) && hash % 3 != 0 =>
                        {
                            (PropKind::Reeds, 4)
                        }
                        kind if kind.is_fern() && hash % 3 != 0 => (PropKind::Fern, 3),
                        SubBiome::Woodland | SubBiome::BorealWoodland
                            if c.moisture > 0.45 && patch > 0.55 && hash % 2 == 0 =>
                        {
                            (PropKind::Fern, 3)
                        }
                        // Dense forests and fern groves carry a tall green sward
                        // (never brown-tipped wetland cattails on dry hillsides).
                        SubBiome::DenseForest
                        | SubBiome::FernGrove
                        | SubBiome::Mangrove
                        | SubBiome::BorealWoodland
                            if hash % 2 == 0 =>
                        {
                            (PropKind::Grass, if scenic { 0 } else { 4 })
                        }
                        SubBiome::Meadow | SubBiome::BioluminescentPrairie
                            if hash % if scenic { 7 } else { 13 } == 0 =>
                        {
                            (PropKind::Flower, flower_family.unwrap_or(5))
                        }
                        SubBiome::DryMeadow => (PropKind::Grass, 1),
                        SubBiome::Upland | SubBiome::Permafrost => (PropKind::Grass, 2),
                        _ => {
                            let fallback = if scenic {
                                i32::from(c.variant.slot)
                            } else {
                                hash as i32
                            };
                            let leaf = c.kind.profile().leaf.map_or(fallback, i32::from)
                                + i32::from(c.variant.hue_shift);
                            let idx = leaf.rem_euclid(6) as u8;
                            // Keep cattail cutout `4` strictly in wetlands in scenic worlds.
                            (PropKind::Grass, if scenic && idx == 4 { 0 } else { idx })
                        }
                    }
                };
                let biome = generator.biome_at(Vec3d::new(home.x, home.y, home.z));
                let food = super::food_plants::species(
                    seed,
                    ((hash >> 24) % u64::from(super::food_plants::COUNT)) as u8,
                );
                // Sparse colonies, never an orchard scattered over every
                // forest. Climate and sub-biome select the lineage first.
                let edible = !bare
                    && hash % 11 == 0
                    && food.suits(
                        c.kind,
                        super::food_plants::temperature(seed, radius, home),
                        c.moisture,
                    );
                if edible {
                    kind = PropKind::Shrub;
                    cutout = food.cutout(3);
                }
                let mut params = props::genome(seed, biome, kind);
                params.anchor_depth = 0.0;
                let height = match kind {
                    PropKind::Reeds if scenic => 0.85 + v * 0.45,
                    PropKind::Reeds => 1.25 + v * 0.65,
                    PropKind::Fern => 0.5 + v * 0.25,
                    PropKind::Fungus => 0.15 + v * 0.45,
                    PropKind::Boulder => 0.22 + v * 0.18,
                    PropKind::Flower if cutout == props::PETAL_CUTOUT => 0.12 + v * 0.08,
                    PropKind::Flower if scenic => 0.34 + v * 0.22,
                    PropKind::Grass if cutout == 4 => 0.7 + v * 0.4,
                    PropKind::Grass if scenic && c.kind.is_damp() => 0.48 + v * 0.36,
                    PropKind::Grass => 0.35 + v * 0.35,
                    _ => 0.35 + v * 0.35,
                };
                // Variant tree height also governs how tall the sward grows,
                // so a dense tall-grass cell reads differently from a cropped
                // one inside the same sub-biome.
                let sward_scale = if scenic && kind == PropKind::Reeds {
                    c.variant.tree_height.clamp(0.85, 1.15)
                } else {
                    c.variant.tree_height
                };
                params.height = (height * sward_scale) as f32;
                params.width = if cutout == props::PETAL_CUTOUT {
                    (1.10 + v * 0.35) as f32
                } else if kind == PropKind::Reeds {
                    0.65
                } else {
                    0.8
                };
                if scenic && flower_patch && matches!(cutout, 5 | props::WILDFLOWER_CUTOUT) {
                    params.width = 0.92;
                }
                if edible {
                    params.height = food.height;
                    params.base_hue = food.hue;
                    params.width = if food.form == super::food_plants::Form::Orchard {
                        2.0
                    } else {
                        0.9
                    };
                }
                // v10+: grasses, ferns, reeds and wildflowers are species of
                // their region, with their own colour, stature and posture.
                let species = (super::formation::v10(seed)
                    && !edible
                    && cutout != props::PETAL_CUTOUT
                    && matches!(kind, PropKind::Grass | PropKind::Fern | PropKind::Reeds | PropKind::Flower))
                .then(|| {
                    let id = super::cover_species::at(seed, biome.surface_id(), kind, home, hash);
                    super::cover_species::Species { id, genes: super::cover_species::genes(seed, id, kind) }
                });
                if let Some(s) = species {
                    // Meadows alternate cropped and tall stands every ~45 m.
                    let stand = if kind == PropKind::Grass { 1.0 + super::v10::noise(seed, 0x5354_414e, home, 1.0 / 45.0) * 0.4 } else { 1.0 };
                    params.height = (f64::from(s.genes.height_m) * (0.8 + v * 0.4) * sward_scale * stand).clamp(0.15, 1.9) as f32;
                    params.width = s.genes.width_m;
                }
                // v10: the generated decoration catalog supplies the sprite
                // (1000 botanical + 1000 lithic ornaments, picked by biome).
                let final_cutout: u16 = if let Some(s) = species {
                    super::cover_species::sprite(s.id, kind)
                } else if !edible && super::formation::v10(seed) {
                    let rock = matches!(
                        kind,
                        PropKind::Boulder | PropKind::Spire | PropKind::Crystal
                    );
                    let botanical = matches!(
                        kind,
                        PropKind::Grass
                            | PropKind::Fern
                            | PropKind::Flower
                            | PropKind::Fungus
                            | PropKind::Shrub
                            | PropKind::Reeds
                    );
                    if rock || botanical {
                        super::decor::CUTOUT_BASE
                            + super::decor::pick(seed, rock, biome.surface_id(), home) as u16
                    } else {
                        u16::from(cutout)
                    }
                } else {
                    u16::from(cutout)
                };
                found.push(Prop {
                    id: mix64(hash ^ 0x4355_544f_5554),
                    cutout: final_cutout,
                    species,
                    position: d * ((surface + 0.5).floor() + 0.012),
                    yaw: (u * std::f64::consts::TAU) as f32,
                    scale: 0.85 + v as f32 * 0.3,
                    kind,
                    params,
                    yields: if edible {
                        food.seed_id()
                    } else {
                        kind.yield_item(false)
                    },
                    // Fungus always glows; in scenic worlds, keep the grass base
                    // dark so only mushrooms, blossoms, and chosen tufts emit.
                    emissive: if kind == PropKind::Fungus {
                        1.6
                    } else if scenic {
                        if kind == PropKind::Flower && cutout != props::PETAL_CUTOUT
                            || hash % 14 == 0
                        {
                            c.variant.emissive as f32 * 1.35
                        } else {
                            0.0
                        }
                    } else {
                        c.variant.emissive as f32 * 1.4
                    }
                    .max(species.map_or(0.0, |s| s.genes.glow)),
                });
            }
        }
    }
    found.sort_by(|a, b| {
        a.position
            .distance_squared(anchor)
            .total_cmp(&b.position.distance_squared(anchor))
            .then(a.id.cmp(&b.id))
    });
    found.truncate(MAX_TUFTS);
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn barren_worlds_carry_only_loose_stones() {
        let found = discover(17, 5_000_000.0, DVec3::X * 5_000_000.0);
        if super::super::formation::subbiomes(17) {
            assert!(!found.is_empty(), "bare ground still has stones");
        }
        assert!(found.iter().all(|p| p.kind == PropKind::Boulder), "no plants without life");
    }

    /// Diagnostic: what the emissive woodland cell actually grows around the
    /// landing point, and whether the tufts are near enough to read at night.
    #[test]
    #[ignore]
    fn probe_emissive_tufts() {
        let nav = crate::navigation::MothershipNavigationController::new(4242);
        let planet = nav.planets()[0].clone();
        let generator = PlanetGenerator::new(planet.seed);
        let site = DVec3::new(-5939210.842166, -835480.332944, 813200.537905);
        let up = site.normalize();
        let side = up.cross(DVec3::Z).normalize();
        let land = (site + side * 14.0).normalize();
        let surface = generator.surface_radius(Vec3d::new(land.x, land.y, land.z), planet.radius_m);
        let eye = land * surface;
        let props = discover(planet.seed, planet.radius_m, eye);
        let mut glowing = 0;
        let mut nearest = f64::MAX;
        let mut kinds = std::collections::BTreeMap::new();
        for p in &props {
            *kinds.entry(format!("{:?}", p.kind)).or_insert(0) += 1;
            if p.emissive > 0.0 {
                glowing += 1;
                nearest = nearest.min(p.position.distance(eye));
            }
        }
        eprintln!(
            "props {} · brilhantes {glowing} · mais próximo {nearest:.1} m · {kinds:?}",
            props.len()
        );
        for p in props.iter().filter(|p| p.emissive > 0.0).take(6) {
            eprintln!(
                "  {:?} h={:.2} brilho {:.2} a {:.1} m",
                p.kind,
                p.params.height,
                p.emissive,
                p.position.distance(eye)
            );
        }
    }

    /// Diagnostic: how many discovered tufts survive the terrain-support
    /// filter around the emissive landing point. A buried prop is a prop the
    /// player never sees, which is what a bare-looking slope suggests.
    #[test]
    #[ignore]
    fn probe_tufts_above_the_voxel_surface() {
        use crate::voxel::{
            chunk::{ChunkData, ChunkPos},
            cubesphere::Grid,
            interaction::Cell,
        };
        let nav = crate::navigation::MothershipNavigationController::new(4242);
        let planet = nav.planets()[0].clone();
        let generator = PlanetGenerator::new(planet.seed);
        let site = DVec3::new(-5939210.842166, -835480.332944, 813200.537905);
        let up = site.normalize();
        let side = up.cross(DVec3::Z).normalize();
        let land = (site + side * 14.0).normalize();
        let surface = generator.surface_radius(Vec3d::new(land.x, land.y, land.z), planet.radius_m);
        let eye = land * surface;
        let props = discover(planet.seed, planet.radius_m, eye);
        let grid = Grid::new(planet.radius_m);
        let base = grid.chunk(eye);
        let mut snapshot = std::collections::HashMap::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                let pos = grid.wrap(ChunkPos::new(base.x + dx, base.y + dy, base.z));
                let chunk = ChunkData::generate(pos, &generator, planet.radius_m);
                snapshot.insert(pos, std::sync::Arc::new(chunk));
            }
        }
        let mut alive = 0;
        let mut buried = 0;
        let mut floating = 0;
        let sample = |p: DVec3| {
            let cell = Cell::at(grid, p);
            snapshot.get(&cell.chunk).map(|chunk| {
                chunk.get(
                    cell.xyz[0] as usize,
                    cell.xyz[1] as usize,
                    cell.xyz[2] as usize,
                )
            })
        };
        for p in &props {
            let up = p.position.normalize();
            let supported = sample(p.position - up * 0.12)
                .is_some_and(|v| v.is_solid() && !matches!(v.id, 130..=132))
                && sample(p.position + up * 0.10).is_some_and(|v| v.id == 0)
                && sample(p.position + up * f64::from(p.params.height * p.scale))
                    .is_some_and(|v| v.id == 0);
            if supported {
                alive += 1;
                continue;
            }
            let cell = Cell::at(grid, p.position);
            let Some(chunk) = snapshot.get(&cell.chunk) else {
                continue;
            };
            let here = chunk.get(
                cell.xyz[0] as usize,
                cell.xyz[1] as usize,
                cell.xyz[2] as usize,
            );
            if here.is_solid() {
                buried += 1;
            } else {
                floating += 1;
            }
        }
        eprintln!(
            "props {} · sobrevivem {alive} · enterrados {buried} · soltos {floating}",
            props.len()
        );
    }
}
