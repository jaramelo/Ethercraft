//! Fallen arks (worldgen v21): a seed ship of the Diaspora that came down
//! whole, broke in two and was taken by what it carried. Trees stand in the
//! nave, fungi light the dark hold, and an old heart still feeds all of it.
//! The shape comes from the hash of the site; how far the forest has come, from
//! [`Life`]. `game::hulk` keeps that and is what the player meets.
use super::{
    builders, ecology, formation, landmarks_v9, lodestone, megaslots,
    planet::PlanetGenerator,
    resonance, ruins, ruins_v9, structures_v10, tell, terragarden,
    v10::unit,
    vegetation::{BARK, FOLIAGE, VINE},
    wonders,
};
use crate::{
    core::{
        math::{SameHypot, Vec3d},
        seed::{mix64, spatial_seed},
    },
    rendering::building_blocks::{GLASS_FIRST, HIVE, LAMP_FIRST, LANTERN_CAP, MOSSY_PLATE, PLAQUE, SHIP_HEART},
    simulation::turf::{self, LOAM},
    voxel::{
        block::{Voxel, CHEST},
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::{split, Grid},
        interaction::Cell,
    },
};
use glam::DVec3;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

const DOMAIN: u64 = 0x4152_4b53;
const STEP: i64 = 5200;
const MARGIN: i64 = 110;
const TRIES: u64 = 14;
/// Bow to stern, halved, and radius of the hull.
const HALF: f64 = 58.0;
const WIDE: f64 = 13.0;
const SKIN: f64 = 1.5;
/// Everything of an ark, trees around it included, is this close to its middle.
pub const REACH: f64 = 86.0;
/// How far trees stand from the flank, at most.
const SPREAD: f64 = 17.0;
const LOW: i64 = -14;
const HIGH: i64 = 46;
const BAY: f64 = 14.0;
/// The dark hold is this far under the deck of the nave.
const HOLD: i64 = -7;
const BRIDGE: f64 = 42.0;
const GAP: f64 = 7.0;
/// Growth of a forest that has nowhere left to go.
pub const FULL: f64 = 1.6;
/// From this growth on the forest stands outside too.
pub const OUTSIDE: f64 = 0.8;
const STEEL: u16 = 1124;
const WHITE: u16 = 1036;
const GREY: u16 = 1038;
const RUBBLE: u16 = 1132;
const OLD_COPPER: u16 = 1126;
const LIME: u16 = LAMP_FIRST + 8;

const fn block(id: u16) -> Voxel {
    Voxel { id, orientation: 0, state_data: 0 }
}

/// How the forest of an ark is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Life {
    /// 0 bare metal, 1 a full nave, more goes out of the hull.
    pub grow: f64,
    /// 0 green, 1 every leaf gone.
    pub dry: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Tree {
    hash: u64,
    /// Cells from the middle, and height of its foot.
    at: (i64, i64),
    foot: i64,
    /// Growth at which it sprouts.
    sprouts: f64,
    tall: f64,
    crown: f64,
    /// Stands in the nave, under a hole in the hull.
    inside: bool,
}

impl Tree {
    fn size(&self, grow: f64) -> f64 {
        ((grow - self.sprouts) / 0.45).clamp(0.0, 1.0)
    }

    fn voxel(&self, x: i64, y: i64, h: i64, life: Life) -> Option<Voxel> {
        let (dx, dy, z) = (x - self.at.0, y - self.at.1, h - self.foot);
        let size = self.size(life.grow);
        if size <= 0.0 || z < 0 || dx.abs() > 8 || dy.abs() > 8 {
            return None;
        }
        let tall = 3.0 + (self.tall - 3.0) * size;
        let thick = self.tall > 14.0 && size > 0.6;
        let trunk = if thick { (0..=1).contains(&dx) && (0..=1).contains(&dy) } else { dx == 0 && dy == 0 };
        if trunk && z as f64 <= tall {
            return Some(block(BARK));
        }
        let r = self.crown * (0.4 + 0.6 * size);
        let up = (z as f64 - tall) / 0.75;
        let grain = unit(spatial_seed(self.hash, 0x4c45_4146, dx, dy, z), 1);
        let edge = (dx as f64).same_hypot(dy as f64).same_hypot(up) / r;
        (edge < 0.8 + 0.25 * grain && grain >= life.dry).then_some(block(FOLIAGE))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hulk {
    pub hash: u64,
    pub face: usize,
    pub center: (i64, i64),
    /// Cell height of the old ground.
    pub floor: i64,
    turn: (f64, f64),
    /// Where it broke, and to which side the bow slid.
    split: f64,
    side: f64,
    /// Grass of the place.
    earth: u16,
    trees: Vec<Tree>,
    pub heart: (i64, i64, i64),
    pub log: (i64, i64, i64),
    fittings: Vec<((i64, i64, i64), Voxel)>,
    /// Years since it fell, at year 0 of the world.
    pub fell: u16,
}

/// What an ark puts in a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Set(Voxel),
    /// Only where there is air: what grows out of the hull.
    Growth(Voxel),
    /// Only where the land has a hole.
    Footing(Voxel),
}

const NAMES: [&str; 12] = ["Semeadora", "Boa Terra", "Aurora de Nazca", "Canto de Sabiá", "Mãe-d'Água", "Longa Colheita", "Vento Leste", "Araucária", "Promessa de Ceres", "Nova Várzea", "Estrela da Lavoura", "Jequitibá"];
const FATES: [&str; 4] = [
    "\"O gelo do escudo acabou antes do planeta. Descemos inteiros, e o casco abriu ao tocar o chão.\"",
    "\"Metade dos motores não acordou depois de séculos de viagem. Escolhi o chão mais plano que achei.\"",
    "\"Um grão de poeira a 0,9 c passou pelo casco. A tripulação saiu nas cápsulas; eu fiquei para pousar a carga.\"",
    "\"Ninguém respondeu da superfície. Pousei mesmo assim: as sementes não aguentariam outra viagem.\"",
];

impl Hulk {
    pub fn name(&self) -> &'static str {
        NAMES[(self.hash >> 7) as usize % NAMES.len()]
    }

    pub fn fate(&self) -> &'static str {
        FATES[(self.hash >> 17) as usize % FATES.len()]
    }

    /// The forest as the world began.
    pub fn first(&self) -> Life {
        Life { grow: 0.30 + 0.35 * f64::from(self.fell) / 900.0, dry: 0.0 }
    }

    /// Ground beside the hull, in front of the gap one walks in by.
    pub fn gate(&self) -> (i64, i64, i64) {
        let (x, y, _) = self.spot(self.split + GAP * 0.5 - 0.5, WIDE + 9.0, 0);
        (x, y, 1)
    }

    /// Cells from the middle and over the old ground.
    pub fn local(&self, cell: Cell) -> Option<(i64, i64, i64)> {
        let (face, a) = split(cell.chunk.x);
        let size = CHUNK_SIZE as i64;
        (face == self.face).then(|| {
            (
                a * size + i64::from(cell.xyz[0]) - self.center.0,
                cell.chunk.y * size + i64::from(cell.xyz[1]) - self.center.1,
                cell.chunk.z * size + i64::from(cell.xyz[2]) - self.floor,
            )
        })
    }

    pub fn position(&self, grid: Grid, (x, y, h): (i64, i64, i64)) -> DVec3 {
        grid.world(self.face, (self.center.0 + x) as f64 + 0.5, (self.center.1 + y) as f64 + 0.5, (self.floor + h) as f64 + 0.5)
    }

    pub fn cell(&self, grid: Grid, at: (i64, i64, i64)) -> Cell {
        Cell::at(grid, self.position(grid, at))
    }

    /// Along the ship (bow ahead) and across it. The bow half slid aside.
    fn along(&self, x: i64, y: i64) -> (f64, f64) {
        let (x, y) = (x as f64 + 0.5, y as f64 + 0.5);
        let (u, v) = (x * self.turn.0 + y * self.turn.1, y * self.turn.0 - x * self.turn.1);
        let past = u - self.split;
        (u, if past > GAP * 0.5 { v - self.side * (3.5 + 0.10 * past) } else { v })
    }

    /// The cell at some place of the ship, `y` over the deck of the nave.
    fn spot(&self, u: f64, v: f64, y: i64) -> (i64, i64, i64) {
        let past = u - self.split;
        let v = if past > GAP * 0.5 { v + self.side * (3.5 + 0.10 * past) } else { v };
        let (x, z) = (u * self.turn.0 - v * self.turn.1, u * self.turn.1 + v * self.turn.0);
        (x.floor() as i64, z.floor() as i64, deck(u) + y)
    }

    /// Smooth 0..1 over some cells.
    fn patchy(&self, salt: u64, a: f64, b: f64) -> f64 {
        let (i, j) = (a.floor(), b.floor());
        let ease = |t: f64| t * t * (3.0 - 2.0 * t);
        let (s, t) = (ease(a - i), ease(b - j));
        let at = |x: f64, y: f64| unit(spatial_seed(self.hash, salt, (i + x) as i64, (j + y) as i64, 0), 1);
        let low = at(0.0, 0.0) * (1.0 - s) + at(1.0, 0.0) * s;
        let high = at(0.0, 1.0) * (1.0 - s) + at(1.0, 1.0) * s;
        low * (1.0 - t) + high * t
    }

    /// Is the skin open here? `round` is metres around the hull from its top.
    fn torn(&self, u: f64, round: f64, h: i64) -> bool {
        if h < 2 {
            return false;
        }
        if self.trees.iter().filter(|t| t.inside).any(|t| {
            let (tu, tv) = self.along(t.at.0, t.at.1);
            (u - tu).same_hypot(round - tv) < 5.4
        }) {
            return true;
        }
        let top = round.abs() < WIDE;
        self.patchy(0x484f_4c45, u / 6.0, round / 6.0 + 40.0) > if top { 0.74 } else { 0.86 }
    }

    pub fn part(&self, x: i64, y: i64, h: i64, life: Life) -> Option<Part> {
        if !(LOW..=HIGH).contains(&h) || (x as f64).same_hypot(y as f64) > REACH {
            return None;
        }
        let ship = self.ship(x, y, h, life);
        if let Some(Part::Set(v)) = ship {
            // A tree of the nave takes the room it finds.
            if v == Voxel::AIR {
                if let Some(t) = self.trees.iter().filter(|t| t.inside).find_map(|t| t.voxel(x, y, h, life)) {
                    return Some(Part::Set(t));
                }
            }
            return ship;
        }
        self.trees.iter().find_map(|t| t.voxel(x, y, h, life)).map(Part::Growth).or(ship)
    }

    fn ship(&self, x: i64, y: i64, h: i64, life: Life) -> Option<Part> {
        let (u, v) = self.along(x, y);
        if u.abs() > HALF + 2.0 || v.abs() > WIDE + 3.0 {
            return None;
        }
        let axis = h as f64 + 0.5 - middle(u);
        let d = v.same_hypot(axis);
        // Metres around the hull from its top.
        let round = v.atan2(axis) * WIDE;
        let grain = spatial_seed(self.hash, 0x4752_4149, x, y, h);
        let speck = unit(grain, 1);
        // The two halves end in torn metal.
        let fray = 2.5 * unit(spatial_seed(self.hash, 0x4652_4159, (round / 2.0).floor() as i64, 0, 0), 1);
        let past = u - self.split;
        if past > -fray && past < GAP + fray {
            return None;
        }
        if u < -49.0 {
            return self.engines(u, v, axis, h);
        }
        let r = girth(u);
        let inner = (r - SKIN).min(girth(u + SKIN)).min(if u < -47.5 { -1.0 } else { f64::MAX });
        if d > r {
            let hangs = d <= r + 1.0 && v.abs() > 3.0 && h > 1;
            if hangs {
                // Curtains of vine down the flanks.
                let strand = spatial_seed(self.hash, 0x5649_4e45, (u * 1.2).floor() as i64, i64::from(v > 0.0), 0);
                let drop = (middle(u) + WIDE - h as f64) / (2.0 * WIDE);
                if strand % 3 == 0 && drop < 0.15 + life.grow * (0.3 + unit(strand, 2)) && speck >= life.dry {
                    return Some(Part::Growth(block(VINE)));
                }
            }
            return (d <= r + 2.0 && h < 0).then_some(Part::Footing(block(RUBBLE)));
        }
        if let Some((_, v)) = self.fittings.iter().find(|f| f.0 == (x, y, h)) {
            return Some(Part::Set(*v));
        }
        if d > inner {
            if self.torn(u, round, h) {
                return Some(Part::Set(Voxel::AIR));
            }
            let rib = u.rem_euclid(8.0) < 1.0;
            let window = !rib && h > 2 && (round.abs() - 16.0).abs() < 1.1 && u.rem_euclid(4.0) > 1.3;
            let mossy = self.patchy(0x4d4f_5353, u / 5.0, round / 5.0 + 40.0) < life.grow * 0.62 && h > 0;
            return Some(Part::Set(block(match () {
                () if window => GLASS_FIRST,
                () if mossy => MOSSY_PLATE,
                () if rib => STEEL,
                () => WHITE,
            })));
        }
        Some(Part::Set(self.rooms(u, v, h - deck(u), d, inner, grain, life)))
    }

    /// Inside the skin; `y` counts from the deck of the nave.
    fn rooms(&self, u: f64, v: f64, y: i64, d: f64, inner: f64, grain: u64, life: Life) -> Voxel {
        let speck = unit(grain, 1);
        if y < HOLD {
            return block(RUBBLE);
        }
        let wall = u.rem_euclid(BAY) < 1.0;
        let door = v.abs() < 2.5;
        let bay = (u / BAY).floor() as i64;
        // Stairs down along one side of every other bay.
        let step = u.rem_euclid(BAY) - 4.0;
        let stairs = bay.rem_euclid(2) == 1 && u < BRIDGE && (0.0..6.0).contains(&step) && (4.0..7.0).contains(&(v * self.side));
        // Where the soil of the holds has got to.
        let soil = self.patchy(0x534f_494c, u / 5.0, v / 4.0 + 40.0) < life.grow * 0.95 + if y > 0 { -0.1 } else { 0.0 };
        let fresh = speck >= life.dry;
        if y < 0 {
            if y == HOLD {
                return if soil { Voxel::MYCELIAL_TURF } else { block(GREY) };
            }
            if wall && !(door && y < HOLD + 5) {
                return block(GREY);
            }
            if stairs && y < -(step as i64) {
                return block(STEEL);
            }
            // Caps on the floor and along the walls, never in the way.
            let caps = y == HOLD + 1 && soil && !door && grain >> 20 & 15 == 0 || d > inner - 1.0 && grain >> 24 & 31 == 0 && speck < life.grow;
            return if caps && fresh { block(LANTERN_CAP) } else { Voxel::AIR };
        }
        if y == 0 {
            return match () {
                () if stairs => Voxel::AIR,
                () if soil && !wall && u < BRIDGE => block(if fresh { self.earth } else { LOAM }),
                () => block(STEEL),
            };
        }
        if wall {
            let shut = (u - BRIDGE).abs() < 1.0;
            if if shut { !(door && y < 5) } else { d > inner - 2.5 } {
                return block(GREY);
            }
        }
        if u >= BRIDGE {
            return Voxel::AIR;
        }
        if y == 1 && soil && v.abs() > 2.0 && !stairs && !wall && grain >> 20 & 7 == 0 && fresh {
            return block(FOLIAGE);
        }
        // Vines that hang from the vault.
        let strand = spatial_seed(self.hash, 0x4841_4e47, (u * 1.4).floor() as i64, (v * 1.4).floor() as i64, 0);
        let vault = (inner * inner - v * v).max(0.0).sqrt() + middle(u) - deck(u) as f64 - y as f64;
        if v.abs() > 1.5 && strand % 7 == 0 && (0.0..1.0 + life.grow * 8.0 * unit(strand, 2)).contains(&vault) && y > 2 && fresh {
            return block(VINE);
        }
        Voxel::AIR
    }

    fn engines(&self, u: f64, v: f64, axis: f64, h: i64) -> Option<Part> {
        let bell = [(-5.6, -3.0), (5.6, -3.0), (0.0, 5.4)].iter().any(|(bv, bh)| {
            let wide = 2.6 + (-49.0 - u) * 0.24;
            let r = (v - bv).same_hypot(axis - bh);
            r <= wide && r > wide - 1.1
        });
        (bell && h > -3).then_some(Part::Set(block(OLD_COPPER)))
    }

    /// Middle of the nave in the bow half and the stern half, for the far view.
    fn silhouette(&self, grid: Grid) -> Vec<landmarks_v9::Part> {
        let halves = [(-49.0, self.split, WIDE), (self.split + GAP, 34.0, WIDE), (34.0, 56.0, WIDE * 0.8)];
        halves
            .iter()
            .map(|(a, b, r)| {
                let end = |u: f64| self.position(grid, { let (x, y, _) = self.spot(u, 0.0, 0); (x, y, middle(u) as i64) });
                let (from, to) = (end(*a), end(*b));
                landmarks_v9::Part { base: from, axis: (to - from).normalize(), length: from.distance(to), base_r: *r, top_r: if *a > 30.0 { 1.5 } else { *r }, block: MOSSY_PLATE }
            })
            .collect()
    }
}

/// Height of the axis of the hull: the bow dug itself in.
fn middle(u: f64) -> f64 {
    8.0 - 0.05 * u
}

/// Height of the floor of the nave; each bay is level.
fn deck(u: f64) -> i64 {
    middle(((u / BAY).floor() + 0.5) * BAY).floor() as i64
}

fn girth(u: f64) -> f64 {
    let ahead = ((u - 26.0) / (HALF - 26.0)).clamp(0.0, 1.0);
    WIDE * (1.0 - ahead * ahead).sqrt()
}

pub fn hosts(planet: u64, radius: f64) -> bool {
    formation::v21(planet) && radius > 200_000.0 && !formation::is_flesh_world(planet) && ecology::biosphere(planet)
}

/// The ark in grid cell (face, sx, sy), if any (cached).
fn site(generator: &PlanetGenerator, radius: f64, grid: Grid, face: usize, sx: i64, sy: i64) -> Option<Arc<Hulk>> {
    type Key = (u64, u64, usize, i64, i64);
    static KNOWN: OnceLock<Mutex<HashMap<Key, Option<Arc<Hulk>>>>> = OnceLock::new();
    let hash = spatial_seed(generator.seed(), DOMAIN, face as i64, sx, sy);
    if hash % 100 >= 55 {
        return None;
    }
    let key = (generator.seed(), radius.to_bits(), face, sx, sy);
    let known = KNOWN.get_or_init(Default::default);
    if let Some(hit) = known.lock().ok().and_then(|k| k.get(&key).cloned()) {
        return hit;
    }
    let found = (0..TRIES).find_map(|k| resolve(generator, radius, grid, face, (sx, sy), mix64(hash ^ k << 40))).map(Arc::new);
    if let Ok(mut k) = known.lock() {
        if k.len() >= 1024 {
            k.clear();
        }
        k.insert(key, found.clone());
    }
    found
}

fn resolve(generator: &PlanetGenerator, radius: f64, grid: Grid, face: usize, (sx, sy): (i64, i64), hash: u64) -> Option<Hulk> {
    let edge = grid.chunks_per_edge() * CHUNK_SIZE as i64;
    let span = (STEP - 2 * MARGIN) as u64;
    let a = sx * STEP + MARGIN + ((hash >> 8) % span) as i64;
    let b = sy * STEP + MARGIN + ((hash >> 32) % span) as i64;
    if a < MARGIN || b < MARGIN || a >= edge - MARGIN || b >= edge - MARGIN {
        return None;
    }
    // Whole inside one patch of the grid, and nobody lands on top of it.
    let far = grid.world(face, a as f64, b as f64, radius);
    if grid.owner(far) != face || far.distance(DVec3::X * radius) < 260.0 {
        return None;
    }
    let core = |d: DVec3| Vec3d::new(d.x, d.y, d.z);
    let ground = |x: i64, y: i64| {
        let p = grid.world(face, (a + x) as f64 + 0.5, (b + y) as f64 + 0.5, radius);
        let up = p.normalize();
        let dry = grid.owner(p) == face && generator.liquid_over(core(up), radius).is_none();
        dry.then(|| generator.surface_radius(core(up), radius))
    };
    let middle = ground(0, 0)?;
    if generator.sea().is_some_and(|(_, level)| middle - radius < level + 6.0) {
        return None;
    }
    let angle = unit(hash, 1) * std::f64::consts::TAU;
    let side = if hash >> 5 & 1 == 0 { 1.0 } else { -1.0 };
    let base = grid.world(face, a as f64, b as f64, middle);
    let mut ark = Hulk {
        hash,
        face,
        center: (a, b),
        floor: middle.floor() as i64 - 1,
        turn: (angle.cos(), angle.sin()),
        split: -4.0 + 12.0 * unit(hash, 2),
        side,
        earth: LOAM,
        trees: Vec::new(),
        heart: (0, 0, 0),
        log: (0, 0, 0),
        fittings: Vec::new(),
        fell: 180 + (mix64(hash ^ 9) % 720) as u16,
    };
    for k in -4..=4 {
        for v in [-WIDE, 0.0, WIDE] {
            let (x, y, _) = ark.spot(f64::from(k) * HALF / 4.0, v, 0);
            if (ground(x, y)? - middle).abs() > 4.5 {
                return None;
            }
        }
    }
    if taken(generator, radius, base) {
        return None;
    }
    let up = base.normalize();
    ark.earth = generator.column(core(up), radius).surface_block();
    if !turf::is_grass(ark.earth) && !turf::is_soil(ark.earth) {
        ark.earth = LOAM;
    }
    // Four in the nave, each under its own hole, then those that got out.
    for (k, u) in [-36.0, ark.split - 9.0, ark.split + GAP + 9.0, 34.0].into_iter().enumerate() {
        let h = mix64(hash ^ 0x700 ^ k as u64);
        let (x, y, foot) = ark.spot(u, -ark.side * (1.5 + 2.5 * unit(h, 1)), 1);
        ark.trees.push(Tree { hash: h, at: (x, y), foot, sprouts: 0.12 + 0.28 * unit(h, 2), tall: 13.0 + 7.0 * unit(h, 3), crown: 4.6 + 1.6 * unit(h, 4), inside: true });
    }
    for k in 0..16_u64 {
        let h = mix64(hash ^ 0x800 ^ k);
        let reach = 4.0 + (SPREAD - 4.0) * unit(h, 1);
        let flank = if k % 2 == 0 { 1.0 } else { -1.0 };
        let (x, y, _) = ark.spot(-46.0 + 100.0 * unit(h, 2), flank * (WIDE + reach), 0);
        let Some(land) = ground(x, y) else { continue };
        let crowded = ark.trees.iter().any(|t| ((t.at.0 - x) as f64).same_hypot((t.at.1 - y) as f64) < 7.0);
        if !crowded {
            // Those closer to the ship come first.
            let sprouts = OUTSIDE + 0.55 * (reach - 4.0) / (SPREAD - 4.0);
            ark.trees.push(Tree { hash: h, at: (x, y), foot: land.floor() as i64 - ark.floor, sprouts, tall: 7.0 + 6.0 * unit(h, 3), crown: 3.2 + 1.4 * unit(h, 4), inside: false });
        }
    }
    ark.heart = ark.spot(-42.0, 0.5, HOLD + 1);
    ark.log = ark.spot(48.0, 0.5, 1);
    let chest = |state_data| Voxel { state_data, ..block(CHEST) };
    ark.fittings = vec![(ark.heart, block(SHIP_HEART)), (ark.log, block(PLAQUE)), (ark.spot(48.0, 3.5, 1), chest(ruins::RELIC_CHEST))];
    for (u, v) in [(ark.split - 14.5, 7.5), (ark.split + GAP + 12.5, -7.5)] {
        ark.fittings.push((ark.spot(u, v, HOLD + 1), chest(ruins::LOOT_CHEST)));
    }
    for u in [-30.0, 20.0] {
        ark.fittings.push((ark.spot(u, -ark.side * 7.5, 1), block(HIVE)));
    }
    for (u, v) in [(-44.5, -2.5), (-44.5, 3.5), (-39.5, -2.5), (-39.5, 3.5)] {
        ark.fittings.push((ark.spot(u, v, HOLD + 4), block(LIME)));
        let post = [1, 2, 3].map(|y| (ark.spot(u, v, HOLD + y), block(STEEL)));
        ark.fittings.extend(post);
    }
    Some(ark)
}

/// Something else already stands here.
pub(super) fn taken(generator: &PlanetGenerator, radius: f64, base: DVec3) -> bool {
    let q = base.normalize() * radius;
    megaslots::slot_at(generator, radius, q).is_some_and(|s| matches!(s.kind, megaslots::Use::Tree | megaslots::Use::Nest) && s.center.distance(q) < 560.0)
        || !structures_v10::nearby(generator, radius, base, 180.0).is_empty()
        || !ruins_v9::sites_within(generator, radius, base, 130.0).is_empty()
        || !landmarks_v9::sites_within(generator, radius, base, 120.0).is_empty()
        || !builders::near(generator, radius, base, REACH + builders::REACH + 10.0).is_empty()
        || !resonance::near(generator, radius, base, REACH + resonance::REACH + 10.0).is_empty()
        || !terragarden::near(generator, radius, base, REACH + terragarden::REACH + 10.0).is_empty()
        || !tell::near(generator, radius, base, REACH + tell::REACH + 10.0).is_empty()
        || lodestone::at(generator, radius, base).is_some_and(|l| l.base.distance(base) < 330.0)
        || wonders::nearest_info(generator, radius, base, 1).is_some_and(|w| w.0.distance(base) < 200.0)
        || ruins::nearest(generator, radius, base, 1).is_some_and(|p| p.distance(base) < 170.0)
}

/// Every ark whose middle is within `reach_m` of `from`, nearest first.
pub fn near(generator: &PlanetGenerator, radius: f64, from: DVec3, reach_m: f64) -> Vec<Arc<Hulk>> {
    if from == DVec3::ZERO || !hosts(generator.seed(), radius) {
        return Vec::new();
    }
    let grid = Grid::new(radius);
    let q = grid.locate(from);
    let (ca, cb) = (q.a as i64, q.b as i64);
    let reach = reach_m.ceil() as i64;
    let mut out = Vec::new();
    let far = |t: &Hulk| t.position(grid, (0, 0, 0)).normalize().distance(from.normalize()) * radius;
    for sx in (ca - reach).div_euclid(STEP)..=(ca + reach).div_euclid(STEP) {
        for sy in (cb - reach).div_euclid(STEP)..=(cb + reach).div_euclid(STEP) {
            out.extend(site(generator, radius, grid, q.face, sx, sy).filter(|t| far(t) <= reach_m));
        }
    }
    out.sort_by(|a, b| far(a).total_cmp(&far(b)));
    out
}

/// Ground where nothing grows by itself: the ship, and where its trees go.
pub fn claims(generator: &PlanetGenerator, radius: f64, p: DVec3) -> bool {
    near(generator, radius, p, REACH + 4.0).first().is_some_and(|t| {
        t.local(Cell::at(Grid::new(radius), p)).is_some_and(|(x, y, _)| {
            let (u, v) = t.along(x, y);
            u.abs() < HALF + 5.0 && v.abs() < WIDE + SPREAD
        })
    })
}

/// High chunks of an ark, which the surface shell would skip as sky.
pub fn chunk_has_hull(generator: &PlanetGenerator, radius: f64, chunk_center: DVec3) -> bool {
    near(generator, radius, chunk_center, REACH + 24.0).iter().any(|t| {
        let h = chunk_center.length() - t.floor as f64;
        (LOW as f64 - 16.0..=HIGH as f64 + 16.0).contains(&h)
    })
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if !formation::v21(generator.seed()) {
        return;
    }
    let grid = Grid::new(radius);
    let Some(t) = near(generator, radius, grid.chunk_center(pos), REACH + 24.0).into_iter().find(|t| t.face == split(pos.x).0) else { return };
    let life = t.first();
    t.each(pos, |[x, y, z], (dx, dy, h)| match t.part(dx, dy, h, life) {
        Some(Part::Set(v)) => chunk.set(x, y, z, v),
        Some(Part::Growth(v)) if chunk.get(x, y, z) == Voxel::AIR => chunk.set(x, y, z, v),
        Some(Part::Footing(v)) if !chunk.get(x, y, z).is_solid() => chunk.set(x, y, z, v),
        _ => {}
    });
}

impl Hulk {
    /// Visits every cell of a chunk where the ark may have something.
    pub fn each(&self, pos: ChunkPos, mut visit: impl FnMut([usize; 3], (i64, i64, i64))) {
        let size = CHUNK_SIZE as i64;
        let (face, chunk_a) = split(pos.x);
        let (ox, oy, oz) = (chunk_a * size - self.center.0, pos.y * size - self.center.1, pos.z * size - self.floor);
        if face != self.face || oz > HIGH || oz + size <= LOW {
            return;
        }
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                let (dx, dy) = (ox + x as i64, oy + y as i64);
                let (u, v) = self.along(dx, dy);
                if u.abs() > HALF + 9.0 || v.abs() > WIDE + SPREAD + 9.0 {
                    continue;
                }
                for z in 0..CHUNK_SIZE {
                    visit([x, y, z], (dx, dy, oz + z as i64));
                }
            }
        }
    }
}

pub fn silhouettes(generator: &PlanetGenerator, radius: f64, from: DVec3, reach_m: f64) -> Vec<landmarks_v9::Part> {
    near(generator, radius, from, reach_m).iter().flat_map(|t| t.silhouette(Grid::new(radius))).collect()
}

/// The closest ark to `from`, looked for in ever wider rings.
pub fn closest(generator: &PlanetGenerator, radius: f64, from: DVec3) -> Option<Arc<Hulk>> {
    if !hosts(generator.seed(), radius) {
        return None;
    }
    let up = from.normalize();
    let (east, north) = super::v10::frame(up);
    (0..300).find_map(|i| {
        let (r, turn) = (f64::from(i).sqrt() * 11_000.0, f64::from(i) * 2.399_963);
        let p = (up * radius + (east * turn.cos() + north * turn.sin()) * r).normalize() * radius;
        near(generator, radius, p, 8000.0).into_iter().next()
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::universe::{planet::Planet, star_system::StarSystem};

    pub fn worlds() -> impl Iterator<Item = Planet> {
        (0..400_u64).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4152), formation::V21, true).planets).filter(|p| p.landable() && hosts(p.seed, p.radius_m))
    }

    pub fn arks() -> Vec<(PlanetGenerator, f64, Arc<Hulk>)> {
        worlds().take(12).filter_map(|p| { let g = PlanetGenerator::new(p.seed); let l = closest(&g, p.radius_m, DVec3::X)?; Some((g, p.radius_m, l)) }).collect()
    }

    #[test]
    fn arks_lie_on_living_v21_worlds_and_on_nothing_older() {
        let all = arks();
        println!("ARKS {} of 12 worlds, km {:?}", all.len(), all.iter().map(|(g, r, t)| { let _ = g; (t.position(Grid::new(*r), (0, 0, 0)).distance(DVec3::X * *r) / 100.0).round() / 10.0 }).collect::<Vec<_>>());
        assert!(all.len() > 7);
        for (g, r, t) in &all {
            let base = t.position(Grid::new(*r), (0, 0, 0));
            let old = PlanetGenerator::new(g.seed() & 0x0000_ffff_ffff_ffff | 0xA384 << 48);
            assert!(near(&old, *r, base, 50.0).is_empty(), "v20 keeps its land");
            assert!(claims(g, *r, base));
            assert_eq!(t.trees.iter().filter(|k| k.inside).count(), 4);
            // Nothing sticks out of what is stamped.
            for k in &t.trees {
                let far = ((k.at.0 as f64).abs() + 8.0).same_hypot((k.at.1 as f64).abs() + 8.0);
                assert!(far < REACH + 6.0 && k.foot as f64 + k.tall + k.crown < HIGH as f64, "{far} {k:?}");
            }
        }
    }

    /// Cells of the whole ark, `None` where it says nothing.
    fn cells(t: &Hulk, life: Life) -> HashMap<(i64, i64, i64), Part> {
        let mut out = HashMap::new();
        let n = REACH as i64;
        for x in -n..=n {
            for y in -n..=n {
                for h in LOW..=HIGH {
                    if let Some(p) = t.part(x, y, h, life) {
                        out.insert((x, y, h), p);
                    }
                }
            }
        }
        out
    }

    /// One can walk from the gap to the heart, the log and every chest.
    #[test]
    fn every_room_can_be_walked_to() {
        for (_, _, t) in arks() {
            for life in [t.first(), Life { grow: FULL, dry: 0.0 }] {
                let all = cells(&t, life);
                let solid = |c: (i64, i64, i64)| match all.get(&c) {
                    Some(Part::Set(v) | Part::Growth(v)) => v.is_solid() && v.id != VINE,
                    _ => c.2 <= 0,
                };
                let stands = |c: (i64, i64, i64)| !solid(c) && !solid((c.0, c.1, c.2 + 1)) && solid((c.0, c.1, c.2 - 1));
                // From the ground in the gap.
                let (gx, gy, _) = t.spot(t.split + GAP * 0.5 - 0.5, 0.0, 0);
                let start = (gx, gy, 1);
                assert!(stands(start));
                let mut seen = std::collections::HashSet::from([start]);
                let mut queue = std::collections::VecDeque::from([start]);
                while let Some(c) = queue.pop_front() {
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        for dz in [1, 0, -1, -2, -3] {
                            let n = (c.0 + dx, c.1 + dy, c.2 + dz);
                            // Climbing one needs room over the head; so does falling.
                            let clear = if dz > 0 { !solid((c.0, c.1, c.2 + 2)) } else { (dz..=1).all(|k| !solid((n.0, n.1, c.2 + k))) };
                            if clear && stands(n) && t.along(n.0, n.1).0.abs() < HALF + 6.0 && t.along(n.0, n.1).1.abs() < WIDE - 1.0 && seen.insert(n) {
                                queue.push_back(n);
                            }
                        }
                    }
                }
                let goals: Vec<_> = t.fittings.iter().filter(|f| matches!(f.1.id, SHIP_HEART | PLAQUE | CHEST | HIVE)).collect();
                assert_eq!(goals.len(), 7);
                for (at, v) in goals {
                    assert_eq!(all.get(at), Some(&Part::Set(*v)), "stands in its place");
                    let beside = (-2..=2).any(|x| (-2..=2).any(|y| (-1..=1).any(|z| seen.contains(&(at.0 + x, at.1 + y, at.2 + z)))));
                    if !beside {
                        for y in (-7..=6).rev() {
                            println!("{y:3} {}", (-50..56).map(|u| { let c = t.spot(f64::from(u) + 0.5, 0.5, y); if seen.contains(&c) { 'o' } else if solid(c) { match all.get(&c) { Some(Part::Set(v)) if v.id == FOLIAGE => 'f', Some(Part::Set(v)) if v.id == BARK => 'b', Some(Part::Growth(_)) => 'g', _ => '#' } } else { '.' } }).collect::<String>());
                        }
                        for v in -12..=12 {
                            println!("{v:3} {}", (-50..56).map(|u| { let c = t.spot(f64::from(u) + 0.5, f64::from(v) + 0.5, 1); if seen.contains(&c) { 'o' } else if solid(c) { match all.get(&c) { Some(Part::Set(v)) if v.id == FOLIAGE => 'f', Some(Part::Set(v)) if v.id == BARK => 'b', _ => '#' } } else { '.' } }).collect::<String>());
                        }
                    }
                    assert!(beside, "no way to {} in {:x}, side {}, split {}", v.id, t.hash, t.side, t.split);
                }
            }
        }
    }

    #[test]
    fn the_forest_fills_the_nave_then_leaves_it_and_dries_without_its_heart() {
        for (_, _, t) in arks().into_iter().take(4) {
            let green = |life| {
                let all = cells(&t, life);
                let leaf = |v: &Voxel| matches!(v.id, FOLIAGE | VINE);
                let inside = all.values().filter(|p| matches!(p, Part::Set(v) if leaf(v))).count();
                let out = all.values().filter(|p| matches!(p, Part::Growth(v) if leaf(v))).count();
                let bark = all.values().filter(|p| matches!(p, Part::Set(v) | Part::Growth(v) if v.id == BARK)).count();
                (inside, out, bark)
            };
            let steps = [0.3, 0.6, 1.0, FULL].map(|grow| green(Life { grow, dry: 0.0 }));
            println!("{steps:?}");
            assert!(steps.windows(2).all(|w| w[1].1 > w[0].1 && w[1].2 >= w[0].2));
            assert!(steps[2].0 > steps[0].0 && steps[3].1 > steps[2].1 * 5 / 4);
            let dead = green(Life { grow: 1.0, dry: 1.0 });
            assert!((dead.0, dead.1) == (0, 0) && dead.2 >= steps[2].2, "bare trunks stay");
        }
    }

    #[test]
    fn the_land_holds_the_ark() {
        let (g, radius, t) = arks().swap_remove(0);
        let grid = Grid::new(radius);
        for (at, v) in &t.fittings {
            let c = t.cell(grid, *at);
            assert_eq!(t.local(c), Some(*at));
            assert_eq!(ChunkData::generate(c.chunk, &g, radius).get(c.xyz[0].into(), c.xyz[1].into(), c.xyz[2].into()), *v);
        }
        let clock = std::time::Instant::now();
        let pos = t.cell(grid, (0, 0, 10)).chunk;
        let mut chunk = ChunkData::empty();
        stamp(&mut chunk, pos, &g, radius);
        println!("one chunk {} us", clock.elapsed().as_micros());
    }
}
