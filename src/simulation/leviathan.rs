//! Mind of the giants of the sea. A giant never bites out of nowhere: it is
//! heard, then seen to change its way, then to circle, then it stops and warns,
//! and only then comes. Every step has an answer that ends it: stillness,
//! distance, a blow. Pure: what goes in is what the giant perceives.
use crate::core::seed::{mix64, unit_float};
use glam::DVec3;

/// Swimmers from this length on think with this module.
pub const GIANT_M: f64 = 4.5;
/// Water this deep holds elders, and how much longer they are.
pub const ELDER_DEPTH_M: f64 = 24.0;
pub const ELDER: f64 = 1.8;
/// How far a giant minds a swimmer.
pub const SENSE_M: f64 = 42.0;
/// The ring it swims while making up its mind.
pub const RING_M: f64 = 15.0;
/// Out of its territory: the threat is over.
pub const TERRITORY_M: f64 = 34.0;
/// The warning lasts this long before the charge.
pub const WARNING_S: f64 = 4.0;
/// A swimmer slower than this is still, m/s.
pub const STILL_M_S: f64 = 0.7;
const CIRCLE_S: f64 = 9.0;
const CHARGE_S: f64 = 4.5;
const STILL_S: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temper {
    /// Filter feeders: they pass by, and go around a swimmer.
    Calm,
    /// Comes close to look, never harms unless struck.
    Curious,
    /// Leaves as soon as it notices.
    Shy,
    /// Guards the water where it lives.
    Guard,
}

impl Temper {
    pub fn of(id: u64, feeds_on_plankton: bool) -> Self {
        let roll = unit_float(mix64(id ^ 0x5445_4d50));
        match (feeds_on_plankton, roll) {
            (true, r) if r < 0.75 => Self::Calm,
            (true, _) => Self::Shy,
            (false, r) if r < 0.35 => Self::Curious,
            (false, r) if r < 0.5 => Self::Shy,
            _ => Self::Guard,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Calm => "calmo: segue seu caminho",
            Self::Curious => "curioso: chega perto para ver",
            Self::Shy => "arisco: foge ao notar alguém",
            Self::Guard => "territorial: cerca, avisa e ataca quem fica",
        }
    }
}

/// Where a blow lands on the long body of a giant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// The bony front: the worst place to face.
    Head,
    Belly,
    Flank,
    Tail,
}

impl Spot {
    /// `at`: where the blow landed, from the middle of the body. `ahead` and
    /// `up`: unit axes of the body.
    pub fn struck(at: DVec3, ahead: DVec3, up: DVec3, length: f64) -> Self {
        let along = at.dot(ahead);
        let above = (at - ahead * along).normalize_or_zero().dot(up);
        if along > length * 0.28 {
            Self::Head
        } else if along < -length * 0.25 {
            Self::Tail
        } else if above < -0.5 {
            Self::Belly
        } else {
            Self::Flank
        }
    }

    /// The soft place of a species, the same in every one of its kind.
    pub fn weak(species: u64) -> Self {
        [Self::Belly, Self::Flank, Self::Tail][(mix64(species ^ 0x5765_616B) % 3) as usize]
    }

    /// How much of a blow goes through.
    pub fn share(self, species: u64) -> f64 {
        match self {
            Self::Head => 0.5,
            s if s == Self::weak(species) => 2.0,
            _ => 1.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Head => "cabeça",
            Self::Belly => "barriga, por baixo",
            Self::Flank => "flancos, de lado",
            Self::Tail => "cauda, por trás",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Stage {
    /// Its own life: only its voice carries.
    #[default]
    Roam,
    /// It noticed: slows and turns to look.
    Notice,
    Circle,
    /// Stops facing the swimmer, with a low call and bubbles.
    Warn,
    Charge,
    /// Going away, and in no mood to come back.
    Leave,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Mind {
    pub stage: Stage,
    /// Seconds in this stage.
    pub clock: f64,
    /// Seconds that the swimmer has been still.
    still: f64,
    /// Seconds until it cares again.
    peace: f64,
    voice: f64,
    pub bitten: bool,
}

/// What it perceives now.
#[derive(Clone, Copy, Debug)]
pub struct Sense {
    /// To the swimmer; infinite when nobody is in the water.
    pub distance: f64,
    /// Of the swimmer from the middle of its territory.
    pub intrusion: f64,
    pub speed: f64,
    /// It has just been struck.
    pub hurt: bool,
}

/// Something that the swimmer can hear or see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Voice,
    Look,
    Warning,
    Rush,
    Retreat,
}

/// What the body has to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Own,
    /// Around the swimmer, at this distance.
    Ring(f64),
    Face,
    At,
    Away,
}

impl Mind {
    fn go(&mut self, stage: Stage) {
        self.stage = stage;
        self.clock = 0.0;
        self.bitten = false;
    }

    /// One step: what to do, how fast, and what it gives away.
    pub fn think(&mut self, temper: Temper, s: Sense, dt: f64) -> (Move, f64, Option<Sign>) {
        self.clock += dt;
        self.peace = (self.peace - dt).max(0.0);
        self.voice -= dt;
        self.still = if s.speed < STILL_M_S { self.still + dt } else { 0.0 };
        let was = self.stage;
        let near = s.distance < SENSE_M;
        if s.hurt && self.stage != Stage::Leave {
            // A blow turns a charge; it breaks the calm of the others.
            self.peace = 45.0;
            self.go(Stage::Leave);
        }
        match self.stage {
            Stage::Roam if near && self.peace <= 0.0 && s.distance < if temper == Temper::Calm { 12.0 } else { SENSE_M * 0.75 } => self.go(Stage::Notice),
            Stage::Notice if !near => self.go(Stage::Roam),
            Stage::Notice if self.clock > 2.5 => match temper {
                Temper::Calm | Temper::Shy => {
                    self.peace = 20.0;
                    self.go(Stage::Leave);
                }
                Temper::Curious | Temper::Guard => self.go(Stage::Circle),
            },
            Stage::Circle if !near => self.go(Stage::Roam),
            Stage::Circle if temper == Temper::Guard && s.intrusion > TERRITORY_M => self.lose_interest(),
            // Nothing moves, nothing to see.
            Stage::Circle if self.still > STILL_S && self.clock > 2.0 => self.lose_interest(),
            Stage::Circle if self.clock > CIRCLE_S => {
                if temper == Temper::Guard { self.go(Stage::Warn) } else { self.lose_interest() }
            }
            Stage::Warn if s.intrusion > TERRITORY_M || self.still > STILL_S || !near => self.lose_interest(),
            Stage::Warn if self.clock > WARNING_S => self.go(Stage::Charge),
            Stage::Charge if self.bitten || self.clock > CHARGE_S || !near => {
                self.peace = 25.0;
                self.go(Stage::Leave);
            }
            Stage::Leave if self.clock > 8.0 => self.go(Stage::Roam),
            _ => {}
        }
        let mut sign = None;
        if self.stage != was {
            sign = match self.stage {
                Stage::Notice => Some(Sign::Look),
                Stage::Warn => Some(Sign::Warning),
                Stage::Charge => Some(Sign::Rush),
                Stage::Leave if near => Some(Sign::Retreat),
                _ => None,
            };
        } else if self.voice <= 0.0 && matches!(self.stage, Stage::Roam | Stage::Circle) {
            self.voice = 16.0;
            sign = Some(Sign::Voice);
        }
        let (go, pace) = match self.stage {
            Stage::Roam => (Move::Own, 1.0),
            Stage::Notice => (Move::Face, 0.4),
            // The ring closes as it loses patience.
            Stage::Circle => (Move::Ring(RING_M - 5.0 * (self.clock / CIRCLE_S).min(1.0)), 1.3),
            Stage::Warn => (Move::Face, 0.15),
            Stage::Charge => (Move::At, 2.1),
            Stage::Leave => (Move::Away, 1.8),
        };
        (go, pace, sign)
    }

    /// The stage as one byte, for the other players.
    pub fn code(&self) -> u8 {
        self.stage as u8
    }

    /// Takes the stage told by the machine that runs this giant.
    pub fn watch(&mut self, code: u8) -> Option<Sign> {
        let stage = [Stage::Roam, Stage::Notice, Stage::Circle, Stage::Warn, Stage::Charge, Stage::Leave][usize::from(code.min(5))];
        if stage == self.stage {
            return None;
        }
        self.go(stage);
        match stage {
            Stage::Notice => Some(Sign::Look),
            Stage::Warn => Some(Sign::Warning),
            Stage::Charge => Some(Sign::Rush),
            Stage::Leave => Some(Sign::Retreat),
            _ => None,
        }
    }

    fn lose_interest(&mut self) {
        self.peace = 30.0;
        self.go(Stage::Leave);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn swim(temper: Temper, seconds: f64, mut sense: impl FnMut(&Mind) -> Sense) -> (Mind, Vec<(f64, Stage)>, Vec<Sign>) {
        let (mut mind, mut log, mut signs) = (Mind::default(), vec![(0.0, Stage::Roam)], Vec::new());
        let dt = 0.05;
        for i in 0..(seconds / dt) as usize {
            let s = sense(&mind);
            let (_, _, sign) = mind.think(temper, s, dt);
            signs.extend(sign);
            if log.last().unwrap().1 != mind.stage {
                log.push((i as f64 * dt, mind.stage));
            }
        }
        (mind, log, signs)
    }
    #[test]
    fn the_same_blow_counts_by_where_it_lands() {
        let (ahead, up) = (DVec3::X, DVec3::Y);
        let side = |x, y, z| Spot::struck(DVec3::new(x, y, z), ahead, up, 10.0);
        assert_eq!([side(4.0, 0.1, 0.2), side(-4.0, 0.2, 0.0), side(0.1, 0.3, 1.0), side(0.5, -1.0, 0.0)], [Spot::Head, Spot::Tail, Spot::Flank, Spot::Belly]);
        let mut seen = Vec::new();
        for species in 0..60 {
            let weak = Spot::weak(species);
            assert!(weak != Spot::Head && weak.share(species) == 2.0 && Spot::Head.share(species) == 0.5);
            assert_eq!([Spot::Belly, Spot::Flank, Spot::Tail].iter().filter(|s| s.share(species) > 1.0).count(), 1);
            if !seen.contains(&weak) { seen.push(weak) }
        }
        assert_eq!(seen.len(), 3);
    }

    const NEAR: Sense = Sense { distance: 14.0, intrusion: 5.0, speed: 2.0, hurt: false };

    #[test]
    fn a_charge_is_always_announced_well_before() {
        let (_, log, signs) = swim(Temper::Guard, 30.0, |_| NEAR);
        let when = |s| log.iter().find(|l| l.1 == s).map(|l| l.0).unwrap();
        assert!(when(Stage::Charge) - when(Stage::Warn) >= WARNING_S - 0.1);
        assert!(when(Stage::Charge) > 12.0, "time to leave: {log:?}");
        let at = |s| signs.iter().position(|x| *x == s).unwrap();
        assert!(at(Sign::Look) < at(Sign::Warning) && at(Sign::Warning) < at(Sign::Rush));
    }

    #[test]
    fn stillness_distance_and_a_blow_each_end_it() {
        let still = |m: &Mind| Sense { speed: if m.stage == Stage::Warn { 0.1 } else { 2.0 }, ..NEAR };
        let away = |m: &Mind| Sense { intrusion: if m.stage == Stage::Warn { 40.0 } else { 5.0 }, ..NEAR };
        for (what, log) in [("still", swim(Temper::Guard, 25.0, still).1), ("away", swim(Temper::Guard, 25.0, away).1)] {
            assert!(!log.iter().any(|l| l.1 == Stage::Charge) && log.iter().any(|l| l.1 == Stage::Leave), "{what}: {log:?}");
        }
        let (mind, log, _) = swim(Temper::Guard, 24.0, |m| Sense { hurt: m.stage == Stage::Charge && m.clock > 1.0, ..NEAR });
        assert!(log.iter().any(|l| l.1 == Stage::Leave) && mind.stage != Stage::Charge && !mind.bitten);
    }

    #[test]
    fn only_guards_charge_and_a_bite_is_one() {
        for t in [Temper::Calm, Temper::Curious, Temper::Shy] {
            assert!(!swim(t, 120.0, |_| Sense { distance: 8.0, ..NEAR }).1.iter().any(|l| l.1 == Stage::Charge || l.1 == Stage::Warn), "{t:?}");
        }
        let mut mind = Mind::default();
        let mut bites = 0;
        for _ in 0..(60.0 / 0.05) as usize {
            mind.think(Temper::Guard, Sense { distance: 3.0, ..NEAR }, 0.05);
            if mind.stage == Stage::Charge && !mind.bitten {
                mind.bitten = true;
                bites += 1;
            }
        }
        assert!((1..=2).contains(&bites), "{bites} bites in a minute");
    }

    #[test]
    fn another_machine_tells_the_same_story() {
        let (mut mine, mut theirs) = (Mind::default(), Mind::default());
        let (mut here, mut there) = (Vec::new(), Vec::new());
        for _ in 0..600 {
            here.extend(mine.think(Temper::Guard, NEAR, 0.05).2.filter(|s| *s != Sign::Voice));
            there.extend(theirs.watch(mine.code()));
            assert_eq!(mine.stage, theirs.stage);
        }
        assert!(here.contains(&Sign::Rush) && here == there, "{here:?} {there:?}");
    }

    #[test]
    fn every_temper_exists_and_belongs_to_the_animal() {
        let mut seen = std::collections::HashSet::new();
        for id in 0..200 {
            let t = Temper::of(id, id % 3 == 0);
            assert_eq!(t, Temper::of(id, id % 3 == 0));
            seen.insert(format!("{t:?}"));
        }
        assert_eq!(seen.len(), 4);
    }
}
