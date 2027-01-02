//! The expedition loop: a pinned project that says the next step, the ship's
//! production line, the modules of both ships and the field gear.
use super::*;
use crate::{
    agent::planner::Stock,
    compendium::K,
    crafting::Recipe,
    expedition_kit::{self as kit, Use},
    shipyard,
    recipe_chain::{chain, How, Node},
    ship_modules::{self as modules, MODULES},
};

/// What the player decided to build next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Project {
    /// An item, until this many are at hand.
    Item(u16, u32),
    Module(u8),
}

/// The pinned project worked out against what is in the pack and the depot.
#[derive(Default)]
pub struct Route {
    timer: f64,
    pub tree: Vec<Node>,
    pub step: String,
}

/// One direction to follow: what, why, and what it opens.
pub struct Path {
    pub when: &'static str,
    pub what: String,
    pub why: String,
}

const REFRESH_S: f64 = 1.0;

impl Game {
    // ---- stores -----------------------------------------------------------

    /// Units of an item in the backpack and in the depot.
    pub fn stored(&self, id: u16) -> u32 {
        let pack: u32 = self.inventory.slots.iter().filter(|s| s.id == id).map(|s| u32::from(s.count)).sum();
        pack + self.depot.items.get(&id).copied().unwrap_or(0)
    }

    pub fn can_pay(&self, cost: &[(u16, u16)]) -> bool {
        self.inventory.creative || cost.iter().all(|(id, n)| self.stored(*id) >= u32::from(*n))
    }

    /// Takes a cost from the depot first, then from the backpack.
    pub(super) fn pay_parts(&mut self, cost: &[(u16, u16)]) -> bool {
        if !self.can_pay(cost) {
            return false;
        }
        if self.inventory.creative {
            return true;
        }
        for (id, n) in cost {
            let have = self.depot.items.get(id).copied().unwrap_or(0);
            let from_depot = have.min(u32::from(*n));
            if from_depot == have {
                self.depot.items.remove(id);
            } else {
                self.depot.items.insert(*id, have - from_depot);
            }
            ship::take_materials(&mut self.inventory, &[(*id, n - from_depot as u16)]);
        }
        true
    }

    // ---- modules ----------------------------------------------------------

    pub fn ship_module(&self, module: u8) -> bool {
        self.ship_systems.refit & (1 << module) != 0
    }

    /// Why a module cannot be installed now; `None` when it can.
    pub fn module_refusal(&self, module: u8) -> Option<String> {
        let m = &MODULES[usize::from(module)];
        if self.mode != Mode::Mothership {
            return Some("Instale a bordo da Lázaro-09.".into());
        }
        if let Some(first) = m.needs.filter(|n| !self.ship_module(*n)) {
            return Some(format!("Antes: {}.", MODULES[usize::from(first)].name));
        }
        (!self.can_pay(m.cost)).then(|| "Faltam peças.".into())
    }

    pub fn install_module(&mut self, module: u8) -> bool {
        let m = &MODULES[usize::from(module)];
        if self.ship_module(module) || self.module_refusal(module).is_some() || !self.pay_parts(m.cost) {
            return false;
        }
        self.ship_systems.refit |= 1 << module;
        if self.progress.project == Some(Project::Module(module)) {
            self.pin(None);
        }
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.chronicle(format!("{} instalado: {:.0}% da nave recuperada.", m.name, self.restored() * 100.0));
        self.vesper.announce("module", crate::vesper::Mood::Info, format!("{} funcionando. {}", m.name, m.effect));
        true
    }

    /// Share of the ship back in service, 0..=1.
    pub fn restored(&self) -> f64 {
        let s = &self.ship_systems;
        let done = s.refit.count_ones() + u32::from(s.greenhouse) + u32::from(s.infirmary) + u32::from(s.dome.installed);
        f64::from(done) / (MODULES.len() + 3) as f64
    }

    /// On foot beside the SSTO on the ground.
    pub fn beside_ssto(&self) -> bool {
        self.mode == Mode::Foot && self.ssto_recall.is_none() && self.ship.distance(self.astronaut) < modules::SSTO_REACH_M
    }

    /// Suit battery spent to beam `kg` up from here.
    pub fn beam_cost(&self, kg: f64) -> f64 {
        if self.mode == Mode::Mothership || (self.ship_module(modules::HOLD) && self.beside_ssto()) {
            0.0
        } else {
            crate::depot::send_cost(kg) * if self.ship_module(modules::CARGO_CONTROL) { 0.5 } else { 1.0 } * (1.0 - self.kit.ship.get(K::Beam)).clamp(0.1, 1.0)
        }
    }

    /// The suit's own protection, plus gear in use and the SSTO's field.
    pub(super) fn field_protection(&self, suit: [u8; 5]) -> [u8; 5] {
        let field = if self.ship_module(modules::SHELTER) && self.beside_ssto() { 2 } else { 0 };
        std::array::from_fn(|i| {
            let (levels, left) = self.progress.guards[i];
            suit[i].saturating_add(field).saturating_add(if left > 0.0 { levels } else { 0 }).min(5)
        })
    }

    /// Lidar: the nearest ruin on the compass after a landing.
    pub(super) fn scan_landing(&mut self) {
        if !self.ship_module(modules::LIDAR) {
            return;
        }
        let Some((site, _, _)) = crate::universe::ruins::nearest_info(&self.generator, self.planet.radius_m, self.ship, 6) else { return };
        if !self.planet_waypoints().any(|(_, p)| p.distance(site) < 30.0) {
            self.mark_waypoint(site);
            self.chat.print(format!("Lidar: ruína a {:.0} m, marcada na bússola.", site.distance(self.ship)));
        }
    }

    // ---- production -------------------------------------------------------

    /// Can the hull make a recipe of this tier, printer included?
    pub fn hull_makes(&self, tier: u8) -> bool {
        let printer = crate::fabrication::printer_tier(self.progress.fab_core.clamp(1, 4));
        self.mothership.is_some()
            && (crate::fabrication::satisfies(printer, tier) || self.aboard_stations().iter().any(|s| crate::fabrication::satisfies(*s, tier)))
    }

    pub fn order_batches(&mut self, recipe: &Recipe, batches: u32) {
        let note = match self.ship_systems.line.order(recipe, batches) {
            Ok(()) => {
                self.sounds.push(crate::audio::Sfx::Confirm);
                let name = crate::items::definition(recipe.result).map_or(String::new(), |d| d.name);
                format!("Pedido à Lázaro-09: {}× {name}. O material sai do depósito.", u32::from(recipe.amount) * batches)
            }
            Err(why) => {
                self.sounds.push(crate::audio::Sfx::Cancel);
                why.to_string()
            }
        };
        self.chat.print(note);
    }

    pub fn cancel_order(&mut self, i: usize) {
        self.ship_systems.line.cancel(i, &mut self.depot);
    }

    pub(super) fn tick_workshop(&mut self, dt: f64) {
        let aboard = self.mode == Mode::Mothership;
        if !aboard && self.ship_module(modules::AUX_POWER) {
            self.ship_systems.energy = (self.ship_systems.energy + 0.5 * dt.max(0.0)).min(100.0);
        }
        if self.ship_module(modules::WATER_LOOP) {
            self.ship_systems.water = (self.ship_systems.water + 0.02 * dt.max(0.0)).min(100.0);
        }
        if self.ship_module(modules::UPKEEP) {
            self.ship_systems.alignment = self.ship_systems.alignment.max(0.5);
        }
        if self.beside_ssto() && self.ship_module(modules::AIRLOCK) {
            self.environment.oxygen = (self.environment.oxygen + 2.0 * dt.max(0.0)).min(100.0);
            self.environment.battery = (self.environment.battery + 2.0 * dt.max(0.0)).min(100.0);
        }
        if self.mode == Mode::Foot {
            for (levels, left) in &mut self.progress.guards {
                *left = (*left - dt.max(0.0)).max(0.0);
                if *left <= 0.0 {
                    *levels = 0;
                }
            }
        }
        if !self.ship_systems.line.orders.is_empty() {
            let arms = if self.ship_module(modules::WORKSHOP) { 2 } else { 1 } + self.kit.ship.get(K::Arms) as usize;
            // Moved out so the line can ask the hull about its benches.
            let mut line = std::mem::take(&mut self.ship_systems.line);
            let mut depot = std::mem::take(&mut self.depot);
            let mut energy = self.ship_systems.energy;
            let made = line.tick(dt * (1.0 + self.kit.ship.get(K::Line)), arms, &mut energy, &mut depot, |tier| self.hull_makes(tier));
            self.ship_systems.energy = energy;
            (self.ship_systems.line, self.depot) = (line, depot);
            for (id, _) in made {
                self.deliver(id);
            }
        }
        self.project_path.timer -= dt;
        if self.project_path.timer <= 0.0 {
            self.refresh_route();
        }
    }

    /// A batch came out: print heads go straight in, and the last one of an
    /// order is announced.
    fn deliver(&mut self, id: u16) {
        if let Some(mk) = crate::fabrication::head_upgrade(id) {
            if self.depot.items.get(&id).is_some() {
                self.depot.items.remove(&id);
                self.progress.fab_core = self.progress.fab_core.max(mk);
            }
        }
        if !self.ship_systems.line.orders.iter().any(|o| o.result == id) {
            let name = crate::items::definition(id).map_or(String::new(), |d| d.name);
            self.chat.print(format!("Lázaro-09: {name} pronto no depósito."));
            self.sounds.push(crate::audio::Sfx::Confirm);
        }
    }

    // ---- dismantling ------------------------------------------------------

    /// What dismantling the held item gives: units consumed and parts.
    /// Needs the ship or an open bench.
    pub fn salvage_held(&self) -> Option<(u16, Vec<(u16, u16)>)> {
        if self.inventory.creative || (self.mode != Mode::Mothership && self.crafting_tier() < crate::fabrication::station::ASSEMBLER) {
            return None;
        }
        let rate = (if self.ship_module(modules::UPKEEP) { 0.75 } else { 0.5 } + self.kit.stats.get(K::YieldScrap) * 0.5).min(0.9);
        shipyard::salvage(self.inventory.slots[self.inventory.selected], rate)
    }

    /// All or nothing: with no room for the parts the item stays whole.
    pub fn dismantle_held(&mut self) -> bool {
        let Some((units, parts)) = self.salvage_held() else { return false };
        let slot = self.inventory.selected;
        if self.inventory.slots[slot].count < units {
            return false;
        }
        let mut after = self.inventory.clone();
        after.slots[slot].count -= units;
        if after.slots[slot].count == 0 {
            after.slots[slot] = Default::default();
        }
        if !parts.iter().all(|(id, n)| (0..*n).all(|_| after.add_block(*id))) {
            self.chat.print("Sem espaço na mochila para as peças.".to_owned());
            return false;
        }
        self.inventory.slots = after.slots;
        self.sounds.push(crate::audio::Sfx::Confirm);
        true
    }

    // ---- field gear -------------------------------------------------------

    /// Right click with field gear; `None` when the held item is not gear.
    pub(super) fn use_gear(&mut self) -> Option<bool> {
        let stack = self.inventory.slots[self.inventory.selected];
        let gear = kit::get(stack.id).filter(|_| stack.count > 0)?;
        let refuse = |game: &mut Self, why: &str| {
            game.chat.print(why.to_owned());
            game.sounds.push(crate::audio::Sfx::Cancel);
            Some(true)
        };
        match gear.effect {
            Use::Part => return Some(false),
            Use::Guard(hazards, levels, seconds) => {
                if hazards.iter().all(|h| self.progress.guards[*h].0 > levels || (self.progress.guards[*h].0 == levels && self.progress.guards[*h].1 > seconds - 10.0)) {
                    return refuse(self, "Você já está com essa proteção ou uma melhor.");
                }
                for h in hazards {
                    let guard = &mut self.progress.guards[*h];
                    if guard.0 <= levels {
                        *guard = (levels, seconds);
                    }
                }
            }
            Use::Oxygen(n) if self.environment.oxygen < 99.5 => self.environment.oxygen = (self.environment.oxygen + n).min(100.0),
            Use::Battery(n) if self.environment.battery < 99.5 => self.environment.battery = (self.environment.battery + n).min(100.0),
            Use::Health(n) if self.health < 99.0 => self.health = (self.health + n).min(100.0),
            Use::Stamina(n) if self.stamina < 99.0 => self.stamina = (self.stamina + n).min(100.0),
            Use::Food(n) if self.hunger < 99.0 => {
                if !self.meal_air() {
                    return Some(true);
                }
                self.hunger = (self.hunger + n).min(100.0);
            }
            Use::Dose(n) if self.environment.dose_msv > 1.0 => self.environment.dose_msv = (self.environment.dose_msv - n).max(0.0),
            Use::Rush(now, later) => {
                self.stamina = 100.0;
                self.progress.effects[0] = self.progress.effects[0].max(now);
                self.progress.crash_queue = self.progress.crash_queue.max(later);
            }
            Use::Repair(share) => {
                let worn = self
                    .inventory
                    .slots
                    .iter_mut()
                    .filter(|s| s.count > 0 && s.wear > 0)
                    .filter_map(|s| crate::tools::tool(s.id).map(|t| (t.durability, s)))
                    .max_by_key(|(durability, s)| u32::from(s.wear) * 1000 / u32::from((*durability).max(1)));
                let Some((durability, slot)) = worn else { return refuse(self, "Nenhuma ferramenta gasta na mochila.") };
                slot.wear = slot.wear.saturating_sub((f64::from(durability) * share).ceil() as u16);
            }
            Use::CargoPod => {
                if self.mode != Mode::Foot || self.mothership.is_none() {
                    return refuse(self, "A cápsula sobe de um planeta até a nave-mãe em órbita.");
                }
                let sent = self.depot.store(&mut self.inventory, 9..crate::inventory::PACK_SLOTS);
                if sent == 0 {
                    return refuse(self, "Nada na mochila para mandar, ou depósito cheio.");
                }
                self.chat.print(format!("Cápsula lançada: {sent} unidades a caminho do depósito."));
            }
            Use::Probe => {
                let at = self.astronaut;
                let period = self.environment.day_period_s().max(1.0);
                let sky = self.environment.forecast(at.to_array(), 5, |t| self.air_at(at, t / period));
                if self.mode != Mode::Foot || sky.is_empty() {
                    return refuse(self, "A sonda não consegue medir o céu agora.");
                }
                let now = self.environment.time_s;
                let mut line = Vec::new();
                for (start, weather, extreme) in &sky {
                    let text = match extreme {
                        Some(e) => format!("{} ({})", weather.label(), e.label()),
                        None => weather.label().to_string(),
                    };
                    if line.last().map_or(true, |(_, last)| *last != text) {
                        line.push((((start - now) / 60.0).max(0.0).ceil(), text));
                    }
                }
                let said: Vec<String> = line.into_iter().map(|(min, text)| if min < 1.0 { format!("agora {text}") } else { format!("em {min:.0} min {text}") }).collect();
                self.chat.print(format!("Sonda: {}.", said.join(", ")));
            }
            _ => return refuse(self, "Não faria diferença agora."),
        }
        self.inventory.consume_selected();
        self.sounds.push(crate::audio::Sfx::Confirm);
        Some(true)
    }

    /// Hazards of a world the suit worn now does not cover, and the gear that
    /// helps; empty when it covers them all.
    pub fn briefing(&self, planet: &Planet) -> Vec<String> {
        let suit = self.inventory.suit_stats().protection;
        let hazards = crate::simulation::environment::planet_hazards(planet);
        (0..hazards.len())
            .filter(|i| hazards[*i] > suit[*i])
            .map(|i| {
                let gear = kit::get(kit::against(i)).expect("listed");
                let Use::Guard(_, levels, seconds) = gear.effect else { unreachable!("against() returns guards") };
                let missing = hazards[i] - suit[i];
                let help = if levels >= missing { format!("{} cobre por {:.0} min", gear.name, seconds / 60.0) } else { format!("{} só reduz; leve um traje melhor", gear.name) };
                format!("Seu traje não cobre {} (faltam {missing}): {help}.", crate::equipment::HAZARDS[i])
            })
            .collect()
    }

    // ---- route ------------------------------------------------------------

    pub fn pin(&mut self, project: Option<Project>) {
        self.progress.project = project;
        // Only one thing is pinned at a time.
        self.progress.goal = self.progress.goal.filter(|g| matches!(project, Some(Project::Item(id, _)) if id == g.id));
        self.refresh_route();
    }

    pub fn project_name(&self) -> Option<String> {
        Some(match self.progress.project? {
            Project::Item(id, _) => crate::items::definition(id)?.name,
            Project::Module(m) => MODULES.get(usize::from(m))?.name.into(),
        })
    }

    fn refresh_route(&mut self) {
        self.project_path.timer = REFRESH_S;
        let Some(project) = self.progress.project.filter(|_| !self.inventory.creative) else {
            self.project_path = Route { timer: REFRESH_S, ..Default::default() };
            return;
        };
        let mut stock = Stock::of(&self.inventory);
        for (id, n) in &self.depot.items {
            stock.add(*id, *n);
        }
        let planet = self.planet.seed;
        self.project_path.tree = match project {
            Project::Item(id, count) => vec![chain(id, count, &mut stock, planet)],
            Project::Module(m) => MODULES[usize::from(m)].cost.iter().map(|(id, n)| chain(*id, u32::from(*n), &mut stock, planet)).collect(),
        };
        self.project_path.step = match (self.project_path.tree.iter().find_map(Node::next), project) {
            (Some(next), _) => {
                let mut step = next.order();
                if let How::Craft(recipe) = next.how {
                    let printed = (10..=13).contains(&recipe.tier);
                    if self.mode != Mode::Mothership && self.hull_makes(recipe.tier) && printed {
                        step += " (ou peça à linha de produção)";
                    } else if !crate::crafting::has_ingredients(&self.inventory, recipe) {
                        step += " · o material está no depósito";
                    }
                }
                step
            }
            (None, Project::Module(_)) => "peças prontas: instale na aba Nave, a bordo".into(),
            (None, Project::Item(..)) => {
                let name = self.project_name().unwrap_or_default();
                self.chat.print(format!("Projeto concluído: {name}."));
                self.progress.project = None;
                self.project_path = Route { timer: REFRESH_S, ..Default::default() };
                return;
            }
        };
    }

    /// Three directions: now, next and far, each with its reason.
    pub fn paths(&self) -> [Path; 3] {
        let now = match self.project_name().filter(|_| !self.project_path.step.is_empty()) {
            Some(name) => Path { when: "AGORA", what: self.project_path.step.clone(), why: format!("Falta isso para o seu projeto: {name}.") },
            None => {
                let (title, action) = self.guidance();
                Path { when: "AGORA", what: title.into(), why: action.into() }
            }
        };
        let open = (0..MODULES.len() as u8).filter(|m| !self.ship_module(*m) && MODULES[usize::from(*m)].needs.map_or(true, |n| self.ship_module(n)));
        let next = open
            .max_by_key(|m| {
                let cost = MODULES[usize::from(*m)].cost;
                let ready = cost.iter().filter(|(id, n)| self.stored(*id) >= u32::from(*n)).count();
                // Most complete first; on a tie, the catalogue's order.
                (ready * 100 / cost.len(), std::cmp::Reverse(*m))
            })
            .map(|m| &MODULES[usize::from(m)]);
        let then = match next {
            Some(m) => Path { when: "DEPOIS", what: format!("Recuperar a nave: {}", m.name), why: m.effect.into() },
            None => Path { when: "DEPOIS", what: "As duas naves estão completas".into(), why: "Escolha um mundo mais hostil: a SSTO agora serve de abrigo e de carga.".into() },
        };
        let (title, _, directive) = crate::campaign::status(&self.progress, self.has_star_core());
        [now, then, Path { when: "LONGE", what: title.into(), why: directive.into() }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fabrication as fab, inventory::Stack, voxel::block};

    fn game() -> Game {
        let mut g = Game::new(Planet::generate(12, 0), 42);
        crate::rendering::window::dock_mothership(&mut g);
        g.inventory.slots.fill(Stack::default());
        g
    }

    fn give(g: &mut Game, cost: &[(u16, u16)]) {
        for (id, n) in cost {
            *g.depot.items.entry(*id).or_insert(0) += u32::from(*n);
        }
    }

    #[test]
    fn modules_come_in_order_cost_their_parts_and_finish_the_project() {
        let mut g = game();
        g.mode = Mode::Foot;
        give(&mut g, MODULES[0].cost);
        assert!(!g.install_module(modules::AUX_POWER), "only aboard");
        g.mode = Mode::Mothership;
        give(&mut g, MODULES[1].cost);
        assert!(!g.install_module(modules::CARGO_CONTROL), "power comes first");
        g.pin(Some(Project::Module(modules::AUX_POWER)));
        assert!(g.project_path.step.contains("instale"), "{}", g.project_path.step);
        let before = g.restored();
        assert!(g.install_module(modules::AUX_POWER) && !g.install_module(modules::AUX_POWER));
        assert!(g.restored() > before && g.progress.project.is_none());
        assert!(g.install_module(modules::CARGO_CONTROL));
        assert_eq!(g.depot.total(), 0, "everything was paid, once");
    }

    #[test]
    fn a_cost_is_split_between_depot_and_pack() {
        let mut g = game();
        g.depot.items.insert(fab::COPPER_COIL, 3);
        g.inventory.slots[0] = Stack { id: fab::COPPER_COIL, count: 5, wear: 0 };
        assert!(!g.pay_parts(&[(fab::COPPER_COIL, 9)]) && g.stored(fab::COPPER_COIL) == 8);
        assert!(g.pay_parts(&[(fab::COPPER_COIL, 4)]));
        assert_eq!((g.depot.items.get(&fab::COPPER_COIL), g.inventory.slots[0].count), (None, 4));
    }

    #[test]
    fn a_project_guides_to_the_end_and_then_leaves() {
        let mut g = game();
        g.mode = Mode::Foot;
        g.toggle_goal(block::PLANKS);
        assert!(g.short_objective().contains("Tronco"), "{}", g.short_objective());
        g.inventory.slots[0] = Stack { id: 130, count: 1, wear: 0 };
        g.refresh_route();
        assert!(g.project_path.step.contains("fabrique"), "{}", g.project_path.step);
        g.inventory.slots[1] = Stack { id: block::PLANKS, count: 1, wear: 0 };
        g.refresh_route();
        assert!(g.progress.project.is_none() && g.project_path.step.is_empty());
        assert_eq!(g.paths().map(|p| p.when), ["AGORA", "DEPOIS", "LONGE"]);
    }

    #[test]
    fn the_ship_prints_while_the_astronaut_is_on_the_planet() {
        let mut g = game();
        g.mode = Mode::Foot;
        let coil = crate::crafting::all_recipes().find(|r| r.result == fab::COPPER_COIL).unwrap();
        g.depot.items.insert(fab::el::CU, 2);
        g.order_batches(coil, 1);
        for _ in 0..60 {
            g.tick_workshop(0.25);
        }
        assert_eq!(g.depot.items.get(&fab::COPPER_COIL), Some(&2));
        // A print head made there is fitted at once.
        let head = crate::crafting::all_recipes().find(|r| r.result == fab::HEAD_MK2).unwrap();
        give(&mut g, &[(fab::el::FE, 4), (fab::el::CU, 2), (fab::el::SI, 2)]);
        g.order_batches(head, 1);
        for _ in 0..60 {
            g.tick_workshop(0.25);
        }
        assert_eq!((g.progress.fab_core, g.depot.items.get(&fab::HEAD_MK2)), (2, None));
    }

    #[test]
    fn gear_protects_for_a_while_and_is_not_wasted() {
        let mut g = game();
        g.mode = Mode::Foot;
        let heater = kit::against(crate::equipment::COLD);
        g.inventory.slots[0] = Stack { id: heater, count: 3, wear: 0 };
        g.inventory.selected = 0;
        assert_eq!(g.use_gear(), Some(true));
        assert_eq!(g.field_protection([0; 5]), [0, 1, 0, 0, 0]);
        assert_eq!(g.field_protection([5; 5]), [5; 5]);
        g.use_gear();
        assert_eq!(g.inventory.slots[0].count, 2, "a second one changes nothing yet");
        g.tick_workshop(301.0);
        assert_eq!(g.field_protection([0; 5]), [0; 5]);
        let kept: crate::progression::Progress = ron::from_str(&ron::to_string(&g.progress).unwrap()).unwrap();
        assert_eq!(kept.guards, g.progress.guards);
        // A full suit refuses the tank; a worn pick takes the paste.
        g.environment.oxygen = 100.0;
        g.inventory.slots[0] = Stack { id: kit::FIRST + 13, count: 1, wear: 0 };
        g.use_gear();
        assert_eq!(g.inventory.slots[0].count, 1);
        g.inventory.slots[1] = Stack { id: 500, count: 1, wear: 100 };
        g.inventory.slots[0] = Stack { id: kit::FIRST + 14, count: 1, wear: 0 };
        g.use_gear();
        assert!(g.inventory.slots[1].wear < 100 && g.inventory.slots[0].count == 0);
    }

    #[test]
    fn the_cargo_pod_and_the_ssto_hold_spare_the_battery() {
        let mut g = game();
        g.mode = Mode::Foot;
        g.ship = g.astronaut + g.astronaut.normalize() * 5.0;
        let far = g.beam_cost(20.0);
        g.ship_systems.refit = 1 << modules::CARGO_CONTROL;
        assert!((g.beam_cost(20.0) - far * 0.5).abs() < 1e-9);
        g.ship_systems.refit |= 1 << modules::HOLD;
        assert_eq!(g.beam_cost(20.0), 0.0);
        g.ship *= 2.0;
        assert!(g.beam_cost(20.0) > 0.0);
        g.inventory.slots[0] = Stack { id: kit::CARGO_POD, count: 1, wear: 0 };
        g.inventory.slots[9] = Stack { id: 1, count: 7, wear: 0 };
        g.inventory.selected = 0;
        g.environment.battery = 3.0;
        g.use_gear();
        assert_eq!((g.depot.items.get(&1), g.environment.battery, g.inventory.slots[0].count), (Some(&7), 3.0, 0));
    }

    #[test]
    fn the_briefing_lists_only_what_the_suit_misses() {
        let g = game();
        let suit = g.inventory.suit_stats().protection;
        for system in 0..40 {
            let planet = Planet::generate(system, 1);
            let hazards = crate::simulation::environment::planet_hazards(&planet);
            assert_eq!(g.briefing(&planet).len(), (0..5).filter(|i| hazards[*i] > suit[*i]).count());
        }
    }

    #[test]
    fn dismantling_needs_a_bench_and_room() {
        let mut g = game();
        g.inventory.slots[0] = Stack { id: fab::BENCH_MODULE, count: 1, wear: 0 };
        g.inventory.selected = 0;
        g.mode = Mode::Foot;
        assert!(!g.dismantle_held(), "not in the field");
        g.mode = Mode::Mothership;
        assert!(g.dismantle_held());
        assert!(g.inventory.slots.iter().all(|s| s.id != fab::BENCH_MODULE) && g.stored(fab::el::AL) == 1);
    }

    #[test]
    fn rescue_keeps_the_hotbar_only_with_the_module() {
        for (refit, kept) in [(0, 0), (1 << modules::RESCUE, 1)] {
            let mut g = game();
            g.mode = Mode::Foot;
            g.ship_systems.refit = refit;
            g.inventory.slots[0] = Stack { id: 500, count: 1, wear: 3 };
            g.inventory.slots[12] = Stack { id: 1, count: 9, wear: 0 };
            g.respawn();
            assert_eq!((g.inventory.slots[0].count, g.inventory.slots[12].count), (kept, 0));
        }
    }
}
