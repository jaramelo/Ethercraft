//! Hydrothermal fields of the deep sea (worldgen v23): chimneys of sulphide
//! over hot rock, each one still smoking. `game::water_fx` gives them heat.
use super::{formation, planet::PlanetGenerator, v10::unit};
use crate::{
    core::{
        math::Vec3d,
        seed::{mix64, spatial_seed},
    },
    rendering::{building_blocks::LAMP_FIRST, spring_blocks::PYRITE},
    voxel::{
        block::{Voxel, COPPER_ORE},
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::{split, Grid},
    },
};
use glam::DVec3;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

const STEP: i64 = 1500;
const REACH: i64 = 46;
/// Least water over a field.
const DEEP: f64 = 38.0;
const SULFUR: u16 = 292;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chimney {
    /// Cells from the middle, and the height of its foot.
    at: (i64, i64),
    foot: i64,
    pub tall: i64,
    wide: f64,
    hash: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub hash: u64,
    face: usize,
    center: (i64, i64),
    pub chimneys: Vec<Chimney>,
    /// Level of the sea over it.
    pub level: f64,
}

impl Field {
    fn position(&self, grid: Grid, x: i64, y: i64, z: i64) -> DVec3 {
        grid.world(self.face, (self.center.0 + x) as f64 + 0.5, (self.center.1 + y) as f64 + 0.5, z as f64 + 0.5)
    }

    /// Mouth of each chimney.
    pub fn mouths(&self, grid: Grid) -> impl Iterator<Item = DVec3> + '_ {
        self.chimneys.iter().map(move |c| self.position(grid, c.at.0, c.at.1, c.foot + c.tall + 1))
    }
}

impl Chimney {
    fn part(&self, x: i64, y: i64, z: i64) -> Option<Voxel> {
        let h = z - self.foot;
        if h < -3 || h > self.tall {
            return None;
        }
        let (dx, dy) = ((x - self.at.0) as f64, (y - self.at.1) as f64);
        let up = h.max(0) as f64 / self.tall as f64;
        let seed = spatial_seed(self.hash, 0x4348_494d, x, y, z);
        // A wide foot, a neck, and ledges where it has grown sideways.
        let ledge = if mix64(self.hash ^ (h / 3) as u64) % 4 == 0 { 0.8 } else { 0.0 };
        let r = self.wide * (1.0 - up * 0.62) + 2.2 * (1.0 - up * 5.0).max(0.0) + ledge + unit(seed, 1) * 0.6;
        let d = (dx * dx + dy * dy).sqrt();
        if d > r {
            return None;
        }
        let id = if d < 0.6 {
            LAMP_FIRST + 6
        } else {
            match seed >> 20 & 15 {
                0..=2 => SULFUR,
                3 | 4 => PYRITE,
                5 => COPPER_ORE,
                _ => Voxel::SCORCHED_BASALT.id,
            }
        };
        Some(Voxel { id, orientation: 0, state_data: 0 })
    }
}

fn site(generator: &PlanetGenerator, radius: f64, face: usize, sx: i64, sy: i64) -> Option<Arc<Field>> {
    type Key = (u64, u64, usize, i64, i64);
    static KNOWN: OnceLock<Mutex<HashMap<Key, Option<Arc<Field>>>>> = OnceLock::new();
    let hash = spatial_seed(generator.seed(), 0x5645_4e54, face as i64, sx, sy);
    if hash % 100 >= 55 {
        return None;
    }
    let key = (generator.seed(), radius.to_bits(), face, sx, sy);
    let known = KNOWN.get_or_init(Default::default);
    if let Some(hit) = known.lock().ok().and_then(|k| k.get(&key).cloned()) {
        return hit;
    }
    let found = resolve(generator, radius, face, (sx, sy), hash).map(Arc::new);
    if let Ok(mut k) = known.lock() {
        if k.len() >= 4096 {
            k.clear();
        }
        k.insert(key, found.clone());
    }
    found
}

fn resolve(generator: &PlanetGenerator, radius: f64, face: usize, (sx, sy): (i64, i64), hash: u64) -> Option<Field> {
    let grid = Grid::new(radius);
    let edge = grid.chunks_per_edge() * CHUNK_SIZE as i64;
    let span = (STEP - 2 * REACH) as u64;
    let a = sx * STEP + REACH + ((hash >> 8) % span) as i64;
    let b = sy * STEP + REACH + ((hash >> 32) % span) as i64;
    if a < REACH || b < REACH || a >= edge - REACH || b >= edge - REACH {
        return None;
    }
    let bed = |x: i64, y: i64| {
        let p = grid.world(face, (a + x) as f64 + 0.5, (b + y) as f64 + 0.5, radius);
        let up = p.normalize();
        let c = generator.column(Vec3d::new(up.x, up.y, up.z), radius);
        // Water only: no smoker under methane.
        c.liquid().filter(|(id, l)| grid.owner(p) == face && *id == crate::universe::liquid::LIQUID_BASE && l - c.ground() > DEEP).map(|(_, l)| (c.ground(), l))
    };
    let (_, level) = bed(0, 0)?;
    let chimneys: Vec<Chimney> = (0..9 + hash % 9).filter_map(|k| {
        let h = mix64(hash ^ k << 50 ^ 0x43);
        let (far, turn) = (unit(h, 1).sqrt() * 36.0, unit(h, 2) * std::f64::consts::TAU);
        let at = ((turn.cos() * far) as i64, (turn.sin() * far) as i64);
        let (ground, _) = bed(at.0, at.1)?;
        Some(Chimney { at, foot: (ground - 0.5).floor() as i64, tall: 5 + (h >> 40) as i64 % 15, wide: 1.6 + unit(h, 3) * 1.8, hash: h })
    }).collect();
    (chimneys.len() > 3).then_some(Field { hash, face, center: (a, b), chimneys, level })
}

pub fn near(generator: &PlanetGenerator, radius: f64, from: DVec3, reach_m: f64) -> Vec<Arc<Field>> {
    if from == DVec3::ZERO || !formation::v23(generator.seed()) || generator.sea().is_none_or(|(id, _)| id != crate::universe::liquid::LIQUID_BASE) {
        return Vec::new();
    }
    let grid = Grid::new(radius);
    let q = grid.locate(from);
    let (ca, cb) = (q.a as i64, q.b as i64);
    let reach = reach_m.ceil() as i64;
    let far = |f: &Field| (((f.center.0 - ca).pow(2) + (f.center.1 - cb).pow(2)) as f64).sqrt();
    let mut out = Vec::new();
    for sx in (ca - reach).div_euclid(STEP)..=(ca + reach).div_euclid(STEP) {
        for sy in (cb - reach).div_euclid(STEP)..=(cb + reach).div_euclid(STEP) {
            out.extend(site(generator, radius, q.face, sx, sy).filter(|f| far(f) <= reach_m));
        }
    }
    out.sort_by(|a, b| far(a).total_cmp(&far(b)));
    out
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if !formation::v23(generator.seed()) {
        return;
    }
    let grid = Grid::new(radius);
    let size = CHUNK_SIZE as i64;
    let (face, chunk_a) = split(pos.x);
    for f in near(generator, radius, grid.chunk_center(pos), REACH as f64 + 24.0) {
        if f.face != face {
            continue;
        }
        let (ox, oy, oz) = (chunk_a * size - f.center.0, pos.y * size - f.center.1, pos.z * size);
        for c in &f.chimneys {
            for x in 0..size {
                for y in 0..size {
                    if (ox + x - c.at.0).abs() > 7 || (oy + y - c.at.1).abs() > 7 {
                        continue;
                    }
                    for z in 0..size {
                        if let Some(v) = c.part(ox + x, oy + y, oz + z) {
                            chunk.set(x as usize, y as usize, z as usize, v);
                        }
                    }
                }
            }
        }
    }
}

pub fn closest(generator: &PlanetGenerator, radius: f64, from: DVec3) -> Option<Arc<Field>> {
    if !formation::v23(generator.seed()) || generator.sea().is_none_or(|(id, _)| id != crate::universe::liquid::LIQUID_BASE) {
        return None;
    }
    let up = from.normalize();
    let (east, north) = super::v10::frame(up);
    (0..500).find_map(|i| {
        let (r, turn) = (f64::from(i).sqrt() * 2600.0, f64::from(i) * 2.399_963);
        let p = (up * radius + (east * turn.cos() + north * turn.sin()) * r).normalize() * radius;
        near(generator, radius, p, 2000.0).into_iter().next()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chimneys_stand_on_the_sea_bed() {
        let mut found = 0;
        for p in crate::universe::metropolis::tests::worlds().take(12) {
            let g = PlanetGenerator::new(p.seed);
            let Some(f) = closest(&g, p.radius_m, DVec3::X) else { continue };
            found += 1;
            let grid = Grid::new(p.radius_m);
            let c = f.chimneys[0];
            let (pos, [x, y, z]) = grid.cell(f.position(grid, c.at.0, c.at.1, c.foot + 2));
            let chunk = ChunkData::generate(pos, &g, p.radius_m);
            assert_eq!(chunk.get(x.into(), y.into(), z.into()).id, LAMP_FIRST + 6);
            assert!(f.mouths(grid).all(|m| m.length() < f.level - 10.0));
        }
        println!("VENTS on {found} of 12 worlds");
        assert!(found >= 2);
    }
}
