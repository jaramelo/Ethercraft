//! Per-frame enemies, footsteps, animal calls and hurt audio.
//! Split out of game.rs; behaviour unchanged.
use super::*;

impl Game {
    /// Enemies, footsteps, animal calls and the hurt sound for this frame.
    pub(super) fn tick_life(&mut self, dt: f64, stream: &ChunkStreamer) {
        use crate::audio::{mix, Sfx};
        use crate::simulation::enemies::Surroundings;
        self.attack_cooldown = (self.attack_cooldown - dt).max(0.0);
        self.guard_timer = (self.guard_timer - dt).max(0.0);
        self.dodge_timer = (self.dodge_timer - dt).max(0.0);
        self.relic_cooldown = (self.relic_cooldown - dt).max(0.0);
        if self.dodge_timer <= 0.0 {
            self.dodge_velocity = DVec3::ZERO;
        }
        let radius = self.planet.radius_m;
        if self.mode == Mode::Foot {
            let clock = self.world_clock();
            let generator = &self.generator;
            let villages = &mut self.progress.villages;
            self.villagers.tick(
                dt,
                self.astronaut,
                self.environment.time_s,
                generator,
                radius,
                |site| crate::simulation::villagers::arrive(villages, site, clock),
                |d, r| stream.ground_below(d, r, generator, radius),
            );
            self.garrison_timer -= dt;
            if self.garrison_timer <= 0.0 {
                self.garrison_timer = 1.25;
                self.ambient_wonder = crate::universe::wonders::nearest_info(
                    &self.generator,
                    self.planet.radius_m,
                    self.astronaut,
                    1,
                )
                .filter(|(pos, _, _)| pos.distance(self.astronaut) <= 38.0)
                .map(|(_, kind, _)| kind);
                self.check_ruin_garrison(stream);
                self.check_landmarks();
            }
            let ctx = self.audio_context();
            let surroundings = Surroundings {
                player: self.astronaut,
                class: ctx.class,
                night: ctx.night,
                underground: ctx.underground,
                peaceful: self.inventory.creative && !self.creative_mobs,
                seed: self.planet.seed,
                living: self.environment.living,
            };
            let generator = &self.generator;
            let outcome = self.enemies.tick(dt, &surroundings, |d, r| {
                stream.ground_below(d, r, generator, radius)
            });
            for (clips, volume, at) in outcome.growls {
                if let Some(sound) = self.sound_at(clips, volume, at, 30.0) {
                    self.sounds.push(sound);
                }
            }
            if outcome.battery_drain > 0.0 && !self.inventory.creative {
                let block = self.guard_damage_factor();
                self.environment.battery = (self.environment.battery
                    - outcome.battery_drain * self.environment.suit.radiation * block)
                    .max(0.0);
            }
            if outcome.damage > 0.0 || outcome.thermal_damage > 0.0 {
                let parried = self.is_parrying();
                let block = self.guard_damage_factor();
                let armor = self.armor_factor();
                let raw =
                    outcome.damage * armor + outcome.thermal_damage * self.environment.suit.hot_use;
                self.health = (self.health - raw * block * self.progress.damage_factor() * self.difficulty.factor()).max(0.0);
                if std::env::var_os("AETHER_QA_DAMAGE").is_some() {
                    let closest = self
                        .enemies
                        .items
                        .iter()
                        .map(|e| (e.position.distance(self.astronaut), e.kind))
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    eprintln!(
                        "[QA-ENEMY-DMG] raw={raw:.2} health={:.1} enemies={} closest={closest:?} pos={:?}",
                        self.health,
                        self.enemies.items.len(),
                        self.astronaut.to_array()
                    );
                }
                if parried {
                    self.progress.flags |= crate::progression::FLAG_PARRY;
                    self.sounds.push(Sfx::Confirm);
                    if self.feedback_bursts.len() < 32 {
                        self.feedback_bursts.push((
                            self.eye_position() + self.forward_direction() * 0.9,
                            [0.45, 0.92, 1.0],
                        ));
                    }
                    if let Some(idx) = outcome.last_attacker {
                        if let Some(attacker) = self.enemies.items.get_mut(idx) {
                            let up = attacker.position.normalize();
                            let away = attacker.position - self.astronaut;
                            let shove = (away - up * away.dot(up)).normalize_or_zero();
                            attacker.cooldown = 1.65;
                            attacker.flash = 0.30;
                            attacker.knock = shove * 9.5;
                        }
                    }
                } else if self.guard_timer > 0.0 {
                    if self
                        .inventory
                        .selected_tool()
                        .is_some_and(|t| t.kind == crate::tools::ToolKind::Shield)
                        && self.inventory.wear_selected()
                    {
                        self.sounds.push(Sfx::ToolBreak);
                    }
                } else if self.grounded {
                    self.grounded = false;
                    self.vertical_speed = 3.0;
                }
            }
            if self.grounded && self.foot_velocity.length() > 0.5 {
                self.stride += self.foot_velocity.length() * dt;
                if self.stride > 2.1 {
                    self.stride = 0.0;
                    let up = self.astronaut.normalize();
                    let below = self.astronaut - up * 1.3;
                    let voxel = stream.voxel_at(below, &self.generator, radius);
                    let surface = if self.swimming { 270 } else { voxel.id };
                    self.sounds.push(Sfx::Step(mix::surface_of(surface)));
                }
            } else if self.swimming && self.foot_velocity.length() > 0.5 {
                self.stride += self.foot_velocity.length() * dt;
                if self.stride > 1.8 {
                    self.stride = 0.0;
                    self.sounds.push(Sfx::Step(mix::surface_of(270)));
                    if self.feedback_bursts.len() < 32 {
                        self.feedback_bursts
                            .push((self.astronaut, [0.38, 0.68, 0.82]));
                    }
                }
            }
            self.animal_call -= dt;
            if self.animal_call <= 0.0 {
                self.animal_call = 7.0 + (self.environment.time_s * 13.7).rem_euclid(10.0);
                let wild = self.biosphere.animals.iter();
                let tame = self.livestock.iter().map(|t| &t.animal);
                let mut near = wild
                    .chain(tame)
                    .filter(|a| a.position.distance(self.astronaut) < 45.0);
                if let Some(animal) = near.next() {
                    let clips = fauna_calls(&animal.spawn.species);
                    let at = animal.position;
                    if let Some(sound) = self.sound_at(clips, 0.55, at, 45.0) {
                        self.sounds.push(sound);
                    }
                }
            }
        }
        if self.health < self.last_health - 0.9 {
            self.sounds.push(Sfx::PlayerHurt);
            // Red flash and a short camera tilt, as in Minecraft.
            self.hurt_flash = 0.45;
        }
        self.hurt_flash = (self.hurt_flash - dt).max(0.0);
        self.last_health = self.health;
    }
}
