//! The land beyond the loaded voxels: planet-fixed tiles of 32x32 columns,
//! each level twice as coarse as the last, chosen by distance. A column keeps
//! the height, block and trees the voxels would have, so a hill looks the same
//! before and after its chunks arrive. Samples are kept on disk apart from the
//! saves: deleting `cache/` only costs the time to compute them again.
use super::{
    block::Voxel,
    chunk::{ChunkPos, CHUNK_SIZE},
    cubesphere::{split, Grid},
    storage::DeltaStore,
    vertex::{TexturedMesh, VoxelVertex},
};
use crate::{
    core::{math::Vec3d, seed::{mix64, unit_float}},
    rendering::blocks_registry::DynamicBlockRegistry,
    universe::{planet::PlanetGenerator, vegetation::{self, BARK, FOLIAGE}},
};
use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    sync::Mutex,
};

/// Columns along a tile, and with the border its neighbours lend it.
pub const N: usize = 32;
const M: usize = N + 2;
/// Cell of level 0, metres; level 6 has 256 m cells.
pub const CELL_M: i64 = 4;
pub const TOP: u8 = 6;
/// A tile splits when nearer than this many of its own widths.
const DETAIL: f64 = 1.8;
pub const REACH_M: f64 = 14_000.0;
/// Player blocks show on cells up to this level (16 m).
const EDIT_LEVELS: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub level: u8,
    pub face: u32,
    pub i: i32,
    pub j: i32,
}
impl Key {
    pub fn cell(self) -> f64 {
        (CELL_M << self.level) as f64
    }
    pub fn width(self) -> f64 {
        self.cell() * N as f64
    }
    pub fn center(self, grid: Grid, radius: f64) -> DVec3 {
        grid.world(self.face as usize, (f64::from(self.i) + 0.5) * self.width(), (f64::from(self.j) + 0.5) * self.width(), radius)
    }
    fn children(self) -> [Key; 4] {
        [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, y)| Key { level: self.level - 1, i: self.i * 2 + x, j: self.j * 2 + y, ..self })
    }
    fn at(grid: Grid, p: DVec3, level: u8) -> Key {
        let g = grid.locate(p);
        let w = ((CELL_M << level) * N as i64) as f64;
        Key { level, face: g.face as u32, i: (g.a / w).floor() as i32, j: (g.b / w).floor() as i32 }
    }
    /// Tiles that draw the column of chunk `pos`, finest first.
    pub fn over(pos: ChunkPos) -> impl Iterator<Item = Key> {
        let (face, a) = split(pos.x);
        (0..=EDIT_LEVELS).map(move |level| {
            let chunks = (CELL_M << level) * N as i64 / CHUNK_SIZE as i64;
            Key { level, face: face as u32, i: a.div_euclid(chunks) as i32, j: pos.y.div_euclid(chunks) as i32 }
        })
    }
    pub fn shows_edits(self) -> bool {
        self.level <= EDIT_LEVELS
    }
    fn bytes(self) -> [u8; 16] {
        let mut b = [0; 16];
        b[0] = self.level;
        b[4..8].copy_from_slice(&self.face.to_le_bytes());
        b[8..12].copy_from_slice(&self.i.to_le_bytes());
        b[12..].copy_from_slice(&self.j.to_le_bytes());
        b
    }
    fn from_bytes(b: &[u8]) -> Self {
        let n = |k: usize| [b[k], b[k + 1], b[k + 2], b[k + 3]];
        Key { level: b[0], face: u32::from_le_bytes(n(4)), i: i32::from_le_bytes(n(8)), j: i32::from_le_bytes(n(12)) }
    }
}

/// How closely `select` follows a seam of the grid, metres.
const SEAM_M: f64 = 128.0;

/// What to draw from `eye` and what is still missing for it, nearest first.
/// A tile stands in for its four children until all of them are ready.
pub fn select(grid: Grid, radius: f64, eye: DVec3, ahead: DVec3, finest: u8, ready: impl Fn(Key) -> bool) -> (Vec<Key>, Vec<Key>) {
    let up = eye.normalize();
    let ground = up * radius;
    let (east, north) = {
        let e = up.any_orthonormal_vector();
        (e, up.cross(e))
    };
    let (mut roots, step) = (std::collections::BTreeMap::new(), (CELL_M << TOP) as f64 * N as f64 * 0.5);
    let n = (REACH_M / step).ceil() as i32;
    let mut root = |x: f64, y: f64| {
        let key = Key::at(grid, ground + east * x + north * y, TOP);
        roots.insert((key.face, key.i, key.j), key);
        key.face
    };
    for x in -n..=n {
        for y in -n..=n {
            let (x, y) = (f64::from(x) * step, f64::from(y) * step);
            if x.hypot(y) > REACH_M + step {
                continue;
            }
            // A seam of the grid cuts tiles into wedges that slip between the
            // points: both its sides are followed closely.
            let mut squares = vec![(x, y, step)];
            while let Some((x, y, size)) = squares.pop() {
                let corners = [(x, y), (x + size, y), (x, y + size), (x + size, y + size)];
                let faces = corners.map(|(x, y)| root(x, y));
                if faces.iter().all(|f| *f == faces[0]) {
                    continue;
                }
                if size > SEAM_M {
                    let half = size * 0.5;
                    squares.extend([(x, y), (x + half, y), (x, y + half), (x + half, y + half)].map(|(x, y)| (x, y, half)));
                    continue;
                }
                for k in 1..4 {
                    let (mut a, mut b) = (corners[0], corners[k]);
                    if faces[k] != faces[0] {
                        while (a.0 - b.0).hypot(a.1 - b.1) > 1.0 {
                            let mid = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
                            if root(mid.0, mid.1) == faces[0] { a = mid } else { b = mid }
                        }
                    }
                }
            }
        }
    }
    // Height counts too: from the air the ground below is far.
    let from = |p: DVec3, k: Key| (k.center(grid, eye.length().min(radius + 400.0)).distance(p) - k.width() * 0.70).max(0.0);
    let away = |k: Key| from(eye, k);
    let (mut draw, mut want) = (Vec::new(), Vec::new());
    let mut stack: Vec<Key> = roots.into_values().collect();
    while let Some(k) = stack.pop() {
        if !ready(k) {
            want.push(k);
            continue;
        }
        if k.level > finest && away(k) < k.width() * DETAIL {
            let children = k.children();
            if children.iter().all(|c| ready(*c)) {
                stack.extend(children);
                continue;
            }
            want.extend(children.into_iter().filter(|c| !ready(*c)));
        }
        draw.push(k);
    }
    // The whole horizon first, in coarse; then detail from the feet outwards.
    want.sort_by(|a, b| (a.level != TOP).cmp(&(b.level != TOP)).then(from(ahead, *a).total_cmp(&from(ahead, *b))).then(b.level.cmp(&a.level)));
    (draw, want)
}

/// One column. Heights count metres from the tile's `base`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct Column {
    top: i16,
    block: u16,
    /// Crown, metres over the ground: none when `crown` is 0.
    crown: u8,
    under: u8,
    leaf: u8,
    /// A trunk of bark colour `trunk - 1` stands here.
    trunk: u8,
}
const VOID: i16 = i16::MIN;

#[derive(Clone, Debug, PartialEq)]
pub struct Samples {
    base: i64,
    cells: Vec<Column>,
}

impl Samples {
    /// Height in the middle of the tile, metres from the planet's centre.
    pub fn middle(&self) -> f64 {
        let i = N as i32 / 2;
        (self.base + i64::from(self.cells[at(i, i)].top.max(0))) as f64
    }
}

const fn at(x: i32, y: i32) -> usize {
    (x + 1) as usize + (y + 1) as usize * M
}

/// Asks the generator for the columns of a tile.
pub fn sample(generator: &PlanetGenerator, radius: f64, grid: Grid, key: Key) -> Samples {
    let cell = key.cell();
    let face = key.face as usize;
    let place = |x: i32, y: i32| (f64::from(key.i) * key.width() + (f64::from(x) + 0.5) * cell, f64::from(key.j) * key.width() + (f64::from(y) + 0.5) * cell);
    let dir = |x: i32, y: i32| {
        let (a, b) = place(x, y);
        grid.direction(face, a, b)
    };
    let last = N as i32;
    let inside = [(-1, -1), (last, -1), (-1, last), (last, last)].iter().all(|(x, y)| grid.owner(dir(*x, *y)) == face);
    let seed = generator.seed();
    let mut tall = vec![None; M * M];
    let mut wet = vec![false; M * M];
    for y in -1..=last {
        for x in -1..=last {
            let d = dir(x, y);
            if !inside && grid.owner(d) != face {
                continue;
            }
            let core = Vec3d::new(d.x, d.y, d.z);
            let column = generator.column(core, radius);
            // Before hydrology the crust followed the exterior surface.
            let ground = if crate::universe::formation::hydrology(seed) { column.ground() } else { generator.exterior_radius(core, radius) };
            let (top, block) = match column.liquid() {
                Some((id, level)) if level > ground => {
                    wet[at(x, y)] = true;
                    (level, id)
                }
                _ => (ground, column.surface_block()),
            };
            tall[at(x, y)] = Some((top.round() as i64, block));
        }
    }
    let base = tall.iter().flatten().map(|t| t.0).min().unwrap_or(0);
    let mut cells: Vec<Column> = tall
        .iter()
        .map(|t| t.map_or(Column { top: VOID, ..Zeroable::zeroed() }, |(top, block)| Column { top: (top - base).min(30_000) as i16, block, crown: 0, under: 0, leaf: 0, trunk: 0 }))
        .collect();
    if radius > 400.0 && crate::universe::formation::scenic(seed) && !crate::universe::formation::is_flesh_world(seed) && crate::universe::ecology::biosphere(seed) {
        if key.level < 2 {
            trees(&mut cells, generator, radius, grid, key, &wet);
        } else {
            woods(&mut cells, base, generator, radius, &dir, &wet);
        }
    }
    Samples { base, cells }
}

/// Fine levels: the very trees the chunks will grow, one box crown each.
fn trees(cells: &mut [Column], generator: &PlanetGenerator, radius: f64, grid: Grid, key: Key, wet: &[bool]) {
    let cell = key.cell();
    let middle = key.center(grid, radius);
    let up = middle.normalize();
    let anchor = up * generator.surface_radius(Vec3d::new(up.x, up.y, up.z), radius);
    for tree in vegetation::footprints_near(generator, radius, anchor, key.width() * 0.72 + 8.0) {
        let Some((a, b)) = grid.project_to_face(key.face as usize, tree.root) else { continue };
        let (a, b) = ((a - f64::from(key.i) * key.width()) / cell, (b - f64::from(key.j) * key.width()) / cell);
        let look = vegetation::canopy_look(generator, tree.root, tree.hash, tree.scale, tree.blossom, tree.community);
        let reach = tree.radius_m * 0.85 / cell;
        for y in (b - reach).floor() as i32..=(b + reach).floor() as i32 {
            for x in (a - reach).floor() as i32..=(a + reach).floor() as i32 {
                if !(-1..=N as i32).contains(&x) || !(-1..=N as i32).contains(&y) || wet[at(x, y)] {
                    continue;
                }
                let stem = x == a.floor() as i32 && y == b.floor() as i32;
                let off = (f64::from(x) + 0.5 - a).hypot(f64::from(y) + 0.5 - b);
                if !stem && off > reach.max(0.7) {
                    continue;
                }
                let c = &mut cells[at(x, y)];
                // Lower towards the rim, so a crown is not a slab.
                let crown = (look.height_m * (1.0 - 0.22 * off / reach.max(0.7))).clamp(3.0, 40.0) as u8;
                if crown > c.crown {
                    (c.crown, c.leaf) = (crown, look.leaf);
                    c.under = (f64::from(crown) - tree.radius_m * 1.3).clamp(1.0, 30.0) as u8;
                }
                if stem {
                    c.trunk = look.bark + 1;
                }
            }
        }
    }
}

/// Coarse levels: as much of the land under leaves as the community grows.
fn woods(cells: &mut [Column], base: i64, generator: &PlanetGenerator, radius: f64, dir: &impl Fn(i32, i32) -> DVec3, wet: &[bool]) {
    // Six columns each: four cells share one.
    let mut communities = HashMap::new();
    for y in -1..=N as i32 {
        for x in -1..=N as i32 {
            let i = at(x, y);
            if wet[i] || cells[i].top == VOID {
                continue;
            }
            let d = dir(x, y);
            let root = d * (base + i64::from(cells[i].top)) as f64;
            let community = *communities.entry((x & !1, y & !1)).or_insert_with(|| crate::universe::ecology::community(generator, radius, dir(x & !1, y & !1) * radius));
            let hash = mix64(generator.seed() ^ (root.x as i64 as u64).wrapping_mul(0x9E37_79B9) ^ (root.y as i64 as u64) << 21 ^ root.z as i64 as u64);
            if unit_float(hash) >= community.trees * 1.7 {
                continue;
            }
            let look = vegetation::canopy_look(generator, root, hash | 1, 1.0, false, community);
            cells[i].crown = (look.height_m * (0.75 + 0.35 * unit_float(mix64(hash)))).clamp(3.0, 40.0) as u8;
            cells[i].under = 0;
            cells[i].leaf = look.leaf;
        }
    }
}

/// Trunks and crowns, also those that years turned to something else: taken
/// for ground, a crown would be a slab with walls down to the soil.
fn of_a_tree(id: u16) -> bool {
    use crate::rendering::building_blocks::{HOLLOW_TRUNK, PARASITE_LEAVES, PETRIFIED_LEAVES, PETRIFIED_WOOD};
    matches!(id, BARK | FOLIAGE | HOLLOW_TRUNK | PARASITE_LEAVES | PETRIFIED_LEAVES | PETRIFIED_WOOD)
}

/// What players built or raised above the ground, on top of the samples.
/// shortcut: blocks taken away do not show from afar, sample the edited column itself if pits and felled woods matter.
pub fn apply_edits(s: &mut Samples, key: Key, planet: u64, edited: &[ChunkPos], store: &DeltaStore) {
    if key.level > EDIT_LEVELS {
        return;
    }
    let cell = CELL_M << key.level;
    let start = [key.i, key.j].map(|k| i64::from(k) * cell * N as i64);
    for pos in edited {
        let (face, a) = split(pos.x);
        if face as u32 != key.face {
            continue;
        }
        let low = [a, pos.y].map(|c| c * CHUNK_SIZE as i64);
        if (0..2).any(|k| low[k] + CHUNK_SIZE as i64 <= start[k] - cell || low[k] >= start[k] + cell * (N as i64 + 1)) {
            continue;
        }
        let Ok(edits) = store.load(planet, *pos) else { continue };
        for (index, voxel) in edits {
            if !voxel.is_solid() || voxel.id == super::block::CROP || of_a_tree(voxel.id) {
                continue;
            }
            let index = usize::from(index);
            let (x, y, z) = (index % CHUNK_SIZE, index / CHUNK_SIZE % CHUNK_SIZE, index / CHUNK_SIZE / CHUNK_SIZE);
            debug_assert_eq!(super::chunk::ChunkData::index(x, y, z), index);
            let (cx, cy) = ((low[0] + x as i64 - start[0]).div_euclid(cell), (low[1] + y as i64 - start[1]).div_euclid(cell));
            if !(-1..=N as i64).contains(&cx) || !(-1..=N as i64).contains(&cy) {
                continue;
            }
            let c = &mut s.cells[at(cx as i32, cy as i32)];
            let top = pos.z * CHUNK_SIZE as i64 + z as i64 + 1 - s.base;
            if c.top != VOID && top > i64::from(c.top) && top < 30_000 {
                (c.top, c.block, c.crown, c.trunk) = (top as i16, voxel.id, 0, 0);
            }
        }
    }
}

/// The tile as quads around `origin`, in planet axes.
/// `tones` is the mean colour of each texture (`blocks_textures::tones`).
pub fn mesh(s: &Samples, key: Key, grid: Grid, registry: &DynamicBlockRegistry, tones: &[[f32; 3]], origin: DVec3) -> TexturedMesh {
    let mut out = Quads { mesh: TexturedMesh::default(), grid, key, base: s.base, origin, soft: Vec::new() };
    let block = |id, state_data| Voxel { id, orientation: 0, state_data };
    let texture = |v: Voxel, up| crate::rendering::blocks_pixel::face_layer(v, up > 0).unwrap_or_else(|| registry.voxel_face_texture(v, up));
    // Coarse cells round their heights to an eighth of a cell, a pixel or two
    // on screen: plains and forests then merge into few faces.
    let step = (CELL_M << key.level) / 8;
    let round = |v: i64, step: i64| if step > 1 { (v + step / 2).div_euclid(step) * step } else { v };
    let liquid = |id| crate::universe::liquid::get(id).is_some();
    let cells: Vec<Column> = s.cells.iter().map(|c| Column {
        top: if c.top == VOID || key.level < 2 || liquid(c.block) { c.top } else { (round(s.base + i64::from(c.top), step) - s.base) as i16 },
        crown: if key.level < 2 { c.crown } else { round(i64::from(c.crown), step.min(4)) as u8 },
        ..*c
    }).collect();
    let c = |x: i32, y: i32| cells[at(x, y)];
    let last = N as i32;
    // One column answers for a cell of up to 256 m, so land made of patches
    // came out as confetti. Each corner carries the mean of the four cells
    // around it, and the shader leans on it with distance. Seas stay out.
    let tone = |c: Column| (c.top != VOID && (c.crown > 0 || !liquid(c.block))).then(|| tones.get(texture(if c.crown > 0 { block(FOLIAGE, c.leaf) } else { block(c.block, 0) }, 1) as usize)).flatten();
    let seen: Vec<Option<&[f32; 3]>> = cells.iter().map(|c| tone(*c)).collect();
    out.soft = (0..=last)
        .flat_map(|y| (0..=last).map(move |x| (x, y)))
        .map(|(x, y)| {
            let around: Vec<_> = [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)].iter().filter_map(|(x, y)| seen[at(*x, *y)]).collect();
            if around.is_empty() { 0 } else { shade565([0, 1, 2].map(|k| around.iter().map(|c| c[k]).sum::<f32>() / around.len() as f32)) }
        })
        .collect();
    // Flat ground and flat crowns merge into rectangles.
    for crowns in [false, true] {
        let face = |x: i32, y: i32| {
            let c = c(x, y);
            if c.top == VOID || crowns && c.crown == 0 || !crowns && c.crown > 0 && c.under == 0 {
                None
            } else if crowns {
                Some((i64::from(c.top) + i64::from(c.crown), FOLIAGE, c.leaf))
            } else {
                Some((i64::from(c.top), c.block, 0))
            }
        };
        let mut done = [false; N * N];
        for y in 0..last {
            for x in 0..last {
                let Some(this) = face(x, y).filter(|_| !done[x as usize + y as usize * N]) else { continue };
                let same = |x: i32, y: i32| x < last && y < last && !done[x as usize + y as usize * N] && face(x, y) == Some(this);
                let wide = (1..).take_while(|k| same(x + k, y)).count() as i32 + 1;
                let deep = (1..).take_while(|k| (0..wide).all(|i| same(x + i, y + k))).count() as i32 + 1;
                for j in y..y + deep {
                    for i in x..x + wide {
                        done[i as usize + j as usize * N] = true;
                    }
                }
                out.top([x, y], [x + wide, y + deep], this.0, texture(block(this.1, this.2), 1));
            }
        }
    }
    // Steps between neighbours. The rim always hangs a skirt: the next tile
    // may be of another level and never matches to the metre.
    for d in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
        let [dx, dy]: [i32; 2] = d;
        // Equal faces side by side along the edge become one.
        let along = [dy.abs(), dx.abs()];
        for line in 0..last {
            let mut runs: [Option<Run>; 2] = [None, None];
            for k in 0..=last {
                let [x, y] = [k * along[0] + line * along[1], k * along[1] + line * along[0]];
                let mut faces = [None, None];
                let a = if k < last { c(x, y) } else { Column { top: VOID, ..Zeroable::zeroed() } };
                if a.top != VOID {
                    let b = c(x + dx, y + dy);
                    // The voxels' own ground starts at chunk borders: close those too.
                    let edge = if dx + dy > 0 { line + 1 } else { line };
                    let rim = edge % last == 0 || key.level < 2 && edge % (CHUNK_SIZE as i32 / key.cell() as i32) == 0;
                    let skirt = i64::from(a.top) - (key.cell() * 0.75).clamp(6.0, 96.0) as i64;
                    let next = if b.top == VOID { skirt } else { i64::from(b.top) };
                    let low = if rim { next.min(skirt) } else { next };
                    if low < i64::from(a.top) {
                        faces[0] = Some((low, i64::from(a.top), a.block, 0));
                    }
                    if a.crown > 0 {
                        let (crown, under) = (i64::from(a.top) + i64::from(a.crown), i64::from(a.top) + i64::from(a.under));
                        let shade = if b.top == VOID || b.crown == 0 { under } else { (i64::from(b.top) + i64::from(b.crown)).max(under) };
                        if shade < crown {
                            faces[1] = Some((shade, crown, FOLIAGE, a.leaf));
                        }
                    }
                }
                for (run, face) in runs.iter_mut().zip(faces) {
                    if run.is_some_and(|r| Some(r.1) == face) {
                        continue;
                    }
                    if let Some((from, (low, high, id, state))) = run.take() {
                        out.wall(from, [x, y], d, low, high, texture(block(id, state), 0));
                    }
                    *run = face.map(|f| ([x, y], f));
                }
            }
        }
    }
    if key.level == 0 {
        for y in 0..last {
            for x in 0..last {
                let c = c(x, y);
                if c.trunk > 0 && c.under > 0 && c.top != VOID {
                    out.trunk([x, y], i64::from(c.top), i64::from(c.top) + i64::from(c.under), texture(block(BARK, c.trunk - 1), 0));
                }
            }
        }
    }
    out.mesh
}

/// A linear colour in the upper half of a texture index: 5, 6 and 5 bits of
/// its square root. Never 0, which means none.
fn shade565(c: [f32; 3]) -> u32 {
    let q = |v: f32, top: f32| (v.clamp(0.0, 1.0).sqrt() * top).round() as u32;
    ((q(c[0], 31.0) << 11 | q(c[1], 63.0) << 5 | q(c[2], 31.0)).max(1)) << 16
}

/// Where a wall starts, and its foot, head, block and state.
type Run = ([i32; 2], (i64, i64, u16, u8));

struct Quads {
    mesh: TexturedMesh,
    grid: Grid,
    key: Key,
    base: i64,
    origin: DVec3,
    /// Colour of the land at each corner of the cells, `N + 1` a side.
    soft: Vec<u32>,
}
impl Quads {
    fn soft(&self, x: f64, y: f64) -> u32 {
        self.soft[x.round() as usize + y.round() as usize * (N + 1)]
    }
    /// Metres of the patch at cell units `(x, y)`.
    fn metres(&self, x: f64, y: f64) -> (f64, f64) {
        ((f64::from(self.key.i) * N as f64 + x) * self.key.cell(), (f64::from(self.key.j) * N as f64 + y) * self.key.cell())
    }
    fn point(&self, x: f64, y: f64, h: i64) -> DVec3 {
        let (a, b) = self.metres(x, y);
        self.grid.world(self.key.face as usize, a, b, (self.base + h) as f64)
    }
    fn quad(&mut self, corners: [DVec3; 4], normal: DVec3, uv: [[f64; 2]; 4], texture_index: u32, soft: [u32; 4], ao_light: f32) {
        let first = self.mesh.vertices.len() as u32;
        // Texture coordinates start low but above zero: `horizon_view` packs them in u16.
        let shift = [0, 1].map(|k| ((uv[0][k] / 4096.0).floor() - 1.0) * 4096.0);
        for ((p, uv), soft) in corners.into_iter().zip(uv).zip(soft) {
            self.mesh.vertices.push(VoxelVertex {
                position: (p - self.origin).as_vec3().to_array(),
                normal: normal.as_vec3().to_array(),
                uv: [(uv[0] - shift[0]) as f32, (uv[1] - shift[1]) as f32],
                texture_index: texture_index | soft,
                ao_light,
            });
        }
        self.mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
    }
    fn top(&mut self, a: [i32; 2], b: [i32; 2], h: i64, texture: u32) {
        let at = [[a[0], a[1]], [b[0], a[1]], [b[0], b[1]], [a[0], b[1]]].map(|p| p.map(f64::from));
        let corners = at.map(|[x, y]| self.point(x, y, h));
        let uv = at.map(|[x, y]| <[f64; 2]>::from(self.metres(x, y)));
        let soft = at.map(|[x, y]| self.soft(x, y));
        self.quad(corners, corners[0].normalize(), uv, texture, soft, 1.0);
    }
    /// Cells `from` up to, not including, `to`, seen from the side `d`.
    fn wall(&mut self, from: [i32; 2], to: [i32; 2], d: [i32; 2], low: i64, high: i64, texture: u32) {
        let shift = d.map(|d| f64::from(d.max(0)));
        let ends = [from, to].map(|p| [f64::from(p[0]) + shift[0], f64::from(p[1]) + shift[1]]);
        let [x, y] = from.map(f64::from);
        let out = (self.point(x + f64::from(d[0]), y + f64::from(d[1]), high) - self.point(x, y, high)).normalize();
        self.upright(ends[0], ends[1], low, high, out, texture, 0.94);
    }
    #[allow(clippy::too_many_arguments)]
    fn upright(&mut self, from: [f64; 2], to: [f64; 2], low: i64, high: i64, normal: DVec3, texture: u32, light: f32) {
        let long = ((to[0] - from[0]).abs() + (to[1] - from[1]).abs()) * self.key.cell();
        let start = if from[0] == to[0] { self.metres(from[0], from[1]).1 } else { self.metres(from[0], from[1]).0 };
        let corners = [self.point(from[0], from[1], low), self.point(to[0], to[1], low), self.point(to[0], to[1], high), self.point(from[0], from[1], high)];
        let (l, h) = (-(self.base + low) as f64, -(self.base + high) as f64);
        let (a, b) = (self.soft(from[0], from[1]), self.soft(to[0], to[1]));
        self.quad(corners, normal, [[start, h], [start + long, h], [start + long, l], [start, l]], texture, [a, b, b, a], light);
    }
    fn trunk(&mut self, cell: [i32; 2], low: i64, high: i64, texture: u32) {
        let [x, y] = cell.map(|v| f64::from(v) + 0.5);
        let r = 0.5 / self.key.cell();
        let (e, n) = (self.point(x + 1.0, y, low) - self.point(x, y, low), self.point(x, y + 1.0, low) - self.point(x, y, low));
        for (from, to, out) in [([x + r, y - r], [x + r, y + r], e), ([x - r, y - r], [x - r, y + r], -e), ([x - r, y + r], [x + r, y + r], n), ([x - r, y - r], [x + r, y - r], -n)] {
            self.upright(from, to, low, high, out.normalize(), texture, 0.9);
        }
    }
}

/// Samples kept between sessions: one append-only file per planet. Nothing in
/// it is precious; a damaged tail or an old revision is simply thrown away.
pub struct Cache {
    file: Mutex<(File, HashMap<Key, u64>)>,
}
/// Raise when `sample` changes what it says of a place.
const REVISION: &[u8; 8] = b"JCHORZ01";
const BODY: usize = 16 + 8 + M * M * std::mem::size_of::<Column>();
const RECORD: usize = BODY + 8;
const CACHE_MAX: u64 = 48 << 20;
/// Planets kept; the least recently visited goes first.
const PLANETS: usize = 4;

fn sum(bytes: &[u8]) -> u64 {
    bytes.chunks(8).fold(0x4a43_u64, |h, c| {
        let mut b = [0; 8];
        b[..c.len()].copy_from_slice(c);
        mix64(h ^ u64::from_le_bytes(b))
    })
}

impl Cache {
    pub fn open(dir: &Path, planet: u64) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(format!("{planet:016x}.horizon"));
        let mut old: Vec<_> = std::fs::read_dir(dir)?
            .filter_map(Result::ok)
            .filter(|f| f.path() != path && f.path().extension().is_some_and(|e| e == "horizon"))
            .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
            .collect();
        old.sort();
        for (_, path) in old.iter().take((old.len() + 1).saturating_sub(PLANETS)) {
            let _ = std::fs::remove_file(path);
        }
        let mut options = File::options();
        options.read(true).write(true).create(true).truncate(false);
        // A second game in the same folder goes without the cache.
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 1);
        let mut file = options.open(path)?;
        let mut head = [0; 8];
        let mut index = HashMap::new();
        let length = file.metadata()?.len();
        let known = length >= 8 && length < CACHE_MAX && file.read_exact(&mut head).is_ok() && &head == REVISION;
        let mut end = 8;
        if known {
            let mut key = [0; 16];
            while end + RECORD as u64 <= length {
                file.seek(SeekFrom::Start(end))?;
                file.read_exact(&mut key)?;
                index.insert(Key::from_bytes(&key), end);
                end += RECORD as u64;
            }
        } else {
            file.set_len(0)?;
            file.seek(SeekFrom::Start(0))?;
            file.write_all(REVISION)?;
        }
        // A record cut short by a crash.
        file.set_len(end)?;
        Ok(Self { file: Mutex::new((file, index)) })
    }

    pub fn get(&self, key: Key) -> Option<Samples> {
        let mut bytes = vec![0; RECORD];
        {
            let mut guard = self.file.lock().ok()?;
            let at = *guard.1.get(&key)?;
            guard.0.seek(SeekFrom::Start(at)).ok()?;
            guard.0.read_exact(&mut bytes).ok()?;
        }
        if sum(&bytes[..BODY]).to_le_bytes() != bytes[BODY..] || Key::from_bytes(&bytes) != key {
            return None;
        }
        let base = i64::from_le_bytes(bytes[16..24].try_into().ok()?);
        Some(Samples { base, cells: bytes[24..BODY].chunks_exact(8).map(bytemuck::pod_read_unaligned).collect() })
    }

    pub fn put(&self, key: Key, s: &Samples) -> io::Result<()> {
        let mut bytes = Vec::with_capacity(RECORD);
        bytes.extend(key.bytes());
        bytes.extend(s.base.to_le_bytes());
        bytes.extend(bytemuck::cast_slice::<_, u8>(&s.cells));
        bytes.extend(sum(&bytes).to_le_bytes());
        let mut guard = self.file.lock().map_err(|_| io::Error::other("horizon cache lock poisoned"))?;
        let end = guard.0.seek(SeekFrom::End(0))?;
        if end + RECORD as u64 > CACHE_MAX {
            return Ok(());
        }
        guard.0.write_all(&bytes)?;
        guard.1.insert(key, end);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{planet::Planet, star_system::StarSystem};
    use std::collections::HashSet;

    fn living() -> (Planet, DVec3) {
        let planets = (0..40).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4F1), 14, true).planets);
        for planet in planets.filter(|p| crate::universe::ecology::biosphere(p.seed)) {
            let g = PlanetGenerator::new(planet.seed);
            for k in 0..60_u64 {
                let r = |i| unit_float(mix64(k * 3 + i)) * 2.0 - 1.0;
                let d = DVec3::new(r(0), r(1), r(2)).normalize();
                let at = d * g.surface_radius(Vec3d::new(d.x, d.y, d.z), planet.radius_m);
                let dry = g.liquid_over(Vec3d::new(at.x, at.y, at.z), planet.radius_m).is_none();
                if dry && crate::universe::ecology::community(&g, planet.radius_m, at).trees > 0.3 {
                    return (planet, at);
                }
            }
        }
        panic!("no wood found");
    }

    /// Near the seams of the grid too, where tiles are cut into wedges.
    #[test]
    fn no_strip_of_land_is_forgotten_at_the_seams() {
        let radius = 6.0e5;
        let grid = Grid::new(radius);
        let (mut seams, mut bare, mut slowest) = (0, 0, 0.0_f64);
        for n in 0..400_u64 {
            let r = |i| unit_float(mix64(n * 3 + i)) * 2.0 - 1.0;
            let eye = DVec3::new(r(0), r(1), r(2)).normalize() * (radius + 2.0);
            let east = eye.normalize().any_orthonormal_vector();
            let north = eye.normalize().cross(east);
            let spot = |x: f64, y: f64| eye + east * x + north * y;
            let home = Key::at(grid, eye, TOP).face;
            let (Some(k), true) = ((0..40).find(|k| Key::at(grid, spot(f64::from(*k) * 100.0, 0.0), TOP).face != home), seams < 12) else { continue };
            seams += 1;
            let began = std::time::Instant::now();
            let (_, want) = select(grid, radius, eye, eye, 0, |_| false);
            slowest = slowest.max(began.elapsed().as_secs_f64() * 1000.0);
            let have: HashSet<(u32, i32, i32)> = want.iter().map(|k| (k.face, k.i, k.j)).collect();
            for x in -40..40 {
                for y in -100..100 {
                    let key = Key::at(grid, spot(f64::from(k) * 100.0 + f64::from(x) * 17.0, f64::from(y) * 90.0), TOP);
                    bare += usize::from(!have.contains(&(key.face, key.i, key.j)));
                }
            }
        }
        eprintln!("{seams} seams, {bare} bare points, {slowest:.2} ms");
        assert!(seams == 12 && bare == 0);
    }

    #[test]
    fn the_view_is_covered_once_and_fills_from_coarse_to_fine() {
        let radius = 6.9e6;
        let grid = Grid::new(radius);
        let eye = DVec3::new(0.3, 0.8, 0.5).normalize() * (radius + 2.0);
        let mut ready = HashSet::new();
        let (draw, want) = select(grid, radius, eye, eye, 0, |_| false);
        assert!(draw.is_empty() && want.iter().all(|k| k.level == TOP));
        let mut rounds = 0;
        loop {
            let (_, want) = select(grid, radius, eye, eye, 0, |k| ready.contains(&k));
            if want.is_empty() { break }
            ready.extend(want);
            rounds += 1;
            assert!(rounds <= i32::from(TOP) + 1);
        }
        let (draw, _) = select(grid, radius, eye, eye, 0, |k| ready.contains(&k));
        eprintln!("{} tiles drawn, {} held", draw.len(), ready.len());
        assert!((100..700).contains(&draw.len()), "{} tiles", draw.len());
        assert!(draw.iter().any(|k| k.level == 0) && draw.iter().any(|k| k.level >= 5));
        // Every place in reach lies in exactly one drawn tile.
        let drawn: HashSet<_> = draw.into_iter().collect();
        let e = eye.normalize().any_orthonormal_vector();
        let n = eye.normalize().cross(e);
        for k in 0..600 {
            let (q, d) = (f64::from(k) * 2.4, REACH_M * 0.98 * (f64::from(k) / 600.0));
            let p = eye + e * q.cos() * d + n * q.sin() * d;
            assert_eq!((0..=TOP).filter(|l| drawn.contains(&Key::at(grid, p, *l))).count(), 1, "{d} m away");
        }
    }

    #[test]
    fn columns_agree_with_the_ground_and_the_cache_gives_them_back() {
        let (planet, at) = living();
        let g = PlanetGenerator::new(planet.seed);
        let grid = Grid::new(planet.radius_m);
        let dir = std::env::temp_dir().join(format!("jc-horizon-{}", std::process::id()));
        let mut leafy = 0;
        for level in [0, 3] {
            let key = Key::at(grid, at, level);
            let s = sample(&g, planet.radius_m, grid, key);
            assert_eq!(s, sample(&g, planet.radius_m, grid, key));
            leafy += s.cells.iter().filter(|c| c.crown > 0).count();
            for y in 0..N as i32 {
                let (a, b) = (f64::from(key.i) * key.width() + 0.5 * key.cell(), f64::from(key.j) * key.width() + (f64::from(y) + 0.5) * key.cell());
                let d = grid.direction(key.face as usize, a, b);
                let column = g.column(Vec3d::new(d.x, d.y, d.z), planet.radius_m);
                let want = column.liquid().map_or(column.ground(), |l| l.1.max(column.ground()));
                assert!(((s.base + i64::from(s.cells[at_(0, y)].top)) as f64 - want).abs() <= 0.5);
            }
            let cache = Cache::open(&dir, planet.seed).unwrap();
            assert!(cache.get(key).is_none());
            cache.put(key, &s).unwrap();
            assert_eq!(cache.get(key).as_ref(), Some(&s));
            drop((cache, Cache::open(&dir, planet.seed + 1).unwrap()));
            assert_eq!(Cache::open(&dir, planet.seed).unwrap().get(key).as_ref(), Some(&s), "survives reopening");
        }
        assert!(leafy > 20, "the wood has no trees: {leafy}");
        // A torn file is cut back, a foreign one starts again.
        let path = dir.join(format!("{:016x}.horizon", planet.seed));
        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..bytes.len() - 5]).unwrap();
        assert!(Cache::open(&dir, planet.seed).unwrap().get(Key::at(grid, at, 0)).is_some());
        std::fs::write(&path, b"something else entirely").unwrap();
        assert!(Cache::open(&dir, planet.seed).unwrap().get(Key::at(grid, at, 0)).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    fn at_(x: i32, y: i32) -> usize {
        super::at(x, y)
    }

    #[test]
    fn meshes_stay_small_and_a_tower_shows() {
        let (planet, at) = living();
        let g = PlanetGenerator::new(planet.seed);
        let grid = Grid::new(planet.radius_m);
        let registry = DynamicBlockRegistry::load_default();
        let key = Key::at(grid, at, 1);
        let origin = key.center(grid, planet.radius_m);
        let mut s = sample(&g, planet.radius_m, grid, key);
        let plain = mesh(&s, key, grid, &registry, &[], origin);
        assert!(!plain.indices.is_empty() && plain.vertices.len() < 24_000, "{} vertices", plain.vertices.len());
        assert!(plain.vertices.iter().all(|v| v.position.iter().all(|x| x.is_finite() && x.abs() < 6000.0)));
        let high = |m: &TexturedMesh| m.vertices.iter().map(|v| (origin + DVec3::from(v.position.map(f64::from))).length()).fold(0.0, f64::max);
        let store = DeltaStore::in_memory();
        let ground = at.length().round();
        let peak = at.normalize() * (ground.max(high(&plain)) + 60.5);
        let (pos, xyz) = grid.cell(peak);
        // A crown changed by the years is still a crown, not ground.
        let before = high(&plain);
        for id in [crate::rendering::building_blocks::PARASITE_LEAVES, crate::rendering::building_blocks::PETRIFIED_LEAVES] {
            store.edit_many(planet.seed, pos, &[(xyz, Voxel { id, orientation: 0, state_data: 0 })]).unwrap();
            apply_edits(&mut s, key, planet.seed, &store.list(planet.seed).unwrap(), &store);
            assert_eq!(high(&mesh(&s, key, grid, &registry, &[], origin)), before);
        }
        store.edit_many(planet.seed, pos, &[(xyz, Voxel { id: super::super::block::GLASS, orientation: 0, state_data: 0 })]).unwrap();
        apply_edits(&mut s, key, planet.seed, &store.list(planet.seed).unwrap(), &store);
        assert!(Key::over(pos).any(|k| k == key));
        assert!((high(&mesh(&s, key, grid, &registry, &[], origin)) - peak.length()).abs() < 1.5);
    }

    #[test]
    #[ignore = "timing probe"]
    fn probe_horizon_cost() {
        let (planet, at) = living();
        let g = PlanetGenerator::new(planet.seed);
        let grid = Grid::new(planet.radius_m);
        let registry = DynamicBlockRegistry::load_default();
        for level in 0..=TOP {
            let key = Key::at(grid, at, level);
            let start = std::time::Instant::now();
            let s = sample(&g, planet.radius_m, grid, key);
            let sampled = start.elapsed().as_secs_f64() * 1e3;
            let m = mesh(&s, key, grid, &registry, &[], key.center(grid, planet.radius_m));
            eprintln!("level {level}: sample {sampled:.1} ms, mesh {:.1} ms, {} vertices, {} crowns", start.elapsed().as_secs_f64() * 1e3 - sampled, m.vertices.len(), s.cells.iter().filter(|c| c.crown > 0).count());
        }
    }

    /// Vertex megabytes that the whole view asks for, by height: the size of
    /// the arena in `rendering::horizon_view` rests on this.
    #[test]
    #[ignore = "memory probe"]
    fn probe_horizon_memory() {
        let (planet, at) = living();
        let grid = Grid::new(planet.radius_m);
        let registry = DynamicBlockRegistry::load_default();
        for height in [2.0, 300.0, 1500.0] {
            let eye = at + at.normalize() * height;
            let (draw, _) = select(grid, planet.radius_m, eye, eye, 0, |_| true);
            let next = std::sync::atomic::AtomicUsize::new(0);
            let totals: Vec<(usize, usize)> = std::thread::scope(|scope| {
                let jobs: Vec<_> = (0..4).map(|_| scope.spawn(|| {
                    let g = PlanetGenerator::new(planet.seed);
                    let mut sum = (0, 0);
                    // One in three is enough for the size.
                    while let Some(key) = draw.get(next.fetch_add(3, std::sync::atomic::Ordering::Relaxed)) {
                        let m = mesh(&sample(&g, planet.radius_m, grid, *key), *key, grid, &registry, &[], key.center(grid, planet.radius_m));
                        sum = (sum.0 + m.vertices.len(), sum.1 + m.indices.len());
                    }
                    sum
                })).collect();
                jobs.into_iter().map(|j| j.join().unwrap()).collect()
            });
            let (v, i) = totals.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            let mb = |n: usize, size: usize| (n * 3 * size) as f64 / (1 << 20) as f64;
            eprintln!("height {height}: {} tiles, about {:.0} MB of vertices and {:.0} MB of indices", draw.len(), mb(v, 20), mb(i, 4));
        }
    }
}
