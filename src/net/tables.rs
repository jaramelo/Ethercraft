//! Shared state that is not a block: containers, crops, hives, picked plants
//! and livestock. Whatever differs from the last agreed copy is this player's
//! own doing (only one machine runs each thing) and is told to the others.
use super::proto::{Key, Row};
use crate::{game::Game, mothership_store::SavedTame};
use std::collections::{HashMap, HashSet};

/// Clocks run by themselves on every machine; only a jump is news.
const CLOCK_JUMP_S: f64 = 10.0;

#[derive(Default)]
pub struct Tables {
    known: HashMap<Key, Row>,
    /// Kept apart: thousands of plain ids.
    picked: HashSet<u64>,
    /// Changes sent and not yet seen back: until then, news about the same
    /// row is older than what this player already did.
    pending: HashMap<Key, u32>,
}

fn same(a: &Row, b: &Row, slow: bool) -> bool {
    match (a, b) {
        // Heat and progress change every step: the slow pass carries them.
        (Row::Station(a), Row::Station(b)) => if slow { a == b } else { a.slots == b.slots },
        (Row::Clock(a), Row::Clock(b)) => (a - b).abs() < CLOCK_JUMP_S && *a >= b - 1.0,
        (Row::Harvest, Row::Harvest) => true,
        (Row::Village(a), Row::Village(b)) => a == b,
        (Row::Tame(a), Row::Tame(b)) => {
            a.fed == b.fed && (a.growth - b.growth).abs() < 0.1 && a.product_in < b.product_in + 1.0 && a.cooldown < b.cooldown + 1.0
        }
        _ => false,
    }
}

impl Tables {
    /// The state both sides already agree on.
    pub fn agreed(game: &Game) -> Self {
        let mut t = Self::default();
        let _ = t.changes(game, true);
        t.pending.clear();
        t
    }

    /// Rows this player changed since the last call. `slow` also compares
    /// what changes by itself.
    pub fn changes(&mut self, game: &Game, slow: bool) -> Vec<(Key, Option<Row>)> {
        let mut out = Vec::new();
        let mut seen = HashSet::with_capacity(self.known.len());
        let mut check = |seen: &mut HashSet<Key>, known: &mut HashMap<Key, Row>, key: Key, row: &dyn Fn(Option<&Row>) -> Option<Row>| {
            seen.insert(key);
            if let Some(row) = row(known.get(&key)) {
                known.insert(key, row.clone());
                out.push((key, Some(row)));
            }
        };
        for (key, s) in &game.stations.map {
            check(&mut seen, &mut self.known, Key::Station(*key), &|old| {
                // Copied only when it did change.
                let fresh = match old {
                    Some(Row::Station(o)) => if slow { o != s } else { o.slots != s.slots },
                    _ => true,
                };
                fresh.then(|| Row::Station(s.clone()))
            });
        }
        let news = |now: Row| move |old: Option<&Row>| (!old.is_some_and(|o| same(&now, o, slow))).then(|| now.clone());
        for (key, age) in &game.crops {
            check(&mut seen, &mut self.known, Key::Crop(*key), &news(Row::Clock(*age)));
        }
        for (key, fill) in &game.producers {
            check(&mut seen, &mut self.known, Key::Producer(*key), &news(Row::Clock(*fill)));
        }
        for v in &game.progress.villages {
            check(&mut seen, &mut self.known, Key::Village(v.site), &news(Row::Village(v.clone())));
        }
        for tame in &game.livestock {
            let key = Key::Tame(tame.planet, tame.animal.spawn.id);
            let old = self.known.get(&key);
            // Finding the species back is slow: compare the live fields first.
            if let Some(Row::Tame(o)) = old {
                let now = SavedTame { fed: tame.fed, growth: tame.growth, product_in: tame.product_in, cooldown: tame.cooldown, ..o.clone() };
                if same(&Row::Tame(now.clone()), &Row::Tame(o.clone()), slow) {
                    // Its timers run down everywhere alike.
                    self.known.insert(key, Row::Tame(now));
                    seen.insert(key);
                    continue;
                }
            }
            if let Some(row) = SavedTame::of(tame) {
                check(&mut seen, &mut self.known, key, &|_| Some(Row::Tame(row.clone())));
            }
        }
        let gone: Vec<Key> = self.known.keys().filter(|k| !seen.contains(k)).copied().collect();
        for key in gone {
            self.known.remove(&key);
            out.push((key, None));
        }
        if slow || game.harvested.len() != self.picked.len() {
            out.extend(game.harvested.difference(&self.picked).map(|id| (Key::Harvest(*id), Some(Row::Harvest))));
            out.extend(self.picked.difference(&game.harvested).map(|id| (Key::Harvest(*id), None)));
            self.picked.clone_from(&game.harvested);
        }
        for (key, _) in &out {
            *self.pending.entry(*key).or_default() += 1;
        }
        out
    }

    /// The host has the last word: nothing of its own waits for an echo.
    pub fn settle(&mut self) {
        self.pending.clear();
    }

    /// News from the host. `mine` marks the echo of this player's own change.
    pub fn accept(&mut self, game: &mut Game, mine: bool, rows: &[(Key, Option<Row>)]) {
        for (key, row) in rows {
            if let Some(n) = self.pending.get_mut(key) {
                if mine {
                    *n -= 1;
                }
                if *n == 0 {
                    self.pending.remove(key);
                }
                continue;
            }
            if mine {
                continue;
            }
            self.apply(game, key, row.as_ref());
        }
    }

    fn apply(&mut self, game: &mut Game, key: &Key, row: Option<&Row>) {
        // A place this planet does not have would crash whoever looks it up.
        if let Key::Station(at) | Key::Crop(at) | Key::Producer(at) = key {
            let patches = crate::voxel::cubesphere::Grid::new(game.planet.radius_m).patch_count();
            if at.0 == game.planet.seed && crate::voxel::cubesphere::split(at.1.x).0 >= patches as usize {
                return;
            }
        }
        match (key, row) {
            (Key::Station(at), Some(Row::Station(s))) => drop(game.stations.map.insert(*at, s.clone())),
            (Key::Station(at), None) => {
                game.stations.map.remove(at);
                if game.open_station == Some(*at) {
                    game.open_station = None;
                    game.inventory_open = false;
                }
            }
            (Key::Crop(at), Some(Row::Clock(age))) => drop(game.crops.insert(*at, *age)),
            (Key::Crop(at), None) => drop(game.crops.remove(at)),
            (Key::Producer(at), Some(Row::Clock(t))) => drop(game.producers.insert(*at, *t)),
            (Key::Producer(at), None) => drop(game.producers.remove(at)),
            (Key::Harvest(id), Some(_)) => {
                game.harvested.insert(*id);
                self.picked.insert(*id);
                return;
            }
            (Key::Harvest(id), None) => {
                game.harvested.remove(id);
                self.picked.remove(id);
                return;
            }
            (Key::Tame(planet, id), Some(Row::Tame(t))) => {
                match game.livestock.iter_mut().find(|a| a.planet == *planet && a.animal.spawn.id == *id) {
                    Some(a) => (a.fed, a.cooldown, a.product_in, a.growth) = (t.fed, t.cooldown, t.product_in, t.growth.clamp(0.5, 1.0)),
                    None => {
                        // Tamed by somebody else: it is no longer wild here.
                        game.biosphere.animals.retain(|a| a.spawn.id != *id);
                        game.livestock.extend(t.back());
                    }
                }
            }
            (Key::Village(site), Some(Row::Village(v))) => {
                let mine = &mut game.progress.villages;
                match mine.iter_mut().find(|m| m.site == *site) {
                    Some(m) => *m = v.clone(),
                    None => mine.push(v.clone()),
                }
            }
            (Key::Village(site), None) => game.progress.villages.retain(|v| v.site != *site),
            (Key::Tame(planet, id), None) => game.livestock.retain(|a| a.planet != *planet || a.animal.spawn.id != *id),
            _ => return,
        }
        match row {
            Some(row) => drop(self.known.insert(*key, row.clone())),
            None => drop(self.known.remove(key)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inventory::Stack, stations::Station, universe::planet::Planet, voxel::{block::CHEST, chunk::ChunkPos}};

    fn game() -> Game {
        Game::new(Planet::generate(12, 0), 42)
    }

    #[test]
    fn only_real_changes_travel_and_an_old_echo_never_undoes_a_new_move() {
        let (mut host, mut guest) = (game(), game());
        let key = (host.planet.seed, ChunkPos::new(1, 2, 3), [4, 5, 6]);
        let chest = Key::Station(key);
        host.stations.map.insert(key, Station::new(CHEST));
        guest.stations.map.insert(key, Station::new(CHEST));
        host.crops.insert(key, 5.0);
        guest.crops.insert(key, 5.0);
        let (mut h, mut g) = (Tables::agreed(&host), Tables::agreed(&guest));
        guest.crops.insert(key, 7.0);
        assert!(g.changes(&guest, true).is_empty(), "a clock that merely ran is no news");
        let put = |game: &mut Game, slot: usize| game.stations.map.get_mut(&key).unwrap().slots[slot] = Stack { id: 1, count: 1, wear: 0 };
        put(&mut guest, 0);
        let first = g.changes(&guest, false);
        assert!(matches!(first[..], [(k, Some(_))] if k == chest));
        // The host hears it and answers while the guest already moved again.
        h.accept(&mut host, false, &first);
        assert!(h.changes(&host, true).is_empty(), "what was heard is not told again");
        put(&mut guest, 1);
        let second = g.changes(&guest, false);
        g.accept(&mut guest, true, &first);
        assert_eq!(guest.stations.map[&key].slots[1].count, 1, "the late echo changes nothing");
        // A third player's older change arrives before the second echo.
        g.accept(&mut guest, false, &first);
        assert_eq!(guest.stations.map[&key].slots[1].count, 1);
        h.accept(&mut host, false, &second);
        g.accept(&mut guest, true, &second);
        assert_eq!(host.stations.map[&key], guest.stations.map[&key]);
        // With nothing pending, news is taken; a removal too.
        host.stations.map.remove(&key);
        host.harvested.insert(77);
        let gone = h.changes(&host, true);
        g.accept(&mut guest, false, &gone);
        assert!(guest.stations.map.is_empty() && guest.harvested.contains(&77));
        assert!(g.changes(&guest, true).is_empty());
    }
}
