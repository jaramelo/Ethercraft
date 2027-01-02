//! The SSTO as a machine (propellant, hull, engines) and the rooms one walks
//! through in space: its cabin, a derelict and a station. Rooms are measured
//! in metres from their middle: x to the side, z forward, the floor at zero.
use crate::fabrication as fab;

/// Saved with the mothership; an old save opens with everything whole.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Craft {
    pub fuel: f64,
    pub hull: f64,
    pub engine: f64,
    /// Planets whose derelict was emptied (one bit per crate) or read (bit 7).
    pub derelicts: std::collections::BTreeMap<u64, u8>,
}

impl Default for Craft {
    fn default() -> Self {
        Self { fuel: 100.0, hull: 100.0, engine: 100.0, derelicts: Default::default() }
    }
}

/// Propellant of each manoeuvre, in percent of the tank.
pub const CLIMB: f64 = 12.0;
pub const DESCENT: f64 = 5.0;
pub const PULSE: f64 = 10.0;

impl Craft {
    /// What a save may hold, whatever was written in it.
    pub fn sanitize(&mut self) {
        for v in [&mut self.fuel, &mut self.hull, &mut self.engine] {
            *v = if v.is_finite() { v.clamp(0.0, 100.0) } else { 100.0 };
        }
    }

    /// Share of the full thrust: worn engines and an empty tank still limp.
    pub fn push(&self) -> f64 {
        (0.5 + self.engine * 0.005) * if self.fuel > 0.0 { 1.0 } else { 0.35 }
    }

    /// Damage to the hull; part of the hard hits goes to the engines.
    pub fn hit(&mut self, amount: f64, engines: bool) {
        self.hull = (self.hull - amount).max(0.0);
        if engines {
            self.engine = (self.engine - amount * 0.6).max(0.0);
        }
    }

    /// The next repair worth making: part, and what it mends.
    pub fn repair(&self) -> Option<(u16, bool)> {
        if self.engine < 99.5 && self.engine <= self.hull {
            Some((fab::ELECTRIC_MOTOR, true))
        } else {
            (self.hull < 99.5).then_some((fab::ALUMINIUM_SHELL, false))
        }
    }
}

/// Hydrogen and oxidiser for a tenth of the tank.
pub const PROPELLANT: [(u16, u16); 2] = [(fab::el::H, 2), (crate::tools::WATER, 1)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Ssto,
    Derelict,
    Station,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Seat,
    Hold,
    Bunk,
    Systems,
    Hatch,
    /// Back to the SSTO.
    Airlock,
    Crate(u8),
    Log,
    Counter,
    Yard,
    Rumor,
}

pub struct Room {
    pub half: [f64; 2],
    /// Middle x and z, half width and half length.
    pub solids: &'static [[f64; 4]],
    pub spots: &'static [(f64, f64, Use)],
}

const SSTO: Room = Room {
    half: [2.2, 4.0],
    solids: &[
        [0.0, 3.75, 2.2, 0.35],
        [0.0, 2.45, 0.34, 0.34],
        [-1.55, 1.45, 0.65, 0.08],
        [1.55, 1.45, 0.65, 0.08],
        [1.70, 0.20, 0.50, 1.0],
        [-1.65, -0.60, 0.55, 1.5],
        [1.80, -2.30, 0.40, 0.75],
    ],
    spots: &[(0.0, 1.9, Use::Seat), (-0.9, -0.6, Use::Hold), (1.0, 0.2, Use::Bunk), (1.1, -2.3, Use::Systems), (0.0, -3.6, Use::Hatch)],
};
const DERELICT: Room = Room {
    half: [3.0, 11.0],
    solids: &[
        [-2.0, 4.0, 1.0, 0.1],
        [2.0, 4.0, 1.0, 0.1],
        [-2.0, -4.0, 1.0, 0.1],
        [2.0, -4.0, 1.0, 0.1],
        [-2.3, 7.5, 0.6, 0.9],
        [2.3, 0.5, 0.6, 0.9],
        [-2.3, -6.5, 0.6, 0.9],
        [0.0, 10.4, 1.6, 0.5],
        // What did not make it out of the corridor.
        [0.9, -1.6, 0.5, 0.5],
    ],
    spots: &[
        (0.0, -10.4, Use::Airlock),
        (-1.4, 7.5, Use::Crate(0)),
        (1.4, 0.5, Use::Crate(1)),
        (-1.4, -6.5, Use::Crate(2)),
        (0.0, 9.5, Use::Log),
    ],
};
const STATION: Room = Room {
    half: [8.0, 8.0],
    solids: &[[0.0, 5.6, 3.2, 0.5], [-6.6, 0.0, 0.8, 2.4], [5.6, 1.0, 0.45, 0.45], [-3.4, -3.4, 0.4, 0.4], [3.4, -3.4, 0.4, 0.4]],
    spots: &[(0.0, -7.4, Use::Airlock), (0.0, 4.6, Use::Counter), (-5.3, 0.0, Use::Yard), (4.6, 1.0, Use::Rumor)],
};

const BODY: f64 = 0.28;
/// How near something must be to be used.
const REACH: f64 = 1.25;

impl Place {
    pub fn room(self) -> &'static Room {
        match self {
            Self::Ssto => &SSTO,
            Self::Derelict => &DERELICT,
            Self::Station => &STATION,
        }
    }

    /// Where one stands on entering.
    pub fn door(self) -> [f64; 2] {
        match self {
            Self::Ssto => [0.0, 1.75],
            Self::Derelict => [0.0, -9.9],
            Self::Station => [0.0, -6.6],
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ssto => "SSTO",
            Self::Derelict => "Nave à deriva",
            Self::Station => "Estação",
        }
    }
}

impl Room {
    fn free(&self, [x, z]: [f64; 2]) -> bool {
        x.abs() <= self.half[0] - BODY
            && z.abs() <= self.half[1] - BODY
            && !self.solids.iter().any(|s| (x - s[0]).abs() < s[2] + BODY && (z - s[1]).abs() < s[3] + BODY)
    }

    /// One step: what one axis blocks, the other may still slide along.
    pub fn walk(&self, at: [f64; 2], step: [f64; 2]) -> [f64; 2] {
        let mut to = at;
        for axis in 0..2 {
            let mut next = to;
            next[axis] += step[axis];
            if self.free(next) {
                to = next;
            }
        }
        to
    }

    pub fn near(&self, [x, z]: [f64; 2]) -> Option<Use> {
        let far = |s: &&(f64, f64, Use)| (s.0 - x).hypot(s.1 - z);
        self.spots.iter().filter(|s| far(s) < REACH).min_by(|a, b| far(a).total_cmp(&far(b))).map(|s| s.2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_spot_can_be_walked_to_from_the_door_and_no_wall_is_crossed() {
        for place in [Place::Ssto, Place::Derelict, Place::Station] {
            let room = place.room();
            let mut seen = std::collections::HashSet::new();
            let mut open = vec![place.door()];
            let mut used = Vec::new();
            assert!(room.free(place.door()), "{place:?}");
            while let Some(at) = open.pop() {
                if !seen.insert(((at[0] * 10.0).round() as i32, (at[1] * 10.0).round() as i32)) {
                    continue;
                }
                assert!(room.free(at));
                used.extend(room.near(at));
                for step in [[0.1, 0.0], [-0.1, 0.0], [0.0, 0.1], [0.0, -0.1]] {
                    open.push(room.walk(at, step));
                }
            }
            for (_, _, spot) in room.spots {
                assert!(used.contains(spot), "{place:?}: {spot:?} out of reach");
            }
        }
    }

    #[test]
    fn a_worn_ship_still_flies_and_asks_for_the_right_part() {
        let mut c = Craft::default();
        assert_eq!((c.push(), c.repair()), (1.0, None));
        c.hit(50.0, true);
        assert_eq!((c.hull, c.engine), (50.0, 70.0));
        assert_eq!(c.repair(), Some((fab::ALUMINIUM_SHELL, false)));
        (c.engine, c.fuel) = (0.0, 0.0);
        assert!(c.push() > 0.15);
        assert_eq!(c.repair(), Some((fab::ELECTRIC_MOTOR, true)));
        c.fuel = f64::NAN;
        c.hull = 900.0;
        c.sanitize();
        assert_eq!((c.fuel, c.hull), (100.0, 100.0));
    }
}
