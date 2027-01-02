//! Out there: what the crosshair picks, the pulse between worlds and the leap
//! between stars, the helm of the mothership, and what drifts near it: rocks,
//! a derelict, a station and pirates. Positions are planet-centred metres.
use super::*;
use crate::{
    core::seed::{mix64, unit_float},
    craft::{self, Place},
    fabrication as fab,
    universe::galaxy::GalaxyCell,
};
use std::f64::consts::TAU;

type Axes = (DVec3, DVec3, DVec3);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aim {
    Body(usize),
    Star(GalaxyCell),
}

/// A pulse or a leap under way.
#[derive(Clone, Copy, Debug)]
pub struct Drive {
    pub to: Aim,
    pub age: f64,
}
pub const CHARGE_S: f64 = 2.0;
pub const CRUISE_S: f64 = 5.0;

impl Drive {
    /// 0..1 of the way, once charged.
    pub fn way(&self) -> f64 {
        ((self.age - CHARGE_S) / CRUISE_S).clamp(0.0, 1.0)
    }
}

pub struct Bolt {
    pub at: DVec3,
    pub vel: DVec3,
    pub left: f64,
    pub ours: bool,
}

pub struct Pirate {
    pub at: DVec3,
    pub vel: DVec3,
    pub hull: f64,
    cool: f64,
    turn: f64,
}

/// A point of the sky worth naming on the glass.
pub struct Mark {
    pub at: DVec3,
    pub name: String,
    pub note: String,
    pub tint: [u8; 3],
    pub aim: Option<Aim>,
}

pub struct Rock {
    pub id: u8,
    pub at: DVec3,
    pub size: f64,
    pub seed: u64,
}

#[derive(Default)]
pub struct Space {
    pub aim: Option<Aim>,
    pub drive: Option<Drive>,
    pub bolts: Vec<Bolt>,
    pub pirates: Vec<Pirate>,
    /// Rocks broken above this planet, and how much the others took.
    pub broken: std::collections::HashMap<u8, u8>,
    pub helm: bool,
    pub shop: bool,
    /// Page of the E window to open next.
    pub open_tab: Option<&'static str>,
    pub pending_leap: Option<GalaxyCell>,
    /// The next arrival is by the SSTO, not aboard the mothership.
    pub by_ssto: bool,
    cool: f64,
    calm_s: f64,
    rumored: bool,
    /// Neighbouring stars, looked up once for each system.
    stars: Option<(GalaxyCell, Vec<(GalaxyCell, String)>)>,
}

const BOLT_M_S: f64 = 900.0;
const PIRATE_BOLT_M_S: f64 = 420.0;
/// Hits a rock takes.
const ROCK_HITS: u8 = 3;
/// How near one comes to board something, and how slow.
const BOARD_M: f64 = 140.0;
const BOARD_M_S: f64 = 45.0;
/// Below this the guns stay locked: the ground is not a target.
pub const GUN_FLOOR_M: f64 = 60_000.0;

const LOGS: [&str; 6] = [
    "Dia 41. O núcleo secundário calou. Vamos dormir nos casulos e deixar o rádio ligado para quem passar.",
    "Carga conferida três vezes. Faltam dois contêineres e um tripulante. Ninguém quer ser quem diz isso em voz alta.",
    "A Meridiano respondeu. Oito anos de atraso na resposta, mas respondeu. Mudei o rumo; o combustível não mudou.",
    "Os piratas levaram os motores e deixaram a comida. Nunca entendi se foi pena ou pressa.",
    "Plantei feijão no filtro de ar. Brotou. É a primeira notícia boa desde a partida.",
    "Se você está lendo isto, leve a carga. Ela pesa menos do que a culpa de deixá-la aqui.",
];

/// What a station trades: gives n of this for m of that.
const OFFERS: [(u16, u16, u16, u16); 10] = [
    (fab::el::FE, 30, fab::COPPER_COIL, 4),
    (fab::el::SI, 30, fab::CIRCUIT_BOARD, 2),
    (fab::el::TI, 12, fab::ALLOY_CHASSIS, 1),
    (fab::el::NI, 15, fab::ELECTRIC_MOTOR, 1),
    (fab::el::AL, 20, fab::ALUMINIUM_SHELL, 3),
    (fab::el::LI, 8, fab::LITHIUM_BATTERY, 2),
    (fab::el::PT, 4, crate::expedition_kit::CONTROLLER, 2),
    (fab::el::AU, 4, fab::SPECTRO_SENSOR, 1),
    (fab::el::IR, 3, fab::REACTION_CHAMBER, 1),
    (fab::el::CO, 10, fab::SEALED_VALVES, 3),
];

/// Closest approach of a segment to a point.
fn passes(a: DVec3, b: DVec3, p: DVec3) -> f64 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
    (a + d * t).distance(p)
}

impl Game {
    /// High enough for the sky of worlds and stars.
    pub fn in_space(&self) -> bool {
        match self.mode {
            Mode::Foot => false,
            _ => self.altitude() > GUN_FLOOR_M,
        }
    }

    fn steering_mother(&self) -> bool {
        self.mode == Mode::Mothership && self.space.helm
    }

    // ---- where things are ------------------------------------------------------

    /// Direction of another body of the system, in the frame of this planet,
    /// turned so that the star is where the daylight says.
    pub fn body_direction(&self, index: usize) -> Option<DVec3> {
        let planets = self.navigation.planets();
        let here = planets.get(self.active_planet)?;
        let there = planets.get(index).filter(|_| index != self.active_planet)?;
        let angle = |seed: u64| unit_float(mix64(seed ^ 0x504c_4143)) * TAU;
        let host = |p: &crate::universe::planet::Planet, i: usize| p.moon_of.map_or(i, usize::from);
        let place = |p: &crate::universe::planet::Planet, i: usize| {
            let host = &planets[host(p, i).min(planets.len() - 1)];
            let (sin, cos) = angle(host.seed).sin_cos();
            let (ms, mc) = angle(p.seed ^ 7).sin_cos();
            // A moon stands off its planet; how far does not matter to the eye.
            let off = if p.is_moon() { 4.0e8 } else { 0.0 };
            DVec3::new(cos * host.semi_major_axis_m + mc * off, 0.0, sin * host.semi_major_axis_m + ms * off)
        };
        let (from, to) = (place(here, self.active_planet), place(there, index));
        let sun = self.environment.sun_direction().normalize_or(DVec3::X);
        let pole = (DVec3::Y - sun * sun.y).normalize_or(DVec3::Z);
        let inward = (-from).normalize_or(DVec3::X);
        let (d, across) = ((to - from).normalize_or(DVec3::X), DVec3::new(-inward.z, 0.0, inward.x));
        Some((sun * d.dot(inward) + pole.cross(sun) * d.dot(across)).normalize_or(sun))
    }

    fn star_direction(&self, cell: GalaxyCell) -> DVec3 {
        let here = self.navigation.sector();
        DVec3::new((cell.x - here.x) as f64, (cell.y - here.y) as f64, (cell.z - here.z) as f64).normalize_or(DVec3::Y)
    }

    pub fn aim_direction(&self, aim: Aim) -> Option<DVec3> {
        match aim {
            Aim::Body(i) => self.body_direction(i),
            Aim::Star(c) => Some(self.star_direction(c)),
        }
    }

    /// Something parked near the mothership: its middle and its frame.
    fn moored(&self, offset: DVec3, turn: f64) -> Option<(DVec3, Axes)> {
        let grid = self.mothership.as_ref().filter(|_| self.altitude_of_hull() > GUN_FLOOR_M)?;
        let (e, u, n) = grid.frame;
        let (sin, cos) = turn.sin_cos();
        Some((grid.hull_center() + e * offset.x + u * offset.y + n * offset.z, (e * cos - n * sin, u, e * sin + n * cos)))
    }

    fn altitude_of_hull(&self) -> f64 {
        self.mothership.as_ref().map_or(0.0, |g| g.hull_center().length() - self.planet.radius_m)
    }

    fn sky_roll(&self, salt: u64) -> f64 {
        unit_float(mix64(self.planet.seed ^ 0x5350_4143 ^ (salt << 40)))
    }

    /// Three worlds in five have a dead ship above them; so has the first.
    pub fn derelict(&self) -> Option<(DVec3, Axes)> {
        let first = self.navigation.sector() == GalaxyCell::ORIGIN && self.active_planet == 0;
        let there = first || self.sky_roll(1) < 0.6;
        there.then(|| self.moored(DVec3::new(700.0 + self.sky_roll(2) * 400.0, 90.0, 900.0), self.sky_roll(3) * TAU)).flatten()
    }

    /// One world of each system keeps a station.
    pub fn station(&self) -> Option<(DVec3, Axes)> {
        let system = self.navigation.active_system();
        let first = self.navigation.sector() == GalaxyCell::ORIGIN;
        let host = if first { 0 } else { mix64(system.system_seed ^ 0x5354_4154) as usize % system.planets.len().max(1) };
        (host == self.active_planet).then(|| self.moored(DVec3::new(-900.0, 40.0, 700.0), 0.6)).flatten()
    }

    /// Rocks left: a field where there is a belt or a ring, a few elsewhere.
    pub fn rocks(&self) -> Vec<Rock> {
        use crate::game::space_harvest::Source;
        let Some(grid) = self.mothership.as_ref() else { return Vec::new() };
        let rich = self.sources_nearby().iter().any(|s| matches!(s, Source::Belt | Source::Ring));
        (0..if rich { 48 } else { 16_u8 })
            .filter(|i| self.space.broken.get(i).is_none_or(|hits| *hits < ROCK_HITS))
            .map(|id| {
                let seed = mix64(self.planet.seed ^ 0x524f_434b ^ (u64::from(id) << 32));
                let roll = |salt: u64| unit_float(mix64(seed ^ salt));
                let (z, a) = (roll(1) * 2.0 - 1.0, roll(2) * TAU);
                let ring = (1.0 - z * z).sqrt();
                Rock { id, at: grid.anchor + DVec3::new(ring * a.cos(), ring * a.sin(), z) * (160.0 + roll(3) * 420.0), size: 2.0 + roll(8) * 9.0, seed }
            })
            .collect()
    }

    /// Everything worth a name from the seat or the helm.
    pub fn space_marks(&self) -> Vec<Mark> {
        let helm = self.steering_mother();
        if !(self.in_space() && (self.piloting() || helm)) {
            return Vec::new();
        }
        let eye = self.position();
        let metres = |at: DVec3| {
            let m = at.distance(eye);
            if m < 1000.0 { format!("{m:.0} m") } else { format!("{:.1} km", m / 1000.0) }
        };
        let mut out = Vec::new();
        let far = |d: DVec3| eye + d * 1.0e7;
        // Behind the globe: the line of sight meets the planet.
        let hidden = |d: DVec3| eye.dot(d) < 0.0 && (eye - d * eye.dot(d)).length() < self.planet.radius_m;
        for (i, p) in self.navigation.planets().iter().enumerate() {
            let Some(d) = self.body_direction(i) else { continue };
            let note = if hidden(d) { "atrás deste mundo".into() } else { p.class().name.to_string() };
            out.push(Mark { at: far(d), name: self.navigation.body_label(i), note, tint: if p.is_moon() { [176, 190, 204] } else { [120, 220, 240] }, aim: Some(Aim::Body(i)) });
        }
        if helm {
            for (cell, name) in self.space.stars.iter().flat_map(|s| &s.1) {
                let years = crate::relativity::light_years(self.progress.last_sector, [cell.x, cell.y, cell.z]);
                out.push(Mark { at: far(self.star_direction(*cell)), name: name.clone(), note: format!("{years:.0} anos-luz"), tint: [255, 214, 140], aim: Some(Aim::Star(*cell)) });
            }
            return out;
        }
        let near = [
            (self.mothership.as_ref().map(|g| g.hull_center()), "Lázaro-09", [140, 240, 170]),
            (self.station().map(|s| s.0), "Estação", [150, 200, 255]),
            (self.derelict().map(|s| s.0), "Nave à deriva", [222, 200, 150]),
        ];
        out.extend(near.into_iter().filter_map(|(at, name, tint)| at.map(|at| Mark { at, name: name.into(), note: metres(at), tint, aim: None })));
        out.extend(self.space.pirates.iter().map(|p| Mark { at: p.at, name: "Pirata".into(), note: metres(p.at), tint: [255, 96, 80], aim: None }));
        out
    }

    // ---- travel ----------------------------------------------------------------

    /// R: to the world in the crosshair. Again while charging: gives up.
    pub fn pulse(&mut self) -> bool {
        if self.space.drive.is_some_and(|d| d.age < CHARGE_S) {
            self.space.drive = None;
            self.chat.print("Pulso cancelado.");
            return true;
        }
        let Some(to @ Aim::Body(_)) = self.space.aim.filter(|_| self.space.drive.is_none() && self.transfer.is_none()) else {
            self.chat.print("Ponha um mundo na mira para usar o pulso.");
            return false;
        };
        if self.mode == Mode::Ship {
            if !self.inventory.creative && self.ship_systems.craft.fuel < craft::PULSE {
                self.chat.print(format!("O pulso gasta {:.0}% de propelente.", craft::PULSE));
                return false;
            }
            self.spend_fuel(craft::PULSE);
        }
        self.start_drive(to);
        true
    }

    /// J at the helm: to the star in the crosshair.
    pub fn star_leap(&mut self) -> bool {
        if self.space.drive.is_some_and(|d| d.age < CHARGE_S) {
            self.space.drive = None;
            self.chat.print("Salto cancelado.");
            return true;
        }
        let Some(to @ Aim::Star(_)) = self.space.aim.filter(|_| self.steering_mother() && self.space.drive.is_none()) else {
            self.chat.print("Ponha uma estrela na mira para saltar.");
            return false;
        };
        if !self.ship_systems.powered() {
            self.chat.print("O núcleo não tem potência para o salto.");
            return false;
        }
        self.start_drive(to);
        true
    }

    fn start_drive(&mut self, to: Aim) {
        self.space.drive = Some(Drive { to, age: 0.0 });
        self.ship_velocity = DVec3::ZERO;
        self.input = Input::default();
        self.sounds.push(crate::audio::Sfx::Confirm);
    }

    /// Ends the flight: the window then loads the other world.
    fn arrive(&mut self, to: Aim) {
        match to {
            Aim::Body(i) => {
                self.space.by_ssto = self.mode == Mode::Ship;
                self.pending_travel = Some(i);
            }
            Aim::Star(cell) => self.space.pending_leap = Some(cell),
        }
    }

    /// Called once the new world is in place, parked in orbit.
    pub(crate) fn finish_arrival(&mut self, by_ssto: bool) {
        if by_ssto && self.undock() {
            // Clear of the bay, nose along the hull.
            self.ship += self.mothership.as_ref().map_or(DVec3::ZERO, |g| g.frame.0 * 60.0);
        }
    }

    pub(crate) fn spend_fuel(&mut self, percent: f64) {
        if !self.inventory.creative {
            let fuel = &mut self.ship_systems.craft.fuel;
            *fuel = (*fuel - percent).max(0.0);
        }
    }

    // ---- damage ------------------------------------------------------------------

    pub(super) fn hit_ssto(&mut self, amount: f64, engines: bool, why: &str) {
        if self.inventory.creative && !self.creative_mobs {
            return;
        }
        self.camera_kick = (self.camera_kick + 0.4).min(1.0);
        self.ship_systems.craft.hit(amount, engines);
        let hull = self.ship_systems.craft.hull;
        if hull <= 0.0 {
            self.tow();
        } else {
            self.vesper.announce("ssto_hit", crate::vesper::Mood::Warn, format!("{why} Casco da SSTO em {hull:.0}%."));
        }
    }

    /// The Lázaro-09 fetches a wreck: nobody is left out there.
    pub(super) fn tow(&mut self) {
        self.space.pirates.clear();
        self.space.bolts.clear();
        self.ship_velocity = DVec3::ZERO;
        let craft = &mut self.ship_systems.craft;
        (craft.hull, craft.engine, craft.fuel) = (craft.hull.max(15.0), craft.engine.max(30.0), craft.fuel.max(10.0));
        self.ship_systems.energy = (self.ship_systems.energy - 25.0).max(0.0);
        let Some(bay) = self.bay() else { return };
        self.transfer = None;
        self.ssto_orbiting = false;
        self.ship = bay;
        self.mode = Mode::Ship;
        self.flight_phase = FlightPhase::Vacuum;
        self.mothership_board_from_orbit();
        self.vesper.announce("ssto_tow", crate::vesper::Mood::Alert, "Puxei vocês de volta com o cabo de resgate. Gastei 25% da energia, e a SSTO precisa de reparo.");
        self.chronicle("A SSTO ficou sem casco e foi rebocada pela Lázaro-09.".into());
    }

    // ---- guns --------------------------------------------------------------------

    fn shoot_guns(&mut self) {
        if self.altitude() < GUN_FLOOR_M {
            self.space.cool = 1.5;
            self.chat.print("Canhões travados dentro da atmosfera.");
            return;
        }
        self.space.cool = 0.16;
        let (side, up, nose) = self.ship_axes();
        // The two lines of fire cross on what is in the crosshair.
        let (eye, (_, _, ahead)) = self.cabin_view();
        let range = self.rocks().iter().filter(|r| passes(eye, eye + ahead * 1_500.0, r.at) < r.size * 0.75).map(|r| r.at.distance(eye)).fold(600.0, f64::min);
        // The computer leads a pirate that is nearly in it.
        let target = self
            .space
            .pirates
            .iter()
            .map(|p| p.at + (p.vel - self.ship_velocity) * (p.at.distance(self.ship) / BOLT_M_S))
            .map(|at| ((at - eye).normalize_or(nose).dot(ahead), at))
            .filter(|t| t.0 > 0.997)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(eye + ahead * range, |t| t.1);
        for wing in [-1.0, 1.0] {
            let at = self.ship + side * wing * 3.2 - up * 0.2 + nose * 3.0;
            self.space.bolts.push(Bolt { at, vel: (target - at).normalize_or(nose) * BOLT_M_S + self.ship_velocity, left: 2.0, ours: true });
        }
        self.sounds.push(crate::audio::Sfx::Fire);
    }

    fn blast(&mut self, at: DVec3, size: f64) {
        for _ in 0..26 {
            let v = self.wild.ball() * 22.0 * size;
            self.wild.spark(at, v, 1.1, 1.0, 0.5 * size as f32, [1.0, 0.6, 0.2]);
        }
    }

    fn haul(&mut self, what: &[(u16, u32)], from: &str) {
        let mut names = Vec::new();
        for (id, n) in what {
            let n = (*n).min(self.depot.free());
            if n > 0 {
                *self.depot.items.entry(*id).or_insert(0) += n;
                names.push(format!("{n} {}", crate::items::definition(*id).map_or(String::new(), |d| d.name)));
            }
        }
        self.chat.print(if names.is_empty() { format!("{from}: depósito cheio.") } else { format!("{from}: {} no depósito.", names.join(", ")) });
    }

    fn strike_rock(&mut self, rock: &Rock) {
        use crate::game::space_harvest::Source;
        let hits = self.space.broken.entry(rock.id).or_insert(0);
        *hits += 1;
        if *hits < ROCK_HITS {
            return;
        }
        self.blast(rock.at, 1.0 + rock.size * 0.2);
        self.sounds.push(crate::audio::Sfx::Hit);
        let big = 1 + rock.size as u32 / 4;
        let sources = self.sources_nearby();
        let mut haul = if sources.contains(&Source::Belt) {
            vec![(fab::el::FE, 4 * big), (fab::el::NI, 2 * big), (fab::el::TI, big)]
        } else if sources.contains(&Source::Ring) {
            vec![(crate::tools::WATER, 2 * big), (fab::el::SI, 3 * big)]
        } else {
            vec![(fab::el::SI, 3 * big), (fab::el::FE, 2 * big)]
        };
        match mix64(rock.seed ^ 0xCAFE) % 6 {
            0 => haul.push((fab::el::PT, big)),
            1 => haul.push((fab::el::IR, big)),
            2 => haul.push((fab::el::AU, big)),
            _ => {}
        }
        self.progress.xp += 3;
        self.haul(&haul, "Asteroide");
    }

    pub fn call_pirates(&mut self, n: usize) {
        for i in 0..n {
            let way = (self.wild.ball() + self.ship_axes().2).normalize_or(DVec3::X);
            self.space.pirates.push(Pirate { at: self.ship + way * (700.0 + 90.0 * i as f64), vel: self.ship_velocity, hull: 6.0, cool: 2.0 + i as f64, turn: self.wild.roll() * TAU });
        }
        self.vesper.announce("pirates", crate::vesper::Mood::Alert, format!("{n} contato(s) hostil(is). São piratas! Atire, ou volte para a nave-mãe (H)."));
    }

    fn tick_pirates(&mut self, dt: f64) {
        if !self.in_space() || self.mode != Mode::Ship || self.transfer.is_some() {
            self.space.pirates.clear();
            return;
        }
        let home = self.mothership.as_ref().map_or(f64::MAX, |g| g.hull_center().distance(self.ship));
        let wild = !self.inventory.creative || self.creative_mobs;
        if self.space.pirates.is_empty() && wild && self.cabin.place == Place::Ssto {
            // They come for a ship out of the guard of the hull.
            self.space.calm_s += if home > 350.0 { dt } else { 0.0 };
            if self.space.calm_s > 75.0 {
                self.space.calm_s = 0.0;
                if self.wild.roll() < 0.6 {
                    self.call_pirates(1 + (self.wild.roll() * 2.9) as usize);
                }
            }
        }
        let (ship, speed) = (self.ship, self.ship_velocity);
        let up = ship.normalize_or(DVec3::Y);
        let mut shots = Vec::new();
        for p in &mut self.space.pirates {
            p.turn += dt * 0.5;
            p.cool -= dt;
            let (e, n) = surface_axes(up);
            let post = ship + (e * p.turn.cos() + n * p.turn.sin()) * 190.0 + up * (p.turn * 0.7).sin() * 60.0;
            let wish = speed + ((post - p.at) * 0.7).clamp_length_max(160.0);
            p.vel += (wish - p.vel) * (1.0 - (-1.6 * dt).exp());
            p.at += p.vel * dt;
            let far = p.at.distance(ship);
            if p.cool <= 0.0 && far < 520.0 {
                p.cool = 1.3;
                shots.push((p.at, p.vel, far));
            }
        }
        for (at, vel, far) in shots {
            let to = (ship + (speed - vel) * (far / PIRATE_BOLT_M_S) + self.wild.ball() * far * 0.05 - at).normalize_or(up);
            self.space.bolts.push(Bolt { at, vel: to * PIRATE_BOLT_M_S + vel, left: 2.0, ours: false });
        }
    }

    fn tick_bolts(&mut self, dt: f64) {
        if self.space.bolts.is_empty() {
            return;
        }
        let rocks = self.rocks();
        for mut b in std::mem::take(&mut self.space.bolts) {
            let to = b.at + b.vel * dt;
            b.left -= dt;
            let mut spent = b.left <= 0.0;
            if b.ours {
                if let Some(i) = self.space.pirates.iter().position(|p| passes(b.at - p.vel * dt, to, p.at) < 7.0) {
                    spent = true;
                    self.space.pirates[i].hull -= 1.0;
                    let at = self.space.pirates[i].at;
                    self.wild.spark(at, DVec3::ZERO, 0.3, 1.0, 1.2, [1.0, 0.8, 0.4]);
                    if self.space.pirates[i].hull <= 0.0 {
                        self.space.pirates.swap_remove(i);
                        self.blast(at, 2.0);
                        self.sounds.push(crate::audio::Sfx::Hit);
                        self.progress.xp += 15;
                        let prize = OFFERS[(self.wild.roll() * OFFERS.len() as f64) as usize % OFFERS.len()];
                        self.haul(&[(prize.2, u32::from(prize.3)), (fab::ALUMINIUM_SHELL, 1), (fab::el::H, 8)], "Carga do pirata");
                    }
                } else if let Some(rock) = rocks.iter().find(|r| passes(b.at, to, r.at) < r.size * 0.75 && self.space.broken.get(&r.id).is_none_or(|h| *h < ROCK_HITS)) {
                    spent = true;
                    self.wild.spark(b.at, DVec3::ZERO, 0.4, 1.0, 1.0, [0.9, 0.8, 0.6]);
                    self.strike_rock(rock);
                }
            } else if self.mode == Mode::Ship && passes(b.at - self.ship_velocity * dt, to, self.ship) < 5.5 {
                spent = true;
                let engines = self.wild.roll() < 0.35;
                self.hit_ssto(6.0, engines, "Fomos atingidos!");
            }
            if !spent {
                b.at = to;
                self.space.bolts.push(b);
            }
        }
    }

    // ---- boarding ------------------------------------------------------------------

    /// What is near and slow enough to step into.
    pub fn boardable(&self) -> Option<Place> {
        if !self.piloting() || self.transfer.is_some() || !self.space.pirates.is_empty() {
            return None;
        }
        [(self.derelict(), Place::Derelict), (self.station(), Place::Station)]
            .into_iter()
            .find(|(at, _)| at.is_some_and(|a| a.0.distance(self.ship) < BOARD_M) && self.ship_velocity.length() < BOARD_M_S)
            .map(|s| s.1)
    }

    pub(super) fn board(&mut self) -> bool {
        let Some(place) = self.boardable() else { return false };
        self.ship_velocity = DVec3::ZERO;
        self.enter(place);
        self.sounds.push(crate::audio::Sfx::Confirm);
        true
    }

    pub fn looted(&self, i: u8) -> bool {
        self.ship_systems.craft.derelicts.get(&self.planet.seed).is_some_and(|b| b & (1 << i) != 0)
    }

    /// Marks a crate or the log of this derelict; false when it was already.
    fn mark_derelict(&mut self, i: u8) -> bool {
        let new = !self.looted(i);
        *self.ship_systems.craft.derelicts.entry(self.planet.seed).or_insert(0) |= 1 << i;
        new
    }

    pub(super) fn open_crate(&mut self, i: u8) {
        if self.looted(i) {
            return;
        }
        if self.depot.free() < 40 {
            self.chat.print("Depósito da nave cheio: a carga fica onde está.");
            return;
        }
        self.mark_derelict(i);
        let pick = |salt: u64| &OFFERS[mix64(self.planet.seed ^ salt ^ u64::from(i) << 8) as usize % OFFERS.len()];
        let (a, b) = (pick(11), pick(12));
        self.haul(&[(a.2, u32::from(a.3)), (b.2, u32::from(b.3)), (a.0, 10)], "Contêiner");
        self.progress.xp += 10;
    }

    pub(super) fn read_log(&mut self) {
        let text = LOGS[mix64(self.planet.seed ^ 0x4c4f_4731) as usize % LOGS.len()];
        self.chat.print(format!("Diário de bordo: {text}"));
        if self.mark_derelict(7) {
            self.chronicle(format!("Diário de uma nave à deriva: {text}"));
            self.progress.xp += 15;
        }
    }

    /// Five trades, and how dear each is here.
    pub fn offers(&self) -> Vec<(u16, u16, u16, u16)> {
        let seed = mix64(self.navigation.active_system().system_seed ^ 0x5452_4144);
        (0..5)
            .map(|i| {
                let (give, n, get, m) = OFFERS[(seed as usize % OFFERS.len() + i * 3) % OFFERS.len()];
                let dear = 0.7 + unit_float(mix64(seed ^ i as u64)) * 0.6;
                (give, (f64::from(n) * dear).round().max(1.0) as u16, get, m)
            })
            .collect()
    }

    pub fn trade_offer(&mut self, i: usize) -> bool {
        let Some(&(give, n, get, m)) = self.offers().get(i) else { return false };
        if self.cabin.place != Place::Station || self.depot.free() < u32::from(m) || !self.pay_parts(&[(give, n)]) {
            return false;
        }
        *self.depot.items.entry(get).or_insert(0) += u32::from(m);
        self.sounds.push(crate::audio::Sfx::Confirm);
        true
    }

    pub(super) fn station_repair(&mut self) {
        let craft = &self.ship_systems.craft;
        if craft.hull > 99.5 && craft.engine > 99.5 && craft.fuel > 99.0 {
            self.chat.print("A SSTO já está inteira e abastecida.");
        } else if self.pay_parts(&[(fab::el::FE, 20)]) {
            let craft = &mut self.ship_systems.craft;
            (craft.hull, craft.engine, craft.fuel) = (100.0, 100.0, 100.0);
            self.sounds.push(crate::audio::Sfx::Confirm);
            self.chat.print("SSTO reparada e abastecida por 20 ferros.");
        } else {
            self.chat.print("A doca cobra 20 ferros pelo serviço completo.");
        }
    }

    pub(super) fn station_rumor(&mut self) {
        if std::mem::replace(&mut self.space.rumored, true) {
            self.chat.print("Robô: isso é tudo que ouvi por aqui.");
            return;
        }
        let planets = self.navigation.planets();
        let living = (0..planets.len()).find(|i| *i != self.active_planet && crate::universe::ecology::biosphere(planets[*i].seed));
        let unseen = (0..planets.len()).find(|i| *i != self.active_planet && planets[*i].landable() && !self.progress.ruin_planets.contains(&planets[*i].seed));
        let tip = match (living, unseen) {
            (Some(i), _) => format!("dizem que há vida em {}.", self.navigation.body_label(i)),
            (_, Some(i)) => format!("captaram um sinal de ruínas em {}.", self.navigation.body_label(i)),
            _ => "este sistema anda quieto.".into(),
        };
        self.chat.print(format!("Robô: {tip}"));
        let below = self.ship.normalize_or(DVec3::X) * self.planet.radius_m;
        if let Some((site, _, _)) = crate::universe::ruins::nearest_info(&self.generator, self.planet.radius_m, below, 6).filter(|_| self.planet.landable()) {
            self.mark_waypoint(site);
            self.landing_site = Some(site.to_array());
            self.chat.print("Robô: e marquei no seu mapa umas ruínas logo abaixo.");
        }
    }

    // ---- each step -------------------------------------------------------------------

    pub(super) fn tick_space(&mut self, dt: f64) {
        self.space.cool -= dt;
        if self.mode == Mode::Foot {
            self.space.helm = false;
            self.space.shop = false;
            self.space.drive = None;
        }
        if self.mode == Mode::Mothership {
            // The bay refuels the SSTO with the water of the ship.
            let (s, pour) = (&mut self.ship_systems, 1.5 * dt);
            if s.craft.fuel < 100.0 && s.powered() && s.water > 20.0 {
                s.craft.fuel = (s.craft.fuel + pour).min(100.0);
                s.water -= pour * 0.1;
            }
        }
        if self.space.helm && self.space.stars.as_ref().is_none_or(|s| s.0 != self.navigation.sector()) {
            let stars = self.navigation.neighbor_systems().into_iter().map(|(c, s)| (c, crate::navigation::system_name(s.system_seed))).collect();
            self.space.stars = Some((self.navigation.sector(), stars));
        }
        if self.space.drive.is_none() {
            let ahead = if self.mode == Mode::Ship { self.cabin_view().1 .2 } else { self.forward_direction() };
            let marks = if self.piloting() || self.space.helm { self.space_marks() } else { Vec::new() };
            let eye = self.position();
            self.space.aim = marks
                .iter()
                .filter_map(|m| Some((m.aim?, (m.at - eye).normalize_or_zero().dot(ahead))))
                .filter(|m| m.1 > 0.994)
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|m| m.0);
        }
        if let Some(mut drive) = self.space.drive.take() {
            drive.age += dt;
            self.ship_velocity = DVec3::ZERO;
            // The nose follows the target while the drive charges.
            if let Some(d) = self.aim_direction(drive.to) {
                let (e, u, n) = self.basis();
                let k = 1.0 - (-3.0 * dt).exp();
                let turn = (d.dot(e).atan2(d.dot(n)) - self.yaw + std::f64::consts::PI).rem_euclid(TAU) - std::f64::consts::PI;
                self.yaw += turn * k;
                self.pitch += (d.dot(u).clamp(-1.0, 1.0).asin() - self.pitch) * k;
            }
            if drive.age >= CHARGE_S + CRUISE_S {
                self.arrive(drive.to);
            } else {
                self.space.drive = Some(drive);
            }
        }
        if self.piloting() && self.input.trigger && self.space.cool <= 0.0 && self.transfer.is_none() && self.space.drive.is_none() {
            self.shoot_guns();
        }
        self.tick_pirates(dt);
        self.tick_bolts(dt);
    }

    /// A and D at the helm: the whole ship slides along its orbit.
    pub(super) fn shift_orbit(&mut self, way: f64, dt: f64) {
        let Some(grid) = self.mothership.as_mut() else { return };
        let turn = glam::DQuat::from_axis_angle(grid.frame.2, way * 0.03 * dt);
        grid.anchor = turn * grid.anchor;
        grid.frame = (turn * grid.frame.0, turn * grid.frame.1, turn * grid.frame.2);
        self.astronaut = turn * self.astronaut;
        self.ship = turn * self.ship;
    }

    /// Creative: `/espaco nave|estacao|deriva|pedra|pirata`, to see each at once.
    pub fn visit_space(&mut self, what: &str) -> String {
        if self.mode == Mode::Foot || what == "nave" {
            self.ensure_mothership_orbit();
            self.park_in_orbit();
        }
        if what == "nave" {
            return "A bordo da Lázaro-09.".into();
        }
        if self.mode == Mode::Mothership && !self.undock() || !self.in_space() {
            return "Só em órbita.".into();
        }
        self.cabin = Default::default();
        let spot = match what {
            "ssto" => return "No assento da SSTO.".into(),
            "estacao" => self.station().map(|s| s.0),
            "deriva" => self.derelict().map(|s| s.0),
            "pedra" => self.rocks().first().map(|r| r.at),
            "pirata" => {
                self.call_pirates(3);
                return "Três piratas a caminho.".into();
            }
            _ => return "Uso: /espaco nave, ssto, estacao, deriva, pedra ou pirata.".into(),
        };
        let Some(at) = spot else { return "Não há disso acima deste mundo.".into() };
        let away = (self.ship - at).normalize_or(DVec3::X);
        self.ship = at + away * 110.0;
        self.ship_velocity = DVec3::ZERO;
        let (e, u, n) = self.basis();
        (self.yaw, self.pitch) = ((-away).dot(e).atan2((-away).dot(n)), (-away).dot(u).asin());
        "Logo à frente.".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flying() -> Game {
        let mut g = super::super::tests::game();
        crate::rendering::window::dock_mothership(&mut g);
        g.ensure_mothership_orbit();
        g.park_in_orbit();
        assert!(g.undock());
        g.step(0.01);
        g
    }

    fn face(g: &mut Game, d: DVec3) {
        let (e, u, n) = g.basis();
        (g.yaw, g.pitch) = (d.dot(e).atan2(d.dot(n)), d.dot(u).clamp(-1.0, 1.0).asin());
    }

    #[test]
    fn aiming_at_a_world_and_pulsing_asks_for_that_world_and_arrives_in_the_ssto() {
        let mut g = flying();
        let i = (0..g.navigation.planets().len()).find(|i| *i != g.active_planet).unwrap();
        let d = g.body_direction(i).unwrap();
        face(&mut g, d);
        g.step(0.01);
        let Some(Aim::Body(to)) = g.space.aim else { panic!("nothing picked") };
        g.ship_systems.craft.fuel = craft::PULSE - 1.0;
        assert!(!g.pulse(), "not enough propellant");
        g.ship_systems.craft.fuel = 50.0;
        assert!(g.pulse());
        assert_eq!(g.ship_systems.craft.fuel, 50.0 - craft::PULSE);
        for _ in 0..400 {
            g.step(0.02);
        }
        assert_eq!((g.pending_travel, g.space.by_ssto), (Some(to), true));
        g.travel_planet(to).unwrap();
        assert!(g.piloting() && g.active_planet == to && g.in_space());
        assert!(g.mothership.as_ref().unwrap().hull_center().distance(g.ship) < 150.0, "the mothership came along");
        assert_eq!(g.ship_systems.craft.fuel, 50.0 - craft::PULSE);
    }

    #[test]
    fn the_helm_leaps_only_to_a_star_and_slides_the_orbit() {
        let mut g = flying();
        assert!(g.mothership_board_from_orbit());
        g.space.helm = true;
        g.step(0.01);
        let cell = g.navigation.neighbor_systems()[0].0;
        let d = g.star_direction(cell);
        face(&mut g, d);
        g.step(0.01);
        assert!(matches!(g.space.aim, Some(Aim::Star(_))), "{:?}", g.space.aim);
        let before = g.mothership.as_ref().unwrap().hull_center();
        let inside = g.mothership.as_ref().unwrap().to_local(g.astronaut);
        g.input.left = true;
        (0..50).for_each(|_| g.step(0.02));
        g.input.left = false;
        let grid = g.mothership.as_ref().unwrap();
        assert!(grid.hull_center().distance(before) > 10_000.0);
        assert!((grid.hull_center().length() - before.length()).abs() < 1.0, "same height");
        assert!(grid.to_local(g.astronaut).distance(inside) < 0.1, "the crew goes along");
        face(&mut g, d);
        g.step(0.01);
        assert!(g.star_leap());
        (0..400).for_each(|_| g.step(0.02));
        assert!(g.space.pending_leap.is_some() && g.pending_travel.is_none());
    }

    #[test]
    fn guns_break_rocks_and_pirates_and_pirates_bring_down_the_hull() {
        let mut g = flying();
        let n = g.rocks().len();
        let rock = g.rocks().remove(0);
        let d = (g.ship - rock.at).normalize();
        g.ship = rock.at + d * 60.0;
        face(&mut g, -d);
        g.input.trigger = true;
        (0..120).for_each(|_| g.step(0.02));
        g.input.trigger = false;
        assert!(g.rocks().len() < n && g.depot.total() > 0, "a rock broke and its ore was stored");
        g.call_pirates(1);
        g.space.pirates[0].hull = 1.0;
        let at = g.space.pirates[0].at;
        g.space.bolts.push(Bolt { at: at - DVec3::X * 5.0, vel: DVec3::X * 900.0, left: 1.0, ours: true });
        g.step(0.02);
        assert!(g.space.pirates.is_empty());
        g.call_pirates(3);
        g.ship_systems.craft.hull = 30.0;
        let mut towed = false;
        for _ in 0..3000 {
            g.step(0.02);
            towed |= g.mode == Mode::Mothership;
        }
        assert!(towed, "without an answer the hull gives in and the mothership fetches it");
        assert!(g.ship_systems.craft.hull >= 15.0 && g.space.pirates.is_empty());
    }

    #[test]
    fn a_derelict_is_emptied_once_and_the_station_trades() {
        let mut g = flying();
        g.visit_space("deriva");
        assert_eq!(g.boardable(), Some(Place::Derelict));
        assert!(g.interact() && g.cabin.place == Place::Derelict);
        g.open_crate(0);
        let held = g.depot.total();
        assert!(held > 0);
        g.open_crate(0);
        assert_eq!(g.depot.total(), held, "only once");
        g.visit_space("estacao");
        assert!(g.interact() && g.cabin.place == Place::Station);
        let (give, n, get, m) = g.offers()[0];
        assert!(!g.trade_offer(0) || g.stored(give) > 0);
        g.depot.items.insert(give, u32::from(n));
        let had = g.stored(get);
        assert!(g.trade_offer(0));
        assert_eq!((g.stored(give), g.stored(get)), (0, had + u32::from(m)));
    }
}
