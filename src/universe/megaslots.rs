//! Mega-slot pass: each 7 km cell may reserve ground for one giant. Slots are
//! known on every v10+ world (the giants walk there); only worldgen v12 also
//! shapes the land for them: wide basins, worm tunnels and voxel world-trees.
use crate::core::math::SameHypot;
use super::{
    exobio::{self, look, Id, Plan},
    formation,
    planet::PlanetGenerator,
    v10::{frame, smooth, unit},
    vegetation::{BARK, FOLIAGE},
};
use crate::{
    core::{math::Vec3d, seed::mix64},
    voxel::{
        block::{Voxel, CHEST, HEARTWOOD_AMBER, PLANKS},
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::Grid,
    },
};
use glam::DVec3;
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

const CELL: f64 = 7168.0;
/// Cell units kept clear at each edge: `REACH` metres where the face angles
/// are most squeezed (a unit is worth 0.71 m halfway along a cube edge).
const MARGIN: f64 = 1900.0;
const DOMAIN: u64 = 0x4d45_4741_534c;
/// Farthest a slot shapes the land around its centre.
pub const REACH: f64 = 1300.0;
/// No giant is planted on top of the starting column.
const SPAWN_CLEAR: f64 = 1700.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// Wide basin where a titan walks or rests.
    Basin,
    Tree,
    /// Ring of tunnels around a worm's territory.
    Nest,
    /// The giant lives above the ground; the land is untouched.
    Sky,
    Sea,
}

#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub hash: u64,
    /// Centre on the reference sphere.
    pub center: DVec3,
    pub phylum: Id,
    pub kind: Use,
    /// Ground (or sea) height at the centre, metres over the reference radius.
    pub floor: f64,
}

/// The surface cell of `p` on an equiangular cube: its hash and slot centre.
/// (Cells of a 3D lattice leave whole regions around the axes without any.)
pub(super) fn cell_of(seed: u64, domain: u64, radius: f64, p: DVec3, side_m: f64, margin: f64) -> (u64, DVec3) {
    let a = p.abs();
    let axis = if a.x >= a.y && a.x >= a.z { 0 } else if a.y >= a.z { 1 } else { 2 };
    let side = p[axis].signum();
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let quarter = std::f64::consts::FRAC_PI_2;
    let count = (quarter * radius / side_m).floor().max(1.0);
    let size = quarter / count;
    let index = |i: usize| (((p[i] / a[axis]).atan() + quarter * 0.5) / size).floor().clamp(0.0, count - 1.0);
    let (i, j) = (index(u), index(v));
    let hash = crate::core::seed::spatial_seed(seed, domain, axis as i64 * 2 + i64::from(side > 0.0), i as i64, j as i64);
    let inner = margin / (quarter * radius / count);
    let place = |cell: f64, salt| ((cell + inner + (1.0 - 2.0 * inner) * unit(hash, salt)) * size - quarter * 0.5).tan();
    let mut center = DVec3::ZERO;
    (center[axis], center[u], center[v]) = (side, place(i, 1), place(j, 2));
    (hash, center.normalize() * radius)
}

fn core(p: DVec3) -> Vec3d {
    Vec3d::new(p.x, p.y, p.z)
}

/// Can this world host giants at all.
fn hosts(seed: u64, radius: f64) -> bool {
    formation::v10(seed) && radius > 200_000.0 && !matches!(super::planet_class::class_of(seed).id, 41 | 42)
}

fn pick(seed: u64, hash: u64, over_sea: bool, height: f64) -> (Id, Use) {
    let temp = formation::temperature(seed).unwrap_or(288.0);
    let living = super::ecology::biosphere(seed);
    let airless = super::planet::Planet::atmosphere_from_seed(seed).surface_pressure_pa < 5_000.0;
    let roll = unit(hash, 11);
    let of = |list: &[&str]| exobio::find(list[(mix64(hash ^ 0x5049) % list.len() as u64) as usize]);
    if roll < 0.004 {
        return (exobio::find("Genesis-Chimera"), if over_sea { Use::Sea } else { Use::Basin });
    }
    if over_sea {
        return if formation::v12(seed) && living && roll < 0.3 {
            (exobio::find("Star-Kelp-Titan"), Use::Tree)
        } else {
            (of(&["Insulazoa", "Trench-Kraken", "Solaris-Mat"]), Use::Sea)
        };
    }
    if roll < 0.16 && !airless {
        return (of(&["Skywhale-Mega", "Aero-Wyrm", "Skywhale-Mega", "Fractal-Leviathan"]), Use::Sky);
    }
    if roll < 0.38 {
        let worm = match temp {
            t if t > 420.0 => "Magma-Wyrm",
            t if t < 235.0 => "Cryo-Serpent",
            _ if living && hash & 64 == 0 => "Root-Devourer",
            _ if hash & 128 == 0 => "Bore-Leviathan",
            _ => "Shai-Hulud-Mega",
        };
        return (exobio::find(worm), Use::Nest);
    }
    if roll < 0.66 && living && formation::v12(seed) {
        let tree = match temp {
            t if t < 268.0 => "Cloud-Piercer",
            _ => ["Yggdrasil-Titan", "Hollow-Ark", "Pando-Brain", "Mirror-Canopy", "Grav-Banyan", "Aero-Spire", "Yggdrasil-Titan"]
                [(mix64(hash ^ 0x5452) % 7) as usize],
        };
        return (exobio::find(tree), Use::Tree);
    }
    let walker = match temp {
        t if t < 262.0 => of(&["Glacier-Behemoth", "Kilopodia", "Orovivax", "Obelisk-Walker"]),
        _ if living => of(&["Kilopodia", "Titanosuchus", "Atlas-Arachna", "Titanosuchus", "Orovivax", "Cradle-Titan"]),
        _ if height > 160.0 => exobio::find("Orovivax"),
        _ => of(&["Kilopodia", "Crust-Crab", "Obelisk-Walker", "Solar-Goliath", "Canyon-Maw", "Cradle-Titan"]),
    };
    (walker, Use::Basin)
}

/// The slot whose reach covers `p`, if any.
pub fn slot_at(generator: &PlanetGenerator, radius: f64, p: DVec3) -> Option<Slot> {
    let seed = generator.seed();
    if !hosts(seed, radius) {
        return None;
    }
    let q = p.normalize_or_zero() * radius;
    let (hash, center) = cell_of(seed, DOMAIN, radius, q, CELL, MARGIN);
    if center.distance(q) > REACH {
        return None;
    }
    settle(generator, radius, hash, center)
}

/// Kept apart from the lookup: the floor costs one relief sample, once.
fn settle(generator: &PlanetGenerator, radius: f64, hash: u64, center: DVec3) -> Option<Slot> {
    type Key = (u64, u64, u64);
    static SLOTS: OnceLock<Mutex<HashMap<Key, Option<Slot>>>> = OnceLock::new();
    if center.distance(DVec3::X * radius) < SPAWN_CLEAR || unit(hash, 7) > 0.9 {
        return None;
    }
    let key = (generator.seed(), radius.to_bits(), hash);
    let slots = SLOTS.get_or_init(Default::default);
    if let Some(known) = slots.lock().ok().and_then(|s| s.get(&key).copied()) {
        return known;
    }
    let ground = generator.raw_surface_radius(core(center), radius) - radius;
    let sea = generator.sea().map(|(_, level)| level);
    let over_sea = sea.is_some_and(|s| ground < s - 12.0);
    // Half-drowned ground would leave a giant wading in its own basin.
    let shoreline = sea.is_some_and(|s| !over_sea && ground < s + 6.0);
    let slot = (!shoreline).then(|| {
        let (phylum, kind) = pick(generator.seed(), hash, over_sea, ground);
        let floor = if over_sea && kind == Use::Sea { sea.unwrap_or(ground) } else { ground };
        Slot { hash, center, phylum, kind, floor }
    });
    if let Ok(mut s) = slots.lock() {
        if s.len() >= 8192 {
            s.clear();
        }
        s.insert(key, slot);
    }
    slot
}

/// The cells whose centre lies within `reach_m` of `q`.
pub(super) fn cells_near(seed: u64, domain: u64, radius: f64, q: DVec3, reach_m: f64, side_m: f64, margin: f64) -> Vec<(u64, DVec3)> {
    let (east, north) = frame(q.normalize());
    // Probes closer than the smallest cell side, so none is skipped.
    let step = side_m * 0.6;
    let k = (reach_m / step).ceil() as i32 + 1;
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for x in -k..=k {
        for y in -k..=k {
            let (hash, center) = cell_of(seed, domain, radius, q + (east * f64::from(x) + north * f64::from(y)) * step, side_m, margin);
            if center.distance(q) <= reach_m && seen.insert(hash) {
                out.push((hash, center));
            }
        }
    }
    out
}

/// Every slot within `reach_m` of `near`, nearest first.
pub fn near(generator: &PlanetGenerator, radius: f64, near: DVec3, reach_m: f64) -> Vec<Slot> {
    let seed = generator.seed();
    if !hosts(seed, radius) {
        return Vec::new();
    }
    let q = near.normalize_or_zero() * radius;
    let mut out: Vec<Slot> = cells_near(seed, DOMAIN, radius, q, reach_m, CELL, MARGIN).into_iter().filter_map(|(hash, center)| settle(generator, radius, hash, center)).collect();
    out.sort_by(|a, b| a.center.distance_squared(q).total_cmp(&b.center.distance_squared(q)));
    out
}

/// v12 relief: a basin keeps 12 % of the original bumps around its floor, so
/// giant legs and trunks never hang over a cliff.
pub fn shape(generator: &PlanetGenerator, radius: f64, p: DVec3, height: f64) -> f64 {
    if !formation::v12(generator.seed()) {
        return height;
    }
    let Some(slot) = slot_at(generator, radius, p) else {
        return height;
    };
    let flat = match slot.kind {
        Use::Basin => 1200.0,
        Use::Tree => 420.0,
        _ => return height,
    };
    let d = slot.center.distance(p.normalize() * radius);
    let k = 1.0 - smooth(flat * 0.55, flat, d);
    height + ((slot.floor + (height - slot.floor) * 0.12) - height) * k
}

/// Distance from the nest and depth of its tunnel in one direction.
fn bore_at(slot: &Slot, angle: f64) -> (f64, f64) {
    let phase = unit(slot.hash, 21) * std::f64::consts::TAU;
    (210.0 + 70.0 * (angle * 3.0 + phase).sin(), 18.0 + 24.0 * (angle * 2.0 + phase).sin())
}

/// A point on the axis of a nest's tunnel, at its average depth.
pub fn tunnel_axis(generator: &PlanetGenerator, radius: f64, slot: &Slot) -> DVec3 {
    let (east, north) = frame(slot.center.normalize());
    let angle = -unit(slot.hash, 21) * std::f64::consts::PI;
    let (ring, deep) = bore_at(slot, angle);
    let d = (slot.center + (east * angle.cos() + north * angle.sin()) * ring).normalize();
    d * (generator.surface_radius(Vec3d::new(d.x, d.y, d.z), radius) - deep)
}

/// Worm tunnels: a lobed ring that dives to 40 m and breaks the surface at
/// its crests, so it works as a covered shortcut.
pub fn tunnel(generator: &PlanetGenerator, radius: f64, p: DVec3, depth: f64) -> bool {
    if !(0.0..60.0).contains(&depth) || !formation::v12(generator.seed()) {
        return false;
    }
    let Some(slot) = slot_at(generator, radius, p).filter(|s| s.kind == Use::Nest) else {
        return false;
    };
    let q = p.normalize() * radius - slot.center;
    let (east, north) = frame(slot.center.normalize());
    let (x, y) = (q.dot(east), q.dot(north));
    let (ring, deep) = bore_at(&slot, y.atan2(x));
    let bore = 5.5;
    (x.same_hypot(y) - ring).powi(2) * 0.8 + (depth - deep).powi(2) < bore * bore
}

/// Shape of a world-tree, from its phylum and its own hash.
#[derive(Clone, Copy, Debug)]
pub struct Tree {
    pub height: f64,
    pub trunk: f64,
    hollow: f64,
    boughs: u32,
    crown: f64,
    leaf: Voxel,
    hash: u64,
}

const DECK_EVERY: f64 = 90.0;
const RAMP_PITCH: f64 = 22.0;

impl Tree {
    pub fn of(slot: &Slot) -> Option<Self> {
        let p = exobio::get(slot.phylum);
        if p.plan != Plan::Tree {
            return None;
        }
        let height = f64::from(p.size) * (0.75 + unit(slot.hash, 31) * 0.25);
        let (trunk, hollow, boughs, crown) = match p.latin {
            "Mirror-Canopy" => (13.0, 0.0, 9, 46.0),
            "Pando-Brain" => (15.0, 0.55, 7, 30.0),
            "Star-Kelp-Titan" => (5.0, 0.0, 14, 13.0),
            "Aero-Spire" => (17.0, 0.6, 6, 38.0),
            "Grav-Banyan" => (22.0, 0.6, 12, 26.0),
            "Cloud-Piercer" => (26.0, 0.62, 16, 20.0),
            _ => (40.0, 0.70, 11, 44.0),
        };
        let leaf = if p.has(look::METAL) {
            Voxel { id: crate::voxel::block::GLASS, orientation: 0, state_data: 0 }
        } else {
            Voxel { id: FOLIAGE, orientation: 0, state_data: (slot.hash >> 12 & 15) as u8 }
        };
        Some(Self { height, trunk, hollow, boughs, crown, leaf, hash: slot.hash })
    }

    fn radius_at(&self, h: f64) -> f64 {
        let flare = 1.0 + 0.55 * (-h.max(0.0) / 26.0).exp();
        self.trunk * flare * (1.0 - 0.62 * (h / self.height).clamp(0.0, 1.0))
    }

    /// Start, direction (unit) and length of a bough; the crown sits at its tip.
    fn bough(&self, i: u32) -> (DVec3, DVec3, f64) {
        let u = |s| unit(self.hash, 100 + u64::from(i) * 7 + s);
        let h = self.height * (0.42 + 0.55 * f64::from(i) / f64::from(self.boughs));
        let a = f64::from(i) * 2.399 + u(0);
        let rise = 0.18 + u(1) * 0.35;
        let len = (self.trunk * 1.5 + self.crown) * (1.0 + 0.7 * u(2)) * (1.25 - h / self.height * 0.6);
        (DVec3::new(0.0, 0.0, h), DVec3::new(a.cos(), a.sin(), rise).normalize(), len)
    }

    /// Farthest a leaf can be from the trunk's axis.
    fn spread(&self) -> f64 {
        (self.trunk * 1.5 + self.crown) * 2.2 + self.crown
    }

    /// The voxel at `q` (east, north, up from the base), or `None` when the
    /// tree does not touch it.
    pub fn cell(&self, q: DVec3) -> Option<Voxel> {
        let block = |id| Voxel { id, orientation: 0, state_data: 0 };
        let bark = Voxel { id: BARK, orientation: 0, state_data: (self.hash >> 8 & 7) as u8 };
        let (h, r) = (q.z, q.x.same_hypot(q.y));
        if h > self.height + self.crown || h < -14.0 {
            return None;
        }
        let angle = q.y.atan2(q.x);
        let outer = self.radius_at(h) * (1.0 + 0.05 * (angle * 7.0).sin());
        if h <= self.height && r <= outer {
            let inner = self.radius_at(h) * self.hollow;
            if h < 1.0 || self.hollow == 0.0 || r > inner {
                // Two great doors, and a window ring every deck.
                let door = h < 26.0 && h >= 1.0 && q.x.abs() < 9.0 - (h - 17.0).max(0.0) * 0.9;
                let window = h > 40.0 && (h % DECK_EVERY - 45.0).abs() < 6.0 && (angle * 3.0).sin() > 0.86;
                if self.hollow > 0.0 && (door || window) {
                    return Some(Voxel::AIR);
                }
                // Sap veins light the shaft from the wall.
                let vein = self.hollow > 0.0 && r < inner + 1.0 && (angle * 5.0 + h * 0.06).sin() > 0.985;
                return Some(if vein { block(HEARTWOOD_AMBER) } else { bark });
            }
            // Spiral ramp against the wall: gentle enough to walk.
            let turn = (angle / std::f64::consts::TAU).rem_euclid(1.0);
            let step = (h - turn * RAMP_PITCH).rem_euclid(RAMP_PITCH);
            if r > inner - 5.0 && step < 1.0 {
                return Some(block(PLANKS));
            }
            // Half-moon gardens leave room to fly past.
            let deck = (h / DECK_EVERY).floor();
            if deck >= 1.0 && h - deck * DECK_EVERY < 2.0 {
                let side = unit(self.hash, 60 + deck as u64) * std::f64::consts::TAU;
                if (angle - side).cos() > 0.25 && r < inner - 5.0 {
                    let top = h - deck * DECK_EVERY >= 1.0;
                    let spot = (q.x - side.cos() * inner * 0.45).abs() < 0.5 && (q.y - side.sin() * inner * 0.45).abs() < 0.5;
                    return Some(match (top, spot) {
                        (false, _) => block(super::ecology::TURF_BIOME),
                        (true, true) => Voxel { id: CHEST, orientation: 0, state_data: super::ruins::RELIC_CHEST },
                        (true, false) => Voxel::AIR,
                    });
                }
            }
            return Some(Voxel::AIR);
        }
        if h < self.height * 0.36 || r > self.spread() {
            return None;
        }
        for i in 0..self.boughs {
            let (from, dir, len) = self.bough(i);
            let d = q - from;
            let along = d.dot(dir).clamp(0.0, len);
            let off = (d - dir * along).length();
            if off < self.trunk * 0.24 * (1.0 - along / len * 0.7) + 1.0 {
                return Some(bark);
            }
            let tip = d - dir * len;
            let squash = DVec3::new(tip.x, tip.y, tip.z * 1.9);
            let fluff = unit(self.hash, (q.x.floor() as i64 * 73 ^ q.y.floor() as i64 * 179 ^ q.z.floor() as i64 * 283) as u64);
            let edge = squash.length() / self.crown;
            // A shell of leaves: the inside stays hollow and walkable.
            if edge < 0.86 + fluff * 0.16 && edge > 0.70 {
                return Some(self.leaf);
            }
        }
        None
    }

    /// Coarse check for the streamer and the stamp.
    fn touches(&self, q: DVec3, slack: f64) -> bool {
        let r = q.x.same_hypot(q.y);
        q.z > -14.0 - slack
            && q.z < self.height + self.crown + slack
            && (r < self.trunk * 1.6 + slack || q.z > self.height * 0.36 - slack && r < self.spread() + slack)
    }
}

/// Position of `p` in the tree's frame.
fn in_frame(slot: &Slot, radius: f64, p: DVec3) -> DVec3 {
    let up = slot.center.normalize();
    let (east, north) = frame(up);
    let d = p - up * (radius + slot.floor);
    DVec3::new(d.dot(east), d.dot(north), d.dot(up))
}

fn tree_near(generator: &PlanetGenerator, radius: f64, p: DVec3) -> Option<(Slot, Tree)> {
    if !formation::v12(generator.seed()) {
        return None;
    }
    let slot = slot_at(generator, radius, p).filter(|s| s.kind == Use::Tree)?;
    Some((slot, Tree::of(&slot)?))
}

/// High chunks of a world-tree, which the surface shell would skip as sky.
pub fn chunk_has_tree(generator: &PlanetGenerator, radius: f64, chunk_center: DVec3) -> bool {
    tree_near(generator, radius, chunk_center)
        .is_some_and(|(slot, tree)| tree.touches(in_frame(&slot, radius, chunk_center), 28.0))
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if !formation::v12(generator.seed()) {
        return;
    }
    let grid = Grid::new(radius);
    let Some((slot, tree)) = tree_near(generator, radius, grid.chunk_center(pos)) else {
        return;
    };
    if !tree.touches(in_frame(&slot, radius, grid.chunk_center(pos)), 28.0) {
        return;
    }
    for x in 0..CHUNK_SIZE {
        for y in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                let p = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                if let Some(v) = tree.cell(in_frame(&slot, radius, p)) {
                    // Roots run through rock; they never dig a hole in it.
                    if v != Voxel::AIR || !chunk.get(x, y, z).is_solid() || in_frame(&slot, radius, p).z >= 1.0 {
                        chunk.set(x, y, z, v);
                    }
                }
            }
        }
    }
}

/// Far view of the world-trees around `near`.
pub fn silhouettes(generator: &PlanetGenerator, radius: f64, from: DVec3, reach_m: f64) -> Vec<super::landmarks_v9::Part> {
    use super::landmarks_v9::Part;
    let mut out = Vec::new();
    if !formation::v12(generator.seed()) {
        return out;
    }
    for slot in near(generator, radius, from, reach_m) {
        let Some(tree) = Tree::of(&slot) else { continue };
        let up = slot.center.normalize();
        let (east, north) = frame(up);
        let base = up * (radius + slot.floor);
        let world = |q: DVec3| base + east * q.x + north * q.y + up * q.z;
        let mut h = 0.0;
        while h < tree.height {
            let length = 32.0_f64.min(tree.height - h);
            out.push(Part { base: world(DVec3::Z * h), axis: up, length, base_r: tree.radius_at(h), top_r: tree.radius_at(h + length), block: BARK });
            h += 32.0;
        }
        for i in 0..tree.boughs {
            let (start, dir, len) = tree.bough(i);
            let axis = (east * dir.x + north * dir.y + up * dir.z).normalize();
            out.push(Part { base: world(start), axis, length: len, base_r: tree.trunk * 0.24, top_r: tree.trunk * 0.1, block: BARK });
            let tip = world(start + dir * len);
            let (c, tall) = (tree.crown, tree.crown * 0.52);
            out.push(Part { base: tip - up * tall, axis: up, length: tall, base_r: c * 0.45, top_r: c, block: tree.leaf.id });
            out.push(Part { base: tip, axis: up, length: tall, base_r: c, top_r: c * 0.45, block: tree.leaf.id });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::star_system::StarSystem;

    fn worlds(version: u8) -> Vec<(PlanetGenerator, f64)> {
        (0..40u64)
            .flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4d45), version, false).planets)
            .filter(|p| p.landable() && p.radius_m > 300_000.0)
            .map(|p| (PlanetGenerator::new(p.seed), p.radius_m))
            .collect()
    }

    #[test]
    fn giants_are_within_a_walk_and_every_use_appears() {
        let mut uses = std::collections::HashSet::new();
        let (mut found, mut tried) = (0, 0);
        for (g, r) in worlds(formation::V12).iter().take(40) {
            for d in [DVec3::Y, DVec3::X, DVec3::new(0.3, -0.7, 0.5).normalize(), DVec3::new(1.0, 1.0, 0.1).normalize()] {
                let slots = near(g, *r, d * *r, 14_000.0);
                tried += 1;
                found += usize::from(!slots.is_empty());
                for s in slots.into_iter().take(8) {
                    uses.insert(format!("{:?}", s.kind));
                    let again = slot_at(g, *r, s.center + DVec3::splat(300.0)).expect("slot lost inside its reach");
                    assert_eq!((again.hash, again.phylum), (s.hash, s.phylum));
                }
            }
        }
        assert!(found * 10 >= tried * 8, "{found} of {tried} places have a giant within 14 km");
        assert_eq!(uses.len(), 5, "{uses:?}");
    }

    #[test]
    fn a_basin_is_level_continuous_and_only_in_v12() {
        let (g, r, slot) = worlds(formation::V12)
            .into_iter()
            .find_map(|(g, r)| {
                let s = near(&g, r, DVec3::Y * r, 30_000.0).into_iter().find(|s| s.kind == Use::Basin)?;
                Some((g, r, s))
            })
            .expect("a basin");
        let (east, _) = frame(slot.center.normalize());
        let height = |m: f64| g.macro_surface_radius(core(slot.center + east * m), r) - r;
        for m in [0.0, 200.0, 500.0] {
            assert!((height(m) - slot.floor).abs() < 40.0, "{m} m out: {} vs {}", height(m), slot.floor);
        }
        let mut last = height(0.0);
        for i in 1..700 {
            let now = height(f64::from(i) * 2.0);
            assert!((now - last).abs() < 8.0, "step of {} m", now - last);
            last = now;
        }
        let old = PlanetGenerator::new(g.seed() & 0x0000_ffff_ffff_ffff | formation::V10_MARKER);
        let p = core(slot.center + east * 300.0);
        assert_eq!(old.macro_surface_radius(p, r), old.raw_surface_radius(p, r));
    }

    #[test]
    fn a_world_tree_can_be_entered_climbed_and_flown() {
        let slot = Slot { hash: 77, center: DVec3::Y * 1e6, phylum: exobio::find("Yggdrasil-Titan"), kind: Use::Tree, floor: 0.0 };
        let t = Tree::of(&slot).unwrap();
        assert!(t.height > 700.0);
        let solid = |x: f64, y: f64, z: f64| t.cell(DVec3::new(x, y, z)).is_some_and(|v| v.is_solid());
        // Door on the north side, then open air up the middle.
        assert!((0..90).all(|y| !solid(0.5, f64::from(y) + 0.5, 6.5)), "blocked door");
        assert!(solid(t.trunk * 0.98, 0.5, 60.5), "no wall");
        let ramp = |a: f64, z: f64| {
            let r = t.radius_at(z) * t.hollow - 2.5;
            solid(r * a.cos(), r * a.sin(), z)
        };
        // Following the ramp for a full turn, the floor never jumps over 1 m.
        let mut level = 200.0_f64;
        while !ramp(0.01, level) {
            level += 1.0;
        }
        for i in 1..=1200 {
            let a = 0.01 + f64::from(i) / 1200.0 * std::f64::consts::TAU;
            let next = [level, level + 1.0, level - 1.0].into_iter().find(|z| ramp(a, *z));
            level = next.unwrap_or_else(|| panic!("ramp broken at {a:.2} rad"));
        }
    }

    #[test]
    fn worm_tunnels_open_to_the_sky_and_run_deep() {
        let (g, r, slot) = worlds(formation::V12)
            .into_iter()
            .find_map(|(g, r)| {
                let s = near(&g, r, DVec3::Y * r, 40_000.0).into_iter().find(|s| s.kind == Use::Nest)?;
                Some((g, r, s))
            })
            .expect("a nest");
        let (east, north) = frame(slot.center.normalize());
        let (mut shallow, mut deep) = (false, false);
        for i in 0..720 {
            let a = f64::from(i) * std::f64::consts::TAU / 720.0;
            for ring in 140..=280 {
                let p = slot.center + (east * a.cos() + north * a.sin()) * f64::from(ring);
                shallow |= tunnel(&g, r, p, 1.0);
                deep |= tunnel(&g, r, p, 38.0);
            }
        }
        assert!(shallow && deep, "shallow {shallow}, deep {deep}");
    }

    /// Cost of v12 next to v11 on the same ground (run with --ignored).
    #[test]
    #[ignore]
    fn probe_generation_cost() {
        use rayon::prelude::*;
        let (g, r, slot) = worlds(formation::V12)
            .into_iter()
            .find_map(|(g, r)| {
                let s = near(&g, r, DVec3::Y * r, 40_000.0).into_iter().find(|s| Tree::of(s).is_some_and(|t| t.height > 500.0))?;
                Some((g, r, s))
            })
            .expect("a tree");
        let (east, north) = frame(slot.center.normalize());
        for (name, seed) in [("v11", g.seed() & 0x0000_ffff_ffff_ffff | 0xA37B_0000_0000_0000), ("v12", g.seed())] {
            let g = PlanetGenerator::new(seed);
            let t = std::time::Instant::now();
            let sum: f64 = (0..200_000)
                .into_par_iter()
                .map(|i| g.macro_surface_radius(core(slot.center + east * f64::from(i % 1000) + north * f64::from(i / 1000)), r))
                .sum();
            eprintln!("{name}: 200k relief samples {:?} ({sum:.0})", t.elapsed());
            for up in [0.0, 64.0, 300.0, 600.0] {
                let grid = Grid::new(r);
                let pos = grid.chunk(slot.center.normalize() * (r + slot.floor + up) + east * 30.0);
                let t = std::time::Instant::now();
                let chunks: Vec<_> = (0..24).into_par_iter().map(|_| ChunkData::generate(pos, &g, r)).collect();
                eprintln!("{name}: chunk {up} m up {:?} each ({} made)", t.elapsed() / 24, chunks.len());
            }
        }
    }

    #[test]
    fn the_tunnel_axis_is_open_and_underground() {
        let mut seen = 0;
        for (g, r) in worlds(formation::V12) {
            for s in near(&g, r, DVec3::Y * r, 40_000.0).into_iter().filter(|s| s.kind == Use::Nest).take(2) {
                let p = tunnel_axis(&g, r, &s);
                let depth = g.surface_radius(core(p), r) - p.length();
                assert!(depth > 5.0 && tunnel(&g, r, p, depth), "{depth}");
                seen += 1;
            }
        }
        assert!(seen > 0);
    }
}
