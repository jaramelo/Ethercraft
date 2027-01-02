//! What somebody built stands on the land. When a block that held it goes, the
//! part left with nothing under it comes down in one piece. Natural ground,
//! trees and ruins never fall, nor what already floated before the blow.
use super::*;
use crate::voxel::{block::Voxel, chunk::ChunkPos, interaction::Cell, streamer::ChunkStreamer};
use std::collections::{BinaryHeap, HashMap, HashSet};

/// shortcut: bigger buildings count as held, raise it if castles should fall.
const MAX_PART: usize = 1500;
const MAX_DROP: i32 = 64;
/// Glass does not survive a fall from this high.
const SHATTER: i32 = 3;
const SIDES: [[i32; 3]; 6] = [[0, 0, -1], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1]];

type Key = (ChunkPos, [u8; 3]);

fn get(chunks: &ChunkStreamer, at: Key) -> Option<Voxel> {
    chunks.chunks.get(&at.0).map(|c| c.get(at.1[0].into(), at.1[1].into(), at.1[2].into()))
}

fn part_of_building(v: Voxel) -> bool {
    v != Voxel::AIR && !v.is_liquid()
}

/// Things that keep something inside or are known by their place.
fn rooted(id: u16) -> bool {
    use crate::rendering::building_blocks::{HIVE, MUSHROOM_BED};
    crate::tools::is_station(id)
        || crate::compendium::in_range(id)
        || matches!(id, crate::voxel::block::CROP | HIVE | MUSHROOM_BED)
        || id != crate::voxel::block::DOOR && crate::items::definition(id).is_none_or(|d| !["Construção", "Luz", "Rochas", "Minérios", "Substratos", "Vegetação", "Biomassa", "Solos"].iter().any(|c| d.category.starts_with(c)))
}

/// A part of a building on its way down.
pub struct Fall {
    part: Vec<(Key, Voxel)>,
    landed: HashMap<Key, Voxel>,
    drop: i32,
    age: f64,
    /// Metres fallen so far.
    pub down: f64,
    /// Middles of its blocks before the fall.
    pub blocks: Vec<(DVec3, Voxel)>,
}

enum Held {
    Yes,
    /// Hangs in the air; these are its cells.
    No(Vec<(Key, Voxel)>),
}

impl Game {
    /// Looks for the ground from one cell of a building, lowest cells first.
    fn held(&self, chunks: &ChunkStreamer, start: Key) -> Held {
        let level = |k: &Key| k.0.z * crate::voxel::chunk::CHUNK_SIZE as i64 + i64::from(k.1[2]);
        let mut seen = HashSet::from([start]);
        let mut next = BinaryHeap::from([(-level(&start), seen.len())]);
        let mut keys = vec![start];
        let mut cells = Vec::new();
        while let Some((_, n)) = next.pop() {
            let at = keys[n - 1];
            // Land that is not loaded may well hold it.
            let Some(v) = get(chunks, at) else { return Held::Yes };
            let center = Cell { chunk: at.0, xyz: at.1 }.center(chunks.grid);
            if rooted(v.id) || cells.len() >= MAX_PART || self.natural(chunks, center).is_some() {
                return Held::Yes;
            }
            cells.push((at, v));
            for d in SIDES {
                let k = chunks.grid.offset(at.0, at.1, d);
                if get(chunks, k).is_none_or(part_of_building) && seen.insert(k) {
                    keys.push(k);
                    next.push((-level(&k), keys.len()));
                }
            }
        }
        Held::No(cells)
    }

    /// After `gone` was taken away: drops what it held. Returns the blocks that fell.
    pub(super) fn collapse(&mut self, chunks: &mut ChunkStreamer, gone: &[Cell]) -> usize {
        if self.inventory.creative {
            return 0;
        }
        let mut known: HashSet<Key> = HashSet::new();
        let (mut ground, mut loose) = (false, Vec::new());
        for cell in gone {
            for d in SIDES {
                let k = chunks.grid.offset(cell.chunk, cell.xyz, d);
                if known.contains(&k) || !get(chunks, k).is_some_and(part_of_building) {
                    continue;
                }
                match self.held(chunks, k) {
                    Held::Yes => {
                        ground = true;
                        known.insert(k);
                    }
                    Held::No(cells) => {
                        known.extend(cells.iter().map(|c| c.0));
                        // A planted tree is felled like the others, not dropped.
                        if cells.iter().any(|c| c.1.id == crate::universe::vegetation::FOLIAGE) {
                            continue;
                        }
                        loose.push(cells);
                    }
                }
            }
        }
        // With no side on the ground it was floating already: leave it there.
        if !ground {
            return 0;
        }
        loose.into_iter().map(|part| self.drop_part(chunks, part)).sum()
    }

    fn drop_part(&mut self, chunks: &mut ChunkStreamer, part: Vec<(Key, Voxel)>) -> usize {
        let own: HashSet<Key> = part.iter().map(|c| c.0).collect();
        let grid = chunks.grid;
        let under = |k: Key, n: i32| grid.offset(k.0, k.1, [0, 0, -n]);
        // Room under the lowest cell of each column.
        let mut drop = MAX_DROP;
        for (k, _) in part.iter().filter(|c| !own.contains(&under(c.0, 1))) {
            let free = (1..=drop).take_while(|n| {
                let below = under(*k, *n);
                own.contains(&below) || get(chunks, below).is_some_and(|v| !part_of_building(v))
            });
            drop = drop.min(free.count() as i32);
        }
        if drop == 0 || drop == MAX_DROP {
            return 0;
        }
        let breaks = |v: &Voxel| drop >= SHATTER && v.is_see_through() && v.is_solid();
        let landed: HashMap<Key, Voxel> = part.iter().filter(|(_, v)| !breaks(v)).map(|(k, v)| (under(*k, drop), *v)).collect();
        let edits = |from: &mut dyn Iterator<Item = (Key, Voxel)>| from.map(|(k, v)| (k.0, k.1, v)).collect::<Vec<_>>();
        // On disk it lands at once: leaving the game in mid-fall loses nothing.
        if let Some(store) = &chunks.store {
            let mut by_chunk: HashMap<ChunkPos, Vec<([u8; 3], Voxel)>> = HashMap::new();
            for (k, v) in &landed {
                by_chunk.entry(k.0).or_default().push((k.1, *v));
            }
            if by_chunk.iter().any(|(pos, cells)| store.edit_many(self.planet.seed, *pos, cells).is_err()) {
                return 0;
            }
        }
        let empty = edits(&mut own.iter().filter(|k| !landed.contains_key(k)).map(|k| (*k, Voxel::AIR)));
        let gone = edits(&mut own.iter().filter(|k| landed.contains_key(k)).map(|k| (*k, Voxel::AIR)));
        if chunks.edit_many(&empty).is_err() {
            return 0;
        }
        // Cells it leaves and fills again are cleared on screen only.
        chunks.show_many(&gone);
        let center = |k: Key| Cell { chunk: k.0, xyz: k.1 }.center(grid);
        let (n, blocks) = (part.len(), part.iter().map(|(k, v)| (center(*k), *v)).collect());
        self.sounds.push(crate::audio::Sfx::Dug(crate::audio::mix::surface_of(part[0].1.id)));
        self.wild.falls.push(Fall { part, landed, drop, age: 0.0, down: 0.0, blocks });
        n
    }

    pub(super) fn tick_falls(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        let g = self.player_gravity().max(0.5);
        let mut falls = std::mem::take(&mut self.wild.falls);
        for f in &mut falls {
            f.age += dt;
            f.down = (0.5 * g * f.age * f.age).min(f64::from(f.drop));
        }
        let (there, still): (Vec<Fall>, Vec<Fall>) = falls.into_iter().partition(|f| f.down >= f64::from(f.drop));
        self.wild.falls.extend(still);
        there.into_iter().map(|f| self.touch_down(chunks, f)).sum()
    }

    fn touch_down(&mut self, chunks: &mut ChunkStreamer, f: Fall) -> usize {
        let Fall { part, landed, drop, .. } = f;
        let own: HashSet<Key> = part.iter().map(|c| c.0).collect();
        let grid = chunks.grid;
        let under = |k: Key, n: i32| grid.offset(k.0, k.1, [0, 0, -n]);
        let breaks = |v: &Voxel| drop >= SHATTER && v.is_see_through() && v.is_solid();
        let down: Vec<_> = landed.iter().map(|(k, v)| (k.0, k.1, *v)).collect();
        if chunks.edit_many(&down).is_err() {
            return 0;
        }
        let at = |k: Key| Cell { chunk: k.0, xyz: k.1 }.center(grid);
        for (k, v) in part.iter().filter(|(_, v)| breaks(v)) {
            let p = at(under(*k, drop)) + at(*k).normalize();
            self.drops.spawn(v.id, 1, p, p.normalize() * 2.0);
        }
        let middle = at(part[part.len() / 2].0);
        for (k, _) in part.iter().step_by(part.len().div_ceil(8)) {
            self.feedback_bursts.push((at(under(*k, drop)), [0.62, 0.58, 0.52]));
        }
        self.sounds.push(crate::audio::Sfx::Dug(crate::audio::mix::surface_of(part[0].1.id)));
        for (k, _) in part.iter().step_by(part.len().div_ceil(30)) {
            let v = self.wild.ball() * 2.5;
            self.wild.spark(at(under(*k, drop)), v, 2.0, super::blast::SMOKE, 1.1, [0.55, 0.50, 0.44]);
        }
        self.biosphere.bang = Some((middle, 20.0 + part.len() as f64 * 0.2));
        self.crush(&landed, &own, drop, grid);
        self.chat.print(format!("Desabou: {} blocos sem apoio caíram {drop} m.", part.len()));
        part.len()
    }

    /// Hurts who stood below and lifts the astronaut out of the rubble.
    fn crush(&mut self, landed: &HashMap<Key, Voxel>, own: &HashSet<Key>, drop: i32, grid: crate::voxel::cubesphere::Grid) {
        let key = |p: DVec3| {
            let c = Cell::at(grid, p);
            (c.chunk, c.xyz)
        };
        let blow = (4.0 + 3.0 * f64::from(drop)).min(60.0);
        let hit = |p: DVec3| {
            let k = key(p);
            (0..=drop).any(|n| own.contains(&grid.offset(k.0, k.1, [0, 0, n])))
        };
        for i in (0..self.enemies.items.len()).rev() {
            let p = self.enemies.items[i].position;
            if hit(p + p.normalize() * 0.5) {
                self.strike(i, blow, false, 2.0);
            }
        }
        for i in 0..self.biosphere.animals.len() {
            let a = &self.biosphere.animals[i];
            if a.active && !a.motion.dead() && a.motion.remote.is_none() && hit(a.position + a.position.normalize() * 0.3) {
                self.wound_animal(i, blow, DVec3::ZERO);
            }
        }
        if self.mode != Mode::Foot {
            return;
        }
        let up = self.astronaut.normalize();
        // Standing on the part is a ride down, not a blow on the head.
        let on_it = own.contains(&key(self.astronaut - up * (crate::core::player::PLAYER_TORSO_HEIGHT_M + 0.4)));
        if !on_it && hit(self.astronaut) {
            self.suffer(blow, None);
            self.chat.print("Os destroços acertaram você.".to_owned());
        }
        let inside = |p: DVec3| [-0.8, 0.0, 0.7].iter().any(|h| landed.get(&key(p + up * *h)).is_some_and(|v| v.is_solid()));
        for _ in 0..MAX_DROP {
            if !inside(self.astronaut) {
                break;
            }
            self.astronaut += up;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plate on a pillar: `high` cells of iron under a 3x3 roof.
    fn tower(high: i32, roof: Voxel) -> (Game, ChunkStreamer, Vec<Key>) {
        let mut g = Game::new(Planet::generate(12, 0), 42);
        g.mode = Mode::Foot;
        let mut s = ChunkStreamer::new(g.planet.seed, 2, g.planet.radius_m, None);
        let up = g.astronaut.normalize();
        for pos in s.arrival_set(g.astronaut) {
            let c = crate::voxel::chunk::ChunkData::generate(pos, &g.generator, g.planet.radius_m);
            s.seed([(pos, c)]);
        }
        let floor = s.ground_below(up, g.astronaut.length() + 6.0, &g.generator, g.planet.radius_m);
        let foot = Cell::at(s.grid, up * (floor + 0.5));
        let k = |d: [i32; 3]| s.grid.offset(foot.chunk, foot.xyz, d);
        let pillar: Vec<Key> = (0..high).map(|n| k([0, 0, n])).collect();
        let plate: Vec<Key> = (-1..=1).flat_map(|a| (-1..=1).map(move |b| [a, b, high])).map(k).collect();
        g.astronaut += up * 200.0;
        for p in &pillar {
            s.edit(p.0, p.1, Voxel::TITANIUM_PLATE).unwrap();
        }
        for p in &plate {
            s.edit(p.0, p.1, roof).unwrap();
        }
        (g, s, [pillar, plate].concat())
    }

    fn take(g: &mut Game, s: &mut ChunkStreamer, k: Key) -> usize {
        s.edit(k.0, k.1, Voxel::AIR).unwrap();
        let n = g.collapse(s, &[Cell { chunk: k.0, xyz: k.1 }]);
        for _ in 0..200 {
            g.tick_falls(0.05, s);
        }
        assert!(g.wild.falls.is_empty());
        n
    }

    fn count(s: &ChunkStreamer, v: Voxel) -> usize {
        s.chunks.values().map(|c| c.voxels().iter().filter(|x| x.id == v.id).count()).sum()
    }

    #[test]
    fn without_its_pillar_the_roof_comes_down_whole() {
        let (mut g, mut s, k) = tower(4, Voxel::TITANIUM_PLATE);
        let before = count(&s, Voxel::TITANIUM_PLATE);
        assert_eq!(take(&mut g, &mut s, k[0]), 12);
        assert_eq!(count(&s, Voxel::TITANIUM_PLATE), before - 1, "nothing lost, nothing doubled");
        assert!(get(&s, k[0]).is_some_and(|v| v.id == Voxel::TITANIUM_PLATE.id));
    }

    #[test]
    fn what_floated_before_and_what_is_held_stay() {
        let (mut g, mut s, k) = tower(4, Voxel::TITANIUM_PLATE);
        assert_eq!(take(&mut g, &mut s, k[4]), 0, "a corner of the roof holds nothing");
        // Cut by an older game, without a fall.
        s.edit(k[0].0, k[0].1, Voxel::AIR).unwrap();
        assert_eq!(take(&mut g, &mut s, k[1]), 0);
        let (mut g, mut s, k) = tower(4, Voxel::TITANIUM_PLATE);
        g.inventory.creative = true;
        assert_eq!(take(&mut g, &mut s, k[0]), 0);
    }

    #[test]
    fn a_chest_on_top_keeps_everything_in_place() {
        let (mut g, mut s, k) = tower(3, Voxel::TITANIUM_PLATE);
        let top = s.grid.offset(k[3].0, k[3].1, [0, 0, 1]);
        s.edit(top.0, top.1, Voxel { id: crate::voxel::block::CHEST, orientation: 0, state_data: 0 }).unwrap();
        assert_eq!(take(&mut g, &mut s, k[0]), 0);
    }
}
