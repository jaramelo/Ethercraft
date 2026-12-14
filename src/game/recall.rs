//! Recall flare: the quick way out of a deep cave. Two still seconds, then
//! the astronaut is lifted to the terrain surface straight above.
use super::*;

pub const RECALL_CHANNEL_S: f64 = 2.0;
const RECALL_BATTERY: f64 = 20.0;
/// Below the generated surface by more than this counts as underground.
const UNDERGROUND_M: f64 = 4.0;

impl Game {
    fn surface_above(&self) -> f64 {
        let d = self.astronaut.normalize_or_zero();
        self.generator.exterior_radius(to_core(d), self.planet.radius_m)
    }

    /// Right click with the flare. Returns true when the click was consumed.
    pub fn start_recall(&mut self) -> bool {
        if self.mode != Mode::Foot {
            return false;
        }
        if self.astronaut.length() > self.surface_above() - UNDERGROUND_M {
            self.chat.print("O sinalizador só funciona debaixo da terra.".to_owned());
            return true;
        }
        if self.environment.battery < RECALL_BATTERY && !self.inventory.creative {
            self.chat.print("Bateria insuficiente para o sinalizador (precisa de 20%).".to_owned());
            self.sounds.push(crate::audio::Sfx::Cancel);
            return true;
        }
        if self.recall_in.is_none() {
            self.recall_in = Some(RECALL_CHANNEL_S);
            self.chat.print("Sinalizador aceso: fique parado 2 s…".to_owned());
            self.sounds.push(crate::audio::Sfx::Click);
        }
        true
    }

    pub(super) fn tick_recall(&mut self, dt: f64) {
        let Some(left) = self.recall_in else { return };
        let moving = self.input.forward || self.input.backward || self.input.left || self.input.right || self.input.up;
        if moving || self.mode != Mode::Foot {
            self.recall_in = None;
            self.chat.print("Sinalizador apagado (você se moveu).".to_owned());
            return;
        }
        let left = left - dt;
        if left > 0.0 {
            self.recall_in = Some(left);
            return;
        }
        self.recall_in = None;
        let up = self.astronaut.normalize_or_zero();
        self.astronaut = up * (self.surface_above() + 1.2);
        self.foot_velocity = DVec3::ZERO;
        self.vertical_speed = 0.0;
        self.seated = None;
        if !self.inventory.creative {
            self.environment.battery = (self.environment.battery - RECALL_BATTERY).max(0.0);
        }
        if self.feedback_bursts.len() < 32 {
            self.feedback_bursts.push((self.astronaut + up * 1.0, [1.0, 0.55, 0.25]));
        }
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.chat.print("De volta à superfície.".to_owned());
    }
}
