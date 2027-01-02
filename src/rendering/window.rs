//! Planetary surface and orbital views. All GPU positions are rebased to f32
//! only after subtracting an f64 origin. The two views have separate LODs.
use super::mesh_arena::{MeshArena, TerrainGpuMesh};
use crate::{
    game::{Game, Mode},
    navigation::PanelAction,
    rendering::{
        blocks_registry::DynamicBlockRegistry,
        blocks_textures,
        hud_ui::{HudCommand, HudUi},
        menu_ui::{MenuCommand, MenuMode, MenuUi},
        nav_ui::{NavUi, UiCommand},
        scene::{self, Mesh, Vertex},
    },
    universe::planet::Planet,
    voxel::{
        block::Voxel,
        chunk::{ChunkData, ChunkPos},
        interaction::{self, Cell},
        lod::{self, LodBand},
        ship_grid::ShipGrid,
        streamer::ChunkStreamer,
        vertex::VoxelVertex,
    },
};
use glam::{DVec3, Mat4, Quat, Vec3};
use std::{
    error::Error,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use wgpu::util::DeviceExt;

/// AETHER_UNCAPPED: measure at full speed. Held at 60 FPS the video card lowers
/// its clock and every change seems to cost the same.
fn uncapped() -> bool {
    std::env::var_os("AETHER_UNCAPPED").is_some()
}

mod mining;
mod online;
mod session;
mod terrain;
mod autoplay;
mod diagnostics;
mod input;
mod keyboard;
mod viewport_frame;
mod viewport_setup;
use session::*;
pub(crate) use session::{dock_mothership, restore, save_mothership};
use winit::{
    dpi::{PhysicalPosition, PhysicalSize},
    event::{DeviceEvent, ElementState, Event, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, Window, WindowBuilder},
};

struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

impl GpuMesh {
    fn new(device: &wgpu::Device, mesh: &Mesh) -> Self {
        let dummy = [Vertex {
            position: [0.0; 3],
            color: [0.0; 3],
            uv_pat: [0.0; 4],
        }];
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh vertices"),
            contents: bytemuck::cast_slice(if mesh.vertices.is_empty() {
                &dummy
            } else {
                &mesh.vertices
            }),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh indices"),
            contents: bytemuck::cast_slice(if mesh.indices.is_empty() {
                &[0_u32]
            } else {
                &mesh.indices
            }),
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        });
        Self {
            vertices,
            indices,
            count: mesh.indices.len() as u32,
        }
    }
    fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if self.count == 0 {
            return;
        }
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.count, 0, 0..1);
    }
    fn update(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, mesh: &Mesh) {
        let vertices: &[u8] = bytemuck::cast_slice(&mesh.vertices);
        let indices: &[u8] = bytemuck::cast_slice(&mesh.indices);
        if vertices.len() as u64 > self.vertices.size()
            || indices.len() as u64 > self.indices.size()
        {
            *self = Self::new(device, mesh);
            return;
        }
        self.count = mesh.indices.len() as u32;
        if !vertices.is_empty() {
            queue.write_buffer(&self.vertices, 0, vertices);
        }
        if !indices.is_empty() {
            queue.write_buffer(&self.indices, 0, indices);
        }
    }
}

#[derive(Clone, Debug)]
struct MiningSession {
    cell: Cell,
    block_id: u16,
    progress: f64,
}

#[derive(Clone, Copy, Debug)]
struct HullMiningSession {
    cell: [i64; 3],
    block_id: u16,
    progress: f64,
}

#[derive(Clone, Debug)]
enum MineOutcome {
    Started,
    Working,
    Broken,
    NoTarget,
    Failed,
}

/// Windows only supports confining the pointer, so a captured pointer is
/// confined, hidden and returned to the center; look input uses raw motion.
fn capture_mouse(window: &Window, capture: bool) {
    let mode = if capture {
        CursorGrabMode::Confined
    } else {
        CursorGrabMode::None
    };
    if let Err(error) = window.set_cursor_grab(mode) {
        eprintln!("[MOUSE] captura indisponivel: {error}");
    }
    if capture {
        hold_mouse(window);
    } else {
        window.set_cursor_visible(true);
    }
}

fn hold_mouse(window: &Window) {
    let size = window.inner_size();
    let _ = window.set_cursor_position(PhysicalPosition::new(size.width / 2, size.height / 2));
    window.set_cursor_visible(false);
}

/// The rain shelter map: a square of columns around the player, 2 m apart, so
/// a one-block wall is enough to keep the drops outside.
const SHELTER_SIDE: usize = 19;
const SHELTER_STEP_M: f64 = 2.0;

fn shelter_offset(i: usize) -> (f64, f64) {
    let half = (SHELTER_SIDE / 2) as f64;
    (((i % SHELTER_SIDE) as f64 - half) * SHELTER_STEP_M, ((i / SHELTER_SIDE) as f64 - half) * SHELTER_STEP_M)
}

fn shelter_index(dx: f64, dz: f64) -> Option<usize> {
    let half = (SHELTER_SIDE / 2) as i64;
    let x = usize::try_from((dx / SHELTER_STEP_M).round() as i64 + half).ok()?;
    let z = usize::try_from((dz / SHELTER_STEP_M).round() as i64 + half).ok()?;
    (x < SHELTER_SIDE && z < SHELTER_SIDE).then_some(z * SHELTER_SIDE + x)
}

#[cfg(test)]
#[test]
fn shelter_cells_round_trip() {
    for i in 0..SHELTER_SIDE * SHELTER_SIDE {
        let (dx, dz) = shelter_offset(i);
        assert_eq!(shelter_index(dx + 0.9, dz - 0.9), Some(i));
    }
    assert_eq!(shelter_index(-60.0, 0.0), None);
    assert_eq!(shelter_index(0.0, 60.0), None);
}

struct Viewport {
    surface: wgpu::Surface<'static>,
    device: Arc<wgpu::Device>,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// Main depth target plus the snapshot the water pass reads.
    water_depth: super::water_depth::WaterDepth,
    film: super::film::Film,
    gpu_timer: Option<super::gpu_timer::GpuTimer>,
    /// Name, kind and driver of the graphics card.
    gpu_name: String,
    rays: super::rays::Rays,
    /// Sun shadow map sampled by the terrain shader (bind group 3).
    shadow: super::shadow::Shadow,
    window: Arc<Window>,
    pipeline: wgpu::RenderPipeline,
    wireframe_pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    /// Data-driven materials; shares the procedural texture array with the
    /// terrain pipeline.
    texture_bind_group: wgpu::BindGroup,
    terrain_pipeline: wgpu::RenderPipeline,
    horizon_pipeline: wgpu::RenderPipeline,
    horizon: super::horizon_view::Horizon,
    /// Chunk meshes came or went since the horizon was masked.
    mask_dirty: bool,
    liquid_pipeline: wgpu::RenderPipeline,
    crack_pipeline: wgpu::RenderPipeline,
    cover_pipeline: wgpu::RenderPipeline,
    ground_cover: TerrainGpuMesh,
    cover_state: (u64, usize),
    /// Frame origin the ground cover on screen was built for.
    cover_origin: DVec3,
    crack: Option<TerrainGpuMesh>,
    crack_key: Option<(crate::voxel::interaction::Cell, u16, u8)>,
    blocks: Arc<DynamicBlockRegistry>,
    fragment_palette: Vec<[[f32; 3]; 16]>,
    terrain: std::collections::HashMap<ChunkPos, (u64, bool, TerrainGpuMesh, TerrainGpuMesh)>,
    terrain_planet_seed: u64,
    mesh_arena: MeshArena,
    terrain_jobs: super::terrain_jobs::TerrainJobs,
    mesh_pending: std::collections::HashMap<ChunkPos, (u64, bool)>,
    mesh_epoch: u64,
    far_pending: bool,
    visibility_end: f32,
    far_dirty: bool,
    far_updated: Instant,
    /// When the pending far-ring job was queued (watchdog).
    far_submitted: Instant,
    /// Where the silhouettes were last looked for.
    far_anchor: DVec3,
    /// Mothership hull mesh; rebuilt per frame because its geometry is
    /// expressed relative to the camera origin/basis (the hull carries no
    /// rotation yet, only translation between frames).
    mothership: GpuMesh,
    hull_key: Option<(DVec3, u64, super::ship_art::Trophies)>,
    /// Mothership mesh in hull coordinates and the revision it was built for.
    hull_mesh: Option<(u64, super::ship_art::Trophies, scene::Mesh)>,
    actors: GpuMesh,
    props: GpuMesh,
    prop_field: super::prop_field::PropField,
    hot_springs: Vec<DVec3>,
    steam_clock: f64,
    /// Rain shelter around the player: world centre and a grid of
    /// columns that have solid blocks (canopy, roof, overhang) overhead.
    rain_shelter: (DVec3, [bool; SHELTER_SIDE * SHELTER_SIDE]),
    /// Per shelter cell: height (m above the eye) and leaf colour of the
    /// canopy overhead; height 0 = no foliage. Falling leaves spawn there.
    leaf_canopy: [(f32, u8); SHELTER_SIDE * SHELTER_SIDE],
    /// Petal colour while the trees overhead flower.
    petals: Option<[f32; 3]>,
    /// 0 dry .. 1 soaked; rises in rain and dries slowly afterwards.
    wetness: f32,
    shelter_clock: f64,
    globe: Option<GpuMesh>,
    orbital: super::orbital::Orbital,
    /// Planet seen through the mothership windows: (seed, base mesh, GPU).
    hull_globe: Option<(u64, Mesh, GpuMesh)>,
    /// CPU globe meshes for the current planet: (seed, hull detail, orbit).
    /// Built off the render thread (300–600 ms each on rugged worlds).
    globe_cache: Option<(u64, Mesh, Mesh)>,
    globe_job: Option<(u64, std::sync::mpsc::Receiver<(Mesh, Mesh)>)>,
    orbit_ship: Option<GpuMesh>,
    outline: Option<GpuMesh>,
    mining: Option<MiningSession>,
    /// When the last creative block broke (break rhythm).
    creative_break: Option<std::time::Instant>,
    /// In-progress hull mining (grid-local cells).
    hull_mining: Option<HullMiningSession>,
    /// egui navigation overlay (built lazily, painted in the same view).
    ui: NavUi,
    /// CRT boot/pause terminal overlay.
    menu_ui: MenuUi,
    /// Gameplay HUD: "ACOPLAR À NAVE MÃE" prompt in vacuum orbit.
    hud_ui: HudUi,
    gpu_particles: crate::rendering::gpu_particles::GpuParticles,
    sky: crate::rendering::sky::Sky,
    clouds: crate::rendering::clouds::Clouds,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
    cloud_time: f32,
    /// 0..1 fraction of the chase distance kept clear of terrain.
    camera_clearance: f32,
    capture: Option<(PathBuf, f32)>,
}


/// Initial app state passed from the launcher (`--menu` boots into the CRT
/// boot menu; default starts playing directly for one-click play).
#[derive(Clone, Copy, PartialEq, Eq)]
enum AppState {
    MainMenu,
    Playing,
    Paused,
    Loading,
}

pub fn run(
    planet: Planet,
    seeded: [(ChunkPos, ChunkData); 3],
    world_seed: u64,
    save_dir: Option<PathBuf>,
    start_in_menu: bool,
) -> Result<(), Box<dyn Error>> {
    crate::universe::hydrology::never_build_on_this_thread();
    crate::core::threads::never_look_hung();
    let opening = Instant::now();
    let library_root = save_dir.clone();
    let _claim = library_root.as_deref().map(crate::universe_library::claim).transpose()?;
    let mut save_dir = save_dir.as_deref().map(crate::universe_library::active);
    let event_loop = EventLoop::new()?;
    let mut preferences = crate::preferences::Preferences::load();
    let automated = std::env::var_os("AETHER_BENCHMARK_SECONDS").is_some()
        || std::env::var_os("AETHER_SMOKE_SCENARIO").is_some();
    let window = Arc::new(
        WindowBuilder::new()
            // Full screen comes later: until the first frame the title is all
            // there is to read.
            .with_title("Jaramelocraft · abrindo o jogo, aguarde. Na primeira vez demora mais.")
            .with_inner_size(PhysicalSize::new(1280, 720))
            .build(&event_loop)?,
    );
    let mut game = Game::new(planet, world_seed);
    let mut chunks = match try_restore_mothership(save_dir.as_deref(), world_seed, save_dir.clone())
    {
        Some((restored_game, restored_chunks)) => {
            game = restored_game;
            restored_chunks
        }
        None => {
            dock_mothership(&mut game);
            game.park_in_orbit();
            let mut streamer = ChunkStreamer::new(
                world_seed,
                game.planet.seed,
                game.planet.radius_m,
                save_dir.clone(),
            );
            streamer.seed(seeded);
            streamer.request(game.position());
            streamer
        }
    };
    load_fluids(&mut game, save_dir.as_deref());
    preferences.apply(&mut game);
    if automated || std::env::var_os("AETHER_SMOKE_SCENARIO").is_some() {
        game.controls_open = false;
    }
    if let Ok(time) = std::env::var("AETHER_VISUAL_TIME") {
        if let Ok(phase) = time.parse::<f64>() {
            game.environment
                .set_day_fraction(phase, game.astronaut.to_array());
            game.first_person = true;
            game.pitch = 0.30;
        }
    }
    // QA: deterministic boots on the surface for walking/visibility captures.
    // Never active in a normal launch; the player's save is still untouched.
    if std::env::var_os("AETHER_START_SURFACE").is_some() {
        let direction = std::env::var("AETHER_SURFACE_SITE")
            .ok()
            .and_then(|site| {
                let (u, v) = site.split_once(',')?;
                Some(super::planet_scanner::direction(
                    u.trim().parse().ok()?,
                    v.trim().parse().ok()?,
                ))
            })
            .or_else(|| {
                game.landing_site
                    .and_then(|p| DVec3::from_array(p).try_normalize())
            })
            .unwrap_or_else(|| game.position().normalize());
        let east = direction.any_orthonormal_vector();
        let north = direction.cross(east);
        let start_core = crate::core::math::Vec3d::new(direction.x, direction.y, direction.z);
        let mut site = (
            direction,
            game.generator
                .column(start_core, game.planet.radius_m)
                .ground(),
        );
        'rings: for ring in 0..12 {
            let radius = ring as f64 * 0.003;
            for step in 0..16 {
                let angle = step as f64 * std::f64::consts::TAU / 16.0;
                let d =
                    (direction + east * (radius * angle.cos()) + north * (radius * angle.sin()))
                        .normalize();
                let core = crate::core::math::Vec3d::new(d.x, d.y, d.z);
                let column = game.generator.column(core, game.planet.radius_m);
                let ground = column.ground();
                if column.water_level().map_or(true, |level| level <= ground) {
                    site = (d, ground);
                    break 'rings;
                }
            }
        }
        let (direction, surface) = site;
        game.astronaut = direction * (surface + 2.2);
        game.ship = if std::env::var_os("AETHER_SSTO_DISTANT").is_some() {
            direction * (game.planet.radius_m + crate::travel::ORBIT_ALTITUDE_M)
        } else {
            // Park the SSTO beside the astronaut, never around the camera:
            // a ship centred under the spawn hides the whole scene inside
            // its hull in QA captures.
            let side = direction.any_orthonormal_vector();
            let parked = (direction + side * (9.0 / game.planet.radius_m)).normalize();
            let parked_ground = game.generator.exterior_radius(
                crate::core::math::Vec3d::new(parked.x, parked.y, parked.z),
                game.planet.radius_m,
            );
            parked * (parked_ground + 1.3)
        };
        eprintln!(
            "[QA] dry site ground={surface:.0} m water={:?} biome={}",
            game.generator
                .column(
                    crate::core::math::Vec3d::new(direction.x, direction.y, direction.z),
                    game.planet.radius_m
                )
                .water_level(),
            game.generator
                .biome_at(crate::game::to_core(game.astronaut))
                .name()
        );
        // Local noon at this point; a phase computed for the orbital start
        // would leave the surface capture in night. Sample the sun at two
        // known phases and solve for the one that puts it overhead here.
        let here = game.astronaut.to_array();
        game.environment.set_day_fraction(0.0, here);
        let c = game.environment.sun_elevation(here);
        game.environment.set_day_fraction(0.25, here);
        let s = game.environment.sun_elevation(here);
        game.environment
            .set_day_fraction(s.atan2(c) / std::f64::consts::TAU, here);
        eprintln!(
            "[QA] daylight={:.2} ship_offset={:.1} m",
            game.environment.daylight,
            game.ship.distance(game.astronaut)
        );
        game.pitch = -0.08;
        game.mode = Mode::Foot;
        game.orbit_view = false;
        game.transfer = None;
        game.ssto_recall = None;
        game.ssto_orbiting = false;
        game.first_person = true;
        game.grounded = true;
        game.vertical_speed = 0.0;
        game.foot_velocity = DVec3::ZERO;
        chunks.request(game.stream_position());
        eprintln!(
            "[QA] surface start at {:.0} m radius",
            game.position().length()
        );
        if std::env::var_os("AETHER_SSTO_LAND").is_some() {
            game.mode = Mode::Ship;
            game.grounded = false;
            eprintln!(
                "[QA] SSTO land: mode={:?} altitude={:.1} ship_len={:.1}",
                game.mode,
                game.altitude(),
                game.ship.length()
            );
            let started = game.begin_transfer(true);
            eprintln!(
                "[QA] SSTO land started={} transfer={:?}",
                started,
                game.transfer.is_some()
            );
            let mut last = 0.0;
            for i in 0..600 {
                game.tick_transfer(0.05);
                if i % 60 == 0 {
                    eprintln!(
                        "[QA] t={:.1} altitude={:.1} ship_len={:.1}",
                        i as f64 * 0.05,
                        game.altitude(),
                        game.ship.length()
                    );
                }
                last = game.altitude();
            }
            eprintln!("[QA] SSTO land altitude={last:.1} mode={:?}", game.mode);
        }
    }
    let mut world_seed = game.navigation.galaxy_seed();
    let mut previous_save_dir = save_dir.clone();
    let mut online = online::Online::default();
    let mut viewport = pollster::block_on(Viewport::new(window.clone(), &game, &chunks))?;
    window.set_title(&format!("Jaramelocraft · Beta {}", super::menu_ui::VERSION));
    if preferences.fullscreen && !automated {
        window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
    }
    eprintln!("[INÍCIO] Jogo aberto em {:.1} s.", opening.elapsed().as_secs_f64());
    viewport.ui.set_save_dir(save_dir.clone());
    viewport.menu_ui.set_save_dir(save_dir.clone());
    viewport.menu_ui.library_root = library_root.clone();
    viewport.menu_ui.refresh_library();
    let mut last = Instant::now();
    let mut next_frame = Instant::now();
    crate::core::threads::fine_timer();
    crate::core::threads::raise_render_priority();
    // Automated runs keep full rate even without window focus.
    let automated = std::env::var_os("AETHER_SMOKE_SCENARIO").is_some();
    // Fixed-step simulation: physics/AI tick at clock::STEP_S, rendering
    // interpolates the astronaut and SSTO between the last two ticks.
    let mut sim_clock = crate::core::clock::Clock::default();
    let mut previous_astronaut = DVec3::ZERO;
    let mut previous_ship = DVec3::ZERO;
    let mut app_state = if start_in_menu {
        AppState::MainMenu
    } else {
        AppState::Loading
    };
    // Novo universo pedido em modo criativo: aplicado quando ele for gerado.
    let mut start_creative = false;
    let mut start_demiurge = false;
    // Inside the training ground: the save directory to go back to.
    let mut training_from: Option<Option<PathBuf>> = None;
    let mut journey = if start_in_menu {
        None
    } else {
        Some(super::journey::Journey::new(
            super::journey::Destination::Current,
        ))
    };
    let mut title_update = last;
    let mut autosave = last;
    let mut cursor_grabbed = false;
    let mut window_focused = true;
    let (mut mine_active, mut mine_broken) = (false, None::<Instant>);
    let audio = crate::audio::AudioThread::spawn();
    if audio.is_none() {
        eprintln!("[AUDIO] Nenhum dispositivo de som; o jogo seguirá em silêncio.");
    }
    // Automated runs exercise the mixer without playing through the speakers.
    let audio_muted = std::env::var_os("AETHER_SMOKE_SCENARIO").is_some()
        || std::env::var_os("AETHER_BENCHMARK_SECONDS").is_some();
    // Keyboard combos and double taps.
    let mut keys = keyboard::KeyState::default();
    let mut pad = input::PadInput::default();
    let mut probe = super::frame_probe::FrameProbe::new();
    // Previous frame's segments: pre, game, stream, receive, mesh, title, render.
    let mut prev_parts = [0.0_f64; 7];
    let spike_log = std::env::var_os("AETHER_FRAME_LOG").is_some();
    let probe_spawn = game.astronaut;
    // Opt-in QA scenarios and walk benchmark (environment variables only).
    let mut diag = diagnostics::Diagnostics::new();
    event_loop.set_control_flow(ControlFlow::WaitUntil(
        Instant::now() + Duration::from_millis(16),
    ));
    event_loop.run(move |event, target| match event {
        Event::WindowEvent { window_id, event } if window_id == window.id() => {
            // Feed egui the event first; when the panel has focus it owns Tab/Enter/Up/Down
            // (which the game no longer consumes).
            // Keys go to the interface only while a screen that uses them
            // is open. In plain play a button that kept focus from an
            // earlier click would otherwise fire on Space or Enter.
            let is_key = matches!(event, WindowEvent::KeyboardInput { .. } | WindowEvent::Ime(_));
            let ui_screen = app_state != AppState::Playing
                || game.inventory_open
                || game.journal_open
                || game.open_book.is_some()
                || game.core_open
                || game.demiurge.open
                || game.chat.open
                || game.controls_open
                || game.navigation.panel_open()
                || viewport.ui.scanner_open();
            if !is_key || ui_screen {
                let _ = viewport.ui.on_event(&window, &event);
                let _ = viewport.menu_ui.on_event(&window, &event);
                let _ = viewport.hud_ui.on_event(&window, &event);
            }
            match event {
                WindowEvent::CursorMoved { position, .. } => pad.cursor = position,
                WindowEvent::CloseRequested => {
                    if !automated { crate::preferences::Preferences::capture(&game, window.fullscreen().is_some()).save(); }
                    online.quit(&mut game, &mut chunks);
                    if crate::session_save::save(&game, save_dir.as_deref(), true) || automated {
                        target.exit();
                    } else {
                        viewport.menu_ui.unsaved = true;
                    }
                },
                WindowEvent::Resized(size) => {
                    viewport.resize(size);
                    // The confinement rectangle follows the new client area.
                    if cursor_grabbed { capture_mouse(&window, true); }
                }
                WindowEvent::Focused(focused) => {
                    window_focused = focused;
                    if !focused {
                        game.input = Default::default();
                        if cursor_grabbed { cursor_grabbed = false; capture_mouse(&window, false); }
                    }
                }
                WindowEvent::MouseWheel { delta, .. } if app_state == AppState::Playing && !game.paused_by_panel() => {
                    let y = match delta { MouseScrollDelta::LineDelta(_, y) => y, MouseScrollDelta::PixelDelta(p) => p.y as f32 };
                    if game.tuning() {
                        game.tune_fork(y.signum() as i32);
                    } else {
                        game.inventory.selected = (game.inventory.selected as i32 - y.signum() as i32).rem_euclid(9) as usize;
                    }
                }
                WindowEvent::MouseInput { state, button, .. } if input::hands_free(&game, &viewport, app_state) => {
                    input::mouse_button(button, state == ElementState::Pressed, &mut game, &mut chunks, &mut viewport, save_dir.as_deref());
                }
                WindowEvent::KeyboardInput { event, .. } => {
                    keyboard::handle_key(&mut keys, &event, &mut game, &chunks, &mut viewport, &mut app_state, &mut cursor_grabbed, &window, save_dir.as_deref());
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                // Explicit diagnostics only. Exercise the game's own actions,
                // not operating-system input or the user's desktop.
                diag.smoke_step(now, &mut game, &mut chunks, &mut viewport, &mut app_state, &mut journey, save_dir.as_deref(), target);
                let frame_ms = (now - last).as_secs_f64() * 1000.0;
                let dt = (frame_ms / 1000.0).min(0.05);
                viewport.cloud_time += dt as f32;
                let fps = 1000.0 / frame_ms.max(0.001);
                game.fps = fps;
                if window_focused {
                    pad.frame(dt, &mut keys, &mut game, &mut chunks, &mut viewport, &mut app_state, &mut cursor_grabbed, &window, save_dir.as_deref());
                }
                if probe.walking() && std::env::var_os("AETHER_WORLDGEN_SCENE").is_none() { game.input.forward = true; game.first_person = true; }
                // Diagnostic: AETHER_SHIP_SHOT=bridge|cryo|refit|out frames the mothership.
                if let (Ok(shot), Some(grid), true) = (std::env::var("AETHER_SHIP_SHOT"), game.mothership.as_ref(), diag.smoke_start.elapsed().as_secs_f64() > 4.0) {
                    let deck = (-grid.half_sizes[1] + 1) as f64 + crate::core::player::PLAYER_TORSO_HEIGHT_M;
                    game.input.forward = false;
                    match shot.as_str() {
                        "out" => {
                            eprintln!("[SHIP SHOT] coleta={:?}", game.sources_nearby());
                            game.ship = grid.to_world(DVec3::new(330.0, 70.0, 40.0));
                            game.ship_velocity = DVec3::ZERO;
                            game.mode = Mode::Ship;
                            game.first_person = false;
                            game.yaw = -std::f64::consts::FRAC_PI_2;
                            game.pitch = -0.2;
                        }
                        "window" => {
                            game.astronaut = grid.to_world(DVec3::new(6.5, deck, 22.9));
                            game.first_person = true;
                            game.yaw = 0.0;
                            game.pitch = -1.3;
                            eprintln!("[SHIP SHOT] half={:?} new_layout={} astronaut_local={:?}", grid.half_sizes, super::ship_art::has_new_layout(grid), grid.to_local(game.astronaut));
                        }
                        "side" => {
                            game.astronaut = grid.to_world(DVec3::new(15.5, deck, 23.5));
                            game.first_person = true;
                            game.yaw = std::f64::consts::FRAC_PI_2;
                            game.pitch = -0.35;
                        }
                        "refit" => {
                            game.astronaut = grid.to_world(DVec3::new(-4.0, deck, -13.5));
                            game.first_person = true;
                            game.yaw = -std::f64::consts::FRAC_PI_2;
                            game.pitch = 0.15;
                        }
                        "cryo" => {
                            game.astronaut = grid.to_world(DVec3::new(-10.0, deck, 2.0));
                            game.first_person = true;
                            game.yaw = 0.0;
                            game.pitch = -0.2;
                        }
                        _ => {
                            game.astronaut = grid.to_world(DVec3::new(0.5, deck, 15.0));
                            game.first_person = true;
                            game.yaw = 0.0;
                            game.pitch = 0.05;
                        }
                    }
                    if diag.smoke_start.elapsed().as_secs_f64() > 7.0 {
                        if let Some(capture) = &mut viewport.capture { capture.1 = 0.0; }
                    }
                }
                // Diagnostic: stand still and dig the block in front of the feet.
                // AETHER_MINE_SHOT=crack|chips takes the capture at that moment.
                if let (Ok(shot), Mode::Foot) = (std::env::var("AETHER_MINE_SHOT"), game.mode) {
                    game.first_person = true;
                    game.input.forward = false;
                    game.pitch = -1.0;
                    game.input.mine = true;
                    if let Some(active) = &viewport.mining {
                        mine_active = true;
                        let needed = crate::tools::mining_seconds(active.block_id, game.inventory.selected_tool())
                            / game.progress.mining_factor();
                        if shot == "crack" && active.progress / needed > 0.75 {
                            if let Some(capture) = &mut viewport.capture { capture.1 = 0.0; }
                        }
                    } else if mine_active {
                        mine_active = false;
                        if shot == "chips" { mine_broken.get_or_insert(now); }
                    }
                    if mine_broken.is_some_and(|at| at.elapsed().as_secs_f64() > 0.15) {
                        if let Some(capture) = &mut viewport.capture { capture.1 = 0.0; }
                    }
                }
                online.receive(&mut game, &mut chunks, &mut viewport, &mut save_dir, &mut journey, &mut app_state, dt);
                let live = online.live(&game);
                if let Some(load) = journey.as_mut() {
                    if !load.applied && load.started.elapsed().as_secs_f32() > 0.15 {
                        use super::journey::Destination;
                        if let Some(session) = online.session.as_mut().filter(|_| live) {
                            session.depart(&game, &mut chunks);
                        }
                        // The training ground has no ship and no sky to go to.
                        if game.training.is_some() && !matches!(load.destination, Destination::Current | Destination::Training) {
                            game.chat.print("O treino acontece só aqui. Volte ao menu para viajar.");
                            load.destination = Destination::Current;
                        }
                        match load.destination {
                            Destination::Current => {},
                            Destination::Visit => {
                                online.enter(&mut game, &mut chunks, &mut viewport);
                                world_seed = game.navigation.galaxy_seed();
                            }
                            Destination::NewUniverse(seed) => {
                                if !crate::session_save::save(&game, save_dir.as_deref(), true) {
                                    viewport.menu_ui.unsaved = true;
                                    load.destination = Destination::Current;
                                    load.applied = true;
                                    return;
                                }
                                if let Some(root)=library_root.as_deref() {
                                    match crate::universe_library::create(root,seed) {
                                        Ok(path)=>save_dir=Some(path),
                                        Err(error)=>{
                                            viewport.menu_ui.library_message=format!("Não foi possível criar universo: {error}");
                                            load.destination=Destination::Current;
                                            load.applied=true;
                                            return;
                                        }
                                    }
                                }
                                new_game_with_seed(&mut game, &mut chunks, &mut viewport, save_dir.as_deref(), seed);
                                world_seed = seed;
                                let creative = std::mem::take(&mut start_creative);
                                game.inventory.set_creative(creative);
                                game.creative_flying = false;
                                if std::mem::take(&mut start_demiurge) {
                                    game.set_demiurge(true);
                                    game.chat.print("Modo demiurgo. U abre o menu: viajar para qualquer estrela, criar planetas e espécies.");
                                } else if creative {
                                    game.chat.print("Modo criativo. E abre o catálogo e o construtor; espaço duas vezes voa; /construtor lista os comandos.");
                                }
                                crate::session_save::save(&game,save_dir.as_deref(),true);
                                if let (Some(root),Some(path))=(library_root.as_deref(),save_dir.as_deref()) {let _=crate::universe_library::select(root,path);}
                            },
                            Destination::Training => {
                                if !crate::session_save::save(&game, save_dir.as_deref(), true) {
                                    viewport.menu_ui.unsaved = true;
                                    load.destination = Destination::Current;
                                    load.applied = true;
                                    return;
                                }
                                // Nothing of the lessons reaches a save.
                                training_from = Some(save_dir.take());
                                let (mut fresh, store) = crate::game::training::start();
                                crate::preferences::Preferences::capture(&game, false).apply(&mut fresh);
                                chunks = ChunkStreamer::with_store(fresh.planet.seed, fresh.planet.radius_m, Some(store));
                                game = fresh;
                                chunks.request(game.stream_position());
                                viewport.remesh(&chunks, &game);
                            }
                            Destination::Saved => {
                                if !resume_world_from_save(&mut game, &mut chunks, &mut viewport, save_dir.as_deref(), world_seed) {
                                    save_dir=previous_save_dir.clone();
                                    viewport.menu_ui.library_message="Falha ao carregar: universo anterior preservado.".into();
                                } else if let (Some(root),Some(path))=(library_root.as_deref(),save_dir.as_deref()) {
                                    let _=crate::universe_library::select(root,path);
                                }
                                world_seed = game.navigation.galaxy_seed();
                            },
                            Destination::Planet(index) => jump_world_to_planet(&mut game, &mut chunks, &mut viewport, save_dir.as_deref(), index),
                            Destination::Leap(sector, planet) => leap_world(&mut game, &mut chunks, &mut viewport, save_dir.as_deref(), sector, planet),
                            Destination::System(sector) => {
                                let note = game.record_voyage(sector);
                                jump_world_to_new_system(&mut game, &mut chunks, &mut viewport, save_dir.as_deref(), sector);
                                game.chat.print(note);
                            }
                            Destination::Loop(years) => {
                                let note = game.loop_voyage(years).unwrap_or_else(str::to_string);
                                crate::session_save::save(&game, save_dir.as_deref(), true);
                                game.chat.print(note);
                            }
                        }
                        game.input = crate::game::Input::default();
                        game.inventory_open = false;
                        if game.navigation.panel_open() {game.navigation.toggle_panel();}
                        load.applied = true;
                        viewport.ui.set_save_dir(save_dir.clone());
                        viewport.menu_ui.set_save_dir(save_dir.clone());
                        viewport.menu_ui.refresh_library();
                    }
                }
                if let Some(transfer) = game.transfer.as_mut() {
                    if transfer.landing {
                        // Hover until the pad's voxel data is resident (needed for
                        // collision). Only voxel data is required: a fully solid
                        // pad chunk has no mesh and would otherwise hold forever.
                        // tick_transfer caps the wait at MAX_HOLD_S.
                        let site = DVec3::from_array(transfer.to);
                        let pad = chunks.grid.chunk(site - site.normalize() * 2.0);
                        transfer.hold = !chunks.chunks.contains_key(&pad);
                    }
                }
                if std::env::var_os("AETHER_OPEN_INVENTORY").is_some() && app_state == AppState::Playing {
                    game.inventory_open = true;
                }
                // With company the world does not wait for anybody's menus.
                // The warning lives in the pause menu.
                if viewport.menu_ui.unsaved && app_state == AppState::Playing {
                    app_state = AppState::Paused;
                    if cursor_grabbed { cursor_grabbed = false; capture_mouse(&window, false); }
                }
                let hands_off = app_state == AppState::Paused || game.paused_by_panel();
                let stepping = matches!(app_state, AppState::Playing | AppState::Paused) && (live || !hands_off);
                if live && hands_off {
                    game.input = Default::default();
                }
                let game_start = Instant::now();
                let pre_ms = (game_start - now).as_secs_f64() * 1000.0;
                if stepping {
                    let steps = sim_clock.advance(frame_ms / 1000.0);
                    if let Some(before) = game.advance(steps, &mut chunks) {
                        (previous_astronaut, previous_ship) = before;
                    }
                    if game.bot.is_some() {
                        viewport.remesh(&chunks, &game);
                    }
                } else {
                    sim_clock.reset();
                    previous_astronaut = game.astronaut;
                    previous_ship = game.ship;
                }
                if std::env::var_os("AETHER_VISUAL_CLEAR").is_some() { game.environment.weather=crate::simulation::environment::Weather::Clear; }
                // Diagnóstico: AETHER_ARM_POSE=0..1 congela o braço nessa fase do golpe.
                if let Some(phase) = std::env::var("AETHER_ARM_POSE").ok().and_then(|v| v.parse::<f64>().ok()) {
                    game.arm_phase = phase.rem_euclid(1.0);
                    game.arm_active = 1.0;
                    // Park the landed ship behind the player so it does not fill the view.
                    let behind = game.astronaut - game.forward_direction() * 40.0;
                    game.ship = behind.normalize() * game.astronaut.length();
                }
                // Diagnóstico: AETHER_WEATHER=rain|acid|snow|dust|fog força o clima.
                if let Ok(kind) = std::env::var("AETHER_WEATHER") {
                    use crate::simulation::environment::Weather as W;
                    game.environment.weather = match kind.as_str() {
                        "rain" => W::Rain,
                        "acid" => W::AcidRain,
                        "snow" => W::CryoBlizzard,
                        "dust" => W::DustStorm,
                        "fog" => W::Fog,
                        "ash" => W::AshFall,
                        "methane" => W::MethaneRain,
                        "frost" => W::VolatileSnow,
                        "lightning" => W::ElectricStorm,
                        "ion" => W::IonStorm,
                        "clear" => W::Clear,
                        _ => game.environment.weather,
                    };
                }
                let game_ms = game_start.elapsed().as_secs_f64() * 1000.0;
                last = now;
                // When the SSTO is in orbit (above ~1.5 km) the surface is far
                // below: drop the loaded chunks entirely so we don't keep
                // generating atmosphere/solid rock the player can never reach.
                // A landing SSTO streams its touchdown site (stream_position
                // returns the pad) so terrain is resident before arrival.
                let landing = game.transfer.as_ref().is_some_and(|t| t.landing);
                // Hysteresis: low flight (hops, climbs, banking over hills)
                // used to cross 120 m and evict everything, so the descent
                // found no terrain. Only real ascent drops the shell.
                let orbit_floor = if chunks.radius == 0 { 600.0 } else { 1500.0 };
                let in_orbit = game.altitude() > orbit_floor && !landing;
                // Skimming the land at speed, blocks 1 m wide pass by before
                // they are drawn: the distant land gets their share of the CPU.
                let skimming = game.skimming(chunks.radius == 0) && !landing;
                let in_orbit = in_orbit || skimming;
                let stream_radius = if in_orbit { 0 } else { game.stream_radius };
                if chunks.radius != stream_radius {
                    chunks.set_radius(stream_radius);
                    viewport.remesh(&chunks, &game);
                }
                let request_start = Instant::now();
                chunks.look = game.forward_direction();
                if in_orbit {
                    chunks.idle();
                }
                viewport.hud_ui.chunk_load = chunks.load();
                if !in_orbit
                    && (stepping || app_state == AppState::Loading)
                    && chunks.request(game.stream_position())
                {
                    viewport.remesh(&chunks, &game);
                }
                let streaming_ms = request_start.elapsed().as_secs_f64() * 1000.0;
                // Creative builder commands queued by the chat or the inventory.
                if !game.builder.pending.is_empty() && crate::builder::apply(&mut game, &mut chunks) {
                    viewport.remesh(&chunks, &game);
                }
                let mut broken = false;
                if stepping && game.input.mine {
                    if game.mode == Mode::Mothership {
                        match viewport.mine_hull(&mut game, dt) {
                            MineOutcome::Broken => save_mothership(&game, save_dir.as_deref()),
                            MineOutcome::Failed => eprintln!("Could not save the hull change."),
                            MineOutcome::NoTarget => viewport.stop_hull_mining(),
                            MineOutcome::Started | MineOutcome::Working => {}
                        }
                    } else if game.mode == Mode::Foot {
                        match viewport.mine(&mut chunks, &mut game, dt) {
                            MineOutcome::Broken => broken = true,
                            MineOutcome::Failed => {
                                eprintln!("Could not save that block change.")
                            }
                            MineOutcome::NoTarget => viewport.stop_mining(),
                            MineOutcome::Started | MineOutcome::Working => {}
                        }
                    }
                } else {
                    viewport.stop_mining();
                    viewport.stop_hull_mining();
                }
                let receive_start = Instant::now();
                if stepping || app_state == AppState::Loading {
                    match chunks.receive() {
                        Ok(true) => viewport.remesh(&chunks, &game),
                        Ok(false) => {},
                        Err(error) => {
                            // Usually a file locked for a moment: the chunk is asked for again.
                            eprintln!("Saved terrain not read: {error}");
                            const AVISO: &str = "Um trecho do terreno salvo não abriu; tentando de novo.";
                            if !game.chat.log.iter().rev().take(5).any(|l| l == AVISO) {
                                game.chat.print(AVISO);
                            }
                        }
                    }
                }
                let receive_ms = receive_start.elapsed().as_secs_f64() * 1000.0;
                if stepping {
                    broken |= game.tick_world(dt, &mut chunks);
                }
                if broken {
                    viewport.remesh(&chunks, &game);
                }
                if let Some(session) = online.session.as_mut() {
                    session.send(&mut game, &mut chunks, dt);
                }
                let want_grab = window_focused && !viewport.ui.scanner_open() && probe.seconds.is_none() && app_state == AppState::Playing && (game.mode != Mode::Ship || game.transfer.is_none() && !game.ssto_orbiting)
                    && !game.paused_by_panel() && !game.controls_open;
                if want_grab != cursor_grabbed {
                    cursor_grabbed = want_grab;
                    capture_mouse(&window, want_grab);
                }
                let mesh_start = Instant::now();
                if app_state != AppState::MainMenu {
                viewport.refresh_outline(&chunks, &game);
                let needed = match viewport.mining.as_ref() {
                    Some(_) if game.inventory.creative => 0.0,
                    Some(active) => {
                        crate::tools::mining_seconds(active.block_id, game.inventory.selected_tool())
                            / game.progress.mining_factor()
                    }
                    None => 1.0,
                };
                viewport.service_crack(&chunks, &game, needed.max(0.05));
                if !game.first_person {
                    viewport.update_camera_clearance(&chunks, &game, dt);
                }
                viewport.refresh_rain_shelter(&chunks, &game, dt);
                let t_terrain = Instant::now();
                viewport.service_terrain(&mut chunks, &game);
                let t_props = Instant::now();
                viewport.service_props(&mut game,&chunks);
                if spike_log {
                    let (a, b) = (t_props.duration_since(t_terrain).as_secs_f64() * 1000.0, t_props.elapsed().as_secs_f64() * 1000.0);
                    if a + b > 300.0 {
                        eprintln!("[MESH STEP] service_terrain {a:.0} ms, service_props {b:.0} ms");
                    }
                }
                }
                if let Some(load) = journey.as_ref() {
                    // Arrival gate: real generated chunks + uploaded GPU meshes
                    // around the destination, never only a timer.
                    let arrival = chunks.arrival_set(game.stream_position());
                    let total = arrival.len().max(1);
                    let generated = arrival.iter().filter(|p| chunks.chunks.contains_key(p)).count();
                    let uploaded = arrival.iter().filter(|p| viewport.terrain.contains_key(p)).count();
                    let elapsed = load.started.elapsed().as_secs_f32();
                    let minimum = load.minimum_seconds();
                    let readiness = if load.applied { (generated + uploaded) as f32 / (2 * total) as f32 } else { 0.0 };
                    viewport.menu_ui.loading_title = load.title();
                    viewport.menu_ui.loading_elapsed = elapsed;
                    viewport.menu_ui.loading_transit = load.in_transit();
                    if load.applied {
                        // Destination atmosphere is only known after the jump.
                        let h = crate::rendering::sky_profile::SkyProfile::for_planet(&game.planet).horizon;
                        viewport.menu_ui.loading_tint = h.map(|c| (c * 255.0).clamp(0.0, 255.0) as u8);
                    }
                    viewport.menu_ui.loading_progress = readiness.min(elapsed / minimum).clamp(0.0, 1.0);
                    viewport.menu_ui.loading_status = if !load.applied {
                        load.phase(elapsed, false).into()
                    } else {
                        format!(
                            "{}\n{} · {} · {}\nTerreno {generated}/{total} · malhas {uploaded}/{total}",
                            load.phase(elapsed, generated == total && uploaded == total),
                            game.navigation.system_name(),
                            game.navigation.body_label(game.active_planet),
                            crate::rendering::sky_profile::SkyProfile::for_planet(&game.planet).name,
                        )
                    };
                    // Arriving in orbit (mothership, SSTO parked above the sky):
                    // terrain streaming is off up there by design, so there is
                    // nothing to wait for. Previously this always ran into the
                    // 30 s safety timeout on every boot and planet transfer.
                    let orbital = game.altitude() > crate::game::SKY_M
                        && !game.transfer.as_ref().is_some_and(|t| t.landing);
                    let ready = orbital || (generated == total && uploaded == total);
                    // Safety valve: a full GPU arena must not trap the player.
                    let timed_out = load.applied && elapsed > 30.0;
                    if load.applied && (ready || timed_out) && elapsed >= minimum && online.arrived(game.planet.seed) {
                        if timed_out && !ready {
                            eprintln!("[ARRIVAL] Timeout: {generated}/{total} chunks, {uploaded}/{total} meshes; streaming continues in play.");
                        }
                        journey = None;
                        app_state = AppState::Playing;
                        if std::mem::take(&mut game.demiurge.land) {
                            game.begin_transfer(true);
                        }
                        last = Instant::now();
                        eprintln!("[ARRIVAL] Destination ready after {elapsed:.1} s ({generated}/{total} chunks, {uploaded}/{total} meshes).");
                    }
                }
                let mesh_ms = mesh_start.elapsed().as_secs_f64() * 1000.0;
                if probe.finished() {
                    crate::session_save::save(&game, save_dir.as_deref(), true);
                    target.exit();
                }
                let title_start = Instant::now();
                if now.duration_since(title_update) > Duration::from_millis(300) {
                    let slot_weight = game.inventory.weight_kg();
                    let mine_pct = viewport
                        .mining
                        .as_ref()
                        .map(|s| (s.progress / interaction::hardness_seconds(s.block_id) * 100.0).clamp(0.0, 100.0))
                        .or_else(|| {
                            viewport.hull_mining.as_ref().map(|s| {
                                (s.progress / interaction::hardness_seconds(s.block_id) * 100.0)
                                    .clamp(0.0, 100.0)
                            })
                        })
                        .unwrap_or(0.0);
                    let biome = game.generator.biome_at(crate::core::math::Vec3d::new(
                        game.astronaut.x,
                        game.astronaut.y,
                        game.astronaut.z,
                    ));
                    let biome_name = biome.name().to_uppercase();
                    let nav_suffix = if game.navigation.panel_open() {
                        let cell = game.navigation.sector();
                        format!(
                            " | NAV {}#{} [{}, {}, {}] | ORB {:?}",
                            game.navigation.tab().label(),
                            game.navigation.selected(),
                            cell.x,
                            cell.y,
                            cell.z,
                            game.navigation.orbit()
                        )
                    } else {
                        String::new()
                    };
                    let menu_suffix = match app_state {
                        AppState::Playing => String::new(),
                        AppState::Paused => " | [PAUSA — Esc retoma]".to_string(),
                        AppState::MainMenu => " | [BOOT MENU]".to_string(),
                        AppState::Loading => " | [EM TRÂNSITO / CARREGANDO]".to_string(),
                    };
                    // Players see a clean title; the telemetry line is for F3 and QA runs.
                    if !game.debug_overlay && !automated {
                        window.set_title(&format!("Jaramelocraft · Beta {}{menu_suffix}", super::menu_ui::VERSION));
                    } else { window.set_title(&format!(
                        "Jaramelocraft · Beta {} | {:?}/{:?} | {} | ALT {:.0} | HP {:.0} | ST {:.0} | {} kg | chunks {} | mine {:.0}%{}{} | O2 {:.1}% BAT {:.1}% | {:?} {:.0}K | dose {:.3} mSv",
                        super::menu_ui::VERSION,
                        game.mode,
                        game.flight_phase,
                        biome_name,
                        game.altitude(),
                        game.health,
                        game.stamina,
                        slot_weight,
                        chunks.chunks.len(),
                        mine_pct,
                        nav_suffix,
                        menu_suffix,
                        game.environment.oxygen,
                        game.environment.battery,
                        game.environment.weather,
                        game.environment.temperature_k,
                        game.environment.dose_msv,
                    )); }
                    title_update = now;
                    if !automated {
                        let next = crate::preferences::Preferences::capture(&game, window.fullscreen().is_some());
                        if next != preferences { next.save(); preferences = next; }
                    }
                    if autosave.elapsed() >= Duration::from_secs(30) {
                        save_mothership(&game, save_dir.as_deref());
                        autosave = now;
                    }
                }
                let title_ms = title_start.elapsed().as_secs_f64() * 1000.0;
                let render_start = Instant::now();
                if let Some(engine) = &audio {
                    // Disk reads and decoding happen on the audio thread.
                    engine.send(crate::audio::AudioFrame {
                        master: if audio_muted { 0.0 } else { game.volume },
                        music: game.music_volume,
                        effects: game.effects_volume,
                        ambience: game.ambience_volume,
                        sounds: game.heard(&chunks),
                        dt: dt as f32,
                        ctx: game.audio_context(),
                        furnace_near: game.furnace_near(),
                        manual_track: game.manual_track,
                    });
                } else {
                    game.sounds.clear();
                }
                // A minimized window has no surface to draw on. Anything else that
                // differs from the swapchain is a resize not yet delivered.
                let client = window.inner_size();
                let drawable = client.width > 0 && client.height > 0;
                if drawable && (client.width != viewport.config.width || client.height != viewport.config.height) {
                    viewport.resize(client);
                }
                // Draw the interpolated pose, then restore the simulated one.
                let (sim_astronaut, sim_ship) = (game.astronaut, game.ship);
                let alpha = sim_clock.alpha();
                let drawn_astronaut = crate::core::clock::blend(previous_astronaut, sim_astronaut, alpha);
                let drawn_ship = crate::core::clock::blend(previous_ship, sim_ship, alpha);
                let sim_yaw = game.yaw;
                let stood = game.position();
                game.astronaut = drawn_astronaut;
                game.ship = drawn_ship;
                if game.mode != Mode::Mothership {
                    game.yaw = crate::game::carry_yaw(sim_yaw, stood, game.position());
                }
                let drawn_yaw = game.yaw;
                let mobs = game.mobs_between(alpha);
                let frame = if drawable { viewport.frame(&mut game, app_state, fps) } else { Ok(()) };
                game.mobs_back(&mobs);
                if game.yaw == drawn_yaw { game.yaw = sim_yaw; }
                // Restore unless the frame itself deliberately moved them.
                if game.astronaut == drawn_astronaut { game.astronaut = sim_astronaut; }
                if game.ship == drawn_ship { game.ship = sim_ship; }
                // egui shows the pointer whenever it updates the cursor icon.
                if cursor_grabbed { hold_mouse(&window); }
                match frame {
                    Ok(()) | Err(wgpu::SurfaceError::Timeout) => {},
                    Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => viewport.resize(window.inner_size()),
                    Err(wgpu::SurfaceError::OutOfMemory) => target.exit(),
                }
                let render_ms = render_start.elapsed().as_secs_f64() * 1000.0;
                probe.record(frame_ms, streaming_ms, mesh_ms, chunks.chunks.len(), game.astronaut.distance(probe_spawn),
                    [game_ms, receive_ms, render_ms]);
                if spike_log && frame_ms > 50.0 {
                    let work: f64 = prev_parts.iter().sum();
                    eprintln!("[FRAME SPIKE] {frame_ms:.1} ms: pre {:.1}, game {:.1}, stream {:.1}, receive {:.1}, mesh {:.1}, title {:.1}, render {:.1}, outside the loop {:.1}",
                        prev_parts[0], prev_parts[1], prev_parts[2], prev_parts[3], prev_parts[4], prev_parts[5], prev_parts[6], frame_ms - work);
                }
                prev_parts = [pre_ms, game_ms, streaming_ms, receive_ms, mesh_ms, title_ms, render_ms];
                viewport.menu_ui.net = online.view(&game);
                viewport.hud_ui.players.clone_from(&viewport.menu_ui.net.players);
                for command in viewport.menu_ui.drain_commands() {
                    // A call still being placed ends when another world is chosen.
                    let elsewhere = matches!(command, MenuCommand::Resume | MenuCommand::NewGame { .. } | MenuCommand::LoadSave | MenuCommand::LoadUniverse(_));
                    if app_state == AppState::MainMenu && elsewhere {
                        online.leave(&mut game, &mut chunks, &mut viewport, &mut save_dir);
                    }
                    match command {
                        MenuCommand::OpenWorld { nearby } => online.open(&mut game, &mut chunks, save_dir.as_deref(), nearby),
                        MenuCommand::ShowNearby(on) => online.show_nearby(&game, on),
                        MenuCommand::JoinNear(world) => online.join_near(&game, &world, library_root.as_deref()),
                        MenuCommand::JoinWorld(code) => online.join(&game, &code, library_root.as_deref()),
                        MenuCommand::NewInvite => {
                            if let Some(session) = online.session.as_mut() {
                                session.new_invite();
                            }
                        }
                        MenuCommand::CloseWorld => {
                            if online.leave(&mut game, &mut chunks, &mut viewport, &mut save_dir) {
                                world_seed = game.navigation.galaxy_seed();
                                app_state = AppState::MainMenu;
                            }
                        }
                        MenuCommand::Resume => {
                            if app_state == AppState::MainMenu {
                                journey = Some(super::journey::Journey::new(super::journey::Destination::Current));
                                app_state = AppState::Loading;
                            } else { app_state = AppState::Playing; }
                            eprintln!("[SISTEMA] Fluxo de simulação ativa retomado.");
                        }
                        MenuCommand::NewGame { creative, demiurge, seed } => {
                            // Seed escolhida no menu, ou uma aleatória.
                            let now = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .map(|d| d.as_nanos() as u64)
                                .unwrap_or(0);
                            let new_seed = seed.unwrap_or(now ^ (std::process::id() as u64));
                            start_creative = creative;
                            start_demiurge = demiurge;
                            journey = Some(super::journey::Journey::new(super::journey::Destination::NewUniverse(new_seed)));
                            app_state = AppState::Loading;
                            eprintln!("[NEW GAME] Novo universo criado com seed {new_seed}");
                        }
                        MenuCommand::Training => {
                            online.leave(&mut game, &mut chunks, &mut viewport, &mut save_dir);
                            journey = Some(super::journey::Journey::new(super::journey::Destination::Training));
                            app_state = AppState::Loading;
                        }
                        MenuCommand::QuitToMenu => {
                            online.leave(&mut game, &mut chunks, &mut viewport, &mut save_dir);
                            if let Some(back) = training_from.take() {
                                save_dir = back;
                                if !resume_world_from_save(&mut game, &mut chunks, &mut viewport, save_dir.as_deref(), world_seed) {
                                    new_game_with_seed(&mut game, &mut chunks, &mut viewport, save_dir.as_deref(), world_seed);
                                }
                                viewport.ui.set_save_dir(save_dir.clone());
                                viewport.menu_ui.set_save_dir(save_dir.clone());
                            }
                            world_seed = game.navigation.galaxy_seed();
                            app_state = AppState::MainMenu;
                            eprintln!("[SISTEMA] Retornando ao terminal de boot inicial.");
                        }
                        MenuCommand::Quit => {
                            if !automated { crate::preferences::Preferences::capture(&game, window.fullscreen().is_some()).save(); }
                            online.quit(&mut game, &mut chunks);
                            if crate::session_save::save(&game, save_dir.as_deref(), true) || automated {
                                target.exit();
                            } else {
                                viewport.menu_ui.unsaved = true;
                            }
                        },
                        MenuCommand::QuitUnsaved => target.exit(),
                        MenuCommand::ToggleFullscreen => {
                            window.set_fullscreen(if window.fullscreen().is_some() { None } else { Some(winit::window::Fullscreen::Borderless(None)) });
                        }
                        MenuCommand::LoadUniverse(path) => {
                            if let Some(root)=library_root.as_deref() {
                                match crate::universe_library::validated(root,&path) {
                                    Ok(entry)=>{
                                        if !crate::session_save::save(&game,save_dir.as_deref(),true) {
                                            viewport.menu_ui.library_message="O universo atual não pôde ser salvo; nada foi trocado.".into();
                                            continue;
                                        }
                                        previous_save_dir=save_dir.clone();
                                        save_dir=Some(entry.path);
                                        journey=Some(super::journey::Journey::new(super::journey::Destination::Saved));
                                        app_state=AppState::Loading;
                                    },
                                    Err(error)=>viewport.menu_ui.library_message=error.to_string(),
                                }
                            }
                        }
                        MenuCommand::TrashUniverse(path) => {
                            if let (Some(root),Some(active))=(library_root.as_deref(),save_dir.as_deref()) {
                                viewport.menu_ui.library_message=match crate::universe_library::trash(root,&path,active) {
                                    Ok(trash)=>format!("Universo movido para {}",trash.display()),
                                    Err(error)=>format!("Exclusão recusada: {error}"),
                                };
                                viewport.menu_ui.refresh_library();
                            }
                        }
                        MenuCommand::LoadSave => {
                            journey = Some(super::journey::Journey::new(super::journey::Destination::Saved));
                            app_state = AppState::Loading;
                        }
                    }
                }
                for command in viewport.hud_ui.drain_commands() {
                    match command {
                        HudCommand::ReturnAndDock => {
                            game.begin_return_and_dock();
                        }
                        HudCommand::RecallSsto => {
                            match game.request_ssto_recall(&chunks) {
                                Ok(()) => game.chat.log.push("SSTO a caminho: rota orbital até sua posição.".into()),
                                Err(reason) => game.chat.log.push(reason.into()),
                            }
                        }
                        HudCommand::SstoOrbit => {
                            if !game.begin_ssto_orbit() {
                                game.chat.log.push("Embarque na SSTO para subir à órbita.".into());
                            }
                        }
                        HudCommand::LandSstoBelow => {
                            if !game.begin_landing_below() {
                                game.chat.log.push("Desça com a SSTO para uma altitude segura antes de pousar.".into());
                            }
                        }
                        HudCommand::LandSstoMarker => {
                            if !game.begin_transfer(true) {
                                game.chat.log.push("Pouso indisponível: confira o marcador e o terreno.".into());
                            }
                        }
                        HudCommand::Leap(trip) => {
                            let here = trip.sector == game.navigation.sector() && trip.planet == game.active_planet;
                            if here {
                                // Already above it, or on it: only the landing is left.
                                if !game.begin_transfer(true) {
                                    game.chat.print("Você já está neste planeta.");
                                }
                            } else {
                                (game.demiurge.land, game.demiurge.walk) = (trip.land, trip.land);
                                let label = game.navigation.systems_around(trip.sector, 0).first().map(|s| crate::navigation::body_label(&s.1.planets, trip.planet)).unwrap_or_default();
                                journey = Some(super::journey::Journey::new(super::journey::Destination::Leap(trip.sector, trip.planet)).labelled(label));
                                app_state = AppState::Loading;
                            }
                        }
                        HudCommand::StopOrbit => {
                            game.ssto_orbiting = false;
                            game.ssto_timewarp = 1.0;
                            game.input = Default::default();
                            game.chat.log.push("Controle manual devolvido ao piloto.".into());
                        }
                        HudCommand::DockMothership => {
                            if game.mothership_board_from_orbit() {
                                eprintln!(
                                    "[DOCK] ACOPLADO à Nave Mãe — física do casco ativada."
                                );
                            } else {
                                eprintln!("[DOCK] Não é possível acoplar agora.");
                            }
                        }
                    }
                }
                for command in viewport.ui.drain_panel_actions() {
                    match command {
                        PanelAction::LandSsto => { game.begin_transfer(true); }
                        PanelAction::LaunchToOrbit => { game.begin_return_and_dock(); }
                        PanelAction::EnteredOrbit { planet } => {
                            let label = game.navigation.body_label(planet);
                            journey = Some(super::journey::Journey::new(super::journey::Destination::Planet(planet)).labelled(label.clone()));
                            app_state = AppState::Loading;
                            eprintln!(
                                "[ÓRBITA] Nave Mãe em órbita estável: {label} (índice {planet})."
                            );
                        }
                        PanelAction::ExitedOrbit { planet } => {
                            game.navigation.exit_orbit();
                            eprintln!(
                                "[ÓRBITA] Nave Mãe retornou ao espaço livre do sistema (planeta {planet})."
                            );
                            save_mothership(&game, save_dir.as_deref());
                        }
                        PanelAction::JumpedToSystem { .. } => {}
                    }
                }
                // The bot can request a planet change; it takes exactly the
                // same journey path as picking the planet in the NAV panel.
                if let Some(planet) = game.pending_travel.take() {
                    if planet < game.navigation.planets().len() {
                        let label = game.navigation.body_label(planet);
                        journey = Some(super::journey::Journey::new(super::journey::Destination::Planet(planet)).labelled(label.clone()));
                        app_state = AppState::Loading;
                        eprintln!("[VIAGEM] Bot pediu órbita do planeta {label} (índice {planet}).");
                    }
                }
                if let Some(sector) = game.space.pending_leap.take() {
                    journey = Some(super::journey::Journey::new(super::journey::Destination::System(sector)));
                    app_state = AppState::Loading;
                }
                for command in viewport.ui.drain_commands() {
                    match command {
                        UiCommand::Loop(years) => {
                            journey = Some(super::journey::Journey::new(super::journey::Destination::Loop(years)));
                            app_state = AppState::Loading;
                        }
                        UiCommand::JumpTo(sector) => {
                            journey = Some(super::journey::Journey::new(super::journey::Destination::System(sector)));
                            app_state = AppState::Loading;
                            eprintln!(
                                "Salto concluído para o setor [{}, {}, {}]; mundo re-semeado. Escolha um planeta para orbitar ou salte novamente.",
                                sector.x, sector.y, sector.z
                            );
                        }
                    }
                }
            }
            _ => {},
            }
        },
        Event::DeviceEvent { event: DeviceEvent::MouseMotion { delta }, .. }
            if cursor_grabbed && app_state == AppState::Playing => {
            // Mirrored render frame: mouse right must lower the yaw.
            let turn = 0.003 * game.look_sensitivity / game.hands.zoom();
            // A rolled ship turns the way the screen shows.
            let (sin, cos) = if game.piloting() { game.cabin.roll.sin_cos() } else { (0.0, 1.0) };
            let (dx, dy) = (delta.0 * cos + delta.1 * sin, delta.1 * cos - delta.0 * sin);
            game.yaw -= dx * turn;
            game.pitch = (game.pitch - dy * turn * game.look_up()).clamp(-1.55, 1.55);
        }
        Event::AboutToWait => {
            // Frame pacing: sleep until the next frame is due instead of
            // redrawing every loop turn. Menus and unfocused windows run at 30.
            let limit = if app_state != AppState::Playing || !(automated || window.has_focus()) {
                30
            } else if uncapped() {
                0
            } else {
                game.graphics.fps_limit
            };
            let now = Instant::now();
            // At 60+ the vsync'd present (Fifo) already paces frames; a second
            // CPU clock beating against it dropped every few frames to 33 ms.
            let vsynced = viewport.vsync() && limit >= 60;
            if limit == 0 || vsynced {
                window.request_redraw();
                target.set_control_flow(if vsynced { ControlFlow::Wait } else { ControlFlow::Poll });
            } else {
                let period = Duration::from_secs_f64(1.0 / f64::from(limit));
                if now >= next_frame {
                    // Keep cadence; resync after a long stall.
                    next_frame = if now - next_frame > period { now + period } else { next_frame + period };
                    window.request_redraw();
                }
                target.set_control_flow(ControlFlow::WaitUntil(next_frame));
            }
        }
        _ => {},
    })?;
    Ok(())
}
