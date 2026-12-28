//! Voxel addressing on a sphere split into patches ("retalhos").
//!
//! Each of the six cube faces is cut into `patches x patches` regions. Each
//! patch carries its own gnomonic grid on the plane tangent to its center,
//! with a 1 m step at the surface. Patches are small (~100 km), so every
//! block inside one is a cube to within a few tenths of a percent. Between
//! patches there is a seam where block rows do not line up. Columns always
//! follow the local vertical.
//!
//! A cell is (patch, a, b, k). `ChunkPos` packs these as
//! x = patch * FACE_SPAN + a, y = b, z = k, in chunk units. The `face` fields
//! and arguments throughout the code hold this patch id.
use super::chunk::{ChunkPos, CHUNK_SIZE, VOXEL_SIZE_M};
use glam::DVec3;
use std::{cell::RefCell, f64::consts::FRAC_PI_2};

/// Band of chunk x reserved for each patch; far beyond any patch's width.
pub const FACE_SPAN: i64 = 1 << 40;

/// Target width of a patch along the surface.
const PATCH_TARGET_M: f64 = 100_000.0;

/// Shape of the global face grid that decides patch boundaries.
const FACE_CUBIC: f64 = 0.12;

fn shape(x: f64) -> f64 {
    x + FACE_CUBIC * (x * x * x - x)
}

/// Inverse of `shape` (Cardano).
fn shape_inverse(x: f64) -> f64 {
    let p = (1.0 - FACE_CUBIC) / FACE_CUBIC;
    let q = -x / FACE_CUBIC;
    let root = ((q / 2.0).powi(2) + (p / 3.0).powi(3)).sqrt();
    (-q / 2.0 + root).cbrt() + (-q / 2.0 - root).cbrt()
}

/// Normal, u and v of each face, with u x v = normal.
const FACES: [(DVec3, DVec3, DVec3); 6] = [
    (DVec3::X, DVec3::Y, DVec3::Z),
    (DVec3::NEG_X, DVec3::Z, DVec3::Y),
    (DVec3::Y, DVec3::Z, DVec3::X),
    (DVec3::NEG_Y, DVec3::X, DVec3::Z),
    (DVec3::Z, DVec3::X, DVec3::Y),
    (DVec3::NEG_Z, DVec3::Y, DVec3::X),
];

fn face_direction(face: usize, xi: f64, eta: f64) -> DVec3 {
    let (n, u, v) = FACES[face];
    (n + u * shape(xi) + v * shape(eta)).normalize()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    /// Cells along one edge of a patch's local box; whole chunks.
    cells: i64,
    /// Patches along one face edge.
    patches: i64,
    /// Tangent-plane step per cell (VOXEL / radius), as raw f64 bits.
    step_bits: u64,
}

/// A position in grid units: fractional a, b and radial voxel coordinate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridPoint {
    /// Patch id.
    pub face: usize,
    pub a: f64,
    pub b: f64,
    pub r: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    center: DVec3,
    e1: DVec3,
    e2: DVec3,
}

/// The patch a thread worked on last. Patches are ~100 km wide, so nearly
/// every lookup falls in the same one; the answers are the same bits.
struct Patch {
    grid: Grid,
    id: usize,
    frame: Frame,
    face: usize,
    /// Range of the shaped face coordinates (u, v) surely inside the patch.
    inside: [(f64, f64); 2],
}

/// Kept clear of the seams, where only the full calculation decides. Far
/// above the rounding of `shape_inverse`; about 6 mm on the ground.
const SEAM: f64 = 1e-9;

thread_local! {
    static LAST: RefCell<Option<Patch>> = const { RefCell::new(None) };
}

impl Grid {
    pub fn new(radius_m: f64) -> Self {
        let patches = ((radius_m * FRAC_PI_2 / PATCH_TARGET_M).round() as i64).max(1);
        let step = VOXEL_SIZE_M / radius_m;
        let mut grid = Self {
            cells: CHUNK_SIZE as i64,
            patches,
            step_bits: step.to_bits(),
        };
        // Local half-extent of the largest patch, in tangent units. Patches
        // are symmetric, so a corner, an edge and the middle one bound all.
        let mut extent: f64 = 0.0;
        let picks = [0, patches / 2, patches - 1];
        for i in picks {
            for j in picks {
                let id = (i * patches + j) as usize;
                let frame = grid.frame(id);
                let (lo_i, lo_j) = grid.bounds(i, j);
                let w = 2.0 / patches as f64;
                for s in 0..=4 {
                    for t in 0..=4 {
                        if s % 4 != 0 && t % 4 != 0 {
                            continue;
                        }
                        let d = face_direction(
                            0,
                            lo_i + w * f64::from(s) / 4.0,
                            lo_j + w * f64::from(t) / 4.0,
                        );
                        let depth = d.dot(frame.center);
                        extent = extent
                            .max((d.dot(frame.e1) / depth).abs())
                            .max((d.dot(frame.e2) / depth).abs());
                    }
                }
            }
        }
        let size = CHUNK_SIZE as f64;
        let chunks = (2.0 * extent * 1.03 / step / size).ceil().max(2.0);
        grid.cells = chunks as i64 * CHUNK_SIZE as i64;
        grid
    }

    fn step(self) -> f64 {
        f64::from_bits(self.step_bits)
    }

    /// Lower face parameters of patch (i, j).
    fn bounds(self, i: i64, j: i64) -> (f64, f64) {
        let w = 2.0 / self.patches as f64;
        (-1.0 + i as f64 * w, -1.0 + j as f64 * w)
    }

    #[allow(dead_code)]
    pub fn patch_count(self) -> usize {
        (6 * self.patches * self.patches) as usize
    }

    fn frame(self, id: usize) -> Frame {
        LAST.with_borrow_mut(|last| match last {
            Some(p) if p.id == id && p.grid == self => p.frame,
            _ => last.insert(self.patch(id)).frame,
        })
    }

    fn patch(self, id: usize) -> Patch {
        let per = (self.patches * self.patches) as usize;
        let face = (id / per).min(5);
        let rest = (id % per) as i64;
        let (i, j) = (rest / self.patches, rest % self.patches);
        let w = 2.0 / self.patches as f64;
        let (lo_i, lo_j) = self.bounds(i, j);
        let center = face_direction(face, lo_i + w * 0.5, lo_j + w * 0.5);
        let (_, u, _) = FACES[face];
        let e1 = (u - center * u.dot(center)).normalize();
        let e2 = center.cross(e1);
        let sure = |lo: f64| (shape(lo) + SEAM, shape(lo + w) - SEAM);
        Patch {
            grid: self,
            id,
            frame: Frame { center, e1, e2 },
            face,
            inside: [sure(lo_i), sure(lo_j)],
        }
    }

    /// Patch that owns a direction or position.
    pub fn owner(self, position: DVec3) -> usize {
        let face = dominant_face(position);
        let (n, u, v) = FACES[face];
        let depth = position.dot(n);
        let (x, y) = (position.dot(u) / depth, position.dot(v) / depth);
        let known = LAST.with_borrow(|last| {
            last.as_ref()
                .filter(|p| {
                    let [(u0, u1), (v0, v1)] = p.inside;
                    p.face == face && p.grid == self && x > u0 && x < u1 && y > v0 && y < v1
                })
                .map(|p| p.id)
        });
        known.unwrap_or_else(|| self.owner_in(face, x, y))
    }

    /// Patch of the shaped coordinates (x, y) of a face.
    fn owner_in(self, face: usize, x: f64, y: f64) -> usize {
        let index = |shaped: f64| {
            let xi = shape_inverse(shaped);
            (((xi + 1.0) * 0.5 * self.patches as f64).floor() as i64).clamp(0, self.patches - 1)
        };
        (face as i64 * self.patches * self.patches + index(x) * self.patches + index(y)) as usize
    }

    pub const fn chunks_per_edge(self) -> i64 {
        self.cells / CHUNK_SIZE as i64
    }

    fn coordinates(self, frame: Frame, position: DVec3) -> Option<(f64, f64)> {
        let depth = position.dot(frame.center);
        if depth <= 0.0 {
            return None;
        }
        let half = self.cells as f64 * 0.5;
        let step = self.step();
        Some((
            position.dot(frame.e1) / depth / step + half,
            position.dot(frame.e2) / depth / step + half,
        ))
    }

    /// Grid coordinates of a position in a given patch's frame.
    pub fn project_to_face(self, face: usize, position: DVec3) -> Option<(f64, f64)> {
        self.coordinates(self.frame(face), position)
    }

    /// Patches whose ground lies within `range` meters of `anchor`.
    pub fn patches_near(self, anchor: DVec3, range: f64) -> Vec<usize> {
        let up = anchor.normalize();
        let side = if up.y.abs() > 0.9 { DVec3::X } else { DVec3::Y };
        let east = side.cross(up).normalize();
        let north = up.cross(east);
        let mut out = vec![self.owner(anchor)];
        for (x, y) in [
            (1.0, 0.0),
            (-1.0, 0.0),
            (0.0, 1.0),
            (0.0, -1.0),
            (1.0, 1.0),
            (-1.0, -1.0),
            (1.0, -1.0),
            (-1.0, 1.0),
        ] {
            let id = self.owner(anchor + (east * x + north * y) * range);
            if !out.contains(&id) {
                out.push(id);
            }
        }
        out
    }

    /// Radial direction of grid coordinates in a patch's frame.
    pub fn direction(self, face: usize, a: f64, b: f64) -> DVec3 {
        let frame = self.frame(face);
        let half = self.cells as f64 * 0.5;
        let step = self.step();
        (frame.center + frame.e1 * ((a - half) * step) + frame.e2 * ((b - half) * step)).normalize()
    }

    pub fn world(self, face: usize, a: f64, b: f64, r: f64) -> DVec3 {
        self.direction(face, a, b) * r * VOXEL_SIZE_M
    }

    pub fn locate(self, position: DVec3) -> GridPoint {
        let face = self.owner(position);
        let (a, b) = self
            .coordinates(self.frame(face), position)
            .unwrap_or((0.0, 0.0));
        GridPoint {
            face,
            a,
            b,
            r: position.length() / VOXEL_SIZE_M,
        }
    }

    /// Integer cell holding a world position, as chunk and offset inside it.
    pub fn cell(self, position: DVec3) -> (ChunkPos, [u8; 3]) {
        let p = self.locate(position);
        let last = self.cells - 1;
        let a = (p.a.floor() as i64).clamp(0, last);
        let b = (p.b.floor() as i64).clamp(0, last);
        let k = p.r.floor() as i64;
        let size = CHUNK_SIZE as i64;
        (
            ChunkPos::new(
                p.face as i64 * FACE_SPAN + a.div_euclid(size),
                b.div_euclid(size),
                k.div_euclid(size),
            ),
            [a, b, k].map(|v| v.rem_euclid(size) as u8),
        )
    }

    pub fn chunk(self, position: DVec3) -> ChunkPos {
        self.cell(position).0
    }

    /// World position of a corner in chunk-local voxel units, which may lie
    /// outside the chunk (greedy quad ends, neighbors).
    pub fn chunk_point(self, pos: ChunkPos, x: f64, y: f64, z: f64) -> DVec3 {
        let (face, a) = split(pos.x);
        let size = CHUNK_SIZE as f64;
        self.world(
            face,
            a as f64 * size + x,
            pos.y as f64 * size + y,
            pos.z as f64 * size + z,
        )
    }

    pub fn chunk_center(self, pos: ChunkPos) -> DVec3 {
        let half = CHUNK_SIZE as f64 * 0.5;
        self.chunk_point(pos, half, half, half)
    }

    /// Whether the column (x, y) of a chunk belongs to that chunk's patch.
    pub fn owns_column(self, pos: ChunkPos, x: f64, y: f64) -> bool {
        let (face, _) = split(pos.x);
        self.owner(self.chunk_point(pos, x, y, 1.0)) == face
    }

    fn in_box(self, pos: ChunkPos) -> bool {
        let (_, a) = split(pos.x);
        let edge = self.chunks_per_edge();
        (0..edge).contains(&a) && (0..edge).contains(&pos.y)
    }

    /// The cell `d` cells away, crossing chunk borders and patch seams.
    pub fn offset(self, pos: ChunkPos, xyz: [u8; 3], d: [i32; 3]) -> (ChunkPos, [u8; 3]) {
        let size = CHUNK_SIZE as i64;
        let local = [0, 1, 2].map(|i| i64::from(xyz[i]) + i64::from(d[i]));
        let moved = ChunkPos::new(
            pos.x + local[0].div_euclid(size),
            pos.y + local[1].div_euclid(size),
            pos.z + local[2].div_euclid(size),
        );
        let inside = local.map(|v| v.rem_euclid(size));
        if self.in_box(moved)
            && (d[0] == 0 && d[1] == 0
                || self.owns_column(moved, inside[0] as f64 + 0.5, inside[1] as f64 + 0.5))
        {
            return (moved, inside.map(|v| v as u8));
        }
        let [x, y, z] = local.map(|v| v as f64 + 0.5);
        self.cell(self.chunk_point(pos, x, y, z))
    }

    /// Canonical chunk for an address: kept while any of its columns belongs
    /// to its patch, otherwise the chunk of the patch that owns its center.
    pub fn wrap(self, pos: ChunkPos) -> ChunkPos {
        if self.in_box(pos) {
            let s = CHUNK_SIZE as f64;
            if [
                (0.5, 0.5),
                (s - 0.5, 0.5),
                (0.5, s - 0.5),
                (s - 0.5, s - 0.5),
                (s * 0.5, s * 0.5),
            ]
            .into_iter()
            .any(|(x, y)| self.owns_column(pos, x, y))
            {
                return pos;
            }
        }
        self.chunk(self.chunk_center(pos))
    }

    /// `wrap`, plus the other patch's chunk when this one straddles a seam.
    pub fn wrap_all(self, pos: ChunkPos) -> [ChunkPos; 2] {
        [self.wrap(pos), self.chunk(self.chunk_center(pos))]
    }
}

fn dominant_face(p: DVec3) -> usize {
    let a = p.abs();
    if a.x >= a.y && a.x >= a.z {
        usize::from(p.x < 0.0)
    } else if a.y >= a.z {
        2 + usize::from(p.y < 0.0)
    } else {
        4 + usize::from(p.z < 0.0)
    }
}

/// Patch and a-index packed in `ChunkPos::x`. Neighbor steps of -1 from a = 0
/// land in the previous band, so the nearest band center decides the patch.
pub fn split(x: i64) -> (usize, i64) {
    let face = (x + FACE_SPAN / 2).div_euclid(FACE_SPAN).max(0);
    (face as usize, x - face * FACE_SPAN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_remembered_patch_gives_the_same_bits() {
        let full = |grid: Grid, p: DVec3| {
            let face = dominant_face(p);
            let (n, u, v) = FACES[face];
            let depth = p.dot(n);
            grid.owner_in(face, p.dot(u) / depth, p.dot(v) / depth)
        };
        let mut hash = 5_u64;
        let mut next = || {
            hash = crate::core::seed::mix64(hash.wrapping_add(0x9e37_79b9_7f4a_7c15));
            crate::core::seed::unit_float(hash) * 2.0 - 1.0
        };
        let grids = [Grid::new(6_052_450.0), Grid::new(900_000.0), Grid::new(30_000.0)];
        for n in 0..60_000 {
            let grid = grids[n / 200 % 3];
            let radius = VOXEL_SIZE_M / grid.step();
            let id = (next().abs() * grid.patch_count() as f64) as usize % grid.patch_count();
            // Inside a patch, and on both sides of its corners and edges.
            let patch = grid.patch(id);
            let (_, u, v) = FACES[patch.face];
            let edge = |(lo, hi): (f64, f64), t: f64| if t < 0.0 { lo - SEAM } else { hi + SEAM };
            let spread = [0.0, 1e-15, 1e-10, 2e-9, 1e-6][n % 5];
            let corner = FACES[patch.face].0
                + u * (edge(patch.inside[0], next()) + spread * next())
                + v * (edge(patch.inside[1], next()) + spread * next());
            for p in [patch.frame.center * radius, corner.normalize() * radius, DVec3::new(next(), next(), next()) * radius] {
                let _ = grid.frame(id);
                assert_eq!(grid.owner(p), full(grid, p), "{p:?}");
                let owner = grid.owner(p);
                assert_eq!(grid.frame(owner), grid.patch(owner).frame);
                assert_eq!(grid.owner(p), owner);
            }
        }
    }

    #[test]
    #[ignore = "speed only"]
    fn cell_speed() {
        let grid = Grid::new(6_052_450.0);
        let at = DVec3::new(0.3, 0.8, 0.5).normalize() * 6_052_450.0;
        let t = std::time::Instant::now();
        let mut sum = 0;
        for n in 0..2_000_000 {
            sum += grid.cell(at + DVec3::X * f64::from(n % 500)).0.y;
        }
        eprintln!("cell {:.1} ns ({sum})", t.elapsed().as_secs_f64() * 1e9 / 2e6);
        let t = std::time::Instant::now();
        let pos = grid.chunk(at);
        let mut far = 0.0;
        for n in 0..2_000_000 {
            far += grid.chunk_center(ChunkPos::new(pos.x, pos.y + n % 9, pos.z)).x;
        }
        eprintln!("chunk_center {:.1} ns ({far:.0})", t.elapsed().as_secs_f64() * 1e9 / 2e6);
    }

    const RADIUS: f64 = 5_000_000.0;

    fn sample_directions() -> Vec<DVec3> {
        (0..4000)
            .map(|i| {
                let t = f64::from(i);
                DVec3::new((t * 0.71).cos(), (t * 0.37).sin(), (t * 1.13).sin() - 0.2).normalize()
            })
            .collect()
    }

    #[test]
    fn blocks_are_cubes_everywhere() {
        let grid = Grid::new(RADIUS);
        let mut worst: f64 = 1.0;
        for d in sample_directions() {
            let g = grid.locate(d * RADIUS);
            let at = |a: f64, b: f64| grid.world(g.face, a, b, RADIUS);
            let a = at(g.a + 1.0, g.b).distance(at(g.a, g.b));
            let b = at(g.a, g.b + 1.0).distance(at(g.a, g.b));
            for side in [a, b] {
                worst = worst.max(side.max(1.0) / side.min(1.0));
            }
        }
        assert!(worst < 1.01, "pior proporção {worst:.4}");
    }

    #[test]
    fn world_to_grid_round_trips_on_every_face() {
        let grid = Grid::new(RADIUS);
        for d in sample_directions() {
            let p = d * (RADIUS + 12.25);
            let g = grid.locate(p);
            assert!(grid.world(g.face, g.a, g.b, g.r).distance(p) < 1e-4);
            assert!(g.a > 0.0 && g.b > 0.0 && g.a < grid.cells as f64 && g.b < grid.cells as f64);
        }
    }

    /// Diagnosis of the "missing line of blocks": a surface column is only
    /// filled by the chunk whose patch owns it (`ChunkData::generate`). If a
    /// direction lands in a cell that its own patch disowns, nobody fills it
    /// and the player sees a 1-block gap. Sweeps densely across a seam.
    #[test]
    fn every_surface_column_is_claimed_by_the_patch_that_holds_it() {
        let grid = Grid::new(RADIUS);
        let mut orphans = 0_u32;
        let mut total = 0_u32;
        // Walk along the first face across its patch boundaries.
        let span = grid.cells as f64;
        for j in 0..200 {
            let b = span * (0.5 + f64::from(j) * 0.0001);
            for i in 0..2000 {
                // Fine sweep: 1/8 of a cell, so seam slivers cannot hide.
                let a = span * 0.5 + f64::from(i) * 0.125;
                let p = grid.world(0, a, b, RADIUS);
                let (chunk, xyz) = grid.cell(p);
                total += 1;
                if !grid.owns_column(chunk, f64::from(xyz[0]) + 0.5, f64::from(xyz[1]) + 0.5) {
                    orphans += 1;
                }
            }
        }
        assert_eq!(orphans, 0, "{orphans}/{total} colunas sem dono (fenda)");
    }

    #[test]
    fn cell_center_maps_back_to_the_same_cell() {
        let grid = Grid::new(RADIUS);
        for d in sample_directions() {
            let (chunk, xyz) = grid.cell(d * (RADIUS + 3.4));
            let [x, y, z] = xyz.map(|v| f64::from(v) + 0.5);
            assert_eq!(grid.cell(grid.chunk_point(chunk, x, y, z)), (chunk, xyz));
        }
    }

    #[test]
    fn columns_are_radial() {
        let grid = Grid::new(RADIUS);
        for d in sample_directions() {
            let g = grid.locate(d * RADIUS);
            let up = grid.world(g.face, g.a, g.b, g.r + 1.0) - grid.world(g.face, g.a, g.b, g.r);
            assert!(up.normalize().dot(d) > 1.0 - 1e-9);
        }
    }

    #[test]
    fn unowned_chunks_wrap_to_the_touching_patch() {
        let grid = Grid::new(RADIUS);
        let edge = grid.chunks_per_edge();
        let k = RADIUS as i64 / 32;
        for patch in [0_i64, 77, 1000, grid.patch_count() as i64 - 1] {
            let band = patch * FACE_SPAN;
            for (a, b) in [
                (-1, edge / 2),
                (edge, edge / 3),
                (edge / 4, -1),
                (edge / 5, edge),
                (0, 0),
            ] {
                let off = ChunkPos::new(band + a, b, k);
                let wrapped = grid.wrap(off);
                assert_ne!(split(wrapped.x).0 as i64, patch);
                let gap = grid.chunk_center(off).distance(grid.chunk_center(wrapped));
                assert!(gap < 48.0, "{gap}");
            }
            let middle = ChunkPos::new(band + edge / 2, edge / 2, k);
            assert_eq!(grid.wrap(middle), middle);
        }
    }

    #[test]
    fn offset_crosses_chunks_and_seams() {
        let grid = Grid::new(RADIUS);
        let m = grid.chunks_per_edge() / 2;
        let pos = ChunkPos::new(m, m, 7);
        assert_eq!(
            grid.offset(pos, [31, 0, 31], [1, -1, 1]),
            (ChunkPos::new(m + 1, m - 1, 8), [0, 31, 0])
        );
        let (next, _) = grid.offset(
            ChunkPos::new(grid.chunks_per_edge() - 1, m, 7),
            [31, 4, 4],
            [1, 0, 0],
        );
        assert_ne!(split(next.x).0, 0);
        assert_eq!(split(3 * FACE_SPAN + 77), (3, 77));
        assert_eq!(split(3 * FACE_SPAN - 1), (3, -1));
    }
}
