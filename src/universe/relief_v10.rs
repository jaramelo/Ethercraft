//! Worldgen v10 · relief shapes. Same amplitude as v9, new forms: fjords,
//! tepuis and mesas, star and barchan dune fields, hoodoos, stepped canyons and
//! natural arches; power-law craters; hydric, aeolian, glacial and coastal
//! erosion. Every helper is a pure function of seed and position.
use super::v10::{frame, noise, on, own_cell, smooth, unit, Feature};
use crate::core::seed::mix64;
use glam::DVec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    Fjord,
    Tepui,
    Dunes,
    Hoodoos,
    SteppedCanyon,
    Arches,
}

impl Form {
    pub const ALL: [Form; 6] = [Form::Fjord, Form::Tepui, Form::Dunes, Form::Hoodoos, Form::SteppedCanyon, Form::Arches];
    pub const fn label(self) -> &'static str {
        match self {
            Form::Fjord => "fiorde",
            Form::Tepui => "tepui",
            Form::Dunes => "campo de dunas",
            Form::Hoodoos => "campo de hoodoos",
            Form::SteppedCanyon => "cânion em degraus",
            Form::Arches => "arcos de rocha",
        }
    }
}

fn sea_level(class: u8) -> Option<f64> {
    super::planet_class::sea_of(class).map(|s| s.1)
}

/// Forms this world can hold, in a seeded order (regions cycle through it).
pub fn forms(seed: u64) -> Vec<Form> {
    let class = super::planet_class::class_of(seed).id;
    if matches!(class, 41 | 42) || !on(seed, Feature::Relief) {
        return Vec::new();
    }
    let mut v: Vec<Form> = Form::ALL
        .into_iter()
        .filter(|f| *f != Form::Fjord || sea_level(class).is_some())
        .collect();
    // Seeded shuffle so neighbouring worlds differ in their mix.
    for i in (1..v.len()).rev() {
        let j = (mix64(seed ^ 0x464f_524d ^ i as u64) % (i as u64 + 1)) as usize;
        v.swap(i, j);
    }
    v
}

/// Dominant form here and its strength 0..1 (0 at region borders, so the
/// transitions are continuous). Regions are ~3 km across; a third of the
/// land keeps the plain v9 relief.
pub fn form_at(seed: u64, p: DVec3) -> Option<(Form, f64)> {
    let list = forms(seed);
    if list.is_empty() {
        return None;
    }
    let gate = noise(seed, 0x4741_5445, p, 1.0 / 2600.0);
    let presence = smooth(-0.15, 0.1, gate);
    if presence <= 0.0 {
        return None;
    }
    let s = (noise(seed, 0x5345_4c46, p, 1.0 / 3400.0) * 0.5 + 0.5).clamp(0.0, 0.9999) * list.len() as f64;
    let band = s.fract();
    let edge = smooth(0.0, 0.18, band) * smooth(1.0, 0.82, band);
    Some((list[s as usize], edge * presence))
}

fn ridged(seed: u64, domain: u64, p: DVec3, scale: f64) -> f64 {
    1.0 - noise(seed, domain, p, scale).abs()
}

fn fjord(seed: u64, p: DVec3, relief: f64, sea: f64, k: f64) -> f64 {
    let channel = smooth(0.90, 0.975, ridged(seed, 0x464a_4f52, p, 1.0 / 750.0));
    let land = smooth(sea + 320.0, sea + 160.0, relief) * smooth(sea - 40.0, sea, relief);
    let floor = sea - 25.0 - 35.0 * channel;
    relief + (floor - relief).min(0.0) * channel * land * k
}

fn tepui(seed: u64, p: DVec3, relief: f64, k: f64) -> f64 {
    let m = noise(seed, 0x5445_5055, p, 1.0 / 640.0);
    let top = 70.0 + unit(seed, 0x544f_50) * 70.0 + noise(seed, 0x5450, p, 1.0 / 90.0) * 3.0;
    let wall = smooth(0.22, 0.26, m);
    let cap = relief.max(0.0) * 0.25 + top;
    relief + (cap - relief).max(0.0) * wall * k
}

fn dunes(seed: u64, p: DVec3, radius: f64, k: f64) -> f64 {
    let up = p.normalize();
    let w = super::climate_v10::wind(seed, up, 0.0);
    let (east, north) = frame(up);
    // Linear dunes across the wind.
    let along = p.dot(w);
    let linear = (along / 46.0 + noise(seed, 0x4c49_4e45, p, 1.0 / 120.0) * 2.0).sin().abs().powf(1.6) * 6.0;
    let mut h = linear;
    // Star dunes: radial arms around a peak.
    if let Some(c) = own_cell(seed, 0x5354_4152, p, radius, 280.0, 95.0) {
        if unit(c.hash, 7) < 0.45 {
            let d = p - c.center;
            let r = (d - up * d.dot(up)).length();
            let r0 = 55.0 + unit(c.hash, 4) * 35.0;
            if r < r0 {
                let theta = d.dot(north).atan2(d.dot(east));
                let arms = 3.0 + (c.hash % 3) as f64;
                let arm = 0.55 + 0.45 * (arms * theta + unit(c.hash, 5) * 6.0).cos();
                h += (22.0 + unit(c.hash, 6) * 10.0) * (1.0 - r / r0).powf(1.4) * arm;
            }
        }
    }
    // Barchans: crescents with horns pointing downwind.
    if let Some(c) = own_cell(seed, 0x4241_5243, p, radius, 170.0, 60.0) {
        if unit(c.hash, 7) < 0.5 {
            let d = p - c.center;
            let x = d.dot(w);
            let y = (d - w * x - up * d.dot(up)).length();
            let r0 = 38.0 + unit(c.hash, 4) * 20.0;
            let back = ((x + r0 * 0.35).powi(2) + y * y).sqrt();
            let body = (1.0 - (x * x + y * y).sqrt() / r0).max(0.0);
            let hollow = (1.0 - back / (r0 * 0.75)).max(0.0);
            h += (body.powf(0.8) - hollow * 1.1).max(0.0) * 14.0;
        }
    }
    h * k
}

fn hoodoos(seed: u64, p: DVec3, radius: f64, relief: f64, k: f64) -> f64 {
    let base = relief - 9.0 * k;
    let Some(c) = own_cell(seed, 0x484f_4f44, p, radius, 36.0, 10.0) else {
        return base;
    };
    if unit(c.hash, 7) > 0.6 * k {
        return base;
    }
    let up = p.normalize();
    let d = p - c.center;
    let r = (d - up * d.dot(up)).length();
    let r0 = 3.0 + unit(c.hash, 4) * 6.0;
    let height = 10.0 + unit(c.hash, 5) * 20.0;
    // Narrow waist under a wider cap, like real hoodoos.
    let shaft = smooth(r0, r0 * 0.55, r);
    base + height * shaft
}

fn stepped_canyon(seed: u64, p: DVec3, relief: f64, k: f64) -> f64 {
    let c = smooth(0.82, 0.95, ridged(seed, 0x4341_4e59, p, 1.0 / 950.0));
    let depth = 130.0 * c * k;
    if depth <= 0.0 {
        return relief;
    }
    let step = 12.0 + unit(seed, 0x5354_4550) * 8.0;
    let terraced = (depth / step).floor() * step + smooth(0.7, 1.0, (depth / step).fract()) * step;
    relief - terraced
}

/// Power-law craters on thin-air worlds: many small, few giant.
pub fn craters(seed: u64, p: DVec3, radius: f64) -> f64 {
    let class = super::planet_class::class_of(seed);
    if !on(seed, Feature::Relief) || !(class.max_atm < 0.05 || super::planet_class::cratered(class.id)) {
        return 0.0;
    }
    let up = p.normalize();
    let mut total = 0.0;
    for (level, (cell, margin, rmin, rmax, occupancy)) in
        [(170.0, 45.0, 8.0, 40.0, 0.55), (1100.0, 280.0, 60.0, 260.0, 0.4), (7200.0, 1000.0, 400.0, 900.0, 0.3)]
            .into_iter()
            .enumerate()
    {
        let Some(c) = own_cell(seed, 0x4352_5430 + level as u64, p, radius, cell, margin) else {
            continue;
        };
        if unit(c.hash, 7) > occupancy {
            continue;
        }
        let r0 = rmin + unit(c.hash, 4).powi(2) * (rmax - rmin);
        let d = p - c.center;
        let x = (d - up * d.dot(up)).length() / r0;
        if x < 1.0 {
            total -= r0 * 0.2 * (1.0 - x * x);
        }
        if x < 1.4 {
            total += r0 * 0.06 * (-((x - 1.0) / 0.18).powi(2)).exp();
        }
    }
    total
}

/// Four erosions, each where its agent exists.
fn erosion(seed: u64, class: u8, p: DVec3, relief: f64, planet_k: f64) -> f64 {
    let up = p.normalize();
    let wet = sea_level(class).is_some() || super::ecology::biosphere(seed);
    let arid = super::climate_v10::aridity(seed, up, wet);
    let frozen = super::climate_v10::frozen(seed, planet_k, up, relief);
    let mut r = relief;
    // Hydric: gullies cut into high ground on wet worlds.
    if wet && r > 30.0 {
        let gully = smooth(0.9, 0.985, ridged(seed, 0x4755_4c4c, p, 1.0 / 220.0));
        r -= gully * 7.0 * (1.0 - arid) * smooth(30.0, 90.0, r);
    }
    // Aeolian: yardangs streaked along the wind on dry ground.
    if arid > 0.6 {
        let w = super::climate_v10::wind(seed, up, 0.0);
        let streak = p - w * p.dot(w) * 0.88;
        r += (noise(seed, 0x5941_5244, streak, 1.0 / 35.0).abs() * 7.0 - 2.5) * smooth(0.6, 0.85, arid);
    }
    // Glacial: ice rounds the peaks into U-shaped troughs.
    if frozen > 0.3 && r > 110.0 {
        r = 110.0 + (r - 110.0) * (1.0 - 0.35 * frozen);
    }
    // Coastal: wave-cut platforms and cliffs at the shoreline.
    if let Some(sea) = sea_level(class) {
        let platform = smooth(sea - 6.0, sea - 2.0, r) * smooth(sea + 9.0, sea + 5.0, r);
        r += (sea + 1.5 - r) * platform * 0.85;
        if noise(seed, 0x434c_4946, p, 1.0 / 400.0) > 0.0 {
            r += smooth(sea + 5.0, sea + 9.0, r) * smooth(sea + 40.0, sea + 25.0, r) * 16.0;
        }
    }
    r
}

/// Reshape the v9 relief at a reference-sphere point (metres above datum).
pub fn reshape(seed: u64, class: u8, p: DVec3, radius: f64, relief: f64) -> f64 {
    if !on(seed, Feature::Relief) || matches!(class, 41 | 42) {
        return relief + super::tectonics::relief(seed, p, radius);
    }
    let planet_k = super::formation::temperature(seed).unwrap_or(280.0);
    let mut r = relief + super::hydrology_v10::continent_shift(seed) * f64::from(u8::from(sea_level(class).is_some()));
    if let Some((form, k)) = form_at(seed, p) {
        r = match form {
            Form::Fjord => fjord(seed, p, r, sea_level(class).unwrap_or(0.0), k),
            Form::Tepui => tepui(seed, p, r, k),
            Form::Dunes => r * (1.0 - 0.5 * k) + dunes(seed, p, radius, k),
            Form::Hoodoos => hoodoos(seed, p, radius, r, k),
            Form::SteppedCanyon => stepped_canyon(seed, p, r, k),
            Form::Arches => r - 4.0 * k,
        };
    }
    r = erosion(seed, class, p, r, planet_k);
    r + craters(seed, p, radius) + super::tectonics::relief(seed, p, radius)
}

// —— natural arches (overhangs cannot live in a height field) ——

#[derive(Clone, Copy, Debug)]
pub struct Arch {
    pub base: DVec3,
    pub axis: DVec3,
    pub span: f64,
    pub thickness: f64,
    pub width: f64,
    pub block: u16,
}

pub fn arch_near(seed: u64, p: DVec3, radius: f64) -> Option<Arch> {
    let c = own_cell(seed, 0x4152_4348, p, radius, 320.0, 70.0)?;
    let (form, k) = form_at(seed, c.center)?;
    if form != Form::Arches || k < 0.3 || unit(c.hash, 7) > 0.55 {
        return None;
    }
    let up = c.center.normalize();
    let (east, north) = frame(up);
    let a = unit(c.hash, 3) * std::f64::consts::TAU;
    let rocks = [super::geology::SANDSTONE, super::geology::GRANITE, 1, super::geology::LIMESTONE];
    Some(Arch {
        base: c.center,
        axis: east * a.cos() + north * a.sin(),
        span: 18.0 + unit(c.hash, 4) * 30.0,
        thickness: 3.0 + unit(c.hash, 5) * 3.0,
        width: 3.0 + unit(c.hash, 6) * 4.0,
        block: rocks[(c.hash % 4) as usize],
    })
}

impl Arch {
    /// Solid at `p`, given the ground radius under the arch centre.
    pub fn solid(&self, p: DVec3, ground: f64) -> bool {
        let up = self.base.normalize();
        let origin = up * (ground - 2.0);
        let d = p - origin;
        let x = d.dot(self.axis);
        let y = d.dot(up);
        let z = (d - self.axis * x - up * y).length();
        let r = self.span * 0.5;
        y >= 0.0 && z < self.width * (1.0 - 0.25 * (y / (r + self.thickness)).clamp(0.0, 1.0))
            && ((x * x + y * y).sqrt() - r).abs() < self.thickness * 0.5
    }
}

pub fn stamp_arches(
    chunk: &mut crate::voxel::chunk::ChunkData,
    pos: crate::voxel::chunk::ChunkPos,
    generator: &super::planet::PlanetGenerator,
    radius: f64,
) {
    let seed = generator.seed();
    if !on(seed, Feature::Relief) || radius <= 400.0 {
        return;
    }
    use crate::voxel::chunk::CHUNK_SIZE;
    let grid = crate::voxel::cubesphere::Grid::new(radius);
    let center = grid.chunk_center(pos);
    let up = center.normalize();
    let Some(arch) = arch_near(seed, up * radius, radius) else {
        return;
    };
    let reach = arch.span * 0.5 + arch.thickness + CHUNK_SIZE as f64;
    let ground = generator.surface_radius(
        crate::core::math::Vec3d::new(arch.base.x, arch.base.y, arch.base.z),
        radius,
    );
    let top = ground + arch.span * 0.5 + arch.thickness;
    let r = center.length();
    let lateral = (center.normalize() - arch.base.normalize()).length() * radius;
    if lateral > reach || r < ground - CHUNK_SIZE as f64 * 1.5 || r > top + CHUNK_SIZE as f64 {
        return;
    }
    let solid = crate::voxel::block::Voxel { id: arch.block, orientation: 0, state_data: 0 };
    for y in 0..CHUNK_SIZE {
        for x in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                let p = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                if arch.solid(p, ground) {
                    chunk.set(x, y, z, solid);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::formation::V10_MARKER;

    #[test]
    fn v10_terrain_uses_the_new_relief_and_is_deterministic() {
        use crate::core::math::Vec3d;
        use crate::universe::planet::PlanetGenerator;
        let seed = V10_MARKER | (2 << 40) | (288 << 28) | 0x51;
        let radius = 2_000_000.0;
        let (a, b) = (PlanetGenerator::new(seed), PlanetGenerator::new(seed));
        let mut changed = 0;
        for k in 0..400 {
            let t = k as f64 * 0.113;
            let d = Vec3d::new(t.cos(), (t * 1.3).sin(), t.sin());
            let ra = a.macro_surface_radius(d, radius);
            assert_eq!(ra.to_bits(), b.macro_surface_radius(d, radius).to_bits());
            let n = glam::DVec3::new(d.x, d.y, d.z).normalize() * radius;
            if (reshape(seed, 2, n, radius, 0.0)).abs() > 0.5 {
                changed += 1;
            }
            assert!((ra - radius).abs() < 2_000.0, "relief out of range: {}", ra - radius);
        }
        assert!(changed > 0, "v10 relief left the terrain untouched");
    }

    #[test]
    fn all_six_forms_appear_in_a_200_planet_sample() {
        let mut seen = std::collections::HashSet::new();
        for i in 0..200u64 {
            let class = [1u64, 2, 15, 4, 22][(i % 5) as usize];
            let seed = V10_MARKER | (class << 40) | (288 << 28) | mix64(i) & 0x0fff_ffff;
            for k in 0..60 {
                let a = k as f64 * 0.37;
                let p = DVec3::new(a.cos(), (a * 1.7).sin(), a.sin()).normalize() * 2_000_000.0;
                if let Some((f, s)) = form_at(seed, p) {
                    if s > 0.2 {
                        seen.insert(f);
                    }
                }
            }
        }
        assert_eq!(seen.len(), 6, "{seen:?}");
    }

    #[test]
    fn reshaped_relief_is_continuous_and_bounded() {
        let seed = V10_MARKER | (2 << 40) | (288 << 28) | 0x9;
        let r = 2_000_000.0;
        let mut prev: Option<f64> = None;
        for i in 0..40_000 {
            let a = i as f64 * 0.5 / r;
            let p = DVec3::new(a.cos(), 0.2, a.sin()).normalize() * r;
            let h = reshape(seed, 2, p, r, 50.0);
            assert!(h.is_finite() && h > -700.0 && h < 700.0, "{h}");
            if let Some(q) = prev {
                assert!((h - q).abs() < 40.0, "jump {q} -> {h} at {i}");
            }
            prev = Some(h);
        }
    }

    #[test]
    fn arches_have_an_opening_under_the_span() {
        let a = Arch { base: DVec3::Z * 1000.0, axis: DVec3::X, span: 30.0, thickness: 4.0, width: 4.0, block: 1 };
        let ground = 1000.0;
        assert!(!a.solid(DVec3::new(0.0, 0.0, ground + 4.0), ground), "opening must be open");
        assert!(a.solid(DVec3::new(0.0, 0.0, ground - 2.0 + 15.0), ground), "keystone");
        assert!(a.solid(DVec3::new(15.0, 0.0, ground - 1.0), ground), "leg");
    }
}
