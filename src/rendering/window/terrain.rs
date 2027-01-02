//! Terrain/prop streaming service, far field, rain shelter, camera clearance, crack and outline.
//! Split out of window.rs; behaviour unchanged.
use super::*;

impl Viewport {
    /// Orbital and hull-window globes are built once per planet on a worker
    /// thread: sampling the whole surface takes 300–600 ms on rugged v8
    /// worlds (and ~330 ms already on v7), which used to stall the frame on
    /// every arrival. Until the meshes land, the planet is simply not drawn.
    pub(super) fn service_globes(&mut self, game: &Game) {
        let seed = game.planet.seed;
        if let Some((job_seed, receiver)) = &self.globe_job {
            match receiver.try_recv() {
                Ok((detailed, orbit)) => {
                    self.globe_cache = Some((*job_seed, detailed, orbit));
                    self.globe_job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.globe_job = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let cached = self.globe_cache.as_ref().is_some_and(|c| c.0 == seed);
        let building = self.globe_job.as_ref().is_some_and(|j| j.0 == seed);
        if cached || building {
            return;
        }
        let radius = game.planet.radius_m;
        let (sender, receiver) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("globe-builder".into())
            .spawn(move || {
                crate::core::threads::lower_current_priority();
                let generator = crate::universe::planet::PlanetGenerator::new(seed);
                let detailed = scene::globe_detailed(&generator, radius, 96);
                let orbit = scene::globe(&generator, radius);
                let _ = sender.send((detailed, orbit));
            });
        if spawned.is_ok() {
            self.globe_job = Some((seed, receiver));
        }
    }

    pub(super) fn remesh(&mut self, _chunks: &ChunkStreamer, _game: &Game) {
        self.far_dirty = true;
    }

    /// No waiting: bounded submissions, two uploads / 2 ms CPU budget per frame.
    /// Non-voxel objects follow the terrain frame; nothing exists at altitude.
    pub(super) fn service_props(&mut self, game: &mut Game, chunks: &ChunkStreamer) {
        let anchor = game.stream_position();
        let around = || {
            chunks.chunks.iter().filter(|(pos, _)| {
                chunks.grid.chunk_center(**pos).distance_squared(anchor) < 90.0_f64.powi(2)
            })
        };
        // Most frames change nothing: the version alone tells.
        let snapshot = || -> crate::rendering::terrain_jobs::Snapshot {
            around().map(|(pos, chunk)| (*pos, chunk.clone())).collect()
        };
        let terrain_version = around().fold(0, |hash, (pos, _)| {
            hash ^ crate::core::seed::spatial_seed(
                chunks.content_version(*pos),
                0x434f_5645,
                pos.x,
                pos.y,
                pos.z,
            )
        });
        let cover_state = (terrain_version, game.cover_version());
        if self.cover_state != cover_state {
            let terrain = snapshot();
            let shown = game.nearby_props.len();
            game.nearby_props.retain(|p| {
                p.cutout == crate::universe::props::SOLID_PROP || crate::rendering::prop_field::supported(p, chunks.grid, &terrain)
            });
            // New land that took nothing away leaves the mesh as it is.
            if game.nearby_props.len() != shown
                || self.cover_state.1 != cover_state.1
                || self.cover_origin != self.origin
            {
                let mesh = crate::rendering::ground_cover::mesh(
                    &game.nearby_props,
                    &game.harvested,
                    &game.sprouts(),
                    self.origin,
                    self.basis,
                );
                self.ground_cover = self
                    .mesh_arena
                    .upload(&self.queue, &mesh)
                    .unwrap_or_else(TerrainGpuMesh::empty);
                self.cover_origin = self.origin;
            }
            self.cover_state = cover_state;
        }
        while let Some(result) = self.prop_field.ready() {
            if std::env::var_os("AETHER_PROP_DEBUG").is_some() {
                eprintln!(
                    "[PROPS] {} props · {} vértices de cobertura · terreno v{} (agora v{})",
                    result.props.len(),
                    result.cover.vertices.len(),
                    result.terrain_version,
                    terrain_version
                );
            }
            if result.planet != game.planet.seed
                || result.origin != self.origin
                || result.cover_version != game.cover_version()
            {
                continue;
            }
            self.props.update(&self.device, &self.queue, &result.mesh);
            self.ground_cover = self
                .mesh_arena
                .upload(&self.queue, &result.cover)
                .unwrap_or_else(TerrainGpuMesh::empty);
            game.nearby_props = result.props;
            // Built on slightly older terrain: shown now, checked against the
            // current one next frame. Waiting for an exact match left the
            // ground bare for as long as chunks kept arriving.
            self.cover_state = (result.terrain_version, result.cover_version);
            self.cover_origin = result.origin;
            self.hot_springs = result.springs;
        }
        if game.altitude() < 180.0 {
            let center = crate::universe::props::site_key(anchor);
            let key = (center, game.planet.seed, self.origin, game.cover_version(), terrain_version);
            self.prop_field.request(key, || crate::rendering::prop_field::PropRequest {
                terrain: snapshot(),
                terrain_version,
                planet: game.planet.seed,
                radius: game.planet.radius_m,
                center,
                origin: self.origin,
                basis: self.basis,
                harvested: game.harvested.clone(),
                sprouts: game.sprouts(),
                cover_version: game.cover_version(),
                year: game.world_year(),
                bloom: game.bloom_share(),
                sown: game.storms.sown.clone(),
                shine: game.storms.glow,
                tended: game.restoration.care.clone(),
                sick: game.unwell(),
                fields: game.feral.fields.clone(),
                held: game.held_woods(),
                stands: game.groves.stands.clone(),
                greens: game.restoration.greens.clone(),
            });
        }
    }

    pub(super) fn service_terrain(&mut self, chunks: &mut ChunkStreamer, game: &Game) {
        use crate::rendering::terrain_jobs::{neighborhood, MeshJob};
        // In the mothership the camera is 250 km above the streamed ground.
        // Anchoring f32 render space there made every hull vertex jitter by
        // centimetres (the "flickering" blocks); anchor at the ship instead.
        let aloft = game.mode == Mode::Ship && game.altitude() > 3_000.0;
        let anchor = if game.mode == Mode::Mothership || aloft {
            game.position()
        } else {
            game.stream_position()
        };
        let rebase =
            self.origin.distance(anchor) > if aloft { 4096.0 } else { 512.0 } || self.terrain_planet_seed != game.planet.seed;
        if rebase {
            self.hot_springs.clear();
            self.ground_cover = TerrainGpuMesh::empty();
            self.terrain_planet_seed = game.planet.seed;
            self.globe = None;
            self.origin = anchor;
            self.basis = game.render_basis();
            self.terrain.clear();
            self.hull_key = None;
            self.mesh_epoch = self.mesh_epoch.wrapping_add(1);
            self.terrain_jobs.set_epoch(self.mesh_epoch);
            self.mesh_pending.clear();
            self.far_pending = false;
            self.far_dirty = true;
            self.mask_dirty = true;
        }
        let held = self.terrain.len();
        self.terrain.retain(|pos, _| chunks.chunks.contains_key(pos));
        if self.terrain.len() != held {
            (self.far_dirty, self.mask_dirty) = (true, true);
        }
        let upload_start = Instant::now();
        let mut uploaded_bytes = 0usize;
        for _ in 0..2 {
            if upload_start.elapsed() >= Duration::from_millis(2) {
                break;
            }
            let Some(result) = self.terrain_jobs.ready() else {
                break;
            };
            if result.epoch != self.mesh_epoch {
                continue;
            }
            if let Some(pos) = result.pos {
                self.mesh_pending.remove(&pos);
                // Shown even when a neighbour arrived meanwhile: it is newer than
                // what is on screen, and its old version keeps the chunk queued
                // for a remesh. Dropping it left busy areas without terrain.
                if chunks.chunks.contains_key(&pos) {
                    uploaded_bytes += result.mesh.vertices.len()
                        * std::mem::size_of::<VoxelVertex>()
                        + result.mesh.indices.len() * std::mem::size_of::<u32>()
                        + result.liquid.vertices.len() * std::mem::size_of::<VoxelVertex>()
                        + result.liquid.indices.len() * std::mem::size_of::<u32>();
                    let uploaded = self.mesh_arena.upload(&self.queue, &result.mesh);
                    trace_mesh(uploaded.is_some(), result.mesh.indices.len());
                    if let Some(mesh) = uploaded {
                        if !self.terrain.contains_key(&pos) {
                            self.far_dirty = true;
                        }
                        self.mask_dirty = true;
                        let liquid = self
                            .mesh_arena
                            .upload(&self.queue, &result.liquid)
                            .unwrap_or_else(TerrainGpuMesh::empty);
                        self.terrain
                            .insert(pos, (result.version, result.coarse, mesh, liquid));
                    }
                }
            } else {
                self.far_pending = false;
                self.far_updated = Instant::now();
                self.far_anchor = result.anchor;
                self.horizon.show_silhouettes(&self.queue, &result.mesh, result.anchor);
            }
        }
        let upload_ms = upload_start.elapsed().as_secs_f64() * 1000.0;
        if std::env::var_os("AETHER_MESH_TRACE").is_some() {
            use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
            static LAST: AtomicU64 = AtomicU64::new(0);
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            if LAST.swap(now, Relaxed) != now && now % 2 == 0 {
                let (ok, failed, empty) = mesh_counts();
                eprintln!(
                    "[MESH TRACE] chunks={} terrain={} pending={} far_pending={} horizon={:?} uploads ok={ok} failed={failed} empty={empty} epoch={}",
                    chunks.chunks.len(), self.terrain.len(), self.mesh_pending.len(), self.far_pending, self.horizon.stats(), self.mesh_epoch
                );
            }
        }
        self.service_horizon(chunks, game);
        let mut dirty = Vec::new();
        self.refresh_farfield(game, chunks);
        for &pos in chunks.chunks.keys() {
            let center = chunks.grid.chunk_center(pos);
            let coarse =
                center.distance_squared(game.position()) > lod::CHUNK_LOD_DISTANCE_M.powi(2);
            let version = chunks.mesh_version(pos);
            if !self.mesh_pending.contains_key(&pos)
                && self.terrain.get(&pos).map_or(true, |(old, old_lod, _, _)| {
                    *old != version || *old_lod != coarse
                })
            {
                dirty.push((
                    pos,
                    version,
                    coarse,
                    center.distance_squared(game.position()),
                ));
            }
        }
        dirty.sort_by(|a, b| a.3.total_cmp(&b.3));
        for (pos, version, coarse, _) in dirty.into_iter().take(4) {
            let job = MeshJob {
                epoch: self.mesh_epoch,
                version,
                pos: Some(pos),
                coarse,
                chunks: neighborhood(&chunks.chunks, pos),
                origin: self.origin,
                anchor: game.position(),
                basis: self.basis,
                planet_seed: game.planet.seed,
                radius: game.planet.radius_m,
            };
            if !self.terrain_jobs.submit(job) {
                break;
            }
            self.mesh_pending.insert(pos, (version, coarse));
        }
        let total_ms = upload_start.elapsed().as_secs_f64() * 1000.0;
        if total_ms > 12.0 {
            eprintln!("[MESH SPIKE] total={total_ms:.2} ms upload={upload_ms:.2} ms bytes={uploaded_bytes} chunks={}", chunks.chunks.len());
        }
    }

    /// Pages the distant land; nothing of it is seen from orbit or the cabin.
    fn service_horizon(&mut self, chunks: &mut ChunkStreamer, game: &Game) {
        let (planet, radius, eye) = (game.planet.seed, game.planet.radius_m, game.position());
        self.horizon.touch(chunks.edited.drain());
        if game.mode == Mode::Mothership || game.orbit_view || game.mode == Mode::Ship && game.altitude() > viewport_frame::SPACE_VIEW_M || matches!(game.planet.class().id, 41 | 42) {
            return;
        }
        let up = eye.normalize();
        let drift = if game.mode == crate::game::Mode::Ship { game.ship_velocity - up * game.ship_velocity.dot(up) } else { DVec3::ZERO };
        self.horizon.service(&self.queue, planet, radius, eye, drift, chunks.store.as_ref(), !self.mesh_pending.is_empty());
        if self.mask_dirty {
            self.mask_dirty = false;
            let waiting = chunks.chunks.keys().filter(|pos| !self.terrain.contains_key(pos)).copied();
            self.horizon.mask(eye, self.terrain.iter().map(|(pos, (_, _, mesh, liquid))| (*pos, mesh.is_empty() && liquid.is_empty())), waiting);
        }
    }

    /// Rebuild the silhouettes of what towers over the distant land.
    pub(super) fn rebuild_farfield(&mut self, game: &Game, chunks: &ChunkStreamer) {
        // Watchdog: a far build that never comes back must not freeze the
        // ring forever; after 20 s a fresh job is queued behind it.
        if self.far_pending {
            if self.far_submitted.elapsed() < Duration::from_secs(20) {
                return;
            }
            eprintln!("[FAR WATCHDOG] far ring job silent for 20 s; queueing a new one");
        }
        // Only uploaded chunks may cut holes in the fallback surface.
        let rendered: std::collections::HashMap<_, _> = chunks
            .chunks
            .iter()
            .filter(|(pos, _)| self.terrain.contains_key(pos))
            .map(|(&pos, data)| (pos, data.clone()))
            .collect();
        let job = crate::rendering::terrain_jobs::MeshJob {
            epoch: self.mesh_epoch,
            version: 0,
            pos: None,
            coarse: false,
            chunks: rendered,
            origin: self.origin,
            anchor: game.position(),
            basis: self.basis,
            planet_seed: game.planet.seed,
            radius: game.planet.radius_m,
        };
        if self.terrain_jobs.submit(job) {
            self.far_pending = true;
            self.far_submitted = Instant::now();
            self.far_dirty = false;
        }
    }

    /// Looks for silhouettes again as the player moves; in the analytic band
    /// the orbit globe takes over entirely.
    pub(super) fn refresh_farfield(&mut self, game: &Game, chunks: &ChunkStreamer) {
        // The surface ring is invisible from the mothership cabin and the
        // scaled orbital camera (Analytic band, below). Low ship flight
        // (120-200 m) still sees it: it used to freeze there.
        if game.mode == crate::game::Mode::Mothership {
            return;
        }
        let altitude = game.altitude_grounded(None);
        if lod::band(altitude) == LodBand::Analytic {
            return;
        }
        if (self.far_dirty || self.far_anchor.distance(game.position()) >= 48.0)
            && self.far_updated.elapsed() >= Duration::from_secs(1)
        {
            self.rebuild_farfield(game, chunks);
        }
    }

    /// Third-person camera collision: march from the look target toward the
    /// chase position through loaded voxels and stop 0.4 m before the first
    /// solid cell, so the camera never ends up inside a hill (which showed as
    /// dark clipped triangles at the screen corners). Smoothed over frames.
    /// Which 2 m columns around the player have something solid overhead,
    /// sampled from loaded chunks only, four times a second. Unloaded cells
    /// count as open sky. Precipitation is not spawned in covered columns.
    pub(super) fn refresh_rain_shelter(&mut self, chunks: &ChunkStreamer, game: &Game, dt: f64) {
        self.shelter_clock -= dt;
        if self.shelter_clock > 0.0 {
            return;
        }
        self.shelter_clock = 0.25;
        let center = game.eye_position();
        let (east, up, north) = self.basis;
        let mut covered = [false; SHELTER_SIDE * SHELTER_SIDE];
        let mut canopy = [(0.0_f32, 0_u8); SHELTER_SIDE * SHELTER_SIDE];
        for (i, cell) in covered.iter_mut().enumerate() {
            let (dx, dz) = shelter_offset(i);
            let column = center + east * dx + north * dz;
            // From just above head height to well above the tallest canopy.
            // The first solid block decides: foliage drops leaves, a roof
            // or a rock overhang only shelters.
            for h in 2..28 {
                let p = column + up * f64::from(h);
                let at = crate::voxel::interaction::Cell::at(chunks.grid, p);
                let Some(voxel) = chunks
                    .chunks
                    .get(&at.chunk)
                    .map(|chunk| chunk.get(at.xyz[0] as usize, at.xyz[1] as usize, at.xyz[2] as usize))
                else {
                    continue;
                };
                if voxel.is_solid() {
                    *cell = true;
                    if voxel.id == crate::universe::vegetation::FOLIAGE {
                        canopy[i] = (h as f32, voxel.state_data);
                    }
                    break;
                }
            }
        }
        self.rain_shelter = (center, covered);
        self.leaf_canopy = canopy;
        use crate::universe::arbor_life::{stage, standing, Stage, LIVES};
        let day = game.environment.time_s / game.environment.day_period_s().max(1.0);
        self.petals = canopy.iter().any(|(h, _)| *h > 0.0)
            .then(|| standing(&game.generator, game.planet.radius_m, game.astronaut))
            .flatten()
            .filter(|id| stage(*id, game.planet.seed, game.astronaut.normalize_or_zero(), day) == Stage::Flower)
            .map(|id| LIVES[id].petal.color());
    }

    pub(super) fn update_camera_clearance(&mut self, chunks: &ChunkStreamer, game: &Game, dt: f64) {
        let (e, u, n) = self.basis;
        let to_world =
            |v: Vec3| self.origin + e * f64::from(v.x) + u * f64::from(v.y) + n * f64::from(v.z);
        let delta = game.position() - self.origin;
        let actor = Vec3::new(
            delta.dot(e) as f32,
            delta.dot(u) as f32,
            delta.dot(n) as f32,
        );
        let direction = Vec3::new(game.yaw.sin() as f32, 0.0, game.yaw.cos() as f32);
        if game.mode == Mode::Ship && game.altitude() > 300.0 {
            self.camera_clearance = 1.0;
            return;
        }
        let length = if game.mode == Mode::Ship { 19.0 } else { 7.0 };
        let target = to_world(actor + Vec3::Y * if game.mode == Mode::Ship { 2.0 } else { 1.0 });
        let wanted = to_world(actor - direction * length + Vec3::new(0.0, if game.mode == Mode::Ship { 6.0 } else { 3.5 }, 0.0));
        let span = wanted - target;
        let distance = span.length();
        let mut fraction = 1.0_f64;
        let mut t = 0.5;
        while t <= distance + 0.4 {
            let p = target + span * (t / distance);
            if chunks
                .voxel_at(p, &game.generator, game.planet.radius_m)
                .is_solid()
            {
                fraction = ((t - 0.4) / distance).clamp(0.08, 1.0);
                break;
            }
            t += 0.25;
        }
        // Snap in immediately, ease back out.
        let current = f64::from(self.camera_clearance);
        let next = if fraction < current {
            fraction
        } else {
            current + (fraction - current) * (1.0 - (-6.0 * dt).exp())
        };
        self.camera_clearance = next as f32;
    }

    /// Refresh the yellow box around the block the astronaut is aiming at.
    /// No outline while in the ship or while no valid loaded voxel is hit.
    /// Rebuilds the crack overlay whenever the target or its stage changes.
    /// `needed` is the time the block needs; progress is measured by time.
    pub(super) fn service_crack(&mut self, chunks: &ChunkStreamer, _game: &Game, needed: f64) {
        // A crack is drawn for every block that is being worked on, even when
        // it needs zero seconds (creative mode).
        let target = self.mining.as_ref().map(|active| {
            let stage = crate::rendering::crack_overlay::STAGES;
            let stage_1 = (active.progress / needed.max(1e-6) * stage as f64).ceil() as u8;
            (active.cell, active.block_id, stage_1.clamp(1, stage as u8))
        });
        let key = target;
        if key == self.crack_key {
            return;
        }
        self.crack_key = key;
        self.crack = None;
        if let Some((cell, _, stage)) = key {
            let mesh = crate::rendering::crack_overlay::mesh(
                chunks.grid,
                cell,
                usize::from(stage),
                self.origin,
                self.basis,
            );
            self.crack = self.mesh_arena.upload(&self.queue, &mesh);
        }
    }

    pub(super) fn refresh_outline(&mut self, chunks: &ChunkStreamer, game: &Game) {
        if game.mode != Mode::Foot {
            self.outline = None;
            self.hud_ui.look = None;
            return;
        }
        let hit = interaction::raycast(game.eye_position(), game.forward_direction(), chunks, 6.0);
        self.hud_ui.look = hit.map(|h| h.block.id);
        if let Some(look) = hit {
            let mesh = scene::block_outline(
                chunks.grid,
                look.cell,
                look.block,
                self.origin,
                self.basis,
                |dx, dy| {
                    let (pos, c) = chunks
                        .grid
                        .offset(look.cell.chunk, look.cell.xyz, [dx, dy, 0]);
                    chunks.chunks.get(&pos).is_some_and(|chunk| {
                        let n = chunk.get(c[0] as usize, c[1] as usize, c[2] as usize);
                        n.accepts_rail()
                    })
                },
            );
            if let Some(gpu) = &mut self.outline {
                gpu.update(&self.device, &self.queue, &mesh);
            } else {
                self.outline = Some(GpuMesh::new(&self.device, &mesh));
            }
        } else {
            self.outline = None;
        }
    }
}

static MESH_OK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static MESH_FAILED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static MESH_EMPTY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn trace_mesh(ok: bool, indices: usize) {
    use std::sync::atomic::Ordering::Relaxed;
    if !ok {
        MESH_FAILED.fetch_add(1, Relaxed);
    } else if indices == 0 {
        MESH_EMPTY.fetch_add(1, Relaxed);
    } else {
        MESH_OK.fetch_add(1, Relaxed);
    }
}

fn mesh_counts() -> (usize, usize, usize) {
    use std::sync::atomic::Ordering::Relaxed;
    (MESH_OK.load(Relaxed), MESH_FAILED.load(Relaxed), MESH_EMPTY.load(Relaxed))
}
