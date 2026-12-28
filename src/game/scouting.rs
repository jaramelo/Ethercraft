//! Vesper as an explorer: she flies ahead through caves by echo, looks at
//! the land from above, tells when the animals behave oddly, wears modules
//! in her synthetic body and remembers the places the two have been to.
use super::*;
use crate::{
    acoustics::{self, Room},
    scouting::{clarity, remember, some, Change, Scene, Search, SIDE, SPACING_M},
    simulation::{environment::Weather, hunt},
    universe::vegetation::FOLIAGE,
    vesper::Mood,
    voxel::{
        block::Voxel,
        interaction::Cell,
    },
};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Farthest she goes, metres of way, without and with the scouting module.
const RANGE_M: f64 = 48.0;
const TRAINED_RANGE_M: f64 = 90.0;
const SPEED_M_S: f64 = 8.0;
/// How far her voice draws the rock around her in perfect silence.
const VOICE_M: f64 = 22.0;
const RAYS_A_STEP: u32 = 28;
const RAYS: u32 = 997;
const CELLS_A_STEP: usize = 1500;
const CALL_EVERY_S: f64 = 0.9;
const MARKS_LAST_S: f64 = 40.0;
const MOST_MARKS: usize = 9000;
/// She catches her breath between two flights.
const REST_S: f64 = 12.0;
/// Below this under the ground it is a cave.
const DEEP_M: f64 = 3.0;
const HIGH_M: f64 = 26.0;
const RING_M: f64 = 24.0;
const SIGHT_M: f64 = 110.0;
/// Between two remarks about the animals.
const REMARK_S: f64 = 240.0;
/// Standing around this long makes a place worth remembering.
const SETTLED_S: f64 = 25.0;
const NEW_PLACE_M: f64 = 150.0;
pub const MODULE_SLOTS: usize = 2;
const MEND_EVERY_S: f64 = 6.0;
const MEND_BATTERY: f64 = 0.25;

/// A piece of rock she drew, and when.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub at: DVec3,
    born: f64,
    pub unseen: bool,
}

#[derive(Clone, Debug)]
pub struct Living {
    pub at: DVec3,
    pub name: String,
    born: f64,
    key: u64,
}

/// One flight.
struct Trip {
    cave: bool,
    /// Still listening for a way through.
    search: Option<Search>,
    found: Option<Search>,
    /// Corners of the way out; she comes back over the same ones.
    route: Vec<DVec3>,
    next: usize,
    back: bool,
    at: DVec3,
    /// How far she could hear along the way: worst and what spoilt it.
    clear: f64,
    spoilt: Option<&'static str>,
    /// Metres of way flown out, and where that was.
    far: (f64, DVec3),
    call: f64,
    ray: u32,
    touched: HashSet<[i64; 4]>,
    flown: Vec<DVec3>,
    /// Ore that answered: name, where, blocks.
    ores: BTreeMap<u16, (DVec3, u32)>,
    asked_from: DVec3,
}

/// What she compared last: the older scene, the new one, the difference.
pub struct Comparison {
    pub then: Scene,
    pub now: Scene,
    pub change: Change,
}

#[derive(Default)]
pub struct Scout {
    planet: u64,
    asked: bool,
    trip: Option<Trip>,
    clock: f64,
    rest: f64,
    pub marks: Vec<Mark>,
    pub life: Vec<Living>,
    /// Last report, for the page of the expedition.
    pub report: Vec<String>,
    pub compared: Option<Comparison>,
    look: f64,
    quiet: f64,
    remark: f64,
    stay: (DVec3, f64),
    mend: f64,
}

impl Scout {
    /// Where she is while away from the player.
    pub fn away(&self) -> bool {
        self.trip.as_ref().is_some_and(|t| t.search.is_none())
    }

    pub fn glow(&self, born: f64) -> f32 {
        let age = self.clock - born;
        if !(0.0..MARKS_LAST_S).contains(&age) { 0.0 } else { ((1.0 - age / MARKS_LAST_S) * (0.55 + 0.45 * (-age * 2.0).exp())) as f32 }
    }

    pub fn life_glow(&self, l: &Living) -> f32 {
        self.glow(l.born)
    }

    pub fn mark_glow(&self, m: &Mark) -> f32 {
        self.glow(m.born)
    }
}

/// A module of the synthetic body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Module {
    Scouting,
    Analysis,
    Upkeep,
    Social,
}

impl Module {
    pub fn of(id: u16) -> Option<Self> {
        use crate::comfort as c;
        Some(match id {
            c::MODULE_SCOUTING => Self::Scouting,
            c::MODULE_ANALYSIS => Self::Analysis,
            c::MODULE_UPKEEP => Self::Upkeep,
            c::MODULE_SOCIAL => Self::Social,
            _ => return None,
        })
    }

    pub const fn effect(self) -> &'static str {
        match self {
            Self::Scouting => "voa quase o dobro do caminho nas cavernas e sofre metade da interferência",
            Self::Analysis => "reconhece minérios e inimigos pelo eco e dá os números da ecologia",
            Self::Upkeep => "conserta aos poucos a ferramenta mais gasta da mochila, com a bateria do traje",
            Self::Social => "acalma os animais: eles deixam você chegar mais perto e se assustam menos com barulho",
        }
    }
}

fn read(chunks: &ChunkStreamer, p: DVec3) -> Option<Voxel> {
    let (pos, x) = chunks.grid.cell(p);
    chunks.chunks.get(&pos).map(|c| c.get(x[0].into(), x[1].into(), x[2].into()))
}

fn wall(chunks: &ChunkStreamer, p: DVec3) -> Option<bool> {
    read(chunks, p).map(|v| v.is_solid() && v.blocks_movement())
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl Game {
    /// Modules that work now: only the synthetic body has a place for them.
    pub fn has_module(&self, m: Module) -> bool {
        self.progress.vesper_humanoid && self.progress.vesper_modules.iter().any(|id| Module::of(*id) == Some(m))
    }

    /// Modules at work, one bit each, for the lights on her body.
    pub(super) fn module_lights(&self) -> u8 {
        self.progress.vesper_modules.iter().filter_map(|id| Module::of(*id)).filter(|m| self.has_module(*m)).fold(0, |all, m| all | 1 << m as u8)
    }

    /// Right click with a module in hand.
    pub(super) fn fit_module(&mut self, id: u16) -> bool {
        let told = if !self.progress.vesper_humanoid {
            "Esse módulo encaixa no corpo sintético. Com asas de morcega eu não tenho onde prender."
        } else if self.progress.vesper_modules.contains(&id) {
            "Esse eu já estou usando."
        } else if self.progress.vesper_modules.len() >= MODULE_SLOTS {
            "Só cabem dois módulos. Retire um na página Expedição e eu troco."
        } else {
            if !self.inventory.consume_selected() {
                return false;
            }
            self.progress.vesper_modules.push(id);
            self.sounds.push(crate::audio::Sfx::Confirm);
            let effect = Module::of(id).map_or("", Module::effect);
            self.vesper.announce("module", Mood::Info, format!("Encaixou. Agora esse corpo {effect}."));
            return true;
        };
        self.vesper.announce("module", Mood::Info, told);
        true
    }

    /// Takes a module off, back to the backpack.
    pub fn remove_module(&mut self, id: u16) {
        let Some(i) = self.progress.vesper_modules.iter().position(|m| *m == id) else { return };
        if !self.inventory.add_block(id) {
            self.chat.print("A mochila está cheia ou pesada demais para guardar o módulo.");
            return;
        }
        self.progress.vesper_modules.remove(i);
        self.sounds.push(crate::audio::Sfx::Click);
    }

    /// The key: sends her ahead, or calls her back.
    pub fn send_vesper(&mut self) {
        if let Some(trip) = &mut self.scout.trip {
            if trip.search.is_some() {
                self.scout.trip = None;
            } else if !trip.back {
                // Round at once, to the corner behind her; from above, straight down.
                trip.back = true;
                trip.next = if trip.cave { trip.next.saturating_sub(1) } else { 1 };
            }
            return;
        }
        let why = if self.mode != Mode::Foot {
            "Só dá para eu sair voando quando a gente está a pé."
        } else if self.eye_liquid.is_some() {
            "Debaixo d'água eu não voo. Me leva para o ar primeiro."
        } else if self.scout.rest > 0.0 {
            "Deixa eu recuperar o fôlego. Já, já eu vou de novo."
        } else {
            self.scout.asked = true;
            return;
        };
        self.vesper.announce("scout_no", Mood::Info, why);
    }

    /// What spoils her hearing or her sight now: name and share lost.
    fn interference(&self, cave: bool) -> Vec<(&'static str, f64)> {
        use crate::universe::{anomalies, atmosphere_v10, formation};
        let mut all = Vec::new();
        // The rock keeps part of a storm out, and the wind entirely.
        let deep = if self.cave_depth() > 25.0 { 0.5 } else { 1.0 };
        match self.environment.weather {
            Weather::IonStorm => all.push(("a tempestade iônica", 0.6 * deep)),
            Weather::ElectricStorm => all.push(("a tempestade elétrica", 0.45 * deep)),
            Weather::DustStorm if !cave => all.push(("a poeira", 0.5)),
            Weather::CryoBlizzard if !cave => all.push(("a nevasca", 0.5)),
            _ => {}
        }
        if self.sensors.shakes() {
            all.push(("o tremor", 0.7));
        }
        if self.shot_rings > 0.0 {
            all.push(("o som dos tiros", 0.6));
        } else if self.arm_active > 0.5 {
            all.push(("o barulho da mineração", 0.45));
        }
        if self.organ.is_some() && cave {
            all.push(("o canto da montanha", 0.3));
        }
        let (seed, at) = (self.planet.seed, self.astronaut);
        if anomalies::zone_at(seed, self.planet.radius_m, at).is_some() {
            all.push(("a anomalia daqui", 0.5));
        } else if formation::v10(seed) && atmosphere_v10::magnetosphere(seed) > 0.85 {
            all.push(("o campo magnético forte deste planeta", 0.25));
        }
        all
    }

    pub(super) fn tick_scout(&mut self, dt: f64, chunks: &ChunkStreamer) {
        if self.scout.planet != self.planet.seed {
            self.scout = Scout { planet: self.planet.seed, asked: self.scout.asked, ..Default::default() };
        }
        self.biosphere.ease = if self.has_module(Module::Social) { 1.7 } else { 1.0 };
        let s = &mut self.scout;
        s.clock += dt;
        s.rest = (s.rest - dt).max(0.0);
        if self.mode != Mode::Foot {
            s.trip = None;
            s.asked = false;
            return;
        }
        if s.marks.first().is_some_and(|m| s.clock - m.born > MARKS_LAST_S) {
            let now = s.clock;
            s.marks.retain(|m| now - m.born < MARKS_LAST_S);
            s.life.retain(|m| now - m.born < MARKS_LAST_S);
        }
        self.keep_up(dt);
        if std::mem::take(&mut self.scout.asked) {
            self.set_out(chunks);
        }
        if let Some(trip) = self.scout.trip.take() {
            self.scout.trip = self.fly(trip, dt, chunks);
        }
        self.scout.look -= dt;
        if self.scout.look <= 0.0 {
            self.scout.look = 1.25;
            self.watch_life(1.25);
            self.recall_place(1.25, chunks);
        }
    }

    /// The maintenance module mends the most worn tool.
    fn keep_up(&mut self, dt: f64) {
        self.scout.mend += dt;
        if self.scout.mend < MEND_EVERY_S {
            return;
        }
        self.scout.mend = 0.0;
        if self.inventory.creative || self.scout.away() || !self.has_module(Module::Upkeep) || self.environment.battery < 25.0 {
            return;
        }
        let worn = |s: &crate::inventory::Stack| crate::tools::tool(s.id).filter(|_| s.count > 0).map_or(0.0, |t| f64::from(s.wear) / f64::from(t.durability.max(1)));
        let most = self.inventory.slots.iter_mut().filter(|s| s.wear > 0).max_by(|a, b| worn(a).total_cmp(&worn(b)));
        if let Some(slot) = most.filter(|s| worn(s) > 0.0) {
            slot.wear -= 1;
            self.environment.battery -= MEND_BATTERY;
        }
    }

    fn set_out(&mut self, chunks: &ChunkStreamer) {
        let from = self.eye_position();
        let up = self.astronaut.normalize();
        let rock = |p: DVec3| wall(chunks, p);
        let cave = self.cave_depth() > DEEP_M || Room::around(from, up, &rock).is_some();
        if cave && self.sound_here().is_none() {
            self.vesper.announce("scout_no", Mood::Info, "Aqui não tem ar, então não tem eco. Sem ele eu fico cega no escuro, melhor não ir.");
            return;
        }
        let trained = self.has_module(Module::Scouting);
        let clear = clarity(&self.interference(cave), trained);
        let (search, route) = if cave {
            // Steps of the world grid, so that one step is one block.
            let (pos, xyz) = chunks.grid.cell(from);
            let home = Cell { chunk: pos, xyz }.center(chunks.grid);
            let axes = [[1, 0, 0], [0, 1, 0], [0, 0, 1]].map(|d| {
                let (p, x) = chunks.grid.offset(pos, xyz, d);
                Cell { chunk: p, xyz: x }.center(chunks.grid) - home
            });
            let range = if trained { TRAINED_RANGE_M } else { RANGE_M } * (0.4 + 0.6 * clear);
            (Some(Search::new(home, axes, range)), Vec::new())
        } else {
            let top = self.astronaut + up * HIGH_M;
            let (east, north) = crate::universe::v10::frame(up);
            let mut ring: Vec<DVec3> = (0..=8).map(|i| f64::from(i) * std::f64::consts::FRAC_PI_4).map(|a| top + (east * a.cos() + north * a.sin()) * RING_M).collect();
            ring.insert(0, top);
            ring.insert(0, from);
            (None, ring)
        };
        self.scout.trip = Some(Trip {
            cave,
            search,
            found: None,
            route,
            next: 1,
            back: false,
            at: from,
            clear: 1.0,
            spoilt: None,
            far: (0.0, from),
            call: 0.0,
            ray: 0,
            touched: HashSet::new(),
            flown: Vec::new(),
            ores: BTreeMap::new(),
            asked_from: from,
        });
        let line = if cave { "Fica quietinho. Eu vou ouvir o que tem lá na frente." } else { "Vou subir e dar uma olhada em volta." };
        self.vesper.announce("scout_go", Mood::Info, line);
    }

    /// One step of a flight; gives it back until she is home again.
    fn fly(&mut self, mut t: Trip, dt: f64, chunks: &ChunkStreamer) -> Option<Trip> {
        let rock = |p: DVec3| wall(chunks, p);
        let up = self.astronaut.normalize();
        if let Some(search) = &mut t.search {
            // Standing, her other body needs two blocks.
            let tall = self.progress.vesper_humanoid;
            let free = |p: DVec3| read(chunks, p).is_some_and(|v| !v.is_liquid() && !(v.is_solid() && v.blocks_movement()));
            // The open sky is no cave.
            let roof = t.asked_from.length() + self.cave_depth().max(0.0) + 4.0;
            search.step(CELLS_A_STEP, &|p| p.length() < roof && free(p) && (!tall || free(p + up)));
            if !search.done {
                return Some(t);
            }
            t.route = search.route(self.forward_direction(), &rock);
            if self.bat.position.distance(t.asked_from) < 6.0 {
                t.at = self.bat.position;
            }
            if t.route.is_empty() {
                self.vesper.announce("scout_no", Mood::Info, "Está tudo fechado em volta. Não achei nem uma fresta por onde eu passe.");
                return None;
            }
            self.scout.report.clear();
            t.found = t.search.take();
            t.next = 0;
        }
        let trained = self.has_module(Module::Scouting);
        let noises = self.interference(t.cave);
        let clear = clarity(&noises, trained);
        if clear < t.clear {
            t.clear = clear;
            t.spoilt = noises.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|n| n.0);
        }
        // Move along the corners, out and back.
        let mut left = SPEED_M_S * if t.cave { 1.0 } else { 1.8 } * dt;
        while left > 0.0 {
            let Some(goal) = t.route.get(t.next).copied() else { break };
            let to = goal - t.at;
            if !t.back && t.next > 0 && rock(t.at + to.clamp_length_max(0.9)) == Some(true) {
                // Something fell in the way since she looked.
                t.back = true;
                t.next = t.next.saturating_sub(1);
                break;
            }
            if !t.back && t.next > 0 {
                t.far = (t.far.0 + left.min(to.length()), t.at);
            }
            if to.length() > left {
                t.at += to.normalize_or_zero() * left;
                break;
            }
            left -= to.length();
            t.at = goal;
            if t.back {
                if t.next == 0 {
                    self.come_home(t, chunks);
                    return None;
                }
                t.next -= 1;
            } else {
                t.next += 1;
                t.back = t.next >= t.route.len();
                if t.back {
                    // The ring ends where it began: straight down from there.
                    t.next = if t.cave { t.route.len() - 1 } else { 1 };
                }
            }
        }
        // Someone who walked far off is followed, not waited for.
        if self.astronaut.distance(t.asked_from) > 60.0 {
            self.come_home(t, chunks);
            return None;
        }
        self.bat.fly(dt, t.at, up);
        if t.cave {
            self.sound_out(&mut t, clear, dt, chunks);
        } else {
            self.look_down(clear);
        }
        Some(t)
    }

    /// Her voice draws the rock around the place where she is.
    fn sound_out(&mut self, t: &mut Trip, clear: f64, dt: f64, chunks: &ChunkStreamer) {
        let rock = |p: DVec3| wall(chunks, p);
        let reach = VOICE_M * clear * if self.has_module(Module::Scouting) { 1.4 } else { 1.0 };
        let (eye, now) = (self.eye_position(), self.scout.clock);
        let grid = chunks.grid;
        for _ in 0..RAYS_A_STEP {
            t.ray = (t.ray + 389) % RAYS;
            let Some(run) = acoustics::follow(t.at, t.ray, RAYS, reach, 0, &rock).into_iter().next().filter(|r| r.hit) else { continue };
            let (pos, x) = grid.cell(run.to);
            if self.scout.marks.len() >= MOST_MARKS || !t.touched.insert([pos.x, pos.y, pos.z, i64::from(x[0]) << 16 | i64::from(x[1]) << 8 | i64::from(x[2])]) {
                continue;
            }
            self.scout.marks.push(Mark { at: run.to, born: now, unseen: acoustics::hidden(eye, run.to, &rock) });
            let way = (run.to - run.from).normalize_or_zero();
            let into = run.to + way * 0.5;
            if let Some(v) = read(chunks, into).filter(|v| v.is_ore()) {
                let cell = grid.cell(into);
                if t.touched.insert([cell.0.x, cell.0.y, cell.0.z, 1 << 40 | i64::from(cell.1[0]) << 16 | i64::from(cell.1[1]) << 8 | i64::from(cell.1[2])]) {
                    let ore = t.ores.entry(v.id).or_insert((run.to, 0));
                    ore.1 += 1;
                    if run.to.distance(eye) < ore.0.distance(eye) {
                        ore.0 = run.to;
                    }
                }
            }
        }
        t.call -= dt;
        if t.call > 0.0 {
            return;
        }
        t.call = CALL_EVERY_S;
        t.flown.push(t.at);
        let (distance, bearing) = self.bearing_to(t.at);
        if let Some((v, pan, behind)) = crate::audio::spatialize(0.35, distance, bearing, 45.0) {
            self.sounds.push(crate::audio::Sfx::Tone(crate::audio::synth::Gen::Note(0, 30), v, pan, behind));
        }
        for (key, at, name) in self.living(self.has_module(Module::Analysis)) {
            // Muffled ears miss some of them, the same ones the whole trip.
            let lost = crate::core::seed::unit_float(crate::core::seed::mix64(key)) > 0.25 + clear;
            if !lost && at.distance(t.at) < reach && !acoustics::hidden(t.at, at, &rock) {
                self.scout.note(key, at, name);
            }
        }
    }

    /// From above she sees far, unless the air is thick.
    fn look_down(&mut self, clear: f64) {
        let at = self.bat.position;
        for (key, animal, name) in self.living(true) {
            if animal.distance(at) < SIGHT_M * clear {
                self.scout.note(key, animal, name);
            }
        }
    }

    /// Everything that moves: a key, its middle and its name.
    pub(super) fn living(&self, tells_foes: bool) -> Vec<(u64, DVec3, String)> {
        let middle = |feet: DVec3, size: f64| feet + feet.normalize_or_zero() * size * 0.5;
        let fauna = self.biosphere.animals.iter().filter(|a| a.active && !a.motion.dead()).map(|a| (a.spawn.id, middle(a.position, a.spawn.species.size_m), a.spawn.species.name.clone()));
        let exo = self.exo.creatures.iter().map(|c| (c.key, middle(c.position, c.size), crate::universe::exobio::get(c.id).name.to_owned()));
        let foes = self.enemies.items.iter().enumerate().map(|(i, e)| {
            let name = if tells_foes { crate::simulation::enemies::spec(e.kind).name } else { "algo que caça" };
            (0x464f_4500 + i as u64, middle(e.position, 1.6), name.to_owned())
        });
        fauna.chain(exo).chain(foes).collect()
    }

    /// The long way, water, lava and daylight, from the stretch she flew.
    fn report_way(&mut self, t: &Trip, found: &Search, chunks: &ChunkStreamer) {
        let near = |p: DVec3| t.flown.iter().any(|f| f.distance_squared(p) < VOICE_M * VOICE_M);
        let up = self.astronaut.normalize();
        let end = t.far.1;
        let way = t.far.0;
        let mut report = vec![format!("Passagem livre por {way:.0} m, até um ponto {}.", self.bearing_text(end))];
        let id_under = |p: DVec3| read(chunks, p - up).map_or(0, |v| v.id);
        for (name, id) in [("Água", 270), ("Lava", 273)] {
            if let Some((at, m)) = found.closest(|p| id_under(p) == id && near(p)) {
                report.push(format!("{name} a {m} m de caminho, {}.", self.bearing_text(at)));
            }
        }
        // The ground over each column, worked out once.
        let tops = std::cell::RefCell::new(HashMap::<(i64, i64), f64>::new());
        let (a, b) = up.any_orthonormal_pair();
        let (generator, radius) = (&self.generator, self.planet.radius_m);
        let outside = |p: DVec3| {
            let d = p - self.astronaut;
            let key = ((d.dot(a) / 4.0).round() as i64, (d.dot(b) / 4.0).round() as i64);
            let top = *tops.borrow_mut().entry(key).or_insert_with(|| generator.surface_radius(to_core((self.astronaut + a * key.0 as f64 * 4.0 + b * key.1 as f64 * 4.0).normalize()), radius));
            p.length() > top + 1.0
        };
        if self.cave_depth() > DEEP_M {
            if let Some((at, m)) = found.closest(|p| near(p) && outside(p)) {
                report.push(format!("Tem saída para a superfície a {m} m de caminho, {}.", self.bearing_text(at)));
            }
        }
        self.scout.report = report;
    }

    fn come_home(&mut self, t: Trip, chunks: &ChunkStreamer) {
        self.scout.rest = REST_S;
        if let Some(found) = &t.found {
            self.report_way(&t, found, chunks);
        }
        let mut kinds = BTreeMap::<String, usize>::new();
        for l in &self.scout.life {
            *kinds.entry(l.name.clone()).or_default() += 1;
        }
        let analysis = self.has_module(Module::Analysis);
        let mut more = Vec::new();
        if !kinds.is_empty() {
            let total: usize = kinds.values().sum();
            let mut by_number: Vec<_> = kinds.into_iter().collect();
            by_number.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let names: Vec<String> = by_number.iter().map(|(n, c)| format!("{n} ({c})")).collect();
            more.push(format!("{} {}: {}.", if t.cave { "Ouvi" } else { "Contei" }, count(total, "criatura", "criaturas"), some(&names)));
        } else if t.cave {
            more.push("Não ouvi ninguém se mexer.".into());
        } else {
            more.push("Não vi nenhum bicho.".into());
        }
        if analysis {
            for (id, (at, n)) in &t.ores {
                let name = crate::items::definition(*id).map_or_else(|| "minério".into(), |d| d.name);
                more.push(format!("{name}: {}, o mais perto {}.", count(*n as usize, "bloco", "blocos"), self.bearing_text(*at)));
            }
        } else if !t.ores.is_empty() {
            more.push("Em um trecho a rocha devolveu um som metálico, mas eu não sei dizer o que é.".into());
        }
        if !t.cave {
            if let Some(r) = self.read_place(self.astronaut) {
                let scarce: Vec<String> = r.web.animals.iter().zip(&r.numbers).filter(|(_, n)| **n < 0.35).map(|(a, _)| a.name.clone()).collect();
                let mut line = format!("O ecossistema daqui está {}", r.verdict());
                if analysis {
                    line += &format!(" (estabilidade {:.0}%, biomassa {:.0}%)", r.stability * 100.0, r.biomass * 100.0);
                }
                // Some kinds are rare by nature: worth a word only when the land suffers.
                if !scarce.is_empty() && r.stability < 0.9 {
                    line += &format!("; quase não se vê {}", some(&scarce));
                }
                more.push(line + ".");
            }
        }
        if t.clear < 0.75 {
            let what = t.spoilt.unwrap_or("o barulho");
            more.push(format!("Mas {what} atrapalhou{}, posso ter deixado coisa passar.", if t.cave { " o eco" } else { " a visão" }));
        }
        self.scout.report.extend(more);
        if t.cave && t.flown.len() > 3 {
            // Each stretch of cave teaches once.
            let cell = (t.asked_from / 48.0).floor();
            let key = crate::core::seed::spatial_seed(self.planet.seed, 0x5343_4f55, cell.x as i64, cell.y as i64, cell.z as i64);
            if self.awakened_ruins.insert(key) {
                self.progress.xp += 10;
            }
        }
        if let Some(line) = self.note_place(t.asked_from, chunks) {
            self.scout.report.push(line);
        }
        let text = self.scout.report.join(" ");
        self.say_calmly("scout_report", Mood::Info, text);
    }

    /// The place as she sees it now, on the squares of `at`; nothing while
    /// part of it is not loaded.
    fn capture(&mut self, at: DVec3, chunks: &ChunkStreamer) -> Option<Scene> {
        let up = at.normalize();
        let (east, north) = crate::universe::v10::frame(up);
        let depth = self.generator.surface_radius(to_core(up), self.planet.radius_m) - at.length();
        let cave = depth > DEEP_M;
        let (high, low) = if cave { (2, -12) } else { (30, -30) };
        let half = (SIDE / 2) as f64;
        let (mut top, mut height, mut trees, mut unseen) = (Vec::with_capacity(SIDE * SIDE), Vec::with_capacity(SIDE * SIDE), 0, 0);
        for row in 0..SIDE {
            for col in 0..SIDE {
                let p = at + (east * (col as f64 - half) + north * (half - row as f64)) * SPACING_M;
                let d = p.normalize();
                let mut found = (0, 0);
                for h in (low..=high).rev() {
                    // Empty sky is often not loaded: what is under it still is.
                    let Some(v) = read(chunks, d * (at.length() + f64::from(h))) else {
                        if h > 2 { continue } else { break }
                    };
                    if v.id != 0 {
                        found = (v.id, h as i8);
                        break;
                    }
                }
                trees += u16::from(found.0 == FOLIAGE);
                unseen += usize::from(found.0 == 0);
                top.push(found.0);
                height.push(found.1);
            }
        }
        if unseen * 4 > SIDE * SIDE {
            return None;
        }
        let rock = |p: DVec3| wall(chunks, p);
        let notes = if cave { Room::around(at, up, &rock).zip(self.sound_here()).map(|(r, c)| r.notes(c)) } else { None };
        let (mut animals, mut state) = (Vec::new(), String::new());
        if cave {
            let mut kinds: Vec<String> = self.living(false).into_iter().filter(|l| l.1.distance(at) < 40.0).map(|l| l.2).collect();
            kinds.sort();
            kinds.dedup();
            animals = kinds.into_iter().take(12).map(|n| (n, 100)).collect();
        } else if let Some(r) = self.read_place(at) {
            animals = r.web.animals.iter().zip(&r.numbers).map(|(a, n)| (a.name.clone(), (n * 100.0).clamp(0.0, 9999.0) as u16)).collect();
            state = r.stage.label().into();
        }
        let name = if cave { format!("Caverna a {depth:.0} m de fundo") } else { self.generator.biome_at(to_core(at)).name().to_owned() };
        Some(Scene { planet: self.planet.seed, at: at.to_array(), year: self.world_year(), name, cave, top, height, trees, animals, state, notes })
    }

    /// Remembers a place, and tells what is not as it was.
    fn note_place(&mut self, at: DVec3, chunks: &ChunkStreamer) -> Option<String> {
        let (planet, year, cave) = (self.planet.seed, self.world_year(), self.cave_depth() > DEEP_M);
        let known = self.progress.memory.scenes.iter().filter(|s| s.same_place(planet, at, cave)).max_by(|a, b| a.year.total_cmp(&b.year)).cloned();
        // On the same squares as before, or the two do not compare.
        let now = self.capture(known.as_ref().map_or(at, Scene::place), chunks)?;
        let Some(then) = known else {
            remember(&mut self.progress.memory.scenes, now);
            return Some("Guardei este lugar na memória, para comparar quando a gente voltar.".into());
        };
        let change = then.against(&now);
        let years = year - then.year;
        if years < 1.0 {
            // The same visit: only what the player did can differ.
            let line = (!change.lines.is_empty()).then(|| format!("Desde a última vez que olhei: {}.", change.lines.join("; ")));
            if line.is_some() {
                remember(&mut self.progress.memory.scenes, now.clone());
                self.scout.compared = Some(Comparison { then, now, change });
            }
            return line;
        }
        remember(&mut self.progress.memory.scenes, now.clone());
        let ago = count(years.round().max(1.0) as usize, "ano", "anos");
        let line = if change.lines.is_empty() {
            format!("Eu lembro deste lugar de {ago} atrás, e ele está igual.")
        } else {
            format!("Eu lembro deste lugar de {ago} atrás: {}.", change.lines.join("; "))
        };
        self.chronicle(format!("{}. {line}", now.name));
        self.scout.compared = Some(Comparison { then, now, change });
        Some(line)
    }

    /// Coming back to a remembered place, or staying at a new one.
    fn recall_place(&mut self, dt: f64, chunks: &ChunkStreamer) {
        let at = self.eye_position();
        if self.scout.stay.0.distance(at) > 10.0 {
            self.scout.stay = (at, 0.0);
        }
        self.scout.stay.1 += dt;
        let stay = self.scout.stay.1;
        if self.scout.trip.is_some() || !self.grounded || stay < 5.0 || self.cave_depth() < -20.0 {
            return;
        }
        let (planet, year, cave) = (self.planet.seed, self.world_year(), self.cave_depth() > DEEP_M);
        let scenes = &self.progress.memory.scenes;
        let newest = scenes.iter().filter(|s| s.same_place(planet, at, cave)).map(|s| s.year).max_by(f64::total_cmp);
        let news = match newest {
            // What the years did to the whole world is told first.
            Some(y) if year - y >= 1.0 => self.vesper.current.is_none(),
            Some(_) => false,
            None => stay > SETTLED_S && !scenes.iter().any(|s| s.planet == planet && s.cave == cave && s.place().distance(at) < NEW_PLACE_M),
        };
        if !news {
            return;
        }
        // Not loaded yet: tried again on the next look.
        if let Some(line) = self.note_place(at, chunks) {
            if newest.is_some() {
                self.say_calmly("place_memory", Mood::Info, line);
            }
        }
    }

    /// Animals that act oddly for a reason the player has not given.
    fn watch_life(&mut self, dt: f64) {
        let s = &mut self.scout;
        s.remark = (s.remark - dt).max(0.0);
        s.quiet = if self.biosphere.noise > 0.0 { 0.0 } else { s.quiet + dt };
        if s.remark > 0.0 || s.quiet < 6.0 || s.trip.is_some() || self.vesper.current.is_some() {
            return;
        }
        let me = self.astronaut;
        let scared: Vec<&crate::simulation::biosphere::Animal> = self
            .biosphere
            .animals
            .iter()
            .filter(|a| a.active && !a.motion.dead() && a.motion.alert >= 1.0 && a.motion.hurt <= 0.0 && (22.0..90.0).contains(&a.position.distance(me)))
            .collect();
        let line = if scared.len() >= 3 {
            let middle = scared.iter().map(|a| a.position).sum::<DVec3>() / scared.len() as f64;
            let place = self.bearing_text(middle);
            let foe = self.enemies.items.iter().filter(|e| e.position.distance(middle) < 30.0).map(|e| crate::simulation::enemies::spec(e.kind).name.to_owned()).next();
            let hunter = || self.biosphere.animals.iter().find(|a| a.active && !a.motion.dead() && hunt::hunts(&a.spawn.species) && a.position.distance(middle) < 35.0 && scared.iter().all(|s| s.spawn.species.id != a.spawn.species.id)).map(|a| a.spawn.species.name.clone());
            if self.biosphere.tremor {
                Some("Os bichos se assustaram todos ao mesmo tempo, e não foi com a gente. Eles sentem o chão antes. Se prepara, que vai tremer.".to_owned())
            } else if let Some(who) = foe {
                Some(format!("Olha os animais {place}: estão fugindo, e não é da gente. Tem {who} por perto."))
            } else {
                hunter().map(|who| format!("Repara nos animais {place}. Estão inquietos: {who} está caçando ali."))
            }
        } else {
            None
        };
        if let Some(line) = line {
            self.scout.remark = REMARK_S;
            let mood = if self.biosphere.tremor { Mood::Warn } else { Mood::Info };
            self.vesper.announce("odd_animals", mood, line);
            return;
        }
        // A region that is losing its kinds, once in ten years. A clearing is
        // poor for a reason that everybody sees.
        let decade = (self.world_year() / 10.0).floor() as i64;
        let (at, planet) = (self.astronaut, self.planet.seed);
        let Some(r) = self.read_region().filter(|r| r.stability < 0.75 && r.stage == crate::universe::succession::Stage::Mature) else { return };
        let scarce: Vec<String> = r.web.animals.iter().zip(&r.numbers).filter(|(_, n)| **n < 0.35).map(|(a, _)| a.name.clone()).collect();
        let place = crate::ecomemory::place(0, at).1;
        let key = crate::core::seed::spatial_seed(planet, 0x5448_494e ^ decade as u64, place[0], place[1], place[2]);
        if !scarce.is_empty() && self.seen_changes.insert(key) {
            self.scout.remark = REMARK_S;
            self.vesper.announce("thin_land", Mood::Info, format!("Tem alguma coisa errada com a vida daqui: quase não vejo {}. Os outros bichos estão sentindo a falta.", some(&scarce)));
        }
    }

    /// Line over the hotbar while she is away.
    pub fn scout_hint(&self) -> Option<String> {
        let t = self.scout.trip.as_ref()?;
        if t.search.is_some() {
            return Some("Vesper está ouvindo a caverna…".into());
        }
        let clear = clarity(&self.interference(t.cave), self.has_module(Module::Scouting));
        let heard = match self.scout.life.len() {
            0 => String::new(),
            n => format!(" · {}", count(n, "criatura", "criaturas")),
        };
        let what = if t.back { "voltando" } else { "explorando" };
        Some(format!("Vesper {what} · {} · {} {:.0}%{heard} · {}: chamar de volta", self.bearing_text(t.at), if t.cave { "eco" } else { "visão" }, clear * 100.0, self.keymap.now("O")))
    }
}

impl Scout {
    fn note(&mut self, key: u64, at: DVec3, name: String) {
        let born = self.clock;
        match self.life.iter_mut().find(|l| l.key == key) {
            Some(l) => (l.at, l.born) = (at, born),
            None => {
                if self.life.len() < 60 {
                    self.life.push(Living { at, name, born, key });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{game::echo::tests::hall, simulation::enemies::EnemyKind, voxel::{chunk::ChunkData}};

    /// Sends her and lets the time pass until she is back.
    fn scout(g: &mut Game, s: &ChunkStreamer) -> f64 {
        let mut farthest: f64 = 0.0;
        g.scout.rest = 0.0;
        g.scout.life.clear();
        g.scout.marks.clear();
        g.bat.position = g.eye_position();
        g.send_vesper();
        for _ in 0..3000 {
            g.tick_scout(1.0 / 60.0, s);
            farthest = farthest.max(g.bat.position.distance(g.astronaut));
            if g.scout.trip.is_none() {
                return farthest;
            }
            if g.scout.away() {
                assert_ne!(wall(s, g.bat.position), Some(true), "she never enters the rock");
            }
        }
        panic!("she never came back");
    }

    #[test]
    fn she_flies_round_the_corner_and_tells_what_is_there() {
        let (mut g, s, local) = hall();
        g.enemies.spawn(EnemyKind::Wolf, local(20.5, 40.0, 10.1));
        let far = scout(&mut g, &s);
        assert!(far > 20.0, "{far}");
        let hidden = g.scout.marks.iter().filter(|m| m.unseen && m.at.distance(local(20.5, 35.0, 12.0)) < 9.0).count();
        assert!(hidden > 60, "she draws the gallery: {hidden}");
        let report = g.scout.report.join(" ");
        assert!(report.contains("Passagem livre") && report.contains("algo que caça") && !report.contains("atrapalhou"), "{report}");
        assert!(g.vesper.current.as_ref().is_some_and(|l| l.key == "scout_report"));
        // Her rest, and one lesson for each stretch.
        let xp = g.progress.xp;
        assert!(g.scout.rest > 0.0);
        g.send_vesper();
        assert!(!g.scout.asked);
        scout(&mut g, &s);
        assert_eq!(g.progress.xp, xp);
    }

    #[test]
    fn storms_and_noise_shorten_her_hearing_and_the_module_helps() {
        let (mut g, s, _) = hall();
        let quiet = scout(&mut g, &s);
        let heard = g.scout.marks.len();
        g.environment.weather = Weather::IonStorm;
        g.shot_rings = 1.0;
        let loud = scout(&mut g, &s);
        assert!(loud < quiet && g.scout.marks.len() * 4 < heard * 3, "{loud} {quiet} {} {heard}", g.scout.marks.len());
        assert!(g.scout.report.join(" ").contains("atrapalhou"));
        g.progress.vesper_modules = vec![crate::comfort::MODULE_SCOUTING];
        g.progress.vesper_humanoid = true;
        assert!(scout(&mut g, &s) > loud);
        g.progress.vesper_humanoid = false;
        assert!(!g.has_module(Module::Scouting), "only that body wears it");
    }

    #[test]
    fn a_call_brings_her_back_and_a_closed_hole_keeps_her() {
        let (mut g, s, local) = hall();
        g.send_vesper();
        for _ in 0..80 {
            g.tick_scout(1.0 / 60.0, &s);
        }
        assert!(g.scout.away());
        g.send_vesper();
        for _ in 0..400 {
            g.tick_scout(1.0 / 60.0, &s);
        }
        assert!(g.scout.trip.is_none());
        let far = g.scout.marks.iter().filter(|m| m.at.distance(local(20.5, 44.0, 12.0)) < 3.0).count();
        assert_eq!(far, 0, "what she did not reach is not told");
        // In a hole of her own size there is nowhere to go.
        g.astronaut = local(8.0, 28.0, 11.0);
        g.scout.rest = 0.0;
        g.send_vesper();
        for _ in 0..60 {
            g.tick_scout(1.0 / 60.0, &s);
        }
        assert!(g.scout.trip.is_none() && g.vesper.current.as_ref().unwrap().key == "scout_no");
    }

    #[test]
    fn analysis_names_the_ore_and_the_foe() {
        let (mut g, mut s, local) = hall();
        g.enemies.spawn(EnemyKind::Wolf, local(20.5, 30.0, 10.1));
        // A vein in the wall of the gallery.
        let mut data = std::collections::HashMap::<_, ChunkData>::new();
        for z in 10..13 {
            for y in 28..32 {
                let (pos, c) = s.grid.cell(local(22.5, f64::from(y) + 0.5, f64::from(z) + 0.5));
                data.entry((pos.x, pos.y, pos.z)).or_insert_with(|| s.chunks[&pos].as_ref().clone()).set(c[0].into(), c[1].into(), c[2].into(), Voxel::IRON_ORE);
            }
        }
        s.seed(data.into_iter().map(|((x, y, z), d)| (crate::voxel::chunk::ChunkPos::new(x, y, z), d)));
        scout(&mut g, &s);
        assert!(g.scout.report.join(" ").contains("som metálico"), "{:?}", g.scout.report);
        g.progress.vesper_humanoid = true;
        g.progress.vesper_modules = vec![crate::comfort::MODULE_ANALYSIS];
        scout(&mut g, &s);
        let report = g.scout.report.join(" ");
        assert!(report.contains("erro") && report.contains("bloco") && !report.contains("algo que caça"), "{report}");
    }

    #[test]
    fn modules_fit_two_at_a_time_and_come_off() {
        use crate::{comfort as c, inventory::Stack};
        let mut g = Game::new(Planet::generate(72, 0), 17);
        g.inventory.set_creative(false);
        let hold = |g: &mut Game, id| {
            g.inventory.selected = 0;
            g.inventory.slots[0] = Stack { id, count: 1, wear: 0 };
            assert!(g.try_eat());
            g.inventory.slots[0].count
        };
        assert_eq!(hold(&mut g, c::MODULE_SOCIAL), 1, "a bat has no place for it");
        g.progress.vesper_humanoid = true;
        assert_eq!((hold(&mut g, c::MODULE_SOCIAL), hold(&mut g, c::MODULE_SOCIAL)), (0, 1));
        assert_eq!((hold(&mut g, c::MODULE_UPKEEP), hold(&mut g, c::MODULE_ANALYSIS)), (0, 1));
        assert_eq!(g.module_lights(), 0b1100);
        g.inventory.slots[0] = Stack::default();
        g.remove_module(c::MODULE_SOCIAL);
        assert!(g.progress.vesper_modules == [c::MODULE_UPKEEP] && g.inventory.slots.iter().any(|s| s.id == c::MODULE_SOCIAL));
        // Mending: slow, paid by the suit, never past new.
        let pick = (1..2000).find(|id| crate::tools::tool(*id).is_some()).unwrap();
        g.inventory.slots[0] = Stack { id: pick, count: 1, wear: 3 };
        g.environment.battery = 90.0;
        for _ in 0..60 {
            g.keep_up(1.0);
        }
        assert_eq!((g.inventory.slots[0].wear, g.environment.battery), (0, 90.0 - 3.0 * MEND_BATTERY));
        for id in [c::MODULE_SCOUTING, c::MODULE_ANALYSIS, c::MODULE_UPKEEP, c::MODULE_SOCIAL] {
            assert!(crate::crafting::all_recipes().any(|r| r.result == id));
            assert!(Module::of(id).is_some());
        }
    }

    #[test]
    fn she_remembers_a_cave_and_sees_what_the_years_did() {
        let (mut g, mut s, local) = hall();
        let line = g.note_place(g.eye_position(), &s).unwrap();
        assert!(line.contains("Guardei"));
        assert!(g.progress.memory.scenes[0].cave && g.progress.memory.scenes[0].notes.is_some());
        g.progress.years += 40.0;
        let same = g.note_place(g.eye_position(), &s).unwrap();
        assert!(same.contains("40 anos") && same.contains("igual"), "{same}");
        // The floor is dug out and an animal moves in.
        let mut data = std::collections::HashMap::<_, ChunkData>::new();
        for x in 4..16 {
            for y in 12..20 {
                for z in 6..10 {
                    let (pos, c) = s.grid.cell(local(f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5));
                    data.entry((pos.x, pos.y, pos.z)).or_insert_with(|| s.chunks[&pos].as_ref().clone()).set(c[0].into(), c[1].into(), c[2].into(), Voxel::AIR);
                }
            }
        }
        s.seed(data.into_iter().map(|((x, y, z), d)| (crate::voxel::chunk::ChunkPos::new(x, y, z), d)));
        g.enemies.spawn(EnemyKind::Wolf, local(9.0, 15.0, 10.1));
        g.progress.years += 10.0;
        // A step aside changes nothing: she compares the same squares.
        g.astronaut = local(10.0, 16.0, 11.0);
        let told = g.note_place(g.eye_position(), &s).unwrap();
        assert!(told.contains("10 anos") && told.contains("agora tem algo que caça") && told.contains("relevo") && told.contains("mais grave"), "{told}");
        assert!(g.scout.compared.as_ref().unwrap().change.cells.iter().filter(|c| **c).count() > 15);
        assert!(g.progress.memory.chronicle.iter().any(|e| e.text.contains("Eu lembro deste lugar")));
    }

    #[test]
    fn she_comes_back_to_a_place_and_speaks_by_herself() {
        let (mut g, s, _) = hall();
        g.grounded = true;
        for _ in 0..30 {
            g.recall_place(1.25, &s);
        }
        assert_eq!(g.progress.memory.scenes.len(), 1, "a place where they stayed");
        assert!(g.vesper.current.is_none());
        g.progress.years += 25.0;
        for _ in 0..8 {
            g.recall_place(1.25, &s);
        }
        assert_eq!(g.progress.memory.scenes.len(), 2);
        assert!(g.vesper.current.as_ref().unwrap().text.contains("25 anos"));
    }

    #[test]
    fn animals_feel_the_first_wave_and_she_reads_it_in_them() {
        use crate::simulation::biosphere::{Animal, Motion, Spawn};
        let (mut g, _, local) = hall();
        let herd = crate::universe::species::fauna(g.planet.seed, g.generator.biome_at(to_core(g.astronaut)), 0);
        for i in 0..4_u8 {
            let at = local(20.5, 40.0 + f64::from(i), 10.1);
            let spawn = Spawn { id: 900 + u64::from(i), species: herd.clone(), home: at, phase: 0.0, water: None };
            g.biosphere.animals.push(Animal { spawn, position: at, heading: 0.0, active: true, motion: Motion::default() });
        }
        let look = |g: &mut Game| {
            g.vesper.current = None;
            g.scout.remark = 0.0;
            for _ in 0..8 {
                g.watch_life(1.25);
            }
            g.vesper.current.as_ref().filter(|l| l.key == "odd_animals").map(|l| l.text.clone())
        };
        assert_eq!(look(&mut g), None, "calm");
        for a in &mut g.biosphere.animals {
            a.motion.alert = 3.0;
        }
        assert_eq!(look(&mut g), None, "she does not invent a cause");
        g.enemies.spawn(EnemyKind::Wolf, local(20.5, 35.0, 10.1));
        assert!(look(&mut g).unwrap().contains(crate::simulation::enemies::spec(EnemyKind::Wolf).name));
        g.biosphere.tremor = true;
        assert!(look(&mut g).unwrap().contains("tremer"));
        g.biosphere.noise = 90.0;
        g.scout.quiet = 0.0;
        assert_eq!(look(&mut g), None, "the player scared them");
    }

    #[test]
    fn an_old_save_opens_and_a_broken_scene_is_dropped() {
        let text = ron::to_string(&crate::progression::Progress::default()).unwrap();
        let cut = |t: &str, field: &str| {
            let a = t.find(field).unwrap();
            let b = a + t[a..].find(']').unwrap() + 1;
            format!("{}{}", &t[..a], t[b..].trim_start_matches(','))
        };
        let old = cut(&cut(&text, "vesper_modules:"), "scenes:");
        let p: crate::progression::Progress = ron::from_str(&old).unwrap();
        assert!(p.vesper_modules.is_empty() && p.memory.scenes.is_empty());
    }
}
