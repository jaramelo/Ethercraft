//! Melee, guard/parry, firearms and armor.
//! Split out of game.rs; behaviour unchanged.
use super::*;

impl Game {
    /// Worn armor (the four body slots) soaks up part of every blow.
    pub(super) fn armor_factor(&self) -> f64 {
        let worn = self.inventory.suit[..4]
            .iter()
            .filter(|id| **id != 0)
            .count();
        (1.0 - 0.12 * worn as f64) * self.gear_cut(crate::compendium::K::Armor)
    }

    /// What the astronaut is experiencing, for the sound engine.
    pub fn audio_context(&self) -> crate::audio::mix::AudioCtx {
        use crate::universe::wonders::WonderKind as W;
        let core = to_core(self.astronaut);
        let radius = self.planet.radius_m;
        let foot = self.mode == Mode::Foot;
        let surface = self.generator.surface_radius(core, radius);
        let sacred = foot
            && matches!(
                self.ambient_wonder,
                Some(W::OrthodoxCathedral | W::CatholicCathedral | W::ProtestantCathedral)
            );
        let sanctuary = foot && matches!(self.ambient_wonder, Some(W::ColossalTree))
            || (foot && !self.villagers.items.is_empty());
        crate::audio::mix::AudioCtx {
            class: foot.then(|| self.generator.biome_at(core).class()),
            cold: self.environment.temperature_k < 265.0,
            night: self.environment.daylight < 0.15,
            underground: foot && self.astronaut.length() < surface - 6.0,
            underwater: self.eye_liquid.is_some(),
            near_sea: foot
                && self.generator.sea().is_some_and(|(_, level)| {
                    (self.astronaut.length() - radius - level).abs() < 25.0
                }),
            airless: self.environment.airless,
            weather: self.environment.weather,
            gust: self.air.wind.length().min(1.2) as f32,
            aboard: self.mode == Mode::Mothership,
            flying: self.mode == Mode::Ship,
            combat: foot && self.enemies.near(self.astronaut),
            sacred,
            sanctuary,
            living: self.environment.living,
            stalked: foot && self.enemies.stalking(self.astronaut),
        }
    }

    pub(super) fn strike(&mut self, index: usize, damage: f64, critical: bool, push_speed: f64) {
        use crate::simulation::enemies::{spec, Enemies, EnemyKind};
        let eye = self.astronaut;
        let g = self.gravity_ratio();
        let enemy = &mut self.enemies.items[index];
        enemy.health -= damage;
        enemy.flash = 0.18;
        // Spears from Mark III up break a wound-up attack; the Colossus shrugs.
        let held = self.inventory.slots[self.inventory.selected].id;
        if crate::tools::is_spear(held) && crate::tools::mark(held) >= 3 && enemy.kind != EnemyKind::Guardian {
            enemy.windup = 0.0;
            enemy.dash_left = 0.0;
            enemy.cooldown = enemy.cooldown.max(1.3);
        }
        // A blow reopens the chase even if the creature had lost interest.
        enemy.chase = 0.0;
        enemy.disengage = 0.0;
        let up = enemy.position.normalize();
        let away = enemy.position - eye;
        let shove = (away - up * away.dot(up)).normalize_or_zero();
        let resist = Enemies::knockback_scale(enemy.kind);
        // Heavier shove than before: the target visibly flies back.
        enemy.knock = shove * push_speed * 1.4 * resist * planet_rules::shove_factor(g);
        let kind = enemy.kind;
        let at = enemy.position;
        if let Some(track) = &enemy.remote {
            // Its keeper takes the wound, pays the loot and the experience.
            let mob = crate::net::proto::MobId::Enemy(enemy.uid);
            let stun = std::mem::take(&mut enemy.cooldown);
            self.party.deeds.push((track.owner, crate::net::proto::Deed::Hit { mob, damage, push: enemy.knock, stun }));
        }
        let dead = enemy.health <= 0.0 && enemy.remote.is_none();
        let sp = spec(kind);
        if self.feedback_bursts.len() < 32 {
            self.feedback_bursts.push((
                at + up * f64::from(sp.size) * 0.55,
                if critical {
                    [1.0, 0.76, 0.35]
                } else {
                    [0.90, 0.38, 0.30]
                },
            ));
        }
        self.sounds.push(crate::audio::Sfx::Hit);
        // Impact weight: a 45–70 ms freeze and a short camera kick.
        self.hitstop = if critical { 0.07 } else { 0.045 };
        self.camera_kick = (self.camera_kick + if critical { 1.0 } else { 0.6 }).min(1.0);
        if let Some(sound) = self.sound_at(sp.hurt, 0.7, at, 30.0) {
            self.sounds.push(sound);
        }
        if dead {
            let (xp, flags) = self.fell_enemy(index);
            self.progress.xp += xp;
            self.progress.flags |= flags;
        }
    }

    /// Removes a slain enemy and drops its loot; the experience and progress
    /// flags belong to whoever killed it.
    pub(crate) fn fell_enemy(&mut self, index: usize) -> (u32, u32) {
        use crate::simulation::enemies::{is_robot, spec, EnemyKind};
        let enemy = self.enemies.items.remove(index);
        self.hands.fell(enemy.clone(), self.astronaut);
        let (kind, sp) = (enemy.kind, spec(enemy.kind));
        let up = enemy.position.normalize();
        let at = enemy.position + up * 0.4;
        self.drops.spawn(sp.drop, 1 + u32::from(kind == EnemyKind::Guardian) * 2, at, up * 2.0);
        if matches!(kind, EnemyKind::EnforcerMech | EnemyKind::Guardian) {
            self.drops.spawn(404, 1, at, up * 2.2);
        }
        let more = self.kit.stats.get(crate::compendium::K::Loot) + if is_robot(kind) { self.kit.stats.get(crate::compendium::K::YieldScrap) } else { 0.0 };
        if planet_rules::chance(self.environment.time_s.to_bits() ^ enemy.uid, more) {
            self.drops.spawn(sp.drop, 1, at, up * 2.4);
        }
        let robot = if is_robot(kind) { crate::progression::FLAG_ROBOT } else { 0 };
        let boss = if kind == EnemyKind::Guardian { crate::progression::FLAG_BOSS } else { 0 };
        (sp.xp, robot | boss)
    }

    /// Left click: `wall_m` is how far the first block is along the view.
    /// Returns true when an enemy was struck, so the click does not also mine.
    pub fn try_melee(&mut self, wall_m: f64) -> bool {
        if self.attack_cooldown > 0.0 {
            return false;
        }
        let held = self.inventory.slots[self.inventory.selected];
        let weapon = if held.count > 0 { held.id } else { 0 };
        let reach = crate::tools::melee_reach(weapon).min(wall_m);
        let aim = self
            .enemies
            .swept(self.eye_position(), self.forward_direction(), reach);
        let id = weapon;
        let Some(index) = aim else {
            if !self.strike_life(reach, crate::tools::melee_damage(id)) {
                return false;
            }
            self.swing_trail = true;
            self.attack_cooldown = crate::tools::attack_delay(id);
            self.swing_arm();
            if self.inventory.selected_tool().is_some() && self.wear_tool(self.environment.time_s.to_bits()) {
                self.sounds.push(crate::audio::Sfx::ToolBreak);
            }
            return true;
        };
        self.swing_trail = true;
        self.guard_timer = 0.0;
        self.attack_cooldown = crate::tools::attack_delay(id);
        self.swing_arm();
        self.sounds.push(crate::audio::Sfx::Swing);
        let critical = !self.grounded && self.vertical_speed < -0.5;
        let damage = crate::tools::melee_damage(id) * self.bonus(crate::compendium::K::Damage) * if critical { planet_rules::drop_blow(self.gravity_ratio()) } else { 1.0 };
        let spear_push = if crate::tools::is_spear(id) {
            8.5
        } else if critical {
            8.0
        } else {
            5.8
        };
        match crate::compendium::melee(id) {
            Some((.., hit)) => self.hit_enemy(index, damage, hit),
            None => self.strike(index, damage, critical, spear_push),
        }
        let combat_tool = self.inventory.selected_tool().is_some_and(|t| {
            matches!(
                t.kind,
                crate::tools::ToolKind::Sword
                    | crate::tools::ToolKind::Axe
                    | crate::tools::ToolKind::Shield
            )
        });
        let roll = (self.environment.time_s * 1000.0) as u64 ^ u64::from(id);
        if combat_tool && !self.progress.saves_wear(roll) && self.wear_tool(roll) {
            self.sounds.push(crate::audio::Sfx::ToolBreak);
        }
        true
    }

    /// Right click with a shield, sword or spear: raises defensive guard (first
    /// 0.35 s is a parry window) and executes a quick lateral/back dodge step if
    /// strafing or retreating with enough stamina.
    pub fn try_guard(&mut self) -> bool {
        if self.mode != Mode::Foot {
            return false;
        }
        let Some(tool) = self.inventory.selected_tool() else {
            return false;
        };
        if !matches!(
            tool.kind,
            crate::tools::ToolKind::Shield | crate::tools::ToolKind::Sword
        ) {
            return false;
        }
        if self.guard_timer > 0.25 {
            return true;
        }
        let duration = if tool.kind == crate::tools::ToolKind::Shield {
            1.25
        } else {
            0.85
        };
        self.guard_window = duration;
        self.guard_timer = duration;
        let (forward, right, up) = self.directions();
        let horizontal = (forward - up * forward.dot(up)).normalize_or_zero();
        let strafe = (self.input.left as i32 - self.input.right as i32) as f64;
        let back = if self.input.backward && !self.input.forward {
            -1.0
        } else {
            0.0
        };
        let evade = (horizontal * back + right * strafe).normalize_or_zero();
        let held = self.inventory.slots[self.inventory.selected].id;
        let cost = if crate::tools::mark(held) == 6 { 5.0 } else { 10.0 };
        if self.grounded && !self.swimming && evade.length_squared() > 0.1 && self.stamina >= cost {
            self.stamina -= cost;
            self.dodge_velocity = evade * 6.2;
            self.dodge_timer = 0.22;
        }
        self.sounds.push(crate::audio::Sfx::Swing);
        true
    }

    pub fn is_parrying(&self) -> bool {
        self.guard_timer > 0.0 && (self.guard_window - self.guard_timer) <= crate::tools::parry_window(self.inventory.slots[self.inventory.selected].id)
    }

    pub(super) fn guard_damage_factor(&self) -> f64 {
        if self.guard_timer <= 0.0 {
            return 1.0;
        }
        if self.is_parrying() {
            return 0.10;
        }
        match self.inventory.selected_tool().map(|t| t.kind) {
            Some(crate::tools::ToolKind::Shield) => 0.25,
            _ => 0.50,
        }
    }

    pub fn attack_readiness(&self) -> f32 {
        let held = self.inventory.slots[self.inventory.selected];
        let id = if held.count > 0 { held.id } else { 0 };
        (1.0 - self.attack_cooldown / crate::tools::attack_delay(id)).clamp(0.0, 1.0) as f32
    }

    /// The trigger of the gun in the hand; false when there is none.
    pub fn try_fire(&mut self, wall_m: f64) -> bool {
        if self.hands.reload > 0.0 && crate::handling::gun(self.held_id()).is_some() {
            return true;
        }
        let had = self.shoot(wall_m);
        self.recoil();
        had
    }

    /// Each shot of the blaster burns one energy cell.
    fn shoot(&mut self, wall_m: f64) -> bool {
        use crate::tools::{BLASTER, BLASTER_DAMAGE, BLASTER_RANGE_M, ENERGY_CELL};
        let selected = self.inventory.slots[self.inventory.selected];
        if selected.count > 0 && selected.id == crate::arsenal::LAUNCHER {
            return self.fire_missile();
        }
        if selected.count > 0 && self.fire_gun(selected.id, wall_m) {
            return true;
        }
        if selected.id != BLASTER || selected.count == 0 {
            return false;
        }
        if self.attack_cooldown > 0.0 {
            return true;
        }
        let creative = self.inventory.creative;
        let ammo = self
            .inventory
            .slots
            .iter()
            .position(|s| s.id == ENERGY_CELL && s.count > 0);
        if ammo.is_none() && !creative {
            return true;
        }
        if let Some(i) = ammo.filter(|_| !creative) {
            self.inventory.slots[i].count -= 1;
            if self.inventory.slots[i].count == 0 {
                self.inventory.slots[i] = crate::inventory::Stack::default();
            }
        }
        self.attack_cooldown = 0.35;
        self.hands.went_off(BLASTER);
        self.sounds.push(crate::audio::Sfx::Fire);
        self.shot_rings = 0.5;
        let (eye, forward) = (self.eye_position(), self.forward_direction());
        let range = BLASTER_RANGE_M * if self.exo.gravity_factor() < 0.85 { 1.5 } else { 1.0 };
        let reach = range.min(wall_m);
        let enemy = self.enemies.aimed(eye, forward, reach);
        let flown = enemy.map(|i| self.enemies.items[i].position.distance(eye)).or_else(|| self.exo.aimed(eye, forward, reach).map(|(_, m)| m));
        let (slowed, magnet) = self.exo.shot(eye, forward, flown.unwrap_or(reach));
        let damage = BLASTER_DAMAGE * slowed;
        self.trace_shot(BLASTER, flown.unwrap_or(reach));
        if let Some(i) = magnet {
            self.wound_life(i, damage);
        } else if let Some(i) = enemy {
            self.strike(i, damage, false, 4.5);
        } else {
            self.strike_life(reach, damage);
        }
        if self.inventory.wear_selected() {
            self.sounds.push(crate::audio::Sfx::ToolBreak);
        }
        true
    }
}
