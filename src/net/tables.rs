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
        (Row::Creations(a), Row::Creations(b)) => a == b,
        (Row::Fauna(a), Row::Fauna(b)) => a == b,
        (Row::Stump(a), Row::Stump(b)) => a == b,
        (Row::Works(a), Row::Works(b)) => a == b,
        (Row::Sensor(a), Row::Sensor(b)) => a == b,
        (Row::Plot(a), Row::Plot(b)) => a == b,
        (Row::Reserve(a), Row::Reserve(b)) => a == b,
        (Row::Plague(a), Row::Plague(b)) => a == b,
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
        // First: tame animals of a made kind need the kind to exist.
        check(&mut seen, &mut self.known, Key::Creations, &|old| {
            let now = game.navigation.works();
            (!matches!(old, Some(Row::Creations(o)) if o == now)).then(|| Row::Creations(now.clone()))
        });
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
        for p in &game.progress.memory.patches {
            check(&mut seen, &mut self.known, Key::Fauna(p.planet, p.place), &news(Row::Fauna(p.clone())));
        }
        for s in &game.progress.memory.stumps {
            check(&mut seen, &mut self.known, Key::Stump(s.key), &news(Row::Stump(*s)));
        }
        for w in &game.progress.memory.works {
            check(&mut seen, &mut self.known, Key::Works(w.planet, w.site), &news(Row::Works(*w)));
        }
        for i in &game.progress.memory.instruments {
            check(&mut seen, &mut self.known, Key::Sensor(i.key), &news(Row::Sensor(*i)));
        }
        for r in &game.progress.memory.reserves {
            check(&mut seen, &mut self.known, Key::Reserve(r.key), &news(Row::Reserve(r.clone())));
        }
        for p in &game.progress.memory.plots {
            check(&mut seen, &mut self.known, Key::Plot(p.key), &news(Row::Plot(p.clone())));
        }
        for o in &game.progress.memory.plague.outbreaks {
            check(&mut seen, &mut self.known, Key::Plague(o.planet, o.key()), &news(Row::Plague(*o)));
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
        if let Key::Station(at) | Key::Crop(at) | Key::Producer(at) | Key::Stump(at) = key {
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
            (Key::Fauna(planet, place), row) => {
                let patches = &mut game.progress.memory.patches;
                patches.retain(|p| p.planet != *planet || p.place != *place);
                if let Some(Row::Fauna(p)) = row {
                    patches.push(p.clone());
                }
            }
            (Key::Stump(at), row) => {
                let stumps = &mut game.progress.memory.stumps;
                stumps.retain(|s| s.key != *at);
                if let Some(Row::Stump(s)) = row {
                    stumps.push(*s);
                }
            }
            (Key::Works(planet, site), row) => {
                let works = &mut game.progress.memory.works;
                works.retain(|w| w.planet != *planet || w.site != *site);
                if let Some(Row::Works(w)) = row.filter(|_| works.len() < crate::automata::MAX_WORKS) {
                    works.push(*w);
                }
            }
            (Key::Reserve(at), row) => {
                let list = &mut game.progress.memory.reserves;
                list.retain(|r| r.key != *at);
                if let Some(Row::Reserve(r)) = row.filter(|_| list.len() < crate::reserve::MAX_RESERVES) {
                    list.push(r.clone());
                }
            }
            (Key::Plot(at), row) => {
                let plots = &mut game.progress.memory.plots;
                plots.retain(|p| p.key != *at);
                if let Some(Row::Plot(p)) = row.filter(|_| plots.len() < crate::restoration::MAX_PLOTS) {
                    plots.push(p.clone());
                }
            }
            (Key::Plague(planet, id), row) => {
                let list = &mut game.progress.memory.plague.outbreaks;
                list.retain(|o| o.planet != *planet || o.key() != *id);
                if let Some(Row::Plague(o)) = row.filter(|_| list.len() < crate::plague::MAX_OUTBREAKS) {
                    list.push(*o);
                }
            }
            (Key::Sensor(at), row) => {
                let list = &mut game.progress.memory.instruments;
                list.retain(|i| i.key != *at);
                if let Some(Row::Sensor(i)) = row.filter(|_| list.len() < crate::sensors::MAX_INSTRUMENTS) {
                    list.push(*i);
                }
            }
            (Key::Creations, Some(Row::Creations(w))) => game.receive_works(w.clone()),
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
    fn hunts_and_felled_trees_reach_the_other_side_over_the_wire() {
        use crate::{ecomemory::{Stump, Toll}, net::proto::Msg, simulation::{biosphere::{Animal, Spawn}, livestock::Tame}, universe::{biome::Biome, species}};
        let (mut host, mut guest) = (game(), game());
        let (mut h, mut g) = (Tables::agreed(&host), Tables::agreed(&guest));
        let seed = 0xA37E << 48 | 7919;
        // One of the kinds only v14 has: this row used to be refused.
        let kind = species::fauna(seed, Biome::from_surface_id(161).unwrap(), 12);
        while host.progress.memory.kill(seed, &kind, 12, glam::DVec3::X * 5.0e6, 9.0) != Toll::Extinct {}
        let key = (host.planet.seed, ChunkPos::new(1, 2, 3), [4, 5, 6]);
        host.progress.memory.fell(Stump { key, clock: 9.0, lineage: Some(3), grown: false });
        host.progress.memory.works.push(crate::automata::Works::wild(seed, 77));
        host.progress.memory.reserves.push(crate::reserve::Reserve { key, by: 0, name: "Reserva 1".into(), since: 2.0, seen: 3.0, reach: 200, kinds: 5, told: 1 });
        let at = glam::DVec3::X * 5.0e6;
        assert!(host.progress.memory.plague.start(seed, crate::plague::Strain::wild(seed, 4, 290.0), at, 3.0));
        let animal = Animal { spawn: Spawn { id: 8, home: at, species: kind, phase: 0.0, water: None }, position: at, heading: 0.0, active: true, motion: Default::default() };
        host.livestock.push(Tame::new(seed, animal));
        let sent = Msg::Rows { by: 0, rows: h.changes(&host, true) };
        let Some(Msg::Rows { rows, .. }) = Msg::decode(&sent.encode()) else { panic!("the message was refused") };
        assert_eq!(rows.len(), 6);
        g.accept(&mut guest, false, &rows);
        assert_eq!(guest.progress.memory, host.progress.memory);
        assert_eq!(guest.livestock.len(), 1);
        assert!(g.changes(&guest, true).is_empty(), "no echo");
        host.progress.memory.stumps.clear();
        g.accept(&mut guest, false, &h.changes(&host, true));
        assert!(guest.progress.memory.stumps.is_empty());
    }

    #[test]
    fn what_the_host_creates_exists_for_the_guest() {
        use crate::{net::proto::{Msg, PlayerId}, universe::demiurge::{Works, WorldOrder}};
        let seed = 0xDE42_0077;
        let make = || {
            let nav = crate::navigation::MothershipNavigationController::new(seed);
            Game::new(nav.planets()[0].clone(), seed)
        };
        let mut host = make();
        host.set_demiurge(true);
        let (mut h, mut guest) = (Tables::agreed(&host), make());
        let mut g = Tables::agreed(&guest);
        let index = host.create_world(&WorldOrder { class: 3, celsius: 25.0, ..Default::default() }).unwrap();
        let by: PlayerId = 0;
        let sent = Msg::Rows { by, rows: h.changes(&host, false) };
        let Some(Msg::Rows { rows, .. }) = Msg::decode(&sent.encode()) else { panic!("refused") };
        assert_eq!(rows.len(), 1);
        g.accept(&mut guest, false, &rows);
        assert_eq!(guest.navigation.planets(), host.navigation.planets());
        assert_eq!(guest.navigation.planets()[index].seed, host.navigation.works().worlds[0].seed);
        assert!(g.changes(&guest, true).is_empty(), "no echo");
        guest.party = crate::net::party::Party::joined(1);
        guest.set_demiurge(true);
        assert!(guest.create_world(&WorldOrder::default()).is_err(), "only the host creates");
        let mut broken = host.navigation.works().clone();
        broken.worlds[0].radius_m = f64::NAN;
        let bad = Msg::Rows { by, rows: vec![(Key::Creations, Some(Row::Creations(broken)))] };
        assert!(Msg::decode(&bad.encode()).is_none());
        host.navigation.set_works(Works::default());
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
