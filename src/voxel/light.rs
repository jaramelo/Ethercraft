//! Per-voxel light for one chunk, computed by the meshing workers from the 27
//! chunk snapshot. Sky and block light use levels 0..=15 and lose one level
//! per cell, so a 15-cell margin around the chunk holds every relevant source.
use super::{
    block::Voxel,
    chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
    cubesphere::Grid,
};
use crate::{core::math::Vec3d, universe::planet::PlanetGenerator};
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};

const MARGIN: i32 = 15;
const SIZE: i32 = CHUNK_SIZE as i32 + MARGIN * 2 - 2;
const WALL: u8 = 255;
/// Packed value for faces with no field: full sky, no block light.
pub const FULL_SKY: u16 = 0xF000;

pub struct LightField {
    sky: Vec<u8>,
    block: Vec<u8>,
    /// Colour of the block light, see `hue`. One entry when it is all the same.
    hue: Vec<u8>,
}

/// A colour in one byte: 3 bits red, 3 green, 2 blue.
fn hue(rgb: [f32; 3]) -> u8 {
    let level = |c: f32, top: f32| (c.clamp(0.0, 1.0) * top).round() as u8;
    level(rgb[0], 7.0) << 5 | level(rgb[1], 7.0) << 2 | level(rgb[2], 3.0)
}

const fn index(x: i32, y: i32, z: i32) -> usize {
    ((x + MARGIN) + (y + MARGIN) * SIZE + (z + MARGIN) * SIZE * SIZE) as usize
}

fn inside(v: i32) -> bool {
    (-MARGIN..SIZE - MARGIN).contains(&v)
}

impl LightField {
    /// Light of a cell as `sky << 12 | block << 8 | hue`: comparing two still
    /// finds the brighter one.
    pub fn packed(&self, x: i32, y: i32, z: i32) -> u16 {
        if !(inside(x) && inside(y) && inside(z)) {
            return FULL_SKY;
        }
        let i = index(x, y, z);
        let hue = if self.block[i] == 0 { 0 } else { self.hue[i % self.hue.len()] };
        u16::from(self.sky[i]) << 12 | u16::from(self.block[i]) << 8 | u16::from(hue)
    }
}

fn spread(field: &mut [u8], opacity: &[u8], mut queue: VecDeque<usize>) {
    let s = SIZE as usize;
    while let Some(i) = queue.pop_front() {
        let level = field[i];
        if level <= 1 {
            continue;
        }
        for n in [i - 1, i + 1, i - s, i + s, i - s * s, i + s * s] {
            if opacity[n] == WALL {
                continue;
            }
            let next = (level - 1).saturating_sub(opacity[n]);
            if field[n] < next {
                field[n] = next;
                queue.push_back(n);
            }
        }
    }
}

/// Lights of different colours mix where they overlap, by strength.
fn blend(colours: &[([f32; 3], VecDeque<usize>)], block: &[u8], opacity: &[u8]) -> Vec<u8> {
    let mut sum = vec![[0.0_f32; 3]; block.len()];
    for (rgb, cells) in colours {
        let mut own = vec![0_u8; block.len()];
        for &i in cells {
            own[i] = block[i];
        }
        spread(&mut own, opacity, cells.clone());
        for (total, &level) in sum.iter_mut().zip(&own).filter(|(_, level)| **level > 0) {
            let weight = f32::from(level) * f32::from(level);
            for c in 0..3 {
                total[c] += rgb[c] * weight;
            }
        }
    }
    sum.into_iter()
        .map(|rgb| {
            let top = rgb[0].max(rgb[1]).max(rgb[2]).max(1e-6);
            hue(rgb.map(|c| c / top))
        })
        .collect()
}

/// `sample` returns chunk-local voxels (None = not loaded, treated as air) and
/// `open(x, y)` says whether a column reaches the sky above the region.
pub fn compute(
    sample: impl Fn(i32, i32, i32) -> Option<Voxel>,
    open: impl Fn(i32, i32) -> bool,
) -> LightField {
    let total = (SIZE * SIZE * SIZE) as usize;
    let last = SIZE - MARGIN - 1;
    let (mut opacity, mut block) = (vec![WALL; total], vec![0_u8; total]);
    let mut sources = VecDeque::new();
    let mut colours: Vec<([f32; 3], VecDeque<usize>)> = Vec::new();
    for z in -MARGIN + 1..last {
        for y in -MARGIN + 1..last {
            for x in -MARGIN + 1..last {
                let voxel = sample(x, y, z).unwrap_or(Voxel::AIR);
                let i = index(x, y, z);
                opacity[i] = if voxel.is_solid() {
                    WALL
                } else if voxel.is_liquid() {
                    2
                } else {
                    0
                };
                let emission = voxel.emission();
                if emission > 0 {
                    block[i] = emission;
                    sources.push_back(i);
                    let rgb = voxel.glow_rgb();
                    match colours.iter_mut().find(|(c, _)| *c == rgb) {
                        Some((_, cells)) => cells.push_back(i),
                        None => colours.push((rgb, VecDeque::from([i]))),
                    }
                }
            }
        }
    }
    let mut sky = vec![0_u8; total];
    for y in -MARGIN + 1..last {
        for x in -MARGIN + 1..last {
            let mut level = if open(x, y) { 15_u8 } else { 0 };
            for z in (-MARGIN + 1..last).rev() {
                let i = index(x, y, z);
                level = match opacity[i] {
                    WALL => 0,
                    loss => level.saturating_sub(loss),
                };
                sky[i] = level;
            }
        }
    }
    // Only the rim of a lit volume can still brighten a neighbor.
    let s = SIZE as usize;
    let rim: VecDeque<usize> = (0..total)
        .filter(|&i| {
            sky[i] > 1
                && [i - 1, i + 1, i - s, i + s, i - s * s, i + s * s]
                    .iter()
                    .any(|&n| opacity[n] != WALL && sky[n] + 1 < sky[i])
        })
        .collect();
    spread(&mut sky, &opacity, rim);
    spread(&mut block, &opacity, sources);
    let hue = match colours.len() {
        0 => vec![0],
        1 => vec![hue(colours[0].0)],
        _ => blend(&colours, &block, &opacity),
    };
    LightField { sky, block, hue }
}

/// Light field for a chunk, or None when it has nothing to draw.
pub fn for_chunk(
    chunks: &HashMap<ChunkPos, Arc<ChunkData>>,
    pos: ChunkPos,
    grid: Grid,
    generator: &PlanetGenerator,
    radius_m: f64,
) -> Option<LightField> {
    if !chunks.get(&pos)?.voxels().iter().any(|v| v.is_solid()) {
        return None;
    }
    let size = CHUNK_SIZE as i32;
    let mut table: [Option<&ChunkData>; 27] = [None; 27];
    for dz in -1..=1_i64 {
        for dy in -1..=1_i64 {
            for dx in -1..=1_i64 {
                let at = ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz);
                table[((dx + 1) + (dy + 1) * 3 + (dz + 1) * 9) as usize] =
                    chunks.get(&at).map(|c| c.as_ref());
            }
        }
    }
    // Sampled every 8 columns: the terrain field is the expensive part.
    let top = (pos.z * CHUNK_SIZE as i64 + i64::from(size + MARGIN)) as f64;
    let mut tops = [false; 81];
    for j in 0..9 {
        for i in 0..9 {
            let (x, y) = (f64::from(-MARGIN + i * 8), f64::from(-MARGIN + j * 8));
            let d = grid.chunk_point(pos, x, y, 0.0).normalize();
            tops[(j * 9 + i) as usize] =
                top > generator.surface_radius(Vec3d::new(d.x, d.y, d.z), radius_m);
        }
    }
    Some(compute(
        |x, y, z| {
            let (cx, cy, cz) = (x.div_euclid(size), y.div_euclid(size), z.div_euclid(size));
            table[((cx + 1) + (cy + 1) * 3 + (cz + 1) * 9) as usize].map(|chunk| {
                chunk.get(
                    x.rem_euclid(size) as usize,
                    y.rem_euclid(size) as usize,
                    z.rem_euclid(size) as usize,
                )
            })
        },
        |x, y| {
            let column = |v: i32| ((v + MARGIN + 4) / 8).clamp(0, 8);
            tops[(column(y) * 9 + column(x)) as usize]
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lamp() -> Voxel {
        Voxel {
            id: super::super::block::LAMP_ID,
            orientation: 0,
            state_data: 0,
        }
    }

    #[test]
    fn open_columns_are_lit_and_a_roof_casts_darkness() {
        let roofed = |x: i32, y: i32, z: i32| {
            (z == 20 && (0..32).contains(&x) && (0..32).contains(&y)).then_some(Voxel::BASALT)
        };
        let field = compute(roofed, |_, _| true);
        assert_eq!(field.packed(-10, 5, 25) >> 12, 15);
        assert_eq!(field.packed(16, 16, 25) >> 12, 15);
        // Deep under the middle of the roof no side light can reach.
        assert!(field.packed(16, 16, 19) >> 12 < 15);
    }

    #[test]
    fn coloured_lamps_tint_their_side_and_mix_in_between() {
        let lamp = |k: u16| Voxel { id: crate::rendering::building_blocks::LAMP_FIRST + k, orientation: 0, state_data: 0 };
        let dye = |name: &str| crate::rendering::building_blocks::DYES.iter().position(|d| d.0 == name).unwrap() as u16;
        let (red, blue) = (lamp(dye("vermelho")), lamp(dye("azul")));
        let world = |x: i32, y: i32, z: i32| match (x, y, z) {
            (8, 10, 10) => Some(red),
            (18, 10, 10) => Some(blue),
            _ => None,
        };
        let field = compute(world, |_, _| false);
        let rgb = |x: i32| {
            let h = field.packed(x, 10, 10) & 255;
            (h >> 5, h & 3)
        };
        assert!(rgb(9).0 == 7 && rgb(9).1 <= 1, "red side {:?}", rgb(9));
        assert!(rgb(17).1 == 3 && rgb(17).0 <= 3, "blue side {:?}", rgb(17));
        assert!(rgb(13).0 >= 5 && rgb(13).1 >= 2, "both in the middle {:?}", rgb(13));
    }

    #[test]
    fn sealed_columns_get_no_sky() {
        let field = compute(|_, _, _| None, |_, _| false);
        assert_eq!(field.packed(10, 10, 10) >> 12, 0);
    }

    #[test]
    fn lamp_light_fades_one_level_per_cell_and_stops_at_walls() {
        let world = |x: i32, y: i32, z: i32| {
            if (x, y, z) == (10, 10, 10) {
                Some(lamp())
            } else if x == 13 {
                Some(Voxel::BASALT)
            } else {
                None
            }
        };
        let field = compute(world, |_, _| false);
        let level = u16::from(lamp().emission());
        assert_eq!(field.packed(9, 10, 10) >> 8 & 15, level - 1);
        assert_eq!(field.packed(7, 10, 10) >> 8 & 15, level - 3);
        assert_eq!(field.packed(12, 10, 10) >> 8 & 15, level - 2);
        assert_eq!(field.packed(14, 10, 10) >> 8 & 15, 0);
    }
}
