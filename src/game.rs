//! Minimal planetary traversal and ship controls. No skeletal animation; foot
//! contact samples the edited voxel field for radial ground height; ship
//! landing still uses the exterior SDF. Full body/wall collisions are absent.
//! The mothership is a *mobile voxel grid*: physics inside runs on grid-local
//! coordinates so the actor moves with the craft instead of being flung back.
//! A single vehicle flies to orbit and back (SSTO): drag only below the
//! service ceiling, inertial (undamped) above it.
use crate::inventory::Inventory;
use crate::{
    core::math::Vec3d,
    navigation::MothershipNavigationController,
    universe::planet::{Planet, PlanetGenerator},
    voxel::{ship_grid::ShipGrid, streamer::ChunkStreamer},
};
use glam::DVec3;

mod actions;
pub mod angling;
pub mod trials;
mod away;
mod combat;
pub mod blast;
pub mod warfare;
pub mod collapse;
mod colossi;
mod fire;
pub mod hands;
mod gas;
mod metropolis;
mod water_fx;
mod warren;
mod digging;
pub mod demiurge;
mod deep;
pub mod goal;
pub mod route;
mod snapshot;
pub mod explored;
pub mod training;
mod dome;
mod genetics;
pub mod herd;
pub mod echo;
pub mod resonance;
pub mod tell;
pub mod terragarden;
pub mod petrify;
pub mod plague;
pub mod feral;
pub mod fieldwork;
pub mod memorial;
pub mod strangler;
pub mod strata;
pub mod atlas;
pub mod livestorm;
pub mod lodestone;
pub mod hulk;
pub mod reserve;
pub mod fieldlab;
pub mod restoration;
pub mod scouting;
pub mod sensors;
pub mod twilight;
mod automata;
pub mod ecology;
mod underworld;
mod eruptions;
pub mod exobio;
mod farming;
mod fauna;
pub mod horizon;
mod life;
mod movement;
pub use movement::SKY_M;
pub mod flight;
mod muffle;
mod currents;
mod regrowth;
pub mod planet_rules;
mod survival;
pub mod waypoints;
mod world_edit;
mod cozy;
mod airtide;
mod heavens;
mod recall;
pub mod relativity;
mod succession;
pub mod bot;
pub mod brine;
mod builders;
pub mod drone;
pub mod marks;
pub mod cabin;
pub mod space;
pub mod space_harvest;
pub mod ore_detector;
pub mod ship;
pub mod workshop;
pub mod gear;
pub mod base;
pub mod field_senses;
use gear::Wound;
pub use waypoints::MAX_WAYPOINTS;
mod world_events;
mod world_tick;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Foot,
    Ship,
    /// Inside the mothership hull, whose interior is a mobile voxel grid.
    Mothership,
}

/// SSTO flight phase: drag law switch altitude crossing ("origin/reference
/// shift" between the atmospheric and the inertial frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightPhase {
    /// Aerodynamic drag applies; exponential air resistance replaces vacuum damping.
    Atmospheric,
    /// Inertial flight: no damping, so orbital velocity persists unpowered.
    Vacuum,
}

/// Altitude where the SSTO crosses out of the (exponential) atmosphere.
pub const SERVICE_CEILING_M: f64 = 200_000.0;

/// Linear-in-speed drag coefficient scaled by air-density ratio. Tuned so the
/// surface terminal speed is roughly 200 m/s at 1 g.
pub const AERO_DRAG: f64 = 1.4e-4;

fn fauna_calls(
    species: &crate::universe::species::FaunaSpecies,
) -> &'static [crate::audio::mix::Clip] {
    use crate::{audio::mix::Clip::File as F, universe::species::BodyPlan as B};
    if species.body == B::Swimmer {
        return &[];
    }
    match (
        species.taxon.phylum,
        species.taxon.class,
        species.taxon.order,
    ) {
        (_, "Aves", "Strigiformes") => &[F("ambience/owl_1.ogg")],
        (_, "Aves" | "Aerostridia", _) => &[
            F("ambience/birdcall_01.ogg"),
            F("ambience/birdcall_02.ogg"),
            F("ambience/birdcall_03.ogg"),
            F("ambience/birdcall_04.ogg"),
        ],
        (_, _, "Chiroptera") | (_, "Batrachoptera", _) => &[F("creatures/vampire_bat_hurt.ogg")],
        ("Arthropoda", "Insecta", _) => &[F("ambience/bees_1.ogg")],
        (_, "Amphibia", _) => &[F("ambience/frog_croak_1.ogg")],
        (_, "Reptilia", _) => &[F("creatures/asp_angry1.ogg")],
        (_, "Mammalia", "Carnivora" | "Nyctocarnivora") => {
            &[F("creatures/cat_calm1.ogg"), F("creatures/wolf_hurt1.ogg")]
        }
        _ => match species.body {
            B::Grazer => &[
                F("creatures/cow_calm1.ogg"),
                F("creatures/cow_calm2.ogg"),
                F("creatures/sheep_calm1.ogg"),
                F("creatures/goat_calm1.ogg"),
            ],
            B::Crawler => &[
                F("creatures/truffler_calm1.ogg"),
                F("creatures/fungome_calm1.ogg"),
            ],
            _ => &[
                F("creatures/pig_calm1.ogg"),
                F("creatures/antelope_hurt1.ogg"),
            ],
        },
    }
}
const HARVEST_REACH_M: f64 = 3.2;

/// Distance along the view at which a sphere is hit, when it is within reach.
fn ray_hit(eye: DVec3, forward: DVec3, center: DVec3, radius: f64, reach: f64) -> Option<f64> {
    let along = (center - eye).dot(forward);
    let miss = (center - eye - forward * along).length();
    (along > 0.0 && along <= reach && miss < radius).then_some(along)
}

#[derive(Default, Clone, Copy)]
pub struct Input {
    /// With a gun in the hand: shoot, and look down its sights.
    pub trigger: bool,
    pub aim: bool,
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub turn_left: bool,
    pub turn_right: bool,
    pub pitch_up: bool,
    pub pitch_down: bool,
    pub sprint: bool,
    pub crouch: bool,
    pub mine: bool,
    /// Q and E in the seat of the SSTO.
    pub slide_left: bool,
    pub slide_right: bool,
}

pub struct Game {
    pub planet: Planet,
    pub generator: PlanetGenerator,
    eruption_clock: f64,
    pub astronaut: DVec3,
    pub ship: DVec3,
    pub ship_velocity: DVec3,
    pub mode: Mode,
    pub input: Input,
    pub cabin: cabin::Cabin,
    pub space: space::Space,
    pub yaw: f64,
    pub pitch: f64,
    pub orbit_view: bool,
    /// Primeira pessoa (V): a câmera fica na altura dos olhos do avatar.
    pub first_person: bool,
    /// FOV vertical em graus (RT emula o terminal do traje; V/configurável).
    pub fov_deg: f32,
    /// Taxa de giro de seta (rad/s) — ajustável no menu de calibração.
    pub turn_rate: f64,
    /// Sensibilidade do mouse (1.0 = padrão); ajustável na calibração.
    pub look_sensitivity: f64,
    pub inventory: Inventory,
    pub inventory_open: bool,
    pub creative_flying: bool,
    /// Creative spectator: flies through blocks and cannot touch the world.
    pub spectator: bool,
    /// Vesper's bat body, flying beside the astronaut.
    pub bat: crate::vesper::Bat,
    /// Creative rule `/regra inimigos on`: hostiles spawn even in creative.
    pub creative_mobs: bool,
    /// Creative flight speed multiplier (`/velocidade`), 1..=10.
    pub fly_speed: f64,
    /// Creative building tools (selection, fill, clipboard, undo).
    pub builder: crate::builder::Builder,
    /// Saved creative hotbars (`/hotbar salvar N`).
    pub saved_hotbars: Vec<Option<Vec<u16>>>,
    /// Altura da peça colocada, em quartos de bloco (4 = cubo inteiro).
    pub slab_quarters: u8,
    /// Shape for the next placed block: 0 cube/slab, 1 stairs, 2 wall (Z).
    pub build_shape: u8,
    /// Quarters of a block already paid for or mined, per item id, so
    /// placing and breaking slabs neither creates nor loses material.
    pub quarter_bank: std::collections::HashMap<u16, u8>,
    /// Compendium gear at work (see `game::gear`); the saved part is in `progress`.
    pub kit: gear::Kit,
    /// The window should open on the Base page.
    pub open_base: bool,
    /// Metres to the first block along the view, from the last shot.
    pub wall_ahead: f64,
    pub active_planet: usize,
    pub transfer: Option<crate::travel::Transfer>,
    /// Planet index the bot asked to travel to; the window turns it into a
    /// journey and reseeds the world (same path as the NAV panel).
    pub pending_travel: Option<usize>,
    pub ssto_recall: Option<crate::ssto::Recall>,
    pub ssto_orbiting: bool,
    pub ssto_timewarp: f64,
    /// Selected scanner direction, planet-centered, unit length.
    pub landing_site: Option<[f64; 3]>,
    /// Local shelter respawn `(planet_seed, world_position)` set by an expedition bed.
    pub bed_spawn: Option<(u64, [f64; 3])>,
    /// Player waypoints `(planet_seed, world_position)`, P to drop, Shift+P to clear.
    pub waypoints: Vec<(u64, [f64; 3])>,
    /// Names, types and authors of some of `waypoints`.
    pub mark_notes: Vec<waypoints::MarkNote>,
    /// Feet position while sitting on a stair; any move key stands up.
    pub seated: Option<[f64; 3]>,
    /// Smoothed ship stick (throttle, strafe, lift).
    pub ship_stick: DVec3,
    ceiling_warned: bool,
    /// The hull touched ground, sea or a block on the last step.
    pub ship_resting: bool,
    /// Reading of the ground under a low ship (`Game::tick_pad`).
    pub pad: Option<flight::Pad>,
    pub(crate) pad_clock: f64,
    /// Seconds left on a recall flare channel.
    pub recall_in: Option<f64>,
    /// Remaining impact freeze after a melee hit (s).
    pub hitstop: f64,
    /// 0..1 camera shake after a hit, decays in ~0.15 s.
    pub camera_kick: f64,
    /// A melee swing happened this step; the renderer draws its arc once.
    pub swing_trail: bool,
    wake_clock: f64,
    /// Roofed, lit shelter with a bed or hearth nearby (see `game::cozy`).
    pub cozy: bool,
    cozy_timer: f64,
    pub geoscan: Option<String>,
    geoscan_timer: f64,
    pub ore_detector: ore_detector::OreDetector,
    pub drone: drone::Drone,
    pub falling_trees: Vec<marks::FallingTree>,
    pub hands: hands::Hands,
    vein_timer: f64,
    pub difficulty: crate::preferences::Difficulty,
    pub keymap: crate::rendering::keymap::KeyMap,
    /// Action waiting for its new key in the settings page.
    pub rebinding: Option<usize>,
    /// In-game QA bot (`/bot on`). Runtime only; never saved.
    pub bot: Option<bot::Bot>,
    pub swimming: bool,
    /// Metres of sea over the astronaut.
    pub depth_m: f64,
    /// The giants of the sea around the player.
    pub deep: deep::Deep,
    /// What the torso is in.
    pub torso_liquid: Option<u16>,
    pub brine: brine::Brine,
    pub thermal_bath: bool,
    pub eye_liquid: Option<u16>,
    pub guard_timer: f64,
    pub guard_window: f64,
    pub dodge_velocity: DVec3,
    pub dodge_timer: f64,
    pub nearby_props: Vec<crate::universe::props::Prop>,
    pub harvested: std::collections::HashSet<u64>,
    /// Ruin sites whose robotic Égide garrison has already been awakened this visit.
    pub awakened_ruins: std::collections::HashSet<u64>,
    garrison_timer: f64,
    /// Blows taken so far by wild animals, by spawn id.
    pub animal_hits: std::collections::HashMap<u64, u32>,
    pub drops: crate::simulation::item_drops::ItemDrops,
    pub stations: crate::stations::Stations,
    pub progress: crate::progression::Progress,
    pub chat: crate::chat::Chat,
    pub enemies: crate::simulation::enemies::Enemies,
    /// Exobiology around the astronaut (runtime only, see `game::exobio`).
    pub exo: crate::simulation::exobio::Life,
    pub flocks: crate::simulation::flocks::Flocks,
    pub flutter: crate::simulation::flutter::Flutter,
    /// Seconds a shot still rings in the ears of the fauna.
    pub shot_rings: f64,
    pub villagers: crate::simulation::villagers::Villagers,
    /// Currently open multi-page readable book `(codex_id, page_index)`.
    pub open_book: Option<(u16, usize)>,
    pub relic_cooldown: f64,
    /// Optional user-selected track `0..20` in `audio::soundtrack::TRACKS`; `None` = automatic.
    pub manual_track: Option<u8>,
    ambient_wonder: Option<crate::universe::wonders::WonderKind>,
    /// Nearest v9 natural wonder within 600 m: (centre, catalog index).
    pub nearby_landmark: Option<(DVec3, usize)>,
    /// Sounds waiting to be played by the window loop.
    pub sounds: Vec<crate::audio::Sfx>,
    pub volume: f32,
    /// Mixer category gains 0..=1 (multiplied by `volume`).
    pub music_volume: f32,
    pub effects_volume: f32,
    pub ambience_volume: f32,
    /// Interface zoom 0.75..=2.0 applied to every egui layer.
    pub ui_scale: f32,
    /// Optional render passes (graphics preset).
    pub graphics: crate::graphics::Graphics,
    pub show_compass: bool,
    /// Show every HUD piece from the first minute (settings).
    pub full_hud: bool,
    pub show_waypoint: bool,
    /// The controls reference window (first boot, or from the menu).
    pub controls_open: bool,
    pub demiurge: demiurge::Demiurge,
    attack_cooldown: f64,
    stride: f64,
    animal_call: f64,
    last_health: f64,
    /// Seconds left of the red damage flash / view tilt.
    pub hurt_flash: f64,
    /// Where the last death left the backpack: (planet seed, position,
    /// `environment.time_s` at death). Cleared on reaching it or when the
    /// dropped items would have despawned.
    pub death_site: Option<(u64, DVec3, f64)>,
    /// Ways found to a mark (not saved).
    pub route: Option<route::Plan>,
    goal_clock: (f64, u64),
    /// Hunters, then exotic creatures, before the last step.
    mobs_before: Vec<DVec3>,
    /// Large store aboard the mothership (see `depot.rs`).
    pub depot: crate::depot::Depot,
    pub hud_hidden: bool,
    pub debug_overlay: bool,
    pub advanced_tooltips: bool,
    pub show_players: bool,
    /// Third-person camera looking back at the astronaut's face.
    pub camera_front: bool,
    pub fps: f64,
    /// Planted crops and their growth age in seconds.
    pub crops: std::collections::HashMap<crate::stations::StationKey, f64>,
    crop_timer: f64,
    eco_timer: f64,
    /// The ship's antenna: messages from other stars (see `relativity`).
    pub radio: relativity::Radio,
    /// Pressure and wind here (see `airtide`).
    pub air: airtide::Air,
    /// Eclipses, falling stones and flowers (see `heavens`).
    pub heavens: heavens::Heavens,
    stump_timer: f64,
    stump_turn: usize,
    /// The ancient installation around the player, and its open panel.
    pub works: Option<automata::Nearby>,
    pub core_open: bool,
    /// Reading of the ground under the player for the backpack's field guide.
    pub eco_reading: Option<ecology::Reading>,
    /// Patches and passages Vesper already spoke of.
    pub(crate) seen_changes: std::collections::HashSet<u64>,
    /// The colony of builders around the player (see `game::builders`).
    pub(crate) nest: Option<builders::Nest>,
    /// Species lost and alive on this planet (see `game::genetics`).
    genes: Option<std::sync::Arc<crate::genetics::Record>>,
    /// The singing mountain around the player (see `game::resonance`).
    pub(crate) organ: Option<resonance::Organ>,
    pub(crate) yard: Option<terragarden::Yard>,
    pub fork: resonance::Fork,
    pub echo: echo::Echo,
    pub sensors: sensors::Network,
    pub plague: plague::Watch,
    pub feral: feral::Escapes,
    pub groves: memorial::Groves,
    pub survey: fieldwork::Survey,
    pub drill: strata::Drill,
    pub atlas: atlas::Atlas,
    pub compass: atlas::Compass,
    pub storms: livestorm::Storms,
    pub warden: reserve::Warden,
    pub digs: tell::Digs,
    pub magnetism: lodestone::Magnetism,
    pub arks: hulk::Arks,
    /// Charges, fire and gas at work.
    pub wild: blast::Wild,
    pub war: warfare::War,
    pub colossi: Vec<crate::simulation::colossus::Colossus>,
    /// Giants and vents already told about.
    heard_colossi: std::collections::HashSet<u64>,
    colossus_clock: f64,
    pub strangling: strangler::Strangling,
    pub petrifying: petrify::Petrifying,
    pub lab: fieldlab::Lab,
    pub restoration: restoration::Nursery,
    pub scout: scouting::Scout,
    /// Part of a locked world the astronaut was last told about.
    pub twilight_zone: Option<(u64, crate::universe::twilight::Zone)>,
    /// Growth owed to crops and hives after a trip (runtime only).
    growth_debt: std::collections::HashMap<crate::stations::StationKey, f64>,
    pub horizon: horizon::Horizon,
    /// Hives and mushroom beds: seconds toward their next fill level.
    pub producers: std::collections::HashMap<crate::stations::StationKey, f64>,
    producer_timer: f64,
    /// Fishing line in the water.
    pub line: Option<angling::Line>,
    pub trial: Option<trials::Trial>,
    sniff_timer: f64,
    /// Seconds of unprotected cold (0..=7); slows the walk.
    chill: f64,
    pub livestock: Vec<crate::simulation::livestock::Tame>,
    /// The other players, while a session is open.
    pub party: crate::net::party::Party,
    /// What friends see over the head (preferences).
    pub player_name: String,
    pub open_station: Option<crate::stations::StationKey>,
    /// Station installed in the hull the player is using aboard (station
    /// code; None = the Fab-Core printer). Runtime only, never saved.
    pub aboard_station: Option<u8>,
    /// Zero-point core, coolant and alignment of the mothership.
    pub ship_systems: ship::ShipSystems,
    pub project_path: workshop::Route,
    pub hunger: f64,
    pub block_ticks: crate::simulation::block_ticks::BlockTicks,
    pub water: crate::simulation::water::Water,
    /// Rivers and lakes already named to the player.
    waters_named: Vec<String>,
    cover_epoch: u64,
    pub dropped_items: Vec<(DVec3, crate::inventory::Stack)>,
    pub stamina: f64,
    pub health: f64,
    pub grounded: bool,
    pub crouched: bool,
    pub foot_velocity: DVec3,
    pub walk_phase: f64,
    pub sprint_blend: f64,
    pub swim_blend: f64,
    sprint_exhausted: bool,
    pub auto_jump: bool,
    pub view_bob: f32,
    /// Mouse or stick up looks down.
    pub invert_look: bool,
    /// The lessons of the training ground, when this is it.
    pub training: Option<training::Training>,
    /// Planet and place of the last look at the land (`game::explored`).
    explored_at: Option<(u64, DVec3)>,
    /// Softer flashes, tilt and glow (preferences).
    pub calm_view: bool,
    pub dynamic_fov: bool,
    /// Tutorial guide A.I. of the stasis capsule.
    pub vesper: crate::vesper::Vesper,
    pub journal_open: bool,
    /// First-person arm: swing phase (cycles) and 0..1 blend while mining.
    pub arm_phase: f64,
    pub arm_active: f64,
    pub vertical_speed: f64,
    pub height_above_ground: f64,
    pub flight_phase: FlightPhase,
    /// Mobile voxel hull; `None` until a docking site is provided.
    pub mothership: Option<ShipGrid>,
    /// Estelar navigation behind the mothership panel; generated under demand.
    pub navigation: MothershipNavigationController,
    /// Cubic chunk-stream radius around the player (calibration menu).
    pub stream_radius: i64,
    pub environment: crate::simulation::environment::Environment,
    pub biosphere: crate::simulation::biosphere::Biosphere,
    pub particles: crate::simulation::particles::ParticlePool,
    /// Short original pixel bursts, drained once by the renderer.
    pub feedback_bursts: Vec<(DVec3, [f32; 3])>,
    pub fluids: crate::simulation::fluids::FluidWorld,
    pub(crate) jump_latched: bool,
    /// Seconds left of pulling up onto a bank (see `movement::ledge_ahead`).
    pub(crate) hauling: f64,
    /// A bank within arm's reach of the swimmer.
    pub bank_ahead: bool,
    /// Última posição onde o jogador esteve no chão com certeza.
    /// Usado para evitar reposicionamento acidental para o SDF analítico
    /// quando chunks abaixo não estão carregados durante uma queda.
    last_safe_position: DVec3,
}

/// East and north of the tangent plane at `up`; the zero of every yaw.
pub fn surface_axes(up: DVec3) -> (DVec3, DVec3) {
    let reference = if up.z.abs() > 0.95 { DVec3::X } else { DVec3::Z };
    let east = reference.cross(up).normalize();
    (east, up.cross(east).normalize())
}

/// The yaw that looks the same way after going from `from` to `to`. The zero
/// of the yaw turns with the ground, and leaps where `surface_axes` changes
/// its reference: left alone, the view and the compass turned by themselves.
pub fn carry_yaw(yaw: f64, from: DVec3, to: DVec3) -> f64 {
    let (from, to) = (from.normalize_or_zero(), to.normalize_or_zero());
    if from == to || from.dot(to) < 0.9 {
        return yaw;
    }
    let (e0, n0) = surface_axes(from);
    let (e1, n1) = surface_axes(to);
    // Another reference, or the same one a little farther: how far its north
    // turned over the ground.
    let n = glam::DQuat::from_rotation_arc(from, to) * (e0 * yaw.sin() + n0 * yaw.cos());
    let turned = n.dot(e1).atan2(n.dot(n1)) - yaw;
    yaw + (turned + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
}

impl Game {
    pub fn new(planet: Planet, galaxy_seed: u64) -> Self {
        let mut environment = crate::simulation::environment::Environment::new(planet.seed);
        environment.airless = planet.atmosphere().surface_pressure_pa < 2_000.0;
        environment.living = crate::universe::ecology::biosphere(planet.seed);
        // v8 worlds use their family climate table (ash, methane, ion storms...).
        environment.climate_class = crate::universe::formation::v8(planet.seed)
            .then(|| planet.class().id);
        // P4: what this world demands of the suit.
        environment.hazards = crate::simulation::environment::planet_hazards(&planet);
        let generator = PlanetGenerator::new(planet.seed);
        let biosphere = crate::simulation::biosphere::Biosphere::new(&planet);
        let astronaut =
            DVec3::X * (generator.surface_radius(Vec3d::new(1.0, 0.0, 0.0), planet.radius_m) + 1.0);
        let ship_direction = (astronaut + DVec3::new(0.0, 3.0, 2.0)).normalize();
        let ship = ship_direction
            * (generator.surface_radius(to_core(ship_direction), planet.radius_m) + 1.3);
        Self {
            planet,
            generator,
            eruption_clock: 0.0,
            astronaut,
            ship,
            ship_velocity: DVec3::ZERO,
            mode: Mode::Foot,
            input: Input::default(),
            yaw: 0.0,
            pitch: 0.0,
            orbit_view: false,
            first_person: false,
            fov_deg: 65.0,
            turn_rate: 1.8,
            look_sensitivity: 1.0,
            inventory: Inventory::with_starting_suit(),
            inventory_open: false,
            creative_flying: false,
            spectator: false,
            bat: Default::default(),
            creative_mobs: false,
            fly_speed: 1.0,
            builder: Default::default(),
            saved_hotbars: vec![None; 9],
            slab_quarters: 4,
            build_shape: 0,
            quarter_bank: Default::default(),
            kit: Default::default(),
            open_base: false,
            wall_ahead: f64::MAX,
            active_planet: 0,
            transfer: None,
            pending_travel: None,
            cabin: Default::default(),
            space: Default::default(),
            ssto_recall: None,
            ssto_orbiting: false,
            ssto_timewarp: 1.0,
            landing_site: None,
            bed_spawn: None,
            waypoints: Vec::new(),
            mark_notes: Vec::new(),
            seated: None,
            ship_stick: DVec3::ZERO,
            ceiling_warned: false,
            ship_resting: false,
            pad: None,
            pad_clock: 0.0,
            recall_in: None,
            hitstop: 0.0,
            camera_kick: 0.0,
            swing_trail: false,
            wake_clock: 0.0,
            cozy: false,
            cozy_timer: 0.0,
            geoscan: None,
            ore_detector: Default::default(),
            drone: Default::default(),
            falling_trees: Vec::new(),
            hands: Default::default(),
            vein_timer: 0.0,
            difficulty: Default::default(),
            keymap: Default::default(),
            rebinding: None,
            bot: None,
            geoscan_timer: 0.0,
            swimming: false,
            depth_m: 0.0,
            deep: Default::default(),
            torso_liquid: None,
            brine: Default::default(),
            thermal_bath: false,
            eye_liquid: None,
            guard_timer: 0.0,
            guard_window: 0.0,
            dodge_velocity: DVec3::ZERO,
            dodge_timer: 0.0,
            nearby_props: Vec::new(),
            harvested: Default::default(),
            awakened_ruins: Default::default(),
            garrison_timer: 0.0,
            animal_hits: Default::default(),
            drops: Default::default(),
            stations: Default::default(),
            progress: Default::default(),
            chat: Default::default(),
            enemies: Default::default(),
            exo: Default::default(),
            flocks: Default::default(),
            flutter: Default::default(),
            shot_rings: 0.0,
            villagers: Default::default(),
            open_book: None,
            relic_cooldown: 0.0,
            manual_track: None,
            ambient_wonder: None,
            nearby_landmark: None,
            sounds: Vec::new(),
            volume: 1.0,
            music_volume: 1.0,
            effects_volume: 1.0,
            ambience_volume: 1.0,
            ui_scale: 1.0,
            graphics: Default::default(),
            show_compass: true,
            full_hud: false,
            show_waypoint: true,
            controls_open: false,
            demiurge: Default::default(),
            attack_cooldown: 0.0,
            stride: 0.0,
            animal_call: 8.0,
            last_health: 100.0,
            hurt_flash: 0.0,
            death_site: None,
            route: None,
            goal_clock: (0.0, 0),
            mobs_before: Vec::new(),
            depot: Default::default(),
            project_path: Default::default(),
            hud_hidden: false,
            debug_overlay: false,
            advanced_tooltips: false,
            show_players: false,
            camera_front: false,
            fps: 0.0,
            crops: Default::default(),
            crop_timer: 0.0,
            eco_timer: 0.0,
            radio: Default::default(),
            air: Default::default(),
            heavens: Default::default(),
            stump_timer: 0.0,
            stump_turn: 0,
            works: None,
            core_open: false,
            eco_reading: None,
            seen_changes: Default::default(),
            nest: None,
            genes: None,
            organ: None,
            yard: None,
            fork: Default::default(),
            echo: Default::default(),
            sensors: Default::default(),
            plague: Default::default(),
            feral: Default::default(),
            groves: Default::default(),
            survey: Default::default(),
            drill: Default::default(),
            atlas: Default::default(),
            compass: Default::default(),
            storms: Default::default(),
            warden: Default::default(),
            digs: Default::default(),
            magnetism: Default::default(),
            arks: Default::default(),
            wild: Default::default(),
            war: Default::default(),
            colossi: Vec::new(),
            heard_colossi: Default::default(),
            colossus_clock: 0.0,
            strangling: Default::default(),
            petrifying: Default::default(),
            lab: Default::default(),
            restoration: Default::default(),
            scout: Default::default(),
            twilight_zone: None,
            growth_debt: Default::default(),
            horizon: Default::default(),
            producers: Default::default(),
            producer_timer: 0.0,
            line: None,
            trial: None,
            sniff_timer: 480.0,
            chill: 0.0,
            livestock: Vec::new(),
            party: Default::default(),
            player_name: "Astronauta".into(),
            open_station: None,
            aboard_station: None,
            ship_systems: Default::default(),
            hunger: 100.0,
            block_ticks: Default::default(),
            water: Default::default(),
            waters_named: Vec::new(),
            cover_epoch: 0,
            dropped_items: Vec::new(),
            stamina: 100.0,
            health: 100.0,
            grounded: true,
            crouched: false,
            foot_velocity: DVec3::ZERO,
            walk_phase: 0.0,
            sprint_blend: 0.0,
            swim_blend: 0.0,
            sprint_exhausted: false,
            auto_jump: false,
            view_bob: 0.6,
            invert_look: false,
            training: None,
            explored_at: None,
            calm_view: false,
            dynamic_fov: true,
            vesper: crate::vesper::Vesper::new(),
            journal_open: false,
            arm_phase: 0.0,
            arm_active: 0.0,
            vertical_speed: 0.0,
            height_above_ground: 0.0,
            flight_phase: FlightPhase::Atmospheric,
            mothership: None,
            navigation: MothershipNavigationController::new(galaxy_seed),
            stream_radius: 5,
            environment,
            biosphere,
            particles: crate::simulation::particles::ParticlePool::new(4096),
            feedback_bursts: Vec::new(),
            fluids: crate::simulation::fluids::FluidWorld::default(),
            jump_latched: false,
            hauling: 0.0,
            bank_ahead: false,
            last_safe_position: DVec3::ZERO,
        }
    }

    /// Discovery centres (ruins, cathedrals, villages) are built wall-to-roof
    /// around their marker. The SSTO and the respawn beacon use a nearby dry,
    /// level clearing just outside the footprint instead of the centre itself.
    pub fn landing_marker(&self, site: DVec3) -> [f64; 3] {
        let up = site.normalize();
        let radius = self.planet.radius_m;
        let core = crate::core::math::Vec3d::new(up.x, up.y, up.z);
        let base = self.generator.surface_radius(core, radius);
        let side = up.cross(DVec3::Z).try_normalize().unwrap_or(DVec3::X);
        let other = up.cross(side);
        let mut fallback = None;
        for distance in [24.0, 32.0, 18.0, 40.0] {
            for step in 0..8 {
                let angle = step as f64 * std::f64::consts::TAU / 8.0;
                let direction = (up
                    + (side * angle.cos() + other * angle.sin()) * (distance / radius))
                    .normalize();
                let column = self.generator.column(
                    crate::core::math::Vec3d::new(direction.x, direction.y, direction.z),
                    radius,
                );
                if column
                    .water_level()
                    .is_some_and(|level| level > column.ground())
                {
                    continue;
                }
                fallback.get_or_insert(direction);
                if (column.ground() - base).abs() <= 6.0 {
                    return direction.to_array();
                }
            }
        }
        fallback.unwrap_or(up).to_array()
    }

    /// Nearest dry ground to `dir` (searching rings out to ~8 km), so an
    /// assisted landing never puts a new player in open sea.
    pub fn dry_ground(&self, dir: DVec3) -> DVec3 {
        let up = dir.normalize();
        let radius = self.planet.radius_m;
        let dry = |d: DVec3| {
            let column = self.generator.column(crate::core::math::Vec3d::new(d.x, d.y, d.z), radius);
            !column.water_level().is_some_and(|level| level > column.ground() - 0.5)
        };
        if dry(up) {
            return up;
        }
        let side = up.any_orthonormal_vector();
        let other = up.cross(side);
        for distance in [150.0, 300.0, 500.0, 800.0, 1200.0, 1800.0, 2600.0, 3600.0, 5000.0, 8000.0] {
            for step in 0..16 {
                let angle = step as f64 * std::f64::consts::TAU / 16.0;
                let d = (up + (side * angle.cos() + other * angle.sin()) * (distance / radius)).normalize();
                if dry(d) {
                    return d;
                }
            }
        }
        up
    }

    /// Death: the backpack stays where the astronaut fell and the suit beacon
    /// recovers them at the planet spawn. Worn pieces and creative mode keep
    /// everything.
    pub fn respawn(&mut self) {
        let cause = self.death_cause();
        self.write_report(cause);
        if !self.inventory.creative {
            let lost = if self.kit.ship.get(crate::compendium::K::Save) > 0.0 {
                self.inventory.slots.len()
            } else if self.ship_module(crate::ship_modules::RESCUE) {
                9
            } else {
                0
            };
            if self.inventory.slots[lost..].iter().any(|s| s.count > 0) {
                self.death_site = Some((self.planet.seed, self.astronaut, self.environment.time_s));
            }
            let up = self.astronaut.normalize_or_zero();
            for slot in &mut self.inventory.slots[lost..] {
                if slot.count > 0 {
                    self.drops.spawn_worn(
                        slot.id,
                        u32::from(slot.count),
                        slot.wear,
                        self.astronaut,
                        up,
                    );
                    *slot = crate::inventory::Stack {
                        id: 0,
                        count: 0,
                        wear: 0,
                    };
                }
            }
        }
        let spawn = if let Some((_, bed)) = self.bed_spawn.filter(|(p, _)| *p == self.planet.seed) {
            DVec3::from_array(bed)
        } else {
            let dir = self
                .landing_site
                .and_then(|s| DVec3::from_array(s).try_normalize())
                .or_else(|| {
                    (self.ship.length() < self.planet.radius_m + 250.0)
                        .then(|| self.ship.try_normalize())
                        .flatten()
                })
                .unwrap_or(DVec3::X);
            // On the water, not on its bed, when the ship came down at sea.
            let column = self.generator.column(to_core(dir), self.planet.radius_m);
            let top = column.liquid().map_or(f64::MIN, |(_, level)| level);
            dir * (self
                .generator
                .surface_radius(to_core(dir), self.planet.radius_m)
                .max(top)
                + crate::core::player::PLAYER_TORSO_HEIGHT_M)
        };
        self.mode = Mode::Foot;
        self.astronaut = spawn;
        self.health = 100.0;
        self.hunger = 100.0;
        self.stamina = 100.0;
        self.guard_timer = 0.0;
        self.dodge_timer = 0.0;
        self.dodge_velocity = DVec3::ZERO;
        self.vertical_speed = 0.0;
        self.height_above_ground = 0.0;
        self.foot_velocity = DVec3::ZERO;
        self.grounded = true;
        self.last_safe_position = spawn;
        // The beacon recovery also refills the suit. Without this, dying of
        // suffocation or radiation left O₂ at 0 / the dose above the harm
        // threshold, and the astronaut died again seconds after respawning.
        self.environment.oxygen = 100.0;
        self.environment.battery = self.environment.battery.max(60.0);
        self.environment.dose_msv = self.environment.dose_msv.min(100.0);
        self.last_health = self.health;
        let note = if self.death_site.is_some() {
            " A mochila ficou onde você caiu — siga o marcador antes que se perca (10 min)."
        } else {
            ""
        };
        self.vesper.announce(
            "death",
            crate::vesper::Mood::Warn,
            format!("Sinais vitais restaurados pelo farol do traje. Causa: {cause}.{note}"),
        );
        eprintln!("[SUIT] Sinais vitais zerados ({cause}) — astronauta recuperado no ponto de pouso.");
    }

    /// Moves `slots` into the mothership depot. Aboard it is free; from a
    /// planet the suit beams the cargo up at a battery cost per kilogram and
    /// refuses rather than draining the reserve. Returns the units stored.
    pub fn send_to_depot(&mut self, slots: std::ops::Range<usize>) -> Result<u32, String> {
        if self.inventory.creative {
            return Err("No modo criativo o depósito não é usado.".into());
        }
        let aboard = self.mode == Mode::Mothership;
        if !aboard && self.mothership.is_none() {
            return Err("Sem nave-mãe em órbita para receber a carga.".into());
        }
        let kg = crate::depot::Depot::mass_of(&self.inventory, slots.clone());
        if kg <= 0.0 {
            return Err("Nada para enviar.".into());
        }
        let cost = self.beam_cost(kg);
        if cost > 0.0 && self.environment.battery - cost < crate::depot::BATTERY_RESERVE {
            return Err(format!(
                "Bateria insuficiente: enviar {kg:.1} kg custa {cost:.0}% e o traje mantém {:.0}% de reserva.",
                crate::depot::BATTERY_RESERVE
            ));
        }
        let before = self.inventory.weight_kg();
        let stored = self.depot.store(&mut self.inventory, slots);
        if stored == 0 {
            return Err("O depósito da nave está cheio.".into());
        }
        // Charge only for what actually went up.
        let sent_kg = before - self.inventory.weight_kg();
        self.environment.battery -= self.beam_cost(sent_kg);
        Ok(stored)
    }

    /// Best guess at what killed the astronaut, for the respawn notice.
    pub fn death_cause(&self) -> &'static str {
        let env = &self.environment;
        let gap = env.hazard_gap();
        if env.oxygen <= 0.0 {
            "falta de oxigênio"
        } else if env.dose_msv >= 300.0 {
            "dose de radiação acumulada"
        } else if self.hunger <= 0.0 {
            "fome"
        } else if env.liquid_dps > 0.0 {
            "líquido corrosivo ou escaldante"
        } else if gap[crate::equipment::HEAT] > 0 {
            "calor acima da proteção do traje"
        } else if gap[crate::equipment::COLD] > 0 {
            "frio acima da proteção do traje"
        } else if gap[crate::equipment::PRESSURE] > 0 {
            "pressão acima da proteção do traje"
        } else if gap[crate::equipment::TOXIC] > 0 {
            "atmosfera corrosiva"
        } else if self
            .enemies
            .items
            .iter()
            .any(|e| e.position.distance(self.astronaut) < 14.0)
        {
            "ataque de máquina Égide"
        } else {
            "ferimentos"
        }
    }

    /// A positioned sound for the audio thread: distance falloff over `range`
    /// metres plus stereo pan. `None` when it is out of earshot.
    pub fn sound_at(
        &self,
        clips: &'static [crate::audio::mix::Clip],
        volume: f32,
        at: DVec3,
        range: f64,
    ) -> Option<crate::audio::Sfx> {
        let (distance, bearing) = self.bearing_to(at);
        crate::audio::spatialize(volume, distance, bearing, range)
            .map(|(v, pan, behind)| crate::audio::Sfx::AnyAt(clips, v, pan, behind, at))
    }

    /// Distance (m) and bearing (radians, 0 = straight ahead, positive to the
    /// right of the screen) from the player to a planet-space point, on the
    /// local horizon.
    pub fn bearing_to(&self, point: DVec3) -> (f64, f64) {
        let (forward, right, up) = self.directions();
        let delta = point - self.body();
        let flat = delta - up * delta.dot(up);
        let ahead = (forward - up * forward.dot(up)).normalize_or_zero();
        // The scene is mirrored (see `core::compass`): the screen's right is `-right`.
        (delta.length(), (-flat.dot(right)).atan2(flat.dot(ahead)))
    }

    /// Where the player's eyes are: the ship while flying it.
    fn body(&self) -> DVec3 {
        if self.mode == Mode::Ship { self.ship } else { self.astronaut }
    }

    fn ground_along(&self, direction: DVec3, chunks: Option<&ChunkStreamer>, search_m: f64) -> f64 {
        match chunks {
            Some(stream) => stream.ground_radius(
                direction.normalize(),
                &self.generator,
                self.planet.radius_m,
                search_m,
            ),
            None => self
                .generator
                .surface_radius(to_core(direction), self.planet.radius_m),
        }
    }

    pub fn position(&self) -> DVec3 {
        match self.mode {
            Mode::Foot => self.astronaut,
            Mode::Ship => self.ship,
            Mode::Mothership => self
                .mothership
                .as_ref()
                .map_or(self.astronaut, |grid| grid.hull_center()),
        }
    }

    pub fn basis(&self) -> (DVec3, DVec3, DVec3) {
        // Inside the mothership the reference frame *is* the grid frame; the
        // astronaut's yaw works relative to the hull, not the planet.
        if self.mode == Mode::Mothership {
            if let Some(grid) = &self.mothership {
                return grid.frame;
            }
        }
        let up = self.position().normalize();
        let (east, north) = surface_axes(up);
        (east, up, north)
    }

    pub fn nearest_prop(&self) -> Option<&crate::universe::props::Prop> {
        self.nearby_props
            .iter()
            .filter(|p| p.position.distance(self.astronaut) < HARVEST_REACH_M)
            .filter(|p| !self.spent(p.id))
            .min_by(|a, b| {
                a.position
                    .distance_squared(self.astronaut)
                    .total_cmp(&b.position.distance_squared(self.astronaut))
            })
    }

    /// F beside an object: drops by its genome. Plants grow back, stones do not.
    fn harvest_nearest(&mut self) -> bool {
        let Some(&prop) = self.nearest_prop() else {
            return false;
        };
        let amount = prop.params.harvest_drop_rate.round() as u32 * self.bloom_yield(&prop);
        let mut stored = 0;
        for _ in 0..amount {
            stored += u32::from(self.inventory.add_block(prop.yields));
        }
        if stored == 0 {
            return false;
        }
        self.storm_harvest(&prop);
        self.feral_harvest(&prop);
        self.take_prop(&prop);
        self.progress.xp += 1;
        if !self.inventory.creative {
            let biome = self.generator.biome_at(to_core(self.astronaut));
            if self.progress.catalog_biome(biome.surface_id()) {
                self.vesper.announce(
                    "biome_sample",
                    crate::vesper::Mood::Info,
                    format!(
                        "Amostra catalogada: {} (+15 XP · {} biomas registrados).",
                        biome.name(),
                        self.progress.surveyed_biomes.len()
                    ),
                );
            }
        }
        self.sounds.push(crate::audio::Sfx::Plant);
        self.sounds
            .push(crate::audio::Sfx::Dug(crate::audio::mix::surface_of(
                prop.yields,
            )));
        use crate::universe::props::PropKind;
        match prop.kind {
            PropKind::Shrub if crate::universe::food_plants::seed_slot(prop.yields).is_some() => {
                self.inventory.add_block(crate::tools::FRUIT);
                self.inventory.add_block(crate::tools::FRUIT);
            }
            PropKind::Fungus => {
                self.inventory.add_block(crate::tools::MUSHROOM);
            }
            _ => {}
        }
        true
    }

    /// Once per second, with the geophysical scanner worn, probe below and around.
    fn refresh_geoscan(&mut self, dt: f64) {
        self.geoscan_timer -= dt;
        if self.geoscan_timer > 0.0 {
            return;
        }
        self.geoscan_timer = 1.0;
        self.geoscan = None;
        if !self.environment.suit.geoscan || self.mode != Mode::Foot {
            return;
        }
        if !self.inventory.creative {
            let biome = self.generator.biome_at(to_core(self.astronaut));
            let _ = self.progress.catalog_biome(biome.surface_id());
        }
        let (east, up, north) = self.basis();
        let down = -up;
        let max_depth = self.progress.scanner_depth();
        let offsets = [
            DVec3::ZERO,
            east * 6.0,
            -east * 6.0,
            north * 6.0,
            -north * 6.0,
        ];
        let found = (1..=max_depth).find_map(|depth| {
            offsets.into_iter().find_map(|side| {
                let p = self.astronaut + side + down * f64::from(depth);
                let voxel = self
                    .generator
                    .sample_voxel(to_core(p), self.planet.radius_m);
                voxel.is_ore().then_some((depth, voxel.id))
            })
        });
        let province = crate::universe::geology::province(
            self.planet.seed,
            to_core(self.astronaut.normalize()),
        )
        .label();
        let site = crate::universe::ruins::nearest_info(
            &self.generator,
            self.planet.radius_m,
            self.astronaut,
            2,
        );
        let mut line = found.map_or_else(
            || format!("Scanner ({province}): sem veios em {max_depth} m"),
            |(depth, id)| {
                let name = crate::items::definition(id).map_or(String::new(), |d| d.name);
                format!("Scanner ({province}): {name} a {depth} m")
            },
        );
        if let Some((pos, kind, _)) = site {
            line.push_str(&format!(
                " · {} a {:.0} m",
                kind.label(),
                pos.distance(self.astronaut)
            ));
        }
        // Element assay of the ground underfoot (what mining it will yield).
        let ground = self
            .generator
            .sample_voxel(to_core(self.astronaut + down * 2.0), self.planet.radius_m);
        if let Some(hint) = crate::fabrication::composition_hint(ground.id, self.planet.seed) {
            line.push_str(" · ");
            line.push_str(&hint);
        }
        self.geoscan = Some(line);
    }

    /// Station codes installed in the mothership hull, sorted and unique.
    pub fn aboard_stations(&self) -> Vec<u8> {
        let Some(grid) = &self.mothership else {
            return Vec::new();
        };
        let mut list: Vec<u8> = grid
            .cells
            .values()
            .map(|cell| crate::fabrication::station_code(cell.id))
            .filter(|code| *code != 0)
            .collect();
        list.sort_unstable();
        list.dedup();
        list
    }

    /// A workstation only grants access while opened, nearby, on this planet.
    pub fn crafting_tier(&self) -> u8 {
        if self.mode == Mode::Mothership {
            // Aboard: the selected bench installed in the hull, else the
            // Fab-Core printer at its installed print-head level. The printer
            // covers only printer recipes (tiers 10..=13). Without ZPE power
            // only backpack recipes work.
            if !self.ship_systems.powered() {
                return crate::fabrication::station::BACKPACK;
            }
            if let Some(code) = self.aboard_station {
                if self.aboard_stations().contains(&code) {
                    return code;
                }
            }
            crate::fabrication::printer_tier(self.progress.fab_core.clamp(1, 4))
        } else {
            self.open_station
                .filter(|key| {
                    key.0 == self.planet.seed && {
                        let cell = crate::voxel::interaction::Cell {
                            chunk: key.1,
                            xyz: key.2,
                        };
                        cell.center(crate::voxel::cubesphere::Grid::new(self.planet.radius_m))
                            .distance(self.astronaut)
                            < 6.0
                    }
                })
                .and_then(|key| self.stations.map.get(&key))
                .map_or(1, |s| s.crafting.max(1))
        }
    }

    /// Axes of the camera-relative render frame anchored at `stream_position`.
    /// During a landing the ship is still in orbit while the origin is already
    /// at the marked site, so `basis()` would tilt the whole local scene.
    pub fn render_basis(&self) -> (DVec3, DVec3, DVec3) {
        if self.mode == Mode::Mothership {
            return self.basis();
        }
        let up = self.stream_position().normalize();
        let reference = if up.z.abs() > 0.95 {
            DVec3::X
        } else {
            DVec3::Z
        };
        let east = reference.cross(up).normalize();
        (east, up, up.cross(east).normalize())
    }

/// The HUD revealed so far: 0..=2, see `Progress::hud_stage`. Creative,
    /// the full-HUD setting and any vehicle show everything.
    pub fn hud_stage(&self) -> u8 {
        if self.full_hud || self.inventory.creative || self.mode != Mode::Foot {
            2
        } else {
            self.progress.hud_stage()
        }
    }

    /// Suit telemetry also appears whenever the suit has something to say:
    /// a hazard on this world, a rising dose or a dangerous temperature.
    pub fn telemetry_needed(&self) -> bool {
        let env = &self.environment;
        self.hud_stage() >= 2
            || env.hazards.iter().any(|h| *h > 0)
            || env.dose_msv > 1.0
            || !(253.0..=318.0).contains(&env.temperature_k)
    }

    /// The HUD objective line for the current mode.
    pub fn short_objective(&self) -> String {
        if let Some((_, _, text)) = self.lesson() {
            return text;
        }
        if let Some(name) = self.project_name().filter(|_| !self.project_path.step.is_empty()) {
            return format!("{name}: {}", self.project_path.step);
        }
        match self.mode {
            Mode::Mothership => "Abra o mapa (M), escolha um destino e desça com F".into(),
            Mode::Ship => "Pouse e saia com F; para voltar, use a navegação".into(),
            _ => self.progress.short_objective(),
        }
    }

    /// Sign of the vertical look axis.
    pub fn look_up(&self) -> f64 {
        if self.invert_look { -1.0 } else { 1.0 }
    }

    pub fn right_direction(&self) -> DVec3 {
        self.directions().1
    }

    pub fn directions(&self) -> (DVec3, DVec3, DVec3) {
        if self.mode == Mode::Ship && self.cabin.standing {
            let (_, (side, _, ahead)) = self.cabin_view();
            return (ahead, side, self.ship.normalize_or(DVec3::Y));
        }
        let (east, up, north) = self.basis();
        let horizontal = east * self.yaw.sin() + north * self.yaw.cos();
        let forward = horizontal * self.pitch.cos() + up * self.pitch.sin();
        let right = east * self.yaw.cos() - north * self.yaw.sin();
        (forward, right, up)
    }

    /// Aim vector used for mining/building raycasts. Independent of the
    /// horizontal walk vector so looking at a block while walking is fine.
    pub fn forward_direction(&self) -> DVec3 {
        self.directions().0
    }

    /// Installs printed print-head modules into the Fab-Core: each head in the
    /// backpack raises the printer Mk (never lowers it) and is consumed.
    /// Returns the new Mk when something was installed.
    pub fn install_print_heads(&mut self) -> Option<u8> {
        let mut installed = None;
        for slot in &mut self.inventory.slots {
            let Some(mk) = crate::fabrication::head_upgrade(slot.id) else {
                continue;
            };
            if slot.count == 0 {
                continue;
            }
            if mk > self.progress.fab_core.max(1) {
                self.progress.fab_core = mk;
                installed = Some(mk);
            }
            *slot = crate::inventory::Stack::default();
        }
        if let Some(mk) = installed {
            const ROMAN: [&str; 5] = ["", "I", "II", "III", "IV"];
            self.chat.log.push(format!(
                "Fab-Core: cabeçote instalado. Impressora 3D agora em Mk {}.",
                ROMAN[usize::from(mk)]
            ));
            self.sounds.push(crate::audio::Sfx::Confirm);
        }
        installed
    }

    /// Element units released by mining a natural block (backpack items).
    pub fn extract_elements(&self, block: u16, center: DVec3, roll: u64) -> Vec<u16> {
        let dir = center.normalize_or_zero();
        let surface = self.generator.surface_radius(to_core(dir), self.planet.radius_m);
        let depth = (surface - center.length()).max(0.0);
        crate::fabrication::extract(block, depth, self.planet.seed, to_core(center), roll)
    }

    pub fn collect_block(&mut self, id: u16, position: DVec3) {
        if !self.inventory.add_block(id) {
            // Minério não fica no chão por causa de terra: o terreno mais
            // pesado sai do bolso e fica no chão (recuperável) para abrir
            // espaço. Se ainda não couber, tudo volta como estava.
            if (crate::voxel::block::Voxel { id, orientation: 0, state_data: 0 }).is_ore() {
                if let Some(terreno) = self.inventory.take_heaviest_terrain() {
                    if self.inventory.add_block(id) {
                        self.dropped_items.push((position, terreno));
                        return;
                    }
                    for _ in 0..terreno.count {
                        self.inventory.add_block(terreno.id);
                    }
                }
            }
            self.dropped_items.push((
                position,
                crate::inventory::Stack {
                    id,
                    count: 1,
                    wear: 0,
                },
            ));
            const AVISO: &str = "Mochila cheia: o que for minerado fica no chão até você esvaziar.";
            let repetido = self.chat.log.iter().rev().take(5).any(|l| l == AVISO);
            if !repetido {
                self.chat.log.push(AVISO.to_string());
            }
        }
    }

    /// True when a lit furnace on this planet is within earshot.
    pub fn furnace_near(&self) -> bool {
        let grid = crate::voxel::cubesphere::Grid::new(self.planet.radius_m);
        self.stations.map.iter().any(|((planet, pos, _), s)| {
            *planet == self.planet.seed
                && s.furnace
                && s.burn_left > 0.0
                && grid.chunk_center(*pos).distance(self.astronaut) < 32.0
        })
    }

    /// Contextual first-expedition & campaign guidance; Vesper never asks the
    /// player to mine the planet while they are standing in the orbital cabin.
    pub fn guidance(&self) -> (&'static str, &'static str) {
        if self.mode == Mode::Mothership {
            if self.progress.flags & crate::progression::FLAG_RUIN != 0 {
                let (title, _, directive) =
                    crate::campaign::status(&self.progress, self.has_star_core());
                return (title, directive);
            }
            return ("Primeira descida", "Abra M para escolher um destino no planeta. Use F para embarcar na SSTO e iniciar a descida. A nave-mãe é sua base de reabastecimento.");
        }
        if self.mode == Mode::Ship {
            return ("Pilotagem e retorno", "Na superfície, F sai da SSTO. Preserve seu ponto de pouso. Quando voltar a bordo, use a navegação para subir e retornar à nave-mãe.");
        }
        self.progress.next_action()
    }

    /// A slab of `quarters` was placed: whether a whole item must be spent.
    pub fn slab_placed(&mut self, id: u16, quarters: u8) -> bool {
        if quarters >= 4 {
            return true;
        }
        let bank = self.quarter_bank.entry(id).or_insert(0);
        if *bank >= quarters {
            *bank -= quarters;
            false
        } else {
            *bank += 4 - quarters;
            true
        }
    }

    /// A slab of `quarters` was mined: whether a whole item drops.
    pub fn slab_mined(&mut self, id: u16, quarters: u8) -> bool {
        if quarters >= 4 {
            return true;
        }
        let bank = self.quarter_bank.entry(id).or_insert(0);
        *bank += quarters;
        if *bank >= 4 {
            *bank -= 4;
            true
        } else {
            false
        }
    }

    /// Terrain mining: the block pops out and waits to be picked up.
    pub fn drop_block(&mut self, id: u16, position: DVec3) {
        let up = position.normalize_or_zero();
        self.drops.spawn(id, 1, position, up * 2.5);
    }

    pub fn eye_position(&self) -> DVec3 {
        let (torso, eyes) = if self.crouched {
            (
                crate::core::player::PLAYER_CROUCH_TORSO_HEIGHT_M,
                crate::core::player::PLAYER_CROUCH_EYE_HEIGHT_M,
            )
        } else {
            (
                crate::core::player::PLAYER_TORSO_HEIGHT_M,
                crate::core::player::PLAYER_EYE_HEIGHT_M,
            )
        };
        self.astronaut + self.basis().1 * (eyes - torso)
    }

    /// Height above the *edited* voxel terrain when a streamer is supplied,
    /// else above the analytic exterior SDF. Used by "orbit view" triggers so
    /// mining a pit no longer flings the camera into orbit above your head.
    pub fn altitude(&self) -> f64 {
        self.altitude_grounded(None)
    }

    pub fn altitude_grounded(&self, chunks: Option<&ChunkStreamer>) -> f64 {
        match self.mode {
            Mode::Foot => {
                // Over a sea, the surface is the water, not the sea floor:
                // swimming above a deep ocean is not "in orbit" (that dropped
                // every loaded chunk and the far ring).
                let ground = self.ground_along(self.astronaut, chunks, 120.0);
                let sea = self.generator.sea().map_or(f64::MIN, |(_, level)| self.planet.radius_m + level);
                self.astronaut.length() - ground.max(sea)
            }
            Mode::Ship => {
                self.position().length()
                    - self
                        .generator
                        .exterior_radius(to_core(self.position()), self.planet.radius_m)
            }
            Mode::Mothership => match &self.mothership {
                Some(grid) => {
                    let hull = grid.hull_center();
                    hull.length()
                        - self
                            .generator
                            .surface_radius(to_core(hull), self.planet.radius_m)
                }
                None => 0.0,
            },
        }
    }

    /// Acople automático à Nave Mãe quando o SSTO atinge a fase de vácuo
    /// orbital: a grade RIGIDA do casco (frame `(east, up, north)`) é
    /// translacionada para o ponto da espaçonave e o tripulante passa ao
    /// convés interno (mesma física de embarque do deck). Deflagrado pelo
    /// botão HUD "ACOPLAR" exibido apenas em órbita.
    pub fn mothership_board_from_orbit(&mut self) -> bool {
        if self.mode != Mode::Ship
            || self.flight_phase != FlightPhase::Vacuum
            || self.transfer.is_some()
        {
            return false;
        }
        let Some(grid) = self.mothership.as_mut() else {
            // No hull exists to board (dockable reserve is future work); step back to Foot.
            self.mode = Mode::Foot;
            return false;
        };
        if self.ship.distance(grid.hull_center()) > 150.0 {
            return false;
        }
        let deck_m = (-grid.half_sizes[1] + 1) as f64 * crate::voxel::chunk::VOXEL_SIZE_M;
        self.astronaut = grid.to_world(DVec3::new(
            0.25,
            deck_m + crate::core::player::PLAYER_TORSO_HEIGHT_M,
            0.25,
        ));
        self.mode = Mode::Mothership;
        self.grounded = true;
        self.vertical_speed = 0.0;
        self.height_above_ground = 0.0;
        self.foot_velocity = DVec3::ZERO;
        self.orbit_view = false;
        self.first_person = true;
        if let Some(bay) = self.bay() {
            self.ship = bay;
            self.ship_velocity = DVec3::ZERO;
        }
        self.leave_planet();
        self.show_new_globes();
        true
    }

    /// Boarding reach measured from the hull *center*: generous, because the
    /// hull half-width is 11.5 m and the whole shell must stay clear of the
    /// spawn point (docked at 13 m, center ~25.6 m away).
    pub const HULL_BOARDING_REACH_M: f64 = 50.0;

    /// F, without knowing the loaded ground (scripts and tests).
    pub fn interact(&mut self) -> bool {
        self.interact_on(None)
    }

    pub fn interact_on(&mut self, chunks: Option<&ChunkStreamer>) -> bool {
        if self.tend_deck() || self.use_machine() || self.use_spot() || self.board() {
            return true;
        }
        if self.mode == Mode::Ship && self.cabin.standing {
            return false;
        }
        match self.mode {
            Mode::Mothership if self.altitude() > 120.0 => self.begin_transfer(true),
            Mode::Mothership => {
                // Step out onto the planet surface at the radial direction of
                // the hull, switching back to planet-radial physics.
                let Some(grid) = self.mothership.as_ref() else {
                    self.mode = Mode::Foot;
                    return false;
                };
                let radial = grid.hull_center().normalize();
                let surface = self
                    .generator
                    .surface_radius(to_core(radial), self.planet.radius_m);
                self.astronaut = radial * (surface + 1.0);
                self.mode = Mode::Foot;
                self.orbit_view = false;
                self.foot_velocity = DVec3::ZERO;
                self.height_above_ground = 0.0;
                self.vertical_speed = 0.0;
                self.grounded = false;
                true
            }
            // Nearest-first boarding: the hull wins when it is the closer
            // option, otherwise the small ship does.
            Mode::Foot
                if self.mothership.is_some() && {
                    let hull = self.mothership.as_ref().unwrap().hull_center();
                    let hull_dist = self.astronaut.distance(hull);
                    hull_dist < Self::HULL_BOARDING_REACH_M
                        && hull_dist <= self.astronaut.distance(self.ship)
                } =>
            {
                // Board the hull: physics instantly moves to the grid frame
                // and the astronaut is placed on the interior deck (the top
                // face of the bottom shell cell row).
                let Some(grid) = self.mothership.as_ref() else {
                    return false;
                };
                let deck_m = (-grid.half_sizes[1] + 1) as f64 * crate::voxel::chunk::VOXEL_SIZE_M;
                self.astronaut = grid.to_world(DVec3::new(0.25, deck_m + 1.0, 0.25));
                self.mode = Mode::Mothership;
                self.grounded = true;
                self.vertical_speed = 0.0;
                self.height_above_ground = 0.0;
                self.foot_velocity = DVec3::ZERO;
                self.orbit_view = false;
                true
            }
            // Board the ship, unless a collectable object is closer than it:
            // a stone beside the landing pad must be pickable with F.
            Mode::Foot
                if self.astronaut.distance(self.ship) < 9.0
                    && self
                        .nearest_prop()
                        .is_none_or(|p| p.position.distance(self.astronaut) > self.astronaut.distance(self.ship)) =>
            {
                self.first_person = true;
                self.mode = Mode::Ship;
                true
            }
            Mode::Foot => {
                self.interact_core() || self.interact_villager() || self.interact_animal() || self.take_sample() || self.harvest_nearest()
            }
            Mode::Ship => self.step_out(chunks),
        }
    }

    #[cfg(test)]
    pub fn step(&mut self, dt: f64) {
        self.step_grounded(dt, None)
    }

    pub fn step_grounded(&mut self, dt: f64, chunks: Option<&ChunkStreamer>) {
        self.tick_dome(dt);
        self.tick_workshop(dt);
        self.tick_gear(dt, chunks);
        self.tick_cabin(dt.clamp(0.0, 0.05));
        self.tick_space(dt.clamp(0.0, 0.05));
        if self.mode != Mode::Mothership {
            self.aboard_station = None;
        } else {
            // The hydroponic greenhouse feeds the ship depot.
            self.drone.charge(dt);
            let grown = self.ship_systems.tick(dt);
            if grown > 0 {
                let free = self.depot.free();
                let n = grown.min(free);
                if n > 0 {
                    *self.depot.items.entry(crate::tools::RATION).or_insert(0) += n;
                }
            }
            if self.ship_systems.infirmary && self.ship_systems.powered() {
                self.health = (self.health + 0.5 * dt).min(100.0);
            }
        }
        self.camera_kick = (self.camera_kick - dt * 6.0).max(0.0);
        if self.hitstop > 0.0 {
            self.hitstop -= dt;
            return;
        }
        // Mining re-arms this every frame; releasing it eases the arm back.
        self.arm_active = (self.arm_active - dt * 5.0).max(0.0);
        if (!self.input.mine || self.attack_cooldown > 0.0) && self.arm_active > 0.0 {
            self.arm_phase = (self.arm_phase + dt.max(0.0) * 3.5).fract();
        }
        let up = self.astronaut.normalize_or_zero();
        let horizontal = self.foot_velocity - up * self.foot_velocity.dot(up);
        let blend = 1.0 - (-dt.max(0.0) * 9.0).exp();
        let running = matches!(self.mode, Mode::Foot | Mode::Mothership)
            && self.input.sprint
            && self.input.forward
            && !self.crouched
            && !self.sprint_exhausted
            && self.stamina > 0.1
            && self.hunger > 6.0
            && horizontal.length_squared() > 0.25;
        self.sprint_blend += (f64::from(running) - self.sprint_blend) * blend;
        self.swim_blend +=
            (f64::from(self.swimming && self.mode == Mode::Foot) - self.swim_blend) * blend;
        self.walk_phase = (self.walk_phase + horizontal.length().min(10.0) * dt * 2.4)
            .rem_euclid(std::f64::consts::TAU);
        if dt > 0.0 {
            if let Some(stream) = chunks {
                self.fluids.tick(
                    256,
                    |cell| {
                        let p = (DVec3::new(cell[0] as f64, cell[1] as f64, cell[2] as f64)
                            + DVec3::splat(0.5))
                            * 0.5;
                        let key = crate::voxel::interaction::Cell::at(stream.grid, p);
                        stream.chunks.get(&key.chunk).is_some_and(|chunk| {
                            !chunk
                                .get(
                                    key.xyz[0] as usize,
                                    key.xyz[1] as usize,
                                    key.xyz[2] as usize,
                                )
                                .is_solid()
                        })
                    },
                    crate::simulation::fluids::radial_down,
                );
            }
        }
        self.particles.tick(
            dt,
            -self.astronaut.normalize_or_zero() * self.planet.surface_gravity_m_s2,
            |p| {
                chunks.is_some_and(|stream| {
                    stream
                        .voxel_at(p, &self.generator, self.planet.radius_m)
                        .is_solid()
                })
            },
        );
        if let Some(stream) = chunks {
            self.tick_cozy(dt, stream);
            self.tick_recall(dt);
            self.tick_line(dt, stream);
            self.tick_life(dt, stream);
            self.tick_exobiology(dt, stream);
            self.tick_flocks(dt);
            self.tick_twilight();
            self.tick_flutter(dt, stream);
            let lure = self.holding_food();
            let radius = self.planet.radius_m;
            let generator = &self.generator;
            let gravity = self.player_gravity();
            let ground = crate::simulation::livestock::Ground {
                grid: stream.grid,
                gravity,
                solid: |p: DVec3| stream.voxel_at(p, generator, radius).is_solid(),
                liquid: |p: DVec3| stream.voxel_at(p, generator, radius).is_liquid(),
            };
            let births = crate::simulation::livestock::tick(
                &mut self.livestock,
                dt,
                self.planet.seed,
                self.environment.time_s,
                self.astronaut,
                lure,
                &ground,
            );
            if births > 0 {
                self.progress.flags |= crate::progression::FLAG_BIRTH;
                self.progress.xp += 5 * births as u32;
            }
            self.progress.xp += crate::simulation::livestock::tick_companion_guards(
                &mut self.livestock,
                &mut self.enemies,
                self.planet.seed,
                dt,
                &ground,
            );
            if births > 0 {
                self.welcome_young(births);
            }
            let herd = &self.livestock;
            self.biosphere
                .animals
                .retain(|a| !herd.iter().any(|t| t.animal.spawn.id == a.spawn.id));
            self.drops.tick(
                dt,
                self.astronaut,
                self.planet.surface_gravity_m_s2 * self.exo.gravity_factor(),
                &mut self.inventory,
                |p| {
                    stream
                        .voxel_at(p, &self.generator, self.planet.radius_m)
                        .is_solid()
                },
            );
        }
        self.environment.suit = self.inventory.suit_stats();
        self.environment.suit.oxygen_use *= self.lab_air();
        self.environment.suit.protection = self.field_protection(self.environment.suit.protection);
        self.dress();
        self.environment.radiation_msv_s = if self.mode == Mode::Foot
            && self.generator.biome_at(to_core(self.astronaut)).class()
                == crate::universe::biome::BiomeClass::RadiationWorld
        {
            1.0
        } else {
            0.0
        };
        self.refresh_geoscan(dt);
        // Torso decides swimming and damage; eye level tints the camera.
        let liquid_at = |p: DVec3| {
            let voxel = chunks.map_or_else(
                || {
                    self.generator
                        .sample_voxel(to_core(p), self.planet.radius_m)
                },
                |s| s.voxel_at(p, &self.generator, self.planet.radius_m),
            );
            voxel.is_liquid().then_some(voxel)
        };
        let (torso, eye) = if self.mode == Mode::Foot {
            let up = self.astronaut.normalize();
            (
                liquid_at(self.astronaut),
                liquid_at(self.astronaut + up * 0.8),
            )
        } else {
            (None, None)
        };
        if torso.is_some() && !self.swimming && self.vertical_speed < -2.0 && self.feedback_bursts.len() < 30 {
            let up = self.astronaut.normalize_or_zero();
            self.feedback_bursts.push((self.astronaut + up * 0.9, [0.80, 0.90, 1.0]));
            self.feedback_bursts.push((self.astronaut + up * 0.7, [0.55, 0.72, 0.95]));
        }
        self.swimming = torso.is_some();
        self.torso_liquid = torso.map(|v| v.id);
        if self.swimming && eye.is_none() {
            let up = self.astronaut.normalize_or_zero();
            let flat = self.foot_velocity - up * self.foot_velocity.dot(up);
            self.wake_clock += dt;
            if flat.length() > 1.5 && self.wake_clock > 0.3 && self.feedback_bursts.len() < 24 {
                self.wake_clock = 0.0;
                self.feedback_bursts.push((self.astronaut + up * 1.15 - flat.normalize() * 0.4, [0.78, 0.88, 0.95]));
            }
        }
        self.thermal_bath = torso.is_some_and(|voxel| {
            voxel.id == 275 && voxel.state_data != crate::universe::formations::HOT_BRINE
        });
        self.eye_liquid = eye.map(|voxel| voxel.id);
        self.environment.liquid_dps = torso.map_or(0.0, |voxel| {
            if voxel.id == 275 && voxel.state_data == crate::universe::formations::HOT_BRINE {
                2.0 * self.environment.suit.hot_use
            } else {
                crate::universe::liquid::get(voxel.id).map_or(0.0, |l| l.dps)
            }
        });
        self.tick_depth();
        let bat_before = self.environment.battery;
        self.environment.refuge_k = self.nest_air();
        (self.environment.moon, self.environment.giant) = (self.has_moon(), self.is_moon());
        let damage = self.environment.tick(
            dt,
            self.astronaut.to_array(),
            self.inventory.weight_kg() / self.inventory.capacity_kg,
            crate::universe::climate_v10::ambient_k(
                self.planet.seed,
                self.planet.atmosphere().surface_temperature_k,
                self.astronaut,
                self.planet.radius_m,
                self.environment.time_s / self.environment.day_period_s().max(1.0),
            ),
            self.mode == Mode::Foot,
        );
        // v10 extreme weather pushes an exposed astronaut.
        if let Some(event) = self.environment.extreme {
            let push = event.wind_push();
            if self.mode == Mode::Foot && push > 0.0 && !self.kit.base.anchored {
                let dir = self.astronaut.normalize_or_zero();
                let day = self.environment.time_s / self.environment.day_period_s().max(1.0);
                let wind = crate::universe::climate_v10::wind(self.planet.seed, dir, day);
                self.foot_velocity += wind * push * dt;
            }
        }
        if self.environment.battery < bat_before {
            let drain = bat_before - self.environment.battery;
            let saved = drain * (1.0 - self.progress.research_battery_factor());
            self.environment.battery = (self.environment.battery + saved).min(100.0);
        }
        if self.thermal_bath && !self.inventory.creative {
            self.progress.flags |= crate::progression::FLAG_THERMAL;
            self.health = (self.health + dt * 0.75).min(100.0);
            self.stamina = (self.stamina + dt * 16.0).min(100.0);
            self.environment.battery = (self.environment.battery + dt * 0.25).min(100.0);
        }
        if self.mode == Mode::Foot && self.altitude() < 180.0 {
            if self.grounded
                && !self.inventory.creative
                && self.health > 0.0
                && self.progress.survey(self.planet.seed, dt)
            {
                self.inventory.capacity_kg += 2.0;
                self.sounds.push(crate::audio::Sfx::Confirm);
            }
            if let Some(stream) = chunks {
                let gravity = self.player_gravity();
                self.biosphere.noise = self.senses().noise;
                self.biosphere.swim_speed = self.foot_velocity.length();
                self.biosphere.day = self.ecology_day();
                self.biosphere.year = self.world_year();
                self.biosphere.tick(
                    dt,
                    self.astronaut,
                    self.environment.time_s,
                    self.environment.daylight,
                    &self.generator,
                    self.planet.radius_m,
                    gravity,
                    stream,
                );
            }
        }
        self.tick_deep(dt);
        self.tick_goal(dt);
        self.tick_route();
        self.tick_explored();
        self.tick_training(dt, chunks);
        let raw_bites = std::mem::take(&mut self.biosphere.bites);
        let bites = raw_bites * self.armor_factor() * self.guard_damage_factor();
        if raw_bites > 0.0 && self.is_parrying() {
            self.progress.flags |= crate::progression::FLAG_PARRY;
        }
        let health_before = self.health;
        self.health = if self.inventory.creative {
            100.0
        } else {
            (self.health - (damage + bites) * self.progress.damage_factor()).max(0.0)
        };
        self.note_wound(Wound::Bite, bites);
        self.note_wound(Wound::Air, damage);
        if std::env::var_os("AETHER_QA_DAMAGE").is_some() && self.health < health_before {
            eprintln!(
                "[QA-DMG] health {:.1}->{:.1} env={:.3}/s bites={:.1} oxy={:.1} bat={:.1} temp={:.1}K dose={:.1} liquid={:.1} weather={:?} pos={:?}",
                health_before,
                self.health,
                damage / dt.max(1e-6),
                bites,
                self.environment.oxygen,
                self.environment.battery,
                self.environment.temperature_k,
                self.environment.dose_msv,
                self.environment.liquid_dps,
                self.environment.weather,
                self.astronaut.to_array(),
            );
        }
        if self.inventory.creative {
            self.stamina = 100.0;
            self.environment.oxygen = 100.0;
            self.environment.battery = 100.0;
        }
        self.dropped_items.retain_mut(|(position, stack)| {
            if position.distance(self.astronaut) < 2.8 {
                while stack.count > 0 && self.inventory.add_worn(stack.id, stack.wear) {
                    stack.count -= 1;
                }
            }
            stack.count > 0
        });
        let planet_seed = self.planet.seed;
        self.stations.tick_with_lock(
            dt,
            planet_seed,
            planet_rules::fuel_yield(planet_rules::oxygen_pa(&self.planet)),
            crate::voxel::cubesphere::Grid::new(self.planet.radius_m),
            |key| self.party.runs(key, self.open_station.as_ref()),
            |(planet, pos, xyz)| {
                // A neighbour somebody has open is left alone.
                let grid = crate::voxel::cubesphere::Grid::new(self.planet.radius_m);
                let beside = |dz: i32| {
                    let (p, c) = grid.offset(pos, xyz, [0, 0, dz]);
                    self.party.using(&(planet, p, c)).is_some()
                };
                self.party.on && (beside(1) || beside(-1)) || chunks.is_some_and(|s| {
                    s.chunks.get(&pos).is_some_and(|c| {
                        let v = c.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize);
                        v.id == crate::voxel::block::FUNNEL && v.state_data & 1 == 1
                    })
                })
            },
        );
        self.progress.tick(dt, &self.inventory);
        if std::mem::take(&mut self.progress.crash_started) {
            self.vesper.announce(
                "crash",
                crate::vesper::Mood::Info,
                "O efeito passou e você está mais lento, né? É o rebote. Daqui a pouco melhora.",
            );
        }
        let has = |id: u16| {
            self.inventory
                .slots
                .iter()
                .any(|s| s.id == id && s.count > 0)
        };
        let senses = crate::vesper::Senses {
            oxygen: self.environment.oxygen,
            battery: self.environment.battery,
            health: self.health,
            hunger: self.hunger,
            daylight: self.environment.daylight,
            weather: self.environment.weather,
            exposed: self.mode == Mode::Foot,
            can_electrolyse: has(crate::tools::ELECTROLYZER) && has(crate::tools::WATER),
            has_canister: has(crate::tools::O2_CANISTER),
            creative: self.inventory.creative,
            hazard: crate::vesper::worst_hazard(
                self.environment.hazards,
                self.environment.suit.protection,
            ),
            swimming: self.swimming,
        };
        let guidance = self.guidance();
        self.vesper.tick(dt, senses, guidance);
        let speaking = self.vesper.current.is_some() && self.mode == Mode::Foot;
        let (eye, forward, right) = (self.eye_position(), self.forward_direction(), self.right_direction());
        self.bat.humanoid = self.progress.vesper_humanoid;
        self.bat.modules = self.module_lights();
        let typing = speaking && self.vesper.typing();
        let perch = self.bat.position;
        let away = self.scout.away();
        if !away {
            self.bat.update(dt, self.astronaut, eye, forward, right, speaking, typing);
        }
        if let Some(chunks) = chunks.filter(|_| self.mode == Mode::Foot && !away) {
            // She comes closer instead of hovering inside a wall.
            let up = self.astronaut.normalize_or_zero();
            let inside = |p: DVec3| {
                [(0.0, -0.4), (0.0, 0.7), (-0.9, 0.0), (0.9, 0.0)].iter().any(|(x, h)| chunks.voxel_at(p + right * *x + up * *h, &self.generator, self.planet.radius_m).is_solid())
            };
            let wish = self.bat.position;
            if inside(wish) {
                self.bat.velocity = DVec3::ZERO;
                // Holding still beats creeping back into the wall every frame.
                self.bat.position = if perch.distance(eye) < 3.5 && !inside(perch) {
                    perch
                } else {
                    (1..=8).map(|i| wish.lerp(eye - up * 0.3, f64::from(i) / 10.0)).find(|p| !inside(*p)).unwrap_or(wish)
                };
            }
        }
        self.tick_hunger(dt);
        if self.health <= 0.0 {
            self.respawn();
            return;
        }
        if let Some((seed, at, when)) = self.death_site {
            let reached = seed == self.planet.seed
                && self.mode == Mode::Foot
                && at.distance(self.astronaut) < 3.0;
            if reached || self.environment.time_s - when > 600.0 {
                self.death_site = None;
            }
        }
        let dt = dt.clamp(0.0, 0.05);
        self.tick_ssto_recall(dt);
        self.tick_pad(dt, chunks);
        if self.tick_transfer(dt) {
            return;
        }
        if self.tick_ssto_orbit(dt) {
            return;
        }
        self.yaw += (self.input.turn_left as i32 - self.input.turn_right as i32) as f64
            * dt
            * self.turn_rate;
        self.pitch = (self.pitch
            + (self.input.pitch_up as i32 - self.input.pitch_down as i32) as f64 * dt * 1.2)
            .clamp(-1.3, 1.3);
        let (forward, right, up) = self.directions();
        let throttle = (self.input.forward as i32 - self.input.backward as i32) as f64;
        // The render frame (east, up, north) is mirrored on screen: world
        // "right" shows as screen left, so D strafes along -right.
        let strafe = (self.input.left as i32 - self.input.right as i32) as f64;
        let controls = movement::Controls {
            forward,
            right,
            up,
            throttle,
            strafe,
        };
        match self.mode {
            Mode::Foot => self.step_foot(dt, chunks, controls),
            Mode::Ship => {
                self.step_ship(dt, chunks, controls);
                // Kept for whoever steps out: the parked ship stays as it was left.
                self.progress.ship_way = crate::net::party::heading(self.ship, self.yaw).0.to_array();
            }
            Mode::Mothership => {
                self.step_mothership(dt, controls);
            }
        }
    }
}

pub fn to_core(v: DVec3) -> Vec3d {
    Vec3d::new(v.x, v.y, v.z)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod playground;
#[cfg(test)]
mod expedition_run;

/// A game in the seat of the SSTO, in orbit.
#[cfg(test)]
pub fn tests_ship() -> Game {
    let mut g = tests::game();
    crate::rendering::window::dock_mothership(&mut g);
    g.ensure_mothership_orbit();
    g.park_in_orbit();
    assert!(g.undock());
    g
}

#[cfg(test)]
mod aim_tests {
    use super::ray_hit;
    use glam::DVec3;

    #[test]
    fn only_what_is_under_the_crosshair_and_in_reach_is_hit() {
        let (eye, ahead) = (DVec3::ZERO, DVec3::X);
        assert_eq!(ray_hit(eye, ahead, DVec3::X * 2.0, 0.5, 3.4), Some(2.0));
        assert_eq!(ray_hit(eye, ahead, DVec3::Y * 2.0, 0.5, 3.4), None);
        assert_eq!(ray_hit(eye, ahead, -DVec3::X * 2.0, 0.5, 3.4), None);
        assert_eq!(ray_hit(eye, ahead, DVec3::X * 3.0, 0.5, 2.0), None);
    }
}
