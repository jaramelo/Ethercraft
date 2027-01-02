//! Fire that eats what can burn and passes to what is near: up faster than
//! down, with the wind, never where there is no air, and less in the rain.
use super::{blast::{Key, FLAME, SMOKE}, *};
use crate::{
    simulation::{environment::Weather, turf},
    universe::vegetation::{BARK, FOLIAGE},
    voxel::{block::Voxel, interaction::Cell, streamer::ChunkStreamer},
};
use std::collections::HashMap;

const STEP_S: f64 = 0.25;
pub const MAX_FLAMES: usize = 900;
/// Flames and smoke drawn per frame.
const FLAMES_A_FRAME: usize = 70;
const SEEN_M: f64 = 110.0;

struct Flame {
    left: f64,
    color: [f32; 3],
    /// Burns on top of the block and leaves it as it was.
    gel: bool,
    /// Lit by nature: it spares what somebody built.
    wild: bool,
}

#[derive(Default)]
pub struct Fires {
    burning: HashMap<Key, Flame>,
    clock: f64,
    /// Rays of a lighter: from, towards.
    pub asked: Vec<(DVec3, DVec3)>,
    /// Places put out: middle and radius.
    pub doused: Vec<(DVec3, f64)>,
    /// Burning drops still to fall: middle, radius, how many, gel, wild.
    rains: Vec<(DVec3, f64, u32, bool, bool)>,
}

impl Fires {
    pub fn rain(&mut self, at: DVec3, radius: f64, drops: u32, gel: bool, wild: bool) {
        self.rains.push((at, radius, drops, gel, wild));
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.burning.len()
    }

    pub fn contains(&self, k: &Key) -> bool {
        self.burning.contains_key(k)
    }
}

/// Seconds it burns and how easily it catches, 0..=1.
pub fn fuel(id: u16) -> Option<(f64, f64)> {
    thread_local!(static KNOWN: std::cell::RefCell<HashMap<u16, Option<(f64, f64)>>> = Default::default());
    KNOWN.with(|k| *k.borrow_mut().entry(id).or_insert_with(|| {
        if turf::is_grass(id) {
            return Some((3.0, 0.35));
        }
        match id {
            0 => None,
            FOLIAGE | crate::rendering::building_blocks::PARASITE_LEAVES => Some((4.0, 0.9)),
            BARK | crate::rendering::building_blocks::HOLLOW_TRUNK => Some((16.0, 0.45)),
            crate::voxel::block::PLANKS | crate::voxel::block::FENCE | crate::voxel::block::DOOR | crate::voxel::block::BOOKSHELF => Some((12.0, 0.6)),
            6 => Some((40.0, 0.12)),
            _ if super::blast::blast_proof(id) => None,
            _ => match crate::items::definition(id)?.category {
                "Construção · Madeira" => Some((12.0, 0.6)),
                "Construção · Tecido" => Some((5.0, 0.85)),
                "Construção · Arte" => Some((6.0, 0.7)),
                "Vegetação" => Some((5.0, 0.8)),
                _ => None,
            },
        }
    }))
}

fn block(chunks: &ChunkStreamer, k: &Key) -> Option<Voxel> {
    chunks.chunks.get(&k.0).map(|c| c.get(k.1[0].into(), k.1[1].into(), k.1[2].into()))
}

impl Game {
    /// Sets one block on fire, if it can burn here.
    pub fn ignite(&mut self, chunks: &ChunkStreamer, k: Key, color: [f32; 3]) -> bool {
        self.set_alight(chunks, k, color, false, false)
    }

    pub(super) fn set_alight(&mut self, chunks: &ChunkStreamer, k: Key, color: [f32; 3], gel: bool, wild: bool) -> bool {
        if self.wild.fires.burning.len() >= MAX_FLAMES || self.wild.fires.contains(&k) || self.wild.pending.get(&k.0).is_some_and(|p| p.iter().any(|c| c.0 == k.1)) {
            return false;
        }
        let Some(v) = block(chunks, &k) else { return false };
        let (seconds, gel) = match fuel(v.id) {
            Some((s, _)) => (s, false),
            None if gel && v.is_solid() => (9.0, true),
            None => return false,
        };
        // Something open beside it, for the air to come in.
        let open = [[0, 0, 1], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, -1]].iter().any(|d| block(chunks, &chunks.grid.offset(k.0, k.1, *d)).is_some_and(|v| !v.is_solid() && !v.is_liquid() || v.is_see_through()));
        let breathes = !self.environment.airless || self.wild.gases.feeds(&k);
        if !open || !breathes || wild && self.touched(chunks, &k) {
            return false;
        }
        self.wild.fires.burning.insert(k, Flame { left: seconds * (0.7 + 0.6 * self.wild.roll()), color, gel, wild });
        true
    }

    pub(super) fn tick_fire(&mut self, dt: f64, chunks: &ChunkStreamer) {
        for (from, ahead) in std::mem::take(&mut self.wild.fires.asked) {
            if let Some(hit) = crate::voxel::interaction::raycast(from, ahead, chunks, 6.0) {
                if !self.ignite(chunks, (hit.cell.chunk, hit.cell.xyz), [1.0, 0.55, 0.16]) && fuel(hit.block.id).is_none() {
                    self.chat.print("Isso não pega fogo.".to_owned());
                }
            }
            self.wild.gases.spark_at(from + ahead * 1.5, 1.5);
            for k in 1..10 {
                let v = ahead * 6.0 + self.wild.ball();
                self.wild.spark(from + ahead * 0.1 * f64::from(k), v, 0.35, FLAME, 0.14, [1.0, 0.55, 0.16]);
            }
        }
        for (at, r) in std::mem::take(&mut self.wild.fires.doused) {
            let grid = chunks.grid;
            self.wild.fires.burning.retain(|k, _| Cell { chunk: k.0, xyz: k.1 }.center(grid).distance(at) > r);
        }
        let mut rains = std::mem::take(&mut self.wild.fires.rains);
        for (at, r, left, gel, wild) in &mut rains {
            for _ in 0..(*left).min(40) {
                *left -= 1;
                let d = *at + self.wild.ball() * *r;
                // Down to what lies under it.
                let up = d.normalize();
                if let Some(h) = crate::voxel::interaction::raycast(d + up * *r * 0.5, -up, chunks, *r * 1.5 + 4.0) {
                    self.set_alight(chunks, (h.cell.chunk, h.cell.xyz), [1.0, 0.5, 0.14], *gel, *wild);
                }
            }
        }
        rains.retain(|r| r.2 > 0);
        self.wild.fires.rains.extend(rains);
        if self.wild.fires.burning.is_empty() {
            return;
        }
        self.show_fire(dt, chunks);
        self.wild.fires.clock += dt;
        if self.wild.fires.clock < STEP_S {
            return;
        }
        self.wild.fires.clock = 0.0;
        self.spread_fire(chunks);
    }

    fn spread_fire(&mut self, chunks: &ChunkStreamer) {
        use Weather as W;
        let wet = !self.environment.airless && matches!(self.environment.weather, W::Rain | W::AcidRain | W::ElectricStorm);
        let grid = chunks.grid;
        let mut burning = std::mem::take(&mut self.wild.fires.burning);
        let mut catch = Vec::new();
        burning.retain(|k, f| {
            let Some(v) = block(chunks, k).filter(|v| f.gel && v.is_solid() || fuel(v.id).is_some()) else { return false };
            // Water beside it puts it out; rain only now and then.
            let near = |d: [i32; 3]| grid.offset(k.0, k.1, d);
            if [[0, 0, 1], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0]].iter().any(|d| block(chunks, &near(*d)).is_some_and(|v| v.is_liquid())) || wet && self.wild.roll() < 0.10 {
                return false;
            }
            f.left -= STEP_S;
            // Three tries a step: near, and up rather than down.
            for _ in 0..3 {
                let d = [(self.wild.roll() * 3.0) as i32 - 1, (self.wild.roll() * 3.0) as i32 - 1, (self.wild.roll() * 4.0) as i32 - 1];
                let n = near(d);
                if let Some((_, ease)) = block(chunks, &n).and_then(|v| fuel(v.id)) {
                    let k = ease * if d[2] > 0 { 0.5 } else { 0.28 } * if wet { 0.35 } else { 1.0 };
                    if self.wild.roll() < k {
                        catch.push((n, f.color, f.wild));
                    }
                }
            }
            if f.left > 0.0 {
                return true;
            }
            if f.gel {
                return false;
            }
            let id = if turf::is_grass(v.id) { turf::soil_of(v.id) } else { 0 };
            self.wild.pending.entry(k.0).or_default().push((k.1, if id == 0 { Voxel::AIR } else { Voxel { id, orientation: 0, state_data: 0 } }));
            if v.id == BARK && self.wild.roll() < 0.15 {
                let p = Cell { chunk: k.0, xyz: k.1 }.center(grid);
                self.drops.spawn(crate::tools::COAL_LUMP, 1, p, p.normalize());
            }
            false
        });
        self.wild.fires.burning.extend(burning);
        for (k, color, wild) in catch {
            self.set_alight(chunks, k, color, false, wild);
        }
    }

    /// Flames, smoke, sparks and light of this frame, and who gets burnt.
    fn show_fire(&mut self, dt: f64, chunks: &ChunkStreamer) {
        let grid = chunks.grid;
        let (here, feet) = (self.astronaut, self.feet());
        let near: Vec<(DVec3, [f32; 3])> = self.wild.fires.burning.iter().map(|(k, f)| (Cell { chunk: k.0, xyz: k.1 }.center(grid), f.color)).filter(|(p, _)| p.distance_squared(here) < SEEN_M * SEEN_M).collect();
        if near.is_empty() {
            return;
        }
        // One light for every six-metre lump of fire.
        let mut lumps: HashMap<[i64; 3], (DVec3, [f32; 3], f32)> = HashMap::new();
        let mut touched = false;
        for (p, c) in &near {
            let l = lumps.entry([p.x, p.y, p.z].map(|v| (v / 6.0).floor() as i64)).or_insert((DVec3::ZERO, *c, 0.0));
            l.0 += *p;
            l.2 += 1.0;
            touched |= p.distance_squared(feet) < 1.5 || p.distance_squared(here) < 1.3;
        }
        let t = self.environment.time_s;
        self.wild.lights.extend(lumps.into_values().map(|(sum, c, n)| {
            let at = sum / f64::from(n);
            let waver = 0.82 + 0.12 * (t * 9.0 + at.x).sin() + 0.06 * (t * 23.0 + at.y).sin();
            (at + at.normalize() * 1.2, c, (1.6 + n.min(20.0) * 0.5) * waver as f32)
        }));
        let share = (FLAMES_A_FRAME as f64 * (dt * 60.0).min(2.0) / near.len() as f64).min(0.6);
        for (p, c) in &near {
            if self.wild.roll() >= share {
                continue;
            }
            let up = p.normalize();
            let at = *p + self.wild.ball() * 0.55 + up * 0.35;
            let v = up * (1.4 + self.wild.roll() * 1.6) + self.wild.ball() * 0.35;
            self.wild.spark(at, v, 0.55 + self.wild.roll() as f32 * 0.5, FLAME, 0.55, *c);
            let other = self.wild.roll();
            if other < 0.16 {
                self.wild.spark(at + up * 1.4, up * 1.8 + self.wild.ball() * 0.4, 3.0 + self.wild.roll() as f32 * 2.5, SMOKE, 0.9, [0.10, 0.10, 0.11]);
            } else if other < 0.30 {
                self.wild.spark(at, up * 2.0, 1.6, 11.0, 0.05, [1.0, 0.6, 0.2]);
            }
        }
        if touched {
            self.suffer(14.0 * dt, Some(0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::blast::tests::slab, *};

    fn wall(s: &mut ChunkStreamer, top: DVec3, id: u16) -> Vec<Key> {
        let foot = s.grid.cell(top + top.normalize() * 0.5);
        let keys: Vec<Key> = (0..8).flat_map(|x| (0..4).map(move |z| [x, 0, z])).map(|d| s.grid.offset(foot.0, foot.1, d)).collect();
        s.edit_many(&keys.iter().map(|k| (k.0, k.1, Voxel { id, orientation: 0, state_data: 0 })).collect::<Vec<_>>()).unwrap();
        keys
    }

    #[test]
    fn a_wooden_wall_burns_down_and_a_stone_one_does_not() {
        // Where a fire dies out is chance: several fires are counted.
        let mut left = Vec::new();
        for start in 0..8 {
            let (mut g, mut s, top) = slab(Voxel::BASALT);
            g.environment.airless = false;
            g.environment.weather = Weather::Clear;
            let keys = wall(&mut s, top, crate::voxel::block::PLANKS);
            for _ in 0..start {
                g.wild.roll();
            }
            assert!(g.ignite(&s, keys[start * 4], [1.0; 3]));
            for _ in 0..1800 {
                g.tick_wild(0.05, &mut s);
                g.wild.sparks.clear();
            }
            assert!(g.wild.fires.len() == 0 && g.wild.pending.is_empty());
            left.push(keys.iter().filter(|k| block(&s, k).unwrap().is_solid()).count());
        }
        println!("FIRE left of 32: {left:?}");
        assert!(left.iter().sum::<usize>() < 8 * 8 && left.iter().all(|n| *n < 20), "{left:?}");
        let (mut g, mut s, top) = slab(Voxel::BASALT);
        g.environment.airless = false;
        let keys = wall(&mut s, top, Voxel::BASALT.id);
        assert!(!g.ignite(&s, keys[0], [1.0; 3]));
    }

    #[test]
    fn no_air_no_fire_and_the_extinguisher_works() {
        let (mut g, mut s, top) = slab(Voxel::BASALT);
        let keys = wall(&mut s, top, FOLIAGE);
        g.environment.airless = true;
        assert!(!g.ignite(&s, keys[0], [1.0; 3]));
        g.environment.airless = false;
        g.environment.weather = Weather::Clear;
        assert!(g.ignite(&s, keys[0], [1.0; 3]));
        g.wild.fires.doused.push((top, 20.0));
        g.tick_fire(0.05, &s);
        assert_eq!(g.wild.fires.len(), 0);
    }
}
