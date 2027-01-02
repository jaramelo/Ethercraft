use super::{
    block::Voxel,
    chunk::{ChunkData, ChunkPos, CHUNK_SIZE, VOXEL_SIZE_M},
    cubesphere::Grid,
    storage::DeltaStore,
};
use crate::universe::planet::PlanetGenerator;
use glam::DVec3;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

const CHUNK_METERS: f64 = CHUNK_SIZE as f64 * VOXEL_SIZE_M;

/// Streaming cube radius in chunks around the player. The loaded set grew
/// ~4× versus the previous radius: with `radius = 5` the world keeps ~1331
/// chunks queued (vs 343), generated nearest-first on the worker thread.
pub const STREAM_CHUNK_RADIUS: i64 = 5;
/// Keep the worker queue short so moving the camera does not leave hundreds
/// of obsolete distant chunks ahead of the new ground underfoot.
pub const MAX_PENDING_JOBS: usize = 64;
/// Ready chunks accepted per frame (also bounded by a ~1.5 ms budget).
const MAX_RECEIVED_PER_FRAME: usize = 8;
/// Chunks kept after leaving the loaded set (128 KiB each, 32 MiB in all).
const MAX_RECENT: usize = 256;

/// Priority job queue shared by the generator workers (Horizon's
/// `streaming.rs` pattern): the main thread replaces the queued set each
/// frame in nearest-first order; workers pop the front. Positions being
/// generated are tracked so they are never queued twice.
#[derive(Default)]
struct WorkQueue {
    state: std::sync::Mutex<WorkState>,
    signal: std::sync::Condvar,
}

#[derive(Default)]
struct WorkState {
    queue: std::collections::VecDeque<ChunkPos>,
    in_flight: HashSet<ChunkPos>,
    closed: bool,
}

impl WorkQueue {
    /// Blocks until a job is available; `None` once the streamer is dropped.
    fn take(&self) -> Option<ChunkPos> {
        let mut state = self.state.lock().ok()?;
        loop {
            if state.closed {
                return None;
            }
            if let Some(pos) = state.queue.pop_front() {
                state.in_flight.insert(pos);
                return Some(pos);
            }
            state = self.signal.wait(state).ok()?;
        }
    }

    /// Replaces the queued (not yet started) jobs, keeping priority order.
    fn replace(&self, wanted: impl Iterator<Item = ChunkPos>) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        let state = &mut *state;
        state.queue.clear();
        let room = MAX_PENDING_JOBS.saturating_sub(state.in_flight.len());
        for pos in wanted {
            if state.queue.len() >= room {
                break;
            }
            if !state.in_flight.contains(&pos) {
                state.queue.push_back(pos);
            }
        }
        if !state.queue.is_empty() {
            self.signal.notify_all();
        }
    }

    fn busy(&self, pos: ChunkPos) -> bool {
        self.state.lock().is_ok_and(|s| s.in_flight.contains(&pos))
    }

    fn finish(&self, pos: ChunkPos) {
        if let Ok(mut state) = self.state.lock() {
            state.in_flight.remove(&pos);
        }
    }

    fn close(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.closed = true;
            state.queue.clear();
        }
        self.signal.notify_all();
    }
}

#[cfg(test)]
mod work_queue_tests {
    use super::*;

    #[test]
    fn queue_is_reprioritised_and_never_duplicates_running_jobs() {
        let q = WorkQueue::default();
        let p = |x| ChunkPos::new(x, 0, 0);
        q.replace([p(5), p(6), p(7)].into_iter());
        assert_eq!(q.take(), Some(p(5)));
        // Player moved: the new nearest set replaces stale entries, and the
        // chunk already being generated is not queued again.
        q.replace([p(1), p(5), p(6)].into_iter());
        assert_eq!(q.take(), Some(p(1)));
        assert_eq!(q.take(), Some(p(6)));
        q.finish(p(5));
        q.close();
        assert_eq!(q.take(), None, "closed queue releases workers");
    }
}

impl Drop for ChunkStreamer {
    fn drop(&mut self) {
        self.work.close();
    }
}

static MESH_REVISION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub struct ChunkStreamer {
    pub grid: Grid,
    /// Cells edited since the block ticker last ran.
    pub updates: Vec<(ChunkPos, [u8; 3])>,
    /// Shared, re-prioritised job queue (nearest wanted chunk first).
    work: std::sync::Arc<WorkQueue>,
    ready: Receiver<(ChunkPos, std::io::Result<ChunkData>)>,
    pub chunks: HashMap<ChunkPos, std::sync::Arc<ChunkData>>,
    mesh_versions: HashMap<ChunkPos, u64>,
    content_versions: HashMap<ChunkPos, u64>,
    pub store: Option<std::sync::Arc<DeltaStore>>,
    /// This player's edits, waiting to be told to the others.
    pub outbox: Option<Vec<(ChunkPos, [u8; 3], Voxel)>>,
    /// Chunks edited since the horizon last asked, whoever did it.
    pub edited: HashSet<ChunkPos>,
    /// Edited by someone else while being generated.
    late: HashSet<ChunkPos>,
    /// Left behind a moment ago: walking back does not generate them again.
    recent: HashMap<ChunkPos, std::sync::Arc<ChunkData>>,
    pub(crate) planet_seed: u64,
    center: Option<ChunkPos>,
    /// Eye of the last request and the smoothed direction it moves in.
    course: (DVec3, DVec3),
    /// Where the player looks; zero when unknown.
    pub look: DVec3,
    /// Streaming radius setting (menu 1..=6); horizontal reach is 2× this.
    pub radius: i64,
    /// Cached nearest-first wanted set for the current center chunk.
    wanted: Vec<ChunkPos>,
    planner: Sender<(ChunkPos, i64)>,
    plans: Receiver<(ChunkPos, i64, Vec<ChunkPos>)>,
    wanted_set: HashSet<ChunkPos>,
    #[cfg(test)]
    radius_for_tests: f64,
}

impl ChunkStreamer {
    pub fn new(
        world_seed: u64,
        planet_seed: u64,
        radius_m: f64,
        save_dir: Option<PathBuf>,
    ) -> Self {
        Self::with_store(planet_seed, radius_m, save_dir.map(|p| std::sync::Arc::new(DeltaStore::new(p, world_seed))))
    }

    /// Another planet of the same world.
    pub fn elsewhere(&self, planet_seed: u64, radius_m: f64) -> Self {
        let mut next = Self::with_store(planet_seed, radius_m, self.store.clone());
        next.outbox = self.outbox.as_ref().map(|_| Vec::new());
        next
    }

    pub fn with_store(planet_seed: u64, radius_m: f64, store: Option<std::sync::Arc<DeltaStore>>) -> Self {
        let (output, ready) = mpsc::channel();
        let work = std::sync::Arc::new(WorkQueue::default());
        let workers = crate::core::threads::generator_workers();
        for index in 0..workers {
            let work = work.clone();
            let output = output.clone();
            let store = store.clone();
            thread::Builder::new()
                .name(format!("voxel-generator-{index}"))
                .spawn(move || {
                    crate::core::threads::lower_current_priority();
                    let generator = PlanetGenerator::new(planet_seed);
                    while let Some(pos) = work.take() {
                        let mut chunk = ChunkData::generate(pos, &generator, radius_m);
                        let result = store
                            .as_ref()
                            .map_or(Ok(()), |s| s.apply(planet_seed, pos, &mut chunk))
                            .map(|()| chunk);
                        if output.send((pos, result)).is_err() {
                            break;
                        }
                    }
                })
                .expect("voxel generator thread");
        }
        drop(output);
        let (planner, plan_input) = mpsc::channel::<(ChunkPos, i64)>();
        let (planned, plans) = mpsc::channel();
        thread::Builder::new()
            .name("chunk-planner".into())
            .spawn(move || {
                crate::core::threads::lower_current_priority();
                while let Ok(mut request) = plan_input.recv() {
                    // A fast-moving player only needs the most recent request.
                    while let Ok(latest) = plan_input.try_recv() {
                        request = latest;
                    }
                    let (center, radius) = request;
                    let shell = SurfaceShell {
                        grid: Grid::new(radius_m),
                        radius,
                        generator: PlanetGenerator::new(planet_seed),
                        radius_m,
                    };
                    if planned
                        .send((center, radius, shell.surface_shell(center)))
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .expect("stream planner");
        Self {
            grid: Grid::new(radius_m),
            updates: Vec::new(),
            work,
            ready,
            chunks: HashMap::new(),
            mesh_versions: HashMap::new(),
            content_versions: HashMap::new(),
            store,
            outbox: None,
            edited: HashSet::new(),
            late: HashSet::new(),
            recent: HashMap::new(),
            planet_seed,
            center: None,
            course: (DVec3::ZERO, DVec3::ZERO),
            look: DVec3::ZERO,
            radius: STREAM_CHUNK_RADIUS,
            wanted: Vec::new(),
            planner,
            plans,
            wanted_set: HashSet::new(),
            #[cfg(test)]
            radius_for_tests: radius_m,
        }
    }

    /// Adjust the loaded cube radius at runtime (menu calibration).
    pub fn set_radius(&mut self, radius: i64) {
        let radius = radius.clamp(0, 8);
        if radius == self.radius {
            return;
        }
        self.radius = radius;
        if let Some(center) = self.center {
            self.evict(center);
        }
        self.center = None;
    }

    pub fn chunk_at(&self, position: DVec3) -> ChunkPos {
        self.grid.chunk(position)
    }

    pub fn seed(&mut self, chunks: impl IntoIterator<Item = (ChunkPos, ChunkData)>) {
        for (pos, mut chunk) in chunks {
            if let Some(store) = &self.store {
                if let Err(error) = store.apply(self.planet_seed, pos, &mut chunk) {
                    eprintln!("Seed chunk delta failed: {error}");
                    continue;
                }
            }
            self.chunks.insert(pos, std::sync::Arc::new(chunk));
            self.invalidate(pos);
        }
    }

    pub fn mesh_version(&self, pos: ChunkPos) -> u64 {
        self.mesh_versions.get(&pos).copied().unwrap_or(0)
    }

    /// Versão do CONTEÚDO do chunk: muda só quando os voxels dele mudam.
    /// A versão de malha também muda quando um vizinho chega (AO e sombras
    /// dependem da vizinhança), e quem só precisa saber se o terreno em si
    /// mudou — a cobertura de chão — descartava todo resultado enquanto o
    /// anel de streaming ainda crescia.
    pub fn content_version(&self, pos: ChunkPos) -> u64 {
        self.content_versions.get(&pos).copied().unwrap_or(0)
    }

    fn invalidate(&mut self, pos: ChunkPos) {
        let version = MESH_REVISION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if self.chunks.contains_key(&pos) {
            self.content_versions.insert(pos, version);
        } else {
            self.content_versions.remove(&pos);
        }
        // AO and shadow rays also depend on diagonal neighbors.
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let neighbor = ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz);
                    if self.chunks.contains_key(&neighbor) {
                        self.mesh_versions.insert(neighbor, version);
                    }
                }
            }
        }
    }

    /// Horizontal streaming reach in chunks: twice the menu radius (default
    /// menu radius 3 → 6 chunks = 192 m; maximum 6 → 12 chunks = 384 m).
    pub fn horizontal_chunks(&self) -> i64 {
        self.radius * 2
    }

    #[cfg(test)]
    fn surface_shell(&self, center: ChunkPos) -> Vec<ChunkPos> {
        SurfaceShell {
            grid: self.grid,
            radius: self.radius,
            generator: PlanetGenerator::new(self.planet_seed),
            radius_m: self.test_radius_m(),
        }
        .surface_shell(center)
    }

    #[cfg(test)]
    fn test_radius_m(&self) -> f64 {
        self.radius_for_tests
    }

    fn evict(&mut self, center: ChunkPos) {
        // World distance, because chunks across a face seam have far-apart ids.
        // 1.45 is the widest cell of the equal-angle grid.
        let limit = (self.horizontal_chunks() + 2) as f64 * CHUNK_METERS * 1.45;
        let origin = self.grid.chunk_center(center);
        let removed: Vec<_> = self
            .chunks
            .keys()
            .copied()
            .filter(|p| self.grid.chunk_center(*p).distance(origin) > limit)
            .collect();
        for pos in removed {
            self.recent.extend(self.chunks.remove(&pos).map(|chunk| (pos, chunk)));
            self.mesh_versions.remove(&pos);
            self.invalidate(pos);
        }
        if self.recent.len() > MAX_RECENT {
            let mut nearest: Vec<_> = self.recent.keys().copied().collect();
            nearest.sort_by_cached_key(|p| self.grid.chunk_center(*p).distance(origin) as u64);
            for pos in &nearest[MAX_RECENT..] {
                self.recent.remove(pos);
            }
        }
    }

    /// Chunks the planner wants within one chunk of `position` (the arrival
    /// neighborhood). Sky/deep chunks dropped by the surface shell are not
    /// counted, so a loading screen can never wait for chunks never requested.
    pub fn arrival_set(&self, position: DVec3) -> Vec<ChunkPos> {
        let center = self.chunk_at(position);
        let mut out = Vec::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let p =
                        self.grid
                            .wrap(ChunkPos::new(center.x + dx, center.y + dy, center.z + dz));
                    if (self.wanted_set.contains(&p) || (dx, dy, dz) == (0, 0, 0))
                        && !out.contains(&p)
                    {
                        out.push(p);
                    }
                }
            }
        }
        out
    }

    /// Nobody needs the ground now (space, orbit): forgets the queued work.
    /// Cancelling is only of work not started; edits live in the delta store.
    pub fn idle(&mut self) {
        self.work.replace(std::iter::empty());
        // What was loaded stays behind, far away: meshing it again at every
        // move of the drawing origin only took time from the land in sight.
        for pos in self.chunks.keys().copied().collect::<Vec<_>>() {
            self.recent.extend(self.chunks.remove(&pos).map(|chunk| (pos, chunk)));
            self.mesh_versions.remove(&pos);
            self.invalidate(pos);
        }
        if let Some(center) = self.center.filter(|_| self.recent.len() > MAX_RECENT) {
            self.evict(center);
        }
        // The next `request` starts afresh, even from the same place.
        self.center = None;
    }

    /// Chunks waiting for a generator and being generated.
    pub fn load(&self) -> (usize, usize) {
        self.work.state.lock().map_or((0, 0), |s| (s.queue.len(), s.in_flight.len()))
    }

    /// Called every frame without computing any procedural surface samples.
    pub fn request(&mut self, position: DVec3) -> bool {
        let center = self.chunk_at(position);
        let moved = self.center != Some(center);
        if moved {
            self.center = Some(center);
            self.evict(center);
            self.wanted.clear();
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        self.wanted.push(ChunkPos::new(
                            center.x + dx,
                            center.y + dy,
                            center.z + dz,
                        ));
                    }
                }
            }
            self.wanted.sort_by_key(|p| {
                (p.x - center.x).pow(2) + (p.y - center.y).pow(2) + (p.z - center.z).pow(2)
            });
            let grid = self.grid;
            let mut seen = HashSet::new();
            self.wanted = self
                .wanted
                .iter()
                .flat_map(|p| grid.wrap_all(*p))
                .filter(|p| seen.insert(*p))
                .collect();
            self.wanted_set = self.wanted.iter().copied().collect();
            let _ = self.planner.send((center, self.radius));
        }
        while let Ok((planned_center, radius, wanted)) = self.plans.try_recv() {
            if planned_center == center && radius == self.radius {
                self.wanted_set = wanted.iter().copied().collect();
                self.wanted = wanted;
            }
        }
        // Rebuild the queue from the current nearest-first wanted list every
        // frame: chunks the player walked away from are dropped before any
        // worker spends time on them, and new ground underfoot jumps ahead.
        let step = position - self.course.0;
        // A jump this long in one frame is a teleport, not a heading.
        let step = if step.length() < CHUNK_METERS { step.normalize_or_zero() } else { DVec3::ZERO };
        self.course = (position, self.course.1.lerp(step, 0.1));
        let mut missing: Vec<ChunkPos> = self.wanted.iter().copied().filter(|p| !self.chunks.contains_key(p)).collect();
        let before = missing.len();
        missing.retain(|pos| {
            let Some(chunk) = self.recent.remove(pos) else { return true };
            self.chunks.insert(*pos, chunk);
            self.invalidate(*pos);
            false
        });
        let returned = missing.len() < before;
        let heading = (self.course.1 + self.look).clamp_length_max(1.0);
        missing.sort_by_cached_key(|p| urgency(self.grid.chunk_center(*p) - position, heading));
        self.work.replace(missing.into_iter());
        moved || returned
    }
}

/// Queue order: nearest first, and what lies ahead (movement plus view) counts
/// as up to 45% nearer. The ground right around the player always comes first.
fn urgency(to: DVec3, heading: DVec3) -> u64 {
    let far = to.length();
    if far < CHUNK_METERS * 1.8 {
        return far as u64;
    }
    let ahead = (to / far).dot(heading).max(0.0);
    ((far * (1.0 - 0.45 * ahead * ahead)).max(CHUNK_METERS * 1.8) * 8.0) as u64
}

struct SurfaceShell {
    grid: Grid,
    radius: i64,
    generator: PlanetGenerator,
    radius_m: f64,
}
impl SurfaceShell {
    fn horizontal_chunks(&self) -> i64 {
        self.radius * 2
    }
    /// Classifies a chunk relative to the player: kept chunks are the 3×3×3
    /// block around the player (digging, caves) plus every chunk crossing the
    /// exterior surface within the horizontal reach. Pure air above and solid
    /// rock below the surface produce no faces, so skipping them lets the
    /// visible voxel terrain reach twice as far for the same chunk budget.
    fn in_shell(&self, pos: ChunkPos, center: ChunkPos, slack: i64) -> bool {
        let near = 1 + slack;
        if pos.x.abs_diff(center.x) <= near as u64
            && pos.y.abs_diff(center.y) <= near as u64
            && pos.z.abs_diff(center.z) <= near as u64
        {
            return true;
        }
        let middle = |p: ChunkPos| self.grid.chunk_center(p);
        let reference = middle(center);
        let up = reference.normalize();
        let chunk = middle(pos);
        let delta = chunk - reference;
        let horizontal = (delta - up * delta.dot(up)).length();
        if horizontal > (self.horizontal_chunks() + slack) as f64 * CHUNK_METERS {
            return false;
        }
        // World-trees rise far above the shell: keep what is near the eye.
        if pos.z.abs_diff(center.z) <= 4 + slack as u64
            && horizontal <= 5.0 * CHUNK_METERS
            && (crate::universe::megaslots::chunk_has_tree(&self.generator, self.radius_m, chunk)
                || crate::universe::builders::chunk_has_tower(&self.generator, self.radius_m, chunk)
                || crate::universe::resonance::chunk_has_rock(&self.generator, self.radius_m, chunk)
                || crate::universe::terragarden::chunk_has_tower(&self.generator, self.radius_m, chunk)
                || crate::universe::tell::chunk_has_hill(&self.generator, self.radius_m, chunk)
                || crate::universe::hulk::chunk_has_hull(&self.generator, self.radius_m, chunk)
                || crate::universe::metropolis::chunk_has_tower(&self.generator, self.radius_m, chunk))
        {
            return true;
        }
        let dir = chunk.normalize();
        let surface_at = |d: DVec3| {
            self.generator
                .surface_radius(crate::core::math::Vec3d::new(d.x, d.y, d.z), self.radius_m)
        };
        let surface = surface_at(dir);
        let height = chunk.length();
        let slack_m = slack as f64 * CHUNK_METERS;
        // Sea surfaces need chunks too, far above a deep seabed.
        if let Some((_, level)) = self.generator.sea() {
            if surface < self.radius_m + level
                && (height - self.radius_m - level).abs() <= 30.0 + slack_m
            {
                return true;
            }
        }
        // Half the chunk diagonal is 27.7 m.
        let difference = (height - surface).abs();
        if difference <= 60.0 + slack_m {
            return true;
        }
        if difference > 200.0 + slack_m {
            return false;
        }
        // Cliffs: the crossing can sit anywhere within the chunk's footprint,
        // including diagonal canyon walls between the axis probes. Probe 8
        // directions at half and full footprint reach (only 60–200 m chunks
        // get here, so the extra samples are rare).
        let east = up.cross(DVec3::Z).try_normalize().unwrap_or(DVec3::X);
        let north = up.cross(east);
        let diagonal = std::f64::consts::FRAC_1_SQRT_2;
        [
            east,
            -east,
            north,
            -north,
            (east + north) * diagonal,
            (east - north) * diagonal,
            (-east + north) * diagonal,
            (-east - north) * diagonal,
        ]
        .into_iter()
        .any(|side| {
            [0.5, 0.9].into_iter().any(|reach| {
                let corner = (chunk + side * CHUNK_METERS * reach).normalize();
                (height - surface_at(corner)).abs() <= 40.0 + slack_m
            })
        })
    }

    /// Wanted chunks around `center`, nearest first.
    fn surface_shell(&self, center: ChunkPos) -> Vec<ChunkPos> {
        let h = self.horizontal_chunks();
        let mut positions = Vec::new();
        for dx in -h..=h {
            for dy in -h..=h {
                for dz in -h..=h {
                    let pos = ChunkPos::new(center.x + dx, center.y + dy, center.z + dz);
                    if self.in_shell(pos, center, 0) {
                        positions.push(pos);
                    }
                }
            }
        }
        positions.sort_by_key(|pos| {
            (pos.x - center.x).pow(2) + (pos.y - center.y).pow(2) + (pos.z - center.z).pow(2)
        });
        // Addresses past a face edge become the chunk they touch next door.
        let mut seen = HashSet::new();
        positions
            .into_iter()
            .flat_map(|p| self.grid.wrap_all(p))
            .filter(|p| seen.insert(*p))
            .collect()
    }
}

impl ChunkStreamer {
    /// Returns true when GPU terrain needs remeshing. Loaded deltas are applied
    /// before exposure to the renderer; corrupt save data is reported, not hidden.
    pub fn receive(&mut self) -> std::io::Result<bool> {
        let mut changed = false;
        // Accept results within a small frame budget instead of a fixed 2
        // per frame, so fast generation is not throttled to ~120 chunks/s.
        let budget = std::time::Instant::now();
        for _ in 0..MAX_RECEIVED_PER_FRAME {
            if budget.elapsed() > std::time::Duration::from_micros(1500) {
                break;
            }
            let Ok((pos, chunk)) = self.ready.try_recv() else {
                break;
            };
            self.work.finish(pos);
            if self.center.map_or(true, |_| self.wanted_set.contains(&pos)) {
                let mut chunk = chunk?;
                if self.late.remove(&pos) {
                    if let Some(store) = &self.store {
                        store.apply(self.planet_seed, pos, &mut chunk)?;
                    }
                }
                self.chunks.insert(pos, std::sync::Arc::new(chunk));
                self.invalidate(pos);
                changed = true;
            }
        }
        Ok(changed)
    }

    /// Voxel at an arbitrary planet-local position, applying player deltas when the
    /// chunk is loaded, otherwise sampling the procedural field directly.
    pub fn voxel_at(&self, position: DVec3, generator: &PlanetGenerator, radius_m: f64) -> Voxel {
        let (pos, xyz) = self.grid.cell(position);
        match self.chunks.get(&pos) {
            Some(chunk) => {
                let voxel = chunk.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize);
                if voxel.is_shaped() {
                    // Stairs, fences and doors collide with their real boxes;
                    // an open door is a doorway. Only real fence rails collide.
                    if !voxel.blocks_movement() {
                        return Voxel::AIR;
                    }
                    let p = self.grid.locate(position);
                    let f = [p.a.fract(), p.b.fract(), p.r.fract()];
                    let inside = voxel.contains(f, |dx, dy| {
                        let (neighbor, c) = self.grid.offset(pos, xyz, [dx, dy, 0]);
                        self.chunks.get(&neighbor).is_some_and(|chunk| {
                            let n = chunk.get(c[0] as usize, c[1] as usize, c[2] as usize);
                            n.accepts_rail()
                        })
                    });
                    return if inside { voxel } else { Voxel::AIR };
                }
                // Above the top of a slab is open air.
                if voxel.quarters() < 4
                    && (position.length() / VOXEL_SIZE_M).fract() * 4.0
                        >= f64::from(voxel.quarters())
                {
                    Voxel::AIR
                } else {
                    voxel
                }
            }
            None => generator.sample_voxel(
                crate::core::math::Vec3d::new(position.x, position.y, position.z),
                radius_m,
            ),
        }
    }

    /// Highest solid terrain radius along a radial direction, accounting for
    /// player edits in loaded chunks and procedural terrain elsewhere.
    /// The search is bounded; if no solid is found, use its lower bound rather
    /// than restoring an imaginary surface over a mined shaft.
    pub fn ground_radius(
        &self,
        direction: DVec3,
        generator: &PlanetGenerator,
        radius_m: f64,
        search_m: f64,
    ) -> f64 {
        let dir = direction.normalize();
        let start =
            generator.surface_radius(crate::core::math::Vec3d::new(dir.x, dir.y, dir.z), radius_m);
        let end = (start - search_m).max(1.0);
        let mut r = start + VOXEL_SIZE_M;
        while r > end {
            let p = dir * r;
            if self.voxel_at(p, generator, radius_m).is_solid() {
                return r + VOXEL_SIZE_M;
            }
            r -= VOXEL_SIZE_M;
        }
        end
    }

    /// Search below the feet, not from the analytic mountain surface above a
    /// player who may already be inside a cave or a mined shaft.
    pub fn ground_below(
        &self,
        direction: DVec3,
        feet_radius: f64,
        generator: &PlanetGenerator,
        radius_m: f64,
    ) -> f64 {
        let dir = direction.normalize();
        let end = (feet_radius - 80.0).max(1.0);
        let mut r = feet_radius + 0.5;
        let mut surface = None;
        while r > end {
            // Open sky with no chunk: asking the generator cell by cell cost
            // 100 ms a frame high above the ground.
            if !self.chunks.contains_key(&self.grid.chunk(dir * r))
                && r > 4.0 + *surface.get_or_insert_with(|| generator.surface_radius(crate::core::math::Vec3d::new(dir.x, dir.y, dir.z), radius_m))
            {
                r -= 0.25;
                continue;
            }
            if self.voxel_at(dir * r, generator, radius_m).is_solid() {
                let mut low = r;
                let mut high = r + 0.25;
                for _ in 0..12 {
                    let mid = (low + high) * 0.5;
                    if self.voxel_at(dir * mid, generator, radius_m).is_solid() {
                        low = mid;
                    } else {
                        high = mid;
                    }
                }
                return high;
            }
            r -= 0.25;
        }
        end
    }

    /// A hole opened beside a sea fills up, limited to cells below sea level
    /// and to a bounded budget so one dig cannot drain the frame.
    pub fn flood_from(
        &mut self,
        start: DVec3,
        generator: &PlanetGenerator,
        radius_m: f64,
    ) -> usize {
        const BUDGET: usize = 96;
        let Some((_, level)) = generator.sea() else {
            return 0;
        };
        let grid = self.grid;
        let sides = |p: DVec3| {
            let g = grid.locate(p);
            [
                (1.0, 0.0, 0.0),
                (-1.0, 0.0, 0.0),
                (0.0, 1.0, 0.0),
                (0.0, -1.0, 0.0),
                (0.0, 0.0, 1.0),
                (0.0, 0.0, -1.0),
            ]
            .map(|(a, b, r)| grid.world(g.face, g.a + a, g.b + b, g.r + r))
        };
        let mut queue = std::collections::VecDeque::from([start]);
        // Written once per chunk at the end: each store write re-reads its log.
        let mut filled: HashMap<(ChunkPos, [u8; 3]), Voxel> = HashMap::new();
        while let Some(p) = queue.pop_front() {
            if filled.len() >= BUDGET {
                break;
            }
            let cell = crate::voxel::interaction::Cell::at(grid, p);
            if p.length() >= radius_m + level
                || filled.contains_key(&(cell.chunk, cell.xyz))
                || !self.chunks.contains_key(&cell.chunk)
                || self.voxel_at(p, generator, radius_m) != Voxel::AIR
            {
                continue;
            }
            let source = sides(p)
                .iter()
                .map(|s| {
                    let c = crate::voxel::interaction::Cell::at(grid, *s);
                    filled
                        .get(&(c.chunk, c.xyz))
                        .copied()
                        .unwrap_or_else(|| self.voxel_at(*s, generator, radius_m))
                })
                .find(|v| v.is_liquid());
            let Some(liquid) = source else {
                continue;
            };
            filled.insert((cell.chunk, cell.xyz), liquid);
            queue.extend(sides(p));
        }
        let edits: Vec<_> = filled.into_iter().map(|((pos, xyz), v)| (pos, xyz, v)).collect();
        self.edit_many(&edits).unwrap_or_else(|error| {
            eprintln!("Flood not saved: {error}");
            0
        })
    }

    /// Many edits at once, grouped per chunk: one store write per chunk.
    /// Cells in chunks that are not loaded are skipped; returns how many
    /// cells were written.
    pub fn edit_many(&mut self, edits: &[(ChunkPos, [u8; 3], Voxel)]) -> std::io::Result<usize> {
        self.write_many(edits, true)
    }

    /// Changes what is seen and touched, not what is saved.
    pub fn show_many(&mut self, edits: &[(ChunkPos, [u8; 3], Voxel)]) {
        self.write_many(edits, false).expect("nothing is written to disk");
    }

    fn write_many(&mut self, edits: &[(ChunkPos, [u8; 3], Voxel)], save: bool) -> std::io::Result<usize> {
        let mut by_chunk: HashMap<ChunkPos, Vec<([u8; 3], Voxel)>> = HashMap::new();
        for (pos, xyz, voxel) in edits {
            if self.chunks.contains_key(pos) {
                by_chunk.entry(*pos).or_default().push((*xyz, *voxel));
            }
        }
        let mut written = 0;
        for (pos, cells) in by_chunk {
            if let Some(store) = self.store.as_ref().filter(|_| save) {
                store.edit_many(self.planet_seed, pos, &cells)?;
            }
            self.edited.insert(pos);
            let chunk = std::sync::Arc::make_mut(self.chunks.get_mut(&pos).expect("checked above"));
            for (xyz, voxel) in &cells {
                chunk.set(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize, *voxel);
            }
            self.invalidate(pos);
            if let Some(outbox) = &mut self.outbox {
                outbox.extend(cells.iter().map(|(xyz, v)| (pos, *xyz, *v)));
            }
            // Block ticks and signals look at a bounded sample of changes.
            self.updates.extend(cells.iter().take(96).map(|(xyz, _)| (pos, *xyz)));
            written += cells.len();
        }
        Ok(written)
    }

    pub fn edit(&mut self, pos: ChunkPos, xyz: [u8; 3], voxel: Voxel) -> std::io::Result<bool> {
        let Some(chunk) = self.chunks.get_mut(&pos) else {
            return Ok(false);
        };
        if let Some(store) = &self.store {
            store.edit(self.planet_seed, pos, xyz, voxel)?;
        }
        self.edited.insert(pos);
        std::sync::Arc::make_mut(chunk).set(
            xyz[0] as usize,
            xyz[1] as usize,
            xyz[2] as usize,
            voxel,
        );
        self.invalidate(pos);
        self.updates.push((pos, xyz));
        if let Some(outbox) = &mut self.outbox {
            outbox.push((pos, xyz, voxel));
        }
        Ok(true)
    }

    /// Edits made by another player, on any planet. True when what is loaded
    /// here changed. Their consequences (water, falling sand) are run by the
    /// author, so `updates` stays out of it.
    pub fn accept(&mut self, planet: u64, edits: &[(ChunkPos, [u8; 3], Voxel)]) -> std::io::Result<bool> {
        let mut by_chunk: HashMap<ChunkPos, Vec<([u8; 3], Voxel)>> = HashMap::new();
        for (pos, xyz, voxel) in edits {
            by_chunk.entry(*pos).or_default().push((*xyz, *voxel));
        }
        let mut changed = false;
        for (pos, cells) in by_chunk {
            if let Some(store) = &self.store {
                store.edit_many(planet, pos, &cells)?;
            }
            if planet != self.planet_seed {
                continue;
            }
            self.edited.insert(pos);
            let Some(chunk) = self.chunks.get_mut(&pos) else {
                // The kept copy lacks this edit: generate it again.
                self.recent.remove(&pos);
                if self.work.busy(pos) {
                    self.late.insert(pos);
                }
                continue;
            };
            let chunk = std::sync::Arc::make_mut(chunk);
            for (xyz, v) in &cells {
                chunk.set(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize, *v);
            }
            self.invalidate(pos);
            changed = true;
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_left_behind_return_unless_edited_by_others() {
        let mut stream = ChunkStreamer::with_store(5, 6000.0, None);
        stream.set_radius(1);
        let here = DVec3::X * 6000.0;
        let pos = stream.chunk_at(here);
        let mut marked = ChunkData::empty();
        marked.set(1, 1, 1, Voxel::TITANIUM_PLATE);
        stream.seed([(pos, marked)]);
        stream.request(-here);
        assert!(!stream.chunks.contains_key(&pos));
        stream.request(here);
        assert_eq!(stream.chunks[&pos].get(1, 1, 1), Voxel::TITANIUM_PLATE);
        stream.request(-here);
        stream.accept(5, &[(pos, [2, 1, 1], Voxel::BASALT)]).unwrap();
        stream.request(here);
        assert!(!stream.chunks.contains_key(&pos), "a copy without the edit must not return");
        let far = (0..400).map(|z| (ChunkPos::new(pos.x, pos.y, pos.z + z), ChunkData::empty()));
        stream.seed(far);
        stream.request(-here);
        assert_eq!(stream.recent.len(), MAX_RECENT);
    }

    #[test]
    fn edits_of_others_reach_loaded_chunks_and_those_still_being_made() {
        let pos = ChunkPos::new(0, 0, 0);
        let mut guest = ChunkStreamer::with_store(5, 1000.0, Some(std::sync::Arc::new(DeltaStore::in_memory())));
        guest.outbox = Some(Vec::new());
        guest.seed([(pos, ChunkData::empty())]);
        assert!(guest.accept(5, &[(pos, [1, 1, 1], Voxel::BASALT)]).unwrap());
        assert_eq!(guest.chunks[&pos].get(1, 1, 1), Voxel::BASALT);
        assert!(guest.outbox.as_ref().unwrap().is_empty() && guest.updates.is_empty(), "no echo");
        assert!(!guest.accept(6, &[(pos, [2, 1, 1], Voxel::BASALT)]).unwrap(), "another planet");
        assert_eq!(guest.chunks[&pos].get(2, 1, 1), Voxel::AIR);
        // Generated before the edit arrived, delivered after it.
        let far = ChunkPos::new(9, 9, 9);
        guest.work.state.lock().unwrap().in_flight.insert(far);
        let (output, ready) = mpsc::channel();
        guest.ready = ready;
        output.send((far, Ok(ChunkData::empty()))).unwrap();
        assert!(!guest.accept(5, &[(far, [3, 3, 3], Voxel::BASALT)]).unwrap());
        guest.receive().unwrap();
        assert_eq!(guest.chunks[&far].get(3, 3, 3), Voxel::BASALT);
        guest.edit(pos, [4, 4, 4], Voxel::BASALT).unwrap();
        assert_eq!(guest.outbox.take().unwrap(), [(pos, [4, 4, 4], Voxel::BASALT)]);
    }
    #[test]
    fn editing_uses_copy_on_write_for_inflight_mesh_snapshots() {
        let mut stream = ChunkStreamer::new(1, 2, 1000.0, None);
        let pos = ChunkPos::new(0, 0, 0);
        stream.seed([(pos, ChunkData::empty())]);
        let snapshot = stream.chunks[&pos].clone();
        stream.edit(pos, [2, 2, 2], Voxel::BASALT).unwrap();
        assert_eq!(snapshot.get(2, 2, 2), Voxel::AIR);
        assert_eq!(stream.chunks[&pos].get(2, 2, 2), Voxel::BASALT);
    }
    #[test]
    fn unloaded_sky_is_skipped_without_missing_the_ground() {
        let (planet, stream) = (PlanetGenerator::new(2), ChunkStreamer::new(1, 2, 6_000.0, None));
        for d in [DVec3::X, DVec3::Y, DVec3::new(0.4, -0.6, 0.7).normalize()] {
            let top = planet.surface_radius(crate::core::math::Vec3d::new(d.x, d.y, d.z), 6_000.0);
            let near = stream.ground_below(d, top + 3.0, &planet, 6_000.0);
            let high = stream.ground_below(d, top + 60.0, &planet, 6_000.0);
            assert!((near - high).abs() < 0.3, "{near} vs {high}");
        }
    }

    #[test]
    fn local_ground_search_does_not_snap_to_a_ceiling_above_the_player() {
        let mut stream = ChunkStreamer::new(1, 2, 1000.0, None);
        let (pos, xyz) = stream.grid.cell(DVec3::X * 1000.5);
        let mut chunk = ChunkData::empty();
        chunk.set(xyz[0] as usize, xyz[1] as usize, 8, Voxel::BASALT); // shell 1000..1001
        chunk.set(xyz[0] as usize, xyz[1] as usize, 23, Voxel::BASALT); // ceiling 1015..1016
        stream.seed([(pos, chunk)]);
        let ground = stream.ground_below(DVec3::X, 1010.0, &PlanetGenerator::new(2), 1000.0);
        assert!((ground - 1001.0).abs() < 0.001);
    }
    #[test]
    fn edits_invalidate_neighbor_meshes_but_not_distant_chunks() {
        let mut stream = ChunkStreamer::new(1, 2, 1000.0, None);
        let a = ChunkPos::new(0, 0, 0);
        let b = ChunkPos::new(1, 1, 0);
        let far = ChunkPos::new(4, 0, 0);
        stream.seed([a, b, far].map(|p| (p, ChunkData::empty())));
        let before = (
            stream.mesh_version(a),
            stream.mesh_version(b),
            stream.mesh_version(far),
        );
        stream.edit(a, [31, 31, 0], Voxel::BASALT).unwrap();
        assert_ne!(stream.mesh_version(a), before.0);
        assert_ne!(stream.mesh_version(b), before.1);
        assert_eq!(stream.mesh_version(far), before.2);
    }

    /// v8 relief (canyons, mesas, volcanoes): every surface voxel within the
    /// planner's reach must be in the streamed shell, or the player sees holes
    /// in cliff faces.
    #[test]
    fn v8_steep_relief_streams_every_surface_chunk() {
        use crate::universe::star_system::StarSystem;
        for class in [34, 45, 9, 50] {
            let planet = (0..6000u64)
                .flat_map(|s| StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x4D49), 8, false).planets)
                .find(|p| p.class().id == class && !crate::universe::formation::is_flesh_world(p.seed))
                .unwrap();
            let generator = PlanetGenerator::new(planet.seed);
            let stream = ChunkStreamer::new(1, planet.seed, planet.radius_m, None);
            let core = |d: DVec3| crate::core::math::Vec3d::new(d.x, d.y, d.z);
            // Find the steepest spot among samples: the hardest case.
            let (dir, _) = (0..400u64)
                .map(|i| {
                    let d = DVec3::new(
                        crate::core::seed::unit_float(crate::core::seed::mix64(i)) - 0.5,
                        crate::core::seed::unit_float(crate::core::seed::mix64(i ^ 5)) - 0.5,
                        crate::core::seed::unit_float(crate::core::seed::mix64(i ^ 9)) - 0.5,
                    )
                    .normalize();
                    let side = d.any_orthonormal_vector() * (12.0 / planet.radius_m);
                    let a = generator.surface_radius(core(d), planet.radius_m);
                    let b = generator.surface_radius(core((d + side).normalize()), planet.radius_m);
                    (d, (a - b).abs())
                })
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            let surface = generator.surface_radius(core(dir), planet.radius_m);
            let center = stream.chunk_at(dir * (surface + 1.0));
            let shell: HashSet<ChunkPos> = stream.surface_shell(center).into_iter().collect();
            let east = dir.any_orthonormal_vector();
            let north = dir.cross(east);
            let mut missing = 0;
            let mut checked = 0;
            for i in -32..=32 {
                for j in -32..=32 {
                    let d = (dir * planet.radius_m + east * (i as f64 * 2.0) + north * (j as f64 * 2.0)).normalize();
                    let s = generator.surface_radius(core(d), planet.radius_m);
                    for probe in [s - 0.5, s + 0.5] {
                        let chunk = stream.grid.chunk(d * probe);
                        checked += 1;
                        if !shell.contains(&chunk) {
                            missing += 1;
                        }
                    }
                }
            }
            assert_eq!(missing, 0, "class {class}: {missing}/{checked} surface cells outside the streamed shell");
        }
    }

    #[test]
    fn surface_shell_reaches_far_horizontally_but_skips_sky_and_deep_rock() {
        let planet = crate::universe::planet::Planet::generate(12345, 0);
        let stream = ChunkStreamer::new(1, planet.seed, planet.radius_m, None);
        let generator = PlanetGenerator::new(planet.seed);
        let surface = generator.surface_radius(
            crate::core::math::Vec3d::new(1.0, 0.0, 0.0),
            planet.radius_m,
        );
        let center = stream.chunk_at(DVec3::X * (surface + 1.0));
        let shell = stream.surface_shell(center);
        assert_eq!(shell[0], center, "nearest-first ordering");
        // Horizontal reach of 10 chunks (320 m) along the tangent plane.
        let h = stream.horizontal_chunks();
        assert!(shell.iter().any(|p| (p.y - center.y).abs() >= h - 1));
        // Straight above/below the spawn (sky, deep rock) is skipped.
        for dx in [-5, 5] {
            let p = ChunkPos::new(center.x, center.y, center.z + dx);
            assert!(!shell.contains(&p), "{p:?}");
        }
        // Every non-adjacent chunk sits within reach of its *local* surface.
        for p in &shell {
            let c = stream.grid.chunk_center(*p);
            let d = c.normalize();
            let s = generator.surface_radius(
                crate::core::math::Vec3d::new(d.x, d.y, d.z),
                planet.radius_m,
            );
            let adjacent = p.x.abs_diff(center.x) <= 1
                && p.y.abs_diff(center.y) <= 1
                && p.z.abs_diff(center.z) <= 1;
            // Wider than the 60 m core band only where a cliff or sea needs it.
            let sea = generator.exterior_radius(
                crate::core::math::Vec3d::new(d.x, d.y, d.z),
                planet.radius_m,
            );
            assert!(
                adjacent || (c.length() - s).abs() <= 200.0 || (c.length() - sea).abs() <= 30.0
            );
        }
        // Far fewer chunks than an equally wide cube.
        assert!(
            shell.len() < ((2 * h + 1).pow(3) / 4) as usize,
            "{}",
            shell.len()
        );
    }

    #[test]
    fn shrinking_stream_radius_evicts_existing_distant_chunks() {
        let mut stream = ChunkStreamer::new(1, 2, 1000.0, None);
        stream.center = Some(ChunkPos::new(24, 24, 31));
        stream.seed([(ChunkPos::new(31, 24, 31), ChunkData::empty())]);
        stream.set_radius(1);
        assert!(stream.chunks.is_empty());
    }

    #[test]
    fn ground_ahead_is_generated_before_ground_behind() {
        let go = DVec3::X;
        assert!(urgency(DVec3::X * 200.0, go) < urgency(DVec3::X * -150.0, go));
        assert!(urgency(DVec3::X * -40.0, go) < urgency(DVec3::X * 90.0, go), "underfoot first");
        assert!(urgency(DVec3::X * 200.0, DVec3::ZERO) > urgency(DVec3::X * -150.0, DVec3::ZERO));
    }
}
