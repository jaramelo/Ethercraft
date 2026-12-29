//! The parasite of `universe::strangler` in play: its leaves and hollow
//! trunks are written over the wild trees as the years pass, and the mother
//! root in the middle can be cut. What people planted or built is left alone.
use super::*;
use crate::{
    ecomemory::YEAR_S,
    rendering::building_blocks::{HOLLOW_TRUNK, MOTHER_ROOT, PARASITE_LEAVES},
    universe::{
        strangler::{self, Region, Tree, HOLD_YEARS, RETURN_YEARS},
        vegetation::{BARK, FOLIAGE, VINE},
    },
    vesper::Mood,
    voxel::{
        block::Voxel,
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
    },
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

const ROUND_S: f64 = 0.25;
const LOOKS: usize = 5;
/// Columns of the wild forest that are generated ahead.
const AHEAD: usize = 6;
const FOUND_XP: u32 = 60;
const CUT_XP: u32 = 120;
const TOLD_M: f64 = 1500.0;
/// What the animals that ate from the trees lose when a held forest dies.
const HUNGER: f64 = 0.45;
/// Honey made among its flowers.
const NECTAR: f64 = 1.5;
pub const MAX_GRIPS: usize = 128;
pub const MAX_TAKEN: usize = 4096;

type Cells = Vec<(ChunkPos, [u8; 3], Voxel)>;

/// One parasite that was met, in `ecomemory::Memory`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grip {
    pub planet: u64,
    pub hash: u64,
    /// Cell of the mother root.
    pub root: (ChunkPos, [u8; 3]),
    /// Year of the world in which it was cut.
    pub cut: Option<f64>,
}

impl Grip {
    pub fn valid(&self) -> bool {
        self.root.1.iter().all(|c| usize::from(*c) < CHUNK_SIZE) && self.cut.is_none_or(f64::is_finite)
    }
}

#[derive(Default)]
pub struct Strangling {
    round: f64,
    planet: u64,
    /// The region around the player.
    pub region: Option<Region>,
    done: HashMap<ChunkPos, i64>,
    /// Chunks as they were generated, made off the main thread. None: on
    /// the way.
    wild: Arc<Mutex<HashMap<ChunkPos, Option<Arc<ChunkData>>>>>,
    /// Changes when the shade does.
    pub stamp: usize,
}

const fn block(id: u16) -> Voxel {
    Voxel { id, orientation: 0, state_data: 0 }
}

fn ours(id: u16) -> bool {
    matches!(id, PARASITE_LEAVES | HOLLOW_TRUNK | MOTHER_ROOT)
}

/// Is there something of a tree or of the parasite in this chunk?
fn wooded(chunk: &ChunkData) -> bool {
    chunk.voxels().iter().any(|v| matches!(v.id, BARK | FOLIAGE | VINE) || ours(v.id))
}

/// What a cell of a wild tree becomes. `wild` is the cell as it was
/// generated, `made` says that it was changed since, and `then` is when the
/// chunk was last brought up to date.
fn change(state: Tree, v: Voxel, wild: Voxel, made: bool, age: f64, grain: u64, back: bool) -> Option<Voxel> {
    let ours = ours(v.id);
    let leaf = matches!(wild.id, FOLIAGE | VINE);
    let untouched = v == wild && !made;
    let next = match state {
        Tree::Free => return None,
        Tree::Taken | Tree::Held if !untouched && !(state == Tree::Held && ours) => return None,
        Tree::Taken => match wild.id {
            FOLIAGE if age >= 1.0 + (grain % 7) as f64 && grain >> 8 & 7 < 4 => block(PARASITE_LEAVES),
            _ => v,
        },
        Tree::Held => match wild.id {
            FOLIAGE => block(PARASITE_LEAVES),
            BARK => block(HOLLOW_TRUNK),
            VINE => Voxel::AIR,
            _ => v,
        },
        Tree::Recovered => if ours && leaf { wild } else { v },
        Tree::Bare | Tree::Fallen if !ours && !untouched => return None,
        Tree::Bare | Tree::Fallen => match wild.id {
            FOLIAGE | VINE => Voxel::AIR,
            BARK if state == Tree::Bare => block(HOLLOW_TRUNK),
            BARK => Voxel::AIR,
            _ => v,
        },
        Tree::Returned => if ours || back && v == Voxel::AIR { wild } else { v },
    };
    (next != v).then_some(next)
}

impl Game {
    fn grip(&self, r: &Region) -> Option<&Grip> {
        self.progress.memory.grips.iter().find(|g| g.planet == self.planet.seed && g.hash == r.hash)
    }

    fn root_cut(&self, r: &Region) -> Option<f64> {
        self.grip(r).and_then(|g| g.cut)
    }

    /// The region around the player and when its root was cut.
    pub fn held_woods(&self) -> Option<(Region, Option<f64>)> {
        self.strangling.region.map(|r| (r, self.root_cut(&r)))
    }

    /// Bees do well among its flowers.
    pub(super) fn nectar(&self) -> f64 {
        let year = self.world_year();
        let among = self.held_woods().is_some_and(|(r, cut)| matches!(r.tree(self.astronaut, year, cut), Tree::Taken | Tree::Held));
        if among { NECTAR } else { 1.0 }
    }

    pub(super) fn tick_strangler(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        self.strangling.round += dt;
        if self.strangling.round < ROUND_S {
            return 0;
        }
        self.strangling.round = 0.0;
        let planet = self.planet.seed;
        let region = (self.mode != Mode::Mothership).then(|| strangler::at(&self.generator, self.planet.radius_m, self.astronaut)).flatten();
        if self.strangling.planet != planet || self.strangling.region != region {
            self.strangling.done.clear();
            self.strangling.wild = Default::default();
            self.strangling.stamp += 1;
            (self.strangling.planet, self.strangling.region) = (planet, region);
        }
        let Some(r) = region else { return 0 };
        let mut changed = self.watch_root(&r, chunks);
        self.tell_woods(&r, chunks);
        if changed > 0 || !self.party.leads() {
            return changed;
        }
        let (year, cut) = (self.world_year(), self.root_cut(&r));
        let mut waiting = Vec::new();
        for _ in 0..LOOKS + AHEAD {
            let Some(column) = self.next_woods(&r, year, &waiting, chunks) else { break };
            if cut.is_some() && !self.wild_ready(&column, year, cut, chunks) {
                waiting.push((column[0].x, column[0].y));
                if waiting.len() >= AHEAD {
                    break;
                }
                continue;
            }
            let mut cells = Cells::new();
            for pos in column {
                cells.extend(self.take_chunk(&r, pos, year, cut, chunks));
            }
            if !cells.is_empty() {
                changed += self.lay(&cells, chunks);
                break;
            }
        }
        changed
    }

    /// Plants the mother root the first time its ground is seen, and notices
    /// when it is gone, whoever took it.
    fn watch_root(&mut self, r: &Region, chunks: &mut ChunkStreamer) -> usize {
        let (grid, planet) = (chunks.grid, self.planet.seed);
        let get = |chunks: &ChunkStreamer, at: (ChunkPos, [u8; 3])| chunks.chunks.get(&at.0).map(|c| c.get(at.1[0].into(), at.1[1].into(), at.1[2].into()));
        let Some(g) = self.grip(r).copied() else {
            let up = r.center.normalize();
            let ground = up * self.generator.surface_radius(to_core(up), self.planet.radius_m);
            let column: Option<Vec<_>> = (-8..=8).rev().map(|h| { let at = grid.cell(ground + up * f64::from(h)); get(chunks, at).map(|v| (at, v)) }).collect();
            let Some(column) = column else { return 0 };
            // A friend who led here before may have planted or cut it.
            let old = column.iter().find(|(_, v)| v.id == MOTHER_ROOT);
            let foot = column.iter().find(|(_, v)| v.is_solid() && !matches!(v.id, BARK | FOLIAGE | VINE) && !ours(v.id));
            let Some(foot) = old.or(foot).map(|(at, _)| *at) else { return 0 };
            let gone = old.is_none() && column.iter().any(|(_, v)| v.id == HOLLOW_TRUNK);
            let root = if old.is_some() { foot } else { grid.offset(foot.0, foot.1, [0, 0, 3]) };
            let mut cells = Cells::new();
            if old.is_none() && !gone {
                for x in -3_i32..=3 {
                    for y in -3_i32..=3 {
                        for h in 0..=3_i32 {
                            let at = grid.offset(foot.0, foot.1, [x, y, h]);
                            let Some(v) = get(chunks, at) else { return 0 };
                            let wide = f64::from(3 - h) + 0.4;
                            if f64::from(x * x + y * y) <= wide * wide && !(v.is_solid() && !matches!(v.id, BARK | FOLIAGE)) {
                                cells.push((at.0, at.1, block(if at == root { MOTHER_ROOT } else { HOLLOW_TRUNK })));
                            }
                        }
                    }
                }
                if !self.party.leads() {
                    return 0;
                }
            }
            let grips = &mut self.progress.memory.grips;
            if grips.len() >= MAX_GRIPS {
                grips.remove(0);
            }
            grips.push(Grip { planet, hash: r.hash, root, cut: gone.then(|| self.environment.time_s / YEAR_S + self.progress.years) });
            return self.lay(&cells, chunks);
        };
        if g.cut.is_some() || get(chunks, g.root).is_none_or(|v| v.id == MOTHER_ROOT) {
            return 0;
        }
        self.root_died(r);
        0
    }

    fn root_died(&mut self, r: &Region) {
        let (planet, year, clock) = (self.planet.seed, self.world_year(), self.world_clock());
        if let Some(g) = self.progress.memory.grips.iter_mut().find(|g| g.planet == planet && g.hash == r.hash) {
            g.cut = Some(year);
        }
        self.strangling.done.clear();
        self.strangling.stamp += 1;
        self.progress.xp += CUT_XP;
        let share = r.held_share(year);
        // The animals that ate from those trees go hungry with them.
        let biome = self.generator.biome_at(to_core(r.center.normalize()));
        let web = crate::universe::foodweb::Web::new(planet, biome);
        let eaters: std::collections::BTreeSet<u8> = web.links.iter().filter(|l| matches!(l.to, crate::universe::foodweb::Who::Plant(_))).map(|l| l.from).collect();
        for niche in eaters.into_iter().filter(|_| share > 0.0) {
            let place = crate::ecomemory::place(web.animals[usize::from(niche)].biome_id, r.center);
            self.progress.memory.thin(planet, place, niche, HUNGER * share, clock);
        }
        self.chronicle(format!("A raiz-mãe de uma dona-da-mata foi cortada; {:.0}% da mata vivia dela.", share * 100.0));
        let text = if share < 0.05 {
            "A raiz-mãe morreu a tempo. As árvores ainda viviam por conta própria e vão se recuperar em um ano.".into()
        } else {
            format!("A raiz-mãe morreu. A mata nova se recupera em um ano, mas {:.0}% das árvores só estavam de pé por causa dela. Essas vão cair, e os animais que comiam ali vão sentir. Uma mata nova leva uns {RETURN_YEARS:.0} anos.", share * 100.0)
        };
        self.vesper.announce("root_cut", Mood::Info, text);
    }

    /// The closest column that this year has not looked at and that is not
    /// `waiting` for its wild forest.
    fn next_woods(&self, r: &Region, year: f64, waiting: &[(i64, i64)], chunks: &ChunkStreamer) -> Option<Vec<ChunkPos>> {
        let (grid, me, done) = (chunks.grid, self.astronaut, &self.strangling.done);
        let reach = r.reach(year) + 45.0;
        let due = |p: &ChunkPos| done.get(p).is_none_or(|y| *y < year as i64);
        let far = |p: &ChunkPos| grid.chunk_center(*p).distance_squared(me);
        let near = |p: &&ChunkPos| (grid.chunk_center(**p).normalize() * r.center.length()).distance(r.center) < reach;
        let next = *chunks.chunks.keys().filter(|p| due(p) && !waiting.contains(&(p.x, p.y))).filter(near).min_by(|a, b| far(a).total_cmp(&far(b)))?;
        let mut column: Vec<_> = chunks.chunks.keys().filter(|p| (p.x, p.y) == (next.x, next.y) && due(p)).copied().collect();
        column.sort_by_key(|p| p.z);
        Some(column)
    }

    /// Does the wild forest come back to this chunk now? Only once, when its
    /// year is crossed.
    fn comes_back(&self, pos: ChunkPos, year: f64, cut: Option<f64>) -> bool {
        let then = self.progress.memory.taken.iter().find(|c| c.planet == self.planet.seed && c.chunk == pos).map(|c| c.year);
        cut.map(|c| c + RETURN_YEARS).zip(then).is_some_and(|(due, then)| then < due && year >= due)
    }

    /// Has every chunk that needs it been generated again? A dead forest is
    /// undone from what grew there first, and that takes too long for a frame.
    fn wild_ready(&self, column: &[ChunkPos], year: f64, cut: Option<f64>, chunks: &ChunkStreamer) -> bool {
        let mut known = self.strangling.wild.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut ready = true;
        for pos in column.iter().copied().filter(|p| self.comes_back(*p, year, cut) || chunks.chunks.get(p).is_some_and(|c| wooded(c))) {
            match known.get(&pos) {
                Some(Some(_)) => {}
                Some(None) => ready = false,
                None => {
                    ready = false;
                    known.insert(pos, None);
                    let (out, seed, radius) = (self.strangling.wild.clone(), self.planet.seed, self.planet.radius_m);
                    rayon::spawn(move || {
                        let made = ChunkData::generate(pos, &crate::universe::planet::PlanetGenerator::new(seed), radius);
                        out.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(pos, Some(Arc::new(made)));
                    });
                }
            }
        }
        ready
    }

    /// Brings one chunk up to this year.
    fn take_chunk(&mut self, r: &Region, pos: ChunkPos, year: f64, cut: Option<f64>, chunks: &ChunkStreamer) -> Cells {
        self.strangling.done.insert(pos, year as i64);
        let planet = self.planet.seed;
        let old = self.progress.memory.taken.iter().position(|c| c.planet == planet && c.chunk == pos);
        let cells = self.woods_for(r, pos, year, cut, chunks);
        let all = &mut self.progress.memory.taken;
        if let Some(k) = old {
            all[k].year = year;
        } else if !cells.is_empty() {
            if all.len() >= MAX_TAKEN {
                all.remove(0);
            }
            all.push(petrify::Crust { planet, chunk: pos, year });
        }
        cells
    }

    fn woods_for(&self, r: &Region, pos: ChunkPos, year: f64, cut: Option<f64>, chunks: &ChunkStreamer) -> Cells {
        let (grid, planet) = (chunks.grid, self.planet.seed);
        let mut cells = Cells::new();
        let Some(chunk) = chunks.chunks.get(&pos) else { return cells };
        let back = self.comes_back(pos, year, cut);
        if !back && !wooded(chunk) {
            return cells;
        }
        // An unreadable record counts as built: it is left alone.
        let Some(edits) = chunks.store.as_ref().map_or(Some(Default::default()), |s| s.load(planet, pos).ok()) else { return cells };
        // While the root lives only untouched cells change: what is there is
        // what was generated.
        let wild = match cut {
            None => chunk.clone(),
            Some(_) => {
                let mut known = self.strangling.wild.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                let Some(wild) = known.remove(&pos).flatten() else { return cells };
                wild
            }
        };
        let built = edits.values().any(|v| crate::rendering::building_blocks::in_range(v.id) && !ours(v.id) || v.id == crate::voxel::block::PLANKS);
        let size = CHUNK_SIZE as i64;
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                let p = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, 16.0);
                let state = r.tree(p, year, cut);
                if state == Tree::Free {
                    continue;
                }
                let age = r.age(p, cut.map_or(year, |c| c.min(year)));
                let hash = crate::core::seed::spatial_seed(r.hash, 0x4c45_4146, pos.x * size + x as i64, pos.y * size + y as i64, 0);
                // Gardens in caves are not part of the forest.
                let mut floor = None;
                for z in 0..CHUNK_SIZE {
                    let was = wild.get(x, y, z);
                    if !matches!(was.id, BARK | FOLIAGE | VINE) {
                        continue;
                    }
                    let floor = *floor.get_or_insert_with(|| self.generator.surface_radius(to_core(p.normalize()), self.planet.radius_m) - 4.0);
                    if grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5).length() < floor {
                        continue;
                    }
                    let made = edits.contains_key(&(ChunkData::index(x, y, z) as u16));
                    let grain = crate::core::seed::mix64(hash ^ z as u64);
                    if let Some(next) = change(state, chunk.get(x, y, z), was, made, age, grain, back && !built) {
                        cells.push((pos, [x as u8, y as u8, z as u8], next));
                    }
                }
            }
        }
        cells
    }

    fn tell_woods(&mut self, r: &Region, chunks: &ChunkStreamer) {
        let (planet, year, cut) = (self.planet.seed, self.world_year(), self.root_cut(r));
        if self.mode != Mode::Foot || cut.is_some() || r.age(self.astronaut, year) < 0.0 || self.cave_depth() > 3.0 || self.grip(r).is_none() || !self.awakened_ruins.insert(crate::sensors::found_key(planet, r.hash)) {
            return;
        }
        self.progress.xp += FOUND_XP;
        self.chronicle(format!("Uma dona-da-mata: um parasita tomou {:.0} m de floresta.", r.reach(year)));
        let at = self.root_place(r, chunks);
        self.vesper.announce("strangler", Mood::Info, format!("Essas folhas vermelhas não são da árvore. É um parasita, a dona-da-mata, e tudo sai de uma raiz só: {}. Dá para cortar, mas quem está preso a ela há mais de {HOLD_YEARS:.0} anos morre junto. Hoje são {:.0}% da área.", self.bearing_text(at), r.held_share(year) * 100.0));
    }

    fn root_place(&self, r: &Region, chunks: &ChunkStreamer) -> DVec3 {
        self.grip(r).map_or(r.center, |g| chunks.grid.chunk_point(g.root.0, f64::from(g.root.1[0]) + 0.5, f64::from(g.root.1[1]) + 0.5, f64::from(g.root.1[2]) + 0.5))
    }

    pub(super) fn woods_news(&self, left: f64) -> Vec<String> {
        let Some(r) = strangler::at(&self.generator, self.planet.radius_m, self.astronaut) else { return Vec::new() };
        let (then, now) = (left / YEAR_S, self.world_year());
        if !self.awakened_ruins.contains(&crate::sensors::found_key(self.planet.seed, r.hash)) || (self.astronaut.normalize() * r.center.length()).distance(r.center) > TOLD_M {
            return Vec::new();
        }
        let old = |year: f64| r.tree(r.center, year, self.root_cut(&r));
        let text = match self.root_cut(&r) {
            None if r.reach(now) - r.reach(then) >= 5.0 => format!("A dona-da-mata avançou {:.0} m; {:.0}% da área já vive dela.", r.reach(now) - r.reach(then), r.held_share(now) * 100.0),
            Some(_) if old(then) != old(now) => match old(now) {
                Tree::Fallen => "Os troncos que a dona-da-mata deixou ocos caíram.".into(),
                Tree::Returned => "Onde a dona-da-mata viveu cresceu uma mata nova.".into(),
                _ => return Vec::new(),
            },
            _ => return Vec::new(),
        };
        vec![text]
    }

    /// Lines about the parasite for the expedition page.
    pub fn woods_reading(&self) -> Option<Vec<String>> {
        let (r, cut) = self.held_woods().filter(|_| self.mode == Mode::Foot)?;
        let year = self.world_year();
        let age = r.age(self.astronaut, year);
        let mut out = vec![match r.tree(self.astronaut, year, cut) {
            Tree::Free if cut.is_some() || age == f64::NEG_INFINITY => "O parasita não chega até aqui.".into(),
            Tree::Free => format!("O parasita chega aqui em uns {:.0} anos.", -age),
            Tree::Taken => format!("Parasita aqui há uns {age:.0} anos; as árvores ainda vivem sem ele."),
            Tree::Held => format!("Parasita aqui há uns {age:.0} anos; as árvores vivem dele."),
            Tree::Recovered => "As árvores daqui se recuperaram.".into(),
            Tree::Bare => "As árvores daqui morreram com o parasita.".into(),
            Tree::Fallen => "Os troncos mortos caíram.".into(),
            Tree::Returned => "Uma mata nova cresceu aqui.".into(),
        }];
        match cut {
            None => out.push(format!("Alcance: {:.0} m{} · {:.0}% da área vive dele", r.reach(year), if r.grows(year) { format!(", cresce {} m por ano", format!("{:.1}", r.pace).replace('.', ",")) } else { String::new() }, r.held_share(year) * 100.0)),
            Some(c) => out.push(format!("Raiz-mãe cortada há {:.0} ano(s)", year - c)),
        }
        Some(out)
    }

    /// `/tp parasita`: beside the mother root of the closest one.
    pub fn visit_woods(&mut self) -> String {
        let radius = self.planet.radius_m;
        let Some(r) = strangler::closest(&self.generator, radius, self.astronaut) else {
            return "Nenhuma dona-da-mata neste mundo (só em universos v20 ou mais novos, em mundos vivos com floresta).".into();
        };
        let up = (r.center + crate::universe::v10::frame(r.center.normalize()).0 * 7.0).normalize();
        self.astronaut = up * (self.generator.surface_radius(to_core(up), radius) + 3.0);
        self.foot_velocity = DVec3::ZERO;
        "Teleportado para uma mata tomada por um parasita.".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{universe::strangler::tests::worlds, voxel::storage::DeltaStore};
    fn in_the_woods() -> (Game, ChunkStreamer, Region) {
        for planet in worlds() {
            let mut g = Game::new(planet, 11);
            let radius = g.planet.radius_m;
            let Some(r) = strangler::closest(&g.generator, radius, DVec3::X) else { continue };
            g.mode = Mode::Foot;
            g.inventory.set_creative(false);
            g.visit_woods();
            let mut s = ChunkStreamer::with_store(g.planet.seed, radius, Some(Arc::new(DeltaStore::in_memory())));
            let home = s.grid.chunk(g.astronaut);
            for x in -1..=1 {
                for y in -1..=1 {
                    for z in -2..=3 {
                        let pos = ChunkPos { x: home.x + x, y: home.y + y, z: home.z + z };
                        s.chunks.insert(pos, Arc::new(ChunkData::generate(pos, &g.generator, radius)));
                    }
                }
            }
            if count(&s, BARK) > 60 && count(&s, FOLIAGE) > 300 {
                return (g, s, r);
            }
        }
        panic!("no forest");
    }

    fn count(s: &ChunkStreamer, id: u16) -> usize {
        s.chunks.values().map(|c| c.voxels().iter().filter(|v| v.id == id).count()).sum()
    }

    fn settle(g: &mut Game, s: &mut ChunkStreamer) -> usize {
        let mut idle = 0;
        let mut all = 0;
        while idle < 12 {
            g.vesper.current = None;
            let n = g.tick_strangler(0.3, s);
            let waits = g.strangling.wild.lock().unwrap().values().any(Option::is_none);
            idle = if n > 0 || waits { 0 } else { idle + 1 };
            all += n;
            if waits {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
        all
    }

    fn cut(g: &mut Game, s: &mut ChunkStreamer) {
        let root = g.progress.memory.grips[0].root;
        s.edit(root.0, root.1, Voxel::AIR).unwrap();
        g.tick_strangler(0.3, s);
        assert!(g.progress.memory.grips[0].cut.is_some());
    }

    #[test]
    fn a_held_forest_dies_with_its_root_and_returns_decades_later() {
        let (mut g, mut s, r) = in_the_woods();
        let wild: HashMap<_, _> = s.chunks.iter().map(|(p, c)| (*p, c.clone())).collect();
        let slowest = s.chunks.keys().map(|p| { let t = std::time::Instant::now(); g.woods_for(&r, *p, 100.0, None, &s); t.elapsed().as_micros() }).max();
        println!("slowest chunk {slowest:?} us");
        g.progress.years += 120.0;
        let xp = g.progress.xp;
        settle(&mut g, &mut s);
        assert_eq!((count(&s, MOTHER_ROOT), g.progress.xp), (1, xp + FOUND_XP));
        let (bark, leaves) = (count(&s, BARK), count(&s, FOLIAGE));
        println!("left: bark {bark} leaves {leaves}; hollow {} parasite {}", count(&s, HOLLOW_TRUNK), count(&s, PARASITE_LEAVES));
        assert!(bark == 0 && leaves * 50 < count(&s, PARASITE_LEAVES), "nearly all of it lives by the parasite");
        assert!(count(&s, HOLLOW_TRUNK) > 60 && count(&s, PARASITE_LEAVES) > 300 && g.nectar() > 1.0);
        assert_eq!(settle(&mut g, &mut s), 0, "once a year is enough");
        // Loading again adds nothing.
        let memory: crate::ecomemory::Memory = ron::from_str(&ron::to_string(&g.progress.memory).unwrap()).unwrap();
        assert!(memory.grips == g.progress.memory.grips && memory.taken == g.progress.memory.taken && memory.grips[0].valid());
        g.strangling = Default::default();
        assert_eq!(settle(&mut g, &mut s), 0);

        let patches = g.progress.memory.patches.len();
        cut(&mut g, &mut s);
        assert_eq!(g.progress.xp, xp + FOUND_XP + CUT_XP);
        assert!(g.progress.memory.patches.len() > patches, "the animals feel it");
        settle(&mut g, &mut s);
        assert!(count(&s, PARASITE_LEAVES) == 0 && count(&s, HOLLOW_TRUNK) > 60 && g.nectar() == 1.0);
        let left = g.world_clock();
        g.progress.years += 16.0;
        settle(&mut g, &mut s);
        assert!(count(&s, HOLLOW_TRUNK) < 60 && count(&s, BARK) == 0, "only the mound is left");
        assert!(g.woods_news(left)[0].contains("caíram"));
        g.progress.years += 16.0;
        settle(&mut g, &mut s);
        let same = wild.iter().map(|(p, c)| c.voxels().iter().zip(s.chunks[p].voxels()).filter(|(a, b)| matches!(a.id, BARK | FOLIAGE) && a == b).count()).sum::<usize>();
        let all = wild.values().map(|c| c.voxels().iter().filter(|v| matches!(v.id, BARK | FOLIAGE)).count()).sum::<usize>();
        assert!(same * 100 > all * 98, "{same} of {all}");
        // It returns once: a tree felled after that stays down.
        let (pos, xyz) = wild.iter().find_map(|(p, c)| c.voxels().iter().position(|v| v.id == BARK).map(|i| (*p, [(i % 32) as u8, (i / 32 % 32) as u8, (i / 1024) as u8]))).unwrap();
        let get = |s: &ChunkStreamer| s.chunks[&pos].get(xyz[0].into(), xyz[1].into(), xyz[2].into());
        assert_eq!(get(&s).id, BARK);
        s.edit(pos, xyz, Voxel::AIR).unwrap();
        g.progress.years += 5.0;
        settle(&mut g, &mut s);
        assert_eq!(get(&s), Voxel::AIR);
        assert!(ron::from_str::<crate::ecomemory::Memory>("()").unwrap().grips.is_empty());
    }

    #[test]
    fn an_early_cut_gives_the_forest_back() {
        // Cut in the year in which the first trees are only taken.
        let (g, mut s, r) = in_the_woods();
        let p = *s.chunks.iter().max_by_key(|(_, c)| c.voxels().iter().filter(|v| v.id == FOLIAGE).count()).unwrap().0;
        let middle = s.grid.chunk_center(p);
        let came = (-60..200).map(f64::from).find(|y| r.age(middle, *y) > 0.0).unwrap();
        let taken = g.woods_for(&r, p, came + 9.0, None, &s);
        let leaves = taken.iter().filter(|c| c.2.id == PARASITE_LEAVES).count();
        assert!(leaves > 20, "{leaves}");
        let before = s.chunks[&p].clone();
        s.edit_many(&taken.iter().filter(|c| c.2.id == PARASITE_LEAVES).copied().collect::<Vec<_>>()).unwrap();
        g.strangling.wild.lock().unwrap().insert(p, Some(before.clone()));
        let healed = g.woods_for(&r, p, came + 11.0, Some(came + 9.5), &s);
        s.edit_many(&healed).unwrap();
        let young = |x: usize, y: usize| r.age(s.grid.chunk_point(p, x as f64 + 0.5, y as f64 + 0.5, 16.0), came + 9.5) < HOLD_YEARS;
        for x in 0..32 {
            for y in 0..32 {
                for z in 0..32 {
                    if young(x, y) {
                        assert_eq!(s.chunks[&p].get(x, y, z), before.get(x, y, z));
                    }
                }
            }
        }
    }

    #[test]
    fn what_people_made_is_left_alone() {
        let (mut g, mut s, _) = in_the_woods();
        let up = g.astronaut.normalize();
        // A hut of raw logs, and a tree planted by hand.
        let made: Vec<_> = (0..6).map(|k| s.grid.cell(g.astronaut + up * f64::from(8 + k))).collect();
        for (k, (pos, x)) in made.iter().enumerate() {
            s.edit(*pos, *x, block(if k < 3 { BARK } else { FOLIAGE })).unwrap();
        }
        g.progress.years += 100.0;
        settle(&mut g, &mut s);
        cut(&mut g, &mut s);
        for _ in 0..4 {
            g.progress.years += 12.0;
            settle(&mut g, &mut s);
        }
        for (k, (pos, x)) in made.iter().enumerate() {
            assert_eq!(s.chunks[pos].get(x[0].into(), x[1].into(), x[2].into()).id, if k < 3 { BARK } else { FOLIAGE });
        }
    }
}
