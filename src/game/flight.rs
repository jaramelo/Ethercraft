//! The small ship as the pilot reads it: which phase it is in, what the ground
//! below is good for, and a way out that never ends inside a wall.
use super::*;
use crate::voxel::block::Voxel;

/// Half the width of the hull and the clearance it wants, metres.
const PAD_M: f64 = 4.0;
/// Below this the pilot is choosing where to land.
pub const PAD_SURVEY_M: f64 = 600.0;
/// Up to here the marks of the ground still guide a flight.
pub const COMPASS_M: f64 = 30_000.0;
/// Touching down faster than this is felt.
pub const FIRM_TOUCH_M_S: f64 = 9.0;
/// The pilot may only leave a ship slower and lower than this.
pub const EXIT_SPEED_M_S: f64 = 3.0;
pub const EXIT_HEIGHT_M: f64 = 5.0;

/// What the ship is doing. Always derived from the flight itself, never
/// stored, so it cannot disagree with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipState {
    Parked,
    LowFlight,
    HighFlight,
    /// At the ceiling of the atmosphere: only a held climb goes further.
    Edge,
    Space,
    Orbit,
    Landing,
    Climbing,
    /// Flying to its owner by itself.
    Called,
}

impl Game {
    /// Too fast and high over the ground for its blocks to matter. `was`
    /// keeps a small change of speed from loading and dropping them again.
    pub fn skimming(&self, was: bool) -> bool {
        let (speed, clear) = if was { (60.0, 45.0) } else { (110.0, 80.0) };
        self.mode == Mode::Ship && self.ship_velocity.length() > speed && self.altitude() > clear
    }
}

impl ShipState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Parked => "pousada",
            Self::LowFlight => "voo baixo",
            Self::HighFlight => "voo alto",
            Self::Edge => "borda da atmosfera",
            Self::Space => "espaço",
            Self::Orbit => "órbita automática",
            Self::Landing => "descida assistida",
            Self::Climbing => "subida assistida",
            Self::Called => "vindo até você",
        }
    }
}

/// What a landing right under the ship would meet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pad {
    /// Largest fall of the ground across the hull, metres.
    pub drop_m: f64,
    /// Liquid covering the ground.
    pub liquid: bool,
    /// Blocks or trunks in the way; `None` while that ground is not loaded.
    pub blocked: Option<bool>,
}

impl Pad {
    /// One line and whether it is safe to go down.
    pub fn verdict(&self) -> (&'static str, bool) {
        if self.liquid {
            ("líquido embaixo", false)
        } else if self.blocked == Some(true) {
            ("obstáculos embaixo", false)
        } else if self.drop_m > 3.0 {
            ("terreno inclinado", false)
        } else if self.blocked.is_none() {
            ("plano; obstáculos ainda não lidos", true)
        } else {
            ("área livre", true)
        }
    }
}

/// How the body moves right now, read from the movement itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Standing,
    Walking,
    Running,
    Crouched,
    Jumping,
    Falling,
    Swimming,
    Diving,
    ClimbingOut,
    Flying,
    Seated,
    Aboard,
    Piloting,
}

impl Stance {
    pub fn label(self) -> &'static str {
        match self {
            Self::Standing => "parado",
            Self::Walking => "andando",
            Self::Running => "correndo",
            Self::Crouched => "agachado",
            Self::Jumping => "subindo no ar",
            Self::Falling => "caindo",
            Self::Swimming => "nadando na superfície",
            Self::Diving => "mergulhado",
            Self::ClimbingOut => "saindo da água",
            Self::Flying => "voo criativo",
            Self::Seated => "sentado",
            Self::Aboard => "a bordo da nave-mãe",
            Self::Piloting => "pilotando",
        }
    }
}

impl Game {
    pub fn stance(&self) -> Stance {
        match self.mode {
            Mode::Ship => return Stance::Piloting,
            Mode::Mothership => return Stance::Aboard,
            Mode::Foot => {}
        }
        if self.seated.is_some() {
            Stance::Seated
        } else if self.inventory.creative && (self.creative_flying || self.spectator) {
            Stance::Flying
        } else if self.hauling > 0.0 {
            Stance::ClimbingOut
        } else if self.swimming {
            if self.eye_liquid.is_some() { Stance::Diving } else { Stance::Swimming }
        } else if !self.grounded {
            if self.vertical_speed > 0.0 { Stance::Jumping } else { Stance::Falling }
        } else if self.crouched {
            Stance::Crouched
        } else if self.foot_velocity.length() < 0.2 {
            Stance::Standing
        } else if self.sprint_blend > 0.5 {
            Stance::Running
        } else {
            Stance::Walking
        }
    }

    pub fn ship_state(&self) -> ShipState {
        if self.ssto_recall.is_some() {
            return ShipState::Called;
        }
        if let Some(t) = &self.transfer {
            return if t.landing { ShipState::Landing } else { ShipState::Climbing };
        }
        if self.ssto_orbiting {
            return ShipState::Orbit;
        }
        let height = self.ship_height();
        if self.ship_resting || height < 1.6 && self.ship_velocity.length() < 0.5 {
            ShipState::Parked
        } else if height >= SERVICE_CEILING_M {
            ShipState::Space
        } else if height > movement::ATMOSPHERE_GATE_M * 0.98 {
            ShipState::Edge
        } else if height > movement::LOW_FLIGHT_M {
            ShipState::HighFlight
        } else {
            ShipState::LowFlight
        }
    }

    /// Height of the ship over the natural ground or sea, in any mode.
    pub fn ship_height(&self) -> f64 {
        self.ship.length() - self.generator.exterior_radius(to_core(self.ship), self.planet.radius_m)
    }

    /// Climb rate, positive upwards.
    pub fn ship_climb(&self) -> f64 {
        self.ship_velocity.dot(self.ship.normalize_or_zero())
    }

    /// Reads the ground under the ship: relief and liquid from the planet,
    /// blocks and trunks from what is loaded.
    pub fn survey_pad(&self, chunks: Option<&ChunkStreamer>) -> Pad {
        let up = self.ship.normalize();
        let (east, north) = surface_axes(up);
        let radius = self.planet.radius_m;
        let mut heights = [0.0; 5];
        let mut liquid = false;
        for (h, (x, z)) in heights.iter_mut().zip([(0.0, 0.0), (PAD_M, 0.0), (-PAD_M, 0.0), (0.0, PAD_M), (0.0, -PAD_M)]) {
            let d = (self.ship + east * x + north * z).normalize();
            let column = self.generator.column(to_core(d), radius);
            *h = column.ground();
            liquid |= column.water_level().is_some_and(|w| w > *h);
        }
        let top = heights.iter().copied().fold(f64::MIN, f64::max);
        let low = heights.iter().copied().fold(f64::MAX, f64::min);
        let blocked = chunks.and_then(|s| {
            let mut hit = false;
            for x in [-3.0, 0.0, 3.0] {
                for z in [-3.0, 0.0, 3.0] {
                    let d = (up * top + east * x + north * z).normalize();
                    for h in [2.0, 4.0, 6.0, 8.0] {
                        let p = d * (top + h);
                        if !s.chunks.contains_key(&s.grid.cell(p).0) {
                            return None;
                        }
                        // The ship itself is not a block, so whatever is here is in the way.
                        hit |= s.voxel_at(p, &self.generator, radius).is_solid();
                    }
                }
            }
            Some(hit)
        });
        Pad { drop_m: top - low, liquid, blocked }
    }

    /// Keeps `pad` fresh while the pilot is low, four times a second.
    pub(super) fn tick_pad(&mut self, dt: f64, chunks: Option<&ChunkStreamer>) {
        if self.mode != Mode::Ship || self.transfer.is_some() || self.ship_height() > PAD_SURVEY_M {
            self.pad = None;
            return;
        }
        self.pad_clock -= dt;
        if self.pad.is_none() || self.pad_clock <= 0.0 {
            self.pad_clock = 0.25;
            self.pad = Some(self.survey_pad(chunks));
        }
    }

    /// Why the pilot cannot leave the ship right now.
    pub fn exit_refusal(&self) -> Option<String> {
        let speed = self.ship_velocity.length();
        let height = self.ship_height();
        if height >= EXIT_HEIGHT_M && !self.ship_resting {
            Some(if height < 2_000.0 {
                format!("A SSTO está a {height:.0} m do chão. Desça e pouse antes de sair.")
            } else {
                "A SSTO está em voo. Pouse antes de sair.".into()
            })
        } else if speed >= EXIT_SPEED_M_S {
            Some(format!("A SSTO ainda anda a {speed:.0} m/s. Solte os controles e espere parar."))
        } else {
            None
        }
    }

    /// Leaves the ship on the nearest spot with floor and room to stand.
    pub(super) fn step_out(&mut self, chunks: Option<&ChunkStreamer>) -> bool {
        if let Some(why) = self.exit_refusal() {
            self.chat.print(why);
            return false;
        }
        let up = self.ship.normalize();
        let (east, north) = surface_axes(up);
        let spot = |x: f64, z: f64| {
            let d = (self.ship + east * x + north * z).normalize();
            d * (self.generator.exterior_radius(to_core(d), self.planet.radius_m) + 1.0)
        };
        let at = match chunks.filter(|s| s.chunks.contains_key(&s.grid.cell(self.ship).0)) {
            None => Some(spot(2.0, 0.0)),
            Some(s) => self.standing_spot(self.ship - up * 1.3, 2.0, s),
        };
        let Some(at) = at else {
            self.chat.print("Não há onde pisar em volta da SSTO. Mova a nave para uma área livre.");
            return false;
        };
        self.astronaut = at;
        self.mode = Mode::Foot;
        self.orbit_view = false;
        self.foot_velocity = DVec3::ZERO;
        self.height_above_ground = 0.0;
        self.vertical_speed = 0.0;
        self.grounded = true;
        true
    }

    /// The nearest place around `center` (a point on the ground) where a body
    /// has floor and room: dry first, then the surface of a liquid.
    pub(super) fn standing_spot(&self, center: DVec3, from_m: f64, s: &ChunkStreamer) -> Option<DVec3> {
        let up = center.normalize();
        let (east, north) = surface_axes(up);
        let radius = self.planet.radius_m;
        let voxel = |p: DVec3| -> Option<Voxel> {
            s.chunks.contains_key(&s.grid.cell(p).0).then(|| s.voxel_at(p, &self.generator, radius))
        };
        let mut wet = None;
        for ring in 0..5 {
            let out = from_m + f64::from(ring);
            for turn in 0..8 {
                let a = f64::from(turn) * std::f64::consts::FRAC_PI_4;
                let d = (center + east * a.cos() * out + north * a.sin() * out).normalize();
                let base = center.length().floor();
                // Same level first, then a step down or up at a time.
                for lift in [0.0, -1.0, 1.0, -2.0, 2.0, -3.0, 3.0, -4.0, 4.0] {
                    let feet = base + lift;
                    let cell = |h: f64| voxel(d * (feet + h));
                    let (Some(floor), Some(legs), Some(head)) = (cell(-0.5), cell(0.5), cell(1.5)) else { continue };
                    if legs.is_solid() || head.is_solid() {
                        continue;
                    }
                    let at = d * (feet + crate::core::player::PLAYER_TORSO_HEIGHT_M);
                    if floor.is_solid() && !floor.is_liquid() && !legs.is_liquid() {
                        return Some(at);
                    }
                    if floor.is_liquid() && !legs.is_liquid() && wet.is_none() {
                        wet = Some(at);
                    }
                }
            }
        }
        wet
    }

    /// Stops the hull at loaded blocks: rests on top of them when coming down,
    /// is held back by them otherwise. A ship already inside one (an old save,
    /// a tree grown over it) is free to leave. True when it rests on blocks.
    pub(super) fn ship_against_blocks(&mut self, from: DVec3, s: &ChunkStreamer) -> bool {
        let radius = self.planet.radius_m;
        let solid = |center: DVec3| {
            let up = center.normalize();
            [-1.2, 0.0, 1.2].iter().any(|h| s.voxel_at(center + up * *h, &self.generator, radius).is_solid())
        };
        let path = self.ship - from;
        let steps = path.length().ceil().clamp(1.0, 24.0) as usize;
        if self.ship_height() > 400.0 || solid(from) {
            return false;
        }
        for i in 1..=steps {
            let at = from + path * (i as f64 / steps as f64);
            if !solid(at) {
                continue;
            }
            let free = from + path * ((i - 1) as f64 / steps as f64);
            let up = free.normalize();
            let climb = self.ship_velocity.dot(up);
            let across = self.ship_velocity - up * climb;
            // Would it be clear one step sideways without the fall? Then the
            // block is under the keel, not in front of the nose.
            let step = path / steps as f64;
            let sideways = step - up * step.dot(up);
            if climb <= 0.0 && !solid(free + sideways) {
                self.touch_down(-climb);
                self.ship = free + sideways;
                self.ship_velocity = across * 0.9;
                return true;
            } else {
                if across.length() > FIRM_TOUCH_M_S {
                    self.camera_kick = self.camera_kick.max((across.length() / 40.0).min(1.0));
                    self.sounds.push(crate::audio::Sfx::Dug(crate::audio::mix::Surface::Stone));
                    self.bump_ship(across.length());
                }
                self.ship = free;
                self.ship_velocity = up * climb.min(0.0);
            }
            return false;
        }
        false
    }

    /// Feedback of the hull meeting the ground at `speed`.
    pub(super) fn touch_down(&mut self, speed: f64) {
        if self.ship_resting || speed < 1.0 {
            return;
        }
        self.sounds.push(crate::audio::Sfx::Dug(crate::audio::mix::Surface::Stone));
        if speed > FIRM_TOUCH_M_S {
            self.camera_kick = self.camera_kick.max((speed / 40.0).min(1.0));
        }
        self.bump_ship(speed);
    }

    /// The hull met something at `speed`; a soft touch leaves nothing.
    fn bump_ship(&mut self, speed: f64) {
        if speed > 14.0 {
            self.hit_ssto((speed - 14.0) * 0.9, true, "Batida!");
        }
    }
}
