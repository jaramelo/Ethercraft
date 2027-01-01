//! Giants of the sea, as the player meets them: heard first, then read in how
//! they move, then known by name. What they think: `simulation::leviathan`.
use super::*;
use crate::audio::{synth::Gen, Sfx};
use crate::progression::Giant;
use crate::simulation::leviathan::{self, Sign, Stage, Temper};

/// Their voice carries this far in water.
const HEARD_M: f64 = 110.0;
/// Close enough to learn from.
const WATCH_M: f64 = 34.0;
/// Seconds of watching until the habits are known.
const HABITS_S: f32 = 12.0;

#[derive(Default)]
pub struct Deep {
    /// What the one that minds the player is doing.
    pub threat: Option<Stage>,
    /// Length and name of the giant in view, once known.
    pub seen: Option<String>,
}

/// How far along the view an animal is touched. A giant is long: a ball in its
/// middle let blows on the head and the tail go through.
pub(super) fn touch(a: &crate::simulation::biosphere::Animal, eye: DVec3, forward: DVec3, reach: f64) -> Option<f64> {
    if !is_giant(a) {
        let girth = (a.spawn.species.size_m * 0.3).max(0.85);
        return ray_hit(eye, forward, a.position + a.position.normalize() * (girth - 0.25), girth, reach);
    }
    let ahead = crate::net::party::heading(a.position, a.heading).0;
    let length = a.spawn.species.size_m;
    (-3..=3)
        .filter_map(|k| {
            let along = f64::from(k) / 3.0;
            // Thickest in the middle.
            let girth = (length * 0.13 * (1.0 - along * along * 0.5)).max(0.6);
            ray_hit(eye, forward, a.position + ahead * (along * length * 0.42), girth, reach)
        })
        .min_by(f64::total_cmp)
}

/// Where a blow along the view lands on a giant.
pub(super) fn spot(a: &crate::simulation::biosphere::Animal, eye: DVec3, forward: DVec3, reach: f64) -> leviathan::Spot {
    let (ahead, up) = crate::net::party::heading(a.position, a.heading);
    let at = eye + forward * touch(a, eye, forward, reach).unwrap_or(0.0);
    leviathan::Spot::struck(at - a.position, ahead, up, a.spawn.species.size_m)
}

pub(super) fn is_giant(a: &crate::simulation::biosphere::Animal) -> bool {
    a.active && !a.motion.dead() && a.spawn.water.is_some() && a.spawn.species.size_m >= leviathan::GIANT_M
}

pub(super) fn temper(a: &crate::simulation::biosphere::Animal) -> Temper {
    Temper::of(a.spawn.id, a.spawn.species.diet == crate::universe::species::Diet::Herbivore)
}

impl Game {
    /// `/tp fundo`: under the surface of the nearest water deep enough for
    /// giants (creative and playtests, like the other `/tp`).
    pub fn visit_deep(&mut self) -> String {
        let radius = self.planet.radius_m;
        let up = self.astronaut.normalize();
        let (east, north) = crate::universe::v10::frame(up);
        let found = (1..6000).find_map(|i| {
            let (r, turn) = (f64::from(i).powi(2) * 0.05 + f64::from(i) * 20.0, f64::from(i) * 2.399_963);
            let there = (up * radius + (east * turn.cos() + north * turn.sin()) * r.min(radius * 2.0)).normalize();
            let column = self.generator.column(to_core(there), radius);
            column.liquid().filter(|(id, level)| *id == 270 && level - column.ground() >= leviathan::ELDER_DEPTH_M).map(|l| there * (l.1 - 3.0))
        });
        let Some(at) = found else { return "Nenhuma água funda por perto neste mundo.".into() };
        self.astronaut = at;
        self.foot_velocity = DVec3::ZERO;
        "Teleportado para água funda. Olhe em volta e ouça.".into()
    }

    pub(super) fn tick_deep(&mut self, dt: f64) {
        self.deep = Deep::default();
        // The longer the body, the lower the voice.
        for (species, at, sign) in std::mem::take(&mut self.biosphere.signs) {
            let size = self.biosphere.animals.iter().find(|a| a.spawn.species.id == species).map_or(6.0, |a| a.spawn.species.size_m);
            let (factor, volume) = match sign {
                Sign::Voice => (1.0, 0.5),
                Sign::Look => (1.25, 0.6),
                Sign::Warning => (0.7, 1.0),
                Sign::Rush => (1.6, 1.0),
                Sign::Retreat => (1.1, 0.4),
            };
            // Out of the water only what comes through the surface.
            let volume = if self.swimming { volume } else { volume * 0.25 };
            let (distance, bearing) = self.bearing_to(at);
            if let Some((v, pan, behind)) = crate::audio::spatialize(volume, distance, bearing, HEARD_M) {
                self.sounds.push(Sfx::Tone(Gen::Drone((4200.0 / size * factor) as u16), v, pan, behind));
            }
            if matches!(sign, Sign::Warning | Sign::Rush) && self.feedback_bursts.len() < 30 {
                self.feedback_bursts.push((at, [0.75, 0.9, 1.0]));
            }
        }
        if self.mode != Mode::Foot {
            return;
        }
        let eye = self.eye_position();
        let ahead = self.forward_direction();
        if self.swimming {
            self.deep.threat = self
                .biosphere
                .animals
                .iter()
                .filter(|a| is_giant(a) && a.position.distance(eye) < leviathan::SENSE_M)
                .map(|a| a.motion.mind.stage)
                .max_by_key(|s| match s {
                    Stage::Charge => 5,
                    Stage::Warn => 4,
                    Stage::Circle => 3,
                    Stage::Notice => 2,
                    _ => 0,
                })
                .filter(|s| matches!(s, Stage::Charge | Stage::Warn | Stage::Circle | Stage::Notice));
        }
        // Whoever looks learns: the silhouette, then the habits.
        let Some(a) = self.biosphere.animals.iter().find(|a| {
            let to = a.position - eye;
            is_giant(a) && to.length() < WATCH_M && to.normalize_or_zero().dot(ahead) > 0.85
        }) else {
            return;
        };
        let (species, manner) = (&a.spawn.species, temper(a).label());
        let eats = if species.diet == crate::universe::species::Diet::Herbivore { "filtra plâncton" } else { "caça peixes" };
        let (id, name, size) = (species.id, species.name.clone(), species.size_m);
        let planet = self.planet.seed;
        let at = self.progress.giants.iter().position(|g| g.species == id && g.planet == planet).unwrap_or_else(|| {
            self.progress.giants.push(Giant { species: id, planet, length_dm: (size * 10.0) as u16, ..Default::default() });
            self.progress.xp += 10;
            self.chat.print(format!("Silhueta de gigante registrada: uns {size:.0} m. Observe para conhecer os hábitos (+10 XP)."));
            self.progress.giants.len() - 1
        });
        let g = &mut self.progress.giants[at];
        g.watched += dt as f32;
        if g.manner.is_some() && g.eats.is_empty() {
            // Studied before its diet was written down.
            g.eats = eats.into();
        }
        if g.manner.is_none() && g.watched >= HABITS_S {
            g.manner = Some(manner.into());
            g.eats = eats.into();
            g.name.clone_from(&name);
            self.progress.xp += 25;
            self.sounds.push(Sfx::Confirm);
            self.chronicle(format!("Um gigante do mar estudado vivo: {name}."));
            self.chat.print(format!("Gigante estudado sem ferir: {name}, {manner} (+25 XP)."));
        }
        let g = &self.progress.giants[at];
        self.deep.seen = Some(match &g.manner {
            Some(m) => format!("{} · {size:.1} m\n{m} · {eats}\nponto fraco: {}", g.name, leviathan::Spot::weak(id).label()),
            None => format!("Gigante desconhecido · uns {size:.0} m\nobservando {:.0}%", 100.0 * g.watched / HABITS_S),
        });
    }

    /// What the suit says of the water around, for the warning strip.
    pub(super) fn deep_warning(&self) -> Option<(&'static str, bool)> {
        Some(match self.deep.threat? {
            Stage::Charge => ("ATAQUE: ESQUIVE OU REVIDE", true),
            Stage::Warn => ("ELE AVISA: AFASTE-SE OU FIQUE PARADO", true),
            Stage::Circle => ("ESTÁ CERCANDO VOCÊ", true),
            _ => ("ALGO GRANDE NA ÁGUA", false),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulation::biosphere::{Animal, Spawn};
    use leviathan::Spot;

    #[test]
    fn a_giant_is_softer_where_its_kind_is() {
        let mut g = Game::new(crate::universe::planet::Planet::generate(72, 0), 72);
        let biome = crate::universe::biome::Biome::from_surface_id(161).unwrap();
        let species = (0..90).map(|k| crate::universe::species::leviathan(k, biome, 0)).find(|s| Spot::weak(s.id) == Spot::Flank && s.size_m > 6.0).unwrap();
        let length = species.size_m;
        let up = g.astronaut.normalize();
        let at = g.astronaut;
        let (ahead, _) = crate::net::party::heading(at, 0.0);
        let side = up.cross(ahead);
        g.biosphere.animals = vec![Animal { position: at, heading: 0.0, active: true, motion: Default::default(), spawn: Spawn { id: 7, home: at, species, phase: 0.0, water: Some((at.length() - 50.0, at.length() + 50.0)) } }];
        // One blow from `from` metres off the middle, looking back at the body.
        let mut blow = |along: f64| {
            g.animal_hits.clear();
            g.attack_cooldown = 0.0;
            g.grounded = true;
            let target = at + ahead * along;
            let eye = target + side * 3.0;
            g.astronaut += eye - g.eye_position();
            let (east, _, north) = g.basis();
            let look = target - g.eye_position();
            g.yaw = look.dot(east).atan2(look.dot(north));
            g.pitch = 0.0;
            assert!(g.try_break_non_block(10.0), "nothing touched at {along}");
            g.animal_hits.get(&7).copied().unwrap_or(0)
        };
        let (flank, head, tail) = (blow(0.0), blow(length * 0.42), blow(-length * 0.42));
        assert!(head > 0 && flank == head * 4 && tail == head * 2, "{flank} {head} {tail}");
    }
}
