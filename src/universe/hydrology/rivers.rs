//! v11 rivers: long basins whose channels widen with every source upstream,
//! wander sideways, breach low sills and end in the sea or in a lake with its
//! own outline. Same contract as v10: chunk order never matters, and every
//! source that can reach a tile lies within three tiles of it.
use super::{core, Node, Plan, Pond, Segment, WaterColumn};
use crate::{
    core::seed::spatial_seed,
    universe::{
        planet::PlanetGenerator,
        v10::{frame, smooth},
        water_taxonomy::{self as taxonomy, Lake},
    },
    voxel::cubesphere::Grid,
};
use glam::DVec3;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

pub(super) const TILE: f64 = 1024.0;
const STEP: f64 = 48.0;
const TRAVEL_M: f64 = 2600.0;
/// Tallest sill a river cuts through instead of pooling behind it.
const BREACH_M: f64 = 10.0;
const HALF_WIDTH_MAX: f64 = 14.0;
/// Farthest a channel edge shapes the land: widest bank plus the wander.
const BANK_MAX: f64 = 16.0;
const WANDER_MAX: f64 = 33.0;
/// Banks this close to the water are beach.
const BEACH_M: f64 = 3.0;
const LIP_M: f64 = 0.6;

struct Relief<'a> {
    generator: &'a PlanetGenerator,
    grid: Grid,
    radius: f64,
    heights: HashMap<Node, f64>,
}

impl Relief<'_> {
    fn node(&self, p: DVec3) -> Node {
        let g = self.grid.locate(p);
        Node { face: g.face, a: (g.a / STEP).floor() as i64, b: (g.b / STEP).floor() as i64 }
    }

    fn at(&self, n: Node) -> DVec3 {
        self.grid.world(n.face, (n.a as f64 + 0.5) * STEP, (n.b as f64 + 0.5) * STEP, self.radius)
    }

    fn beside(&self, n: Node, da: i64, db: i64) -> Node {
        self.node(self.at(Node { a: n.a + da, b: n.b + db, ..n }))
    }

    fn height(&mut self, n: Node) -> f64 {
        if let Some(h) = self.heights.get(&n) {
            return *h;
        }
        let h = self.generator.macro_surface_radius(core(self.at(n)), self.radius) - self.radius;
        self.heights.insert(n, h);
        h
    }

    /// Lowest node of the nearest ring that lies below `n`. Heights strictly
    /// fall, so no loop is possible.
    fn next(&mut self, n: Node) -> Option<Node> {
        let h = self.height(n);
        for ring in 1..=3_i64 {
            let mut best: Option<(Node, f64)> = None;
            for da in -ring..=ring {
                for db in -ring..=ring {
                    if da.abs().max(db.abs()) != ring {
                        continue;
                    }
                    let to = self.beside(n, da, db);
                    let nh = self.height(to);
                    if to == n || nh >= h - 0.05 || best.is_some_and(|(_, old)| nh >= old) {
                        continue;
                    }
                    let sill = (1..ring).any(|k| {
                        let part = |d: i64| (d as f64 * k as f64 / ring as f64).round() as i64;
                        let between = self.beside(n, part(da), part(db));
                        self.height(between) > h + BREACH_M
                    });
                    if !sill {
                        best = Some((to, nh));
                    }
                }
            }
            if best.is_some() {
                return best.map(|(to, _)| to);
            }
        }
        None
    }
}

/// The way down from one source: every node with its height and the metres
/// travelled to it.
#[derive(Default)]
struct Course {
    steps: Vec<Step>,
    end: Option<End>,
}
#[derive(Clone, Copy)]
struct Step {
    node: Node,
    p: DVec3,
    h: f64,
    travelled: f64,
}
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// No way out: a lake.
    Basin,
    /// Longest reach spent.
    Spent,
}

/// Neighbouring tiles share nearly all their sources, so courses are kept
/// apart from the tiles they feed.
fn course(generator: &PlanetGenerator, radius: f64, owner: [i64; 3]) -> Arc<Course> {
    type Key = (u64, u64, [i64; 3]);
    static COURSES: OnceLock<Mutex<HashMap<Key, Arc<Course>>>> = OnceLock::new();
    let key = (generator.seed(), radius.to_bits(), owner);
    let courses = COURSES.get_or_init(Default::default);
    if let Some(known) = courses.lock().ok().and_then(|c| c.get(&key).cloned()) {
        return known;
    }
    let found = Arc::new(trace(generator, radius, owner));
    if let Ok(mut c) = courses.lock() {
        if c.len() >= 16_384 {
            c.clear();
        }
        c.insert(key, found.clone());
    }
    found
}

fn trace(generator: &PlanetGenerator, radius: f64, owner: [i64; 3]) -> Course {
    let seed = generator.seed();
    let ocean = generator.sea().map_or(-1e9, |(_, level)| level);
    let mut course = Course::default();
    let cell = DVec3::from(owner.map(|c| c as f64));
    let sample = (cell + DVec3::splat(0.5)) * TILE;
    let home = sample.normalize() * generator.macro_surface_radius(core(sample), radius);
    if (home / TILE).floor() != cell || crate::universe::ecology::sample(seed, core(home)).moisture < 0.38 {
        return course;
    }
    let mut relief = Relief { generator, grid: Grid::new(radius), radius, heights: HashMap::new() };
    let mut node = relief.node(home);
    if relief.height(node) < ocean + 4.0 {
        return course;
    }
    let mut travelled = 0.0;
    loop {
        let (p, h) = (relief.at(node), relief.height(node));
        course.steps.push(Step { node, p, h, travelled });
        if h <= ocean {
            return course;
        }
        let Some(down) = relief.next(node) else {
            course.end = Some(End::Basin);
            return course;
        };
        travelled += p.distance(relief.at(down));
        if travelled > TRAVEL_M {
            course.end = Some(End::Spent);
            return course;
        }
        node = down;
    }
}

/// Every river and lake fed by a source near tile `key`, untrimmed.
pub(super) fn raw(generator: &PlanetGenerator, radius: f64, key: [i64; 3]) -> Plan {
    let seed = generator.seed();
    // Integer flow: the sum must not depend on the order sources are visited.
    let mut flow: HashMap<Node, u64> = HashMap::new();
    let mut edges: Vec<(Step, Step)> = Vec::new();
    let mut seen = HashSet::new();
    let mut ends: Vec<(Step, End)> = Vec::new();
    for x in -3..=3 {
        for y in -3..=3 {
            for z in -3..=3 {
                let owner = [key[0] + x, key[1] + y, key[2] + z];
                let centre = (DVec3::from(owner.map(|c| c as f64)) + DVec3::splat(0.5)) * TILE;
                // The shell crosses few of these cells: skip the rest untraced.
                if (centre.length() - radius).abs() > TILE * 2.0 || spatial_seed(seed, 0x4452_4149, owner[0], owner[1], owner[2]) % 100 >= 75 {
                    continue;
                }
                let course = course(generator, radius, owner);
                for step in &course.steps {
                    *flow.entry(step.node).or_default() += 500 + (step.travelled * 4.0) as u64;
                }
                for pair in course.steps.windows(2) {
                    if seen.insert(pair[0].node) {
                        edges.push((pair[0], pair[1]));
                    }
                }
                ends.extend(course.end.and_then(|end| Some((*course.steps.last()?, end))));
            }
        }
    }
    let mut plan = Plan::default();
    for (from, to) in edges {
        let width = |s: Step| {
            (taxonomy::river(seed, s.p).breadth * 2.6 * (flow[&s.node] as f64 / 1000.0).sqrt()).clamp(1.8, HALF_WIDTH_MAX)
        };
        plan.segments.push(Segment { a: from.p, b: to.p, ha: from.h - 0.6, hb: to.h - 0.6, width: width(from), width_b: width(to) });
    }
    for (Step { node, p, h, .. }, end) in ends {
        // Where another river carries on, this one simply joined it.
        if !seen.insert(node) {
            continue;
        }
        let mut lake = Lake::new(spatial_seed(seed, 0x504f_4e44, node.a, node.b, node.face as i64));
        if end == End::Spent {
            lake.radius = lake.radius.min(16.0);
        }
        plan.ponds.push(Pond { center: p, height: h - 0.6, radius: lake.radius * Lake::MAX_LOBE, lake: Some(lake) });
    }
    plan
}

pub(super) fn build(generator: &PlanetGenerator, radius: f64, key: [i64; 3]) -> Plan {
    let mut plan = raw(generator, radius, key);
    let center = (DVec3::from(key.map(|c| c as f64)) + DVec3::splat(0.5)) * TILE;
    let overlaps = |p: DVec3, margin: f64| (p - center).abs().max_element() < TILE * 0.5 + margin;
    let reach = BANK_MAX + WANDER_MAX;
    plan.segments.retain(|s| {
        overlaps(
            ((s.a + s.b) * 0.5).normalize() * (radius + (s.ha + s.hb) * 0.5),
            (s.a.distance(s.b) + (s.ha - s.hb).abs()) * 0.5 + HALF_WIDTH_MAX + reach,
        )
    });
    plan.ponds.retain(|p| overlaps(p.center.normalize() * (radius + p.height), p.radius + reach));
    plan
}

/// The water body nearest to a point.
struct Reach {
    /// Metres to the shore, negative inside.
    edge: f64,
    /// 0 mid-channel, 1 at the shore.
    ratio: f64,
    half_width: f64,
    level: f64,
    depth: f64,
    /// Downhill direction times slope.
    fall: DVec3,
    lake: Option<(Lake, f64)>,
}

fn nearest(plan: &Plan, seed: u64, radius: f64, p: DVec3) -> Option<Reach> {
    // Most land is far from water: find that out before paying for the noise.
    let close = |q: DVec3, reach: f64| p.distance_squared(q) < (reach + BANK_MAX + WANDER_MAX).powi(2);
    let on = |s: &Segment, p: DVec3| {
        let d = s.b - s.a;
        let t = ((p - s.a).dot(d) / d.length_squared()).clamp(0.0, 1.0);
        ((s.a + d * t).normalize() * radius, t)
    };
    if !plan.segments.iter().any(|s| close(on(s, p).0, s.width.max(s.width_b))) && !plan.ponds.iter().any(|l| close(l.center, l.radius)) {
        return None;
    }
    let genes = taxonomy::river(seed, p);
    let p = taxonomy::meander(seed, p, genes.wander);
    let mut best: Option<Reach> = None;
    for s in &plan.segments {
        let (q, t) = on(s, p);
        let distance = p.distance(q);
        let half_width = s.width + (s.width_b - s.width) * t;
        if best.as_ref().is_none_or(|b| distance - half_width < b.edge) {
            best = Some(Reach {
                edge: distance - half_width,
                ratio: distance / half_width,
                half_width,
                level: s.ha + (s.hb - s.ha) * t,
                depth: genes.depth * (1.2 + half_width * 0.17),
                fall: (s.b - s.a).normalize() * ((s.ha - s.hb) / s.a.distance(s.b)),
                lake: None,
            });
        }
    }
    for pond in &plan.ponds {
        let Some(lake) = pond.lake else { continue };
        let from = p - pond.center;
        let distance = from.length();
        if distance > pond.radius + BANK_MAX {
            continue;
        }
        let (east, north) = frame(pond.center.normalize());
        let shore = lake.shore(from.dot(north).atan2(from.dot(east)));
        if best.as_ref().is_none_or(|b| distance - shore < b.edge) {
            best = Some(Reach {
                edge: distance - shore,
                ratio: distance / shore,
                half_width: shore,
                level: pond.height,
                depth: lake.depth(),
                fall: DVec3::ZERO,
                lake: Some((lake, distance)),
            });
        }
    }
    best
}

pub(super) fn column(plan: &Plan, generator: &PlanetGenerator, radius: f64, up: DVec3, ground: f64) -> WaterColumn {
    let dry = WaterColumn { bed: ground, level: None, bank: false };
    let Some(reach) = nearest(plan, generator.seed(), radius, up * radius) else {
        return dry;
    };
    let ocean = radius + generator.sea().map_or(-1e9, |(_, level)| level);
    let level = (radius + reach.level).max(ocean);
    let drowned = ground <= ocean;
    if reach.edge < 0.0 {
        let mut bed = level - reach.depth * (1.0 - reach.ratio * reach.ratio);
        if let Some((lake, distance)) = reach.lake.filter(|(lake, _)| lake.island() > 0.0) {
            bed = bed.max(level + (lake.island() - distance) * 0.35);
        }
        if drowned {
            bed = bed.min(ground);
        }
        return WaterColumn { bed, level: (level > bed).then_some(level), bank: true };
    }
    // Cut or raised until the shore holds the water in, then back to the land.
    let lip = level + LIP_M;
    let bank = (BEACH_M + (ground - lip).abs() * 1.2).min(BANK_MAX);
    if drowned || reach.edge >= bank {
        return dry;
    }
    WaterColumn { bed: lip + (ground - lip) * smooth(0.0, bank, reach.edge), level: None, bank: reach.edge < BEACH_M }
}

#[derive(Clone, Copy, Debug)]
pub struct Stream {
    /// Velocity of the water, m/s.
    pub velocity: DVec3,
    half_width: f64,
    lake: Option<Lake>,
    p: DVec3,
    seed: u64,
}

impl Stream {
    pub fn name(&self) -> String {
        self.lake.map_or_else(|| taxonomy::river_name(self.seed, self.p, self.half_width), |lake| lake.name())
    }
}

/// River or lake holding `p`, if its tile is already planned.
pub fn stream_at(generator: &PlanetGenerator, radius: f64, p: DVec3) -> Option<Stream> {
    let seed = generator.seed();
    if !crate::universe::formation::v11(seed) || !super::enabled(generator) {
        return None;
    }
    if crate::universe::twilight::parched(seed, p) || crate::universe::twilight::ice_sheet(seed, p.normalize() * radius).is_some() {
        return None;
    }
    let reach = nearest(&super::plan(generator, radius, p), seed, radius, p.normalize() * radius)?;
    let under = radius + reach.level - p.length();
    if reach.edge >= 0.0 || !(-1.5..reach.depth + 2.0).contains(&under) {
        return None;
    }
    let slope = reach.fall.length();
    let speed = if slope > 0.0 { (0.5 + slope * 10.0).min(2.6) * (1.0 - reach.ratio * reach.ratio) } else { 0.0 };
    Some(Stream { velocity: reach.fall.normalize_or_zero() * speed, half_width: reach.half_width, lake: reach.lake.map(|(l, _)| l), p, seed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{core::seed::mix64, universe::{formation, planet::Planet, star_system::StarSystem}};

    fn wet_world() -> (Planet, PlanetGenerator) {
        (0..400u64)
            .flat_map(|i| StarSystem::generate_version(mix64(i ^ 0x7e), formation::V11, false).planets)
            .map(|p| { let g = PlanetGenerator::new(p.seed); (p, g) })
            .find(|(p, g)| p.landable() && super::super::enabled(g))
            .expect("no wet v11 world")
    }

    /// Tiles with rivers, spread over the whole planet.
    fn tiles(p: &Planet, g: &PlanetGenerator, want: usize) -> Vec<([i64; 3], Plan)> {
        (0..6000)
            .map(|k| {
                let y = 1.0 - 2.0 * (f64::from(k) + 0.5) / 6000.0;
                let (sin, cos) = (f64::from(k) * 2.399_963).sin_cos();
                let r = (1.0 - y * y).sqrt();
                DVec3::new(r * cos, y, r * sin)
            })
            .map(|d| (d * g.macro_surface_radius(core(d), p.radius_m) / TILE).floor())
            .map(|t| [t.x as i64, t.y as i64, t.z as i64])
            .map(|key| (key, raw(g, p.radius_m, key)))
            .filter(|(key, _)| !build(g, p.radius_m, *key).segments.is_empty())
            .take(want)
            .collect()
    }

    #[test]
    fn finished_columns_never_leave_water_hanging() {
        let (p, g) = wet_world();
        let r = p.radius_m;
        let (mut shores, mut hanging) = (0, Vec::new());
        for (key, _) in tiles(&p, &g, 10) {
            for s in build(&g, r, key).segments.iter().take(4) {
                let mid = (s.a + s.b).normalize();
                let side = mid.cross(s.b - s.a).normalize();
                let look = |m: i32| {
                    let up = (mid * r + side * f64::from(m)).normalize();
                    let c = g.column(core(up), r);
                    (c.ground(), c.water_level().filter(|w| *w > c.ground()))
                };
                for m in -60..60 {
                    let (here, next) = (look(m), look(m + 1));
                    for ((bed, wet), (land, dry)) in [(here, next), (next, here)] {
                        if let (Some(level), None) = (wet, dry) {
                            shores += 1;
                            if land < level - 1.0 {
                                hanging.push(format!("{:.1} m · leito {:.1} · mar {:.1} · trecho {:.1}..{:.1}", level - land, bed - r, g.sea().unwrap().1, s.ha, s.hb));
                            }
                        }
                    }
                }
            }
        }
        assert!(shores > 40 && hanging.len() * 50 < shores, "{} of {shores} shores hang: {:#?}", hanging.len(), &hanging[..hanging.len().min(12)]);
    }

    #[test]
    fn rivers_fall_widen_and_end_in_water() {
        let (p, g) = wet_world();
        let ocean = g.sea().unwrap().1;
        let (mut narrow, mut wide, mut lakes) = (f64::MAX, 0.0_f64, 0);
        for (_, plan) in tiles(&p, &g, 40) {
            lakes += plan.ponds.len();
            for s in &plan.segments {
                assert!(s.hb < s.ha);
                narrow = narrow.min(s.width);
                wide = wide.max(s.width_b);
                let carried = plan.segments.iter().any(|o| o.a.distance(s.b) < 0.5) || plan.ponds.iter().any(|l| l.center.distance(s.b) < 0.5);
                assert!(carried || s.hb + 0.6 <= ocean, "river ends in nothing");
            }
        }
        assert!(narrow < 3.0 && wide > 6.0 && lakes > 5, "{narrow} {wide} {lakes}");
    }

    #[test]
    fn neighbouring_tiles_agree_on_the_water() {
        let (p, g) = wet_world();
        let mut wet = 0;
        for (key, plan) in tiles(&p, &g, 70) {
            for s in &plan.segments {
                let mid = (s.a + s.b).normalize() * (p.radius_m + (s.ha + s.hb) * 0.5);
                for axis in 0..3 {
                    let border = (key[axis] + 1) as f64 * TILE;
                    let inside = (0..3).all(|i| (mid[i] / TILE).floor() as i64 == key[i] || i == axis);
                    if !inside || (mid[axis] - border).abs() > 40.0 {
                        continue;
                    }
                    let mut other = key;
                    other[axis] += 1;
                    let (here, there) = (build(&g, p.radius_m, key), build(&g, p.radius_m, other));
                    let ground = mid.length();
                    let a = column(&here, &g, p.radius_m, mid.normalize(), ground);
                    let b = column(&there, &g, p.radius_m, mid.normalize(), ground);
                    assert!((a.bed - b.bed).abs() < 1e-6 && a.level == b.level, "{a:?} {b:?}");
                    wet += usize::from(a.level.is_some());
                }
            }
        }
        assert!(wet > 3, "only {wet} wet borders");
    }

    #[test]
    fn shores_hold_the_water_and_the_current_runs_downhill() {
        let (p, g) = wet_world();
        let r = p.radius_m;
        let (mut edges, mut flowing) = (0, 0);
        for (key, _) in tiles(&p, &g, 12) {
            let plan = build(&g, r, key);
            for s in plan.segments.iter().take(12) {
                let mid = (s.a + s.b).normalize();
                let side = mid.cross(s.b - s.a).normalize();
                for k in -60..60 {
                    let look = |m: f64| {
                        let up = (mid * r + side * m).normalize();
                        column(&plan, &g, r, up, g.macro_surface_radius(core(up), r))
                    };
                    let (here, next) = (look(f64::from(k) * 0.5), look(f64::from(k + 1) * 0.5));
                    if let (Some(level), None) = (here.level, next.level) {
                        // Other bodies may start right there; land must not be lower.
                        assert!(next.bed > level - 0.5 || next.bed <= r + g.sea().unwrap().1, "water hangs {} m over the shore", level - next.bed);
                        edges += 1;
                    }
                }
                let at = mid * (r + (s.ha + s.hb) * 0.5 - 0.5);
                if let Some(stream) = stream_at(&g, r, at).filter(|w| w.velocity.length() > 0.2) {
                    assert!(stream.velocity.dot(stream.p.normalize()).abs() < 0.2 && !stream.name().is_empty());
                    flowing += 1;
                }
            }
        }
        assert!(edges > 20 && flowing > 5, "{edges} {flowing}");
    }
}
