//! Local drainage networks on the cubesphere, never a global XZ heightmap.
//! Sources follow shared downhill grid nodes. Plans have a finite influence
//! radius and a bounded cache; chunk order does not participate in generation.
//! This produces short streams and headwater ponds, not continental rivers.
mod rivers;
pub use rivers::stream_at;
use super::planet::PlanetGenerator;
use crate::{
    core::{
        math::Vec3d,
        seed::{mix64, spatial_seed},
    },
    voxel::cubesphere::Grid,
};
use glam::DVec3;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex, OnceLock},
};

const TILE: f64 = 512.0;
const STEP: f64 = 32.0;
const STEPS: usize = 24;
/// Enough 512 m tiles for the whole 2.5 km far ring plus the streamed
/// chunks at once: at 48 the two evicted each other's plans and rebuilt them
/// forever.
const CACHE_LIMIT: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Node {
    face: usize,
    a: i64,
    b: i64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Segment {
    a: DVec3,
    b: DVec3,
    ha: f64,
    hb: f64,
    /// Half-width at `a` and at `b`.
    width: f64,
    width_b: f64,
}
#[derive(Clone, Copy, Debug)]
struct Pond {
    center: DVec3,
    height: f64,
    radius: f64,
    /// Outline of a v11 lake; older ponds are discs.
    lake: Option<super::water_taxonomy::Lake>,
}
#[derive(Default)]
struct Plan {
    segments: Vec<Segment>,
    ponds: Vec<Pond>,
}
type Key = (u64, u64, [i64; 3]);
#[derive(Default)]
struct Cache {
    plans: HashMap<Key, Arc<Plan>>,
    order: VecDeque<Key>,
}
static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
thread_local! {
    static NO_BUILD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Called by the render thread so a cache miss cannot stall a frame.
pub fn never_build_on_this_thread() {
    NO_BUILD.with(|flag| flag.set(true));
}

/// This thread may see land without its rivers.
pub fn builds_on_this_thread() -> bool {
    !NO_BUILD.with(std::cell::Cell::get)
}

fn core(p: DVec3) -> Vec3d {
    Vec3d::new(p.x, p.y, p.z)
}
fn node_at(grid: Grid, p: DVec3) -> Node {
    let g = grid.locate(p);
    Node {
        face: g.face,
        a: (g.a / STEP).floor() as i64,
        b: (g.b / STEP).floor() as i64,
    }
}
fn at(grid: Grid, node: Node, radius: f64) -> DVec3 {
    grid.world(
        node.face,
        (node.a as f64 + 0.5) * STEP,
        (node.b as f64 + 0.5) * STEP,
        radius,
    )
}
fn height(generator: &PlanetGenerator, grid: Grid, node: Node, radius: f64) -> f64 {
    generator.macro_surface_radius(core(at(grid, node, radius)), radius) - radius
}
fn next(
    generator: &PlanetGenerator,
    grid: Grid,
    node: Node,
    radius: f64,
    h: f64,
) -> Option<(Node, f64)> {
    let mut best = None;
    for da in -1..=1 {
        for db in -1..=1 {
            if da == 0 && db == 0 {
                continue;
            }
            let candidate = node_at(
                grid,
                grid.world(
                    node.face,
                    (node.a as f64 + da as f64 + 0.5) * STEP,
                    (node.b as f64 + db as f64 + 0.5) * STEP,
                    radius,
                ),
            );
            if candidate == node {
                continue;
            }
            let nh = height(generator, grid, candidate, radius);
            // Strict descent makes loops impossible even at cube-face seams.
            if nh < h - 0.05 && best.map_or(true, |(_, old)| nh < old) {
                best = Some((candidate, nh));
            }
        }
    }
    best
}

/// Every stream and pond whose source lies near tile `key`, untrimmed.
fn build_raw(generator: &PlanetGenerator, radius: f64, key: [i64; 3]) -> (Plan, DVec3) {
    let grid = Grid::new(radius);
    let mut plan = Plan::default();
    let mut seen = HashSet::new();
    let ocean = generator.sea().map_or(-1e9, |(_, level)| level);
    let center =
        (DVec3::new(key[0] as f64, key[1] as f64, key[2] as f64) + DVec3::splat(0.5)) * TILE;
    // A path has <=24 edges, each <=sqrt(2)*32 m. A source in a cell
    // farther than three neighboring cells cannot reach this tile.
    for x in -3..=3 {
        for y in -3..=3 {
            for z in -3..=3 {
                let owner = [key[0] + x, key[1] + y, key[2] + z];
                let hash =
                    spatial_seed(generator.seed(), 0x4452_4149, owner[0], owner[1], owner[2]);
                if hash % 100 >= 14 {
                    continue;
                }
                let sample = (DVec3::new(owner[0] as f64, owner[1] as f64, owner[2] as f64)
                    + DVec3::splat(0.5))
                    * TILE;
                if sample.length_squared() < 1.0 {
                    continue;
                }
                let surface = generator.macro_surface_radius(core(sample), radius);
                let home = sample.normalize() * surface;
                if super::ecology::sample(generator.seed(), core(home)).moisture < 0.38 {
                    continue;
                }
                let actual = (home / TILE).floor();
                if [actual.x as i64, actual.y as i64, actual.z as i64] != owner {
                    continue;
                }
                let mut node = node_at(grid, home);
                let mut h = height(generator, grid, node, radius);
                let mut travelled = 0.0;
                if h < ocean + 4.0 {
                    continue;
                }
                let mut ends_in_water = false;
                for _ in 0..STEPS {
                    if h <= ocean {
                        ends_in_water = true;
                        break;
                    }
                    let Some((down, nh)) = next(generator, grid, node, radius, h) else {
                        if seen.insert((node, node)) {
                            plan.ponds.push(Pond {
                                center: at(grid, node, radius),
                                height: h - 0.6,
                                radius: 6.0
                                    + (spatial_seed(
                                        generator.seed(),
                                        0x504f_4e44,
                                        node.a,
                                        node.b,
                                        node.face as i64,
                                    ) % 5) as f64,
                                lake: None,
                            });
                        }
                        ends_in_water = true;
                        break;
                    };
                    travelled += at(grid, node, radius).distance(at(grid, down, radius));
                    // Includes seam remapping: an explicit metric bound makes
                    // neighboring-tile source coverage independent of angle.
                    if travelled > 900.0 {
                        break;
                    }
                    if seen.insert((node, down)) {
                        let salt = spatial_seed(
                            generator.seed(),
                            0x5249_5645,
                            node.a,
                            node.b,
                            node.face as i64,
                        );
                        let (a, b) = (at(grid, node, radius), at(grid, down, radius));
                        let slope = ((h - nh).abs() / a.distance(b).max(1.0)).clamp(0.0, 1.0);
                        let width = (2.1 + (mix64(salt) % 100) as f64 / 100.0)
                            * super::hydrology_v10::meander(
                                generator.seed(),
                                (b - a).normalize_or_zero(),
                                slope,
                            );
                        plan.segments.push(Segment {
                            a,
                            b,
                            ha: h - 0.6,
                            hb: nh - 0.6,
                            width,
                            width_b: width,
                        });
                    }
                    node = down;
                    h = nh;
                }
                // v10: a stream that runs out of steps ends in a closed basin
                // lake instead of stopping in the middle of dry ground.
                if !ends_in_water && super::formation::v10(generator.seed()) && seen.insert((node, node)) {
                    plan.ponds.push(Pond {
                        center: at(grid, node, radius),
                        height: h - 0.6,
                        radius: 9.0 + (spatial_seed(generator.seed(), 0x4241_5349, node.a, node.b, node.face as i64) % 6) as f64,
                        lake: None,
                    });
                }
            }
        }
    }
    (plan, center)
}

fn build(generator: &PlanetGenerator, radius: f64, key: [i64; 3]) -> Plan {
    if super::formation::v11(generator.seed()) {
        return rivers::build(generator, radius, key);
    }
    let (mut plan, center) = build_raw(generator, radius, key);
    // Keep only geometry able to affect this tile, limiting query cost.
    let overlaps = |p: DVec3, margin: f64| (p - center).abs().max_element() < TILE * 0.5 + margin;
    plan.segments.retain(|s| {
        overlaps(
            ((s.a + s.b) * 0.5).normalize() * (radius + (s.ha + s.hb) * 0.5),
            STEP * 1.5,
        )
    });
    plan.ponds
        .retain(|p| overlaps(p.center.normalize() * (radius + p.height), p.radius + 3.0));
    plan
}

fn tile_m(generator: &PlanetGenerator) -> f64 {
    if super::formation::v11(generator.seed()) { rivers::TILE } else { TILE }
}

fn plan(generator: &PlanetGenerator, radius: f64, p: DVec3) -> Arc<Plan> {
    let tile = (p / tile_m(generator)).floor();
    let key = (
        generator.seed(),
        radius.to_bits(),
        [tile.x as i64, tile.y as i64, tile.z as i64],
    );
    let cache = CACHE.get_or_init(|| Mutex::new(Cache::default()));
    if let Some(plan) = cache
        .lock()
        .expect("drainage cache")
        .plans
        .get(&key)
        .cloned()
    {
        return plan;
    }
    // The render thread never pays for a plan: terrain workers build it, and
    // until then a query simply sees the unmodified ground.
    if !builds_on_this_thread() {
        return Arc::new(Plan::default());
    }
    // Never hold the cache mutex while evaluating terrain.
    let result = Arc::new(build(generator, radius, key.2));
    let mut cache = cache.lock().expect("drainage cache");
    if let Some(existing) = cache.plans.get(&key) {
        return existing.clone();
    }
    while cache.plans.len() >= CACHE_LIMIT {
        match cache.order.pop_front() {
            Some(old) => {
                cache.plans.remove(&old);
            }
            // Never spin under the lock if the two ever disagree.
            None => {
                cache.plans.clear();
                break;
            }
        }
    }
    cache.order.push_back(key);
    cache.plans.insert(key, result.clone());
    result
}

#[derive(Clone, Copy, Debug)]
pub struct WaterColumn {
    pub bed: f64,
    pub level: Option<f64>,
    pub bank: bool,
}

pub fn enabled(generator: &PlanetGenerator) -> bool {
    super::formation::hydrology(generator.seed())
        && generator.sea().is_some_and(|(id, _)| id == 270)
}

pub fn column(
    generator: &PlanetGenerator,
    radius: f64,
    direction: Vec3d,
    ground: f64,
) -> WaterColumn {
    let mut result = WaterColumn {
        bed: ground,
        level: None,
        bank: false,
    };
    if !enabled(generator) {
        return result;
    }
    let up = DVec3::new(direction.x, direction.y, direction.z).normalize();
    let p = up * radius;
    let plan = plan(generator, radius, up * ground);
    if super::formation::v11(generator.seed()) {
        let mut water = rivers::column(&plan, generator, radius, up, ground);
        if super::twilight::parched(generator.seed(), up) {
            // The bed stays, dry.
            water.level = None;
        }
        return water;
    }
    let mut apply = |distance: f64, width: f64, level: f64| {
        if distance > width + 2.5 {
            return;
        }
        result.bank = true;
        let ratio = (distance / width).clamp(0.0, 1.0);
        let bed = radius + level - 1.8 * (1.0 - ratio * ratio);
        // A broad, smooth bank blends the cut back into the original land.
        let t = ((distance - width) / 2.5).clamp(0.0, 1.0);
        let candidate = bed + (ground - bed) * t * t * (3.0 - 2.0 * t);
        if candidate < result.bed {
            result.bed = candidate;
        }
        if distance < width && radius + level > result.bed {
            result.level = Some(
                result
                    .level
                    .map_or(radius + level, |old| old.min(radius + level)),
            );
        }
    };
    for segment in &plan.segments {
        let d = segment.b - segment.a;
        let t = ((p - segment.a).dot(d) / d.length_squared()).clamp(0.0, 1.0);
        let q = segment.a + d * t;
        // Tangent distance, with the small sphere sagitta removed.
        let distance = (p - q.normalize() * radius).length();
        apply(
            distance,
            segment.width,
            segment.ha + (segment.hb - segment.ha) * t,
        );
    }
    for pond in &plan.ponds {
        apply((p - pond.center).length(), pond.radius, pond.height);
    }
    result
}

/// Survey of the real water sites of the plan tile around `near`. Builds the
/// plan without caching it, so an atlas sweep never evicts the player's tiles.
pub fn survey(generator: &PlanetGenerator, radius: f64, near: DVec3) -> Vec<DVec3> {
    if !enabled(generator) {
        return Vec::new();
    }
    let tile = (near / tile_m(generator)).floor();
    let plan = build(generator, radius, [tile.x as i64, tile.y as i64, tile.z as i64]);
    plan.ponds
        .iter()
        .map(|p| p.center.normalize() * (radius + p.height))
        .chain(
            plan.segments
                .iter()
                .map(|s| ((s.a + s.b) * 0.5).normalize() * (radius + (s.ha + s.hb) * 0.5)),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stream_geometry_agrees_across_neighboring_plan_tiles() {
        let system = super::super::galaxy::Galaxy::with_version(4242, 6)
            .system_at(super::super::galaxy::GalaxyCell::ORIGIN)
            .unwrap();
        let planet = &system.planets[0];
        let g = PlanetGenerator::new(planet.seed);
        let mut checked = 0;
        for i in 0..64 {
            let y = 1.0 - 2.0 * (i as f64 + 0.5) / 64.0;
            let r = (1.0 - y * y).sqrt();
            let a = i as f64 * 2.399963;
            let d = DVec3::new(r * a.cos(), y, r * a.sin());
            let p = d * g.macro_surface_radius(core(d), planet.radius_m);
            let tile = (p / TILE).floor();
            let key = [tile.x as i64, tile.y as i64, tile.z as i64];
            let first = build(&g, planet.radius_m, key);
            for segment in &first.segments {
                let mid = ((segment.a + segment.b) * 0.5).normalize()
                    * (planet.radius_m + (segment.ha + segment.hb) * 0.5);
                for axis in 0..3 {
                    let border = (key[axis] + 1) as f64 * TILE;
                    if (mid[axis] - border).abs() > 12.0 {
                        continue;
                    }
                    let mut neighbor = key;
                    neighbor[axis] += 1;
                    let second = build(&g, planet.radius_m, neighbor);
                    assert!(
                        second.segments.contains(segment),
                        "stream missing at tile edge"
                    );
                    checked += 1;
                    break;
                }
                if checked > 0 {
                    break;
                }
            }
            if checked > 0 {
                break;
            }
        }
        assert!(
            checked > 0,
            "survey must encounter a stream near a plan edge"
        );
    }
    #[test]
    fn drainage_is_downhill_and_has_no_cycles_on_all_cube_faces() {
        let system = super::super::galaxy::Galaxy::new(4242)
            .system_at(super::super::galaxy::GalaxyCell::ORIGIN)
            .unwrap();
        let planet = &system.planets[0];
        let g = PlanetGenerator::new(planet.seed);
        let grid = Grid::new(planet.radius_m);
        for d in [
            DVec3::X,
            -DVec3::X,
            DVec3::Y,
            -DVec3::Y,
            DVec3::Z,
            -DVec3::Z,
            (DVec3::X + DVec3::Y).normalize(),
        ] {
            let mut n = node_at(grid, d * planet.radius_m);
            let mut h = height(&g, grid, n, planet.radius_m);
            let mut seen = HashSet::new();
            for _ in 0..STEPS {
                assert!(seen.insert(n));
                if let Some((down, nh)) = next(&g, grid, n, planet.radius_m, h) {
                    assert!(nh < h);
                    n = down;
                    h = nh;
                } else {
                    break;
                }
            }
        }
    }
    #[test]
    fn v10_streams_always_end_in_sea_lake_or_basin() {
        let planet = (0..400u64)
            .flat_map(|i| super::super::star_system::StarSystem::generate_version(mix64(i ^ 0x7e), super::super::formation::V10, false).planets)
            .find(|p| p.landable() && PlanetGenerator::new(p.seed).sea().is_some() && enabled(&PlanetGenerator::new(p.seed)))
            .expect("no wet v10 world");
        let g = PlanetGenerator::new(planet.seed);
        let radius = planet.radius_m;
        let ocean = g.sea().map_or(-1e9, |(_, level)| level);
        let (mut checked, mut tiles) = (0, 0);
        for k in 0..6000 {
            // Fibonacci sphere: even coverage of the whole planet.
            let y = 1.0 - 2.0 * (k as f64 + 0.5) / 6000.0;
            let phi = k as f64 * 2.399_963;
            let d = DVec3::new((1.0 - y * y).sqrt() * phi.cos(), y, (1.0 - y * y).sqrt() * phi.sin());
            let tile = (d * g.surface_radius(core(d), radius) / TILE).floor();
            let key = [tile.x as i64, tile.y as i64, tile.z as i64];
            let (plan, _) = build_raw(&g, radius, key);
            if plan.segments.is_empty() {
                continue;
            }
            tiles += 1;
            for s in &plan.segments {
                let end = s.b;
                if s.hb + 0.6 <= ocean {
                    continue;
                }
                let flows_on = plan.segments.iter().any(|o| o.a.distance(s.b) < 0.5);
                let pooled = plan.ponds.iter().any(|p| p.center.distance(s.b) < 0.5);
                assert!(flows_on || pooled, "stream ends in nothing at {end:?}");
                checked += 1;
            }
            if tiles >= 80 {
                break;
            }
        }
        assert!(checked > 20, "only {checked} stream ends checked in {tiles} tiles");
    }

    #[test]
    fn unsupported_worlds_do_not_gain_water() {
        let generator = PlanetGenerator::new(17);
        assert!(!enabled(&generator));
        let c = column(
            &generator,
            5_000_000.0,
            Vec3d::new(1.0, 0.0, 0.0),
            5_000_010.0,
        );
        assert_eq!(c.bed, 5_000_010.0);
        assert!(c.level.is_none());
    }
}
