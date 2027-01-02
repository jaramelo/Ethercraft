//! Gases of the whole periodic table in the cells of the world. Each one
//! rises or sinks by its weight, thins out, fills closed rooms, turns to dust
//! or drops below its boiling point, and burns or poisons as it really does.
use super::{blast::{Key, FLAME, VAPOUR}, *};
use crate::{
    arsenal::{self, element, Gas},
    voxel::{interaction::Cell, streamer::ChunkStreamer},
};
use std::collections::{HashMap, HashSet};

const STEP_S: f64 = 0.15;
const MAX_CELLS: usize = 5000;
/// Least share of an atmosphere still kept.
const LEAST: f64 = 0.004;
/// Leanest mixture that burns (hydrogen: 4 %).
const LEAN: f64 = 0.04;
const SIDES: [[i32; 3]; 6] = [[0, 0, 1], [0, 0, -1], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0]];

#[derive(Clone, Copy, Debug)]
pub struct Puff {
    /// Partial pressure, atmospheres.
    pub n: f64,
    pub kelvin: f64,
}

#[derive(Default)]
pub struct Gases {
    pub cells: HashMap<(u8, Key), Puff>,
    clock: f64,
    /// Cells where a flame front stands.
    lit: HashSet<Key>,
    sparks: Vec<(DVec3, f64)>,
    told: HashSet<u8>,
}

impl Gases {
    /// Lets so much out at a place.
    pub fn pour(&mut self, chunks: &ChunkStreamer, at: DVec3, z: u8, n: f64) {
        let k = chunks.grid.cell(at);
        let kelvin = element(z).leaves_at();
        let p = self.cells.entry((z, k)).or_insert(Puff { n: 0.0, kelvin });
        p.kelvin = (p.kelvin * p.n + kelvin * n) / (p.n + n).max(1e-9);
        p.n += n;
    }

    /// A flame or an explosion here lights what can burn.
    pub fn spark_at(&mut self, at: DVec3, radius: f64) {
        if !self.cells.is_empty() {
            self.sparks.push((at, radius));
        }
    }

    /// An oxidiser here keeps a fire going where there is no air.
    pub fn feeds(&self, k: &Key) -> bool {
        [8, 9, 17].iter().any(|z| self.cells.contains_key(&(*z, *k)))
    }

    /// What is breathed here, strongest first.
    pub fn at(&self, k: Key) -> Vec<(Gas, Puff)> {
        let mut found: Vec<_> = self.cells.iter().filter(|(c, _)| c.1 == k).map(|(c, p)| (element(c.0), *p)).collect();
        found.sort_by(|a, b| b.1.n.total_cmp(&a.1.n));
        found
    }
}

impl Game {
    /// Lines for the HUD about the air at the helmet.
    pub fn gas_reading(&self, grid: crate::voxel::cubesphere::Grid) -> Vec<String> {
        if self.wild.gases.cells.is_empty() {
            return Vec::new();
        }
        self.wild.gases.at(grid.cell(self.eye_position())).iter().take(3).map(|(g, p)| {
            let risk = [(arsenal::TOXIC, "tóxico"), (arsenal::RADIOACTIVE, "radioativo"), (arsenal::OXIDISER, "oxidante"), (arsenal::INERT, "inerte")];
            let mut words: Vec<&str> = risk.iter().filter(|r| g.has(r.0)).map(|r| r.1).collect();
            if g.burns() {
                words.insert(0, "inflamável");
            }
            format!("{} {} {:.0}% · {:.0} K · {}", g.formula(), g.name, p.n.min(1.0) * 100.0, p.kelvin, words.join(", "))
        }).collect()
    }

    pub(super) fn tick_gas(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        if self.wild.gases.cells.is_empty() {
            self.wild.gases.sparks.clear();
            return 0;
        }
        self.show_gas(dt, chunks);
        self.breathe_gas(dt, chunks);
        self.wild.gases.clock += dt;
        if self.wild.gases.clock < STEP_S {
            return 0;
        }
        self.wild.gases.clock = 0.0;
        self.burn_gas(chunks);
        self.spread_gas(chunks);
        0
    }

    fn spread_gas(&mut self, chunks: &ChunkStreamer) {
        let air = self.environment.temperature_k.clamp(3.0, 2000.0);
        let old = std::mem::take(&mut self.wild.gases.cells);
        let least = LEAST * (old.len() as f64 / MAX_CELLS as f64 * 2.0).max(1.0).powi(3);
        let mut new: HashMap<(u8, Key), Puff> = HashMap::with_capacity(old.len() * 2);
        let mut open: HashMap<Key, bool> = HashMap::new();
        let mut dust = Vec::new();
        let mut add = |k: (u8, Key), n: f64, kelvin: f64| {
            let p = new.entry(k).or_insert(Puff { n: 0.0, kelvin });
            p.kelvin = (p.kelvin * p.n + kelvin * n) / (p.n + n).max(1e-9);
            p.n += n;
        };
        for ((z, k), mut p) in old {
            let g = element(z);
            p.kelvin += (air - p.kelvin) * 0.10;
            if g.boil > 0.0 && p.kelvin < g.boil {
                // Below its boiling point it falls out as dust or drops.
                let lost = p.n * 0.25;
                p.n -= lost;
                if lost > 0.02 && dust.len() < 40 {
                    dust.push((k, g.flame));
                }
            }
            if p.n < least {
                continue;
            }
            let lift = (1.0 - g.density(p.kelvin) * air / 293.0).clamp(-1.0, 1.0);
            let mut left = p.n;
            for (i, d) in SIDES.iter().enumerate() {
                let n = chunks.grid.offset(k.0, k.1, *d);
                let free = *open.entry(n).or_insert_with(|| chunks.chunks.get(&n.0).is_some_and(|c| {
                    let v = c.get(n.1[0].into(), n.1[1].into(), n.1[2].into());
                    !v.blocks_movement() && !v.is_liquid()
                }));
                if !free {
                    continue;
                }
                let share = match i {
                    0 => 0.11 + 0.20 * lift.max(0.0) - 0.08 * (-lift).max(0.0),
                    1 => 0.11 + 0.20 * (-lift).max(0.0) - 0.08 * lift.max(0.0),
                    _ => 0.11,
                };
                add((z, n), p.n * share, p.kelvin);
                left -= p.n * share;
            }
            add((z, k), left, p.kelvin);
        }
        self.wild.gases.cells = new;
        for (k, c) in dust {
            let at = Cell { chunk: k.0, xyz: k.1 }.center(chunks.grid);
            let v = -at.normalize() * 1.2 + self.wild.ball() * 0.3;
            self.wild.spark(at, v, 0.8, 0.0, 0.05, c);
        }
    }

    fn burn_gas(&mut self, chunks: &ChunkStreamer) {
        let grid = chunks.grid;
        let sparks = std::mem::take(&mut self.wild.gases.sparks);
        let was = std::mem::take(&mut self.wild.gases.lit);
        let center = |k: &Key| Cell { chunk: k.0, xyz: k.1 }.center(grid);
        let fuels: Vec<((u8, Key), Puff)> = self.wild.gases.cells.iter().filter(|(c, p)| p.n > LEAN && element(c.0).burns()).map(|(c, p)| (*c, *p)).collect();
        let (mut heat, mut middle, mut lit) = (0.0, DVec3::ZERO, HashSet::new());
        for (c, p) in &fuels {
            let (g, k) = (element(c.0), c.1);
            if self.environment.airless && !self.wild.gases.feeds(&k) {
                continue;
            }
            let at = center(&k);
            let front = was.contains(&k) || SIDES.iter().any(|d| was.contains(&grid.offset(k.0, k.1, *d)));
            let hot = g.has(arsenal::AIR_LIT) || p.kelvin > 900.0 || self.wild.gases.cells.contains_key(&(9, k));
            let fire = SIDES.iter().chain(&[[0; 3]]).any(|d| self.wild.fires.contains(&grid.offset(k.0, k.1, *d)));
            if !(front || hot || fire || sparks.iter().any(|(s, r)| s.distance(at) < *r)) {
                continue;
            }
            self.wild.gases.cells.remove(c);
            lit.insert(k);
            // Hydrogen gives more heat per litre than a metal vapour that cools.
            let e = p.n.min(1.5) * if g.has(arsenal::AIR_LIT) { 0.35 } else { 1.0 };
            heat += e;
            middle += at * e;
            self.wild.spark(at, self.wild_drift(at), 0.5, FLAME, 1.0, g.flame);
            if lit.len() % 12 == 1 {
                self.wild.lights.push((at, g.flame, 6.0));
            }
            for d in SIDES {
                let n = grid.offset(k.0, k.1, d);
                // shortcut: sulfur counts as of a volcano, mark each cloud if canisters of it should burn houses.
                self.set_alight(chunks, n, [1.0, 0.55, 0.16], false, c.0 == 16);
            }
            if at.distance(self.astronaut) < 1.6 {
                self.suffer(8.0 * e, Some(0));
            }
        }
        self.wild.gases.lit = lit;
        if heat > 14.0 {
            // Much at once is no flame but a blow.
            let at = middle / heat;
            let wide = (heat.cbrt() * 5.0).min(40.0);
            if let Some(sound) = self.sound_at(&[crate::audio::mix::Clip::File("ambience/thunder.ogg")], 0.9, at, wide * 10.0) {
                self.sounds.push(sound);
            }
            let d = self.astronaut.distance(at);
            self.camera_kick = self.camera_kick.max((1.0 - d / (wide * 2.0)).clamp(0.0, 1.0));
            self.suffer(heat * (1.0 - d / wide).max(0.0), None);
            self.wild.lights.push((at, [1.0, 0.7, 0.4], 60.0));
            self.biosphere.bang = Some((at, wide * 4.0));
        }
    }

    fn wild_drift(&self, at: DVec3) -> DVec3 {
        at.normalize() * 1.5 + self.wild.ball()
    }

    fn breathe_gas(&mut self, dt: f64, chunks: &ChunkStreamer) {
        if self.mode != Mode::Foot {
            return;
        }
        let here = self.wild.gases.at(chunks.grid.cell(self.eye_position()));
        for (g, p) in here {
            if p.n < 0.01 {
                continue;
            }
            if self.wild.gases.told.insert(g.z) {
                self.chat.print(format!("{}: {}", g.name, arsenal::note(arsenal::GAS_BASE + u16::from(g.z)).unwrap_or_default()));
            }
            let n = p.n.min(1.0);
            if g.z == 8 {
                self.environment.oxygen = (self.environment.oxygen + 12.0 * n * dt).min(100.0);
            } else if n > 0.3 && !self.inventory.creative {
                // It takes the place of the air that the suit draws in.
                self.environment.oxygen = (self.environment.oxygen - 6.0 * n * dt).max(0.0);
            }
            if g.has(arsenal::TOXIC) {
                self.suffer(16.0 * n * dt, Some(1));
            }
            if g.has(arsenal::RADIOACTIVE) && !self.inventory.creative {
                self.environment.dose_msv += 12.0 * n * dt;
            }
            if p.kelvin > 380.0 {
                self.suffer((p.kelvin - 350.0).min(1500.0) * 0.02 * n.max(0.1) * dt, Some(0));
            } else if p.kelvin < 200.0 {
                self.suffer(6.0 * n * dt, Some(0));
            }
        }
    }

    fn show_gas(&mut self, dt: f64, chunks: &ChunkStreamer) {
        let here = self.astronaut;
        let n = self.wild.gases.cells.len() as f64;
        let share = (34.0 * (dt * 60.0).min(2.0) / n).min(0.25);
        let salt = self.wild.roll();
        let mut shown = Vec::new();
        for (i, ((z, k), p)) in self.wild.gases.cells.iter().enumerate() {
            // A fresh, cheap choice of cells every frame.
            if (i as f64 * 0.618_034 + salt).fract() < share && p.n > 0.01 {
                shown.push((*z, Cell { chunk: k.0, xyz: k.1 }.center(chunks.grid), *p));
            }
        }
        for (z, at, p) in shown {
            if at.distance_squared(here) > 90.0 * 90.0 {
                continue;
            }
            let g = element(z);
            let (c, thick) = g.tint(p.kelvin);
            let lift = (1.0 - g.density(p.kelvin)).clamp(-1.0, 1.0);
            let v = at.normalize() * lift * 0.8 + self.wild.ball() * 0.25;
            let size = 0.5 + (p.n.min(1.0) as f32 * thick).sqrt() * 0.7;
            let at = at + self.wild.ball() * 0.5;
            self.wild.spark(at, v, 1.6, if p.kelvin > 800.0 { super::blast::CLOUD } else { VAPOUR }, size, c);
        }
        // Noble gases glow where a fire or a storm excites them; hot vapour always does.
        if let Some(((z, k), p)) = self.wild.gases.cells.iter().filter(|(_, p)| p.kelvin > 900.0).max_by(|a, b| a.1.n.total_cmp(&b.1.n)) {
            self.wild.lights.push((Cell { chunk: k.0, xyz: k.1 }.center(chunks.grid), element(*z).tint(p.kelvin).0, 3.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::blast::tests::slab, *};
    use crate::voxel::block::Voxel;

    /// Mean height over the ground and total left, after so many seconds.
    fn let_out(z: u8, seconds: f64) -> (f64, f64, usize) {
        let (mut g, mut s, top) = slab(Voxel::BASALT);
        g.environment.temperature_k = 293.0;
        g.environment.airless = false;
        let up = top.normalize();
        g.astronaut += up * 60.0;
        g.wild.gases.pour(&s, top + up * 6.5, z, 40.0);
        for _ in 0..(seconds / STEP_S) as u32 {
            g.tick_gas(STEP_S, &mut s);
            g.wild.sparks.clear();
        }
        let cells = &g.wild.gases.cells;
        let all: f64 = cells.values().map(|p| p.n).sum();
        let high: f64 = cells.iter().map(|((_, k), p)| (Cell { chunk: k.0, xyz: k.1 }.center(s.grid).length() - top.length()) * p.n).sum();
        (high / all.max(1e-9), all, cells.len())
    }

    #[test]
    fn hydrogen_rises_chlorine_sinks_and_iron_falls_as_dust() {
        let (h2, cl2, fe) = (let_out(1, 4.0), let_out(17, 4.0), let_out(26, 9.0));
        println!("GAS H2 {h2:?} Cl2 {cl2:?} Fe {fe:?}");
        assert!(h2.0 > 9.0 && cl2.0 < 4.0);
        assert!(h2.1 > 15.0 && cl2.1 > 15.0 && fe.1 < 1.0);
        for z in 1..=118 {
            assert!(let_out(z, 1.0).2 <= MAX_CELLS * 2);
        }
    }

    #[test]
    fn a_spark_burns_hydrogen_but_not_helium_and_sodium_needs_none() {
        for (z, spark, burns) in [(1, true, true), (1, false, false), (2, true, false), (11, false, true)] {
            let (mut g, mut s, top) = slab(Voxel::BASALT);
            g.environment.airless = false;
            g.environment.temperature_k = 293.0;
            let at = top + top.normalize() * 1.5;
            g.wild.gases.pour(&s, at, z, 6.0);
            for _ in 0..6 {
                g.tick_gas(STEP_S, &mut s);
            }
            if spark {
                g.wild.gases.spark_at(at, 2.0);
            }
            for _ in 0..8 {
                g.tick_gas(STEP_S, &mut s);
            }
            let left: f64 = g.wild.gases.cells.values().map(|p| p.n).sum();
            assert_eq!(left < 2.5, burns, "{z} {spark}: {left}");
        }
    }
}
