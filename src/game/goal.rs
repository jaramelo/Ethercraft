//! A recipe pinned as the goal: the HUD then says the next thing to do for
//! it, whatever machine or rock that means, until the item is made.
use super::Game;
use crate::{
    inventory::Inventory,
    production::{self, Step, Via},
};

/// The item asked for, and how many there were when it was pinned.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Goal {
    pub id: u16,
    pub had: u32,
}

fn held(inventory: &Inventory, id: u16) -> u32 {
    inventory.slots.iter().filter(|s| s.id == id).map(|s| u32::from(s.count)).sum()
}

/// Cheap mark of what the backpack holds.
pub fn contents(inventory: &Inventory) -> u64 {
    inventory.slots.iter().fold(0, |h, s| crate::core::seed::mix64(h ^ (u64::from(s.id) << 32 | u64::from(s.count))))
}

fn name(id: u16) -> String {
    crate::items::definition(id).map_or_else(|| format!("#{id}"), |d| d.name)
}

/// The first line that can be acted on now: missing, with nothing missing
/// under it.
pub fn next_step(steps: &[Step]) -> Option<&Step> {
    let missing = |s: &Step| s.have < s.want;
    steps.iter().enumerate().find(|(i, s)| {
        missing(s) && !steps[i + 1..].iter().take_while(|c| c.depth > s.depth).any(missing)
    }).map(|(_, s)| s)
}

/// One line telling the player what to do for that step.
pub fn advice(step: &Step) -> String {
    let left = step.want - step.have;
    match &step.via {
        Via::Craft(_, true) => format!("Faça {left}× {} aqui mesmo", step.label),
        Via::Craft(station, false) => format!("Faça {left}× {} em: {}", step.label, crate::crafting::tier_name(*station)),
        Via::Smelt(raw) => format!("Funda {left}× {} para ter {}", name(*raw), step.label),
        Via::Gather(place) => format!("{left}× {}: {place}", step.label),
        Via::Unknown | Via::Stock => format!("Consiga {left}× {}", step.label),
    }
}

impl Game {
    /// Pins `id`, or lets it go when it already is the goal.
    pub fn toggle_goal(&mut self, id: u16) {
        let same = self.progress.goal.is_some_and(|g| g.id == id);
        self.progress.goal = (!same).then(|| Goal { id, had: held(&self.inventory, id) });
        // The Rumo tab shows the whole tree of the same item.
        self.pin((!same).then(|| super::workshop::Project::Item(id, self.stored(id) + 1)));
        self.sounds.push(crate::audio::Sfx::Click);
        let rock = self.goal_rock();
        self.ore_detector.follow_goal(rock, true);
    }

    /// First thing still missing for the goal that is dug out of the ground.
    fn goal_rock(&self) -> Option<u16> {
        let goal = self.progress.goal?;
        self.chain_here(goal.id, self.crafting_tier())
            .iter()
            .filter(|s| s.have < s.want && matches!(s.via, Via::Gather(_)))
            .find_map(|s| production::rock_of(s.id, self.planet.seed))
    }

    /// What the pinned item still asks for, with this planet's own rocks.
    pub fn chain_here(&self, id: u16, tier: u8) -> Vec<Step> {
        let planet = self.planet.seed;
        let here = |raw: u16| {
            let general = production::source(raw)?;
            Some(crate::fabrication::element_of(raw).map_or(general, |z| production::element_hint(z, planet)))
        };
        production::chain(id, 1, &self.inventory, tier, &here)
    }

    pub(super) fn tick_goal(&mut self, dt: f64) {
        let Some(goal) = self.progress.goal else { return };
        let now = held(&self.inventory, goal.id);
        self.goal_clock.0 += dt;
        // Following a chain reads many tables: only when the bag changed.
        let bag = contents(&self.inventory) ^ self.planet.seed;
        if (self.goal_clock.0 >= 1.0 && self.goal_clock.1 != bag) || now > goal.had {
            self.goal_clock = (0.0, bag);
            let rock = self.goal_rock().filter(|_| now <= goal.had);
            self.ore_detector.follow_goal(rock, false);
        }
        if now > goal.had {
            self.progress.goal = None;
            self.vesper.announce("goal_done", crate::vesper::Mood::Info, format!("Meta cumprida: {}.", name(goal.id)));
            self.sounds.push(crate::audio::Sfx::Confirm);
        } else if now < goal.had {
            // One was used or given away: the next one made is the one asked for.
            self.progress.goal = Some(Goal { had: now, ..goal });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{tools, voxel::block::FORGE};

    #[test]
    fn the_goal_walks_the_player_from_the_ground_to_the_item() {
        let mut g = Game::new(crate::universe::planet::Planet::generate(12, 0), 5);
        g.inventory.slots.fill(Default::default());
        g.toggle_goal(FORGE);
        let mut seen = Vec::new();
        // Obeys every line literally; it has to end, and end with the forge.
        for _ in 0..200 {
            let steps = g.chain_here(FORGE, 0);
            let Some(step) = next_step(&steps).cloned() else { break };
            seen.push(advice(&step));
            assert_ne!(step.via, Via::Unknown, "{seen:#?}");
            let give = if step.id != 0 { step.id } else { crate::universe::geology::GRANITE };
            if step.depth == 0 {
                g.inventory.add_block(FORGE);
                break;
            }
            for _ in step.have..step.want {
                assert!(g.inventory.add_block(give));
            }
        }
        assert!(seen.len() >= 3 && seen.last().unwrap().contains("Forja"), "{seen:#?}");
        g.tick_goal(1.0);
        assert_eq!(g.progress.goal, None, "making it settles the goal");
        assert!(seen.iter().any(|s| s.contains("Funda")) || seen.iter().any(|s| s.contains(&name(tools::IRON_INGOT))), "{seen:#?}");
    }

    #[test]
    fn the_goal_is_pinned_from_the_chat_too() {
        let mut g = Game::new(crate::universe::planet::Planet::generate(12, 0), 5);
        g.chat.input = "/meta Forja".into();
        crate::chat::submit(&mut g);
        assert_eq!(g.progress.goal.map(|m| m.id), Some(FORGE), "{:?}", g.chat.log);
        g.chat.input = "/meta".into();
        crate::chat::submit(&mut g);
        assert_eq!(g.progress.goal, None);
    }

    #[test]
    fn the_detector_follows_the_goal() {
        let mut g = Game::new(crate::universe::planet::Planet::generate(12, 0), 5);
        g.inventory.slots.fill(Default::default());
        g.toggle_goal(tools::IRON_INGOT);
        assert_eq!(g.ore_detector.aim().0, 20);
        let titanium = crate::fabrication::element_item(22).unwrap();
        g.toggle_goal(titanium);
        let (rock, name) = g.ore_detector.aim();
        assert!(crate::fabrication::share(rock, titanium, g.planet.seed).unwrap() > 0.0, "{name}");
        g.toggle_goal(titanium);
        assert!(!g.ore_detector.aim().1.starts_with("Meta"));
        // The most demanding goal is still cheap to follow.
        let t = std::time::Instant::now();
        let steps = g.chain_here(crate::fabrication::BENCHES.last().unwrap().0, 0);
        eprintln!("chain of {} steps: {:?}", steps.len(), t.elapsed());
        assert!(!steps.is_empty());
    }

    #[test]
    fn a_goal_already_owned_waits_for_one_more_and_can_be_let_go() {
        let mut g = Game::new(crate::universe::planet::Planet::generate(12, 0), 5);
        g.inventory.slots.fill(Default::default());
        g.inventory.add_block(FORGE);
        g.toggle_goal(FORGE);
        g.tick_goal(1.0);
        assert!(g.progress.goal.is_some());
        g.inventory.slots.fill(Default::default());
        g.tick_goal(1.0);
        g.inventory.add_block(FORGE);
        g.tick_goal(1.0);
        assert_eq!(g.progress.goal, None);
        g.toggle_goal(FORGE);
        g.toggle_goal(FORGE);
        assert_eq!(g.progress.goal, None);
    }
}
