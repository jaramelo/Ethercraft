//! Crosshair actions that are not block mining, and item drops.
//! Split out of game.rs; behaviour unchanged.
use super::*;

impl Game {
    /// Left click on what is under the crosshair and in front of `wall_m`: an
    /// item on the ground, a plant or object, or a wild animal (three blows).
    /// Returns true when the click was used, so it does not also mine.
    pub fn try_break_non_block(&mut self, wall_m: f64) -> bool {
        use crate::audio::{mix, Sfx};
        enum Aim {
            Drop(usize),
            Prop(usize),
            Animal(usize),
        }
        let eye = self.eye_position();
        let forward = self.forward_direction();
        let held = self.inventory.slots[self.inventory.selected];
        let weapon = if held.count > 0 { held.id } else { 0 };
        let reach = crate::tools::melee_reach(weapon).min(wall_m);
        let hit = |center: DVec3, radius: f64| ray_hit(eye, forward, center, radius, reach);
        let drops = self.drops.items.iter().enumerate().filter_map(|(i, d)| {
            (d.age > 0.5)
                .then(|| hit(d.position, 0.45))
                .flatten()
                .map(|t| (t, Aim::Drop(i)))
        });
        let props = self.nearby_props.iter().enumerate().filter_map(|(i, p)| {
            let size = f64::from(p.scale).clamp(0.5, 3.0);
            let center = p.position + p.position.normalize() * size * 0.6;
            hit(center, 0.25 + size * 0.35)
                .filter(|_| !self.spent(p.id))
                .map(|t| (t, Aim::Prop(i)))
        });
        let animals = self
            .biosphere
            .animals
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                (a.active && !a.motion.dead())
                    .then(|| super::deep::touch(a, eye, forward, reach))
                    .flatten()
                    .map(|t| (t, Aim::Animal(i)))
            });
        let target = drops
            .chain(props)
            .chain(animals)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, aim)| aim);
        match target {
            None => false,
            Some(Aim::Drop(index)) => {
                if self.drops.shared {
                    self.drops.grab(index);
                    return true;
                }
                if self.drops.take(index, &mut self.inventory) {
                    self.progress.xp += 2;
                    self.sounds.push(Sfx::Pickup);
                }
                true
            }
            Some(Aim::Prop(index)) => {
                let prop = self.nearby_props[index];
                if self.inventory.add_block(prop.yields) {
                    for _ in 1..self.bloom_yield(&prop) {
                        self.inventory.add_block(prop.yields);
                    }
                    self.touch_plant(&prop);
                    self.storm_harvest(&prop);
                    self.feral_harvest(&prop);
                    self.plant_finds(&prop);
                    self.take_prop(&prop);
                    self.progress.xp += 1;
                    self.sounds.push(Sfx::Dug(mix::surface_of(prop.yields)));
                }
                true
            }
            Some(Aim::Animal(index)) => {
                if self.attack_cooldown > 0.0 {
                    return true;
                }
                self.attack_cooldown = 0.45;
                if self.animal_spared(index) {
                    self.hunt_refused(self.biosphere.animals[index].position);
                    return true;
                }
                // Weapon damage, a 50% critical while falling (Minecraft's
                // jump-crit), knockback away from the astronaut and a red
                // flash. Health is stored in tenths in `animal_hits`.
                let held = self.inventory.slots[self.inventory.selected];
                let weapon = if held.count > 0 { held.id } else { 0 };
                self.attack_cooldown = crate::tools::attack_delay(weapon);
                self.swing_arm();
                let critical = !self.grounded && self.vertical_speed < -0.5;
                if self.feedback_bursts.len() < 32 {
                    self.feedback_bursts.push((
                        self.biosphere.animals[index].position
                            + self.biosphere.animals[index].position.normalize() * 0.6,
                        if critical {
                            [1.0, 0.76, 0.35]
                        } else {
                            [0.85, 0.48, 0.35]
                        },
                    ));
                }
                let mut damage =
                    crate::tools::melee_damage(weapon) * if critical { 1.5 } else { 1.0 };
                let shelled_tucked = matches!(
                    self.biosphere.animals[index].spawn.species.taxon.order,
                    "Testudines" | "Lithotestudines"
                ) && self.biosphere.animals[index].motion.resting > 0.5;
                if shelled_tucked {
                    damage *= 0.5;
                }
                let animal = &self.biosphere.animals[index];
                if super::deep::is_giant(animal) {
                    use crate::simulation::leviathan::Spot;
                    let spot = super::deep::spot(animal, eye, forward, reach);
                    let share = spot.share(animal.spawn.species.id);
                    damage *= share;
                    if share > 1.0 {
                        self.feedback_bursts.push((self.astronaut + self.forward_direction() * 1.5, [1.0, 0.9, 0.3]));
                        self.say_calmly("giant_weak", crate::vesper::Mood::Info, "Ponto fraco: o golpe vale o dobro.".into());
                    } else if spot == Spot::Head {
                        self.say_calmly("giant_head", crate::vesper::Mood::Info, "A cabeça é dura: metade do golpe. Ataque por outro lado.".into());
                    }
                }
                if crate::tools::tool(weapon).is_some_and(|t| {
                    matches!(
                        t.kind,
                        crate::tools::ToolKind::Sword | crate::tools::ToolKind::Axe
                    )
                }) {
                    self.inventory.wear_selected();
                }
                let astronaut = self.astronaut;
                let animal = &mut self.biosphere.animals[index];
                let up = animal.position.normalize();
                let push = animal.position - astronaut;
                let knock = (push - up * push.dot(up)).normalize_or_zero() * if critical { 7.0 } else { 5.0 };
                self.sounds.push(Sfx::Swing);
                if let Some((.., hit)) = crate::compendium::melee(weapon) {
                    self.hit_animal(index, damage * self.bonus(crate::compendium::K::Damage), hit, astronaut);
                    return true;
                }
                if let Some(track) = animal.motion.remote {
                    animal.motion.hurt = 0.4;
                    let mob = crate::net::proto::MobId::Animal(animal.spawn.id);
                    self.party.deeds.push((track.owner, crate::net::proto::Deed::Hit { mob, damage, push: knock, stun: 0.0 }));
                } else {
                    self.progress.xp += self.wound_animal(index, damage, knock);
                }
                true
            }
        }
    }

    /// One blow on an animal kept here; returns the experience if it died.
    pub(crate) fn wound_animal(&mut self, index: usize, damage: f64, knock: DVec3) -> u32 {
        let animal = &mut self.biosphere.animals[index];
        let id = animal.spawn.id;
        let up = animal.position.normalize();
        let push = knock.normalize_or_zero();
        animal.motion.alert = 8.0;
        animal.motion.hurt = 0.4;
        animal.motion.knock = knock;
        if animal.motion.fall == 0.0 {
            animal.motion.fall = 4.0;
        }
        let max = crate::simulation::biosphere::max_health(&animal.spawn.species);
        let size = animal.spawn.species.size_m;
        let clips = fauna_calls(&animal.spawn.species);
        let at = self.biosphere.animals[index].position;
        if let Some(sound) = self.sound_at(clips, 0.8, at, 30.0) {
            self.sounds.push(sound);
        }
        let taken = self.animal_hits.entry(id).or_insert(0);
        *taken += (damage * 10.0) as u32;
        let share = f64::from(*taken) / 10.0 / max;
        if share >= 1.0 {
            self.animal_hits.remove(&id);
            self.record_kill(index);
            let animal = &mut self.biosphere.animals[index];
            // Topple over; the biosphere removes it after the fall.
            animal.motion.dying = 1e-3;
            animal.motion.knock = DVec3::ZERO;
            let at = animal.position + up * 0.4;
            // Bigger animals yield more meat (1..=4) plus lineage drops.
            let meat = (size * 2.0).ceil().clamp(1.0, 4.0) as u32;
            self.drops
                .spawn(crate::tools::MEAT, meat, at, up * 2.0 + push);
            if size >= 0.75 {
                let extra = match (
                    animal.spawn.species.taxon.phylum,
                    animal.spawn.species.taxon.class,
                ) {
                    ("Arthropoda", _) => Some(401),
                    (_, "Reptilia") => Some(403),
                    (_, "Mammalia") => Some(400),
                    _ => None,
                };
                if let Some(mat) = extra {
                    self.drops.spawn(mat, 1, at, up * 2.2 - push * 0.5);
                }
            }
            for found in self.animal_finds(index, 0) {
                self.drops.spawn(found, 1, at, up * 2.4 - push * 0.3);
            }
            3 + meat
        } else {
            0
        }
    }

    /// Q throws one item forward, Ctrl+Q the whole stack.
    pub fn drop_selected(&mut self, whole_stack: bool) {
        let index = self.inventory.selected;
        let stack = self.inventory.slots[index];
        if self.inventory.creative || stack.count == 0 {
            return;
        }
        let count = if whole_stack { stack.count } else { 1 };
        self.inventory.slots[index].count -= count;
        if self.inventory.slots[index].count == 0 {
            self.inventory.slots[index] = crate::inventory::Stack::default();
        }
        let forward = self.forward_direction();
        let at = self.eye_position() + forward * 0.6;
        let up = self.astronaut.normalize_or_zero();
        self.drops.spawn_thrown(
            stack.id,
            u32::from(count),
            stack.wear,
            at,
            forward * 5.0 + up,
        );
    }
}
