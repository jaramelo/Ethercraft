//! Personal waypoints: dropped at the astronaut's feet, shown on the compass.
use super::*;

pub const MAX_WAYPOINTS: usize = 9;

impl Game {
    /// P drops a waypoint here (oldest goes past nine); Shift+P clears this planet's.
    pub fn drop_waypoint(&mut self, clear: bool) {
        let seed = self.planet.seed;
        if clear {
            self.waypoints.retain(|(s, _)| *s != seed);
            self.chat.print("Marcadores deste planeta apagados.".to_owned());
            return;
        }
        if self.mode != Mode::Foot {
            self.chat.print("Marcadores só podem ser postos a pé.".to_owned());
            return;
        }
        let here = self.astronaut;
        // Re-marking within 4 m removes the old mark instead.
        if let Some(i) = self.waypoints.iter().position(|(s, p)| *s == seed && DVec3::from_array(*p).distance(here) < 4.0) {
            self.waypoints.remove(i);
            self.chat.print("Marcador removido.".to_owned());
            return;
        }
        self.mark_waypoint(here);
        let n = self.waypoints.iter().filter(|(s, _)| *s == seed).count();
        self.chat.print(format!("Marcador {n} gravado (P perto dele remove, Shift+P apaga todos)."));
        self.sounds.push(crate::audio::Sfx::Confirm);
    }

    /// Adds a mark on this planet; the oldest goes past nine.
    pub(super) fn mark_waypoint(&mut self, at: DVec3) {
        let seed = self.planet.seed;
        if self.waypoints.iter().filter(|(s, _)| *s == seed).count() >= MAX_WAYPOINTS {
            if let Some(i) = self.waypoints.iter().position(|(s, _)| *s == seed) {
                self.waypoints.remove(i);
            }
        }
        self.waypoints.push((seed, at.to_array()));
    }

    /// This planet's waypoints with their 1-based labels.
    pub fn planet_waypoints(&self) -> impl Iterator<Item = (usize, DVec3)> + '_ {
        let seed = self.planet.seed;
        self.waypoints.iter().filter(move |(s, _)| *s == seed).enumerate().map(|(i, (_, p))| (i + 1, DVec3::from_array(*p)))
    }
}
