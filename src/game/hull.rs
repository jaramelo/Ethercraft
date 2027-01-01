//! What hard landings leave on the small ship, and who mends it.
//!
//! Hits add up in `Progress::ship_strain`. A failing ship loses its boost and
//! part of its forward push, never its lift: it can always take off and go home.
use super::*;
use crate::tools::IRON_INGOT;
use crate::vesper::Mood;

/// A hit up to this speed leaves nothing. The flight panel warns well before.
const HARMLESS_M_S: f64 = 16.0;
/// One hit never does more than this.
const WORST_HIT: f64 = 0.35;
const WORN: f64 = 0.35;
const FAILING: f64 = 0.7;
/// Ingots that mend a wreck.
const INGOTS: f64 = 8.0;
/// Within reach of the mothership's workshop, and of a body on foot.
const WORKSHOP_M: f64 = 150.0;
const REACH_M: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Condition {
    Sound,
    Worn,
    Failing,
}

impl Condition {
    pub fn of(strain: f64) -> Self {
        if strain >= FAILING { Self::Failing } else if strain >= WORN { Self::Worn } else { Self::Sound }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sound => "em ordem",
            Self::Worn => "pede manutenção",
            Self::Failing => "em falha: sem turbo e com menos empuxo",
        }
    }
}

impl Game {
    pub fn ship_condition(&self) -> Condition {
        Condition::of(self.progress.ship_strain)
    }

    /// Part of the forward push that is left, and whether the boost answers.
    pub(super) fn ship_push(&self) -> (f64, bool) {
        if self.ship_condition() == Condition::Failing { (0.6, false) } else { (1.0, true) }
    }

    /// The hull met something at `speed`.
    pub(super) fn strain_ship(&mut self, speed: f64) {
        if self.inventory.creative || speed <= HARMLESS_M_S {
            return;
        }
        let before = self.ship_condition();
        let hit = ((speed - HARMLESS_M_S) / 80.0).min(WORST_HIT);
        self.progress.ship_strain = (self.progress.ship_strain + hit).min(1.0);
        let now = self.ship_condition();
        if now > before {
            let (mood, text) = match now {
                Condition::Failing => (Mood::Alert, "A SSTO está em falha: sem turbo e com menos empuxo. Ela ainda sobe. Conserte com aço no Dossiê, ou volte à nave-mãe."),
                _ => (Mood::Warn, "Essa batida a {v} m/s cansou o casco da SSTO. A nave-mãe conserta de graça; em solo, use aço no Dossiê."),
            };
            self.vesper.announce("ship_condition", mood, text.replace("{v}", &format!("{speed:.0}")));
        }
    }

    /// Ingots a repair in the field takes now.
    pub fn repair_cost(&self) -> u32 {
        (self.progress.ship_strain * INGOTS).ceil() as u32
    }

    /// Mends the ship on the ground with what the pilot carries.
    pub fn repair_ship(&mut self) -> Result<u32, String> {
        let cost = self.repair_cost();
        if cost == 0 {
            return Err("A SSTO está em ordem.".into());
        }
        let near = self.mode == Mode::Foot && self.ship.distance(self.astronaut) < REACH_M || self.mode == Mode::Ship;
        if !near || self.ship_state() != super::flight::ShipState::Parked {
            return Err("Para consertar, a SSTO precisa estar pousada e ao seu lado.".into());
        }
        let have: u32 = self.inventory.slots.iter().filter(|s| s.id == IRON_INGOT).map(|s| u32::from(s.count)).sum();
        if have < cost {
            return Err(format!("O conserto pede {cost} lingotes de aço; você tem {have}."));
        }
        let mut left = cost;
        for s in self.inventory.slots.iter_mut().filter(|s| s.id == IRON_INGOT && s.count > 0) {
            let n = left.min(u32::from(s.count));
            s.count -= n as u16;
            left -= n;
            if s.count == 0 {
                *s = Default::default();
            }
        }
        self.progress.ship_strain = 0.0;
        self.sounds.push(crate::audio::Sfx::Dug(crate::audio::mix::Surface::Metal));
        Ok(cost)
    }

    /// Docked, the workshop of the mothership does it.
    pub(super) fn tick_workshop(&mut self) {
        let docked = self.mode == Mode::Mothership
            && self.mothership.as_ref().is_some_and(|g| g.hull_center().distance(self.ship) < WORKSHOP_M);
        if !docked || self.progress.ship_strain <= 0.0 {
            return;
        }
        let was = self.ship_condition();
        self.progress.ship_strain = 0.0;
        if was != Condition::Sound {
            self.say_calmly("ship_mended", Mood::Info, "A oficina da Lázaro-09 já deixou a SSTO como nova.".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Game {
        let mut g = Game::new(crate::universe::planet::Planet::generate(72, 0), 17);
        g.inventory.creative = false;
        g
    }

    #[test]
    fn only_hard_hits_count_and_a_failing_ship_still_climbs() {
        let mut g = game();
        for _ in 0..50 {
            g.strain_ship(15.0);
        }
        assert_eq!((g.progress.ship_strain, g.ship_push()), (0.0, (1.0, true)));
        g.strain_ship(1_000.0);
        assert_eq!(g.ship_condition(), Condition::Worn);
        g.strain_ship(1_000.0);
        assert_eq!((g.ship_condition(), g.ship_push()), (Condition::Failing, (0.6, false)));
        // Up from the ground with Space alone.
        g.mode = Mode::Ship;
        g.ship = g.ship.normalize() * (g.ship.length() + 50.0);
        g.ship_velocity = DVec3::ZERO;
        g.input.up = true;
        for _ in 0..120 {
            g.step(1.0 / 60.0);
        }
        assert!(g.ship_climb() > 5.0, "{}", g.ship_climb());
        // Creative building never pays for it.
        let mut g = game();
        g.inventory.creative = true;
        g.strain_ship(1_000.0);
        assert_eq!(g.repair_cost(), 0);
    }

    #[test]
    fn steel_mends_it_beside_the_ship_and_takes_only_what_it_needs() {
        let mut g = game();
        g.progress.ship_strain = 0.5;
        g.ship_resting = true;
        g.inventory.slots[3] = crate::inventory::Stack { id: IRON_INGOT, count: 3, ..Default::default() };
        g.mode = Mode::Foot;
        g.astronaut = g.ship * 1.001;
        assert!(g.repair_ship().unwrap_err().contains("ao seu lado"));
        g.astronaut = g.ship + g.ship.normalize();
        assert!(g.repair_ship().unwrap_err().contains("você tem 3"));
        assert_eq!(g.inventory.slots[3].count, 3);
        g.inventory.slots[4] = crate::inventory::Stack { id: IRON_INGOT, count: 3, ..Default::default() };
        assert_eq!(g.repair_ship(), Ok(4));
        assert_eq!((g.inventory.slots[3].count, g.inventory.slots[4].count, g.progress.ship_strain), (0, 2, 0.0));
    }

    #[test]
    fn a_save_from_before_loads_a_sound_ship() {
        let now = ron::to_string(&crate::progression::Progress::default()).unwrap();
        let old = now.replace("ship_strain:0.0,", "");
        assert_ne!(now, old);
        let p: crate::progression::Progress = ron::from_str(&old).unwrap();
        assert_eq!(Condition::of(p.ship_strain), Condition::Sound);
    }
}
