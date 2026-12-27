//! Voxel sculptor: one body per phylum, carved on a small grid from its plan.
//! The same grid draws the creature and carries whoever climbs a titan, so
//! what is seen is what is touched. Limbs move and are drawn elsewhere.
use super::exobio::{self, look::*, Id, LifeScaleTier, Phylum, Plan};
use crate::core::seed::{mix64, unit_float};
use glam::{IVec3, Vec3};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

/// Palette slots of a body voxel (0 = empty).
pub const MAIN: u8 = 1;
pub const DARK: u8 = 2;
pub const LIGHT: u8 = 3;
pub const GLOWS: u8 = 4;
pub const EYE: u8 = 5;
pub const GREEN: u8 = 6;
pub const HARD: u8 = 7;

/// Unit space: x right, y up, z forward; feet at y = 0; the largest
/// dimension of the animal is 1.
pub struct Body {
    pub cell: f32,
    pub min: Vec3,
    dims: IVec3,
    voxels: Vec<u8>,
    /// Hip of each leg, and how high the belly hangs.
    pub hips: Vec<Vec3>,
    pub stance: f32,
}

/// One merged face of the body: four corners, its axis and side, its colour.
pub struct Face {
    pub corners: [Vec3; 4],
    pub axis: usize,
    pub side: f32,
    pub slot: u8,
}

impl Body {
    fn index(&self, c: IVec3) -> Option<usize> {
        (c.cmpge(IVec3::ZERO).all() && c.cmplt(self.dims).all())
            .then(|| (c.x + self.dims.x * (c.y + self.dims.y * c.z)) as usize)
    }
    pub fn at(&self, c: IVec3) -> u8 {
        self.index(c).map_or(0, |i| self.voxels[i])
    }
    fn cell_of(&self, p: Vec3) -> IVec3 {
        ((p - self.min) / self.cell).floor().as_ivec3()
    }
    pub fn solid(&self, p: Vec3) -> bool {
        self.slot_at(p) != 0
    }
    pub fn slot_at(&self, p: Vec3) -> u8 {
        self.at(self.cell_of(p))
    }
    /// Top of the highest solid voxel at or below `p`, in unit space.
    pub fn top_below(&self, p: Vec3) -> Option<f32> {
        let mut c = self.cell_of(p);
        if c.x < 0 || c.z < 0 || c.x >= self.dims.x || c.z >= self.dims.z {
            return None;
        }
        c.y = c.y.min(self.dims.y - 1);
        while c.y >= 0 {
            if self.at(c) != 0 {
                return Some(self.min.y + (c.y + 1) as f32 * self.cell);
            }
            c.y -= 1;
        }
        None
    }

    /// Visible faces, merged along one axis into strips.
    pub fn faces(&self) -> Vec<Face> {
        let mut out = Vec::new();
        for axis in 0..3 {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for side in [-1, 1] {
                let mut step = IVec3::ZERO;
                step[axis] = side;
                for a in 0..self.dims[axis] {
                    for b in 0..self.dims[v] {
                        let slot_at = |i: i32| {
                            let mut c = IVec3::ZERO;
                            (c[axis], c[u], c[v]) = (a, i, b);
                            if self.at(c + step) == 0 { self.at(c) } else { 0 }
                        };
                        let mut i = 0;
                        while i < self.dims[u] {
                            let slot = slot_at(i);
                            let start = i;
                            i += 1;
                            if slot == 0 {
                                continue;
                            }
                            while i < self.dims[u] && slot_at(i) == slot {
                                i += 1;
                            }
                            let corner = |iu: i32, iv: i32| {
                                let mut p = Vec3::ZERO;
                                p[axis] = (a + i32::from(side > 0)) as f32;
                                p[u] = iu as f32;
                                p[v] = iv as f32;
                                self.min + p * self.cell
                            };
                            out.push(Face {
                                corners: [corner(start, b), corner(i, b), corner(i, b + 1), corner(start, b + 1)],
                                axis,
                                side: side as f32,
                                slot,
                            });
                        }
                    }
                }
            }
        }
        out
    }
}

type Known = Mutex<HashMap<(Id, u8, bool), Arc<Body>>>;

/// Bodies are few (one per phylum, variant and detail) and shared. `far` is
/// the same animal on half the grid.
pub fn body(id: Id, hash: u64, far: bool) -> Arc<Body> {
    static BODIES: OnceLock<Known> = OnceLock::new();
    let key = (id, (hash % 3) as u8, far);
    let bodies = BODIES.get_or_init(Default::default);
    if let Some(b) = bodies.lock().ok().and_then(|m| m.get(&key).cloned()) {
        return b;
    }
    let made = Arc::new(carve(exobio::get(id), mix64(u64::from(id) << 8 | u64::from(key.1)), far));
    match bodies.lock() {
        Ok(mut m) => m.entry(key).or_insert(made).clone(),
        Err(_) => made,
    }
}

fn ball(p: Vec3, c: Vec3, r: Vec3) -> bool {
    ((p - c) / r).length_squared() < 1.0
}
fn brick(p: Vec3, c: Vec3, half: Vec3) -> bool {
    (p - c).abs().cmplt(half).all()
}
/// Distance from `p` to the segment `a`-`b`.
fn rod(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
    p.distance(a + d * t)
}

fn carve(ph: &Phylum, seed: u64, far: bool) -> Body {
    let titan = ph.tier() == LifeScaleTier::TitanMegastructure;
    // Every plan fits x,z in -0.5..0.5 and y in 0..1 (a flat plan uses less).
    let n: i32 = match ph.tier() {
        LifeScaleTier::TitanMegastructure => 56,
        LifeScaleTier::ApexCreature => 34,
        LifeScaleTier::Standard => 24,
        LifeScaleTier::MicroColony => 16,
    } / if far { 2 } else { 1 };
    let cell = 1.0 / n as f32;
    let u = |s: u64| unit_float(mix64(seed ^ s.wrapping_mul(0x9e37_79b9))) as f32;
    let mut b = Body {
        cell,
        min: Vec3::new(-0.5, 0.0, -0.5),
        dims: IVec3::splat(n),
        voxels: vec![0; (n * n * n) as usize],
        hips: Vec::new(),
        stance: 0.0,
    };
    let long = ph.has(LONG);
    let stance = match ph.plan {
        Plan::Walker(_) if ph.jointed() && long => 0.30,
        Plan::Walker(k) if k >= 12 && ph.has(RINGS) || ph.has(PLUMP) && !ph.has(RINGS) && !(ph.has(FITTED) && k < 8) => 0.05,
        Plan::Walker(_) if long => 0.52,
        Plan::Walker(k) if k >= 6 => 0.16,
        Plan::Walker(_) => 0.26,
        Plan::Golem => 0.36,
        _ => 0.0,
    };
    b.stance = stance;
    let bulk = if long { 0.72 } else { 1.0 };
    let mid = Vec3::new(0.0, stance + 0.15 * bulk, -0.03);
    let trunk = Vec3::new(0.15, 0.15, 0.31) * Vec3::new(bulk, bulk, if long { 0.85 } else { 1.0 });
    let trunk = match ph.plan {
        Plan::Walker(k) if k >= 12 && ph.has(RINGS) => Vec3::new(0.085, 0.08, 0.36),
        Plan::Walker(10..) => Vec3::new(0.19, 0.11, 0.28),
        _ if ph.has(RINGS) => Vec3::new(0.10, 0.10, 0.14),
        _ if ph.has(PLUMP) => Vec3::new(0.19, 0.19, 0.33),
        _ => trunk,
    };
    if let Plan::Walker(k) = ph.plan {
        let pairs = (k / 2).max(1);
        for i in 0..k {
            // An odd leg stands in the middle of the back.
            let (side, row) = if k % 2 == 1 && i == k - 1 { (0.0, 0) } else { (if i % 2 == 0 { -1.0 } else { 1.0 }, i / 2) };
            let z = if pairs == 1 { 0.12 } else { 0.8 - 1.6 * f32::from(row) / f32::from(pairs - 1) };
            let z = if side == 0.0 { -0.8 } else { z };
            b.hips.push(mid + Vec3::new(side * trunk.x * 0.78, -trunk.y * 0.35, z * trunk.z * 0.86));
        }
    }
    if ph.plan == Plan::Golem {
        b.hips = vec![Vec3::new(-0.10, stance, 0.0), Vec3::new(0.10, stance, 0.0)];
    }
    let head = Vec3::new(0.0, mid.y + if long { 0.17 } else { 0.05 }, mid.z + trunk.z + 0.07);
    let spots: Vec<Vec3> = (0..18).map(|i| Vec3::new(u(i * 3 + 1) - 0.5, u(i * 3 + 2), u(i * 3 + 3) - 0.5)).collect();
    let rough = ph.has(ROCK) || ph.has(FUR) || titan;
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                let c = IVec3::new(x, y, z);
                let p = b.min + (c.as_vec3() + 0.5) * cell;
                let slot = voxel(ph, p, mid, trunk, head, stance, &spots, &u);
                let slot = if slot == MAIN && rough {
                    // Patches two cells wide read as plates, not as noise.
                    match mix64(seed ^ ((x / 2) as u64) << 32 ^ ((y / 2) as u64) << 16 ^ (z / 2) as u64) % 7 {
                        0 | 1 => DARK,
                        2 => LIGHT,
                        _ => MAIN,
                    }
                } else {
                    slot
                };
                let i = b.index(c).expect("inside the grid");
                b.voxels[i] = slot;
            }
        }
    }
    b
}

/// What jointed beings add to a walker, or `None` where there is nothing.
fn arthropod(ph: &Phylum, p: Vec3, mirror: Vec3, mid: Vec3, trunk: Vec3, head: Vec3) -> Option<u8> {
    let Plan::Walker(legs) = ph.plan else { return None };
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    if ph.has(ANTENNAE) && rod(mirror, head + at(0.03, 0.05, 0.03), head + at(0.14, 0.20, 0.09)) < 0.024 {
        return Some(DARK);
    }
    if ph.has(JAWS) {
        let tip = head + at(0.085, -0.035, 0.09);
        let jaw = rod(mirror, head + at(0.03, -0.03, 0.05), tip).min(rod(mirror, tip, head + at(0.03, -0.035, 0.14)));
        // The shovels it digs with.
        if jaw < 0.026 || brick(mirror, at(trunk.x + 0.07, mid.y - 0.08, head.z - 0.04), at(0.03, 0.06, 0.05)) {
            return Some(HARD);
        }
    }
    if ph.has(CLAWS) {
        let root = at(trunk.x * 0.7, mid.y, mid.z + trunk.z * 0.8);
        if (8..12).contains(&legs) {
            let hand = at(0.25, mid.y + 0.02, head.z + 0.05);
            if brick(mirror, hand, at(0.055, 0.045, 0.075)) {
                // Open towards the front.
                return if mirror.z > hand.z && (mirror.x - hand.x).abs() < 0.02 { None } else { Some(HARD) };
            }
            if rod(mirror, root, hand) < 0.032 {
                return Some(MAIN);
            }
        } else {
            let elbow = root + at(0.07, 0.14, 0.10);
            if rod(mirror, root, elbow) < 0.03 {
                return Some(MAIN);
            }
            if rod(mirror, elbow, root + at(0.05, -0.04, 0.17)) < 0.026 {
                return Some(HARD);
            }
        }
    }
    if ph.has(STING) {
        let (a, b, c) = (at(0.0, mid.y + 0.05, -0.42), at(0.0, mid.y + 0.33, -0.40), at(0.0, mid.y + 0.40, -0.14));
        if rod(p, c, c + at(0.0, -0.09, 0.07)) < 0.028 {
            return Some(HARD);
        }
        if rod(p, a, b).min(rod(p, b, c)) < 0.038 {
            return Some(MAIN);
        }
    }
    let banded = |z: f32| (z * 14.0).rem_euclid(2.0) < 0.6;
    if ph.has(RINGS) && legs < 12 {
        let swell = if ph.has(PLUMP) { 1.3 } else { 1.0 };
        let belly = if legs == 8 { at(0.15, 0.14, 0.18) } else { at(0.11, 0.105, 0.19) } * at(swell, swell, 1.0);
        if ball(p, mid - Vec3::Z * 0.27, belly) {
            return Some(if banded(p.z) { DARK } else { MAIN });
        }
    } else if (ph.has(RINGS) || ph.has(PLUMP)) && banded(p.z) && ball(p, mid, trunk) {
        return Some(DARK);
    }
    None
}

fn insect_aloft(ph: &Phylum, p: Vec3, mirror: Vec3, h: f32) -> u8 {
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, h + y, z);
    let round = Vec3::new;
    if ball(mirror, at(0.05, 0.03, 0.26), Vec3::splat(0.036)) {
        return EYE;
    }
    let legs = (0..3).map(|i| i as f32 * 0.07).map(|z| rod(mirror, at(0.05, -0.06, z), at(0.12, -0.17, z - 0.05)));
    if legs.fold(rod(mirror, at(0.03, 0.05, 0.27), at(0.12, 0.17, 0.36)), f32::min) < 0.022 {
        return DARK;
    }
    // Hard wing cases, held open.
    if ph.has(SHELL) && rod(mirror, at(0.05, 0.08, 0.08), at(0.22, 0.18, -0.08)) < 0.05 {
        return HARD;
    }
    if ph.has(STING) && rod(p, at(0.0, -0.02, -0.38), at(0.0, -0.08, -0.49)) < 0.03 {
        return HARD;
    }
    if ball(p, at(0.0, -0.02, -0.22), round(0.075, 0.07, 0.22)) {
        return if (p.z * 14.0).rem_euclid(2.0) < 0.6 { DARK } else { MAIN };
    }
    if ball(p, at(0.0, 0.0, 0.07), round(0.09, 0.085, 0.12)) || ball(p, at(0.0, 0.0, 0.23), round(0.07, 0.065, 0.07)) {
        return MAIN;
    }
    0
}

/// Bodies of worldgen v14: one torso per plan, nose towards +z.
fn torso(ph: &Phylum) -> (Vec3, Vec3) {
    let (wide, tall, long, z) = match ph.plan {
        Plan::Bird => (0.10, 0.095, 0.21, 0.02),
        Plan::Fish => (0.085, 0.14, 0.31, 0.06),
        Plan::Squid => (0.10, 0.10, 0.28, -0.18),
        Plan::Shrimp => (0.09, 0.10, 0.26, 0.04),
        Plan::Slug => (0.085, 0.08, 0.25, 0.03),
        Plan::Weaver => (0.14, 0.13, 0.17, -0.10),
        Plan::Rotifer => (0.13, 0.13, 0.22, 0.02),
        _ => (0.09, 0.085, 0.24, 0.03),
    };
    let (fat, stretch) = if ph.has(PLUMP) { (1.5, 1.0) } else if ph.has(LONG) { (0.72, 1.2) } else { (1.0, 1.0) };
    (Vec3::new(0.0, 0.5, z), Vec3::new(wide * fat, tall * fat, long * stretch))
}

/// What a v14 body carries: rod, bladder, sails and comb, on any torso.
fn gear(ph: &Phylum, p: Vec3, mirror: Vec3, (mid, half): (Vec3, Vec3), glow: u8) -> Option<u8> {
    let at = |x: f32, y: f32, z: f32| mid + Vec3::new(x, y, z);
    let nose = half.z.min(0.40 - mid.z);
    let every = |z: f32, step: f32| (z / step).rem_euclid(1.0);
    if ph.has(LURE) {
        let bulb = at(0.0, half.y + 0.10, nose + 0.05);
        if ball(p, bulb, Vec3::splat(0.052)) {
            return Some(GLOWS);
        }
        let top = at(0.0, half.y + 0.20, nose - 0.08);
        if rod(p, at(0.0, half.y * 0.6, nose - 0.16), top).min(rod(p, top, bulb)) < 0.033 {
            return Some(DARK);
        }
    }
    if ph.has(SAC) && ball(p, at(0.0, half.y + 0.13, -0.02), Vec3::new(0.18, 0.17, 0.23)) {
        return Some(if every(p.z, 0.13) < 0.34 { MAIN } else { glow });
    }
    if ph.has(SAILS) {
        // Pairs that open upwards like a V, the first the tallest.
        for k in 0..3 {
            let (z, tall) = (0.15 - 0.17 * k as f32, 0.30 - 0.05 * k as f32);
            let rise = p.y - mid.y - half.y * 0.4;
            if (0.0..tall).contains(&rise) && (mirror.x - 0.02 - rise * 0.5).abs() < 0.026 && (p.z - mid.z - z + rise * 0.15).abs() < 0.065 {
                return Some(if every(rise, 0.09) < 0.4 { DARK } else { glow });
            }
        }
    }
    if ph.has(BALEEN) {
        let (c, wide) = (at(0.0, -half.y * 0.25, nose - 0.02), Vec3::new(half.x * 1.7, half.y * 1.35, 0.12));
        if p.z > c.z - 0.06 && ball(p, c, wide) {
            let hollow = ball(p, c + Vec3::Z * 0.05, wide * Vec3::new(0.72, 0.72, 1.4));
            return if !hollow { Some(HARD) } else if every(p.x, 0.09) < 0.45 && p.z < c.z + 0.03 { Some(LIGHT) } else { Some(0) };
        }
    }
    None
}

/// Features that fit any v14 body.
fn fitted(ph: &Phylum, p: Vec3, mirror: Vec3, glow: u8) -> Option<u8> {
    let (mid, half) = torso(ph);
    if let Some(slot) = gear(ph, p, mirror, (mid, half), glow) {
        return Some(slot);
    }
    let at = |x: f32, y: f32, z: f32| mid + Vec3::new(x, y, z);
    let nose = half.z.min(0.40 - mid.z);
    let every = |z: f32, step: f32| (z / step).rem_euclid(1.0);
    if ph.has(FUNGI) {
        for (x, z, tall) in [(0.04, 0.08, 0.10), (-0.05, -0.05, 0.13), (0.03, -0.17, 0.09)] {
            let foot = at(x, half.y * 0.8, z);
            if ball(p, foot + Vec3::Y * tall, Vec3::new(0.065, 0.035, 0.065)) || rod(p, foot, foot + Vec3::Y * tall) < 0.024 {
                return Some(glow);
            }
        }
    }
    if ph.has(TUSK) && rod(mirror, at(half.x * 0.5, -half.y * 0.4, nose - 0.04), at(half.x * 0.9, -half.y * 0.9, nose + 0.08)) < 0.03 {
        return Some(HARD);
    }
    if ph.has(CRYSTAL) {
        for (x, z, tall) in [(0.0, 0.10, 0.17), (0.05, -0.04, 0.22), (-0.05, -0.16, 0.15)] {
            if rod(p, at(x * 0.5, half.y * 0.5, z), at(x * 2.0, half.y + tall, z - 0.07)) < 0.032 {
                return Some(glow);
            }
        }
    }
    if ph.has(GARDEN) {
        for (x, z, r) in [(0.03, 0.12, 0.06), (-0.04, 0.0, 0.075), (0.04, -0.12, 0.06)] {
            if ball(p, at(x, half.y + 0.01, z), Vec3::new(r, r * 1.2, r)) {
                return Some(GREEN);
            }
        }
    }
    if ph.has(HORN) && rod(mirror, at(half.x * 0.4, half.y * 0.5, nose - 0.08), at(half.x * 0.9, half.y + 0.13, nose + 0.04)) < 0.032 {
        return Some(HARD);
    }
    if ph.has(TAIL) && !matches!(ph.plan, Plan::Flyer) && rod(mirror, at(0.02, 0.0, -half.z * 0.8), Vec3::new(0.12, 0.47, -0.49)) < 0.036 {
        return Some(DARK);
    }
    // A saw of spikes, or plates one over the other, along the back.
    let skin = |grow: f32| ball(p, mid, half * Vec3::new(grow, grow, 1.02));
    if ph.has(SPINE) && p.x.abs() < 0.022 && p.y > mid.y && every(p.z, 0.115) < 0.42 && ball(p, mid, half + Vec3::Y * 0.10) {
        return Some(HARD);
    }
    if ph.has(SHELL) && !matches!(ph.plan, Plan::Flyer | Plan::Slug) && p.y > mid.y - 0.02 && every(p.z, 0.125) < 0.62 && skin(1.32) {
        return Some(HARD);
    }
    None
}

fn adrift(ph: &Phylum, p: Vec3, mirror: Vec3, glow: u8) -> u8 {
    if let Some(slot) = fitted(ph, p, mirror, glow) {
        return slot;
    }
    let (mid, half) = torso(ph);
    let at = |x: f32, y: f32, z: f32| mid + Vec3::new(x, y, z);
    let trunk = ball(p, mid, half);
    let belly = if p.y < mid.y - half.y * 0.35 { LIGHT } else { MAIN };
    let band = (p.z * 13.0).rem_euclid(2.0) < 0.6;
    match ph.plan {
        Plan::Bird => {
            let head = at(0.0, half.y * 0.7, half.z + 0.02);
            if ball(mirror, head + Vec3::new(0.05, 0.02, 0.03), Vec3::splat(0.026)) {
                return EYE;
            }
            if rod(p, head + Vec3::Z * 0.05, head + Vec3::new(0.0, -0.03, 0.16)) < 0.028 {
                return HARD;
            }
            let back = -0.10 - p.z;
            if back > 0.0 && p.z > -0.44 && (p.y - 0.5).abs() < 0.024 && p.x.abs() < 0.05 + back * 0.45 {
                return if back > 0.24 { DARK } else { MAIN };
            }
            if ball(p, head, Vec3::splat(0.072)) { MAIN } else if trunk { belly } else { 0 }
        }
        Plan::Fish => {
            if ball(mirror, at(half.x * 0.75, half.y * 0.2, half.z * 0.62), Vec3::splat(0.036)) {
                return EYE;
            }
            let high = p.y - mid.y;
            if p.x.abs() < 0.022 && (-0.14..0.14).contains(&(p.z - mid.z)) && (0.0..half.y + 0.09 - (p.z - mid.z).max(0.0) * 0.5).contains(&high) {
                return DARK;
            }
            if brick(mirror, at(half.x + 0.05, -0.03, 0.06), Vec3::new(0.07, 0.02, 0.05)) {
                return glow;
            }
            if trunk { belly } else { 0 }
        }
        Plan::Squid => {
            let head = at(0.0, 0.0, half.z + 0.05);
            if ball(mirror, head + Vec3::new(0.08, 0.01, 0.0), Vec3::splat(0.04)) {
                return EYE;
            }
            if (p.y - 0.5).abs() < 0.024 && p.x.abs() < 0.24 - (p.z + 0.36).abs() * 1.7 {
                return glow;
            }
            if ball(p, head, Vec3::new(0.085, 0.08, 0.08)) { LIGHT } else if trunk && p.z > -0.48 { if band { DARK } else { MAIN } } else { 0 }
        }
        Plan::Shrimp => {
            // A curled chain of rings, the tail tucked under.
            let feeler = rod(mirror, at(0.03, 0.03, half.z), at(0.13, 0.14, half.z + 0.13));
            if feeler < 0.032 {
                return DARK;
            }
            if ball(mirror, at(half.x * 0.8, half.y * 0.6, half.z * 0.75), Vec3::splat(0.034)) {
                return EYE;
            }
            for k in 0..6 {
                let s = k as f32;
                let c = at(0.0, -(s - 1.5).max(0.0).powi(2) * 0.013, half.z * (0.72 - s * 0.36));
                let thin = 1.0 - s * 0.11;
                if ball(p, c, Vec3::new(half.x * thin, half.y * thin, half.z * 0.27)) {
                    return if k % 2 == 1 { DARK } else { MAIN };
                }
            }
            if brick(p, at(0.0, -0.17, -half.z * 1.25), Vec3::new(0.10, 0.022, 0.06)) { glow } else { 0 }
        }
        Plan::Slug => {
            if ph.has(SHELL) {
                let c = at(0.0, half.y + 0.06, -0.08);
                let turns = ((p.y - c.y).atan2(p.z - c.z) + p.distance(c) * 30.0).sin();
                if ball(p, c, Vec3::new(0.10, 0.15, 0.15)) {
                    return if turns > 0.5 { HARD } else { LIGHT };
                }
            }
            if rod(mirror, at(0.03, 0.03, half.z * 0.8), at(0.07, 0.12, half.z + 0.04)) < 0.022 {
                return EYE;
            }
            if trunk { belly } else { 0 }
        }
        Plan::Weaver => {
            let front = at(0.0, -0.02, 0.23);
            if ball(mirror, front + Vec3::new(0.035, 0.03, 0.08), Vec3::splat(0.026)) {
                return EYE;
            }
            if ball(p, front, Vec3::new(0.085, 0.07, 0.10)) { DARK } else if trunk { if band { glow } else { MAIN } } else { 0 }
        }
        _ => {
            // The rotifer: a cup, a foot with two toes, a crown of two wheels.
            let rim = at(0.0, 0.0, half.z);
            if ball(p, at(0.0, half.y * 0.7, half.z * 0.5), Vec3::splat(0.036)) {
                return EYE;
            }
            let wheel = Vec3::new(mirror.x - half.x * 0.85, p.y - rim.y, 0.0).length();
            if (p.z - rim.z).abs() < 0.03 && wheel < 0.125 {
                return if wheel > 0.07 { glow } else { DARK };
            }
            if rod(p, mid, Vec3::new(0.0, 0.5, -0.36)) < 0.036 || rod(mirror, Vec3::new(0.0, 0.5, -0.36), Vec3::new(0.05, 0.49, -0.47)) < 0.022 {
                return LIGHT;
            }
            if trunk { if ball(p, mid, half * 0.6) { DARK } else { MAIN } } else { 0 }
        }
    }
}

/// Medusas of v14: the bell and what hangs from it vary.
fn medusa(ph: &Phylum, p: Vec3, mirror: Vec3, angle: f32, glow: u8) -> u8 {
    let c = Vec3::new(0.0, 0.64, 0.0);
    let bell = if ph.has(PLUMP) { Vec3::new(0.47, 0.20, 0.47) } else if ph.has(LONG) { Vec3::new(0.23, 0.35, 0.23) } else if ph.has(SAC) { Vec3::new(0.30, 0.16, 0.30) } else { Vec3::new(0.36, 0.30, 0.36) };
    let r = p.x.hypot(p.z);
    if ph.has(SAC) && ball(p, c + Vec3::new(0.0, 0.22, 0.0), Vec3::new(0.11, 0.13, 0.28)) {
        return if p.y > 0.93 { HARD } else { glow };
    }
    if ph.has(HORN) && rod(mirror, c + Vec3::new(0.06, bell.y * 0.8, 0.0), c + Vec3::new(0.14, bell.y + 0.10, 0.0)) < 0.035 {
        return HARD;
    }
    if ph.has(TUSK) && r > 0.14 && r < 0.24 && p.y < c.y && p.y > c.y - 0.26 && (angle * 4.0).cos() > 0.90 {
        return HARD;
    }
    if ph.has(LURE) {
        if ball(p, Vec3::new(0.0, 0.16, 0.0), Vec3::splat(0.075)) {
            return GLOWS;
        }
        if r < 0.03 && p.y > 0.16 && p.y < c.y {
            return LIGHT;
        }
    }
    if ph.has(SPINE) && p.y > c.y && ball(p, c, bell * 1.22) && !ball(p, c, bell) && (angle * 8.0).sin() > 0.55 && (p.y * 11.0).rem_euclid(2.0) < 0.9 {
        return HARD;
    }
    if ph.has(SHELL) && ball(mirror, c + Vec3::new(bell.x * 0.62, 0.0, bell.z * 0.72), Vec3::splat(0.055)) {
        return EYE;
    }
    if ph.has(GARDEN) && ball(p, c - Vec3::Y * 0.02, bell * Vec3::new(0.62, 0.5, 0.62)) {
        return GREEN;
    }
    if ph.has(CRYSTAL) && r < 0.30 && (p.y - c.y).abs() < 0.03 && (angle * 2.0).sin().abs() > 0.80 {
        return glow;
    }
    if p.y > c.y - 0.04 && ball(p, c, bell) && !ball(p, c - Vec3::Y * 0.05, bell * 0.84) {
        return if (angle * 4.0).sin() > 0.72 { glow } else { MAIN };
    }
    if ball(p, c, Vec3::new(0.09, 0.09, 0.09)) { glow } else { 0 }
}

/// Features of a v14 body that stands on the ground, around it or on it.
fn worn(ph: &Phylum, p: Vec3, glow: u8) -> Option<u8> {
    let r = p.x.hypot(p.z);
    let angle = p.z.atan2(p.x);
    let round = |k: usize, n: f32, far: f32, y: f32| {
        let a = (k as f32 + 0.3) / n * std::f32::consts::TAU;
        Vec3::new(a.cos() * far, y, a.sin() * far)
    };
    if ph.has(SAC) && (0..3).any(|k| ball(p, round(k, 3.0, 0.30, 0.20 + 0.07 * k as f32), Vec3::new(0.10, 0.12, 0.10))) {
        return Some(if (p.y * 13.0).rem_euclid(1.0) < 0.3 { MAIN } else { glow });
    }
    if ph.has(HORN) && (0..4).any(|k| rod(p, round(k, 4.0, 0.20, 0.0), round(k, 4.0, 0.44, 0.46)) < 0.036) {
        return Some(HARD);
    }
    if ph.has(SPINE) && (0..11).any(|k| rod(p, round(k, 11.0, 0.24, 0.02), round(k, 11.0, 0.47, 0.17)) < 0.026) {
        return Some(HARD);
    }
    if ph.has(SAILS) {
        // Three upright blades.
        let turn = std::f32::consts::TAU / 3.0;
        let a = ((angle.rem_euclid(turn)) - turn * 0.5).abs() * r;
        if a < 0.028 && r > 0.14 && r < 0.42 && p.y < 0.62 - (r - 0.28).abs() * 1.6 {
            return Some(if (p.y * 11.0).rem_euclid(1.0) < 0.4 { DARK } else { glow });
        }
    }
    if ph.has(RINGS) && (r - 0.42).hypot(p.y - 0.06) < 0.065 {
        return Some(if (angle * 7.0).sin() > 0.3 { LIGHT } else { DARK });
    }
    if ph.has(CRYSTAL) && (0..5).any(|k| rod(p, round(k, 5.0, 0.30, 0.0), round(k, 5.0, 0.37, 0.16 + 0.07 * (k % 3) as f32)) < 0.036) {
        return Some(glow);
    }
    if ph.has(FUNGI) {
        for k in 0..4 {
            let foot = round(k, 4.0, 0.35, 0.0);
            let top = foot + Vec3::Y * (0.15 + 0.05 * (k % 2) as f32);
            if ball(p, top, Vec3::new(0.085, 0.04, 0.085)) {
                return Some(glow);
            }
            if rod(p, foot, top) < 0.026 {
                return Some(LIGHT);
            }
        }
    }
    if ph.has(GARDEN) && (0..6).any(|k| ball(p, round(k, 6.0, 0.36, 0.0), Vec3::new(0.10, 0.09 + 0.03 * (k % 3) as f32, 0.10))) {
        return Some(GREEN);
    }
    if ph.has(SHELL) && ph.plan != Plan::Blob && r > 0.27 && r < 0.40 && p.y < 0.13 - (r - 0.27) * 0.5 && (angle * 4.0).sin().abs() > 0.30 {
        return Some(HARD);
    }
    if ph.has(TAIL) && rod(p, Vec3::new(0.0, 0.03, -0.1), Vec3::new(0.12, 0.03, -0.49)) < 0.05 {
        return Some(DARK);
    }
    None
}

/// The palette slot at `p`, 0 for air.
#[allow(clippy::too_many_arguments)]
fn voxel(ph: &Phylum, p: Vec3, mid: Vec3, trunk: Vec3, head: Vec3, stance: f32, spots: &[Vec3], u: &impl Fn(u64) -> f32) -> u8 {
    let glow = if ph.has(GLOW) { GLOWS } else { LIGHT };
    let mut p = p;
    if ph.has(FITTED) && (ph.rooted() || matches!(ph.plan, Plan::Ball | Plan::Blob | Plan::Radial(_) | Plan::Clam | Plan::Hill | Plan::Monolith)) && !matches!(ph.plan, Plan::Walker(_) | Plan::Serpent | Plan::Flyer | Plan::Jelly) {
        if let Some(slot) = worn(ph, p, glow) {
            return slot;
        }
        // Slim and tall, or squat.
        p *= if ph.has(LONG) { Vec3::new(1.4, 1.0, 1.4) } else if ph.has(PLUMP) { Vec3::new(1.0, 1.55, 1.0) } else { Vec3::ONE };
    }
    let r = p.x.hypot(p.z);
    let angle = p.z.atan2(p.x);
    let mirror = Vec3::new(p.x.abs(), p.y, p.z);
    match ph.plan {
        Plan::Walker(_) => {
            // Extras first: they sit on top of the trunk.
            let back = mid.y + trunk.y * 0.9;
            for s in spots.iter().take(9) {
                let at = Vec3::new(s.x * trunk.x * 1.5, back, mid.z + s.z * trunk.z * 1.7);
                let tall = 0.05 + s.y * 0.10;
                if ph.has(CRYSTAL) && brick(p, at, Vec3::new(0.022, tall, 0.022)) {
                    return glow;
                }
                if ph.has(FUNGI) && (brick(p, at, Vec3::new(0.012, tall * 0.8, 0.012)) || brick(p, at + Vec3::Y * tall * 0.8, Vec3::new(0.045, 0.02, 0.045))) {
                    return glow;
                }
                if ph.has(GARDEN) && ball(p, at + Vec3::Y * 0.03, Vec3::new(0.07, 0.03 + tall * 0.5, 0.07)) {
                    return GREEN;
                }
            }
            if let Some(slot) = ph.has(FITTED).then(|| gear(ph, p, mirror, (mid, trunk + Vec3::Z * 0.07), glow)).flatten() {
                return slot;
            }
            if let Some(slot) = arthropod(ph, p, mirror, mid, trunk, head) {
                return slot;
            }
            if ph.has(HORN) {
                let root = head + Vec3::new(0.03, 0.05, -0.02);
                let bend = root + Vec3::new(0.09, 0.09, -0.03);
                let tip = bend + Vec3::new(0.01, 0.12, 0.03);
                let tine = bend + Vec3::new(0.09, 0.05, 0.05);
                if rod(mirror, root, bend).min(rod(mirror, bend, tip)).min(rod(mirror, bend, tine)) < 0.022 {
                    return HARD;
                }
            }
            if ph.has(TUSK) && rod(mirror, head + Vec3::new(0.045, -0.04, 0.04), head + Vec3::new(0.06, -0.09, 0.15)) < 0.02 {
                return HARD;
            }
            if ph.has(EARS) && brick(mirror, head + Vec3::new(0.07, 0.10, -0.02), Vec3::new(0.045, 0.065, 0.02)) {
                return LIGHT;
            }
            if ph.has(WING) && brick(mirror, mid + Vec3::new(0.28, 0.10, 0.0), Vec3::new(0.19, 0.022, 0.15)) {
                return LIGHT;
            }
            if ph.has(TAIL) && rod(p, mid - Vec3::Z * trunk.z * 0.8, Vec3::new(0.0, (mid.y * 0.45).max(0.04), -0.49)) < 0.045 {
                return MAIN;
            }
            if brick(mirror, head + Vec3::new(0.045, 0.02, 0.055), Vec3::new(0.022, 0.022, 0.022)) {
                return EYE;
            }
            if brick(p, head, Vec3::new(0.062, 0.055, 0.075)) || rod(p, mid + Vec3::new(0.0, 0.02, trunk.z * 0.75), head) < 0.05 {
                return if p.y < head.y - 0.02 { LIGHT } else { MAIN };
            }
            if ph.has(SHELL) && p.y > mid.y - 0.01 && ball(p, mid, trunk * Vec3::new(1.45, 1.5, 1.14)) {
                // A crater, for the crab that carries one.
                if ph.latin == "Crust-Crab" && ball(p, mid + Vec3::Y * trunk.y * 1.5, Vec3::new(0.14, 0.09, 0.2)) {
                    return 0;
                }
                let plate = ((p.z * 11.0).floor() + (p.x * 9.0).floor()) as i32;
                return if plate.rem_euclid(2) == 0 { MAIN } else { DARK };
            }
            if ph.has(SPINE) && p.x.abs() < 0.02 && ball(p, mid, trunk * Vec3::new(1.0, 1.6, 1.0)) && (p.z * 16.0).rem_euclid(2.0) < 1.0 {
                return HARD;
            }
            if ball(p, mid, trunk) {
                let vein = ph.has(GLOW) && ((p.z * 14.0).sin() + (p.y * 21.0).sin()) > 1.55;
                return if vein { GLOWS } else if p.y < mid.y - trunk.y * 0.45 { LIGHT } else { MAIN };
            }
            0
        }
        Plan::Golem => {
            let chest = Vec3::new(0.0, stance + 0.24, 0.0);
            // The nursing titan carries a pond in its chest.
            if ph.has(ICE) && ball(p, chest + Vec3::new(0.0, 0.10, 0.13), Vec3::new(0.13, 0.09, 0.09)) {
                return if p.y < chest.y + 0.10 { EYE } else { 0 };
            }
            if ph.has(GARDEN) && brick(p, chest + Vec3::new(0.0, 0.215, 0.0), Vec3::new(0.21, 0.02, 0.12)) {
                return GREEN;
            }
            if brick(mirror, Vec3::new(0.045, stance + 0.52, 0.075), Vec3::new(0.02, 0.018, 0.02)) {
                return if ph.has(GLOW) { GLOWS } else { EYE };
            }
            if brick(p, Vec3::new(0.0, stance + 0.52, 0.0), Vec3::new(0.085, 0.08, 0.08)) {
                return MAIN;
            }
            let arm = rod(mirror, Vec3::new(0.23, stance + 0.38, 0.0), Vec3::new(0.33, stance + 0.02, 0.06));
            if arm < 0.062 || brick(mirror, Vec3::new(0.34, stance - 0.04, 0.07), Vec3::new(0.085, 0.085, 0.085)) {
                return if arm < 0.05 { MAIN } else { DARK };
            }
            if brick(p, chest, Vec3::new(0.22 - (chest.y + 0.2 - p.y) * 0.22, 0.20, 0.13)) {
                let crack = ph.has(GLOW) && ((p.x * 19.0).sin() + (p.y * 23.0).sin()) > 1.5;
                return if crack { GLOWS } else { MAIN };
            }
            0
        }
        Plan::Flyer => {
            // A ray: body, tail, broad still wings (the tips beat separately).
            let h = 0.5;
            if ph.has(FITTED) {
                if let Some(slot) = fitted(ph, p, mirror, glow) {
                    return slot;
                }
            }
            if ph.has(RINGS) {
                return insect_aloft(ph, p, mirror, h);
            }
            if brick(mirror, Vec3::new(0.035, h + 0.035, 0.235), Vec3::splat(0.022)) {
                return EYE;
            }
            if ph.has(EARS) && ball(p, Vec3::new(0.0, h, 0.24), Vec3::new(0.11, 0.11, 0.03)) {
                return LIGHT;
            }
            if ball(p, Vec3::new(0.0, h, 0.03), Vec3::new(0.095, 0.085, 0.25)) {
                return if p.y < h - 0.03 { LIGHT } else { MAIN };
            }
            if (ph.has(TAIL) || !ph.has(LONG)) && rod(p, Vec3::new(0.0, h, -0.15), Vec3::new(0.0, h, -0.49)) < 0.024 {
                return DARK;
            }
            let chord = 0.17 * (1.0 - (p.x.abs() / 0.30).powi(2)).max(0.0);
            if p.x.abs() < 0.28 && (p.y - h).abs() < 0.024 && (p.z - 0.04).abs() < chord {
                let band = (p.x.abs() * 22.0) as i32 % 3 == 0;
                return if band { glow } else { MAIN };
            }
            0
        }
        Plan::Dragon => {
            let h = 0.45;
            let core = Vec3::new(0.0, h, 0.0);
            let skull = Vec3::new(0.0, h + 0.13, 0.41);
            if brick(mirror, skull + Vec3::new(0.035, 0.035, 0.01), Vec3::splat(0.017)) {
                return GLOWS;
            }
            if ph.has(HORN) && rod(mirror, skull + Vec3::new(0.03, 0.04, -0.03), skull + Vec3::new(0.09, 0.11, -0.13)) < 0.017 {
                return HARD;
            }
            if brick(p, skull, Vec3::new(0.05, 0.036, 0.075)) || brick(p, skull + Vec3::new(0.0, -0.012, 0.08), Vec3::new(0.033, 0.024, 0.045)) {
                return MAIN;
            }
            let neck = rod(p, core + Vec3::Z * 0.13, skull - Vec3::Z * 0.05);
            let tail = rod(p, core - Vec3::Z * 0.12, Vec3::new(0.0, h - 0.02, -0.49));
            if ph.has(SPINE) && p.x.abs() < 0.013 && (p.z * 17.0).rem_euclid(2.0) < 1.0 && p.y > h && neck.min(tail) < 0.075 {
                return HARD;
            }
            if neck < 0.043 || tail < 0.052 * (1.0 - (-p.z).max(0.0) * 1.5).max(0.25) {
                return if p.y < h - 0.015 { LIGHT } else { MAIN };
            }
            if ball(p, core, Vec3::new(0.088, 0.095, 0.19)) {
                return if p.y < h - 0.035 { LIGHT } else { MAIN };
            }
            if rod(mirror, core + Vec3::new(0.05, -0.05, -0.05), core + Vec3::new(0.08, -0.17, -0.10)) < 0.025 {
                return DARK;
            }
            0
        }
        Plan::Bird | Plan::Fish | Plan::Squid | Plan::Shrimp | Plan::Slug | Plan::Weaver | Plan::Rotifer => adrift(ph, p, mirror, glow),
        Plan::Jelly if ph.has(FITTED) => medusa(ph, p, mirror, angle, glow),
        Plan::Jelly => {
            let h = 0.62;
            let bell = ball(p, Vec3::new(0.0, h, 0.0), Vec3::new(0.36, 0.34, 0.36));
            let inside = ball(p, Vec3::new(0.0, h - 0.06, 0.0), Vec3::new(0.29, 0.28, 0.29));
            if ph.has(SHELL) && brick(mirror, Vec3::new(0.21, h + 0.06, 0.28), Vec3::new(0.06, 0.05, 0.05)) {
                return EYE;
            }
            if p.y > h - 0.05 && bell && !inside {
                return if (angle * 4.0).sin() > 0.72 { glow } else { MAIN };
            }
            if ball(p, Vec3::new(0.0, h, 0.0), Vec3::new(0.11, 0.10, 0.11)) { glow } else { 0 }
        }
        Plan::Ball => {
            let c = Vec3::new(0.0, 0.5, 0.0);
            let d = p.distance(c);
            if ph.has(SPINE) {
                if d < 0.29 {
                    return if ph.has(GLOW) { GLOWS } else { MAIN };
                }
                let dir = (p - c) / d;
                let near = spots.iter().map(|s| (Vec3::new(s.x, s.y - 0.5, s.z)).normalize_or(Vec3::Y).dot(dir)).fold(-1.0, f32::max);
                return if d < 0.49 && near > 1.0 - 0.012 / (d * d) * 0.12 { HARD } else { 0 };
            }
            if d < 0.47 {
                let groove = ((angle * 5.0).sin() + (p.y * 22.0 + angle.cos() * 3.0).sin()).abs() < 0.32;
                return if ph.has(GLOW) && !groove { GLOWS } else if groove { DARK } else { MAIN };
            }
            0
        }
        Plan::Rings => {
            let c = Vec3::new(0.0, 0.5, 0.0);
            let d = p - c;
            let torus = |major: f32, minor: f32, q: Vec3| (q.x.hypot(q.z) - major).hypot(q.y) < minor;
            if d.length() < 0.10 {
                return glow;
            }
            if torus(0.42, 0.055, d) {
                return if (angle * 6.0).sin() > 0.6 { glow } else { MAIN };
            }
            if ph.has(CRYSTAL) {
                if torus(0.31, 0.03, Vec3::new(d.y, d.x, d.z)) || torus(0.22, 0.028, Vec3::new(d.x, d.z, d.y)) {
                    return glow;
                }
                // Branches that branch again.
                let q = Vec3::new(d.x.abs(), d.y.abs(), d.z.abs());
                let arm = rod(q, Vec3::ZERO, Vec3::new(0.27, 0.27, 0.27)).min(rod(q, Vec3::splat(0.16), Vec3::new(0.33, 0.16, 0.16)));
                return if arm < 0.024 { MAIN } else { 0 };
            }
            if d.y.abs() < 0.03 && r < 0.40 && (angle * 3.0).sin() > 0.55 { DARK } else { 0 }
        }
        Plan::Radial(k) => {
            let turn = std::f32::consts::TAU / f32::from(k);
            let a = (angle.rem_euclid(turn) - turn * 0.5).abs() * r;
            let h = if ph.has(LONG) { 0.42 } else { 0.18 };
            if ball(p, Vec3::new(0.0, h, 0.0), Vec3::new(0.15, 0.11, 0.15)) {
                return if p.y > h + 0.06 { glow } else { MAIN };
            }
            // Each arm arches out and lands on its tip.
            let line = h * (1.0 - (r / 0.48).powi(2)) + 0.02;
            if r < 0.49 && a < 0.055 * (1.15 - r) && (p.y - line).abs() < 0.045 {
                return if ph.has(CRYSTAL) && r > 0.3 { glow } else if a < 0.018 { LIGHT } else { MAIN };
            }
            0
        }
        Plan::Hill => {
            // Rises from the ground: its foot is wider than its crown.
            let grain = 0.03 * (angle * 5.0 + p.y * 9.0).sin() + 0.02 * (angle * 11.0).sin();
            let flat = match ph.latin {
                "Insulazoa" => 0.20,
                "Solaris-Mat" => 0.07,
                _ => 0.0,
            };
            let height = if flat > 0.0 { flat * (1.0 - (r / 0.47).powi(4)) } else { 0.78 * (1.0 - (r + grain) / 0.47).max(0.0).powf(1.25) };
            if ph.has(GLOW) && flat == 0.0 && brick(mirror, Vec3::new(0.10, 0.30, 0.215), Vec3::new(0.045, 0.028, 0.07)) && p.y < height + 0.05 {
                return GLOWS;
            }
            if ph.has(SHELL) && brick(p, Vec3::new(0.0, 0.05, 0.45), Vec3::new(0.05, 0.045, 0.05)) {
                return LIGHT;
            }
            if ph.latin == "Solaris-Mat" {
                let wave = 0.05 + 0.10 * ((p.x * 26.0).sin() * (p.z * 26.0).cos()).max(0.0).powi(3);
                return if r < 0.47 && p.y < wave { if p.y > 0.09 { GLOWS } else { MAIN } } else { 0 };
            }
            if ph.latin == "Genesis-Chimera" && r < 0.035 && p.y < 0.99 || ph.latin == "Genesis-Chimera" && ball(p, Vec3::new(0.0, 0.9, 0.0), Vec3::new(0.15, 0.08, 0.15)) {
                return if r < 0.035 { HARD } else { GREEN };
            }
            if p.y < height {
                return if ph.has(GARDEN) && p.y > height - 0.035 { GREEN } else if p.y > 0.60 { LIGHT } else { MAIN };
            }
            0
        }
        Plan::Monolith => {
            let half = 0.15 * (1.0 - p.y * 0.72);
            if p.x.abs().max(p.z.abs()) > half {
                return 0;
            }
            if ph.has(GLOW) && (p.y * 24.0) as i32 % 5 == 0 { GLOWS } else { MAIN }
        }
        Plan::Mushroom => {
            let cap = 0.72 + if ph.has(HORN) { r * 0.55 } else { -r * r * 0.7 };
            let brim = if ph.size > 4.0 { 0.47 } else { 0.38 };
            if r < brim && (p.y - cap).abs() < 0.075 {
                return if p.y < cap - 0.03 { glow } else if (angle * 3.0 + r * 14.0).sin() > 0.7 { LIGHT } else { MAIN };
            }
            if ph.has(ICE) && p.y < cap && p.y > 0.2 && (r - 0.24).abs() < 0.03 && ((angle * 9.0) as i32 + (p.y * 14.0) as i32) % 2 == 0 {
                return LIGHT;
            }
            if r < 0.06 + (0.12 - p.y).max(0.0) * 0.4 && p.y < cap { HARD } else { 0 }
        }
        Plan::Shelf => {
            for (i, s) in spots.iter().take(5).enumerate() {
                let c = Vec3::new(s.x * 0.45, 0.10 + i as f32 * 0.19, -0.2);
                if ball(p, c, Vec3::new(0.24, 0.05, 0.36 - i as f32 * 0.03)) && p.z > -0.2 {
                    return if p.y > c.y { MAIN } else { LIGHT };
                }
            }
            if r < 0.5 && p.z < -0.17 && p.x.abs() < 0.08 { HARD } else { 0 }
        }
        Plan::Patch => {
            let edge = 0.40 + 0.09 * (angle * 5.0 + u(5) * 6.0).sin();
            if r > edge {
                return 0;
            }
            let bump = if ph.has(GARDEN) || ph.has(FUR) { 0.085 } else { 0.045 };
            if p.y > bump + 0.03 * (p.x * 25.0).sin() * (p.z * 21.0).cos() {
                return 0;
            }
            // Threads over the mat.
            if ((angle * 4.0 + r * 13.0).sin().abs() < 0.22) && ph.has(GLOW) { GLOWS } else if (p.x * 17.0).sin() * (p.z * 15.0).sin() > 0.35 { DARK } else if ph.has(GARDEN) { GREEN } else { MAIN }
        }
        Plan::Tubes => {
            for (i, s) in spots.iter().take(8).enumerate() {
                let at = Vec3::new(s.x * 0.62, 0.0, s.z * 0.62);
                let tall = 0.45 + s.y * 0.5;
                let d = (p.x - at.x).hypot(p.z - at.z);
                if p.y < tall && d < 0.095 {
                    if p.y > tall - 0.14 && d < 0.05 {
                        return 0;
                    }
                    let mouth = p.y > tall - 0.06;
                    return if mouth { glow } else if ph.has(SHELL) && (p.y * 16.0) as i32 % 2 == i as i32 % 2 { DARK } else { MAIN };
                }
            }
            0
        }
        Plan::Crystals => {
            for (i, s) in spots.iter().take(9).enumerate() {
                let foot = Vec3::new(s.x * 0.30, 0.0, s.z * 0.30);
                let tip = Vec3::new(s.x * 0.92, 0.35 + s.y * 0.6, s.z * 0.92);
                if rod(p, foot, tip) < 0.062 * (1.15 - p.y * 0.8) {
                    return if i % 3 == 0 { LIGHT } else if ph.has(GLOW) { GLOWS } else { MAIN };
                }
            }
            if ph.has(ROCK) && ball(p, Vec3::ZERO, Vec3::new(0.34, 0.2, 0.34)) { HARD } else { 0 }
        }
        Plan::Fan => {
            // A flat branching sheet facing forward.
            if ph.latin == "Solar-Goliath" {
                let dish = ball(p, Vec3::new(0.0, 0.72, 0.22), Vec3::new(0.46, 0.27, 0.30)) && !ball(p, Vec3::new(0.0, 0.74, 0.29), Vec3::new(0.44, 0.25, 0.30));
                if dish {
                    return LIGHT;
                }
                if ball(p, Vec3::new(0.0, 0.74, 0.24), Vec3::splat(0.05)) {
                    return GLOWS;
                }
                return if r < 0.10 - p.y * 0.05 && p.y < 0.75 { MAIN } else { 0 };
            }
            if p.z.abs() > 0.05 {
                return 0;
            }
            if p.x.abs() < 0.035 && p.y < 0.8 {
                return HARD;
            }
            for i in 0..5 {
                let y = 0.14 + i as f32 * 0.16;
                let reach = 0.46 - (i as f32 - 1.6).abs() * 0.07;
                let tip = Vec3::new(reach, (y + 0.24).min(0.96), 0.0);
                let near = rod(mirror, Vec3::new(0.0, y, 0.0), tip);
                if near < 0.034 {
                    return if mirror.x > reach - 0.09 { glow } else if ph.has(GARDEN) { GREEN } else { MAIN };
                }
                if near < 0.075 && ph.has(METAL) && ((mirror.x * 22.0) as i32) % 2 == 0 {
                    return HARD;
                }
            }
            0
        }
        Plan::Veil => {
            if p.z.abs() > 0.05 || p.y > 0.98 {
                return 0;
            }
            let strand = (p.x * 13.0).floor();
            let len = 0.35 + 0.6 * ((strand * 2.4 + u(3) * 6.0).sin() * 0.5 + 0.5);
            if p.y > 1.0 - len && ((p.x * 26.0).floor() as i32).rem_euclid(2) == 0 {
                return if p.y < 1.0 - len + 0.08 { glow } else { MAIN };
            }
            0
        }
        Plan::Blob => {
            if ph.has(SHELL) {
                let c = Vec3::new(0.0, 0.36, -0.08);
                let turns = ((p.y - c.y).atan2(p.z - c.z) + p.distance(c) * 22.0).sin();
                if ball(p, c, Vec3::new(0.17, 0.30, 0.30)) {
                    return if turns > 0.75 { glow } else if turns < -0.4 { DARK } else { MAIN };
                }
                if brick(mirror, Vec3::new(0.05, 0.27, 0.38), Vec3::new(0.02, 0.09, 0.02)) {
                    return EYE;
                }
                return if ball(p, Vec3::new(0.0, 0.06, 0.05), Vec3::new(0.13, 0.13, 0.44)) { LIGHT } else { 0 };
            }
            for s in spots.iter().take(6) {
                let c = Vec3::new(s.x * 0.5, 0.0, s.z * 0.5);
                if ball(p, c, Vec3::new(0.22, 0.16 + s.y * 0.32, 0.22)) {
                    let core = ph.has(GLOW) && ball(p, c, Vec3::new(0.17, 0.13 + s.y * 0.27, 0.17)) || (p.x * 23.0).sin() + (p.z * 19.0).sin() > 1.45;
                    return if core { glow } else if ph.has(GARDEN) { GREEN } else { MAIN };
                }
            }
            0
        }
        Plan::Pitcher => {
            let wall = 0.17 + 0.20 * (p.y * 2.6).sin().max(0.0);
            if p.y > 0.86 && p.z < 0.0 && ball(p, Vec3::new(0.0, 0.93, -0.1), Vec3::new(0.33, 0.05, 0.33)) {
                return DARK;
            }
            if p.y > 0.84 || r > wall {
                return 0;
            }
            if r < wall - 0.06 && p.y > 0.10 {
                // The pool inside.
                return if p.y < 0.52 { if ph.has(GLOW) { GLOWS } else { EYE } } else { 0 };
            }
            if p.y > 0.78 { LIGHT } else if (angle * 6.0).sin() > 0.6 { DARK } else { MAIN }
        }
        Plan::Flower => {
            let petals = 0.30 + 0.17 * (angle * 3.0).cos().abs();
            let lift = 0.20 + r * r * 1.1;
            if ph.has(GARDEN) && p.y < 0.05 && r < 0.47 && (angle * 0.5).sin().abs() > 0.12 {
                return GREEN;
            }
            if r < 0.09 && (lift - 0.05..lift + 0.12).contains(&p.y) {
                return glow;
            }
            if r < petals && (p.y - lift).abs() < 0.045 {
                return if r > petals - 0.06 { LIGHT } else { MAIN };
            }
            if r < 0.045 && p.y < lift { GREEN } else { 0 }
        }
        Plan::Cactus => {
            let ribs = 0.115 + 0.018 * (angle * 8.0).cos();
            if r < ribs && p.y < 0.92 {
                return if p.y > 0.86 { LIGHT } else { MAIN };
            }
            let arm = rod(mirror, Vec3::new(0.0, 0.42, 0.0), Vec3::new(0.27, 0.45, 0.0)).min(rod(mirror, Vec3::new(0.27, 0.45, 0.0), Vec3::new(0.27, 0.74, 0.0)));
            if arm < 0.065 {
                return MAIN;
            }
            if r < 0.19 && (p.y * 13.0).fract() < 0.32 && (angle * 8.0).cos() > 0.93 { HARD } else { 0 }
        }
        Plan::Jaw => {
            // Roots or stem; the two shells are limbs and open and close.
            if ph.size > 100.0 {
                let gap = 0.13 + 0.05 * (p.z * 9.0).sin();
                let lip = p.x.abs() - gap;
                if lip < 0.0 || lip > 0.17 || p.z.abs() > 0.48 {
                    return 0;
                }
                if lip < 0.035 && (0.12..0.22).contains(&p.y) && (p.z * 22.0) as i32 % 2 == 0 {
                    return HARD;
                }
                return if p.y < 0.15 - lip * 0.6 { MAIN } else { 0 };
            }
            if ph.has(GARDEN) && r < 0.15 && p.y < 0.55 || r < 0.05 + (0.1 - p.y).max(0.0) && p.y < 0.4 {
                return if ph.has(GARDEN) { HARD } else { GREEN };
            }
            0
        }
        Plan::Vine => {
            if ball(p, Vec3::new(0.0, 0.02, 0.0), Vec3::new(0.10, 0.09, 0.10)) { DARK } else { 0 }
        }
        Plan::Ghost => {
            // The hologram of a person.
            if brick(p, Vec3::new(0.0, 0.88, 0.0), Vec3::new(0.10, 0.10, 0.10)) || brick(p, Vec3::new(0.0, 0.60, 0.0), Vec3::new(0.13, 0.18, 0.08)) {
                return GLOWS;
            }
            if brick(mirror, Vec3::new(0.18, 0.60, 0.0), Vec3::new(0.045, 0.19, 0.06)) || brick(mirror, Vec3::new(0.07, 0.24, 0.0), Vec3::new(0.055, 0.20, 0.07)) {
                return if (p.y * 24.0) as i32 % 3 == 0 { 0 } else { GLOWS };
            }
            0
        }
        Plan::Rosette => {
            for (n, reach, tall, turn) in [(7.0, 0.48, 0.24, 0.0), (5.0, 0.34, 0.52, 0.4), (4.0, 0.20, 0.78, 0.9)] {
                let step = std::f32::consts::TAU / n;
                let a = ((angle + turn).rem_euclid(step) - step * 0.5).abs() * r;
                let u: f32 = r / reach;
                let lift = tall * (u * 2.0).sin().max(0.0) + 0.03;
                if u < 1.0 && a < 0.10 * (1.0 - u * u) + 0.012 && (p.y - lift).abs() < 0.045 {
                    return if u > 0.85 { glow } else if a < 0.02 { DARK } else { MAIN };
                }
            }
            if ball(p, Vec3::ZERO, Vec3::new(0.10, 0.13, 0.10)) { LIGHT } else { 0 }
        }
        Plan::Coral => {
            if rod(p, Vec3::ZERO, Vec3::Y * 0.26) < 0.09 {
                return DARK;
            }
            for (i, s) in spots.iter().take(6).enumerate() {
                let a = i as f32 * 1.047 + s.x;
                let out = Vec3::new(a.cos(), 0.0, a.sin());
                let fork = out * 0.20 + Vec3::Y * (0.40 + s.y * 0.14);
                let ends = [fork + out * 0.16 + Vec3::Y * 0.26, fork + Vec3::new(-out.z, 1.9, out.x) * 0.15];
                if ends.iter().any(|e| ball(p, *e, Vec3::splat(0.058))) {
                    return glow;
                }
                if rod(p, Vec3::Y * 0.20, fork).min(rod(p, fork, ends[0])).min(rod(p, fork, ends[1])) < 0.045 {
                    return MAIN;
                }
            }
            0
        }
        Plan::Plates => {
            for (i, s) in spots.iter().take(4).enumerate() {
                let k = i as f32;
                let (c, wide) = (Vec3::new(s.x * 0.16, 0.16 + k * 0.23, s.z * 0.16), 0.40 - k * 0.075);
                let far = (p.x - c.x).hypot(p.z - c.z);
                if far < wide && (p.y - c.y - far * far * 0.35).abs() < 0.036 {
                    return if far > wide - 0.05 { glow } else if (far * 34.0).sin() > 0.4 { DARK } else { MAIN };
                }
            }
            if r < 0.09 && p.y < 0.86 { HARD } else { 0 }
        }
        Plan::Clam => {
            let c = Vec3::new(0.0, 0.29, -0.04);
            // The gap widens from the hinge at the back.
            let gap = (p.z + 0.38).max(0.0) * 0.16;
            let high = p.y - c.y;
            if ball(p, c, Vec3::new(0.41, 0.28, 0.40)) && high.abs() > gap {
                let rib = (p.x.atan2(p.z + 0.44) * 15.0).sin();
                return if rib > 0.35 { DARK } else if high < 0.0 { LIGHT } else { MAIN };
            }
            if ball(p, c, Vec3::new(0.34, 0.12, 0.34)) { glow } else { 0 }
        }
        Plan::Web => {
            for (i, s) in spots.iter().take(5).enumerate() {
                let a = i as f32 * 1.257 + s.x;
                let foot = Vec3::new(a.cos(), 0.0, a.sin()) * (0.20 + 0.18 * s.y);
                if ball(p, foot + Vec3::Y * (0.10 + 0.12 * s.y), Vec3::splat(0.066)) {
                    return glow;
                }
                if rod(p, foot, foot + Vec3::Y * 0.12) < 0.036 {
                    return LIGHT;
                }
            }
            if p.y > 0.085 || r > 0.49 {
                return 0;
            }
            let ray = (angle * 4.5 + (r * 9.0).sin() * 0.5).sin().abs() * r;
            let ring = ((r + 0.02 * (angle * 5.0).sin()) * 7.0).rem_euclid(1.0);
            if ray < 0.055 { MAIN } else if ring < 0.24 && p.y < 0.045 { DARK } else { 0 }
        }
        Plan::Mound => {
            for (i, s) in spots.iter().take(5).enumerate() {
                let (c, tall) = if i == 0 { (Vec3::ZERO, 0.97) } else { (Vec3::new(s.x * 0.52, 0.0, s.z * 0.52), 0.34 + s.y * 0.36) };
                let far = (p.x - c.x).hypot(p.z - c.z);
                let wide = (if i == 0 { 0.23 } else { 0.15 }) * (1.0 - p.y / tall).max(0.0).powf(0.7) + 0.02 * (p.y * 30.0).sin();
                if p.y < tall && far < wide {
                    let door = p.z > c.z && (p.x - c.x).abs() < 0.035 && (p.y * 5.0).rem_euclid(1.0) < 0.32;
                    return if door { DARK } else if (p.y * 9.0).rem_euclid(1.0) < 0.25 { LIGHT } else { MAIN };
                }
            }
            0
        }
        // Drawn wholly from moving pieces, or built by worldgen.
        Plan::Serpent | Plan::Helix | Plan::Swarm | Plan::Motes | Plan::Tree => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_phylum_has_a_distinct_body_within_budget() {
        let mut shapes = HashMap::new();
        for id in 0..exobio::COUNT as Id {
            let p = exobio::get(id);
            if matches!(p.plan, Plan::Serpent | Plan::Helix | Plan::Swarm | Plan::Motes | Plan::Tree) {
                continue;
            }
            let b = body(id, 0, false);
            let faces = b.faces();
            assert!(!faces.is_empty(), "{} is invisible", p.latin);
            assert!(faces.len() < 9000, "{}: {} faces", p.latin, faces.len());
            assert!(Arc::ptr_eq(&b, &body(id, 3, false)), "bodies are shared");
            let filled = b.voxels.iter().filter(|v| **v != 0).count();
            shapes.entry((filled, faces.len(), p.rgb)).or_insert_with(Vec::new).push(p.latin);
        }
        let twins: Vec<_> = shapes.values().filter(|v| v.len() > 1).collect();
        assert!(twins.is_empty(), "{twins:?}");
    }

    #[test]
    fn arthropods_differ_in_shape_and_not_only_in_colour() {
        let grids: Vec<_> = (exobio::COMPENDIA as Id..exobio::WITH_ARTHROPODS as Id).map(|id| (exobio::get(id), body(id, 0, false))).collect();
        for (i, (p, a)) in grids.iter().enumerate() {
            for (q, b) in &grids[..i] {
                // The number of legs, drawn apart, counts as shape.
                let apart = a.voxels.len() != b.voxels.len() || a.hips.len() != b.hips.len() || a.voxels.iter().zip(&b.voxels).filter(|(x, y)| (**x == 0) != (**y == 0)).count() > 12;
                assert!(apart, "{} looks like {}", p.latin, q.latin);
            }
        }
    }

    /// Same rule for air, abyss and ice, within each body plan.
    #[test]
    fn v14_phyla_of_one_plan_differ_in_shape() {
        let mut twins = Vec::new();
        for a in exobio::WITH_ARTHROPODS as Id..exobio::COUNT as Id {
            let p = exobio::get(a);
            for b in exobio::WITH_ARTHROPODS as Id..a {
                let q = exobio::get(b);
                if p.plan != q.plan {
                    continue;
                }
                if p.plan == Plan::Serpent {
                    // Nothing carved: the features drawn along the body tell them apart.
                    if (p.look ^ q.look) & !(GLOW | ICE | CASTES) == 0 {
                        twins.push((p.name, q.name));
                    }
                    continue;
                }
                let (x, y) = (body(a, 0, false), body(b, 0, false));
                // Threads and long wings are drawn apart.
                let apart = x.voxels.len() != y.voxels.len()
                    || (p.look ^ q.look) & (STREAMERS | if p.plan == Plan::Flyer { LONG } else { 0 }) != 0
                    || x.voxels.iter().zip(&y.voxels).filter(|(x, y)| (**x == 0) != (**y == 0)).count() > 12;
                if !apart {
                    twins.push((p.name, q.name));
                }
            }
        }
        assert!(twins.is_empty(), "{twins:?}");
    }

    #[test]
    fn a_titan_can_be_stood_on_where_it_is_drawn() {
        for name in ["Titanosuchus", "Orovivax", "Insulazoa", "Skywhale-Mega", "Kilopodia"] {
            let b = body(exobio::find(name), 0, false);
            let top = b.top_below(Vec3::new(0.0, 0.99, 0.0)).unwrap_or_else(|| panic!("{name} has no back"));
            assert!(b.solid(Vec3::new(0.0, top - b.cell * 0.5, 0.0)));
            assert!(!b.solid(Vec3::new(0.0, top + b.cell * 0.5, 0.0)));
        }
    }
}
