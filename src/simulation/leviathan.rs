//! How a great hunter of the sea fights: it circles its prey, warns, rushes in
//! a straight line and tires. The warning is the time to leave its path, the
//! tiredness the time to strike. Who hides behind rock is lost after a while.
use crate::universe::species::{BodyPlan, Diet, FaunaSpecies};
use glam::DVec3;

/// Smallest length of a hunter that fights like this.
pub const SIZE_M: f64 = 4.8;
/// How far it notices a swimmer, and how far its call scares other animals.
pub const NOTICE_M: f64 = 34.0;
pub const ROAR_M: f64 = 30.0;
const RING_M: f64 = 13.0;
const WARN_S: f64 = 1.7;
const RUSH_S: f64 = 2.2;
const TIRED_S: f64 = 4.5;
/// Out of sight for this long it gives up.
const LOSE_S: f64 = 6.0;
const FLEE_S: f64 = 45.0;
/// Share of its health lost at which it has had enough.
const ENOUGH: f64 = 0.65;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Act {
    #[default]
    Calm,
    Circle,
    Warn,
    Rush,
    Tired,
    Flee,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Duel {
    pub act: Act,
    left: f64,
    way: DVec3,
    unseen: f64,
    /// Share of its health taken by people.
    pub hurt: f64,
}

/// What it does this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Order {
    pub target: DVec3,
    pub pace: f64,
    /// Distance from the planet's centre it swims for.
    pub depth: f64,
    pub bite: bool,
    pub roar: bool,
}

pub fn fights(s: &FaunaSpecies) -> bool {
    s.body == BodyPlan::Swimmer && s.diet == Diet::Carnivore && s.size_m >= SIZE_M
}

impl Duel {
    /// Everything it takes is worth double while it gets its breath back.
    pub fn exposed(&self) -> f64 {
        if self.act == Act::Tired { 2.0 } else { 1.0 }
    }

    fn turn(&mut self, act: Act, left: f64) {
        (self.act, self.left) = (act, left);
    }

    /// `prey` is a swimmer in reach of its senses; `seen` says if nothing
    /// stands between them.
    pub fn step(&mut self, dt: f64, at: DVec3, size: f64, prey: Option<DVec3>, seen: bool) -> Option<Order> {
        self.left -= dt;
        let Some(prey) = prey else {
            *self = Self { hurt: self.hurt, ..Self::default() };
            return None;
        };
        let (up, to) = (at.normalize(), prey - at);
        let away = -to.normalize_or_zero();
        let order = |target, pace, depth| Order { target, pace, depth, bite: false, roar: false };
        if self.hurt > ENOUGH && self.act != Act::Flee {
            self.turn(Act::Flee, FLEE_S);
            self.hurt = 0.3;
        }
        if self.act == Act::Flee {
            if self.left <= 0.0 {
                self.turn(Act::Calm, 0.0);
            }
            return Some(order(at + away * 20.0, 2.4, at.length() - 6.0));
        }
        self.unseen = if seen { 0.0 } else { self.unseen + dt };
        if self.act == Act::Calm {
            if !seen || to.length() > NOTICE_M {
                return None;
            }
            self.turn(Act::Circle, 5.0);
        }
        if self.unseen > LOSE_S || to.length() > NOTICE_M * 1.6 {
            self.turn(Act::Calm, 0.0);
            return None;
        }
        match self.act {
            Act::Circle => {
                if self.left <= 0.0 && seen && to.length() < RING_M * 1.8 {
                    self.turn(Act::Warn, WARN_S);
                    return Some(Order { roar: true, ..order(prey, 0.05, at.length()) });
                }
                let out = (-to - up * -to.dot(up)).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
                let ring = prey + (out + up.cross(out) * 0.7).normalize() * RING_M;
                Some(order(ring, 1.5, prey.length()))
            }
            Act::Warn => {
                if self.left <= 0.0 {
                    // From here on it does not turn any more.
                    self.way = to.normalize_or_zero();
                    self.turn(Act::Rush, RUSH_S);
                }
                Some(order(prey, 0.05, prey.length()))
            }
            Act::Rush => {
                let bite = to.length() < size * 0.5 + 1.2;
                if bite || self.left <= 0.0 {
                    self.turn(Act::Tired, TIRED_S);
                }
                Some(Order { bite, ..order(at + self.way * 20.0, 4.2, (at + self.way * 4.0).length()) })
            }
            _ => {
                if self.left <= 0.0 {
                    self.turn(Act::Circle, 4.0);
                }
                Some(order(at + away * 6.0, 0.4, at.length()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lets it swim freely; `dodge` moves the prey aside after the warning.
    fn fight(dodge: bool, seen: bool) -> (u32, u32, Vec<Act>) {
        let (mut duel, mut at, mut acts) = (Duel::default(), DVec3::new(6000.0, 20.0, 0.0), vec![]);
        let (mut prey, mut bites, mut roars) = (DVec3::X * 6000.0, 0, 0);
        for _ in 0..800 {
            let was = duel.act;
            if let Some(o) = duel.step(0.05, at, 6.0, Some(prey), seen) {
                let way = (o.target - at).normalize_or_zero();
                at += way * 3.0 * o.pace * 0.05;
                (bites, roars) = (bites + u32::from(o.bite), roars + u32::from(o.roar));
            }
            if duel.act != was {
                acts.push(duel.act);
                if dodge && duel.act == Act::Rush {
                    prey += DVec3::Y.cross(at - prey).normalize() * 9.0;
                }
            }
        }
        (bites, roars, acts)
    }

    #[test]
    fn it_warns_before_it_bites_and_a_dodge_saves() {
        let (bites, roars, acts) = fight(false, true);
        assert!(bites > 0 && roars >= bites, "{bites} {roars}");
        assert_eq!(acts[..4], [Act::Circle, Act::Warn, Act::Rush, Act::Tired]);
        assert_eq!(fight(true, true).0, 0);
        assert_eq!(fight(false, false).2, []);
    }

    #[test]
    fn badly_hurt_it_leaves() {
        let mut d = Duel { hurt: 0.7, ..Duel::default() };
        let at = DVec3::new(6000.0, 10.0, 0.0);
        let o = d.step(0.05, at, 6.0, Some(DVec3::X * 6000.0), true).unwrap();
        assert!(d.act == Act::Flee && o.target.y > at.y);
    }
}
