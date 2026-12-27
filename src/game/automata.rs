//! The ancient installations that still run: finding them, taking the core
//! and what their drones do to the world.
use super::*;
use crate::{
    automata::{Order, Works, CELL_YEARS, MAX_WORKS},
    ecomemory::YEAR_S,
    universe::installations::{self, Installation, Scar, NEAR_M},
    voxel::{block::Voxel, chunk::ChunkData},
};
use std::sync::{Arc, OnceLock};

/// Reach of the core's panel, from the feet.
const CORE_REACH_M: f64 = 4.5;
/// Hostile robots this close keep the core locked.
const LOCKED_M: f64 = 40.0;
const WATCH_M: f64 = 45.0;
const SHOT_EVERY_S: f64 = 1.5;
const SHOT_DAMAGE: f64 = 8.0;
/// Blocks put back per visit to the site, five times a second.
const LAID_AT_ONCE: usize = 24;

/// The installation around the player.
pub struct Nearby {
    pub site: Installation,
    scars: Arc<OnceLock<Vec<Scar>>>,
    asked: bool,
    /// Scars that need nothing more: laid, or changed by the player.
    settled: std::collections::HashSet<usize>,
    lay_timer: f64,
    shot_timer: f64,
}

impl Nearby {
    pub fn claimed(&self, game: &Game) -> bool {
        note(game, self.site.key).is_some()
    }

    /// Fallen blocks in all, once they were counted.
    pub fn fallen(&self) -> Option<usize> {
        self.scars.get().map(Vec::len)
    }
}

fn note(game: &Game, site: u64) -> Option<usize> {
    game.progress.memory.works.iter().position(|w| w.planet == game.planet.seed && w.site == site)
}

impl Game {
    /// Keeps `works` on the closest installation; called now and then.
    pub(super) fn find_installation(&mut self) {
        let radius = self.planet.radius_m;
        let Some(found) = installations::nearest(&self.generator, radius, self.astronaut, NEAR_M) else {
            self.works = None;
            self.core_open = false;
            return;
        };
        if self.works.as_ref().is_none_or(|w| w.site.key != found.key) {
            self.core_open = false;
            self.works = found.open(&self.generator, radius).map(|site| Nearby {
                site,
                scars: Default::default(),
                asked: false,
                settled: Default::default(),
                lay_timer: 0.0,
                shot_timer: 0.0,
            });
        }
        let (Some(state), Some(near)) = (self.works_state(), &self.works) else { return };
        if near.site.core.distance(self.astronaut) > 70.0 || !self.awakened_ruins.insert(near.site.key ^ 0x434f_5245) {
            return;
        }
        let Installation { name, heart, .. } = &near.site;
        let text = if state.powered() {
            format!("{name}: os drones ainda trabalham aqui, sozinhos, com energia para uns {:.0} anos. O núcleo fica {heart}.", state.years_left())
        } else {
            format!("{name}: tudo apagado. Uma célula RTG no núcleo, {heart}, religa as máquinas.")
        };
        self.vesper.announce("installation", crate::vesper::Mood::Info, text);
    }

    /// The installation at hand as it is now.
    pub fn works_state(&self) -> Option<Works> {
        let key = self.works.as_ref()?.site.key;
        let last = note(self, key).map_or_else(|| Works::wild(self.planet.seed, key), |i| self.progress.memory.works[i]);
        Some(last.at(self.world_clock()))
    }

    fn at_core(&self) -> bool {
        self.mode == Mode::Foot && self.works.as_ref().is_some_and(|w| w.site.core.distance(self.astronaut) <= CORE_REACH_M)
    }

    pub fn core_prompt(&self) -> Option<String> {
        self.at_core().then(|| "F: acessar o núcleo da instalação".into())
    }

    pub(super) fn interact_core(&mut self) -> bool {
        if !self.at_core() {
            return false;
        }
        self.core_open = true;
        self.input = Default::default();
        self.sounds.push(crate::audio::Sfx::Click);
        true
    }

    /// Takes the core from the old network, once its defenders are down.
    pub fn claim_core(&mut self) {
        use crate::simulation::enemies::{is_robot, EnemyKind};
        let (Some(state), Some(near)) = (self.works_state(), &self.works) else { return };
        if near.claimed(self) {
            return;
        }
        let (core, key, name) = (near.site.core, near.site.key, near.site.name.clone());
        if near.site.sleeping_guard && state.powered() && !self.inventory.creative && self.awakened_ruins.insert(key ^ 0x4755_4152) {
            let up = core.normalize();
            let side = up.any_orthonormal_vector();
            for (i, robot) in [EnemyKind::EnforcerMech, EnemyKind::Marksman, EnemyKind::ScoutDrone].into_iter().enumerate() {
                let turn = i as f64 * std::f64::consts::TAU / 3.0;
                let at = core + (side * turn.cos() + up.cross(side) * turn.sin()) * 11.0;
                self.enemies.spawn(robot, at);
            }
        }
        let guarded = self.enemies.items.iter().any(|e| is_robot(e.kind) && !e.trial && e.position.distance(core) < LOCKED_M);
        if guarded {
            self.core_open = false;
            self.vesper.announce("core_locked", crate::vesper::Mood::Warn, "O núcleo recusou: as sentinelas ainda obedecem à rede antiga. Derrube as que estão por perto e tente de novo.");
            return;
        }
        if self.progress.memory.works.len() >= MAX_WORKS {
            self.vesper.announce("core_limit", crate::vesper::Mood::Info, "Você já comanda 256 instalações. A rede não aceita mais nenhuma.");
            return;
        }
        self.progress.memory.works.push(state);
        self.progress.xp += 60;
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.chronicle(format!("{name} passou a obedecer à Lázaro-09."));
    }

    /// Changes the note of the claimed installation at hand.
    fn with_core(&mut self, change: impl FnOnce(&mut Works)) -> bool {
        let Some(mut state) = self.works_state() else { return false };
        let Some(i) = note(self, state.site) else { return false };
        change(&mut state);
        self.progress.memory.works[i] = state;
        true
    }

    pub fn order_core(&mut self, order: Order) {
        if self.with_core(|w| w.order = order) {
            self.sounds.push(crate::audio::Sfx::Switch);
        }
    }

    pub fn feed_core(&mut self) {
        let full = self.works_state().is_none_or(|w| w.full());
        let cell = self.inventory.slots.iter().position(|s| s.id == crate::tools::RTG_CELL && s.count > 0);
        if full || cell.is_none() && !self.inventory.creative || !self.with_core(Works::feed) {
            return;
        }
        if let Some(i) = cell.filter(|_| !self.inventory.creative) {
            let slot = &mut self.inventory.slots[i];
            slot.count -= 1;
            if slot.count == 0 {
                *slot = Default::default();
            }
        }
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.vesper.announce("core_fed", crate::vesper::Mood::Info, format!("Célula encaixada: mais {CELL_YEARS:.0} anos de trabalho, com ou sem a gente aqui."));
    }

    pub fn collect_core(&mut self) {
        let mut made = 0;
        if !self.with_core(|w| made = w.collect()) {
            return;
        }
        let product = self.works.as_ref().map_or(0, |w| w.site.product);
        for _ in 0..made {
            self.collect_block(product, self.astronaut);
        }
        self.sounds.push(crate::audio::Sfx::Pickup);
    }

    /// Watching drones fire at what threatens the core.
    pub(super) fn tick_watch(&mut self, dt: f64) {
        let Some(near) = &mut self.works else { return };
        near.shot_timer -= dt;
        if near.shot_timer > 0.0 {
            return;
        }
        near.shot_timer = SHOT_EVERY_S;
        let (core, key) = (near.site.core, near.site.key);
        if note(self, key).is_none() || !self.works_state().is_some_and(|w| w.powered() && w.order == Order::Guard) {
            return;
        }
        let threat = |e: &crate::simulation::enemies::Enemy| e.remote.is_none() && !e.trial && e.position.distance(core) < WATCH_M;
        let near_core = |i: &usize| self.enemies.items[*i].position.distance_squared(core);
        let Some(i) = (0..self.enemies.items.len()).filter(|i| threat(&self.enemies.items[*i])).min_by(|a, b| near_core(a).total_cmp(&near_core(b))) else { return };
        let enemy = &mut self.enemies.items[i];
        enemy.health -= SHOT_DAMAGE;
        enemy.flash = 0.18;
        let (at, dead) = (enemy.position, enemy.health <= 0.0);
        if self.feedback_bursts.len() < 32 {
            self.feedback_bursts.push((at + at.normalize() * 0.8, [0.40, 0.72, 1.0]));
        }
        if dead {
            self.fell_enemy(i);
        }
    }

    /// Puts fallen blocks back, as many as the time worked allows.
    pub(super) fn tick_rebuilding(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        let Some(near) = &mut self.works else { return 0 };
        near.lay_timer -= dt;
        if near.lay_timer > 0.0 {
            return 0;
        }
        near.lay_timer = 0.2;
        let key = near.site.key;
        let share = match note(self, key).and_then(|_| self.works_state()) {
            Some(w) if w.mended > 0.0 => w.mended,
            _ => return 0,
        };
        let planet = self.planet.seed;
        let people: Vec<DVec3> = std::iter::once(self.astronaut).chain(self.party.prey.iter().map(|p| p.at)).collect();
        let near = self.works.as_mut().expect("checked above");
        let Some(scars) = near.scars.get() else {
            if !near.asked {
                near.asked = true;
                let (site, generator, radius, slot) = (near.site.clone(), PlanetGenerator::new(planet), self.planet.radius_m, near.scars.clone());
                rayon::spawn(move || {
                    let _ = slot.set(site.scars(&generator, radius));
                });
            }
            return 0;
        };
        let due = (scars.len() as f64 * share) as usize;
        if near.settled.len() >= due || self.party.keeper(near.site.core) != self.party.me {
            return 0;
        }
        let mut touched = std::collections::HashMap::new();
        let mut laid = Vec::new();
        for (i, &((pos, xyz), block)) in scars[..due].iter().enumerate() {
            if laid.len() >= LAID_AT_ONCE {
                break;
            }
            if near.settled.contains(&i) {
                continue;
            }
            let Some(chunk) = chunks.chunks.get(&pos) else { continue };
            if chunk.get(xyz[0].into(), xyz[1].into(), xyz[2].into()) != Voxel::AIR {
                near.settled.insert(i);
                continue;
            }
            // What the player opened stays open; an unreadable record too.
            let index = ChunkData::index(xyz[0].into(), xyz[1].into(), xyz[2].into()) as u16;
            let edits = touched.entry(pos).or_insert_with(|| chunks.store.as_ref().map(|s| s.load(planet, pos)));
            if edits.as_ref().is_some_and(|e| e.as_ref().map_or(true, |e| e.contains_key(&index))) {
                near.settled.insert(i);
                continue;
            }
            let at = crate::voxel::interaction::Cell { chunk: pos, xyz }.center(chunks.grid);
            if people.iter().any(|p| (*p + p.normalize() * 0.9).distance(at) < 2.2) {
                continue; // later, when nobody stands there
            }
            near.settled.insert(i);
            laid.push((pos, xyz, block));
        }
        if laid.is_empty() {
            return 0;
        }
        if let Some((pos, xyz, _)) = laid.first().filter(|_| self.feedback_bursts.len() < 24) {
            let at = crate::voxel::interaction::Cell { chunk: *pos, xyz: *xyz }.center(chunks.grid);
            self.feedback_bursts.push((at, [0.35, 0.95, 0.62]));
        }
        // Dry worlds build with loose stone, which would fall back while the
        // wall is still open: like the generator, the drones wake no physics.
        let woken = chunks.updates.len();
        let written = chunks.edit_many(&laid);
        chunks.updates.truncate(woken);
        written.unwrap_or_else(|error| {
            eprintln!("[INSTALACAO] restauro não gravado: {error}");
            0
        })
    }

    /// What the installations did on this planet since `left`.
    pub(super) fn works_news(&self, left: f64) -> Vec<String> {
        let clock = self.world_clock();
        let mine: Vec<(Works, Works)> = self.progress.memory.works.iter().filter(|w| w.planet == self.planet.seed).map(|w| (w.at(left), w.at(clock))).collect();
        let mut news = Vec::new();
        let lit = mine.iter().filter(|(_, now)| now.powered()).count();
        if lit > 0 {
            news.push(format!("{lit} instalação(ões) sob seu comando seguem trabalhando."));
        }
        let dark: Vec<f64> = mine.iter().filter(|(was, now)| was.powered() && !now.powered()).map(|(was, _)| (clock - left) / YEAR_S - was.years_left()).collect();
        if let Some(longest) = dark.iter().copied().reduce(f64::max) {
            news.push(format!("{} ficou(aram) sem energia, a primeira há {longest:.0} anos.", dark.len()));
        }
        news
    }

    /// `/tp nucleo`: to the closest core.
    pub fn visit_core(&mut self) -> String {
        let radius = self.planet.radius_m;
        let Some(site) = installations::nearest(&self.generator, radius, self.astronaut, 4000.0).and_then(|f| f.open(&self.generator, radius)) else {
            return "Nenhuma instalação a menos de 4 km (só em universos v9 ou mais novos).".into();
        };
        let up = site.core.normalize();
        self.astronaut = site.core - up * 2.0 + up.any_orthonormal_vector() * 1.8;
        self.creative_flying = true;
        self.foot_velocity = DVec3::ZERO;
        format!("Teleportado para o núcleo: {}.", site.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{automata::STORE, simulation::enemies::EnemyKind, voxel::storage::DeltaStore};

    /// A player standing at the core of a ruin of a real v14 planet, with the
    /// chunks of its fallen blocks loaded.
    fn at_a_core() -> (Game, ChunkStreamer, Vec<Scar>) {
        for planet in (0..40_u64).flat_map(|s| crate::universe::star_system::StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x434f), 14, true).planets).filter(|p| p.landable() && p.radius_m > 200_000.0) {
            let mut g = Game::new(planet, 17);
            let Some(site) = installations::nearest(&g.generator, g.planet.radius_m, g.astronaut, 2500.0).and_then(|f| f.open(&g.generator, g.planet.radius_m)) else { continue };
            let up = site.core.normalize();
            g.mode = Mode::Foot;
            g.astronaut = site.core - up * 3.0 + up.any_orthonormal_vector();
            g.find_installation();
            assert_eq!(g.works.as_ref().map(|w| w.site.key), Some(site.key));
            let store = Arc::new(DeltaStore::in_memory());
            let mut s = ChunkStreamer::with_store(g.planet.seed, g.planet.radius_m, Some(store));
            let scars = site.scars(&g.generator, g.planet.radius_m);
            for ((pos, _), _) in &scars {
                s.chunks.entry(*pos).or_insert_with(|| Arc::new(ChunkData::generate(*pos, &g.generator, g.planet.radius_m)));
            }
            return (g, s, scars);
        }
        panic!("no ruin close to any landing site");
    }

    fn block(s: &ChunkStreamer, ((pos, x), _): &Scar) -> Voxel {
        s.chunks[pos].get(x[0].into(), x[1].into(), x[2].into())
    }

    #[test]
    fn a_claimed_core_works_through_a_trip_and_goes_dark_unfed() {
        let (mut g, _, _) = at_a_core();
        assert!(g.core_prompt().is_some() && g.interact());
        assert!(g.core_open && g.paused_by_panel());
        g.order_core(Order::Guard);
        assert!(g.progress.memory.works.is_empty(), "nobody obeys before the claim");
        g.enemies.spawn(EnemyKind::EnforcerMech, g.astronaut * 1.000001);
        g.claim_core();
        assert!(g.progress.memory.works.is_empty(), "its guard still stands");
        g.enemies.items.clear();
        g.claim_core();
        g.claim_core();
        assert_eq!(g.progress.memory.works.len(), 1);
        let (before, slot) = (g.works_state().unwrap().charge, g.inventory.slots.iter().position(|s| s.count == 0).unwrap());
        g.feed_core();
        assert_eq!(g.works_state().unwrap().charge, before, "a cell is needed");
        g.inventory.slots[slot] = crate::inventory::Stack { id: crate::tools::RTG_CELL, count: 1, wear: 0 };
        g.feed_core();
        assert_eq!(g.works_state().unwrap().charge, before + CELL_YEARS);
        assert_eq!(g.inventory.slots[slot].count, 0);
        g.order_core(Order::Fabricate);
        g.collect_core();
        g.collect_core();
        assert!(g.works_state().unwrap().goods < 1.0);
        g.pass_years(13.0);
        let now = g.works_state().unwrap();
        assert!(now.goods == STORE && (now.charge - (before + CELL_YEARS - 13.0)).abs() < 0.01);
        g.pass_years(before + CELL_YEARS);
        assert!(!g.works_state().unwrap().powered());
        assert!(g.progress.memory.chronicle.last().unwrap().text.contains("sem energia"));
        // The same after a save.
        let text = ron::to_string(&g.progress).unwrap();
        let back: crate::progression::Progress = ron::from_str(&text).unwrap();
        assert_eq!(back.memory.works, g.progress.memory.works);
    }

    #[test]
    fn rebuilding_waits_for_the_order_and_respects_the_player() {
        let (mut g, mut s, scars) = at_a_core();
        let run = |g: &mut Game, s: &mut ChunkStreamer| {
            for _ in 0..2000 {
                g.tick_rebuilding(0.25, s);
                if g.works.as_ref().unwrap().fallen().is_none() {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        };
        let open: Vec<&Scar> = scars.iter().filter(|c| block(&s, c) == Voxel::AIR).collect();
        assert!(open.len() > 20);
        g.claim_core();
        g.pass_years(3.0);
        g.find_installation();
        run(&mut g, &mut s);
        assert!(open.iter().all(|c| block(&s, c) == Voxel::AIR), "nothing moves without the order");
        // One hole the player set and took out, one filled with their glass.
        let glass = Voxel { id: 134, orientation: 0, state_data: 0 };
        let (kept, own) = (open[0], open[1]);
        s.edit(kept.0 .0, kept.0 .1, glass).unwrap();
        s.edit(kept.0 .0, kept.0 .1, Voxel::AIR).unwrap();
        s.edit(own.0 .0, own.0 .1, glass).unwrap();
        g.with_core(|w| w.charge = 100.0);
        g.order_core(Order::Restore);
        g.pass_years(2.0);
        assert_eq!(g.works_state().unwrap().mended, 1.0);
        g.find_installation();
        s.updates.clear();
        let away = g.astronaut * 1.00002; // nobody inside while they build
        g.astronaut = away;
        run(&mut g, &mut s);
        assert!(s.updates.is_empty(), "a rebuilt wall of loose stone stays up");
        assert_eq!(block(&s, kept), Voxel::AIR);
        assert_eq!(block(&s, own), glass);
        assert!(open[2..].iter().all(|c| block(&s, c) == c.1), "every other block is back");
        assert_eq!(g.tick_rebuilding(1.0, &mut s), 0, "and the work ends");
    }

    #[test]
    fn a_watch_fells_what_threatens_the_core() {
        let (mut g, _, _) = at_a_core();
        g.claim_core();
        g.with_core(|w| w.charge = 100.0);
        g.enemies.spawn(EnemyKind::Wolf, g.astronaut * 1.000001);
        g.order_core(Order::Fabricate);
        (0..60).for_each(|_| g.tick_watch(1.0));
        assert_eq!(g.enemies.items.len(), 1);
        g.order_core(Order::Guard);
        (0..60).for_each(|_| g.tick_watch(1.0));
        assert!(g.enemies.items.is_empty());
    }
}
