//! The land answers to the player: hunting thins a region, lost kinds return
//! or are brought back, and felled woods grow again over the years.
use super::*;
use crate::{
    ecomemory::{self, Stump, Toll, OLD_GROWTH_YEARS, PIONEER_YEARS, YEAR_S},
    mothership_store::niche_of,
    universe::{biome::Biome, climate_v10, foodweb::Web, succession::{self, Stage, State}, vegetation::{BARK, FOLIAGE, VINE}},
    voxel::{block::Voxel, chunk::ChunkPos, interaction::Cell},
};

type Key = (u64, ecomemory::PlaceId, i64, Vec<f64>, State);

/// State of the animal life of one region, for the field guide.
pub struct Reading {
    key: Key,
    /// Set while the land here is growing back.
    pub stage: Stage,
    pub web: Web,
    pub numbers: Vec<f64>,
    /// 0..=1: how evenly the kinds share the land.
    pub diversity: f64,
    /// Living mass against the same land without hunting; 1 = untouched.
    pub biomass: f64,
    /// Share of the kinds that keep at least half of their usual number.
    pub stability: f64,
}

impl Reading {
    fn new(key: Key, biome: Biome, at: DVec3) -> Self {
        let (planet, _, day, left, state) = &key;
        let state = *state;
        let web = Web::new(*planet, biome);
        let numbers = web.numbers_with(*planet, at, *day, &succession::shares(&web, state, left));
        let natural = web.numbers_with(*planet, at, *day, &[]);
        let mass = |n: &[f64]| n.iter().zip(&web.animals).map(|(n, a)| n * a.size_m.powi(2)).sum::<f64>();
        let total: f64 = numbers.iter().sum();
        let spread: f64 = numbers.iter().filter(|n| **n > 0.0).map(|n| -(n / total) * (n / total).ln()).sum();
        let steady = numbers.iter().zip(&natural).filter(|(n, was)| **n >= **was * 0.5).count();
        Self {
            diversity: spread / (numbers.len().max(2) as f64).ln(),
            biomass: mass(&numbers) / mass(&natural).max(1e-9),
            stability: steady as f64 / numbers.len().max(1) as f64,
            // A crop that stays is not land growing back.
            stage: if state.0.lasts() { Stage::Mature } else { state.1 },
            web,
            numbers,
            key,
        }
    }

    pub fn verdict(&self) -> &'static str {
        match self.stability.min(self.biomass) {
            s if s > 0.9 => "íntegro",
            s if s > 0.7 => "sob pressão",
            _ if self.stage != Stage::Mature && self.key.3.iter().all(|l| *l > 0.5) => "em regeneração",
            s if s > 0.4 => "degradado",
            _ => "em colapso",
        }
    }
}

impl Game {
    /// Days gone by for the wildlife, the years between the stars included.
    /// Whole local years are added, so the season stays that of the sky.
    pub(super) fn ecology_day(&self) -> i64 {
        let period = self.environment.day_period_s().max(1.0);
        let year = climate_v10::year_days(self.planet.seed);
        let away = (self.progress.years * YEAR_S / period / year).floor() * year;
        (self.environment.time_s / period + away) as i64
    }

    /// One line in the history of this universe.
    pub(crate) fn chronicle(&mut self, text: String) {
        let year = crate::travel::START_YEAR + self.progress.years;
        self.progress.memory.write(year, self.planet.seed, text);
    }

    /// The world ages as if the player had been to another star.
    pub fn pass_years(&mut self, years: f64) {
        self.leave_planet();
        self.progress.years += years;
        self.age_dome(crate::relativity::CRUISES[0].aboard(years));
        self.arrive_on_surface();
        // Those who were around then are long gone.
        self.exo.clear();
        self.eco_timer = 0.0;
    }

    /// The player's hunt counts against the region the animal belonged to.
    pub(super) fn record_kill(&mut self, index: usize) {
        let spawn = &self.biosphere.animals[index].spawn;
        if spawn.water.is_some() {
            return;
        }
        let (planet, clock) = (self.planet.seed, self.world_clock());
        let Some(niche) = niche_of(planet, &spawn.species) else { return };
        let name = spawn.species.name.clone();
        let toll = self.progress.memory.kill(planet, &spawn.species, niche, spawn.home, clock);
        self.biosphere.thinned = self.progress.memory.thinned(planet, clock).into();
        match toll {
            Toll::Fine => {}
            Toll::Falling => self.vesper.announce(
                "eco_falling",
                crate::vesper::Mood::Warn,
                format!("Já restam menos da metade de {name} nesta região. Se a caça parar, a população volta em algumas horas."),
            ),
            Toll::Extinct => {
                self.vesper.announce(
                    "eco_extinct",
                    crate::vesper::Mood::Warn,
                    format!("Esse era o último {name} da região. Quem dependia dele vai sentir. Um casal domesticado trazido para cá pode recomeçar a população."),
                );
                self.chronicle(format!("Extinção local: {name}."));
            }
        }
    }

    /// Notes the foot of every wild tree among the cells just broken.
    pub(super) fn record_felling(&mut self, chunks: &ChunkStreamer, cells: &[(Cell, Voxel)], natural: &[bool]) {
        let planet = self.planet.seed;
        for ((cell, block), natural) in cells.iter().zip(natural) {
            if block.id != BARK || !rooted(chunks, cell.chunk, cell.xyz) {
                continue;
            }
            let key = (planet, cell.chunk, cell.xyz);
            let known = self.progress.memory.stumps.iter().find(|s| s.key == key).copied();
            if !natural && known.is_none() {
                continue; // a post the player set
            }
            let at = cell.center(chunks.grid);
            let lineage = known.map_or_else(
                || crate::universe::arbor_life::owner(&self.generator, self.planet.radius_m, at, *block).map(|k| k as u8),
                |s| s.lineage,
            );
            // A thick trunk, or one on several legs, leaves one stump.
            let apart: f64 = if lineage.is_some() { 6.0 } else { 3.0 };
            let beside = self.progress.memory.stumps.iter().any(|s| {
                s.key != key && s.key.0 == planet && !s.grown
                    && Cell { chunk: s.key.1, xyz: s.key.2 }.center(chunks.grid).distance(at) < apart
            });
            if beside {
                continue;
            }
            let clock = self.world_clock();
            self.progress.memory.fell(Stump { key, clock, lineage, grown: false });
        }
    }

    pub(super) fn tick_ecology(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        self.eco_timer -= dt;
        if self.eco_timer <= 0.0 {
            self.eco_timer = 5.0;
            self.bring_back();
            let thinned = self.progress.memory.thinned(self.planet.seed, self.world_clock());
            if !thinned.is_empty() || !self.biosphere.thinned.is_empty() {
                self.biosphere.thinned = thinned.into();
            }
        }
        self.stump_timer -= dt;
        if self.stump_timer > 0.0 {
            return 0;
        }
        self.stump_timer = 0.2;
        self.regrow_one(chunks)
    }

    /// Two tame adults kept where their kind was lost start it again.
    fn bring_back(&mut self) {
        let (planet, clock) = (self.planet.seed, self.world_clock());
        let mut found = std::collections::HashMap::new();
        for t in self.livestock.iter().filter(|t| t.planet == planet && t.growth >= 0.95) {
            let s = &t.animal.spawn.species;
            found.entry((ecomemory::place(s.biome_id, t.animal.position), s.id)).or_insert((0, s.clone())).0 += 1;
        }
        for ((place, _), (count, species)) in found {
            let lost = self.progress.memory.patches.iter().any(|p| p.planet == planet && p.place == place && p.losses.iter().any(|l| l.extinct(clock)));
            if count < 2 || !lost {
                continue;
            }
            let Some(niche) = niche_of(planet, &species) else { continue };
            if self.progress.memory.reintroduce(planet, place, niche, clock) {
                self.progress.xp += 40;
                self.sounds.push(crate::audio::Sfx::Confirm);
                self.vesper.announce(
                    "eco_back",
                    crate::vesper::Mood::Info,
                    format!("O casal se adaptou: {} voltou a se reproduzir solto nesta região.", species.name),
                );
                self.chronicle(format!("Reintrodução: {} voltou à região.", species.name));
            }
        }
    }

    /// Looks at one felled tree per call; plants what the years owe it.
    fn regrow_one(&mut self, chunks: &mut ChunkStreamer) -> usize {
        let (planet, clock) = (self.planet.seed, self.world_clock());
        let due = |s: &Stump| s.key.0 == planet && !s.grown && (clock - s.clock) / YEAR_S >= PIONEER_YEARS && chunks.chunks.contains_key(&s.key.1);
        let waiting: Vec<Stump> = self.progress.memory.stumps.iter().filter(|s| due(s)).copied().collect();
        if waiting.is_empty() {
            return 0;
        }
        self.stump_turn = (self.stump_turn + 1) % waiting.len();
        let stump = waiting[self.stump_turn];
        let (_, pos, xyz) = stump.key;
        let at = Cell { chunk: pos, xyz }.center(chunks.grid);
        if self.party.keeper(at) != self.party.me || !surrounded(chunks, pos, xyz) {
            return 0;
        }
        let free = chunks.chunks[&pos].get(xyz[0].into(), xyz[1].into(), xyz[2].into()) == Voxel::AIR;
        if !free || !rooted(chunks, pos, xyz) || built(chunks, planet, pos, xyz) {
            // The player made something else of this ground.
            self.progress.memory.stumps.retain(|s| s.key != stump.key);
            return 0;
        }
        let salt = crate::core::seed::spatial_seed(planet, 0x5354_554d, pos.x, pos.y, pos.z * 32768 + i64::from(xyz[0]) * 1024 + i64::from(xyz[1]) * 32 + i64::from(xyz[2]));
        let old = (clock - stump.clock) / YEAR_S >= OLD_GROWTH_YEARS;
        let mut grown = match stump.lineage.map(usize::from) {
            Some(k) if old && crate::universe::arbor_life::thrives(k, planet) => farming::grow_lineage(chunks, pos, xyz, salt, k),
            _ => 0,
        };
        if grown == 0 {
            let leaf = [0, 4, 3, 5][(crate::core::seed::mix64(planet) % 4) as usize];
            grown = farming::grow_tree(chunks, pos, xyz, salt, leaf);
        }
        if grown > 0 {
            if let Some(s) = self.progress.memory.stumps.iter_mut().find(|s| s.key == stump.key) {
                s.grown = true;
            }
        }
        grown
    }

    /// What the years changed here, told on the way down.
    pub(super) fn ecology_news(&mut self, left: f64) -> Vec<String> {
        let (planet, clock) = (self.planet.seed, self.world_clock());
        let years = (clock - left) / YEAR_S;
        if years < 1.0 {
            return Vec::new();
        }
        let mut news = vec![format!("Passaram {years:.0} anos neste mundo desde a sua partida.")];
        // First, for it may bring back a kind that is counted below.
        let kept = self.reserve_news(left);
        let green = self.restoration_news(left);
        let trees = self.progress.memory.stumps.iter().filter(|s| s.key.0 == planet && !s.grown && (clock - s.clock) / YEAR_S >= PIONEER_YEARS).count();
        if trees > 0 {
            news.push(format!("A mata voltou em {trees} ponto(s) onde você derrubou árvores."));
        }
        let (mut back, mut gone) = (Vec::new(), Vec::new());
        for patch in self.progress.memory.patches.iter().filter(|p| p.planet == planet) {
            let Some(biome) = Biome::from_surface_id(patch.place.0) else { continue };
            for loss in &patch.losses {
                let list = if loss.extinct(clock) {
                    &mut gone
                } else if loss.at(left) < 0.5 {
                    &mut back
                } else {
                    continue;
                };
                let name = crate::universe::species::fauna(planet, biome, loss.niche).name;
                if !list.contains(&name) {
                    list.push(name);
                }
            }
        }
        for (names, what) in [(back, "se recuperou da caça"), (gone, "continua extinto na região onde você caçou")] {
            match &names[..] {
                [] => {}
                [one] => news.push(format!("{one} {what}.")),
                [one, rest @ ..] => news.push(format!("{one} (e mais {}) {what}.", rest.len())),
            }
        }
        news.extend(self.works_news(left));
        news.extend(self.cave_news(left));
        news.extend(self.scar_news(left));
        news.extend(self.plague_news(left));
        news.extend(self.feral_news(left));
        news.extend(self.grove_news(left));
        news.extend(self.core_news(left));
        news.extend(self.storm_news(left));
        news.extend(self.nest_news(left));
        news.extend(self.refuge_news(left));
        news.extend(self.organ_news(left));
        news.extend(self.garden_news(left));
        news.extend(self.hill_news(left));
        news.extend(self.stone_news(left));
        news.extend(self.lode_news(left));
        news.extend(self.woods_news(left));
        news.extend(self.ark_news(left));
        news.extend(self.station_news(left));
        news.extend(self.atlas_news(left));
        news.extend(self.lab_news(left));
        news.extend(green);
        news.extend(kept);
        self.chronicle(format!("Retorno. {}", news.join(" ")));
        news
    }

    /// The same reading for any place of this planet.
    pub(super) fn read_place(&self, at: DVec3) -> Option<Reading> {
        let planet = self.planet.seed;
        let biome = self.generator.biome_at(to_core(at));
        if !crate::universe::formation::v14(planet) || !crate::universe::species::inhabited(planet, biome) {
            return None;
        }
        let place = ecomemory::place(biome.surface_id(), at);
        let left = self.biosphere.thinned.get(&place).cloned().unwrap_or_default();
        let state = succession::state(self.scar_at(at));
        Some(Reading::new((planet, place, self.ecology_day(), left, state), biome, at))
    }

    /// Reading of the region around the player, worked out again only when
    /// the place, the day or the losses change. None where nothing lives.
    pub fn read_region(&mut self) -> Option<&Reading> {
        let (planet, at) = (self.planet.seed, self.position());
        let biome = self.generator.biome_at(to_core(at));
        if !crate::universe::formation::v14(planet) || !crate::universe::species::inhabited(planet, biome) {
            self.eco_reading = None;
            return None;
        }
        let place = ecomemory::place(biome.surface_id(), at);
        let left = self.biosphere.thinned.get(&place).cloned().unwrap_or_default();
        let state = succession::state(self.scar_at(at));
        let key = (planet, place, self.ecology_day(), left, state);
        if self.eco_reading.as_ref().is_none_or(|r| r.key != key) {
            self.eco_reading = Some(Reading::new(key, biome, at));
        }
        self.eco_reading.as_ref()
    }
}

fn voxel(chunks: &ChunkStreamer, pos: ChunkPos, xyz: [u8; 3], d: [i32; 3]) -> Option<Voxel> {
    let (c, x) = chunks.grid.offset(pos, xyz, d);
    chunks.chunks.get(&c).map(|k| k.get(x[0].into(), x[1].into(), x[2].into()))
}

/// Natural ground right below.
pub(super) fn rooted(chunks: &ChunkStreamer, pos: ChunkPos, xyz: [u8; 3]) -> bool {
    voxel(chunks, pos, xyz, [0, 0, -1]).is_some_and(|v| v.is_solid() && v.is_cube() && (Biome::from_surface_id(v.id).is_some() || crate::simulation::turf::is_soil(v.id) || crate::simulation::turf::is_grass(v.id)))
}

/// Everything a tree could reach is loaded.
pub(super) fn surrounded(chunks: &ChunkStreamer, pos: ChunkPos, xyz: [u8; 3]) -> bool {
    [-14, 0, 14].into_iter().all(|a| [-14, 0, 14].into_iter().all(|b| [0, 14, 28].into_iter().all(|h| voxel(chunks, pos, xyz, [a, b, h]).is_some())))
}

/// Something the player placed stands within a few steps.
pub(super) fn built(chunks: &ChunkStreamer, planet: u64, pos: ChunkPos, xyz: [u8; 3]) -> bool {
    let Some(store) = &chunks.store else { return false };
    let mut edits = std::collections::HashMap::new();
    for a in -5..=5 {
        for b in -5..=5 {
            for h in 0..=8 {
                let (c, x) = chunks.grid.offset(pos, xyz, [a, b, h]);
                let index = crate::voxel::chunk::ChunkData::index(x[0].into(), x[1].into(), x[2].into()) as u16;
                // An unreadable record counts as built: leave it alone.
                let Some(made) = edits.entry(c).or_insert_with(|| store.load(planet, c).ok()) else { return true };
                if made.get(&index).is_some_and(|v| *v != Voxel::AIR && !matches!(v.id, BARK | FOLIAGE | VINE) && !crate::simulation::turf::is_grass(v.id)) {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::{chunk::ChunkData, storage::DeltaStore};

    const V14: u64 = 0xA37E << 48;

    /// Flat soil with one trunk, everything a tree needs loaded around it.
    fn clearing() -> (Game, ChunkStreamer, Cell) {
        let g = Game::new(Planet::generate(72, 0), 17);
        let store = std::sync::Arc::new(DeltaStore::in_memory());
        let mut s = ChunkStreamer::with_store(g.planet.seed, g.planet.radius_m, Some(store));
        let up = g.astronaut.normalize();
        let pos = s.grid.chunk(up * (g.planet.radius_m + 40.0));
        let foot = Cell { chunk: pos, xyz: [16, 16, 1] };
        let mut near = std::collections::HashMap::new();
        for a in [-14, 0, 14] { for b in [-14, 0, 14] { for h in [0, 14, 28, 42] {
            near.entry(s.grid.offset(pos, foot.xyz, [a, b, h]).0).or_insert_with(ChunkData::empty);
        } } }
        let ground = near.get_mut(&pos).unwrap();
        for x in 0..32 { for y in 0..32 { ground.set(x, y, 0, Voxel { id: crate::simulation::turf::LOAM, ..Voxel::AIR }); } }
        ground.set(16, 16, 1, Voxel { id: BARK, ..Voxel::AIR });
        s.seed(near);
        (g, s, foot)
    }
    fn fell(g: &mut Game, s: &mut ChunkStreamer, foot: Cell) {
        let trunk = Voxel { id: BARK, ..Voxel::AIR };
        assert!(g.finish_break(s, foot, trunk));
    }
    fn at(s: &ChunkStreamer, foot: Cell) -> u16 {
        voxel(s, foot.chunk, foot.xyz, [0; 3]).unwrap().id
    }

    #[test]
    fn a_felled_wood_returns_after_years_and_not_before() {
        let (mut g, mut s, foot) = clearing();
        fell(&mut g, &mut s, foot);
        assert_eq!(g.progress.memory.stumps.len(), 1);
        assert_eq!(g.tick_ecology(1.0, &mut s), 0);
        g.progress.years += 3.0;
        assert_eq!(g.tick_ecology(1.0, &mut s), 0);
        g.progress.years += 13.0;
        assert!(g.tick_ecology(1.0, &mut s) > 0);
        assert_eq!(at(&s, foot), BARK);
        assert_eq!(g.tick_ecology(1.0, &mut s), 0, "one tree per stump");
        // The new tree can be felled, and returns, in its turn.
        fell(&mut g, &mut s, foot);
        let above: Vec<_> = (1..8).map(|h| s.grid.offset(foot.chunk, foot.xyz, [0, 0, h])).map(|(c, x)| (c, x, Voxel::AIR)).collect();
        s.edit_many(&above).unwrap();
        assert!(!g.progress.memory.stumps[0].grown);
        g.progress.years += 13.0;
        assert!(g.tick_ecology(1.0, &mut s) > 0);
    }

    #[test]
    fn no_tree_grows_through_what_the_player_built() {
        let (mut g, mut s, foot) = clearing();
        fell(&mut g, &mut s, foot);
        s.edit(foot.chunk, [19, 16, 2], Voxel::BASALT).unwrap();
        g.progress.years += 50.0;
        assert_eq!(g.tick_ecology(1.0, &mut s), 0);
        assert!(g.progress.memory.stumps.is_empty() && at(&s, foot) == 0);
        // A post set by the player is no wild tree.
        s.edit(foot.chunk, [10, 10, 1], Voxel { id: BARK, ..Voxel::AIR }).unwrap();
        fell(&mut g, &mut s, Cell { chunk: foot.chunk, xyz: [10, 10, 1] });
        assert!(g.progress.memory.stumps.is_empty());
    }

    #[test]
    fn hunting_is_remembered_told_and_undone_by_a_tame_pair() {
        use crate::simulation::{biosphere::{Animal, Spawn}, livestock::Tame};
        let mut g = Game::new(Planet::generate(72, 0), 17);
        let seed = g.planet.seed;
        let species = crate::universe::species::fauna(seed, Biome::from_surface_id(161).unwrap(), 1);
        let animal = |id| Animal {
            spawn: Spawn { id, home: g.astronaut, species: species.clone(), phase: 0.0, water: None },
            position: g.astronaut, heading: 0.0, active: true, motion: Default::default(),
        };
        let (one, pair) = (animal(1), [animal(2), animal(3)]);
        for _ in 0..40 {
            g.biosphere.animals = vec![one.clone()];
            g.wound_animal(0, 1e4, DVec3::ZERO);
        }
        let place = ecomemory::place(161, g.astronaut);
        assert_eq!(g.biosphere.thinned[&place][1], 0.0);
        assert_eq!(g.progress.memory.chronicle.iter().filter(|e| e.text.contains("Extinção")).count(), 1);
        let left = g.world_clock();
        g.progress.years += 14.0;
        let news = g.ecology_news(left).join(" ");
        assert!(news.contains("14 anos") && news.contains("continua extinto"), "{news}");
        g.livestock.push(Tame::new(seed, pair[0].clone()));
        g.bring_back();
        assert_eq!(g.progress.memory.thinned(seed, g.world_clock())[&place][1], 0.0, "one is not a pair");
        g.livestock.push(Tame::new(seed, pair[1].clone()));
        g.bring_back();
        assert!(g.progress.memory.thinned(seed, g.world_clock())[&place][1] > 0.0);
    }

    #[test]
    fn a_reading_shows_the_damage() {
        let biome = Biome::from_surface_id(161).unwrap();
        let at = DVec3::new(3.0e6, 5.0e6, 3.6e6);
        let read = |left: Vec<f64>| Reading::new((V14 | 7919, ecomemory::place(161, at), 500, left, succession::WELL), biome, at);
        let whole = read(Vec::new());
        assert_eq!((whole.biomass, whole.stability, whole.verdict()), (1.0, 1.0, "íntegro"));
        assert!((0.5..=1.0).contains(&whole.diversity));
        let hurt = read(vec![0.0; 9]);
        assert!(hurt.stability < 0.6 && hurt.diversity < whole.diversity && hurt.verdict() != "íntegro");
    }

    #[test]
    fn years_between_the_stars_move_the_wildlife_but_not_the_season() {
        let mut g = Game::new(Planet::generate(72, 0), 17);
        g.environment.time_s = 5000.0;
        let before = g.ecology_day();
        assert_eq!(before, (5000.0 / g.environment.day_period_s()) as i64, "no trip, no change");
        g.progress.years = 13.0;
        let year = climate_v10::year_days(g.planet.seed);
        let passed = (g.ecology_day() - before) as f64 / year;
        assert!(passed > 100.0 && (passed - passed.round()).abs() * year <= 1.0);
    }
}
