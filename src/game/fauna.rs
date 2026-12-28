//! Wild animals, livestock, villagers and perks.
//! Split out of game.rs; behaviour unchanged.
use super::*;

impl Game {
    pub(super) fn near_animals(&self) -> (Option<usize>, Option<usize>) {
        const REACH: f64 = 3.2;
        let tame = self.livestock.iter().position(|t| {
            t.planet == self.planet.seed && t.animal.position.distance(self.astronaut) < REACH
        });
        let wild = self.biosphere.animals.iter().position(|a| {
            a.active && !a.motion.dead() && a.position.distance(self.astronaut) < REACH
        });
        (tame, wild)
    }

    pub(super) fn holding_food(&self) -> bool {
        let stack = self.inventory.slots[self.inventory.selected];
        stack.count > 0 && crate::tools::nutrition(stack.id).is_some()
    }

    /// What this villager gives for `held` until the next restock: item,
    /// count and trades left in the village.
    fn offer(&self, idx: usize, held: u16) -> Option<(u16, u16, u32)> {
        use crate::simulation::villagers as v;
        let (clock, who) = (self.world_clock(), &self.villagers.items[idx]);
        if held == 0 || !v::is_trade_good(held) {
            return None;
        }
        let (gift, count) = v::trade_reward(who.clade, held, who.id ^ crate::core::seed::mix64(v::period(clock) as u64));
        let villages = &self.progress.villages;
        let (extra, left) = self.villagers.site().map_or((0, v::STOCK), |s| (v::bonus(villages, s, clock), v::stock(villages, s, clock)));
        Some((gift, count + crate::crafts::trade_bonus(who.clade, held) + extra, left))
    }

    /// Text for the hint beside a villager: the offer is known before paying.
    pub fn villager_prompt(&self) -> Option<String> {
        let idx = self.villagers.nearest(self.astronaut, 3.6)?;
        let stack = self.inventory.slots[self.inventory.selected];
        let held = if stack.count > 0 { stack.id } else { 0 };
        let name = |id| crate::items::definition(id).map_or_else(String::new, |d| d.name);
        Some(match self.offer(idx, held) {
            Some((_, _, 0)) => "Estoque da vila esgotado: volte mais tarde".into(),
            Some((gift, count, left)) => format!("F: trocar 1× {} por {count}× {} (restam {left})", name(held), name(gift)),
            None if held == 0 && self.crouched && self.raid_site().is_some() => "F: defender a vila de invasores".into(),
            None => "F: conversar com habitante do clado".into(),
        })
    }

    /// Text for the on-screen hint when an animal is within reach.
    pub fn animal_prompt(&self) -> Option<&'static str> {
        use crate::simulation::livestock::{accepts_food, product_of};
        let stack = self.inventory.slots[self.inventory.selected];
        let held = if stack.count > 0 { stack.id } else { 0 };
        match self.near_animals() {
            (Some(i), _) => {
                let t = &self.livestock[i];
                let ok_food = held != 0 && accepts_food(&t.animal.spawn.species, held);
                if ok_food && !t.fed && t.cooldown <= 0.0 && t.growth >= 0.95 {
                    Some("F: alimentar para reproduzir")
                } else if t.growth < 0.95 {
                    Some("Filhote em crescimento")
                } else if held == 0 && t.product_in <= 0.0 {
                    if let Some((_, prompt)) = product_of(&t.animal.spawn.species) {
                        Some(prompt)
                    } else {
                        Some("Companheiro guardião em patrulha")
                    }
                } else if held == 0 {
                    Some("F: fazer carinho")
                } else if t.animal.spawn.species.diet == crate::universe::species::Diet::Carnivore {
                    Some("Companheiro guardião em patrulha")
                } else {
                    None
                }
            }
            (_, Some(i)) => {
                let species = &self.biosphere.animals[i].spawn.species;
                if self.biosphere.animals[i].spawn.water.is_some() {
                    return None;
                }
                if held != 0 && accepts_food(species, held) {
                    if species.diet == crate::universe::species::Diet::Carnivore {
                        Some("F: domesticar guardião com carne")
                    } else {
                        Some("F: domesticar com alimento")
                    }
                } else if self.holding_food()
                    && species.diet == crate::universe::species::Diet::Carnivore
                {
                    Some("Carnívoro — domestique com carne")
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// F beside an animal: tame with diet-appropriate food, feed to breed, or
    /// collect its lineage-appropriate farm product.
    pub(super) fn interact_animal(&mut self) -> bool {
        use crate::simulation::livestock::{
            accepts_food, product_of, Tame, MAX_HERD,
        };
        let stack = self.inventory.slots[self.inventory.selected];
        let held = if stack.count > 0 { stack.id } else { 0 };
        match self.near_animals() {
            (Some(i), _) => {
                let ok_food =
                    held != 0 && accepts_food(&self.livestock[i].animal.spawn.species, held);
                if ok_food
                    && !self.livestock[i].fed
                    && self.livestock[i].cooldown <= 0.0
                    && self.livestock[i].growth >= 0.95
                {
                    self.inventory.consume_selected();
                    self.livestock[i].fed = true;
                    self.tell_pair(i);
                    return true;
                }
                if held == 0
                    && self.livestock[i].growth >= 0.95
                    && self.livestock[i].product_in <= 0.0
                {
                    if let Some((product, _)) = product_of(&self.livestock[i].animal.spawn.species)
                    {
                        if self.inventory.add_block(product) {
                            // A rich line gives more; what does not fit stays with it.
                            for _ in 1..self.livestock[i].line.genome.product_count() {
                                self.inventory.add_block(product);
                            }
                            self.livestock[i].product_in = self.livestock[i].product_wait();
                            self.progress.xp += 2;
                            return true;
                        }
                    }
                }
                if held == 0 && self.livestock[i].growth >= 0.95 {
                    return self.pet_animal(i);
                }
                false
            }
            // Sea animals cannot be herded onto land.
            (_, Some(i))
                if held != 0
                    && self.livestock.len() < MAX_HERD
                    && self.biosphere.animals[i].spawn.water.is_none()
                    && accepts_food(&self.biosphere.animals[i].spawn.species, held) =>
            {
                self.inventory.consume_selected();
                let mut animal = self.biosphere.animals.remove(i);
                animal.motion.remote = None;
                self.livestock.push(Tame::new(self.planet.seed, animal));
                self.progress.flags |= crate::progression::FLAG_TAME;
                self.progress.xp += 10;
                true
            }
            _ => false,
        }
    }

    pub(super) fn interact_villager(&mut self) -> bool {
        let Some(idx) = self.villagers.nearest(self.astronaut, 3.6) else {
            return false;
        };
        let clade = self.villagers.items[idx].clade;
        let vid = self.villagers.items[idx].id;
        let stack = self.inventory.slots[self.inventory.selected];
        let held = if stack.count > 0 { stack.id } else { 0 };
        if held == 0 && self.crouched && self.start_raid(self.villagers.items[idx].position) {
            return true;
        }
        let offer = self.offer(idx, held);
        if offer.is_some_and(|(_, _, left)| left == 0) {
            self.vesper.announce("village_empty", crate::vesper::Mood::Info, "A vila não tem mais o que trocar agora. O estoque volta em até 10 minutos.");
            return true;
        }
        if let Some((gift, count, _)) = offer.filter(|_| self.inventory.consume_selected()) {
            let clock = self.world_clock();
            if let Some(site) = self.villagers.site() {
                crate::simulation::villagers::record_trade(&mut self.progress.villages, site, clock);
            }
            for _ in 0..count {
                self.collect_block(gift, self.astronaut);
            }
            let gift_name =
                crate::items::definition(gift).map_or_else(|| "suprimento".into(), |d| d.name);
            self.progress.xp += 12;
            self.sounds.push(crate::audio::Sfx::Confirm);
            self.vesper.announce(
                "villager_trade",
                crate::vesper::Mood::Info,
                format!(
                    "Troca concluída com {}: recebido {}× {gift_name}!",
                    clade.name(),
                    count
                ),
            );
            return true;
        }
        let roll = vid ^ ((self.environment.time_s * 0.4) as u64);
        self.sounds.push(crate::audio::Sfx::Click);
        self.vesper.announce(
            "villager_talk",
            crate::vesper::Mood::Info,
            clade.dialogue(roll),
        );
        true
    }

    pub fn buy_perk(&mut self, perk: usize) {
        if self.progress.buy(perk) && perk == crate::progression::CARGO_PERK {
            self.inventory.capacity_kg += 4.0;
        }
    }
}
