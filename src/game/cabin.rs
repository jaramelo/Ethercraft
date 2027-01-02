//! Inside the SSTO: its attitude, leaving the seat and walking aboard, and
//! the machines one uses up close, here and on the deck of the Lázaro-09.
use super::*;
use crate::craft::{Place, Use, PROPELLANT};

/// Floor of the cabin below the middle of the ship, metres.
const FLOOR: f64 = -0.35;
const EYE: f64 = 1.62;
/// The pilot's eye when seated: to the side, up and ahead.
const SEAT_EYE: DVec3 = DVec3::new(0.0, 0.98, 2.55);

#[derive(Clone, Debug)]
pub struct Cabin {
    pub standing: bool,
    pub place: Place,
    pub at: [f64; 2],
    pub roll: f64,
    /// Yaw, pitch and roll of the ship, kept when nobody steers it.
    pub heading: [f64; 3],
}

impl Default for Cabin {
    fn default() -> Self {
        Self { standing: false, place: Place::Ssto, at: Place::Ssto.door(), roll: 0.0, heading: [0.0; 3] }
    }
}

type Axes = (DVec3, DVec3, DVec3);

/// Turns a frame (side, up, ahead) by a yaw, a pitch and a roll.
fn turned((side, up, ahead): Axes, [yaw, pitch, roll]: [f64; 3]) -> Axes {
    let flat = side * yaw.sin() + ahead * yaw.cos();
    let across = side * yaw.cos() - ahead * yaw.sin();
    let fwd = flat * pitch.cos() + up * pitch.sin();
    let top = up * pitch.cos() - flat * pitch.sin();
    (across * roll.cos() + top * roll.sin(), top * roll.cos() - across * roll.sin(), fwd)
}

/// Machines of the deck: place, name and what F does there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Machine {
    Helm,
    Core,
    Water,
    Bench,
    Sensors,
    Bay,
}
pub const MACHINES: [(f64, f64, Machine); 6] = [
    (0.0, 22.6, Machine::Helm),
    (0.0, -27.0, Machine::Core),
    (13.4, 11.0, Machine::Water),
    (13.6, -16.0, Machine::Bench),
    (5.8, 20.3, Machine::Sensors),
    (16.0, 3.0, Machine::Bay),
];

impl Game {
    pub fn piloting(&self) -> bool {
        self.mode == Mode::Ship && !self.cabin.standing
    }

    /// 0 resting on the ground, 1 once clear of it.
    fn free_of_ground(&self) -> f64 {
        if self.mode == Mode::Ship { ((self.altitude() - 4.0) / 30.0).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// The SSTO as it lies in space: side, up and nose. On the ground it is level.
    pub fn ship_axes(&self) -> Axes {
        let up = self.ship.normalize_or(DVec3::Y);
        let (east, north) = surface_axes(up);
        let level = self.free_of_ground();
        let [yaw, pitch, roll] = self.cabin.heading;
        turned((east, up, north), [yaw, pitch * level, roll * level])
    }

    /// Frame of the room one is in, and its middle at floor height.
    pub fn room_frame(&self) -> (DVec3, Axes) {
        let out = |p: Option<(DVec3, Axes)>| p.unwrap_or((self.ship, self.ship_axes()));
        match self.cabin.place {
            Place::Ssto => {
                let axes = self.ship_axes();
                (self.ship + axes.1 * FLOOR, axes)
            }
            Place::Derelict => out(self.derelict()),
            Place::Station => out(self.station()),
        }
    }

    /// Eye and view (side, up, ahead) of whoever is aboard the SSTO.
    pub fn cabin_view(&self) -> (DVec3, Axes) {
        if self.cabin.standing {
            let (floor, axes) = self.room_frame();
            let [x, z] = self.cabin.at;
            let bob = (self.walk_phase * 2.0).sin() * 0.015 * (self.foot_velocity.length() / 3.0).min(1.0);
            (floor + axes.0 * x + axes.1 * (EYE + bob) + axes.2 * z, turned(axes, [self.yaw, self.pitch, 0.0]))
        } else {
            let axes = self.ship_axes();
            let up = self.ship.normalize_or(DVec3::Y);
            let (east, north) = surface_axes(up);
            let eye = self.ship + axes.0 * SEAT_EYE.x + axes.1 * SEAT_EYE.y + axes.2 * SEAT_EYE.z;
            (eye, turned((east, up, north), [self.yaw, self.pitch, self.cabin.roll * self.free_of_ground()]))
        }
    }

    /// C: leaves the seat, or takes it from anywhere in the cabin.
    pub fn toggle_seat(&mut self) -> bool {
        if self.mode != Mode::Ship || self.cabin.place != Place::Ssto || self.space.drive.is_some() {
            return false;
        }
        if self.cabin.standing {
            self.sit();
        } else {
            self.enter(Place::Ssto);
        }
        self.sounds.push(crate::audio::Sfx::Click);
        true
    }

    fn sit(&mut self) {
        self.cabin.standing = false;
        self.cabin.place = Place::Ssto;
        [self.yaw, self.pitch, self.cabin.roll] = self.cabin.heading;
        self.foot_velocity = DVec3::ZERO;
        self.input = Input::default();
    }

    pub(super) fn enter(&mut self, place: Place) {
        if !self.cabin.standing {
            self.cabin.heading = [self.yaw, self.pitch, self.cabin.roll];
        }
        self.cabin.standing = true;
        self.cabin.place = place;
        self.cabin.at = place.door();
        // Facing the room, or the stern when one gets up.
        self.yaw = if place == Place::Ssto { std::f64::consts::PI } else { 0.0 };
        self.pitch = 0.0;
        self.foot_velocity = DVec3::ZERO;
        self.first_person = true;
        self.input = Input::default();
    }

    /// Steps of whoever is standing; the ship flies itself meanwhile.
    pub(super) fn tick_cabin(&mut self, dt: f64) {
        if self.mode != Mode::Ship {
            self.cabin.standing = false;
            self.cabin.place = Place::Ssto;
            self.cabin.roll = 0.0;
            return;
        }
        if !self.cabin.standing {
            self.cabin.heading = [self.yaw, self.pitch, self.cabin.roll];
            return;
        }
        let ahead = f64::from(self.input.forward as i8 - self.input.backward as i8);
        let side = f64::from(self.input.left as i8 - self.input.right as i8);
        let (sin, cos) = self.yaw.sin_cos();
        let wish = DVec3::new(sin * ahead + cos * side, 0.0, cos * ahead - sin * side).normalize_or_zero() * if self.input.sprint { 4.6 } else { 3.2 };
        self.foot_velocity += (wish - self.foot_velocity) * (1.0 - (-12.0 * dt).exp());
        self.walk_phase += self.foot_velocity.length() * dt * 1.6;
        self.cabin.at = self.cabin.place.room().walk(self.cabin.at, [self.foot_velocity.x * dt, self.foot_velocity.z * dt]);
    }

    fn spot(&self) -> Option<Use> {
        (self.mode == Mode::Ship && self.cabin.standing).then(|| self.cabin.place.room().near(self.cabin.at)).flatten()
    }

    fn landed(&self) -> bool {
        self.transfer.is_none() && self.ship_velocity.length() < 3.0 && self.altitude() < 5.0
    }

    /// F while standing aboard. `None`: nothing here, F keeps its old meaning.
    pub(super) fn use_spot(&mut self) -> bool {
        let Some(spot) = self.spot() else { return false };
        let click = crate::audio::Sfx::Click;
        match spot {
            Use::Seat => self.sit(),
            Use::Hold => {
                self.space.open_tab = Some("depot");
                self.inventory_open = true;
                self.input = Input::default();
            }
            Use::Bunk => {
                if self.stamina > 99.0 && self.health > 99.0 {
                    self.chat.print("Você já está descansado.");
                } else if self.hunger < 12.0 {
                    self.chat.print("Com essa fome não dá para dormir.");
                } else {
                    self.hunger -= 10.0;
                    self.stamina = 100.0;
                    self.health = (self.health + 25.0).min(100.0);
                    self.chat.print("Um cochilo no beliche: fôlego recuperado, 25 de vida.");
                }
            }
            Use::Systems => self.service_ssto(),
            Use::Hatch => {
                if self.landed() {
                    return self.step_out(None);
                }
                self.chat.print("A escotilha só abre com a nave pousada.");
            }
            Use::Airlock => {
                self.enter(Place::Ssto);
                self.cabin.at = [0.0, -3.2];
                self.yaw = 0.0;
            }
            Use::Crate(i) => self.open_crate(i),
            Use::Log => self.read_log(),
            Use::Counter => {
                self.space.shop = true;
                self.input = Input::default();
            }
            Use::Yard => self.station_repair(),
            Use::Rumor => self.station_rumor(),
        }
        self.sounds.push(click);
        true
    }

    /// Mends what is worst, then makes propellant, from the depot and the pack.
    pub fn service_ssto(&mut self) {
        let name = |id: u16| crate::items::definition(id).map_or(String::new(), |d| d.name);
        if let Some((part, engine)) = self.ship_systems.craft.repair() {
            if self.pay_parts(&[(part, 1)]) {
                let craft = &mut self.ship_systems.craft;
                let (what, v) = if engine { ("Motores", &mut craft.engine) } else { ("Casco", &mut craft.hull) };
                *v = (*v + 35.0).min(100.0);
                let text = format!("{what} em {:.0}% com 1 {}.", *v, name(part));
                self.chat.print(text);
                self.sounds.push(crate::audio::Sfx::Confirm);
                return;
            }
            self.chat.print(format!("Para reparar: 1 {}.", name(part)));
        }
        if self.ship_systems.craft.fuel > 99.0 {
            self.chat.print("Tanque cheio.");
        } else if self.pay_parts(&PROPELLANT) {
            self.ship_systems.craft.fuel = (self.ship_systems.craft.fuel + 10.0).min(100.0);
            self.chat.print(format!("Propelente em {:.0}%.", self.ship_systems.craft.fuel));
        } else {
            self.chat.print(format!("Para 10% de propelente: 2 {} e 1 {}.", name(PROPELLANT[0].0), name(PROPELLANT[1].0)));
        }
    }

    // ---- the deck of the mothership ------------------------------------------

    pub fn machine(&self) -> Option<Machine> {
        let grid = self.mothership.as_ref().filter(|_| self.mode == Mode::Mothership && self.transfer.is_none())?;
        let p = grid.to_local(self.astronaut);
        let far = |m: &&(f64, f64, Machine)| (m.0 - p.x).hypot(m.1 - p.z);
        MACHINES.iter().filter(|m| far(m) < 1.8).min_by(|a, b| far(a).total_cmp(&far(b))).map(|m| m.2)
    }

    pub(super) fn use_machine(&mut self) -> bool {
        // At the helm F lets go of it, wherever one looks.
        let Some(machine) = self.machine() else { return std::mem::take(&mut self.space.helm) };
        match machine {
            Machine::Helm => {
                self.space.helm = !self.space.helm;
                self.foot_velocity = DVec3::ZERO;
            }
            Machine::Core => {
                let s = &mut self.ship_systems;
                let text = if s.alignment > 0.995 {
                    "Núcleo alinhado.".into()
                } else if s.energy < 10.0 {
                    "Sem energia para realinhar: espere o núcleo carregar.".into()
                } else {
                    s.energy -= 10.0;
                    s.alignment = (s.alignment + 0.25).min(1.0);
                    format!("Núcleo realinhado: {:.0}%.", s.alignment * 100.0)
                };
                self.chat.print(text);
            }
            Machine::Water => {
                let text = if self.ship_systems.water > 99.0 {
                    "Reservatório cheio.".into()
                } else if self.pay_parts(&[(crate::tools::WATER, 1)]) {
                    self.ship_systems.water = (self.ship_systems.water + 25.0).min(100.0);
                    format!("Água do núcleo: {:.0}%.", self.ship_systems.water)
                } else {
                    "Traga água (mochila ou depósito) para encher o reservatório.".into()
                };
                self.chat.print(text);
            }
            Machine::Bench => {
                self.space.open_tab = Some("craft");
                self.inventory_open = true;
                self.input = Input::default();
            }
            Machine::Sensors => {
                self.input = Input::default();
                if !self.navigation.panel_open() {
                    self.navigation.toggle_panel();
                }
            }
            Machine::Bay => return self.undock(),
        }
        self.sounds.push(crate::audio::Sfx::Click);
        true
    }

    /// Where the SSTO rests, outside the starboard wall.
    pub fn bay(&self) -> Option<DVec3> {
        self.mothership.as_ref().map(|g| g.to_world(DVec3::new(g.half_sizes[0] as f64 + 7.0, 0.5, 3.0)))
    }

    /// From the deck to the seat of the SSTO, still in the bay.
    pub fn undock(&mut self) -> bool {
        let Some(bay) = self.bay().filter(|_| self.mode == Mode::Mothership && self.transfer.is_none() && self.altitude() > 120.0) else { return false };
        self.space.helm = false;
        self.ship = bay;
        self.ship_velocity = DVec3::ZERO;
        self.mode = Mode::Ship;
        self.flight_phase = FlightPhase::Vacuum;
        self.cabin = Cabin::default();
        (self.yaw, self.pitch) = (0.0, 0.0);
        self.first_person = true;
        self.orbit_view = false;
        self.input = Input::default();
        self.sounds.push(crate::audio::Sfx::Confirm);
        true
    }

    /// What F would do aboard, for the line under the reticle.
    pub fn cabin_prompt(&self) -> Option<String> {
        if self.space.drive.is_some() || self.space.shop {
            return None;
        }
        if self.mode == Mode::Mothership {
            if self.space.helm {
                return Some("Leme da Lázaro-09\nR: pulso até o mundo na mira\nJ: salto até a estrela na mira\nA: girar a órbita (e D)\nF: soltar o leme".into());
            }
            let s = &self.ship_systems;
            return self.machine().map(|m| match m {
                Machine::Helm => "F: assumir o leme".into(),
                Machine::Core => format!("Núcleo de ponto zero · alinhamento {:.0}%\nF: realinhar (10% de energia)", s.alignment * 100.0),
                Machine::Water => format!("Reciclagem de água · {:.0}%\nF: abastecer com água", s.water),
                Machine::Bench => "F: usar a oficina".into(),
                Machine::Sensors => "F: abrir os sensores".into(),
                Machine::Bay => format!("Hangar · SSTO com {:.0}% de propelente, casco {:.0}%\nF: embarcar e pilotar", s.craft.fuel, s.craft.hull),
            });
        }
        if self.piloting() {
            return self.boardable().map(|p| format!("F: abordar · {}", p.name()));
        }
        self.spot().map(|spot| {
            let craft = &self.ship_systems.craft;
            match spot {
                Use::Seat => "F: pilotar".into(),
                Use::Hold => "F: abrir o porão (depósito)".into(),
                Use::Bunk => "F: descansar no beliche".into(),
                Use::Systems => format!("Casco {:.0}% · motores {:.0}% · propelente {:.0}%\nF: reparar e abastecer", craft.hull, craft.engine, craft.fuel),
                Use::Hatch => if self.landed() { "F: sair" } else { "Escotilha trancada em voo" }.into(),
                Use::Airlock => "F: voltar à SSTO".into(),
                Use::Crate(i) if self.looted(i) => "Contêiner vazio".into(),
                Use::Crate(_) => "F: recolher a carga".into(),
                Use::Log => "F: ler o diário de bordo".into(),
                Use::Counter => "F: trocar com a atendente".into(),
                Use::Yard => "F: doca de reparo".into(),
                Use::Rumor => "F: pedir uma pista ao robô".into(),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aboard() -> Game {
        let mut g = super::super::tests::game();
        crate::rendering::window::dock_mothership(&mut g);
        g.ensure_mothership_orbit();
        g.park_in_orbit();
        g
    }

    #[test]
    fn a_frame_stays_square_however_it_turns() {
        for turn in [[0.3, -0.7, 1.2], [3.0, 1.5, -2.0], [0.0, 0.0, 0.0]] {
            let (a, b, c) = turned((DVec3::X, DVec3::Y, DVec3::Z), turn);
            for (p, q) in [(a, b), (b, c), (a, c)] {
                assert!(p.dot(q).abs() < 1e-12 && (p.length() - 1.0).abs() < 1e-12);
            }
            assert!(a.cross(b).dot(c) > 0.99, "not mirrored");
        }
    }

    #[test]
    fn one_leaves_the_bay_gets_up_walks_to_the_console_and_sits_again() {
        let mut g = aboard();
        let (x, z, _) = MACHINES[5];
        let grid = g.mothership.as_ref().unwrap();
        g.astronaut = grid.to_world(DVec3::new(x, grid.to_local(g.astronaut).y, z));
        assert!(g.interact() && g.piloting(), "F at the bay boards the SSTO");
        g.yaw = 0.8;
        assert!(g.toggle_seat() && !g.piloting());
        let (ahead, held) = (g.ship_axes().2, g.ship);
        g.input.forward = true;
        for _ in 0..200 {
            g.step(0.02);
        }
        assert!(g.cabin.at[1] < 0.0, "walked aft: {:?}", g.cabin.at);
        assert!(g.ship.distance(held) < 1.0, "the ship holds its place");
        assert!(g.ship_axes().2.dot(ahead) > 0.999, "looking round does not steer");
        g.input = Input::default();
        assert!(g.toggle_seat() && g.piloting() && (g.yaw - 0.8).abs() < 1e-9);
    }

    #[test]
    fn repairs_and_propellant_are_paid_from_the_stores() {
        let mut g = aboard();
        g.ship_systems.craft.hit(60.0, false);
        g.ship_systems.craft.fuel = 50.0;
        g.service_ssto();
        assert_eq!(g.ship_systems.craft.hull, 40.0, "nothing to pay with");
        g.depot.items.extend([(crate::fabrication::ALUMINIUM_SHELL, 2), (PROPELLANT[0].0, 2), (PROPELLANT[1].0, 1)]);
        (0..3).for_each(|_| g.service_ssto());
        let c = &g.ship_systems.craft;
        assert_eq!((c.hull, c.fuel), (100.0, 60.0));
        assert_eq!(g.depot.total(), 0);
    }
}
