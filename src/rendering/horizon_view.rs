//! Draws `voxel::horizon` tiles: low-priority workers compute or read them, the
//! render thread uploads a few per frame. Vertices stay in planet axes around
//! each tile's centre, so moving the render origin costs one offset per tile.
use super::{blocks_registry::DynamicBlockRegistry, mesh_arena::{MeshArena, TerrainGpuMesh}};
use crate::{
    universe::planet::PlanetGenerator,
    voxel::{
        chunk::{ChunkPos, CHUNK_SIZE},
        cubesphere::Grid,
        horizon::{self, Cache, Key, REACH_M, TOP},
        storage::DeltaStore,
        vertex::TexturedMesh,
    },
};
use glam::{DVec3, Mat4, Vec3, Vec4};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::Path,
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

/// Near and far planes of the tiles' own depth range, as in `depth_metres`.
const NEAR: f32 = 1.0;
const FAR: f32 = 40_000.0;
/// Chunk columns along the mask of ground already shown by voxels.
const MASK: i64 = 32;
const MAX_TILES: usize = 1200;
/// Tiles out of use stay this long, for whoever turns back.
/// Faster than this over the land, its finest tiles pass by unseen.
const SKIM_M_S: f64 = 150.0;
const KEEP: Duration = Duration::from_secs(20);

/// Half a `VoxelVertex`: positions as fractions of the mesh's reach, metres of
/// texture as integers.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    /// Position, then `ao_light`.
    position: [i16; 4],
    normal: [i8; 4],
    uv: [u16; 2],
    texture_index: u32,
}
pub const VERTEX: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: 20,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Snorm16x4, 1 => Snorm8x4, 2 => Uint16x2, 3 => Uint32],
};

fn pack(mesh: &TexturedMesh) -> (Vec<Packed>, f32) {
    let reach = mesh.vertices.iter().map(|v| Vec3::from_array(v.position).length_squared()).fold(1.0, f32::max).sqrt();
    let part = |v: f32| (v * 32767.0).round() as i16;
    let vertices = mesh.vertices.iter().map(|v| {
        let [x, y, z] = v.position.map(|p| part(p / reach));
        let [a, b, c] = v.normal.map(|n| (n * 127.0).round() as i8);
        Packed { position: [x, y, z, part(v.ao_light)], normal: [a, b, c, 0], uv: v.uv.map(|u| u.round() as u16), texture_index: v.texture_index }
    });
    (vertices.collect(), reach)
}

struct Job {
    planet: u64,
    radius: f64,
    key: Key,
    store: Option<Arc<DeltaStore>>,
}
struct Done {
    planet: u64,
    key: Key,
    center: DVec3,
    vertices: Vec<Packed>,
    indices: Vec<u32>,
    reach: f32,
}
struct Tile {
    mesh: TerrainGpuMesh,
    center: DVec3,
    /// Bounding sphere around the centre.
    reach: f32,
    used: Instant,
}

pub struct Horizon {
    input: mpsc::SyncSender<Job>,
    output: mpsc::Receiver<Done>,
    planet: u64,
    radius: f64,
    tiles: HashMap<Key, Tile>,
    pending: HashSet<Key>,
    /// Shown, but a player built there since.
    stale: HashSet<Key>,
    draw: Vec<Key>,
    want: Vec<Key>,
    selected: (DVec3, Instant),
    fresh: bool,
    /// The arena refused a tile: ask for no more until then.
    full: Option<Instant>,
    arena: MeshArena,
    /// Crystals, wonders and towers beyond the chunks, their anchor and reach.
    silhouettes: (TerrainGpuMesh, DVec3, f32),
    instances: wgpu::Buffer,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    bits: [u32; (MASK * MASK / 32) as usize],
    corner: (usize, i64, i64),
}

pub fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("horizon layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        }],
    })
}

/// Offset of the mesh from the render origin; `w` = its reach, negative when
/// loaded chunks do not hide it.
pub const INSTANCE: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: 16,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &[wgpu::VertexAttribute { offset: 0, shader_location: 5, format: wgpu::VertexFormat::Float32x4 }],
};

fn work(jobs: &Mutex<mpsc::Receiver<Job>>, done: &mpsc::Sender<Done>, open: &Mutex<Option<(u64, Option<Arc<Cache>>)>>, blocks: &DynamicBlockRegistry, tones: &[[f32; 3]]) {
    crate::core::threads::lower_current_priority();
    loop {
        let Ok(job) = jobs.lock().expect("horizon queue").recv() else { return };
        let cache = {
            let mut open = open.lock().expect("horizon cache");
            if open.as_ref().map(|o| o.0) != Some(job.planet) {
                // Closed first: opening trims the folder.
                *open = None;
                let cache = Cache::open(Path::new("cache/horizon"), job.planet);
                if let Err(error) = &cache {
                    eprintln!("[HORIZON] no disk cache: {error}");
                }
                *open = Some((job.planet, cache.ok().map(Arc::new)));
            }
            open.as_ref().and_then(|o| o.1.clone())
        };
        let grid = Grid::new(job.radius);
        let mut samples = cache.as_ref().and_then(|c| c.get(job.key)).unwrap_or_else(|| {
            let samples = horizon::sample(&PlanetGenerator::new(job.planet), job.radius, grid, job.key);
            if let Some(Err(error)) = cache.as_ref().map(|c| c.put(job.key, &samples)) {
                eprintln!("[HORIZON] tile not cached: {error}");
            }
            samples
        });
        if let Some(store) = job.store.filter(|_| job.key.shows_edits()) {
            match store.list(job.planet) {
                Ok(edited) => horizon::apply_edits(&mut samples, job.key, job.planet, &edited, &store),
                Err(error) => eprintln!("[HORIZON] edits not read: {error}"),
            }
        }
        let center = job.key.center(grid, samples.middle());
        let mesh = horizon::mesh(&samples, job.key, grid, blocks, tones, center);
        let (vertices, reach) = pack(&mesh);
        if done.send(Done { planet: job.planet, key: job.key, center, vertices, indices: mesh.indices, reach }).is_err() {
            return;
        }
    }
}

impl Horizon {
    pub fn new(device: &wgpu::Device, blocks: Arc<DynamicBlockRegistry>, tones: Arc<[[f32; 3]]>, layout: &wgpu::BindGroupLayout) -> Self {
        let workers = (crate::core::threads::logical_cpus() / 2).clamp(1, 6);
        let (input, jobs) = mpsc::sync_channel(workers * 3); // Enough for a slow frame not to leave them idle.
        let (done, output) = mpsc::channel();
        let (jobs, open) = (Arc::new(Mutex::new(jobs)), Arc::new(Mutex::new(None)));
        for i in 0..workers {
            let (jobs, done, open, blocks, tones) = (jobs.clone(), done.clone(), open.clone(), blocks.clone(), tones.clone());
            std::thread::Builder::new()
                .name(format!("horizon-{i}"))
                .spawn(move || work(&jobs, &done, &open, &blocks, &tones))
                .expect("horizon worker");
        }
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
        };
        // View (64), two gradients (32), reach (16), mask (128).
        let uniform = buffer("horizon uniform", 240, wgpu::BufferUsages::UNIFORM);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("horizon"),
            layout,
            entries: &[wgpu::BindGroupEntry { binding: 4, resource: uniform.as_entire_binding() }],
        });
        Self {
            input,
            output,
            planet: 0,
            radius: 1.0,
            tiles: HashMap::new(),
            pending: HashSet::new(),
            stale: HashSet::new(),
            draw: Vec::new(),
            want: Vec::new(),
            selected: (DVec3::ZERO, Instant::now()),
            fresh: true,
            full: None,
            // A wooded world asks for some 80 MB at once (`probe_horizon_memory`);
            // the rest is for what is being left behind in flight.
            arena: MeshArena::new(device, 160, 56),
            silhouettes: (TerrainGpuMesh::empty(), DVec3::ZERO, 1.0),
            instances: buffer("horizon offsets", (MAX_TILES as u64 + 1) * 16, wgpu::BufferUsages::VERTEX),
            uniform,
            group,
            bits: [0; (MASK * MASK / 32) as usize],
            corner: (0, 0, 0),
        }
    }

    /// Every direction has at least its coarse tile.
    pub fn covers(&self) -> bool {
        !self.draw.is_empty() && self.want.iter().all(|k| k.level < TOP)
    }

    /// Chunks edited since the last call: their tiles are made again.
    pub fn touch(&mut self, edited: impl IntoIterator<Item = ChunkPos>) {
        self.stale.extend(edited.into_iter().flat_map(Key::over).filter(|k| self.tiles.contains_key(k) || self.pending.contains(k)));
    }

    /// `busy`: near chunks still wait for the CPU, which they get first.
    #[allow(clippy::too_many_arguments)]
    pub fn service(&mut self, queue: &wgpu::Queue, planet: u64, radius: f64, eye: DVec3, drift: DVec3, store: Option<&Arc<DeltaStore>>, busy: bool) {
        if self.planet != planet {
            (self.planet, self.radius) = (planet, radius);
            self.tiles.clear();
            self.stale.clear();
            self.draw.clear();
            self.silhouettes.0 = TerrainGpuMesh::empty();
            self.fresh = true;
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_micros(1500) {
            let Ok(done) = self.output.try_recv() else { break };
            self.pending.remove(&done.key);
            if done.planet != planet {
                continue;
            }
            let Some(mesh) = self.upload_making_room(queue, &done) else {
                self.full = Some(start + Duration::from_secs(5));
                continue;
            };
            self.tiles.insert(done.key, Tile { mesh, center: done.center, reach: done.reach, used: start });
            self.fresh = true;
        }
        if self.selected.0.distance(eye) > 8.0 || self.fresh && self.selected.1.elapsed() > Duration::from_millis(100) {
            let used = RefCell::new(Vec::new());
            // What a fast flight meets next is made first.
            let ahead = eye + drift * 2.0;
            let (draw, want) = horizon::select(Grid::new(radius), radius, eye, ahead, u8::from(drift.length() > SKIM_M_S), |k| {
                let ready = self.tiles.contains_key(&k);
                if ready { used.borrow_mut().push(k) }
                ready
            });
            for k in used.into_inner() {
                self.tiles.get_mut(&k).expect("just seen").used = start;
            }
            self.tiles.retain(|_, t| start.duration_since(t.used) < KEEP);
            (self.draw, self.want, self.selected, self.fresh) = (draw, want, (eye, start), false);
            self.draw.truncate(MAX_TILES);
        }
        if self.full.is_some_and(|until| Instant::now() < until) {
            return;
        }
        self.full = None;
        let next: Vec<Key> = self.want.iter().chain(&self.stale).copied().filter(|k| !self.pending.contains(k)).take(8).collect();
        for key in next {
            if busy && !self.pending.is_empty() {
                break;
            }
            if self.input.try_send(Job { planet, radius, key, store: store.cloned() }).is_err() {
                break;
            }
            self.pending.insert(key);
            self.stale.remove(&key);
        }
    }

    /// Tiles left behind give way, the longest unseen first and only as many
    /// as it takes: the rest still serve whoever turns back. Without it a fast
    /// flight filled the arena and the new land stayed missing.
    fn upload_making_room(&mut self, queue: &wgpu::Queue, done: &Done) -> Option<TerrainGpuMesh> {
        let bytes: &[u8] = bytemuck::cast_slice(&done.vertices);
        let mut behind: Option<Vec<Key>> = None;
        loop {
            if let Some(mesh) = self.arena.upload_as(queue, bytes, &done.indices) {
                return Some(mesh);
            }
            let behind = behind.get_or_insert_with(|| {
                // The last selection marked all it shows and what lies under it.
                let mut old: Vec<(Instant, Key)> = self.tiles.iter().filter(|(_, t)| t.used < self.selected.1).map(|(k, t)| (t.used, *k)).collect();
                old.sort_by(|a, b| b.0.cmp(&a.0));
                old.into_iter().map(|t| t.1).collect()
            });
            let from = behind.len().checked_sub(1)?.saturating_sub(7);
            for key in behind.drain(from..) {
                self.tiles.remove(&key);
            }
        }
    }

    /// `mesh` is in planet axes around `anchor`.
    pub fn show_silhouettes(&mut self, queue: &wgpu::Queue, mesh: &TexturedMesh, anchor: DVec3) {
        let (vertices, reach) = pack(mesh);
        if let Some(mesh) = self.arena.upload_as(queue, bytemuck::cast_slice(&vertices), &mesh.indices) {
            self.silhouettes = (mesh, anchor, reach);
        }
    }

    /// Marks the chunk columns whose voxels are on screen. `shown` gives each
    /// uploaded chunk and whether it is empty: a column counts when its top one
    /// is open air over something, so its surface is there. One with chunks
    /// still `waiting` keeps the horizon: tree crowns may come before the
    /// ground they stand on, and left a hole there.
    pub fn mask(&mut self, eye: DVec3, shown: impl Iterator<Item = (ChunkPos, bool)>, waiting: impl Iterator<Item = ChunkPos>) {
        let (at, _) = Grid::new(self.radius).cell(eye);
        let (face, a) = crate::voxel::cubesphere::split(at.x);
        self.corner = (face, a - MASK / 2, at.y - MASK / 2);
        let mut columns: HashMap<(i64, i64), (i64, bool, bool)> = HashMap::new();
        for (pos, empty) in shown {
            // shortcut: past a patch seam (every ~100 km) voxels are drawn over
            // unmasked tiles; needs a second mask if it ever shows.
            let (f, a) = crate::voxel::cubesphere::split(pos.x);
            if f != face { continue }
            let c = columns.entry((a - self.corner.1, pos.y - self.corner.2)).or_insert((i64::MIN, false, false));
            if pos.z > c.0 { (c.0, c.1) = (pos.z, empty) }
            c.2 |= !empty;
        }
        for pos in waiting {
            let (f, a) = crate::voxel::cubesphere::split(pos.x);
            if f == face {
                columns.remove(&(a - self.corner.1, pos.y - self.corner.2));
            }
        }
        self.bits = Default::default();
        for ((x, y), (_, open, ground)) in columns {
            if open && ground && (0..MASK).contains(&x) && (0..MASK).contains(&y) {
                let i = (x + y * MASK) as usize;
                self.bits[i / 32] |= 1 << (i % 32);
            }
        }
    }

    /// Uploads this frame's view. Returns the visible tiles, nearest first,
    /// with their instance; instance `MAX_TILES` is the silhouettes'.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(&self, queue: &wgpu::Queue, projection: impl Fn(f32, f32) -> Mat4, view: Mat4, eye: Vec3, origin: DVec3, basis: (DVec3, DVec3, DVec3)) -> Vec<u32> {
        let view_proj = projection(NEAR, FAR) * view;
        let mut data = view_proj.to_cols_array().to_vec();
        // Chunk column of a point as a plane: over the loaded area the grid is flat.
        let grid = Grid::new(self.radius);
        let here = origin + basis.0 * f64::from(eye.x) + basis.1 * f64::from(eye.y) + basis.2 * f64::from(eye.z);
        let size = CHUNK_SIZE as f64;
        let column = |p: DVec3| grid.project_to_face(self.corner.0, p).map_or(DVec3::ZERO, |(a, b)| DVec3::new(a / size - self.corner.1 as f64, b / size - self.corner.2 as f64, 0.0));
        let slopes = [DVec3::X, DVec3::Y, DVec3::Z].map(|d| (column(here + d * 16.0) - column(here - d * 16.0)) / 32.0);
        let start = slopes.iter().zip((origin - here).to_array()).fold(column(here), |sum, (s, d)| sum + *s * d);
        data.extend([slopes[0].x, slopes[1].x, slopes[2].x, start.x, slopes[0].y, slopes[1].y, slopes[2].y, start.y].map(|v| v as f32));
        data.extend([REACH_M as f32, 0.0, 0.0, 0.0]);
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&data));
        queue.write_buffer(&self.uniform, data.len() as u64 * 4, bytemuck::cast_slice(&self.bits));
        let rows = [0, 1, 2, 3].map(|i| view_proj.row(i));
        let planes = [rows[3] + rows[0], rows[3] - rows[0], rows[3] + rows[1], rows[3] - rows[1]];
        let mut offsets = vec![[0.0_f32; 4]; MAX_TILES + 1];
        let mut seen = Vec::with_capacity(self.draw.len());
        for (i, key) in self.draw.iter().enumerate() {
            let Some(tile) = self.tiles.get(key) else { continue };
            let off = tile.center - origin;
            let o = off.as_vec3();
            offsets[i] = [o.x, o.y, o.z, tile.reach];
            let local = Vec3::new(off.dot(basis.0) as f32, off.dot(basis.1) as f32, off.dot(basis.2) as f32);
            let point: Vec4 = local.extend(1.0);
            if planes.iter().all(|p| p.dot(point) >= -tile.reach * p.truncate().length()) {
                seen.push((local.distance(eye) - tile.reach, i as u32));
            }
        }
        let o = (self.silhouettes.1 - origin).as_vec3();
        offsets[MAX_TILES] = [o.x, o.y, o.z, -self.silhouettes.2];
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&offsets));
        seen.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        seen.into_iter().map(|s| s.1).collect()
    }

    /// The pipeline and the groups 0, 1 and 3 are already set.
    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, seen: &[u32]) {
        pass.set_bind_group(2, &self.group, &[]);
        pass.set_vertex_buffer(1, self.instances.slice(..));
        for &i in seen {
            self.tiles[&self.draw[i as usize]].mesh.draw_as(pass, i);
        }
        self.silhouettes.0.draw_as(pass, MAX_TILES as u32);
    }

    /// Tiles held, drawn and still missing, and vertex megabytes in use.
    pub fn stats(&self) -> (usize, usize, usize, f64) {
        (self.tiles.len(), self.draw.len(), self.want.len(), self.arena.used_mb())
    }
}
