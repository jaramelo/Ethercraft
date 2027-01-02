use super::block::Voxel;
use crate::{core::math::Vec3d, universe::planet::PlanetGenerator};

pub const CHUNK_SIZE: usize = 32;
const CHUNK_SIZE_BITS: u32 = CHUNK_SIZE.trailing_zeros();
const CHUNK_MASK: usize = CHUNK_SIZE - 1;
pub const CHUNK_VOLUME: usize = CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE;
pub const VOXEL_SIZE_M: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct ChunkPos {
    pub x: i64,
    pub y: i64,
    pub z: i64,
}

impl ChunkPos {
    pub const fn new(x: i64, y: i64, z: i64) -> Self {
        Self { x, y, z }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkData {
    /// Flat, single-allocation buffer in x-major linear order (see [`index`]).
    voxels: Box<[Voxel; CHUNK_VOLUME]>,
}

impl ChunkData {
    pub fn empty() -> Self {
        Self {
            voxels: Box::new([Voxel::AIR; CHUNK_VOLUME]),
        }
    }

    /// Bitwise index into the flat buffer: 32 is a power of two, so the hot
    /// path is two shifts and two ands — no division or modulo.
    #[inline]
    pub const fn index(x: usize, y: usize, z: usize) -> usize {
        x & CHUNK_MASK
            | (y & CHUNK_MASK) << CHUNK_SIZE_BITS
            | (z & CHUNK_MASK) << (2 * CHUNK_SIZE_BITS)
    }

    pub fn get(&self, x: usize, y: usize, z: usize) -> Voxel {
        self.voxels[Self::index(x, y, z)]
    }

    pub fn set(&mut self, x: usize, y: usize, z: usize, voxel: Voxel) {
        self.voxels[Self::index(x, y, z)] = voxel;
    }

    pub fn voxels(&self) -> &[Voxel] {
        &self.voxels[..]
    }

    #[allow(clippy::needless_range_loop)]
    pub fn generate(pos: ChunkPos, generator: &PlanetGenerator, radius_m: f64) -> Self {
        let mut chunk = Self::empty();
        if matches!(
            crate::universe::planet_class::class_of(generator.seed()).id,
            41 | 42
        ) {
            return chunk;
        }
        let grid = super::cubesphere::Grid::new(radius_m);
        let base = pos.z as f64 * CHUNK_SIZE as f64;
        let smooth = crate::universe::formation::geology(generator.seed());
        // Columns past the patch seam belong to the neighboring patch.
        let mut owned = [[true; CHUNK_SIZE]; CHUNK_SIZE];
        for (y, row) in owned.iter_mut().enumerate() {
            for (x, cell) in row.iter_mut().enumerate() {
                *cell = grid.owns_column(pos, x as f64 + 0.5, y as f64 + 0.5);
            }
        }
        let modern = crate::universe::formation::modern(generator.seed());
        let columns = modern.then(|| column_cache::get(pos, generator, radius_m, &grid, &owned));
        for y in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                if !owned[y][x] {
                    continue;
                }
                // Columns are radial: one direction serves all 32 shells.
                let d = grid
                    .chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, 0.0)
                    .normalize();
                let column = columns.as_ref().and_then(|c| c[y * CHUNK_SIZE + x].as_ref());
                // Full metre cubes are the default. Quarter slabs occur only
                // in sparse, coherent 3D patches, never as a planet-wide skin.
                let slab_patch = smooth
                    && crate::universe::planet::value_noise(
                        generator.seed(),
                        0x534c_4142,
                        Vec3d::new(d.x * radius_m, d.y * radius_m, d.z * radius_m),
                        1.0 / 96.0,
                    ) > 0.65;
                for z in 0..CHUNK_SIZE {
                    let r = (base + z as f64 + 0.5) * VOXEL_SIZE_M;
                    let world = Vec3d::new(d.x * r, d.y * r, d.z * r);
                    let mut voxel = column.map_or_else(
                        || generator.sample_voxel(world, radius_m),
                        |column| generator.voxel_in_column(world, radius_m, column),
                    );
                    // A few gentle patches retain quarter-block detail.
                    if let Some(column) = column.filter(|c| slab_patch && !c.snowy()) {
                        let low = (base + z as f64) * VOXEL_SIZE_M;
                        let f = (column.ground() - low) / VOXEL_SIZE_M;
                        if (0.0..1.0).contains(&f) {
                            let q = (f * 4.0).round() as u8;
                            if q == 0 && voxel.is_solid() {
                                voxel = Voxel::AIR;
                            } else if (1..4).contains(&q)
                                && (voxel.is_solid() || voxel == Voxel::AIR)
                            {
                                let id = if voxel.is_solid() {
                                    voxel.id
                                } else {
                                    // A slab grown over air copies the block right below it.
                                    let s = r - VOXEL_SIZE_M;
                                    let under = generator.voxel_in_column(
                                        Vec3d::new(d.x * s, d.y * s, d.z * s),
                                        radius_m,
                                        column,
                                    );
                                    if under.is_solid() {
                                        under.id
                                    } else {
                                        column.surface_block()
                                    }
                                };
                                voxel = Voxel {
                                    id,
                                    orientation: 0,
                                    state_data: 0,
                                }
                                .with_quarters(q);
                            }
                        }
                    }
                    chunk.set(x, y, z, voxel);
                }
            }
        }
        crate::universe::formations::stamp(&mut chunk, pos, generator, radius_m);
        // v8 lifeless worlds only; a no-op (single seed check) everywhere else.
        crate::universe::minerals::stamp(&mut chunk, pos, generator, radius_m);
        crate::universe::vegetation::stamp(&mut chunk, pos, generator, radius_m);
        crate::universe::ruins::stamp(&mut chunk, pos, generator, radius_m);
        crate::universe::wonders::stamp(&mut chunk, pos, generator, radius_m);
        // v9 natural wonders (data catalog); a seed check elsewhere.
        crate::universe::landmarks_v9::stamp(&mut chunk, pos, generator, radius_m);
        // v9 modular ruins (room catalog); a seed check elsewhere.
        crate::universe::ruins_v9::stamp(&mut chunk, pos, generator, radius_m);
        // v10 arches, jigsaw sites, ships and monuments; a seed check elsewhere.
        crate::universe::relief_v10::stamp_arches(&mut chunk, pos, generator, radius_m);
        crate::universe::structures_v10::stamp(&mut chunk, pos, generator, radius_m);
        // v12 world-trees; a seed check elsewhere.
        crate::universe::megaslots::stamp(&mut chunk, pos, generator, radius_m);
        crate::universe::caves::decorate_chunk(&mut chunk, pos, generator, radius_m);
        // v15 nests of the social animals, dug after the caves were dressed; a
        // seed check elsewhere.
        crate::universe::builders::stamp(&mut chunk, pos, generator, radius_m);
        // v16 columns and hollow mountains of basalt; a seed check elsewhere.
        crate::universe::resonance::stamp(&mut chunk, pos, generator, radius_m);
        // v18 abandoned gardens; a seed check elsewhere.
        crate::universe::terragarden::stamp(&mut chunk, pos, generator, radius_m);
        // v19 hills made of cities; a seed check elsewhere.
        crate::universe::tell::stamp(&mut chunk, pos, generator, radius_m);
        // v20 magnetic mountains; a seed check elsewhere.
        crate::universe::lodestone::stamp(&mut chunk, pos, generator, radius_m);
        // v21 fallen arks; a seed check elsewhere.
        crate::universe::hulk::stamp(&mut chunk, pos, generator, radius_m);
        // v22 buried towns; a seed check elsewhere.
        crate::universe::warren::stamp(&mut chunk, pos, generator, radius_m);
        // v23 dead metropolises and vents of the deep; a seed check elsewhere.
        crate::universe::metropolis::stamp(&mut chunk, pos, generator, radius_m);
        crate::universe::vents::stamp(&mut chunk, pos, generator, radius_m);
        for (y, row) in owned.iter().enumerate() {
            for (x, cell) in row.iter().enumerate() {
                if !cell {
                    for z in 0..CHUNK_SIZE {
                        chunk.set(x, y, z, super::block::Voxel::AIR);
                    }
                }
            }
        }
        chunk
    }

    /// RLE in memory; runs never exceed the u32 length field.
    pub fn encode_rle(&self) -> Vec<(Voxel, u32)> {
        let mut runs: Vec<(Voxel, u32)> = Vec::new();
        for &voxel in self.voxels.iter() {
            if let Some((previous, count)) = runs.last_mut() {
                if *previous == voxel && *count < u32::MAX {
                    *count += 1;
                    continue;
                }
            }
            runs.push((voxel, 1));
        }
        runs
    }

    pub fn decode_rle(runs: &[(Voxel, u32)]) -> Option<Self> {
        let mut voxels = Vec::with_capacity(CHUNK_VOLUME);
        for &(voxel, count) in runs {
            if count == 0 || count as usize > CHUNK_VOLUME - voxels.len() {
                return None;
            }
            voxels.extend(std::iter::repeat(voxel).take(count as usize));
        }
        if voxels.len() != CHUNK_VOLUME {
            return None;
        }
        let boxed: Box<[Voxel; CHUNK_VOLUME]> = voxels.into_boxed_slice().try_into().ok()?;
        Some(Self { voxels: boxed })
    }

    /// LOD fallback *inside* a chunk: collapse each `stride`-sized cubic block into
    /// its topmost layer's voxel, so grass stays grass and water stays water. The
    /// result is a normal-shaped copy where only the top-left corner of each
    /// block is meaningful; consumers must combine it with `Vec` stride.
    pub fn downsampled(&self, stride: usize) -> Option<ChunkData> {
        if stride <= 1 || stride > CHUNK_SIZE {
            return None;
        }
        let coarse = CHUNK_SIZE / stride;
        let mut out = Self::empty();
        for cz in 0..coarse {
            for cy in 0..coarse {
                for cx in 0..coarse {
                    let mut dominant = Voxel::AIR;
                    for dz in (0..stride).rev() {
                        for dy in 0..stride {
                            for dx in 0..stride {
                                let voxel =
                                    self.get(cx * stride + dx, cy * stride + dy, cz * stride + dz);
                                if dominant == Voxel::AIR || voxel.is_solid() && !dominant.is_solid() {
                                    dominant = voxel;
                                }
                            }
                        }
                        if dominant != Voxel::AIR {
                            break;
                        }
                    }
                    out.set(cx, cy, cz, dominant);
                }
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_matches_x_major_row_major_order() {
        assert_eq!(ChunkData::index(0, 0, 0), 0);
        assert_eq!(ChunkData::index(31, 0, 0), 31);
        assert_eq!(ChunkData::index(0, 1, 0), 32);
        assert_eq!(ChunkData::index(0, 0, 1), 1024);
        assert_eq!(ChunkData::index(1, 2, 3), 1 + 2 * 32 + 3 * 1024);
        assert_eq!(ChunkData::index(31, 31, 31), CHUNK_VOLUME - 1);
    }

    #[test]
    fn rle_roundtrip_and_reject_bad_length() {
        let mut chunk = ChunkData::empty();
        chunk.set(31, 0, 0, Voxel::BASALT);
        chunk.set(0, 31, 31, Voxel::TITANIUM_PLATE);
        let runs = chunk.encode_rle();
        assert_eq!(ChunkData::decode_rle(&runs), Some(chunk));
        assert!(ChunkData::decode_rle(&[(Voxel::AIR, 0)]).is_none());
        assert!(ChunkData::decode_rle(&[(Voxel::AIR, (CHUNK_VOLUME + 1) as u32)]).is_none());
    }

    #[test]
    fn negative_chunk_coordinates_are_stable() {
        let gen = PlanetGenerator::new(17);
        let pos = ChunkPos::new(-1, 0, 0);
        assert_eq!(
            ChunkData::generate(pos, &gen, 1000.0),
            ChunkData::generate(pos, &gen, 1000.0)
        );
    }

    #[test]
    fn downsample_collapses_blocks_and_keeps_ore() {
        let mut chunk = ChunkData::empty();
        // A 2³ block with 1 ore cell and 7 air cells must keep *some* solid
        // fallback on LOD. The scan is x-major, so the ore wins when it sits
        // first inside the block.
        chunk.set(2, 2, 2, Voxel::IRON_ORE);
        chunk.set(3, 2, 2, Voxel::BASALT);
        let coarse = chunk.downsampled(2).expect("stride-2 LOD copy");
        assert!(coarse.get(1, 1, 1).is_solid(), "ore of the block survives");
        assert_eq!(coarse.get(1, 1, 1).id, Voxel::IRON_ORE.id);
        // Grass over soil reads as grass, water over a bed as water.
        chunk.set(4, 4, 4, Voxel::BASALT);
        chunk.set(4, 4, 5, Voxel::MYCELIAL_TURF);
        assert_eq!(chunk.downsampled(2).unwrap().get(2, 2, 2), Voxel::MYCELIAL_TURF);
        // A fully air block becomes air.
        assert_eq!(coarse.get(0, 0, 0), Voxel::AIR);
        assert!(chunk.downsampled(1).is_none());
        assert!(chunk.downsampled(0).is_none());
    }
}

/// Radial columns shared by vertically stacked chunks: a surface shell
/// stacks 2-4 chunks per (x, y), and `PlanetGenerator::column` is the single
/// most expensive step of generation. Per worker thread, small LRU; results
/// are identical to evaluating each column afresh.
mod column_cache {
    use super::{ChunkPos, CHUNK_SIZE};
    use crate::{core::math::Vec3d, universe::planet::{Column, PlanetGenerator}};
    use std::{cell::RefCell, collections::VecDeque, rc::Rc};

    type Key = (u64, u64, i64, i64);
    const SLOTS: usize = 24;

    thread_local! {
        static CACHE: RefCell<VecDeque<(Key, Rc<Vec<Option<Column>>>)>> = RefCell::new(VecDeque::new());
    }

    pub fn get(
        pos: ChunkPos,
        generator: &PlanetGenerator,
        radius_m: f64,
        grid: &crate::voxel::cubesphere::Grid,
        owned: &[[bool; CHUNK_SIZE]; CHUNK_SIZE],
    ) -> Rc<Vec<Option<Column>>> {
        let key = (generator.seed(), radius_m.to_bits(), pos.x, pos.y);
        if let Some(hit) = CACHE.with(|c| c.borrow().iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone())) {
            return hit;
        }
        let mut columns = Vec::with_capacity(CHUNK_SIZE * CHUNK_SIZE);
        for (y, row) in owned.iter().enumerate() {
            for (x, own) in row.iter().enumerate() {
                columns.push(own.then(|| {
                    let d = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, 0.0).normalize();
                    generator.column(Vec3d::new(d.x, d.y, d.z), radius_m)
                }));
            }
        }
        let columns = Rc::new(columns);
        CACHE.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() >= SLOTS {
                c.pop_front();
            }
            c.push_back((key, columns.clone()));
        });
        columns
    }
}
