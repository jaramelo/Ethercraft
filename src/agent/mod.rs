//! Autonomous agent brain: survives, explores, plans crafting chains through
//! the real recipes, smelts, and builds a furnished cottage with a garden.
//! It only acts through `Body`, so NPCs can reuse it with their own body.
//!
//! Loop: survival reflexes preempt everything; otherwise, when idle, `think`
//! picks one job (walk, break, place, pick, smelt, craft at a station,
//! explore, sleep) from the current goal: settle → build the house stage by
//! stage → steel pickaxe → garden → wander and collect new item kinds.
pub mod blueprint;
pub mod body;
pub mod memory;
pub mod planner;
mod senses;
#[cfg(test)]
mod tests;

pub use body::{Body, Drive, REACH_M};
use blueprint::{Mat, Piece, Plan, Stage};
use memory::Memory;
use planner::{Next, Planner, Stock, Want};
use senses::flat_distance;

use crate::crafting::Recipe;
use crate::fabrication::station;
use crate::voxel::{block::Voxel, interaction::Cell, streamer::ChunkStreamer};
use glam::DVec3;

/// Seconds spent searching for one want before giving up on it.
const HUNT_BUDGET_S: f64 = 300.0;

#[derive(Clone, Copy, Debug)]
enum Job {
    Idle,
    Walk { to: DVec3, near: f64, until: f64 },
    Break { target: Cell, until: f64 },
    Place { piece: usize, until: f64 },
    Pick { at: DVec3, until: f64 },
    Collect { at: DVec3, until: f64 },
    Smelt { until: f64 },
    Craft { recipe: &'static Recipe, at: Cell, until: f64 },
    Explore { to: DVec3, until: f64 },
    Sleep { until: f64 },
    Stash { until: f64 },
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub broken: u32,
    pub placed: u32,
    pub crafted: u32,
    pub smelted: u32,
    pub picked: u32,
    pub strikes: u32,
    pub meals: u32,
}

pub struct Agent {
    pub name: String,
    pub memory: Memory,
    pub plan: Plan,
    pub stats: Stats,
    pub log: Vec<String>,
    pub goal: String,
    /// Prints every job choice (AETHER_AGENT_DEBUG).
    pub debug: bool,
    job: Job,
    /// Block being worked: (cell, seconds so far).
    work: Option<(Cell, f64)>,
    stuck: (f64, DVec3, u32),
    hunt: Option<(String, f64)>,
    shore: Option<(DVec3, f64)>,
    next_sleep: f64,
    /// The chest is not visited again before this: what it did not take the
    /// first time it will not take a second later.
    next_stash: f64,
    seed: u64,
    house: std::collections::HashSet<Cell>,
    /// Last walking target, for digging through what blocks it.
    pub(crate) heading: DVec3,
    /// Keep gathering this until the backpack holds the count (batching).
    quota: Option<(Want, u32, f64)>,
    /// Temporary side-step around an undiggable obstacle.
    detour: Option<(DVec3, f64)>,
}

fn item_name(id: u16) -> String {
    crate::items::definition(id).map_or(format!("#{id}"), |d| d.name)
}

impl Agent {
    pub fn new(name: impl Into<String>, seed: u64) -> Self {
        Self {
            name: name.into(),
            memory: Memory::default(),
            plan: blueprint::cottage(seed),
            stats: Stats::default(),
            log: Vec::new(),
            goal: String::from("chegar"),
            debug: std::env::var_os("AETHER_AGENT_DEBUG").is_some(),
            job: Job::Idle,
            work: None,
            stuck: (0.0, DVec3::ZERO, 0),
            hunt: None,
            shore: None,
            next_sleep: 0.0,
            next_stash: 0.0,
            seed,
            house: Default::default(),
            heading: DVec3::ZERO,
            quota: None,
            detour: None,
        }
    }

    fn say(&mut self, t: f64, text: impl Into<String>) {
        let line = format!("{:>6.0}s [{}] {}", t, self.name, text.into());
        eprintln!("[AGENT] {line}");
        self.log.push(line);
    }

    /// The material actually used for `mat` after substitutions.
    fn stone_floor(piece: &Piece, now: Voxel) -> bool {
        matches!(piece.mat, Mat::Planks | Mat::Log) && Mat::Stone.satisfied_by(now)
    }

    /// Floors and walls take stone when no wood is on hand, as a player on
    /// a treeless world would.
    fn piece_mat(&self, inv: &crate::inventory::Inventory, piece: &Piece) -> Mat {
        let mat = self.mat_for(piece.mat);
        let has = |m: Mat| inv.slots.iter().any(|s| s.count > 0 && m.accepts(s.id));
        if matches!(mat, Mat::Planks | Mat::Log) && !has(Mat::Planks) && !has(Mat::Log) {
            return Mat::Stone;
        }
        mat
    }

    pub(crate) fn mat_for(&self, mat: Mat) -> Mat {
        let mut m = mat;
        for _ in 0..4 {
            match self.memory.substitutes.get(&m) {
                Some(next) => m = *next,
                None => break,
            }
        }
        m
    }

    fn set_goal(&mut self, t: f64, goal: String) {
        if goal != self.goal {
            self.say(t, format!("objetivo: {goal}"));
            self.goal = goal;
        }
    }

    /// Placed pieces over all non-air pieces.
    pub fn progress(&self, chunks: &ChunkStreamer) -> (usize, usize) {
        let Some(home) = self.memory.home else {
            return (0, self.plan.pieces.iter().filter(|p| p.mat != Mat::Air).count());
        };
        let mut done = 0;
        let mut total = 0;
        for p in self.plan.pieces.iter().filter(|p| p.mat != Mat::Air) {
            total += 1;
            if senses::block(chunks, senses::offset(chunks, home, p.at)).is_some_and(|v| p.mat.satisfied_by(v) || self.mat_for(p.mat).satisfied_by(v) || Self::stone_floor(p, v)) {
                done += 1;
            }
        }
        (done, total)
    }

    /// One frame. Returns true when the world was edited (remesh).
    pub fn tick<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, dt: f64, t: f64) -> bool {
        self.memory.visit(body.eye());
        let held: Vec<u16> = body.inventory().slots.iter().filter(|s| s.count > 0).map(|s| s.id).collect();
        for id in self.memory.note_items(held.into_iter()) {
            self.say(t, format!("novo item: {}", item_name(id)));
        }
        if self.reflexes(body, chunks, t) {
            return false;
        }
        // Explorar ambiente hostil drena a vida sem parar: recua cedo. Só vale
        // a pena se estiver longe de casa (perto dela o Walk chega na hora e
        // isso virava um vaivém Explore ↔ Walk a cada tick).
        if body.health() < if body.hazard_gap() > 0 { 80.0 } else { 60.0 } {
            if let Job::Explore { .. } = self.job {
                if let Some(home) = self.memory.home {
                    let longe = flat_distance(body.feet(), home.center(chunks.grid)) > 8.0;
                    if longe {
                        self.say(t, "vida baixa: parando de explorar e voltando para a base");
                        self.job = Job::Walk { to: home.center(chunks.grid), near: 4.0, until: t + 180.0 };
                    }
                }
            }
        }
        if matches!(self.job, Job::Idle) {
            self.think(body, chunks, t);
            if self.debug {
                eprintln!("[AGENT JOB] {t:>6.1}s {:?} feet {:?}", self.job, chunks.grid.cell(body.feet()));
            }
        }
        self.act(body, chunks, dt, t)
    }

    // ——— Survival ———

    fn reflexes<B: Body>(&mut self, body: &mut B, chunks: &ChunkStreamer, t: f64) -> bool {
        // Hurt: top up past 80 so the body heals (it only regenerates when fed).
        if body.hunger() < 45.0 || body.health() < 90.0 && body.hunger() < 78.0 {
            if let Some(i) = body.inventory().slots.iter().position(|s| s.count > 0 && crate::tools::nutrition(s.id).is_some()) {
                if hold_slot(body, i) && body.eat() {
                    self.stats.meals += 1;
                    self.say(t, "comeu");
                }
            }
        }
        // Suit consumables: medkit when badly hurt, O2 canister when suffocating,
        // RTG cell when the battery is nearly gone.
        if body.health() < 45.0 {
            if let Some(i) = body.inventory().slots.iter().position(|s| s.count > 0 && s.id == crate::tools::MEDKIT) {
                if hold_slot(body, i) && body.eat() {
                    self.say(t, "usou kit médico");
                }
            }
        }
        if body.oxygen() < 30.0 {
            if let Some(i) = body.inventory().slots.iter().position(|s| s.count > 0 && s.id == crate::tools::O2_CANISTER) {
                if hold_slot(body, i) && body.eat() {
                    self.say(t, "cilindro de O₂");
                }
            }
        }
        if body.battery() < 20.0 {
            if let Some(i) = body.inventory().slots.iter().position(|s| s.count > 0 && s.id == crate::tools::RTG_CELL) {
                if hold_slot(body, i) && body.eat() {
                    self.say(t, "célula RTG");
                }
            }
        }
        // Uncovered hazard: stop exploring and get back to the base to gear up.
        if !body.is_aboard() && body.hazard_gap() > 0 && body.health() < 80.0 {
            if let Some(home) = self.memory.home {
                if flat_distance(body.feet(), home.center(chunks.grid)) > 8.0
                    && !matches!(self.job, Job::Walk { .. })
                {
                    self.set_goal(t, "traje insuficiente: voltar e melhorar o traje".into());
                    self.job = Job::Walk { to: home.center(chunks.grid), near: 4.0, until: t + 90.0 };
                    return true;
                }
            }
        }
        if body.in_water() {
            // Cross towards the goal while the tank holds air; bail out to the
            // nearest shore only when oxygen runs low (prevents drowning).
            if body.oxygen() > 40.0 && self.heading.length() > 1.0 {
                let rise = self.heading.length() > body.feet().length() + 0.5;
                body.drive(Drive {
                    to: Some(self.heading),
                    jump: rise,
                    ..Default::default()
                });
            } else {
                let shore = match self.shore {
                    Some((p, until)) if t < until => p,
                    _ => {
                        let p = self.find_shore(body);
                        self.shore = Some((p, t + 8.0));
                        p
                    }
                };
                body.drive(Drive { to: Some(shore), jump: true, ..Default::default() });
            }
            return true;
        }
        let eye = body.eye();
        let threat = body.threats().into_iter().map(|p| (p.distance(eye), p)).filter(|(d, _)| *d < 7.0).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((d, at)) = threat {
            if body.health() < 40.0 {
                let away = eye + (eye - at).normalize_or_zero() * 8.0;
                body.drive(Drive { to: Some(away), sprint: true, ..Default::default() });
            } else {
                // Mid range with a loaded blaster: shoot instead of closing in.
                if d > 3.0 && d < 20.0 {
                    let blaster = body
                        .inventory()
                        .slots
                        .iter()
                        .position(|s| s.count > 0 && s.id == crate::tools::BLASTER);
                    let ammo = body
                        .inventory()
                        .slots
                        .iter()
                        .any(|s| s.count > 0 && s.id == crate::tools::ENERGY_CELL);
                    if let (Some(i), true) = (blaster, ammo) {
                        hold_slot(body, i);
                        body.drive(Drive { look: Some(at), ..Default::default() });
                        if body.fire(chunks) {
                            self.stats.strikes += 1;
                        }
                        self.work = None;
                        return true;
                    }
                }
                // Sword first; an axe or pick still beats bare fists.
                if best_tool(body.inventory(), crate::tools::ToolKind::Sword).is_none() {
                    if !hold_best(body, crate::tools::ToolKind::Axe) {
                        hold_best(body, crate::tools::ToolKind::Pick);
                    }
                }
                hold_best(body, crate::tools::ToolKind::Sword);
                body.drive(Drive { to: (d > 2.2).then_some(at), look: Some(at), ..Default::default() });
                if body.strike() {
                    self.stats.strikes += 1;
                }
            }
            self.work = None;
            return true;
        }
        let _ = chunks;
        false
    }

    fn find_shore<B: Body>(&self, body: &B) -> DVec3 {
        let eye = body.eye();
        let up = eye.normalize();
        let side = up.any_orthonormal_vector();
        let other = up.cross(side);
        for dist in [15.0, 30.0, 60.0, 120.0, 240.0] {
            for k in 0..16 {
                let a = k as f64 * std::f64::consts::TAU / 16.0;
                let p = eye + (side * a.cos() + other * a.sin()) * dist;
                if body.dry(p) {
                    return p;
                }
            }
        }
        eye + side * 50.0
    }

    // ——— Deciding ———

    fn tiers<B: Body>(&self, body: &B, chunks: &ChunkStreamer) -> Vec<u8> {
        let mut tiers = vec![station::BACKPACK];
        // Benches installed in the mothership hull (P6).
        tiers.extend(body.station_tiers());
        for (&block, &cell) in &self.memory.stations {
            if senses::block(chunks, cell).is_some_and(|v| v.id == block) {
                match block {
                    crate::voxel::block::WORKBENCH => tiers.push(station::ASSEMBLER),
                    crate::voxel::block::FORGE => tiers.push(station::ALLOY_FORGE),
                    crate::voxel::block::FURNACE => tiers.push(planner::FURNACE),
                    _ => {}
                }
            }
        }
        tiers
    }

    fn think<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, t: f64) {
        self.memory.forgive(t);
        if body.is_aboard() {
            self.aboard_think(body, chunks, t);
            return;
        }
        self.declutter(body, t);
        let Some(home) = self.memory.home else {
            self.set_goal(t, "escolher um terreno plano e seco para a base".into());
            // Picky at first; after a few minutes any plot will do (the Clear and
            // Fill stages terraform it), as an impatient player would.
            match self.choose_site(body, chunks, (2.5 + t / 60.0).min(7.0)) {
                Some(cell) => {
                    self.memory.home = Some(cell);
                    self.house = self
                        .plan
                        .pieces
                        .iter()
                        .filter(|p| !matches!(p.mat, Mat::Air | Mat::Fill))
                        .map(|p| senses::offset(chunks, cell, p.at))
                        .collect();
                    let at = cell.center(chunks.grid);
                    self.say(t, format!("base marcada a {:.0} m daqui ({}×{})", flat_distance(body.feet(), at), self.plan.w, self.plan.d));
                }
                None => self.explore(body, t, 40.0),
            }
            return;
        };
        if body.is_night() && t >= self.next_sleep {
            if let Some(bed) = self.memory.bed {
                self.next_sleep = t + 240.0;
                self.set_goal(t, "dormir na cama da base".into());
                self.job = Job::Sleep { until: t + 60.0 };
                let _ = bed;
                return;
            }
        }
        if t >= self.next_stash && body.inventory().weight_kg() > body.inventory().capacity_kg * 0.7 && self.memory.stations.contains_key(&crate::voxel::block::CHEST) {
            self.set_goal(t, "guardar achados no baú".into());
            self.job = Job::Stash { until: t + 60.0 };
            return;
        }
        if let Some((want, n, deadline)) = self.quota {
            let held = Stock::of(body.inventory()).count(&want);
            let full = body.inventory().weight_kg() > body.inventory().capacity_kg * 0.8;
            if held < n && t < deadline && !full && self.gather(body, chunks, want, n - held, t) {
                return;
            }
            self.quota = None;
        }
        let has_steel = body.inventory().slots.iter().any(|s| s.count > 0 && s.id == 510);
        let steel_banned = self.memory.gave_up.contains(&Want::Item(510).label());
        for stage in [Stage::Clear, Stage::Shell, Stage::Furnish, Stage::Workshop, Stage::Garden] {
            if stage == Stage::Garden && !has_steel && !steel_banned {
                self.set_goal(t, "fazer a picareta de aço".into());
                if self.acquire(body, chunks, 510, 1, t) {
                    return;
                }
            }
            if self.build_stage(body, chunks, home, stage, t) {
                return;
            }
        }
        // Multi-objective: with the base standing, walk the tech tree. Each
        // target is skipped once owned and the first plannable one wins.
        for target in TECH {
            if body
                .inventory()
                .slots
                .iter()
                .any(|s| s.id == target && s.count > 0)
            {
                continue;
            }
            if self.acquire(body, chunks, target, 1, t) {
                self.set_goal(t, format!("progressão: {}", item_name(target)));
                return;
            }
        }
        self.set_goal(t, "explorar e colecionar itens novos".into());
        self.wander_and_collect(body, chunks, t);
    }

    /// Walks towards `to`; true once within `near` metres (horizontal).
    /// Used by the voyage layer to reach the SSTO.
    pub fn go_to<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, to: DVec3, near: f64, t: f64) -> bool {
        if senses::flat_distance(body.feet(), to) <= near {
            return true;
        }
        self.job = Job::Walk { to, near, until: t + 30.0 };
        self.act(body, chunks, crate::core::clock::STEP_S, t);
        false
    }

    /// Life aboard: walk the tech tree with the hull's benches. There is no
    /// terrain to mine or furnace to reach from inside the ship.
    fn aboard_think<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, t: f64) {
        for target in TECH {
            if body.inventory().slots.iter().any(|s| s.id == target && s.count > 0) {
                continue;
            }
            if self.acquire(body, chunks, target, 1, t) {
                self.set_goal(t, format!("progressão a bordo: {}", item_name(target)));
                return;
            }
        }
        self.set_goal(t, "a bordo: sem material para a próxima bancada".into());
        self.job = Job::Idle;
    }

    /// Starts a job for `stage`: first any piece doable with what is in the
    /// backpack (clearing included), else materials for the first piece
    /// still missing them.
    fn build_stage<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, home: Cell, stage: Stage, t: f64) -> bool {
        let label = format!("{:?}", stage).to_lowercase();
        let mut missing = None;
        let mut missing_masonry = false;
        for index in 0..self.plan.pieces.len() {
            let piece = self.plan.pieces[index];
            if piece.stage != stage {
                continue;
            }
            let cell = senses::offset(chunks, home, piece.at);
            if self.memory.hopeless(cell) {
                continue;
            }
            let Some(now) = senses::block(chunks, cell) else {
                // Not streamed in: walk home first (already there: wait for it).
                if flat_distance(body.feet(), home.center(chunks.grid)) < 6.0 {
                    continue;
                }
                self.job = Job::Walk { to: home.center(chunks.grid), near: 4.0, until: t + 30.0 };
                return true;
            };
            let mat = self.piece_mat(body.inventory(), &piece);
            if piece.mat.satisfied_by(now) || mat.satisfied_by(now) || Self::stone_floor(&piece, now) {
                continue;
            }
            if now.blocks_movement() {
                // Like a player, keep solid natural ground as floor/foundation.
                if self.house.contains(&cell) && piece.mat == Mat::Air || piece.at[2] <= 0 && piece.mat != Mat::Air && !self.house.contains(&cell) {
                    continue;
                }
                // Não cavar o chão sob os próprios pés se há vazio embaixo:
                // é queda certa (o replay chegou a 1 de vida assim).
                let up = body.up();
                let under = Cell::at(chunks.grid, body.feet() - up * 0.3);
                let supported_below = senses::block(chunks, senses::offset(chunks, cell, [0, 0, -1]))
                    .is_some_and(|v| v.blocks_movement());
                if cell == under && !supported_below {
                    continue;
                }
                self.set_goal(t, format!("construir a base ({label}): limpar o terreno"));
                self.job = Job::Break { target: cell, until: t + 25.0 };
                return true;
            }
            if piece.mat == Mat::Air {
                continue;
            }
            // Out-of-order pieces only once something holds them up.
            let supported = piece.at[2] <= 0
                || [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, -1], [0, 0, 1]]
                    .iter()
                    .any(|d| senses::block(chunks, senses::offset(chunks, cell, *d)).is_some_and(|v| v.blocks_movement()));
            if supported && body.inventory().slots.iter().any(|s| s.count > 0 && mat.accepts(s.id)) {
                self.set_goal(t, format!("construir a base ({label})"));
                self.job = Job::Place { piece: index, until: t + 12.0 };
                return true;
            }
            // Masonry is everywhere: fetch it before hunting rarer things.
            let masonry = matches!(mat, Mat::Stone | Mat::Fill);
            // Already carrying plenty: the piece waits on support, not stock.
            let held: u32 = body.inventory().slots.iter().filter(|s| mat.accepts(s.id)).map(|s| u32::from(s.count)).sum();
            if held >= 6 {
                continue;
            }
            if !piece.mat.opportunistic() && (missing.is_none() || masonry && !missing_masonry) {
                missing = Some(index);
                missing_masonry = masonry;
            }
        }
        let Some(index) = missing else {
            return false;
        };
        let piece = self.plan.pieces[index];
        let cell = senses::offset(chunks, home, piece.at);
        let mat = self.piece_mat(body.inventory(), &piece);
        {
            // Gather enough for the rest of this stage in one trip.
            let left = self.plan.pieces[index..].iter().filter(|p| p.stage == stage && p.mat == piece.mat).count() as u32;
            let batch = left.min(if matches!(piece.mat, Mat::Stone | Mat::Fill | Mat::Planks) { 20 } else { 8 });
            self.set_goal(t, format!("material para a base ({label}): {:?}", mat).to_lowercase());
            let started = match mat {
                Mat::Stone | Mat::Fill => {
                    self.start_quota(body, Want::Terrain, batch, t);
                    self.gather(body, chunks, Want::Terrain, batch, t)
                }
                m => {
                    let options: Vec<u16> = m.options().iter().copied().filter(|id| !self.memory.gave_up.contains(&Want::Item(*id).label())).collect();
                    let mut started = false;
                    for id in options {
                        if self.acquire(body, chunks, id, batch, t) {
                            started = true;
                            break;
                        }
                    }
                    started
                }
            };
            if started {
                return true;
            }
            // Nothing can supply this material: build it from something else.
            if let Some(other) = mat.fallback() {
                self.memory.substitutes.insert(mat, other);
                self.say(t, format!("sem {:?}: usando {:?} no lugar", mat, other).to_lowercase());
                return true;
            }
            for _ in 0..3 {
                self.memory.fail(cell);
            }
        }
        true
    }

    /// Plans towards `count` of `target`; starts a job and returns true, or
    /// false when it is held already or impossible.
    fn acquire<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, target: u16, count: u32, t: f64) -> bool {
        let tiers = self.tiers(body, chunks);
        let gave_up = self.memory.gave_up.clone();
        let banned = move |w: &Want| gave_up.contains(&w.label());
        let next = Planner { tiers: &tiers, banned: &banned }.next(target, count, &mut Stock::of(body.inventory()));
        // Aboard there is no terrain to mine or furnace to walk to: only
        // what the hull's benches can do with the stock already carried.
        if body.is_aboard() && matches!(next, Next::Gather(..) | Next::Smelt) {
            return false;
        }
        match next {
            Next::Have => false,
            Next::Craft(recipe) if recipe.tier <= station::BACKPACK => {
                let tier = body.station_tier(chunks, None);
                if crate::crafting::craft_many(body.inventory_mut(), recipe, tier, 1) > 0 {
                    self.stats.crafted += 1;
                    self.say(t, format!("fabricou {} na mochila", item_name(recipe.result)));
                    self.job = Job::Collect { at: body.feet(), until: t + 0.2 };
                    return true;
                }
                false
            }
            Next::Craft(recipe) => {
                let at = self
                    .memory
                    .stations
                    .iter()
                    .find(|(block, _)| match **block {
                        crate::voxel::block::WORKBENCH => crate::fabrication::satisfies(station::ASSEMBLER, recipe.tier),
                        crate::voxel::block::FORGE => crate::fabrication::satisfies(station::ALLOY_FORGE, recipe.tier),
                        _ => false,
                    })
                    .map(|(_, c)| *c);
                match at {
                    Some(at) => {
                        self.job = Job::Craft { recipe, at, until: t + 40.0 };
                        true
                    }
                    None => {
                        // Aboard: the selected hull bench crafts directly.
                        if !crate::fabrication::satisfies(body.station_tier(chunks, None), recipe.tier) {
                            body.select_station(recipe.tier);
                        }
                        let tier = body.station_tier(chunks, None);
                        if crate::fabrication::satisfies(tier, recipe.tier)
                            && crate::crafting::craft_many(body.inventory_mut(), recipe, tier, 1) > 0
                        {
                            self.stats.crafted += 1;
                            self.say(t, format!("fabricou {} a bordo", item_name(recipe.result)));
                            return true;
                        }
                        false
                    }
                }
            }
            Next::Smelt => {
                self.job = Job::Smelt { until: t + 150.0 };
                true
            }
            Next::Gather(want, n) => {
                self.start_quota(body, want, n, t);
                self.gather(body, chunks, want, n, t)
            }
            Next::Stuck => {
                let label = Want::Item(target).label();
                if self.memory.give_up(label.clone(), t) {
                    self.say(t, format!("sem caminho para {label}: deixando para depois"));
                }
                false
            }
        }
    }

    fn start_quota<B: Body>(&mut self, body: &B, want: Want, n: u32, t: f64) {
        let target = Stock::of(body.inventory()).count(&want) + n;
        self.quota = Some((want, target, t + 120.0));
    }

    fn gather<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, want: Want, _n: u32, t: f64) -> bool {
        if self.memory.gave_up.contains(&want.label()) {
            return false;
        }
        let feet = body.feet();
        let plant = body
            .plants()
            .into_iter()
            .filter(|p| want.accepts(p.yields))
            .map(|p| (p.position.distance(feet), p.position))
            .filter(|(d, _)| *d < 50.0)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, at)) = plant {
            self.job = Job::Pick { at, until: t + 25.0 };
            return true;
        }
        let tool = best_tool(body.inventory(), crate::tools::ToolKind::Pick);
        let table = senses::source_table(&want, tool);
        let home = self.memory.home.map(|h| senses::offset(chunks, h, self.plan.center()).center(chunks.grid));
        let house = &self.house;
        let memory = &self.memory;
        let skip = |c: Cell| memory.hopeless(c) || house.contains(&c) || home.is_some_and(|h| flat_distance(h, c.center(chunks.grid)) < 9.0);
        if let Some((cell, _)) = senses::nearest_source(chunks, feet, &table, 44.0, matches!(want, Want::Terrain), &skip) {
            self.hunt = None;
            self.job = Job::Break { target: cell, until: t + 40.0 };
            return true;
        }
        let label = want.label();
        match &self.hunt {
            Some((l, since)) if *l == label => {
                if t - since > HUNT_BUDGET_S {
                    self.say(t, format!("nada de {label} por perto após {:.0} min: desistindo", HUNT_BUDGET_S / 60.0));
                    self.memory.give_up(label, t);
                    self.hunt = None;
                    return false;
                }
            }
            _ => {
                self.say(t, format!("procurando {label}: explorando"));
                self.hunt = Some((label, t));
            }
        }
        self.explore(body, t, 60.0);
        true
    }

    /// Walks towards the least visited dry direction.
    fn explore<B: Body>(&mut self, body: &B, t: f64, dist: f64) {
        let eye = body.eye();
        let up = eye.normalize();
        let side = up.any_orthonormal_vector();
        let other = up.cross(side);
        let twist = (crate::core::seed::mix64(self.seed ^ t.to_bits()) % 1000) as f64 / 1000.0;
        let mut best: Option<(u32, DVec3)> = None;
        for k in 0..12 {
            let a = (k as f64 + twist) * std::f64::consts::TAU / 12.0;
            let p = eye + (side * a.cos() + other * a.sin()) * dist;
            if !body.dry(p) {
                continue;
            }
            let visits = self.memory.visits(p) + self.memory.visits(eye + (p - eye) * 0.5);
            if best.is_none_or(|(v, _)| visits < v) {
                best = Some((visits, p));
            }
        }
        let to = best.map_or(eye + side * dist, |(_, p)| p);
        self.job = Job::Explore { to, until: t + 40.0 };
    }

    fn wander_and_collect<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, t: f64) {
        // Pick any plant whose yield the agent has never held.
        let feet = body.feet();
        let novel = body
            .plants()
            .into_iter()
            .filter(|p| !self.memory.discovered.contains(&p.yields) && p.position.distance(feet) < 40.0)
            .min_by(|a, b| a.position.distance(feet).total_cmp(&b.position.distance(feet)));
        if let Some(p) = novel {
            self.job = Job::Pick { at: p.position, until: t + 25.0 };
            return;
        }
        // Mine an ore or block kind never held yet, if one is in sight.
        let tool = best_tool(body.inventory(), crate::tools::ToolKind::Pick);
        let table: Vec<bool> = (0..4096u16)
            .map(|id| crate::tools::loot(id, tool).is_some_and(|item| !self.memory.discovered.contains(&item)) && id != 0 && !crate::tools::is_station(id))
            .collect();
        let house = &self.house;
        let memory = &self.memory;
        let skip = |c: Cell| memory.hopeless(c) || house.contains(&c);
        if let Some((cell, v)) = senses::nearest_source(chunks, feet, &table, 30.0, true, &skip) {
            if v.is_solid() {
                self.job = Job::Break { target: cell, until: t + 30.0 };
                return;
            }
        }
        let home_far = self.memory.home.is_some_and(|h| flat_distance(feet, h.center(chunks.grid)) > 260.0);
        if home_far || body.inventory().weight_kg() > body.inventory().capacity_kg * 0.8 {
            let to = self.memory.home.expect("home set").center(chunks.grid);
            self.job = Job::Walk { to, near: 6.0, until: t + 120.0 };
        } else {
            self.explore(body, t, 80.0);
        }
    }

    /// Drops the heaviest stack the plans do not need when nearly full.
    fn declutter<B: Body>(&mut self, body: &mut B, t: f64) {
        let inv = body.inventory();
        if inv.weight_kg() < inv.capacity_kg * 0.85 || self.memory.stations.contains_key(&crate::voxel::block::CHEST) {
            return;
        }
        self.declutter_now(body, t);
    }

    fn declutter_now<B: Body>(&mut self, body: &mut B, t: f64) {
        let inv = body.inventory();
        let useful = |id: u16| self.keeps(id);
        let junk = inv
            .slots
            .iter()
            .enumerate()
            .skip(9)
            .chain(inv.slots.iter().enumerate().take(9))
            .filter(|(_, s)| s.count > 0 && !useful(s.id))
            // Drop what actually weighs: tossing near-weightless samples frees
            // nothing and the item magnet pulls them straight back.
            .map(|(i, s)| (i, s.id, s.count, f64::from(s.count) * crate::inventory::block_weight(s.id)))
            .filter(|(.., kg)| *kg >= 2.0)
            .max_by(|a, b| a.3.total_cmp(&b.3))
            .map(|(i, id, n, _)| (i, id, n));
        if let Some((i, id, n)) = junk {
            body.drop_slot(i);
            self.memory.dropped.insert(id);
            self.say(t, format!("mochila cheia: largou {n}× {}", item_name(id)));
        }
    }

    fn choose_site<B: Body>(&self, body: &B, chunks: &ChunkStreamer, tolerance: f64) -> Option<Cell> {
        let eye = body.eye();
        let up = eye.normalize();
        let side = up.any_orthonormal_vector();
        let other = up.cross(side);
        let (w, d) = (self.plan.w, self.plan.d);
        let mut best: Option<(f64, Cell)> = None;
        for r in [0.0, 10.0, 20.0, 32.0, 45.0, 60.0] {
            for k in 0..if r == 0.0 { 1 } else { 10 } {
                let a = k as f64 * std::f64::consts::TAU / 10.0;
                let dir = (eye + (side * a.cos() + other * a.sin()) * r).normalize();
                if !body.dry(dir) {
                    continue;
                }
                let g = body.ground(chunks, dir);
                let anchor = Cell::at(chunks.grid, dir * (g - 0.5));
                let mut heights = Vec::new();
                for [x, y] in [[0, 0], [w - 1, 0], [0, d - 1], [w - 1, d - 1], [w / 2, d / 2], [0, -6], [w - 1, -6], [w / 2, -3]] {
                    let p = senses::offset(chunks, anchor, [x, y, 0]).center(chunks.grid).normalize();
                    if !body.dry(p) {
                        heights.clear();
                        break;
                    }
                    heights.push(body.ground(chunks, p));
                }
                if heights.is_empty() {
                    continue;
                }
                let lo = heights.iter().copied().fold(f64::MAX, f64::min);
                let hi = heights.iter().copied().fold(f64::MIN, f64::max);
                let score = (hi - lo) + r * 0.03;
                if hi - lo <= tolerance && best.as_ref().is_none_or(|b| score < b.0) {
                    // Sit the floor on the middle height of the plot.
                    let mut sorted = heights.clone();
                    sorted.sort_by(f64::total_cmp);
                    let mid = sorted[sorted.len() / 2];
                    best = Some((score, Cell::at(chunks.grid, dir * (mid - 0.5))));
                }
            }
            if best.as_ref().is_some_and(|b| b.0 < 1.2) {
                break;
            }
        }
        best.map(|(_, c)| c)
    }

    // ——— Acting ———

    fn act<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, dt: f64, t: f64) -> bool {
        match self.job {
            Job::Idle => {
                body.drive(Drive::default());
                false
            }
            Job::Walk { to, near, until } => {
                if self.go(body, chunks, to, near, t, dt) || t > until {
                    self.job = Job::Idle;
                }
                self.dig(body, chunks, dt, t)
            }
            Job::Explore { to, until } => {
                if self.go(body, chunks, to, 3.0, t, dt) || t > until {
                    self.job = Job::Idle;
                }
                self.dig(body, chunks, dt, t)
            }
            Job::Collect { at, until } => {
                // Walk over every loose drop near the spot until none is left.
                let feet = body.feet();
                let next = body
                    .loose_items()
                    .into_iter()
                    .filter(|(id, p)| p.distance(at) < 4.0 && !self.memory.dropped.contains(id))
                    .map(|(_, p)| p)
                    .min_by(|a, b| a.distance(feet).total_cmp(&b.distance(feet)));
                match next {
                    Some(p) if t <= until => {
                        self.go(body, chunks, p, 0.2, t, dt);
                    }
                    _ => self.job = Job::Idle,
                }
                self.dig(body, chunks, dt, t)
            }
            Job::Pick { at, until } => {
                if t > until {
                    self.job = Job::Idle;
                } else if self.go(body, chunks, at, 1.4, t, dt) {
                    body.drive(Drive { look: Some(at), ..Default::default() });
                    if body.pick_plant() {
                        self.stats.picked += 1;
                    }
                    self.job = Job::Collect { at, until: t + 1.5 };
                }
                self.dig(body, chunks, dt, t)
            }
            Job::Break { target, until } => self.act_break(body, chunks, target, until, dt, t),
            Job::Place { piece, until } => self.act_place(body, chunks, piece, until, dt, t),
            Job::Smelt { until } => self.act_smelt(body, chunks, until, dt, t),
            Job::Craft { recipe, at, until } => {
                let stand = self.inside_point(chunks, self.plan.center());
                if t > until {
                    self.job = Job::Idle;
                } else if at.center(chunks.grid).distance(body.eye()) < 4.5 || self.go_home_point(body, chunks, stand, true, 0.8, t, dt) {
                    let tier = body.station_tier(chunks, Some(at));
                    if crate::crafting::craft_many(body.inventory_mut(), recipe, tier, 1) > 0 {
                        self.stats.crafted += 1;
                        self.say(t, format!("fabricou {} na bancada", item_name(recipe.result)));
                    }
                    body.station_tier(chunks, None);
                    self.job = Job::Idle;
                }
                self.dig(body, chunks, dt, t)
            }
            Job::Stash { until } => self.act_stash(body, chunks, until, dt, t),
            Job::Sleep { until } => {
                let Some(bed) = self.memory.bed else {
                    self.job = Job::Idle;
                    return false;
                };
                let stand = self.inside_point(chunks, self.plan.center());
                if t > until || !body.is_night() {
                    self.job = Job::Idle;
                } else if self.go_home_point(body, chunks, stand, true, 0.8, t, dt) {
                    if body.rest(chunks, bed) {
                        self.say(t, "dormiu na cama");
                    }
                    self.job = Job::Idle;
                }
                false
            }
        }
    }

    /// Walks to `to` (horizontal); true on arrival. Jumps when blocked and
    /// digs the obstacle after repeated failures.
    fn go<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, to: DVec3, near: f64, t: f64, _dt: f64) -> bool {
        // Walled in and heading out: leave through the door first.
        if self.memory.home.is_some() && self.is_inside(body, chunks) && !self.point_inside(chunks, to) && self.walls_up(chunks) {
            let into = self.point(chunks, self.plan.door_inside());
            let out = self.point(chunks, self.plan.door_outside());
            let feet = body.feet();
            // Past the inner door point (nearer the outside than it): commit.
            let next = if flat_distance(feet, into) < 1.0 || flat_distance(feet, out) < flat_distance(into, out) { out } else { into };
            if self.debug && (t * 0.5).fract() < 0.01 {
                let home = self.memory.home.unwrap();
                let rel = |c: Cell| (0..self.plan.pieces.len()).find(|i| senses::offset(chunks, home, self.plan.pieces[*i].at) == c).map(|i| (self.plan.pieces[i].at, self.plan.pieces[i].mat));
                let eye = body.eye();
                let up = body.up();
                let f = { let d = next - eye; (d - up * d.dot(up)).normalize_or_zero() };
                let ahead: Vec<_> = [eye + f * 0.9 - up * 0.3, eye + f * 0.9 - up * 1.2, eye + up * 0.9, eye - up * 2.0].iter().map(|p| { let c = Cell::at(chunks.grid, *p); (senses::block(chunks, c).map(|v| v.id), rel(c)) }).collect();
                eprintln!("[AGENT EXIT] {t:>6.1}s to_into {:.1} to_out {:.1} rise_into {:.1} heading_out {} ahead {:?}", flat_distance(feet, into), flat_distance(feet, out), into.length() - feet.length(), next == out, ahead);
            }
            // Preso demais na saída: aja como fora de casa (pular, desviar,
            // cavar obstáculo que não seja da casa) em vez de empurrar a porta.
            return self.go_raw(body, chunks, next, 0.3, t, self.stuck.2 < 3) && false;
        }
        let indoors = self.memory.home.is_some() && self.is_inside(body, chunks) && self.walls_up(chunks);
        // Outside with the house in the way: go round it, not back in.
        if !indoors && self.memory.home.is_some() && !self.point_inside(chunks, to) && self.walls_up(chunks) {
            let feet = body.feet();
            let up = body.up();
            let flat = |v: DVec3| v - up * v.dot(up);
            let c = self.point(chunks, self.plan.center());
            let span = flat(to - feet);
            let d = span.normalize_or_zero();
            let along = flat(c - feet).dot(d);
            let r = f64::from(self.plan.w.max(self.plan.d)) * 0.75;
            if along > 0.0 && along < span.length() {
                let q = feet + d * along;
                let off = flat(q - c);
                if off.length() < r + 1.0 {
                    let side = if off.length() > 0.1 { off.normalize() } else { up.cross(d).normalize_or_zero() };
                    let waypoint = c + side * (r + 2.5);
                    return self.go_raw(body, chunks, waypoint, 1.0, t, false) && false;
                }
            }
        }
        self.go_raw(body, chunks, to, near, t, indoors)
    }

    fn point_inside(&self, chunks: &ChunkStreamer, p: DVec3) -> bool {
        let c = self.point(chunks, self.plan.center());
        flat_distance(p, c) < f64::from(self.plan.w.min(self.plan.d)) / 2.0 + 0.5
    }

    /// `indoors`: inside our own walls, walk plainly: no detours, digs or jumps.
    fn go_raw<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, to: DVec3, near: f64, t: f64, indoors: bool) -> bool {
        let feet = body.feet();
        self.heading = to;
        let dist = flat_distance(feet, to);
        if dist <= near {
            body.drive(Drive::default());
            self.stuck = (t, feet, 0);
            return true;
        }
        if t - self.stuck.0 > 1.5 {
            // Progress is measured towards the goal: sliding along a wall
            // is not progress.
            let gained = flat_distance(self.stuck.1, to) - dist;
            let strikes = if gained < 0.6 { self.stuck.2 + 1 } else { 0 };
            self.stuck = (t, feet, strikes);
            if strikes >= 2 && self.work.is_none() {
                // Dentro de casa não se cava a própria parede, mas empurrá-la
                // para sempre é pior: pelo menos contorne em busca da saída.
                if !indoors {
                    self.work = self.obstacle(body, chunks).map(|c| (c, 0.0));
                }
                if self.work.is_none() && strikes >= 3 {
                    // Nothing to dig: walk round it for a moment.
                    let up = body.up();
                    let ahead = (to - feet) - up * (to - feet).dot(up);
                    let side = up.cross(ahead.normalize_or_zero());
                    let sign = if strikes % 2 == 0 { 1.0 } else { -1.0 };
                    self.detour = Some((feet + side * sign * 4.0 + ahead.normalize_or_zero() * 1.0, t + 1.6));
                }
            }
        }
        if self.work.is_some() {
            return false;
        }
        let aim = match self.detour {
            Some((p, until)) if t < until => p,
            _ => {
                self.detour = None;
                to
            }
        };
        // Walled in below the goal with nothing left to dig: jump and put a
        // block under the feet (pillar up), as players do.
        let climb = (to.length() - feet.length()) > 2.5;
        if self.stuck.2 >= 3 && climb && !indoors {
            if let Some(slot) = pick_material(body.inventory(), Mat::Fill) {
                let up = body.up();
                // A jump needs headroom: clear the cell above the head first.
                let over = Cell::at(chunks.grid, body.eye() + up * 0.8);
                if senses::block(chunks, over).is_some_and(|v| v.blocks_movement()) && !self.house.contains(&over) {
                    self.work = Some((over, 0.0));
                    return false;
                }
                let below = Cell::at(chunks.grid, body.feet() - up * 0.3);
                let free = senses::block(chunks, below).is_some_and(|v| !v.blocks_movement());
                let support = senses::block(chunks, senses::offset(chunks, below, [0, 0, -1])).is_some_and(|v| v.blocks_movement());
                body.drive(Drive { jump: true, ..Default::default() });
                if self.debug && (t * 4.0).fract() < 0.02 {
                    eprintln!("[AGENT PILLAR] {t:>6.1}s free {free} support {support} below {:?} feet {:?}", senses::block(chunks, below).map(|v| v.id), Cell::at(chunks.grid, body.feet()));
                }
                if free && support && !self.house.contains(&below) {
                    hold_slot(body, slot);
                    if let Some(v) = body.inventory().selected_block() {
                        if body.place(chunks, below, v) {
                            self.stats.placed += 1;
                            self.stuck.2 = 2;
                        }
                    }
                }
                return false;
            }
        }
        let up = body.up();
        let ahead = (aim - feet) - up * (aim - feet).dot(up);
        // Steep drop ahead while heading down: cut a stair into the cliff
        // instead of walking off it and taking fall damage.
        if !indoors && aim.length() < feet.length() - 1.0 {
            let forward = ahead.normalize_or_zero();
            let ground = body.ground(chunks, (feet + forward).normalize());
            let drop = feet.length() - ground;
            if drop > 5.0 {
                let below = Cell::at(chunks.grid, feet - up * 1.2);
                if senses::block(chunks, below).is_some_and(|v| v.blocks_movement())
                    && !self.house.contains(&below)
                {
                    self.work = Some((below, 0.0));
                    return false;
                }
            }
        }
        // Hop up one-block steps before bumping into them.
        let knee = feet + up * 0.5 + ahead.normalize_or_zero() * 0.75;
        let step = senses::block(chunks, Cell::at(chunks.grid, knee)).is_some_and(|v| v.blocks_movement());
        body.drive(Drive { to: Some(aim), sprint: dist > 14.0, jump: !indoors && (step || self.stuck.2 >= 1), look: None });
        false
    }

    /// Solid cell blocking the way. Climbing (target above the feet) cuts
    /// a staircase: head height ahead, the cell above it, then above the
    /// head, leaving the knee-high block as the step. Level or downhill it
    /// tunnels through. House cells are never dug.
    fn obstacle<B: Body>(&self, body: &B, chunks: &ChunkStreamer) -> Option<Cell> {
        let eye = body.eye();
        let up = body.up();
        let forward = self.facing(body);
        let climb = (self.heading.length() - body.feet().length()) > 0.6;
        let ahead = eye + forward * 0.9;
        let probes = if climb {
            [ahead - up * 0.3, ahead + up * 0.7, eye + up * 0.9]
        } else {
            [ahead - up * 0.3, ahead - up * 1.2, eye + up * 0.9]
        };
        probes
            .into_iter()
            .map(|p| Cell::at(chunks.grid, p))
            .find(|c| senses::block(chunks, *c).is_some_and(|v| v.blocks_movement()) && !self.house.contains(c))
    }

    fn facing<B: Body>(&self, body: &B) -> DVec3 {
        let up = body.up();
        let d = self.heading - body.eye();
        (d - up * d.dot(up)).normalize_or_zero()
    }

    /// Works the queued obstacle cell; true when something broke.
    fn dig<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, dt: f64, t: f64) -> bool {
        let Some((cell, progress)) = self.work else {
            return false;
        };
        let Some(v) = senses::block(chunks, cell).filter(|v| v.blocks_movement()) else {
            self.work = None;
            return false;
        };
        hold_best(body, crate::tools::best_tool_for(v.id));
        body.drive(Drive { look: Some(cell.center(chunks.grid)), ..Default::default() });
        body.swing(dt);
        let progress = progress + dt;
        if progress >= body.break_seconds(v.id) {
            self.work = None;
            let walled = self.stuck.2 >= 2;
            self.stuck.2 = 0;
            if body.finish_break(chunks, cell, v) {
                self.stats.broken += 1;
                // Still walled in: chain straight into the next obstacle.
                if walled {
                    self.work = self.obstacle(body, chunks).map(|c| (c, 0.0));
                }
                if self.debug {
                    let held = crate::tools::loot(v.id, body.inventory().selected_tool());
                    eprintln!("[AGENT DIG] {t:>6.1}s kg={:.1}/{:.0} free={} broke {} -> {:?} rock={}", body.inventory().weight_kg(), body.inventory().capacity_kg, body.inventory().slots.iter().filter(|s| s.count == 0).count(), item_name(v.id), held.map(item_name), body.inventory().slots.iter().filter(|s| s.count > 0 && Mat::Stone.accepts(s.id)).map(|s| u32::from(s.count)).sum::<u32>());
                }
                return true;
            }
            if self.debug {
                eprintln!("[AGENT DIG] {t:>6.1}s could not break {} at {cell:?}", item_name(v.id));
            }
            self.memory.fail(cell);
            return false;
        }
        if progress > 30.0 {
            self.work = None;
            self.memory.fail(cell);
            let _ = t;
            return false;
        }
        self.work = Some((cell, progress));
        false
    }

    fn act_break<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, target: Cell, until: f64, dt: f64, t: f64) -> bool {
        // O prazo vale mesmo com escavação em andamento: sem isto um alvo
        // inalcançável (ou duro demais) cavava para sempre e nunca era
        // marcado como sem esperança.
        if t > until {
            self.memory.fail(target);
            self.work = None;
            self.job = Job::Idle;
            return false;
        }
        if self.work.is_some() {
            // Preso há tempo demais enquanto cava: o alvo não está acessível.
            // Solta-o para o planejador escolher outro (3 falhas = sem esperança).
            if self.stuck.2 >= 6 {
                self.memory.fail(target);
                self.work = None;
                self.job = Job::Idle;
                return false;
            }
            return self.dig(body, chunks, dt, t);
        }
        let Some(v) = senses::block(chunks, target).filter(|v| v.blocks_movement() || v.is_solid()) else {
            self.job = Job::Collect { at: target.center(chunks.grid), until: t + 2.5 };
            return false;
        };
        let center = target.center(chunks.grid);
        let eye = body.eye();
        let far = center.distance(eye) > REACH_M - 0.5;
        let up = body.up();
        let side = (eye - center) - up * (eye - center).dot(up);
        let stand = center + side.normalize_or_zero() * 1.6;
        // Line of sight: whatever is in the way within reach is dug first,
        // like a player tunnelling down to an ore.
        let ray = crate::voxel::interaction::raycast(eye, (center - eye).normalize_or_zero(), chunks, center.distance(eye).min(REACH_M - 0.5) + 0.3);
        if self.debug && (t * 0.5).fract() < dt * 0.5 {
            eprintln!(
                "[AGENT BREAK] {t:>6.1}s door {:?} dist {:.1} far {far} stand {:.1} ray {:?} inside {} stuck {} feet {:?} target {:?}",
                self.memory.home.map(|h| [[self.plan.w / 2, 0, 1], [self.plan.w / 2, 0, 2], [self.plan.w / 2, -1, 1], [self.plan.w / 2, -1, 2], [self.plan.w / 2, 1, 1], [self.plan.w / 2, -2, 1], [self.plan.w / 2, 0, 0], [self.plan.w / 2, -1, 0]].map(|d| senses::block(chunks, senses::offset(chunks, h, d)).map(|v| v.id))),
                center.distance(eye),
                flat_distance(body.feet(), stand),
                ray.as_ref().map(|h| (h.cell == target, h.block.id)),
                self.is_inside(body, chunks),
                self.stuck.2,
                chunks.grid.cell(body.feet()),
                target
            );
        }
        let cell = match ray {
            Some(hit) if hit.cell == target => target,
            Some(hit) if hit.block.blocks_movement() && (!far || flat_distance(body.feet(), stand) < 1.0) => {
                if self.house.contains(&hit.cell) {
                    self.memory.fail(target);
                    self.job = Job::Idle;
                    return false;
                }
                hit.cell
            }
            _ if far => {
                // Approach from the side, not from on top of it.
                let there = self.go(body, chunks, stand, 0.8, t, dt);
                // Standing right by it and still out of reach (a trunk hanging
                // overhead), or walled off: waiting out the clock changes nothing.
                if (there && self.work.is_none()) || self.stuck.2 >= 10 {
                    self.memory.fail(target);
                    self.stuck = (t, body.feet(), 0);
                    self.job = Job::Idle;
                    return false;
                }
                return self.dig(body, chunks, dt, t);
            }
            _ => target,
        };
        let _ = v;
        self.work = Some((cell, 0.0));
        self.dig(body, chunks, dt, t)
    }

    /// World point of a blueprint cell.
    fn point(&self, chunks: &ChunkStreamer, at: [i32; 3]) -> DVec3 {
        let home = self.memory.home.expect("home set");
        senses::offset(chunks, home, at).center(chunks.grid)
    }

    fn inside_point(&self, chunks: &ChunkStreamer, at: [i32; 3]) -> DVec3 {
        let [x, y, _] = at;
        self.point(chunks, [x.clamp(1, self.plan.w - 2), y.clamp(1, self.plan.d - 2), 1])
    }

    fn is_inside<B: Body>(&self, body: &B, chunks: &ChunkStreamer) -> bool {
        let feet = body.feet();
        let c = self.point(chunks, self.plan.center());
        let half = f64::from(self.plan.w.min(self.plan.d)) / 2.0 - 0.6;
        flat_distance(feet, c) < half && (feet.length() - c.length()).abs() < 2.5
    }

    /// Some of the ground-floor wall stands: crossing it needs the door. A
    /// half-built shell already traps whoever ignores the gap.
    fn walls_up(&self, chunks: &ChunkStreamer) -> bool {
        let Some(home) = self.memory.home else {
            return false;
        };
        let (w, d) = (self.plan.w, self.plan.d);
        let probes = [[0, 1], [0, d - 2], [w - 1, 1], [w - 1, d - 2], [1, d - 1], [w - 2, d - 1], [1, 0], [w - 2, 0]];
        let standing = probes
            .iter()
            .filter(|[x, y]| senses::block(chunks, senses::offset(chunks, home, [*x, *y, 1])).is_some_and(|v| v.blocks_movement()))
            .count();
        standing >= 2
    }

    /// Walks to a house point through the door when crossing the walls.
    #[allow(clippy::too_many_arguments)]
    fn go_home_point<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, to: DVec3, inside: bool, near: f64, t: f64, dt: f64) -> bool {
        if self.walls_up(chunks) && self.is_inside(body, chunks) != inside {
            let out = self.point(chunks, self.plan.door_outside());
            let into = self.point(chunks, self.plan.door_inside());
            let gap = self.point(chunks, [self.plan.w / 2, 0, 1]);
            let (here, there) = if inside { (out, into) } else { (into, out) };
            let feet = body.feet();
            let next = if flat_distance(feet, here) < 1.0 || flat_distance(feet, gap) < 1.3 || flat_distance(feet, there) < flat_distance(here, there) { there } else { here };
            self.go(body, chunks, next, 0.3, t, dt);
            return false;
        }
        self.go(body, chunks, to, near, t, dt)
    }

    fn act_place<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, index: usize, until: f64, dt: f64, t: f64) -> bool {
        if self.work.is_some() {
            return self.dig(body, chunks, dt, t);
        }
        let piece = self.plan.pieces[index];
        let cell = senses::offset(chunks, self.memory.home.expect("home set"), piece.at);
        let mat = self.piece_mat(body.inventory(), &piece);
        if senses::block(chunks, cell).is_none_or(|v| piece.mat.satisfied_by(v) || mat.satisfied_by(v) || Self::stone_floor(&piece, v) || v.blocks_movement()) || t > until {
            if t > until {
                self.memory.fail(cell);
            }
            self.job = Job::Idle;
            return false;
        }
        let center = cell.center(chunks.grid);
        let furniture = piece.inside && piece.at[2] <= 3;
        let stand = if furniture {
            self.point(chunks, self.plan.center())
        } else if piece.inside {
            self.inside_point(chunks, piece.at)
        } else {
            let pivot = if piece.stage == Stage::Garden { self.point(chunks, self.plan.garden_center()) } else { self.point(chunks, self.plan.center()) };
            let up = center.normalize();
            let out = (center - pivot) - up * (center - pivot).dot(up);
            let out = if piece.stage == Stage::Garden { -out } else { out };
            let dir = if out.length() < 0.5 { up.any_orthonormal_vector() } else { out.normalize() };
            center + dir * 2.2
        };
        let arrived = self.go_home_point(body, chunks, stand, piece.inside, 0.7, t, dt);
        let close = center.distance(body.eye()) < REACH_M - 0.3;
        if self.debug && (t * 2.0).fract() < dt * 2.0 {
            eprintln!(
                "[AGENT PLACE] {t:>6.1}s {:?} at {:?} stand {:.1} m reach {:.1} m stuck {} inside {} work {:?}",
                piece.mat,
                piece.at,
                flat_distance(body.feet(), stand),
                center.distance(body.eye()),
                self.stuck.2,
                self.is_inside(body, chunks),
                self.work
            );
        }
        // Any spot within reach will do; the stand point only guides the walk.
        if !(arrived || close) {
            return self.dig(body, chunks, dt, t);
        }
        if !close {
            self.memory.fail(cell);
            self.job = Job::Idle;
            return false;
        }
        let Some(slot) = pick_material(body.inventory(), mat) else {
            self.job = Job::Idle;
            return false;
        };
        hold_slot(body, slot);
        let Some(mut voxel) = body.inventory().selected_block() else {
            self.job = Job::Idle;
            return false;
        };
        if piece.shape != 0 && !voxel.is_shaped() {
            voxel = voxel.with_shape(piece.shape);
        }
        if piece.mat == Mat::Fence && mat != Mat::Fence && !voxel.is_shaped() {
            // A stone garden wall where there is no wood for fences.
            voxel = voxel.with_shape(2);
        }
        if voxel.is_shaped() {
            voxel = voxel.with_facing(piece.facing);
        }
        if piece.mat == Mat::Door {
            voxel = Voxel { state_data: 1, ..voxel };
        }
        body.drive(Drive { look: Some(center), ..Default::default() });
        if body.place(chunks, cell, voxel) {
            self.stats.placed += 1;
            match piece.mat {
                Mat::Furnace => _ = self.memory.stations.insert(crate::voxel::block::FURNACE, cell),
                Mat::Workbench => _ = self.memory.stations.insert(crate::voxel::block::WORKBENCH, cell),
                Mat::Forge => _ = self.memory.stations.insert(crate::voxel::block::FORGE, cell),
                Mat::Chest => _ = self.memory.stations.entry(crate::voxel::block::CHEST).or_insert(cell),
                Mat::Bed => self.memory.bed = Some(cell),
                _ => {}
            }
            if matches!(piece.mat, Mat::Furnace | Mat::Workbench | Mat::Forge | Mat::Chest | Mat::Bed | Mat::Door) {
                self.say(t, format!("colocou {} na base", item_name(voxel.id)));
            }
            let (done, total) = self.progress(chunks);
            if done % 25 == 0 {
                self.say(t, format!("base {done}/{total} peças"));
            }
            self.job = Job::Idle;
            return true;
        }
        if self.memory.fail(cell) >= 3 {
            self.say(t, format!("não conseguiu colocar {:?} em {:?}", piece.mat, piece.at));
        }
        self.job = Job::Idle;
        false
    }

    /// Things worth keeping on the body: tools, food, fuel, building stock
    /// and anything a plan still asks for.
    fn keeps(&self, id: u16) -> bool {
        crate::fabrication::element_of(id).is_none()
            && crate::crafting::family_of(id) != Some(crate::crafting::Family::Alloy)
            && (crate::tools::tool(id).is_some()
                || crate::tools::nutrition(id).is_some()
                || crate::stations::burn_seconds(id) > 0.0
                || crate::stations::smelt(id).is_some_and(|out| out == crate::tools::IRON_INGOT)
                || crate::universe::food_plants::seed_slot(id).is_some()
                || self.plan.pieces.iter().any(|p| p.mat != Mat::Air && self.mat_for(p.mat).accepts(id))
                || crate::crafting::all_recipes().any(|r| r.result == id))
    }

    fn act_stash<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, until: f64, dt: f64, t: f64) -> bool {
        let Some(&chest) = self.memory.stations.get(&crate::voxel::block::CHEST) else {
            self.job = Job::Idle;
            return false;
        };
        let at = chest.center(chunks.grid);
        if t > until {
            // Could not get to it: carry on and try again later.
            self.next_stash = t + 240.0;
            self.job = Job::Idle;
            return false;
        }
        if at.distance(body.eye()) > 4.0 {
            self.go(body, chunks, at, 1.5, t, dt);
            return self.dig(body, chunks, dt, t);
        }
        body.drive(Drive { look: Some(at), ..Default::default() });
        let keep: Vec<bool> = body.inventory().slots.iter().map(|s| s.count == 0 || self.keeps(s.id)).collect();
        // Masonry beyond two stacks goes in too.
        let mut moved = 0u32;
        body.with_station(chunks, chest, crate::voxel::block::CHEST, &mut |station, inv| {
            for (i, keep) in keep.iter().enumerate() {
                if *keep || i == inv.selected {
                    continue;
                }
                let mut stack = inv.slots[i];
                moved += u32::from(station.deposit(&mut stack));
                inv.slots[i] = stack;
            }
        });
        if moved > 0 {
            self.say(t, format!("guardou {moved} itens no baú"));
        } else {
            // Nothing stashable: free room by dropping instead.
            self.declutter_now(body, t);
        }
        if body.inventory().weight_kg() > body.inventory().capacity_kg * 0.7 {
            self.next_stash = t + 240.0;
        }
        self.job = Job::Idle;
        false
    }

    fn act_smelt<B: Body>(&mut self, body: &mut B, chunks: &mut ChunkStreamer, until: f64, dt: f64, t: f64) -> bool {
        let Some(&furnace) = self.memory.stations.get(&crate::voxel::block::FURNACE) else {
            self.job = Job::Idle;
            return false;
        };
        let stand = self.point(chunks, self.plan.center());
        if furnace.center(chunks.grid).distance(body.eye()) > 4.5 {
            self.go_home_point(body, chunks, stand, true, 0.8, t, dt);
            return self.dig(body, chunks, dt, t);
        }
        body.drive(Drive { look: Some(furnace.center(chunks.grid)), ..Default::default() });
        let mut gained = 0u32;
        let mut busy = false;
        body.with_station(chunks, furnace, crate::voxel::block::FURNACE, &mut |station, inv| {
            use crate::stations::{FUEL, INPUT, OUTPUT};
            let out = station.slots[OUTPUT].count;
            if out > 0 {
                station.take(OUTPUT, inv);
                gained += u32::from(out - station.slots[OUTPUT].count);
            }
            if station.slots[INPUT].count == 0 {
                if let Some(i) = inv.slots.iter().position(|s| s.count > 0 && crate::stations::smelt(s.id).is_some() && crate::tools::nutrition(s.id).is_none()) {
                    let mut stack = inv.slots[i];
                    station.put(INPUT, &mut stack);
                    inv.slots[i] = stack;
                }
            }
            let input = station.slots[INPUT].id;
            let need_k = crate::stations::process_temperature(input);
            if station.slots[FUEL].count < 2 && station.burn_left <= 0.0 {
                if let Some(i) = inv.slots.iter().position(|s| s.count > 0 && Want::Fuel(need_k).accepts(s.id)) {
                    let mut stack = inv.slots[i];
                    let mut one = crate::inventory::Stack { count: stack.count.min(4), ..stack };
                    let before = one.count;
                    station.put(FUEL, &mut one);
                    stack.count -= before - one.count;
                    if stack.count == 0 {
                        stack = crate::inventory::Stack::default();
                    }
                    inv.slots[i] = stack;
                }
            }
            busy = station.slots[INPUT].count > 0 && (station.burn_left > 0.0 || station.slots[FUEL].count > 0);
        });
        if gained > 0 {
            self.stats.smelted += gained;
            self.say(t, format!("fundiu {gained} na fornalha"));
        }
        if !busy || t > until {
            self.job = Job::Idle;
        }
        false
    }
}

/// Progression targets in order: better tools, then suit protection.
const TECH: [u16; 6] = [505, 510, 411, 520, 412, 413];

fn hold_slot<B: Body>(body: &mut B, slot: usize) -> bool {
    let inv = body.inventory_mut();
    if slot < 9 {
        inv.selected = slot;
        return true;
    }
    inv.move_stack(slot, 8);
    inv.selected = 8;
    inv.slots[8].count > 0
}

fn best_tool(inv: &crate::inventory::Inventory, kind: crate::tools::ToolKind) -> Option<crate::tools::Tool> {
    inv.slots
        .iter()
        .filter(|s| s.count > 0)
        .filter_map(|s| crate::tools::tool(s.id))
        .filter(|tool| tool.kind == kind)
        .max_by(|a, b| a.level.cmp(&b.level).then(a.speed.total_cmp(&b.speed)))
}

/// Selects the best tool of `kind`; false when the body owns none.
fn hold_best<B: Body>(body: &mut B, kind: crate::tools::ToolKind) -> bool {
    let slot = body
        .inventory()
        .slots
        .iter()
        .enumerate()
        .filter(|(_, s)| s.count > 0)
        .filter_map(|(i, s)| crate::tools::tool(s.id).filter(|t| t.kind == kind).map(|t| (i, t.level, t.speed)))
        .max_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2)))
        .map(|(i, _, _)| i);
    slot.is_some_and(|i| hold_slot(body, i))
}

/// Backpack slot to build a piece of `mat` from: for stone, the most
/// plentiful kind so walls stay one colour.
fn pick_material(inv: &crate::inventory::Inventory, mat: Mat) -> Option<usize> {
    if matches!(mat, Mat::Stone | Mat::Fill) {
        // Real stone for what shows; the rest for hidden fill. Most
        // plentiful kind first, so walls stay one colour.
        let rock = Want::Kind(crate::crafting::any_of(crate::crafting::Family::Rock, 1));
        let ranked = |prefer_rock: bool| {
            inv.slots
                .iter()
                .enumerate()
                .filter(|(_, s)| s.count > 0 && mat.accepts(s.id) && (!prefer_rock || rock.accepts(s.id)))
                .max_by_key(|(_, s)| s.count)
                .map(|(i, _)| i)
        };
        return if mat == Mat::Stone { ranked(true).or_else(|| ranked(false)) } else { ranked(false) };
    }
    for id in mat.options() {
        if let Some(i) = inv.slots.iter().position(|s| s.count > 0 && s.id == *id) {
            return Some(i);
        }
    }
    inv.slots.iter().position(|s| s.count > 0 && mat.accepts(s.id))
}
