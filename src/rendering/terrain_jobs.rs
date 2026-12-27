//! Bounded CPU meshing workers. No GPU calls and no waiting on the draw thread.
use super::{blocks_registry::DynamicBlockRegistry, scene};
use crate::voxel::vertex::TexturedMesh;
use crate::{
    universe::planet::PlanetGenerator,
    voxel::chunk::{ChunkData, ChunkPos},
};
use glam::DVec3;
use std::{
    collections::HashMap,
    sync::{mpsc, Arc, Mutex},
    thread,
};

pub type Snapshot = HashMap<ChunkPos, Arc<ChunkData>>;
pub struct MeshJob {
    pub epoch: u64,
    pub version: u64,
    pub pos: Option<ChunkPos>,
    pub coarse: bool,
    pub chunks: Snapshot,
    pub origin: DVec3,
    pub anchor: DVec3,
    pub basis: (DVec3, DVec3, DVec3),
    pub planet_seed: u64,
    pub radius: f64,
}
pub struct MeshReady {
    pub epoch: u64,
    pub version: u64,
    pub pos: Option<ChunkPos>,
    pub coarse: bool,
    pub anchor: DVec3,
    pub mesh: TexturedMesh,
    pub liquid: TexturedMesh,
}
pub struct TerrainJobs {
    input: mpsc::SyncSender<MeshJob>,
    /// The far ring has its own thread: a slow far build (kilometres of
    /// terrain, river plans, mineral scans) must never hold up chunk meshes.
    /// On 4-core machines there is a single mesh worker, and a far job
    /// queued on it left the whole near world unmeshed for a minute.
    far_input: mpsc::SyncSender<MeshJob>,
    output: mpsc::Receiver<MeshReady>,
    epoch: Arc<std::sync::atomic::AtomicU64>,
}
impl TerrainJobs {
    pub fn new(blocks: Arc<DynamicBlockRegistry>) -> Self {
        let (tx, rx) = mpsc::sync_channel::<MeshJob>(6);
        let rx = Arc::new(Mutex::new(rx));
        let (done, output) = mpsc::sync_channel(6);
        let epoch = Arc::new(std::sync::atomic::AtomicU64::new(0));
        for i in 0..crate::core::threads::mesh_workers() {
            let (rx, done, blocks) = (rx.clone(), done.clone(), blocks.clone());
            let epoch = epoch.clone();
            thread::Builder::new()
                .name(format!("terrain-mesh-{i}"))
                // Normal priority, still below the render thread: Windows boosts
                // the lowered workers each time they wake from a lock, and this
                // one, always busy, was left without CPU behind them.
                .spawn(move || loop {
                    let Ok(job) = rx.lock().expect("mesh queue").recv() else {
                        break;
                    };
                    if job.epoch != epoch.load(std::sync::atomic::Ordering::Relaxed) {
                        continue;
                    }
                    let generator = PlanetGenerator::new(job.planet_seed);
                    let (mesh, liquid) = if let Some(pos) = job.pos {
                        scene::chunk_textured_mesh(
                            &job.chunks,
                            &pos,
                            job.origin,
                            job.basis,
                            &blocks,
                            job.coarse,
                            (&generator, job.radius),
                        )
                    } else {
                        // Far jobs go to the dedicated `terrain-far` thread.
                        continue;
                    };
                    if job.epoch != epoch.load(std::sync::atomic::Ordering::Relaxed) {
                        continue;
                    }
                    if done
                        .send(MeshReady {
                            epoch: job.epoch,
                            version: job.version,
                            pos: job.pos,
                            coarse: job.coarse,
                            anchor: job.anchor,
                            mesh,
                            liquid,
                        })
                        .is_err()
                    {
                        break;
                    }
                })
                .expect("mesh worker");
        }
        let (far_tx, far_rx) = mpsc::sync_channel::<MeshJob>(1);
        {
            let (done, blocks, epoch) = (done.clone(), blocks.clone(), epoch.clone());
            thread::Builder::new()
                .name("terrain-far".into())
                .spawn(move || {
                    crate::core::threads::lower_current_priority();
                    while let Ok(job) = far_rx.recv() {
                        if job.epoch != epoch.load(std::sync::atomic::Ordering::Relaxed) {
                            continue;
                        }
                        let generator = PlanetGenerator::new(job.planet_seed);
                        let started = std::time::Instant::now();
                        let mesh = scene::far_terrain(&generator, job.radius, job.anchor, job.origin, job.basis, &job.chunks, &blocks);
                        if started.elapsed().as_secs_f64() > 2.0 {
                            eprintln!("[FAR SLOW] far ring took {:.2} s", started.elapsed().as_secs_f64());
                        }
                        if job.epoch != epoch.load(std::sync::atomic::Ordering::Relaxed) {
                            continue;
                        }
                        let ready = MeshReady {
                            epoch: job.epoch,
                            version: job.version,
                            pos: None,
                            coarse: false,
                            anchor: job.anchor,
                            mesh,
                            liquid: TexturedMesh::default(),
                        };
                        if done.send(ready).is_err() {
                            break;
                        }
                    }
                })
                .expect("far ring worker");
        }
        Self {
            input: tx,
            far_input: far_tx,
            output,
            epoch,
        }
    }
    pub fn submit(&self, job: MeshJob) -> bool {
        if job.pos.is_none() {
            return self.far_input.try_send(job).is_ok();
        }
        self.input.try_send(job).is_ok()
    }
    pub fn ready(&self) -> Option<MeshReady> {
        self.output.try_recv().ok()
    }
    pub fn set_epoch(&self, epoch: u64) {
        self.epoch
            .store(epoch, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Only 27 Arc handles per chunk job; voxel buffers stay immutable until a
/// player edit uses copy-on-write. Diagonal neighbors feed AO/shadow samples.
pub fn neighborhood(chunks: &Snapshot, pos: ChunkPos) -> Snapshot {
    let mut out = HashMap::with_capacity(27);
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                let p = ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz);
                if let Some(chunk) = chunks.get(&p) {
                    out.insert(p, chunk.clone());
                }
            }
        }
    }
    out
}
