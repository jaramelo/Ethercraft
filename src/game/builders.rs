//! The nests of the social animals in play: colonies that go on building,
//! mend what is broken, defend it and feel the storm before it comes.
use super::*;
use crate::{
    ecomemory::{PlaceId, Toll, YEAR_S},
    simulation::exobio::Creature,
    universe::{
        builders::{self, Colony, Kind, Plan, Task},
        exobio::Id,
        foodweb::plenty,
    },
    vesper::Mood,
    voxel::{block::Voxel, chunk::ChunkData, interaction::Cell},
};
use std::sync::{Arc, OnceLock};

/// A colony this close is kept in mind.
const NEAR_M: f64 = 110.0;
const TOLD_M: f64 = 800.0;
/// Place ids of `ecomemory` that stand for a nest, past every biome.
const NEST_PLACE: u16 = 9000;
/// Seconds between two rounds of work, and cells looked at in each.
const ROUND_S: f64 = 0.2;
const LOOKED_AT: usize = 4000;
const GROWN_AT_ONCE: usize = 500;
/// Seconds a worker needs for one broken block.
const MEND_S: f64 = 2.5;
/// A hole seen from here is taken for the astronaut's doing.
const BLAMED_M: f64 = 9.0;
const ALARM_EVERY_S: f64 = 40.0;
const GUARDS: u64 = 3;
/// Share of the colony lost with each of its members.
const TOLL: f64 = 0.04;
/// Members kept about at the doors of a whole colony.
const ABOUT: f64 = 8.0;
const INDOORS: f64 = 5.0;
/// Air at the heart of a living nest.
const NEST_K: f64 = 302.0;

/// The colony around the player.
pub struct Nest {
    pub colony: Colony,
    pub works: u32,
    plan: Plan,
    tasks: Arc<OnceLock<Vec<Task>>>,
    asked: bool,
    next: usize,
    timer: f64,
    /// Mending done so far and not yet spent, in blocks.
    hands: f64,
    /// Seconds until the guards answer another breach.
    calm: f64,
    /// Broken blocks found in this round over the nest, and in the last.
    holes: usize,
    pub open: usize,
}

fn place(c: &Colony) -> PlaceId {
    (NEST_PLACE, [(c.hash >> 42) as i64, (c.hash >> 21 & 0x1f_ffff) as i64, (c.hash & 0x1f_ffff) as i64])
}

impl Game {
    /// Share of the colony alive after the player's hunt.
    pub(super) fn nest_left(&self, c: &Colony) -> f64 {
        self.biosphere.thinned.get(&place(c)).and_then(|left| left.first()).copied().unwrap_or(1.0)
    }

    pub fn nest_lives(&self, c: &Colony) -> bool {
        self.environment.living && c.thrives(self.world_year()) && self.nest_left(c) > 0.0
    }

    /// Keeps `nest` on the closest colony; called now and then.
    pub(super) fn find_nest(&mut self) {
        let radius = self.planet.radius_m;
        let Some(colony) = builders::near(&self.generator, radius, self.astronaut, NEAR_M).into_iter().next() else {
            self.nest = None;
            return;
        };
        let works = colony.works(self.world_year());
        if self.nest.as_ref().is_none_or(|n| n.colony.hash != colony.hash || n.works != works) {
            self.nest = Some(Nest { colony, works, plan: colony.plan(works), tasks: Default::default(), asked: false, next: 0, timer: 0.0, hands: 0.0, calm: 0.0, holes: 0, open: 0 });
        }
        self.greet_nest(&colony, works);
        self.send_workers(&colony, works);
        self.read_nest_omens(&colony);
    }

    fn greet_nest(&mut self, c: &Colony, works: u32) {
        if self.mode != Mode::Foot || c.base.distance(self.astronaut) > 75.0 || !self.awakened_ruins.insert(c.hash ^ 0x4e45_5354) {
            return;
        }
        self.progress.xp += 25;
        let (one, many) = c.kind.work();
        let count = if works == 1 { format!("uma {one}") } else { format!("{works} {many}") };
        let state = if self.nest_lives(c) {
            "Tem gente trabalhando lá dentro. Se você abrir um buraco, elas fecham, e os guardas não gostam."
        } else {
            "Está vazia. Ninguém vai consertar o que cair, nem reclamar da visita."
        };
        self.vesper.announce("nest", Mood::Info, format!("{}, com {count}. {state}", c.kind.label()));
    }

    /// Somebody is always about at the doors of a living nest.
    fn send_workers(&mut self, c: &Colony, works: u32) {
        let s = self.senses();
        // Nobody works out in a storm.
        if self.mode != Mode::Foot || !self.nest_lives(c) || s.storm || std::env::var_os("AETHER_VISUAL_CLEAR").is_some() {
            return;
        }
        let cast = c.cast();
        let up = self.astronaut.normalize();
        if self.in_nest(self.astronaut + up) && c.local(self.astronaut).z < -5.0 {
            // Indoors it is the household one meets.
            let near = |id| self.exo.creatures.iter().filter(|x| x.id == id && c.local(x.position).z < -5.0 && x.position.distance(c.base) < 60.0).count();
            let (queens, others) = (near(cast.queen), near(cast.worker));
            let Some(n) = &self.nest else { return };
            let halls: Vec<(DVec3, bool)> = n.plan.deep_halls().map(|(q, royal)| (c.world(q), royal)).filter(|h| h.0.distance(self.astronaut) > 5.0).collect();
            let throne = halls.iter().find(|h| h.1 && queens == 0);
            let bench = halls.iter().filter(|h| !h.1).nth(others % 2).or(halls.iter().find(|h| !h.1));
            let below = self.astronaut.length() < self.generator.surface_radius(to_core(up), self.planet.radius_m) - 6.0;
            if let Some((at, _)) = throne {
                self.exo.place_resident(cast.queen, *at, &s, below);
            } else if let Some((at, _)) = bench.filter(|_| (others as f64) < INDOORS * self.nest_left(c)) {
                self.exo.place_resident(cast.worker, *at, &s, below);
            }
            return;
        }
        let out = self.exo.creatures.iter().filter(|x| cast.has(x.id) && x.position.distance(c.base) < NEAR_M).count();
        if out as f64 >= ABOUT * self.nest_left(c) {
            return;
        }
        let doors = c.doors(works);
        let at = doors[out % doors.len()];
        if at.distance(self.astronaut) > 7.0 && self.party.keeper(at) == self.party.me {
            self.exo.place_resident(if out % 4 == 3 { cast.guard } else { cast.worker }, at, &s, false);
        }
    }

    /// Is this point in a room or gallery of the colony at hand?
    pub(super) fn in_nest(&self, at: DVec3) -> bool {
        self.nest.as_ref().is_some_and(|n| n.plan.void(n.colony.local(at)) < 0.5)
    }

    /// Workers close the nest a weather change ahead.
    fn read_nest_omens(&mut self, c: &Colony) {
        use crate::simulation::environment::Weather;
        if self.mode != Mode::Foot || !self.nest_lives(c) || self.environment.weather != Weather::Clear {
            return;
        }
        let Some((weather, seconds)) = self.environment.next_weather(self.astronaut.to_array(), self.ambient_k()) else { return };
        if weather == Weather::Clear || !self.seen_changes.insert(c.hash ^ ((self.environment.time_s + seconds) / 120.0) as u64) {
            return;
        }
        self.vesper.announce("nest_omen", Mood::Warn, format!("As operárias da colônia estão recolhendo tudo. Elas sentem o tempo virar: {} em uns {:.0} segundos.", weather.label().to_lowercase(), seconds.max(5.0)));
    }

    fn ambient_k(&self) -> f64 {
        crate::universe::climate_v10::ambient_k(
            self.planet.seed,
            self.planet.atmosphere().surface_temperature_k,
            self.astronaut,
            self.planet.radius_m,
            self.environment.time_s / self.environment.day_period_s().max(1.0),
        )
    }

    /// Air temperature inside a living nest, which its galleries keep even.
    pub(super) fn nest_air(&self) -> Option<f64> {
        let n = self.nest.as_ref().filter(|_| self.mode == Mode::Foot)?;
        let up = self.astronaut.normalize();
        (n.plan.void(n.colony.local(self.astronaut + up)) < 0.0 && self.nest_lives(&n.colony)).then_some(NEST_K)
    }

    /// Who lives at a site of the ground of a colony.
    pub(super) fn nest_resident(&self, hash: u64, rooted: bool, at: DVec3) -> Option<Option<Id>> {
        let c = self.nest.as_ref()?.colony;
        let far = c.local(at);
        if rooted || far.x.hypot(far.y) > 60.0 || !self.nest_lives(&c) {
            return None;
        }
        let cast = c.cast();
        let roll = crate::core::seed::unit_float(crate::core::seed::mix64(hash ^ c.hash));
        // A thinned colony leaves sites empty.
        if roll > self.nest_left(&c) {
            return Some(None);
        }
        let deep = far.z < -7.0;
        Some(Some(match crate::core::seed::mix64(hash ^ 0x4341_5354) % 6 {
            0 if deep => cast.queen,
            0 | 1 => cast.guard,
            _ => cast.worker,
        }))
    }

    pub(super) fn record_nest_kill(&mut self, dead: &Creature) {
        let Some(c) = self.nest.as_ref().map(|n| n.colony).filter(|c| c.cast().has(dead.id) && c.base.distance(dead.position) < NEAR_M) else { return };
        let (planet, clock) = (self.planet.seed, self.world_clock());
        let toll = self.progress.memory.thin(planet, place(&c), 0, TOLL, clock);
        self.biosphere.thinned = self.progress.memory.thinned(planet, clock).into();
        match toll {
            Toll::Fine => {}
            Toll::Falling => self.vesper.announce("nest_falling", Mood::Warn, "Metade desta colônia já caiu. Se ela acabar, o ninho para no tempo."),
            Toll::Extinct => {
                self.vesper.announce("nest_dead", Mood::Warn, "Era a última. O ninho ficou vazio, e leva décadas até alguém se instalar de novo.");
                self.chronicle(format!("{}: a colônia foi exterminada.", c.kind.label()));
            }
        }
    }

    /// New spires and galleries appear, holes close.
    pub(super) fn tick_nest(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        let Some(colony) = self.nest.as_ref().map(|n| n.colony) else { return 0 };
        let lives = self.nest_lives(&colony);
        let (planet, radius, keeps) = (self.planet.seed, self.planet.radius_m, self.party.keeper(colony.base) == self.party.me);
        let people: Vec<DVec3> = std::iter::once(self.astronaut).chain(self.party.prey.iter().map(|p| p.at)).collect();
        let Some(n) = self.nest.as_mut() else { return 0 };
        n.calm -= dt;
        n.timer -= dt;
        if lives {
            n.hands = (n.hands + dt / MEND_S).min(4.0);
        }
        if n.timer > 0.0 {
            return 0;
        }
        n.timer = ROUND_S;
        let Some(tasks) = n.tasks.get() else {
            if !n.asked {
                n.asked = true;
                let (slot, works) = (n.tasks.clone(), n.works);
                rayon::spawn(move || {
                    let _ = slot.set(colony.upkeep(radius, works));
                });
            }
            return 0;
        };
        if !keeps || tasks.is_empty() {
            return 0;
        }
        let mut stored = std::collections::HashMap::new();
        let mut done = Vec::new();
        let mut breach = None;
        for _ in 0..LOOKED_AT.min(tasks.len()) {
            if done.len() >= GROWN_AT_ONCE {
                break;
            }
            let task = tasks[n.next];
            n.next += 1;
            if n.next == tasks.len() {
                (n.next, n.open, n.holes) = (0, n.holes, 0);
            }
            let (pos, xyz) = task.cell;
            let Some(chunk) = chunks.chunks.get(&pos) else { continue };
            let here = chunk.get(xyz[0].into(), xyz[1].into(), xyz[2].into());
            // Anything placed there by somebody else stays.
            if here.id == task.voxel.id || !task.grown && here != Voxel::AIR {
                continue;
            }
            let index = ChunkData::index(xyz[0].into(), xyz[1].into(), xyz[2].into()) as u16;
            let edits = stored.entry(pos).or_insert_with(|| chunks.store.as_ref().map(|s| s.load(planet, pos)));
            let touched = match edits {
                Some(Ok(edits)) => edits.contains_key(&index),
                // An unreadable record: leave everything as it is.
                Some(Err(_)) => continue,
                None => false,
            };
            let at = Cell { chunk: pos, xyz }.center(chunks.grid);
            let crowded = people.iter().any(|p| (*p + p.normalize() * 0.9).distance(at) < 2.4);
            if task.grown && !touched {
                // Built in the years nobody was looking, colony alive or not.
                if !crowded {
                    done.push((pos, xyz, task.voxel));
                }
                continue;
            }
            if task.voxel == Voxel::AIR || here != Voxel::AIR {
                continue;
            }
            n.holes += 1;
            if people[0].distance(at) < BLAMED_M {
                breach = Some(at);
            }
            if lives && !crowded && n.hands >= 1.0 {
                n.hands -= 1.0;
                done.push((pos, xyz, task.voxel));
            }
        }
        let alarm = breach.filter(|_| lives && n.calm <= 0.0);
        if alarm.is_some() {
            n.calm = ALARM_EVERY_S;
        }
        if let Some(at) = alarm {
            self.raise_alarm(&colony, at);
        }
        if done.is_empty() {
            return 0;
        }
        if let Some((pos, xyz, _)) = done.first().filter(|_| done.len() < 8 && self.feedback_bursts.len() < 24) {
            self.feedback_bursts.push((Cell { chunk: *pos, xyz: *xyz }.center(chunks.grid), [0.78, 0.60, 0.38]));
        }
        // Their mortar holds: no block wakes and falls.
        let woken = chunks.updates.len();
        let written = chunks.edit_many(&done);
        chunks.updates.truncate(woken);
        written.unwrap_or_else(|error| {
            eprintln!("[COLONIA] obra não gravada: {error}");
            0
        })
    }

    /// Guards come out of the galleries at whoever broke in.
    fn raise_alarm(&mut self, c: &Colony, hole: DVec3) {
        if self.inventory.creative && !self.creative_mobs {
            return;
        }
        let cast = c.cast();
        let Some(n) = &self.nest else { return };
        // The closest open spots of the nest that are not on top of anybody.
        let q = c.local(hole);
        let mut spots: Vec<DVec3> = (0..11 * 11 * 9)
            .map(|i| q.floor() + DVec3::new(f64::from(i % 11 - 5) * 1.5 + 0.5, f64::from(i / 11 % 11 - 5) * 1.5 + 0.5, f64::from(i / 121 - 4) + 0.5))
            .filter(|s| n.plan.void(*s) < -0.6)
            .map(|s| c.world(s))
            .filter(|s| s.distance(self.astronaut) > 4.0)
            .collect();
        spots.sort_by(|a, b| a.distance(hole).total_cmp(&b.distance(hole)));
        let already = self.exo.creatures.iter().filter(|x| x.id == cast.guard && x.position.distance(hole) < 30.0).count() as u64;
        for s in spots.iter().step_by(3).take(GUARDS.saturating_sub(already) as usize) {
            self.exo.place_one(cast.guard, *s);
        }
        for x in self.exo.creatures.iter_mut().filter(|x| x.id == cast.guard && x.position.distance(hole) < 30.0) {
            x.angry = 18.0;
        }
        self.vesper.announce("nest_alarm", Mood::Warn, "Você abriu a parede do ninho. Os guardas estão vindo.");
    }

    /// What the colonies around the landing site did since `left`.
    pub(super) fn nest_news(&self, left: f64) -> Vec<String> {
        let (then, now) = (left / YEAR_S, self.world_year());
        if !self.environment.living {
            return Vec::new();
        }
        let mut news = Vec::new();
        for c in builders::near(&self.generator, self.planet.radius_m, self.astronaut, TOLD_M).into_iter().take(2) {
            let (was, is) = (c.works(then), c.works(now));
            let (one, many) = c.kind.work();
            let name = c.kind.label();
            if is > was {
                let grew = is - was;
                news.push(format!("{name} perto do pouso: mais {grew} {}.", if grew == 1 { one } else { many }));
            }
            match (c.thrives(then), c.thrives(now)) {
                (true, false) => news.push(format!("{name} perto do pouso foi abandonada.")),
                (false, true) => news.push(format!("{name} perto do pouso tem moradores de novo.")),
                _ => {}
            }
        }
        news
    }

    /// Lines about the colony at hand for the field guide.
    pub fn nest_reading(&self) -> Option<(Kind, Vec<String>)> {
        let n = self.nest.as_ref().filter(|_| self.mode == Mode::Foot)?;
        let (c, year) = (&n.colony, self.world_year());
        let (one, many) = c.kind.work();
        let mut lines = vec![format!("{} {}", n.works, if n.works == 1 { one } else { many })];
        if self.nest_lives(c) {
            let cast = c.cast();
            let name = |id| crate::universe::exobio::get(id).name;
            lines.push(format!("Colônia viva · operárias: {} · guardas: {}", name(cast.worker), name(cast.guard)));
            lines.push(format!("População: {} · deve sair daqui em {:.0} anos", plenty(self.nest_left(c)), c.turns_in(year)));
            if n.open > 0 {
                lines.push(format!("Buracos em conserto: {}", n.open));
            }
        } else if !c.thrives(year) {
            lines.push(format!("Abandonada · uma nova colônia deve chegar em {:.0} anos", c.turns_in(year)));
        } else {
            lines.push("Colônia exterminada. Leva décadas até outra se instalar.".into());
        }
        Some((c.kind, lines))
    }

    /// `/tp colonia`: to the doorway of the closest nest.
    pub fn visit_nest(&mut self) -> String {
        let radius = self.planet.radius_m;
        let Some(c) = builders::near(&self.generator, radius, self.astronaut, 9_000.0).into_iter().next() else {
            return "Nenhuma colônia construtora a menos de 9 km (só em universos v15 com biosfera).".into();
        };
        let up = c.door().normalize();
        self.astronaut = up * (self.generator.surface_radius(to_core(up), radius) + 2.0);
        self.foot_velocity = DVec3::ZERO;
        format!("{}: {}.", c.kind.label(), if self.nest_lives(&c) { "colônia viva" } else { "abandonada" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{core::seed::mix64, universe::{formation::V15, star_system::StarSystem}, voxel::storage::DeltaStore};

    /// A player at the door of a living nest with its chunks loaded.
    fn at_a_nest(kind: Kind) -> (Game, ChunkStreamer) {
        for planet in (0..60_u64).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4255), V15, true).planets).filter(|p| p.landable()) {
            let mut g = Game::new(planet, 17);
            let radius = g.planet.radius_m;
            let found = builders::near(&g.generator, radius, g.astronaut, 9000.0).into_iter().find(|c| c.kind == kind && g.nest_lives(c) && c.turns_in(0.0) > 80.0);
            let Some(c) = found else { continue };
            g.mode = Mode::Foot;
            g.astronaut = c.door();
            let mut s = ChunkStreamer::with_store(g.planet.seed, radius, Some(Arc::new(DeltaStore::in_memory())));
            for t in c.upkeep(radius, 5) {
                s.chunks.entry(t.cell.0).or_insert_with(|| Arc::new(ChunkData::generate(t.cell.0, &g.generator, radius)));
            }
            g.find_nest();
            assert_eq!(g.nest.as_ref().map(|n| n.colony), Some(c));
            return (g, s);
        }
        panic!("no living {kind:?} close to a landing site");
    }

    /// Runs the colony for `seconds`, once its list of tasks is ready.
    fn work(g: &mut Game, s: &mut ChunkStreamer, seconds: f64) -> usize {
        let tasks = g.nest.as_ref().unwrap().tasks.clone();
        while tasks.get().is_none() {
            g.tick_nest(ROUND_S, s);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        (0..(seconds / ROUND_S) as usize).map(|_| g.tick_nest(ROUND_S, s)).sum()
    }

    fn get(s: &ChunkStreamer, t: &Task) -> Voxel {
        s.chunks[&t.cell.0].get(t.cell.1[0].into(), t.cell.1[1].into(), t.cell.1[2].into())
    }

    #[test]
    fn a_living_colony_closes_holes_but_leaves_what_the_player_built() {
        let (mut g, mut s) = at_a_nest(Kind::Cathedral);
        assert_eq!(work(&mut g, &mut s, 20.0), 0, "nothing to do on a whole nest");
        let c = g.nest.as_ref().unwrap().colony;
        let walls: Vec<Task> = c.upkeep(g.planet.radius_m, g.nest.as_ref().unwrap().works).into_iter().filter(|t| t.voxel.id == crate::universe::geology::SANDSTONE).take(6).collect();
        let glass = Voxel { id: 134, orientation: 0, state_data: 0 };
        for (i, t) in walls.iter().enumerate() {
            s.edit(t.cell.0, t.cell.1, if i == 0 { glass } else { Voxel::AIR }).unwrap();
        }
        s.updates.clear();
        assert_eq!(work(&mut g, &mut s, 40.0), 5);
        assert_eq!(get(&s, &walls[0]), glass);
        assert!(walls[1..].iter().all(|t| get(&s, t) == t.voxel) && s.updates.is_empty());
        // An exterminated colony mends nothing.
        let dead = g_worker(&mut g, &c);
        for _ in 0..30 {
            g.record_nest_kill(&dead);
        }
        assert!(!g.nest_lives(&c) && g.progress.memory.chronicle.last().unwrap().text.contains("exterminada"));
        s.edit(walls[1].cell.0, walls[1].cell.1, Voxel::AIR).unwrap();
        assert_eq!(work(&mut g, &mut s, 30.0), 0);
        assert!(g.nest_resident(1, false, c.base).is_none() && g.nest_air().is_none());
    }

    fn g_worker(g: &mut Game, c: &Colony) -> Creature {
        g.exo.place_one(c.cast().worker, c.base);
        g.exo.creatures.pop().unwrap()
    }

    #[test]
    fn the_nest_grows_while_the_player_travels() {
        for kind in [Kind::Cathedral, Kind::Warren] {
            let (mut g, mut s) = at_a_nest(kind);
            work(&mut g, &mut s, 5.0);
            let (left, before) = (g.world_clock(), g.nest.as_ref().unwrap().works);
            assert!(g.nest_news(left).is_empty());
            g.progress.years += 60.0;
            g.find_nest();
            let n = g.nest.as_ref().unwrap();
            assert_eq!(n.works, before + 3);
            let c = n.colony;
            assert!(g.nest_news(left).join(" ").contains("mais"), "{:?}", g.nest_news(left));
            g.astronaut *= 1.00003; // out of the way
            let laid = work(&mut g, &mut s, 30.0);
            assert!(laid > 60, "{kind:?}: {laid}");
            let missing = c.upkeep(g.planet.radius_m, before + 3).iter().filter(|t| get(&s, t).id != t.voxel.id).count();
            assert_eq!(missing, 0, "{kind:?}");
            assert_eq!(work(&mut g, &mut s, 10.0), 0, "and the work ends");
        }
    }

    #[test]
    fn guards_answer_a_breach_and_the_heart_of_the_nest_keeps_its_air() {
        let (mut g, mut s) = at_a_nest(Kind::Cathedral);
        let c = g.nest.as_ref().unwrap().colony;
        g.inventory.creative = false;
        work(&mut g, &mut s, 2.0);
        assert!(g.nest_air().is_none(), "outside it is as it is");
        g.astronaut = c.world(DVec3::new(0.0, 0.0, -13.0));
        assert_eq!(g.nest_air(), Some(NEST_K));
        let hole = g.nest.as_ref().unwrap().tasks.get().unwrap().iter().find(|t| t.voxel.is_cube() && Cell { chunk: t.cell.0, xyz: t.cell.1 }.center(s.grid).distance(g.astronaut) < 7.0 && !matches!(t.voxel.id, 802 | 28 | 1134)).copied().unwrap();
        s.edit(hole.cell.0, hole.cell.1, Voxel::AIR).unwrap();
        work(&mut g, &mut s, 3.0);
        let guards: Vec<&Creature> = g.exo.creatures.iter().filter(|x| x.id == c.cast().guard).collect();
        assert!(!guards.is_empty() && guards.iter().all(|x| x.angry > 0.0), "{}", guards.len());
        let ids: std::collections::HashSet<_> = (0..60).filter_map(|i| g.nest_resident(mix64(i), false, g.astronaut).flatten()).collect();
        assert_eq!(ids.len(), 3, "queen, guards and workers");
        assert!(g.cave_community(g.astronaut).is_none(), "a nest is no cave");
        // Workers come and go at the door.
        g.exo.creatures.clear();
        g.astronaut = c.world(DVec3::new(40.0, 0.0, 4.0));
        (0..30).for_each(|_| g.find_nest());
        assert_eq!(g.exo.creatures.len(), ABOUT as usize);
        g.exo.creatures.clear();
        g.astronaut = c.world(DVec3::new(6.0, 0.0, -13.0));
        (0..30).for_each(|_| g.find_nest());
        let count = |id| g.exo.creatures.iter().filter(|x| x.id == id).count();
        assert_eq!((count(c.cast().queen), count(c.cast().worker)), (1, INDOORS as usize));
    }
}
