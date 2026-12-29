//! Butterflies over the grass and dragonflies over water near the astronaut.
//! Scenery only, like `flocks`: never saved, sent to other players or hit.
use crate::{core::seed::mix64, universe::v10::{frame, unit}};
use glam::DVec3;

const MAX: usize = 14;
const LEAVE_M: f64 = 30.0;

pub struct Insect {
    pub at: DVec3,
    pub velocity: DVec3,
    /// Wing beat, radians.
    pub beat: f64,
    pub dragonfly: bool,
    pub rgb: [f32; 3],
    /// Which of the few kinds of this planet.
    pub lineage: u64,
    /// Seconds it still sits (butterfly) or hangs in the air (dragonfly).
    pub rest: f64,
    goal: DVec3,
    dice: u64,
}

#[derive(Default)]
pub struct Flutter {
    pub insects: Vec<Insect>,
    wait: f64,
    count: u64,
}

/// Ground or water surface under a point: radius, and whether it is water.
pub type Floor = Option<(f64, bool)>;

impl Flutter {
    pub fn tick(&mut self, dt: f64, player: DVec3, seed: u64, open: bool, floor: impl Fn(DVec3) -> Floor) {
        self.wait -= dt;
        if open && self.wait <= 0.0 && self.insects.len() < MAX {
            self.wait = 0.6;
            self.count += 1;
            let dice = mix64(seed ^ self.count.wrapping_mul(0x464C_5554));
            let (east, north) = frame(player.normalize());
            let a = unit(dice, 1) * std::f64::consts::TAU;
            let from = player + (east * a.cos() + north * a.sin()) * (6.0 + unit(dice, 2) * 11.0);
            if let Some((r, dragonfly)) = floor(from) {
                // Same few colours all over a planet, one per lineage.
                let lineage = mix64(seed ^ (dice % 4) ^ if dragonfly { 0xD } else { 0xB });
                let hue = unit(lineage, 3);
                let rgb = [0.0, 0.33, 0.67].map(|o| (0.55 + 0.45 * ((hue + o) * std::f64::consts::TAU).cos()) as f32);
                let at = from.normalize() * (r + 1.0);
                // Close to the astronaut in height too: not up on a cliff.
                if (at.length() - player.length()).abs() < 9.0 {
                    self.insects.push(Insect { at, velocity: DVec3::ZERO, beat: unit(dice, 4) * 6.0, dragonfly, rgb, lineage, rest: 0.0, goal: at, dice });
                }
            }
        }
        for i in &mut self.insects {
            i.tick(dt, player, open, &floor);
        }
        self.insects.retain(|i| i.at.distance(player) < LEAVE_M);
    }
}

impl Insect {
    fn tick(&mut self, dt: f64, player: DVec3, open: bool, floor: &impl Fn(DVec3) -> Floor) {
        let up = self.at.normalize();
        let gap = self.at - player;
        let scared = gap.length() < 2.6;
        if scared {
            self.rest = 0.0;
            self.goal = self.at + (gap - up * gap.dot(up)).normalize_or(up.any_orthonormal_vector()) * 5.0 + up * 1.2;
        } else if !open {
            // Night or rain: off they go.
            self.goal = self.at + gap.normalize_or(up) * 8.0 + up * 0.5;
        }
        self.rest = (self.rest - dt).max(0.0);
        let left = self.goal - self.at;
        if self.rest == 0.0 && open && !scared && left.length() < 0.5 {
            self.dice = mix64(self.dice);
            let (east, north) = frame(up);
            let a = unit(self.dice, 1) * std::f64::consts::TAU;
            let reach = if self.dragonfly { 4.0 + unit(self.dice, 2) * 5.0 } else { 1.5 + unit(self.dice, 2) * 4.0 };
            let there = self.at + (east * a.cos() + north * a.sin()) * reach;
            // Dragonflies keep to water, butterflies to land.
            if let Some((r, _)) = floor(there).filter(|f| f.1 == self.dragonfly && (f.0 - self.at.length()).abs() < 4.0) {
                let sits = !self.dragonfly && self.dice % 5 == 0;
                let height = if sits { 0.12 } else if self.dragonfly { 0.4 + unit(self.dice, 3) } else { 0.5 + unit(self.dice, 3) * 1.5 };
                self.goal = there.normalize() * (r + height);
            }
            self.rest = if self.dragonfly { 0.5 + unit(self.dice, 4) * 1.6 } else if self.at.length() < floor(self.at).map_or(0.0, |f| f.0) + 0.3 { 3.0 + unit(self.dice, 4) * 4.0 } else { 0.0 };
        }
        let sitting = self.rest > 0.0 && !self.dragonfly;
        let top = match (self.dragonfly, scared || !open) { (true, _) => 7.0, (_, true) => 3.4, _ => 1.5 };
        let mut wish = if self.rest > 0.0 { DVec3::ZERO } else { left.clamp_length_max(1.0) * top };
        if !sitting && !self.dragonfly {
            // The tumbling flight of a butterfly.
            let (east, north) = frame(up);
            let t = self.beat * 0.13;
            wish += (east * (t * 1.9).sin() + north * (t * 1.3).cos()) * 0.8 + up * (t * 3.1).sin() * 0.9;
        }
        self.velocity += (wish - self.velocity) * (1.0 - (-dt * if self.dragonfly { 7.0 } else { 4.0 }).exp());
        self.at += self.velocity * dt;
        if let Some((r, _)) = floor(self.at) {
            if self.at.length() < r + 0.1 { self.at = self.at.normalize() * (r + 0.1); }
        }
        self.beat += dt * if self.dragonfly { 70.0 } else if sitting { 2.2 } else { 17.0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const R: f64 = 500_000.0;

    /// Water where x > 0.
    fn shore(p: DVec3) -> Floor {
        Some((R, p.x > 0.0))
    }

    #[test]
    fn each_kind_keeps_to_its_ground_and_nobody_sinks() {
        let player = DVec3::Y * (R + 1.0);
        let mut f = Flutter::default();
        let (mut dragons, mut butterflies, mut sat) = (0, 0, false);
        for _ in 0..60 * 60 {
            f.tick(1.0 / 60.0, player, 7, true, shore);
            for i in &f.insects {
                assert!(i.at.is_finite() && i.at.length() >= R + 0.09);
                if i.dragonfly { dragons += 1; assert!(i.at.x > -6.0, "a dragonfly inland"); } else { butterflies += 1; sat |= i.rest > 0.0; }
            }
        }
        assert!(dragons > 0 && butterflies > 0 && sat && f.insects.len() <= MAX);
        // Night empties the meadow; an unloaded one never fills.
        (0..60 * 40).for_each(|_| f.tick(1.0 / 60.0, player, 7, false, shore));
        assert!(f.insects.is_empty());
        (0..600).for_each(|_| f.tick(1.0 / 60.0, player, 7, true, |_| None));
        assert!(f.insects.is_empty());
    }

    #[test]
    fn a_butterfly_leaves_when_somebody_comes_close() {
        let mut f = Flutter::default();
        (0..60 * 20).for_each(|_| f.tick(1.0 / 60.0, DVec3::Y * (R + 1.0), 7, true, |_| Some((R, false))));
        let who = f.insects[0].at;
        let i = &mut f.insects[0];
        let near = who + who.any_orthonormal_vector();
        (0..60 * 2).for_each(|_| i.tick(1.0 / 60.0, near, true, &|_| Some((R, false))));
        assert!(i.at.distance(near) > 2.4, "{:.1}", i.at.distance(near));
    }
}
