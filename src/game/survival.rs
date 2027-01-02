//! Eating, breathing, stations and hunger.
//! Split out of game.rs; behaviour unchanged.
use super::*;

impl Game {
    /// Eats the held food if there is room for it.
    pub fn try_eat(&mut self) -> bool {
        if self.try_breathe() {
            return true;
        }
        let stack = self.inventory.slots[self.inventory.selected];
        if stack.count > 0 && stack.id == crate::tools::ORE_DETECTOR {
            return self.use_ore_detector();
        }
        if stack.count > 0 && stack.id == crate::comfort::CORE_DRILL {
            return self.use_core_drill();
        }
        if stack.count > 0 && stack.id == crate::comfort::BIO_COMPASS {
            return self.turn_compass();
        }
        if stack.count > 0 && stack.id == crate::comfort::CUTTING_CASE {
            return self.use_cutting_case();
        }
        if stack.count > 0 && stack.id == crate::comfort::PORTABLE_LAB {
            return self.use_portable_lab();
        }
        if stack.count > 0 && matches!(stack.id, crate::comfort::FLASK | crate::comfort::FLASK_NITROGEN) {
            return self.use_flask();
        }
        if let Some(done) = self.use_arsenal() {
            return done;
        }
        if let Some(done) = self.use_compendium() {
            return done;
        }
        if let Some(done) = self.use_gear() {
            return done;
        }
        if let Some(done) = self.use_biofungicide() {
            return done;
        }
        if stack.count > 0 && stack.id == crate::comfort::FORK {
            return self.use_fork();
        }
        if stack.count > 0 && crate::codices::is_book(stack.id) {
            self.open_book = Some((stack.id, 0));
            self.sounds.push(crate::audio::Sfx::Click);
            return true;
        }
        if stack.count > 0 && crate::crafts::is_craft(stack.id) && crate::crafts::use_item(self, stack.id) {
            return true;
        }
        if stack.count > 0 && (crate::tools::DRONE_FIRST..=crate::tools::DRONE_LAST).contains(&stack.id) {
            return self.install_drone(stack.id);
        }
        if stack.count > 0 && scouting::Module::of(stack.id).is_some() {
            return self.fit_module(stack.id);
        }
        if stack.count > 0 && stack.id == crate::tools::VESPER_BODY {
            self.progress.vesper_humanoid = !self.progress.vesper_humanoid;
            self.sounds.push(crate::audio::Sfx::Confirm);
            let line = if self.progress.vesper_humanoid {
                "Ah... é estranho ficar em pé. Mas dá pra andar. Ainda sou eu, só que no chão, do seu lado."
            } else {
                "Voltei a voar. Confesso que senti falta. Se quiser, eu volto a andar depois."
            };
            self.vesper.announce("vesper_form", crate::vesper::Mood::Info, line);
            return true;
        }
        if stack.count > 0 && stack.id == crate::codices::RELIC_GOPHER_TABLET {
            if self.relic_cooldown > 0.0 {
                self.vesper.announce(
                    "gopher_wait",
                    crate::vesper::Mood::Info,
                    format!(
                        "Tábua de Gofer em ressonância térmica ({:.0} s restantes).",
                        self.relic_cooldown
                    ),
                );
                return true;
            }
            self.relic_cooldown = 45.0;
            self.health = (self.health + 25.0).min(100.0);
            self.stamina = (self.stamina + 50.0).min(100.0);
            self.progress.effects[1] = self.progress.effects[1].max(180.0);
            self.progress.effects[2] = self.progress.effects[2].max(180.0);
            self.sounds.push(crate::audio::Sfx::Confirm);
            self.vesper.announce(
                "gopher_used",
                crate::vesper::Mood::Info,
                "Tábua Betuminosa de Gofer ativada: sinais vitais restaurados e proteção contra toxinas ativa.",
            );
            return true;
        }
        if stack.count > 0 && stack.id == crate::codices::RELIC_ENOCH_ASTROLABE {
            let focus = self.position();
            if let Some((site, kind, _)) = crate::universe::wonders::nearest_info(
                &self.generator,
                self.planet.radius_m,
                focus,
                6,
            ) {
                self.landing_site = Some(self.landing_marker(site));
                let dist = (site.normalize() * focus.length()).distance(focus);
                self.sounds.push(crate::audio::Sfx::Confirm);
                self.vesper.announce(
                    "astrolabe_used",
                    crate::vesper::Mood::Info,
                    format!(
                        "Astrolábio de Enoque alinhado aos portais solares: {} a {:.0} m!",
                        kind.label(),
                        dist
                    ),
                );
            } else {
                self.vesper.announce(
                    "astrolabe_none",
                    crate::vesper::Mood::Warn,
                    "Astrolábio de Enoque: nenhuma maravilha ou vila detectada neste quadrante.",
                );
            }
            return true;
        }
        if stack.count > 0
            && stack.id == crate::codices::RELIC_MANNA_AMPHORA
            && (self.hunger < 99.0 || self.health < 99.0)
            && self.inventory.consume_selected()
        {
            self.hunger = 100.0;
            self.health = (self.health + 60.0).min(100.0);
            self.stamina = 100.0;
            self.progress.effects[2] = self.progress.effects[2].max(240.0);
            self.sounds.push(crate::audio::Sfx::Eat);
            return true;
        }
        if stack.count > 0 && stack.id == crate::comfort::RECALL_FLARE {
            return self.start_recall();
        }
        if stack.count > 0 && stack.id == crate::comfort::SLEEPING_BAG {
            return self.use_sleeping_bag();
        }
        if stack.count > 0
            && stack.id == crate::tools::MEDKIT
            && self.health < 99.0
            && self.inventory.consume_selected()
        {
            self.health = (self.health + 35.0).min(100.0);
            self.hurt_flash = 0.0;
            if self.feedback_bursts.len() < 32 {
                self.feedback_bursts.push((
                    self.eye_position() + self.forward_direction() * 0.7,
                    [0.95, 0.42, 0.46],
                ));
            }
            self.sounds.push(crate::audio::Sfx::Confirm);
            return true;
        }
        if stack.count > 0
            && stack.id == crate::tools::RTG_CELL
            && self.environment.battery < 99.5
            && self.inventory.consume_selected()
        {
            self.environment.battery = (self.environment.battery + 50.0).min(100.0);
            self.sounds.push(crate::audio::Sfx::Confirm);
            return true;
        }
        if stack.count > 0
            && (crate::progression::FIRST_POTION..crate::progression::FIRST_POTION + 3)
                .contains(&stack.id)
        {
            let effect = usize::from(stack.id - crate::progression::FIRST_POTION);
            self.inventory.consume_selected();
            self.progress.effects[effect] = crate::progression::EFFECT_SECONDS;
            return true;
        }
        let Some(food) = crate::tools::nutrition(stack.id).filter(|_| stack.count > 0) else {
            return false;
        };
        let dish = crate::cuisine::dish(stack.id);
        // A wounded astronaut may eat a cooked dish even when full.
        let wounded = dish.is_some() && self.health < 99.0;
        if (self.hunger >= 99.0 && !wounded) || !self.meal_air() || !self.inventory.consume_selected() {
            return false;
        }
        self.hunger = (self.hunger + food).min(100.0);
        if self.feedback_bursts.len() < 32 {
            self.feedback_bursts.push((
                self.eye_position() + self.forward_direction() * 0.7,
                if dish.is_some() {
                    [0.83, 0.64, 0.34]
                } else {
                    [0.56, 0.67, 0.32]
                },
            ));
        }
        if let Some(dish) = dish {
            self.health = (self.health + dish.healing).min(100.0);
            if let Some((effect, seconds)) = dish.effect {
                let left = &mut self.progress.effects[effect];
                *left = left.max(seconds);
            }
        }
        self.sounds.push(crate::audio::Sfx::Eat);
        true
    }

    /// Oxygen loop. Holding an O₂ canister refills the suit. Holding water
    /// with an electrolysis cell in the backpack splits it with suit power:
    /// the oxygen goes into the suit, or into a canister when the suit is
    /// full. Nothing is consumed when it cannot help.
    pub fn try_breathe(&mut self) -> bool {
        use crate::tools::{
            ELECTROLYSIS_BATTERY, ELECTROLYSIS_OXYGEN, ELECTROLYZER, O2_CANISTER, WATER,
        };
        let stack = self.inventory.slots[self.inventory.selected];
        if stack.count == 0 {
            return false;
        }
        // Water that was analysed gets the right dose of salts.
        let cost = ELECTROLYSIS_BATTERY * if self.lab_water() { 0.5 } else { 1.0 };
        let env = &mut self.environment;
        let room = env.oxygen < 100.0 - 0.5;
        match stack.id {
            O2_CANISTER if room => {
                self.inventory.consume_selected();
                env.oxygen = (env.oxygen + ELECTROLYSIS_OXYGEN).min(100.0);
            }
            WATER => {
                let cell = self
                    .inventory
                    .slots
                    .iter()
                    .any(|s| s.id == ELECTROLYZER && s.count > 0);
                if !cell || env.battery < cost {
                    return false;
                }
                if room {
                    self.inventory.consume_selected();
                    env.oxygen = (env.oxygen + ELECTROLYSIS_OXYGEN).min(100.0);
                } else {
                    // Suit full: bottle it for later instead.
                    if !self.inventory.add_block(O2_CANISTER) {
                        return false;
                    }
                    self.inventory.consume_selected();
                }
                self.environment.battery -= cost;
                self.progress.flags |= crate::progression::FLAG_OXYGEN;
            }
            _ => return false,
        }
        self.sounds.push(crate::audio::Sfx::Confirm);
        true
    }

    /// Key of the station at a cell on the current planet.
    pub fn station_key(
        &self,
        cell: crate::voxel::interaction::Cell,
    ) -> crate::stations::StationKey {
        (self.planet.seed, cell.chunk, cell.xyz)
    }

    /// A destroyed chest or furnace spills what it held.
    pub fn break_station(&mut self, cell: crate::voxel::interaction::Cell, center: DVec3) {
        let key = self.station_key(cell);
        if let Some(station) = self.stations.map.remove(&key) {
            let up = center.normalize_or_zero();
            for slot in station.slots.iter().filter(|s| s.count > 0) {
                self.drops
                    .spawn_worn(slot.id, u32::from(slot.count), slot.wear, center, up * 2.0);
            }
        }
        if self.open_station == Some(key) {
            self.open_station = None;
        }
    }

    pub(super) fn tick_hunger(&mut self, dt: f64) {
        if self.inventory.creative {
            return;
        }
        let appetite = self.progress.hunger_factor() * self.difficulty.factor() * self.gear_cut(crate::compendium::K::Hunger);
        crate::simulation::nutrition::tick(
            &mut self.hunger,
            &mut self.health,
            dt,
            self.foot_velocity.length_squared() > 0.25,
            self.input.sprint,
            self.mode == Mode::Mothership,
            appetite,
            self.hurt_flash > 0.0,
        );
    }
}
