//! Reserves in play: the marker, what it forbids, and the wildlife that the
//! years without hunting bring.
use super::*;
use crate::{
    ecomemory::YEAR_S,
    net::proto::HOST,
    rendering::building_blocks::RESERVE_MARK,
    reserve::{self, Reserve, AGES, MAX_RESERVES},
    restoration::Care,
    vesper::Mood,
    voxel::{block::Voxel, cubesphere::Grid, interaction::Cell},
};

const ROUND_S: f64 = 1.0;
const HEARD_M: f64 = 600.0;

#[derive(Default)]
pub struct Warden {
    round: f64,
    /// The reserve the player stands in.
    pub inside: Option<crate::stations::StationKey>,
    /// The last block asked about, while the button is down.
    asked: Option<(Cell, u16, bool)>,
}

impl Game {
    fn heart(&self, r: &Reserve) -> DVec3 {
        Cell { chunk: r.key.1, xyz: r.key.2 }.center(Grid::new(self.planet.radius_m))
    }

    /// The reserves of this planet and where their markers stand.
    pub fn reserves(&self) -> Vec<(&Reserve, DVec3)> {
        self.progress.memory.reserves.iter().filter(|r| r.key.0 == self.planet.seed).map(|r| (r, self.heart(r))).collect()
    }

    /// The reserve a place belongs to; the oldest, where two meet.
    pub fn reserve_at(&self, at: DVec3) -> Option<&Reserve> {
        self.reserves().into_iter().filter(|(r, c)| r.covers(*c, at)).map(|(r, _)| r).min_by(|a, b| a.since.total_cmp(&b.since))
    }

    /// Whoever set the marker, and the owner of the world.
    pub fn keeps(&self, r: &Reserve) -> bool {
        self.party.me == r.by || self.party.me == HOST
    }

    pub(super) fn may_set_reserve(&mut self, block: u16) -> bool {
        let full = block == RESERVE_MARK && self.progress.memory.reserves.len() >= MAX_RESERVES;
        if full {
            self.chat.print(format!("Já existem {MAX_RESERVES} reservas. Recolha um marco antes."));
        }
        !full
    }

    pub(super) fn set_reserve(&mut self, cell: Cell, block: u16) {
        if block != RESERVE_MARK {
            return;
        }
        let (key, clock) = (self.station_key(cell), self.world_clock());
        let at = cell.center(Grid::new(self.planet.radius_m));
        let life = self.read_place(at);
        // Named after the largest animal that lives here.
        let emblem = life.as_ref().and_then(|r| r.web.animals.iter().zip(&r.numbers).filter(|(_, n)| **n > 0.0).max_by(|a, b| a.0.size_m.total_cmp(&b.0.size_m)).map(|(a, _)| a.name.clone()));
        let kinds = life.map_or(0, |r| r.numbers.iter().filter(|n| **n > 0.0).count() as u8);
        let all = &mut self.progress.memory.reserves;
        all.retain(|r| r.key != key);
        let plain = || format!("Reserva {}", (1..).find(|n| !all.iter().any(|r| r.key.0 == key.0 && r.name == format!("Reserva {n}"))).unwrap_or(1));
        let name = emblem.map(|a| format!("Reserva {a}")).filter(|n| n.len() <= 80 && !all.iter().any(|r| r.key.0 == key.0 && r.name == *n)).unwrap_or_else(plain);
        all.push(Reserve { key, by: self.party.me, name: name.clone(), since: clock, seen: clock, reach: reserve::REACHES[0], kinds, told: 0 });
        self.warden.round = 0.0;
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.vesper.announce("reserve", Mood::Info, format!("{name} criada. A 100 m daqui ninguém caça nem escava, nem a gente. Agachado, o botão direito no marco muda o tamanho. Tirar o marco encerra tudo."));
        self.chronicle(format!("{name} criada."));
    }

    /// Right click on a marker: how it is; crouched, its next size.
    pub fn use_reserve(&mut self, cell: Cell, block: Voxel) -> bool {
        if block.id != RESERVE_MARK {
            return false;
        }
        let key = self.station_key(cell);
        let Some(i) = self.progress.memory.reserves.iter().position(|r| r.key == key) else {
            if self.may_set_reserve(block.id) {
                self.set_reserve(cell, block.id);
            }
            return true;
        };
        let clock = self.world_clock();
        if self.crouched {
            if self.keeps(&self.progress.memory.reserves[i]) {
                self.progress.memory.reserves[i].resize(clock);
                self.warden.round = 0.0;
                self.sounds.push(crate::audio::Sfx::Click);
            } else {
                self.chat.print("Só quem criou a reserva, ou quem hospeda o mundo, muda o tamanho dela.");
            }
        }
        let r = self.progress.memory.reserves[i].clone();
        self.chat.print(format!("{}:", r.name));
        for line in self.reserve_lines(&r) {
            self.chat.print(line);
        }
        true
    }

    /// What a reserve says about itself.
    pub fn reserve_lines(&self, r: &Reserve) -> Vec<String> {
        let clock = self.world_clock();
        let mut lines = vec![format!("Raio de {} m · {:.0} ano(s) sem caça nem escavação", r.reach, r.years(clock).floor())];
        if r.kinds > 0 {
            let now = self.read_place(self.heart(r)).map_or(0, |l| l.numbers.iter().filter(|n| **n > 0.0).count());
            lines.push(format!("Refeita da caça: {:.0}% · espécies: {now}, eram {} no começo", r.fullness(clock) * 100.0, r.kinds));
        }
        lines
    }

    /// Does a reserve keep this block where it is? What players laid is theirs.
    fn kept(&self, at: DVec3, id: u16, natural: bool) -> Option<&Reserve> {
        let r = self.reserve_at(at)?;
        if id == RESERVE_MARK {
            return (!self.keeps(r)).then_some(r);
        }
        natural.then_some(r)
    }

    /// Drops from a break whatever a reserve keeps. False if the block that
    /// was struck is one of those.
    pub(super) fn spare(&mut self, grid: Grid, cells: &mut Vec<(Cell, Voxel)>, natural: &mut Vec<bool>) -> bool {
        if self.progress.memory.reserves.is_empty() {
            return true;
        }
        let kept: Vec<Option<String>> = cells.iter().zip(&*natural).map(|((c, v), n)| self.kept(c.center(grid), v.id, *n).map(|r| r.name.clone())).collect();
        if let Some(name) = &kept[0] {
            let name = name.clone();
            self.refuse(&name, "Aqui não se escava nem se derruba nada");
            return false;
        }
        let mut k = kept.iter();
        cells.retain(|_| k.next().is_some_and(Option::is_none));
        let mut k = kept.iter();
        natural.retain(|_| k.next().is_some_and(Option::is_none));
        true
    }

    fn refuse(&mut self, name: &str, what: &str) {
        self.vesper.announce("reserve_no", Mood::Warn, format!("{what}: esta é a {name}."));
    }

    /// Asked before the first blow on a block, so nobody digs in vain.
    pub fn digging_refused(&mut self, chunks: &ChunkStreamer, cell: Cell, block: Voxel) -> bool {
        if self.progress.memory.reserves.is_empty() || self.reserve_at(cell.center(chunks.grid)).is_none() {
            return false;
        }
        if let Some((.., no)) = self.warden.asked.filter(|a| a.0 == cell && a.1 == block.id) {
            return no;
        }
        let [x, y, z] = cell.xyz.map(usize::from);
        let index = crate::voxel::chunk::ChunkData::index(x, y, z) as u16;
        let laid = chunks.store.as_ref().is_some_and(|s| s.load(self.planet.seed, cell.chunk).map_or(true, |edits| edits.contains_key(&index)));
        let no = self.kept(cell.center(chunks.grid), block.id, !laid).map(|r| r.name.clone());
        if let Some(name) = &no {
            self.refuse(name, "Aqui não se escava nem se derruba nada");
        }
        self.warden.asked = Some((cell, block.id, no.is_some()));
        no.is_some()
    }

    /// Is this animal safe from hunters? One that bites may be fought.
    pub(crate) fn animal_spared(&self, index: usize) -> bool {
        let a = &self.biosphere.animals[index];
        a.motion.strike <= 0.0 && !self.animal_hits.contains_key(&a.spawn.id) && self.reserve_at(a.position).is_some()
    }

    /// The same for the exotic life; what hunts people is fair game.
    pub(crate) fn creature_spared(&self, i: usize) -> bool {
        let c = &self.exo.creatures[i];
        !c.phylum().hostile() && self.reserve_at(c.center()).is_some()
    }

    pub(super) fn hunt_refused(&mut self, at: DVec3) {
        if let Some(name) = self.reserve_at(at).map(|r| r.name.clone()) {
            self.refuse(&name, "Aqui não se caça");
        }
    }

    /// The land the reserves keep, for the wildlife. It is no older than the
    /// wild land around: only its animals differ.
    pub(super) fn reserve_care(&self) -> impl Iterator<Item = Care> + '_ {
        let clock = self.world_clock();
        self.reserves().into_iter().map(move |(r, at)| Care { a: at, b: at, reach: f64::from(r.reach), years: 0.0, full: r.fullness(clock) })
    }

    pub(super) fn tick_reserves(&mut self, dt: f64, chunks: &ChunkStreamer) {
        self.warden.round -= dt;
        if self.warden.round > 0.0 {
            return;
        }
        self.warden.round = ROUND_S;
        self.warden.asked = None;
        let planet = self.planet.seed;
        // Someone took the marker away.
        let closed: Vec<String> = {
            let stands = |r: &Reserve| r.key.0 != planet || chunks.chunks.get(&r.key.1).is_none_or(|c| c.get(r.key.2[0].into(), r.key.2[1].into(), r.key.2[2].into()).id == RESERVE_MARK);
            let gone = self.progress.memory.reserves.iter().filter(|r| !stands(r)).map(|r| r.name.clone()).collect();
            self.progress.memory.reserves.retain(stands);
            gone
        };
        for name in closed {
            self.chat.print(format!("{name} encerrada: o marco saiu do lugar."));
            self.chronicle(format!("{name} encerrada."));
        }
        if self.party.leads() {
            for text in self.shelter_kinds() {
                self.vesper.announce("reserve_back", Mood::Info, text);
            }
            self.tell_ages();
        }
        let inside = self.reserve_at(self.position()).map(|r| (r.key, r.name.clone(), r.years(self.world_clock())));
        let key = inside.as_ref().map(|r| r.0);
        if key != self.warden.inside {
            self.warden.inside = key;
            if let Some((_, name, years)) = inside.filter(|r| r.2 >= 1.0) {
                self.vesper.announce("reserve_in", Mood::Info, format!("Entramos na {name}: {years:.0} ano(s) sem caça. Vai devagar, eles quase não têm medo."));
            }
        }
    }

    /// Lets the years of the reserves count, and names who came back.
    fn shelter_kinds(&mut self) -> Vec<String> {
        let (planet, clock, grid) = (self.planet.seed, self.world_clock(), Grid::new(self.planet.radius_m));
        let back = reserve::shelter(&mut self.progress.memory, planet, clock, |r| Cell { chunk: r.key.1, xyz: r.key.2 }.center(grid));
        let mut out = Vec::new();
        for (biome, niche) in back {
            let Some(biome) = crate::universe::biome::Biome::from_surface_id(biome) else { continue };
            let name = crate::universe::species::fauna(planet, biome, niche).name;
            self.progress.xp += 40;
            self.chronicle(format!("{name} voltou à região por causa de uma reserva."));
            out.push(format!("{name} estava extinto por aqui e voltou: sem caça, a reserva deu tempo para isso."));
        }
        out
    }

    fn tell_ages(&mut self) {
        let clock = self.world_clock();
        for i in 0..self.progress.memory.reserves.len() {
            let r = &self.progress.memory.reserves[i];
            if r.key.0 != self.planet.seed {
                continue;
            }
            // Only the last age is worth words, but each one is earned.
            let due: Vec<usize> = (0..AGES.len()).filter(|k| r.told & 1 << k == 0 && r.years(clock) >= AGES[*k].0).collect();
            let Some(last) = due.last() else { continue };
            let (name, near) = (r.name.clone(), self.heart(r).distance(self.position()) < HEARD_M);
            self.progress.memory.reserves[i].told |= due.iter().fold(0, |m, k| m | 1 << k);
            self.progress.xp += due.iter().map(|k| AGES[*k].1).sum::<u32>();
            let text = format!("{name}: {:.0} anos protegida.", AGES[*last].0);
            if near {
                self.vesper.announce("reserve_age", Mood::Info, format!("{text} Isto é o que a terra faz quando a gente deixa."));
            }
            self.chronicle(text);
        }
    }

    /// What the reserves became since `left`.
    pub(super) fn reserve_news(&mut self, left: f64) -> Vec<String> {
        let mut news = if self.party.leads() { self.shelter_kinds() } else { Vec::new() };
        let clock = self.world_clock();
        for (r, _) in self.reserves() {
            let (then, now) = (r.fullness(left), r.fullness(clock));
            if now > then {
                news.push(format!("{}: {:.0} anos sem caça. Tem mais animais do que em volta, e eles têm menos medo.", r.name, r.years(clock)));
            } else if (clock - left) / YEAR_S >= 1.0 {
                news.push(format!("{}: segue inteira, {:.0} anos depois de criada.", r.name, r.years(clock)));
            }
        }
        if news.len() > 4 {
            let more = news.len() - 4;
            news.truncate(4);
            news.push(format!("Mais {more} notícia(s) das reservas."));
        }
        news
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ecomemory::{self, Toll},
        simulation::biosphere::{Animal, Spawn},
        universe::{biome::Biome, species},
        voxel::{chunk::ChunkData, storage::DeltaStore},
    };

    const MARK: Voxel = Voxel { id: RESERVE_MARK, ..Voxel::AIR };

    /// Loose ground at the feet of the player, with a marker on it.
    fn protected() -> (Game, ChunkStreamer, Cell) {
        let mut g = Game::new(Planet::generate(72, 0), 17);
        g.mode = Mode::Foot;
        g.inventory.set_creative(false);
        let store = std::sync::Arc::new(DeltaStore::in_memory());
        let mut s = ChunkStreamer::with_store(g.planet.seed, g.planet.radius_m, Some(store));
        let home = s.grid.chunk(g.astronaut);
        let mut land = ChunkData::empty();
        (0..32).for_each(|x| (0..32).for_each(|y| land.set(x, y, 15, Voxel::BASALT)));
        s.seed([(home, land)]);
        let cell = Cell { chunk: home, xyz: [16, 16, 16] };
        g.astronaut = cell.center(s.grid);
        assert!(g.commit_place(&mut s, cell, MARK));
        (g, s, cell)
    }

    fn animal(g: &Game, id: u64) -> Animal {
        let species = species::fauna(g.planet.seed, Biome::from_surface_id(161).unwrap(), 1);
        let spawn = Spawn { id, home: g.astronaut, species, phase: 0.0, water: None };
        Animal { spawn, position: g.astronaut, heading: 0.0, active: true, motion: Default::default() }
    }

    #[test]
    fn the_ground_stays_and_what_was_built_can_go() {
        let (mut g, mut s, mark) = protected();
        let ground = Cell { xyz: [18, 16, 15], ..mark };
        let post = Cell { xyz: [18, 16, 16], ..mark };
        assert!(g.digging_refused(&s, ground, Voxel::BASALT));
        assert!(!g.finish_break(&mut s, ground, Voxel::BASALT));
        assert_eq!(s.chunks[&mark.chunk].get(18, 16, 15).id, Voxel::BASALT.id);
        assert!(g.commit_place(&mut s, post, Voxel::BASALT));
        g.tick_reserves(2.0, &s);
        assert!(!g.digging_refused(&s, post, Voxel::BASALT) && g.finish_break(&mut s, post, Voxel::BASALT));
        // Outside the circle everything is as before.
        let far = g.planet.radius_m;
        g.progress.memory.reserves[0].key.1 = s.grid.chunk(g.astronaut + g.astronaut.any_orthonormal_vector() * far * 0.1);
        assert!(!g.digging_refused(&s, ground, Voxel::BASALT) && g.finish_break(&mut s, ground, Voxel::BASALT));
    }

    #[test]
    fn a_wide_tool_leaves_the_kept_blocks() {
        let (mut g, s, mark) = protected();
        let at = |x| (Cell { xyz: [x, 16, 15], ..mark }, Voxel::BASALT);
        let (mut cells, mut natural) = (vec![at(1), at(2), at(3)], vec![false, true, false]);
        assert!(g.spare(s.grid, &mut cells, &mut natural));
        assert_eq!((cells.len(), natural), (2, vec![false, false]));
        assert_eq!(cells[1].0.xyz[0], 3);
        let (mut cells, mut natural) = (vec![at(1), at(2)], vec![true, false]);
        assert!(!g.spare(s.grid, &mut cells, &mut natural));
    }

    #[test]
    fn only_who_set_the_marker_or_the_host_takes_it() {
        let (mut g, mut s, mark) = protected();
        g.party.me = 4;
        assert!(g.digging_refused(&s, mark, MARK) && !g.finish_break(&mut s, mark, MARK));
        g.crouched = true;
        assert!(g.use_reserve(mark, MARK));
        assert_eq!(g.progress.memory.reserves[0].reach, 100);
        g.progress.memory.reserves[0].by = 4;
        assert!(g.use_reserve(mark, MARK));
        assert_eq!(g.progress.memory.reserves[0].reach, 200);
        g.tick_reserves(2.0, &s);
        assert!(!g.digging_refused(&s, mark, MARK) && g.finish_break(&mut s, mark, MARK));
        g.tick_reserves(2.0, &s);
        assert!(g.progress.memory.reserves.is_empty());
        assert!(g.progress.memory.chronicle.last().unwrap().text.contains("encerrada"));
    }

    #[test]
    fn nobody_hunts_inside_but_who_bites_may_be_fought() {
        let (mut g, _, _) = protected();
        g.biosphere.animals = vec![animal(&g, 1)];
        assert!(g.animal_spared(0));
        g.biosphere.animals[0].motion.strike = 1.0;
        assert!(!g.animal_spared(0));
        g.wound_animal(0, 0.1, DVec3::ZERO);
        g.biosphere.animals[0].motion.strike = 0.0;
        assert!(!g.animal_spared(0), "a fight that began may end");
        g.animal_hits.clear();
        assert!(g.animal_spared(0));
        g.progress.memory.reserves.clear();
        assert!(!g.animal_spared(0));
    }

    #[test]
    fn a_trip_of_decades_finds_the_lost_kind_back_and_a_fuller_land() {
        let (mut g, s, _) = protected();
        let planet = g.planet.seed;
        let kind = animal(&g, 1).spawn.species;
        while g.progress.memory.kill(planet, &kind, 1, g.astronaut, g.world_clock()) != Toll::Extinct {}
        let place = ecomemory::place(161, g.astronaut);
        let (left, xp) = (g.world_clock(), g.progress.xp);
        g.progress.years += 21.0;
        let news = g.ecology_news(left).join(" ");
        assert!(news.contains(&format!("{} estava extinto por aqui e voltou", kind.name)) && news.contains("21 anos sem caça"), "{news}");
        assert!(!news.contains("continua extinto"));
        assert!(g.progress.memory.thinned(planet, g.world_clock())[&place][1] > 0.0);
        g.tick_reserves(2.0, &s);
        assert_eq!(g.progress.xp, xp + 40 + 30 + 80, "the kind and two ages");
        g.tick_reserves(2.0, &s);
        assert_eq!(g.progress.xp, xp + 150, "once");
        assert_eq!(g.reserve_care().next().unwrap().full, 1.0);
        let text = ron::to_string(&g.progress.memory).unwrap();
        let back: ecomemory::Memory = ron::from_str(&text).unwrap();
        assert_eq!(back.reserves, g.progress.memory.reserves);
        assert!(back.reserves.iter().all(Reserve::valid));
    }
}
