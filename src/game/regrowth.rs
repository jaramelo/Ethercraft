//! Cut plants come back: a sprout first, then the full plant. Stones do not.
use super::*;
use crate::universe::props::{Prop, PropKind, SOLID_PROP};

const SPROUT_S: f64 = 600.0;
const GROWN_S: f64 = 1500.0;

impl Game {
    pub(super) fn take_prop(&mut self, prop: &Prop) {
        self.harvested.insert(prop.id);
        let rooted = matches!(prop.kind, PropKind::Grass | PropKind::Fern | PropKind::Reeds | PropKind::Flower | PropKind::Fungus | PropKind::Shrub);
        if rooted && prop.cutout != SOLID_PROP {
            let now = self.world_clock();
            self.progress.mowed.retain(|(id, _)| *id != prop.id);
            self.progress.mowed.push((prop.id, now));
        }
        self.cover_epoch += 1;
    }

    /// Uses the world clock, so meadows also recover while the player is away.
    pub(super) fn tick_regrowth(&mut self) {
        let now = self.world_clock();
        let harvested = &mut self.harvested;
        let mut changed = false;
        self.progress.mowed.retain(|(id, cut)| {
            let age = now - cut;
            changed |= age >= SPROUT_S && harvested.remove(id);
            changed |= age >= GROWN_S;
            age < GROWN_S
        });
        self.cover_epoch += u64::from(changed);
    }

    /// Cut or still too young to give anything.
    pub(super) fn spent(&self, id: u64) -> bool {
        self.harvested.contains(&id) || self.progress.mowed.iter().any(|(cut, _)| *cut == id)
    }

    /// Plants drawn as sprouts.
    pub fn sprouts(&self) -> std::collections::HashSet<u64> {
        self.progress.mowed.iter().map(|(id, _)| *id).filter(|id| !self.harvested.contains(id)).collect()
    }

    /// Changes whenever any plant was cut or grew.
    pub fn cover_version(&self) -> usize {
        // Each year is a new state of the patches that grow back.
        let year = self.world_year() as usize;
        self.harvested.len().wrapping_add((self.cover_epoch as usize).wrapping_mul(1_000_003)).wrapping_add(year.wrapping_mul(7_368_787)).wrapping_add(self.restoration.stamp.wrapping_mul(15_485_863)).wrapping_add(self.plague.stamp.wrapping_mul(49_979_687)).wrapping_add(self.strangling.stamp.wrapping_mul(104_395_301)).wrapping_add(self.feral.stamp.wrapping_mul(86_028_121)).wrapping_add(self.groves.stamp.wrapping_mul(49_979_693)).wrapping_add(self.bloom_stamp().wrapping_mul(32_452_843)).wrapping_add(self.storm_stamp().wrapping_mul(67_867_967))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_grass_sprouts_then_grows_and_stones_stay_gone() {
        let mut g = Game::new(Planet::generate(72, 0), 17);
        let biome = g.generator.biome_at(to_core(g.astronaut));
        let prop = |id, kind| Prop {
            cutout: 64, id, species: None, position: g.astronaut, yaw: 0.0, scale: 1.0, kind,
            params: crate::universe::props::genome(1, biome, kind), yields: 1, emissive: 0.0,
        };
        let (grass, stone) = (prop(1, PropKind::Grass), prop(2, PropKind::Boulder));
        g.take_prop(&grass);
        g.take_prop(&stone);
        g.tick_regrowth();
        assert!(g.harvested.contains(&1) && g.sprouts().is_empty());
        let before = g.cover_version();
        g.environment.time_s += SPROUT_S;
        g.tick_regrowth();
        assert!(!g.harvested.contains(&1) && g.sprouts().contains(&1) && g.cover_version() != before);
        g.environment.time_s += GROWN_S;
        g.tick_regrowth();
        assert!(g.sprouts().is_empty() && g.progress.mowed.is_empty() && g.harvested.contains(&2));
    }
}
