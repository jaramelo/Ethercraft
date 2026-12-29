//! Fallen arks in play: the log in the bridge, the heart that can be fed or
//! taken, and a forest that the years carry out of the hull or dry up. The
//! cells that change are worked out off the main thread and only written over
//! what the ark itself had put there.
use super::*;
use crate::{
    ecomemory::YEAR_S,
    rendering::building_blocks::{PLAQUE, SHIP_HEART},
    tools::RTG_CELL,
    universe::hulk::{self, Hulk, Life, Part, FULL, OUTSIDE, REACH},
    vesper::Mood,
    voxel::{block::Voxel, chunk::ChunkPos, cubesphere::Grid, interaction::Cell},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};

const ROUND_S: f64 = 0.2;
const NEAR_M: f64 = 150.0;
const SEEN_M: f64 = 95.0;
const TOLD_M: f64 = 1500.0;
/// Growth in a year, by itself and with a new cell in the heart.
const WILD: f64 = 1.0 / 170.0;
const FED: f64 = 1.0 / 40.0;
/// Years that a radioisotope cell lasts in the heart.
pub const CELL_YEARS: f64 = 60.0;
/// Years to lose every leaf without a heart, and to get them back.
const DRIES: f64 = 12.0;
const GREENS: f64 = 10.0;
/// A full ark gives one lost kind of animal back to the region this often.
const SHELTER_YEARS: f64 = 15.0;
const FOUND_XP: u32 = 80;
const LOG_XP: u32 = 60;
const FED_XP: u32 = 120;
pub const MAX_ARKS: usize = 128;
pub const MAX_ROOMS: usize = 4096;

/// What is known of one ark, in `ecomemory::Memory`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ark {
    pub planet: u64,
    pub hash: u64,
    pub at: DVec3,
    /// State of the forest in `year`.
    pub grow: f64,
    pub dry: f64,
    pub year: f64,
    /// Is the heart in its place, and until when does its cell last?
    pub alive: bool,
    pub fed: f64,
    pub read: bool,
    /// Year up to which it gave animals back.
    pub shelter: f64,
}

impl Ark {
    pub fn valid(&self) -> bool {
        self.at.is_finite() && (0.0..=FULL).contains(&self.grow) && (0.0..=1.0).contains(&self.dry) && self.year.is_finite() && self.fed.is_finite() && self.shelter.is_finite()
    }

    /// The forest in a later year, if nobody touches the heart.
    pub fn life(&self, year: f64) -> Life {
        let past = (year - self.year).max(0.0);
        if !self.alive {
            return Life { grow: self.grow, dry: (self.dry + past / DRIES).min(1.0) };
        }
        let fast = (self.fed.min(year) - self.year).clamp(0.0, past);
        Life { grow: (self.grow + fast * FED + (past - fast) * WILD).min(FULL), dry: (self.dry - past / GREENS).max(0.0) }
    }

    fn settle(&mut self, year: f64) {
        let l = self.life(year);
        (self.grow, self.dry, self.year) = (l.grow, l.dry, self.year.max(year));
    }
}

/// How the forest was when a chunk was last brought up to date.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Room {
    pub planet: u64,
    pub chunk: ChunkPos,
    pub grow: f64,
    pub dry: f64,
}

/// Cells of a chunk that change: place, what was there, what will be.
type Turn = (ChunkPos, Life, Vec<([u8; 3], Voxel, Voxel)>);

#[derive(Default)]
pub struct Arks {
    round: f64,
    /// The ark around the player.
    pub hulk: Option<Arc<Hulk>>,
    busy: HashSet<ChunkPos>,
    /// State that each chunk was looked at in, in small steps.
    seen: HashMap<ChunkPos, (i64, i64)>,
    ready: Arc<Mutex<Vec<Turn>>>,
}

fn steps(l: Life) -> (i64, i64) {
    ((l.grow * 100.0) as i64, (l.dry * 25.0) as i64)
}

/// What an ark has in a cell; nothing counts as air.
fn holds(p: Option<Part>) -> Option<Voxel> {
    match p {
        Some(Part::Set(v) | Part::Growth(v)) => Some(v),
        Some(Part::Footing(_)) => None,
        None => Some(Voxel::AIR),
    }
}

fn turn(h: &Hulk, pos: ChunkPos, old: Life, new: Life) -> Vec<([u8; 3], Voxel, Voxel)> {
    let mut out = Vec::new();
    h.each(pos, |[x, y, z], (a, b, c)| {
        if let Some((was, is)) = holds(h.part(a, b, c, old)).zip(holds(h.part(a, b, c, new))) {
            if was != is {
                out.push(([x as u8, y as u8, z as u8], was, is));
            }
        }
    });
    out
}

impl Game {
    fn ark(&self, h: &Hulk) -> Option<&Ark> {
        self.progress.memory.arks.iter().find(|a| a.planet == self.planet.seed && a.hash == h.hash)
    }

    /// Its record, made at the first meeting.
    fn ark_of(&mut self, h: &Hulk) -> usize {
        let planet = self.planet.seed;
        let at = h.position(Grid::new(self.planet.radius_m), (0, 0, 8));
        let all = &mut self.progress.memory.arks;
        all.iter().position(|a| a.planet == planet && a.hash == h.hash).unwrap_or_else(|| {
            if all.len() >= MAX_ARKS {
                all.remove(0);
            }
            let l = h.first();
            all.push(Ark { planet, hash: h.hash, at, grow: l.grow, dry: l.dry, year: 0.0, alive: true, fed: 0.0, read: false, shelter: 0.0 });
            all.len() - 1
        })
    }

    pub(super) fn tick_hulk(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        self.arks.round += dt;
        if self.arks.round < ROUND_S {
            return 0;
        }
        self.arks.round = 0.0;
        let found = (self.mode != Mode::Mothership).then(|| hulk::near(&self.generator, self.planet.radius_m, self.astronaut, NEAR_M).into_iter().next()).flatten();
        if self.arks.hulk.as_ref().map(|h| h.hash) != found.as_ref().map(|h| h.hash) {
            self.arks = Arks { hulk: found, ..Default::default() };
        }
        let Some(h) = self.arks.hulk.clone() else { return 0 };
        self.meet_ark(&h);
        if !self.party.leads() {
            return 0;
        }
        self.watch_heart(&h, chunks);
        self.shelter(&h);
        let changed = self.lay_turns(chunks);
        self.ask_turns(&h, chunks);
        changed
    }

    fn meet_ark(&mut self, h: &Hulk) {
        let base = h.position(Grid::new(self.planet.radius_m), (0, 0, 8));
        if self.mode != Mode::Foot || base.distance(self.astronaut) > SEEN_M || !self.awakened_ruins.insert(crate::sensors::found_key(self.planet.seed, h.hash)) {
            return;
        }
        self.ark_of(h);
        self.progress.xp += FOUND_XP;
        self.chronicle(format!("Uma arca da Diáspora caída, a {}, com uma mata dentro do casco.", h.name()));
        self.vesper.announce("ark", Mood::Info, "Isso é uma nave! Uma arca da Diáspora, partida em duas, e a carga dela brotou. Dá para entrar a pé pela rachadura do meio. O porão é escuro, mas tem cogumelo que brilha. A ponte fica na proa, e deve ter um diário lá.");
    }

    /// Notices when the heart is taken, or put back, by anyone.
    fn watch_heart(&mut self, h: &Hulk, chunks: &ChunkStreamer) {
        let c = h.cell(chunks.grid, h.heart);
        let Some(v) = chunks.chunks.get(&c.chunk).map(|k| k.get(c.xyz[0].into(), c.xyz[1].into(), c.xyz[2].into())) else { return };
        let (there, year) = (v.id == SHIP_HEART, self.world_year());
        if self.ark(h).map_or(true, |a| a.alive) == there {
            return;
        }
        let k = self.ark_of(h);
        let a = &mut self.progress.memory.arks[k];
        a.settle(year);
        a.alive = there;
        // The cell stays in the heart, but not in the years without one.
        a.fed = a.fed.min(year);
        a.shelter = year;
        let name = h.name();
        if there {
            self.chronicle(format!("O núcleo de cultivo da {name} voltou ao lugar."));
            self.vesper.announce("heart_back", Mood::Info, format!("O núcleo ligou de novo! O que ainda tem raiz rebrota em uns {GREENS:.0} anos."));
        } else {
            self.chronicle(format!("O núcleo de cultivo da {name} foi arrancado."));
            self.vesper.announce("heart_taken", Mood::Warn, format!("As luzes de cultivo apagaram. Sem o núcleo, a mata da nave seca em uns {DRIES:.0} anos e só ficam os troncos. Se quiser voltar atrás, ponha ele no mesmo lugar."));
        }
    }

    /// A full nave is a refuge: kinds that were lost around it come back.
    fn shelter(&mut self, h: &Hulk) {
        let (planet, year, clock) = (self.planet.seed, self.world_year(), self.world_clock());
        let Some(k) = self.progress.memory.arks.iter().position(|a| a.planet == planet && a.hash == h.hash) else { return };
        let a = self.progress.memory.arks[k];
        let l = a.life(year);
        if !a.alive || l.grow < OUTSIDE || l.dry > 0.0 || year - a.shelter < SHELTER_YEARS {
            return;
        }
        let up = a.at.normalize();
        let web = crate::universe::foodweb::Web::new(planet, self.generator.biome_at(to_core(up)));
        let mut turns = ((year - a.shelter) / SHELTER_YEARS) as usize;
        let mut back = 0;
        for (niche, s) in web.animals.iter().enumerate() {
            if turns > 0 && self.progress.memory.reintroduce(planet, crate::ecomemory::place(s.biome_id, up), niche as u8, clock) {
                turns -= 1;
                back += 1;
            }
        }
        self.progress.memory.arks[k].shelter = year;
        if back > 0 {
            self.chronicle(format!("{back} espécie(s) sumida(s) da região voltaram a partir da {}.", h.name()));
            self.vesper.announce("ark_shelter", Mood::Info, "Os bichos que tinham sumido daqui estavam abrigados na nave, e estão saindo de novo.");
        }
    }

    /// Asks for what the years changed in the chunks closest to the player.
    fn ask_turns(&mut self, h: &Arc<Hulk>, chunks: &ChunkStreamer) {
        let (planet, year, grid) = (self.planet.seed, self.world_year(), chunks.grid);
        let now = self.ark(h).map_or_else(|| Ark { planet, hash: h.hash, at: DVec3::ZERO, grow: h.first().grow, dry: 0.0, year: 0.0, alive: true, fed: 0.0, read: false, shelter: 0.0 }.life(year), |a| a.life(year));
        let base = h.position(grid, (0, 0, 8));
        let due = |p: &&ChunkPos| self.arks.seen.get(p) != Some(&steps(now)) && !self.arks.busy.contains(p) && grid.chunk_center(**p).distance(base) < REACH + 30.0;
        let far = |p: &ChunkPos| grid.chunk_center(*p).distance_squared(self.astronaut);
        let mut next: Vec<ChunkPos> = chunks.chunks.keys().filter(due).copied().collect();
        next.sort_by(|a, b| far(a).total_cmp(&far(b)));
        for pos in next.into_iter().take(4usize.saturating_sub(self.arks.busy.len())) {
            let old = self.progress.memory.ark_rooms.iter().find(|r| r.planet == planet && r.chunk == pos).map_or(h.first(), |r| Life { grow: r.grow, dry: r.dry });
            if steps(old) == steps(now) {
                self.arks.seen.insert(pos, steps(now));
                continue;
            }
            self.arks.busy.insert(pos);
            let (h, out) = (h.clone(), self.arks.ready.clone());
            rayon::spawn(move || {
                let cells = turn(&h, pos, old, now);
                out.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((pos, now, cells));
            });
        }
    }

    /// Writes what came ready; what anyone changed in the meantime stays.
    fn lay_turns(&mut self, chunks: &mut ChunkStreamer) -> usize {
        let ready = std::mem::take(&mut *self.arks.ready.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        let (planet, me) = (self.planet.seed, self.astronaut);
        let mut cells = Vec::new();
        for (pos, life, turned) in ready {
            self.arks.busy.remove(&pos);
            // Gone out of reach: it is asked again when it is back.
            let Some(chunk) = chunks.chunks.get(&pos) else { continue };
            self.arks.seen.insert(pos, steps(life));
            for (x, was, is) in turned {
                let blocks = is.is_solid() && Cell { chunk: pos, xyz: x }.center(chunks.grid).distance(me) < 2.2;
                if chunk.get(x[0].into(), x[1].into(), x[2].into()) == was && !blocks {
                    cells.push((pos, x, is));
                }
            }
            let all = &mut self.progress.memory.ark_rooms;
            let room = Room { planet, chunk: pos, grow: life.grow, dry: life.dry };
            match all.iter_mut().find(|r| r.planet == planet && r.chunk == pos) {
                Some(r) => *r = room,
                None => {
                    if all.len() >= MAX_ROOMS {
                        all.remove(0);
                    }
                    all.push(room);
                }
            }
        }
        self.lay(&cells, chunks)
    }

    /// Right click on the heart: a radioisotope cell in hand feeds it.
    pub fn use_heart(&mut self, cell: Cell, voxel: Voxel) -> bool {
        if voxel.id != SHIP_HEART {
            return false;
        }
        let home = hulk::near(&self.generator, self.planet.radius_m, self.astronaut, REACH).into_iter().find(|h| h.local(cell) == Some(h.heart));
        let Some(h) = home else {
            self.chat.print("Longe da nave o núcleo só ilumina. No pedestal de onde saiu ele volta a cuidar da mata.");
            return true;
        };
        let (k, year) = (self.ark_of(&h), self.world_year());
        let a = self.progress.memory.arks[k];
        let held = self.inventory.slots[self.inventory.selected];
        if held.id != RTG_CELL || held.count == 0 {
            let l = a.life(year);
            self.chat.print(format!("Núcleo de cultivo da {}: {}.", h.name(), state(l, true)));
            self.chat.print(if a.fed > year { format!("A célula dura mais {:.0} anos.", a.fed - year) } else { format!("Funciona no fim da reserva. Com uma Célula de radioisótopo na mão, clique aqui: por {CELL_YEARS:.0} anos a mata cresce quatro vezes mais depressa.") });
            return true;
        }
        if a.fed > year {
            self.chat.print(format!("Já há uma célula nova no núcleo, para mais {:.0} anos.", a.fed - year));
            return true;
        }
        self.inventory.consume_selected();
        let a = &mut self.progress.memory.arks[k];
        a.settle(year);
        a.fed = year + CELL_YEARS;
        self.progress.xp += FED_XP;
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.chronicle(format!("O núcleo de cultivo da {} recebeu uma célula nova.", h.name()));
        self.vesper.announce("heart_fed", Mood::Info, "Ouviu? As bombas ligaram! Agora a mata vai crescer bem mais depressa. Volte daqui a umas décadas: ela não vai caber no casco.");
        true
    }

    /// Right click on the plaque of a bridge.
    pub fn read_ark_log(&mut self, cell: Cell, voxel: Voxel) -> bool {
        if voxel.id != PLAQUE {
            return false;
        }
        let Some(h) = hulk::near(&self.generator, self.planet.radius_m, self.astronaut, REACH).into_iter().find(|h| h.local(cell) == Some(h.log)) else { return false };
        let year = self.world_year();
        let k = self.ark_of(&h);
        self.chat.print(format!("Diário da arca {}, última entrada, há {:.0} anos:", h.name(), f64::from(h.fell) + year));
        self.chat.print(h.fate());
        self.chat.print("\"O núcleo de cultivo ainda funciona, no porão da popa. Vou deixar as luzes acesas para o que brotar.\"");
        let a = &mut self.progress.memory.arks[k];
        if !std::mem::replace(&mut a.read, true) {
            self.progress.xp += LOG_XP;
            let at = h.position(Grid::new(self.planet.radius_m), h.heart);
            self.vesper.announce("ark_log", Mood::Info, format!("O piloto deixou as luzes acesas para as plantas, e elas continuam acesas até hoje. O núcleo está no porão, {}. Dá para alimentar com uma célula de radioisótopo, ou levar embora. Só que a mata vive dele.", self.bearing_text(at)));
        }
        true
    }

    /// Birds that nest in the hull wheel over it.
    pub(super) fn ark_roost(&self) -> Option<DVec3> {
        let h = self.arks.hulk.as_ref()?;
        let l = self.ark(h).map_or(h.first(), |a| a.life(self.world_year()));
        (l.dry < 0.5).then(|| h.position(Grid::new(self.planet.radius_m), (0, 0, 20)))
    }

    pub(super) fn ark_news(&self, left: f64) -> Vec<String> {
        let (then, now, planet, me) = (left / YEAR_S, self.world_year(), self.planet.seed, self.astronaut);
        let Some(a) = self.progress.memory.arks.iter().find(|a| a.planet == planet && a.at.distance(me) < TOLD_M) else { return Vec::new() };
        let (old, new) = (a.life(then), a.life(now));
        let text = if new.dry >= 1.0 && old.dry < 1.0 {
            "Sem o núcleo, a mata da nave caída secou: ficaram os troncos dentro do casco."
        } else if old.dry > 0.0 && new.dry <= 0.0 {
            "A mata da nave caída está verde de novo."
        } else if old.grow < OUTSIDE + 0.1 && new.grow >= OUTSIDE + 0.1 {
            "A mata da nave caída não coube no casco e está crescendo do lado de fora."
        } else if new.grow - old.grow > 0.15 {
            "A mata da nave caída cresceu: há mais verde no convés e no porão."
        } else {
            return Vec::new();
        };
        vec![text.into()]
    }

    /// Short state for the atlas.
    pub(super) fn ark_state(&self, key: u64) -> Option<(u32, String)> {
        let a = self.progress.memory.arks.iter().find(|a| a.planet == self.planet.seed && a.hash == key)?;
        let l = a.life(self.world_year());
        Some((steps(l).0 as u32 / 10 + if a.alive { 0 } else { 100 }, state(l, a.alive)))
    }

    /// Lines about the ark at hand for the expedition page.
    pub fn ark_reading(&self) -> Option<Vec<String>> {
        let h = self.arks.hulk.as_ref().filter(|_| self.mode == Mode::Foot)?;
        let a = self.ark(h)?;
        let year = self.world_year();
        let l = a.life(year);
        let grid = Grid::new(self.planet.radius_m);
        let mut out = vec![format!("{} · caiu há {:.0} anos", h.name(), f64::from(h.fell) + year), capital(&state(l, a.alive))];
        out.push(match (a.alive, a.fed > year) {
            (false, _) => "Núcleo arrancado; no mesmo pedestal ele volta a funcionar".into(),
            (true, true) => format!("Núcleo com célula nova, por mais {:.0} anos", a.fed - year),
            (true, false) => "Núcleo no fim da reserva".into(),
        });
        out.push(if a.read { format!("Núcleo: {}", self.bearing_text(h.position(grid, h.heart))) } else { format!("Diário de bordo: {}", self.bearing_text(h.position(grid, h.log))) });
        Some(out)
    }

    /// `/tp arca`: beside the gap in the hull of the closest one.
    pub fn visit_ark(&mut self) -> String {
        let radius = self.planet.radius_m;
        let Some(h) = hulk::closest(&self.generator, radius, self.astronaut) else {
            return "Nenhuma arca caída neste mundo (só em universos v21, em mundos vivos).".into();
        };
        let up = h.position(Grid::new(radius), h.gate()).normalize();
        self.astronaut = up * (self.generator.surface_radius(to_core(up), radius) + 2.0);
        self.foot_velocity = DVec3::ZERO;
        format!("Teleportado para a arca {}.", h.name())
    }
}

fn state(l: Life, alive: bool) -> String {
    match () {
        () if l.dry >= 1.0 => "mata seca, só troncos".into(),
        () if !alive => format!("mata secando, {:.0}% das folhas caíram", l.dry * 100.0),
        () if l.dry > 0.0 => format!("mata rebrotando, faltam {:.0}% das folhas", l.dry * 100.0),
        () if l.grow >= FULL => "mata completa, dentro e fora do casco".into(),
        () if l.grow >= OUTSIDE + 0.05 => format!("mata já fora do casco, {:.0}% do que pode crescer", l.grow / FULL * 100.0),
        () => format!("mata dentro do casco, {:.0}% do que pode crescer", l.grow / FULL * 100.0),
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        universe::{hulk::tests::worlds, vegetation::{BARK, FOLIAGE, VINE}},
        voxel::{chunk::ChunkData, storage::DeltaStore},
    };

    /// A player beside an ark, all of it loaded.
    fn aboard() -> (Game, ChunkStreamer, Arc<Hulk>) {
        let mut g = Game::new(worlds().next().unwrap(), 11);
        g.mode = Mode::Foot;
        g.inventory.set_creative(false);
        assert!(g.visit_ark().starts_with("Teleportado"));
        let radius = g.planet.radius_m;
        let h = hulk::near(&g.generator, radius, g.astronaut, NEAR_M).swap_remove(0);
        let mut s = ChunkStreamer::with_store(g.planet.seed, radius, Some(Arc::new(DeltaStore::in_memory())));
        let mut wanted = HashSet::new();
        for x in (-88..=88).step_by(16) {
            for y in (-88..=88).step_by(16) {
                for z in (-14..=46).step_by(15) {
                    wanted.insert(h.cell(s.grid, (x, y, z)).chunk);
                }
            }
        }
        for pos in wanted {
            s.chunks.insert(pos, Arc::new(ChunkData::generate(pos, &g.generator, radius)));
        }
        (g, s, h)
    }

    fn settle(g: &mut Game, s: &mut ChunkStreamer) -> usize {
        let (mut idle, mut all) = (0, 0);
        while idle < 8 {
            let n = g.tick_hulk(0.3, s);
            all += n;
            idle = if n > 0 || !g.arks.busy.is_empty() { 0 } else { idle + 1 };
            std::thread::sleep(std::time::Duration::from_micros(300));
        }
        all
    }

    /// Leaves and trunks within the land of the ark.
    fn count(s: &ChunkStreamer, h: &Hulk) -> (usize, usize) {
        let mut n = (0, 0);
        for (pos, c) in &s.chunks {
            h.each(*pos, |[x, y, z], (a, b, k)| {
                let v = c.get(x, y, z);
                if (a as f64).hypot(b as f64) < REACH - 1.0 && (-14..=46).contains(&k) {
                    n.0 += usize::from(matches!(v.id, FOLIAGE | VINE));
                    n.1 += usize::from(v.id == BARK);
                }
            });
        }
        n
    }

    #[test]
    fn a_fed_forest_leaves_the_hull_and_one_without_a_heart_dries() {
        let (mut g, mut s, h) = aboard();
        let xp = g.progress.xp;
        assert_eq!(settle(&mut g, &mut s), 0, "nothing changes in year 0");
        assert_eq!(g.progress.xp, xp + FOUND_XP);
        let start = count(&s, &h);
        let heart = h.cell(s.grid, h.heart);
        g.astronaut = heart.center(s.grid);
        g.inventory.slots[g.inventory.selected] = crate::inventory::Stack { id: RTG_CELL, count: 2, wear: 0 };
        let v = Voxel { id: SHIP_HEART, orientation: 0, state_data: 0 };
        assert!(g.use_heart(heart, v) && g.use_heart(heart, v));
        assert_eq!(g.inventory.slots[g.inventory.selected].count, 1, "one cell at a time");
        // A wall that a friend built in the nave, and a leaf they cut.
        let wall = h.cell(s.grid, (h.heart.0, h.heart.1, h.heart.2 + 2));
        s.edit(wall.chunk, wall.xyz, Voxel::BASALT).unwrap();

        let left = g.world_clock();
        g.progress.years += 50.0;
        assert!(settle(&mut g, &mut s) > 1500);
        let fed = count(&s, &h);
        println!("start {start:?} fed {fed:?}");
        assert!(fed.0 > start.0 * 2 && fed.1 > start.1 + 100);
        assert!(g.ark_news(left)[0].contains("lado de fora"));
        assert_eq!(s.chunks[&wall.chunk].get(wall.xyz[0].into(), wall.xyz[1].into(), wall.xyz[2].into()), Voxel::BASALT);
        assert_eq!(settle(&mut g, &mut s), 0);
        // Loading again adds nothing.
        let memory: crate::ecomemory::Memory = ron::from_str(&ron::to_string(&g.progress.memory).unwrap()).unwrap();
        assert!(memory.arks == g.progress.memory.arks && memory.ark_rooms == g.progress.memory.ark_rooms && memory.arks[0].valid());
        g.arks = Default::default();
        assert_eq!(settle(&mut g, &mut s), 0);

        s.edit(heart.chunk, heart.xyz, Voxel::AIR).unwrap();
        settle(&mut g, &mut s);
        assert!(!g.progress.memory.arks[0].alive && g.ark_roost().is_some());
        let full = g.progress.memory.arks[0].life(g.world_year());
        let left = g.world_clock();
        g.progress.years += 13.0;
        settle(&mut g, &mut s);
        let dead = count(&s, &h);
        println!("dead {dead:?}");
        // The wild trees beyond its land keep theirs.
        let mut stay = 0;
        for (pos, c) in &s.chunks {
            h.each(*pos, |[x, y, z], (a, b, k)| {
                let v = c.get(x, y, z);
                stay += usize::from(matches!(v.id, FOLIAGE | VINE) && holds(h.part(a, b, k, full)) == Some(v));
            });
        }
        assert!(stay == 0 && dead.0 < start.0 && dead.1 >= fed.1, "bare trunks, {stay}");
        assert!(g.ark_news(left)[0].contains("secou") && g.ark_roost().is_none());

        s.edit(heart.chunk, heart.xyz, v).unwrap();
        settle(&mut g, &mut s);
        g.progress.years += 11.0;
        settle(&mut g, &mut s);
        let back = count(&s, &h);
        assert!(back.0 * 10 > fed.0 * 9, "{back:?} of {fed:?}");
        assert!(ron::from_str::<crate::ecomemory::Memory>("()").unwrap().arks.is_empty());
    }

    #[test]
    fn the_log_tells_its_story_once_and_a_full_ark_shelters_animals() {
        let (mut g, mut s, h) = aboard();
        settle(&mut g, &mut s);
        let log = h.cell(s.grid, h.log);
        let plaque = Voxel { id: PLAQUE, orientation: 0, state_data: 0 };
        let xp = g.progress.xp;
        assert!(!g.read_ark_log(h.cell(s.grid, (0, 0, 3)), plaque), "other plaques are not its log");
        assert!(g.read_ark_log(log, plaque) && g.read_ark_log(log, plaque));
        assert_eq!(g.progress.xp, xp + LOG_XP);
        assert!(g.ark_reading().unwrap().len() == 4);
        let (planet, clock) = (g.planet.seed, g.world_clock());
        let up = g.progress.memory.arks[0].at.normalize();
        let web = crate::universe::foodweb::Web::new(planet, g.generator.biome_at(to_core(up)));
        let place = crate::ecomemory::place(web.animals[0].biome_id, up);
        g.progress.memory.thin(planet, place, 0, 1.0, clock);
        let lost = |g: &Game| g.progress.memory.patches.iter().flat_map(|p| &p.losses).any(|l| l.extinct(g.world_clock()));
        assert!(lost(&g));
        g.tick_hulk(0.3, &mut s);
        assert!(lost(&g), "a young forest has no animals to give");
        g.progress.memory.arks[0].grow = 1.0;
        g.progress.years += 16.0;
        g.tick_hulk(0.3, &mut s);
        assert!(!lost(&g));
    }
}
