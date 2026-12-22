//! Gathering from orbit: gas giants, planetary rings and asteroid belts. The
//! haul goes to the ship depot and costs energy from the ship's core.
use super::{Game, Mode};
use crate::{fabrication::el, universe::space_v10};

const ENERGY: f64 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Atmosphere,
    Ring,
    Belt,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::Atmosphere => "COLETAR GÁS DA ATMOSFERA (hidrogênio e hélio)",
            Self::Ring => "COLETAR GELO E ROCHA DOS ANÉIS",
            Self::Belt => "MINERAR O CINTURÃO DE ASTEROIDES",
        }
    }

    fn haul(self) -> &'static [(u16, u32)] {
        match self {
            Self::Atmosphere => &[(el::H, 12), (el::HE, 6)],
            Self::Ring => &[(crate::tools::WATER, 6), (el::SI, 4), (el::MG, 2)],
            Self::Belt => &[(el::FE, 8), (el::NI, 4), (el::CO, 1), (el::PT, 1)],
        }
    }
}

impl Game {
    /// What can be gathered from where the mothership is parked.
    pub fn harvest_sources(&self) -> Vec<Source> {
        if self.mode != Mode::Mothership || self.transfer.is_some() {
            return Vec::new();
        }
        self.sources_nearby()
    }

    /// The same, whoever is asking (also drawn around the ship).
    pub fn sources_nearby(&self) -> Vec<Source> {
        let system = self.navigation.active_system();
        [
            (!self.planet.landable(), Source::Atmosphere),
            (space_v10::ring(self.planet.seed).is_some(), Source::Ring),
            (!space_v10::belts(system.system_seed, &system.planets).is_empty(), Source::Belt),
        ]
        .into_iter()
        .filter_map(|(there, source)| there.then_some(source))
        .collect()
    }

    pub fn harvest(&mut self, source: Source) -> Result<String, &'static str> {
        if !self.harvest_sources().contains(&source) {
            return Err("Nada para coletar nesta órbita.");
        }
        if self.ship_systems.energy < ENERGY {
            return Err("Energia da nave insuficiente: a coleta gasta 40%.");
        }
        let haul = source.haul();
        if self.depot.free() < haul.iter().map(|h| h.1).sum() {
            return Err("Depósito da nave cheio.");
        }
        self.ship_systems.energy -= ENERGY;
        let mut names = Vec::new();
        for (id, count) in haul {
            *self.depot.items.entry(*id).or_insert(0) += count;
            names.push(format!("{count} {}", crate::items::definition(*id).map_or(String::new(), |d| d.name)));
        }
        Ok(format!("Coleta no depósito: {}.", names.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gas_giant_fills_the_depot_until_the_energy_runs_out() {
        let giant = (0..200)
            .flat_map(|seed| crate::navigation::MothershipNavigationController::new(seed).planets().to_vec())
            .find(|p| !p.landable())
            .expect("giants exist");
        let mut game = Game::new(giant, 5);
        game.mode = Mode::Foot;
        assert!(game.harvest(Source::Atmosphere).is_err(), "only from the mothership");
        game.mode = Mode::Mothership;
        game.ship_systems.energy = 85.0;
        assert!(game.harvest(Source::Atmosphere).is_ok());
        assert!(game.harvest(Source::Atmosphere).is_ok());
        assert_eq!(game.depot.items.get(&el::H), Some(&24));
        assert_eq!(game.ship_systems.energy, 5.0);
        assert!(game.harvest(Source::Atmosphere).is_err());
        assert_eq!(game.depot.items.get(&el::H), Some(&24));
        // Belts exist and can be mined from any orbit of their system.
        let (seed, planet) = (0..200)
            .map(|seed| (seed, crate::navigation::MothershipNavigationController::new(seed)))
            .find(|(_, nav)| !space_v10::belts(nav.active_system().system_seed, nav.planets()).is_empty())
            .map(|(seed, nav)| (seed, nav.planets()[0].clone()))
            .expect("belts exist");
        eprintln!("universe {seed} starts in a system with a belt");
        let mut game = Game::new(planet, seed);
        game.mode = Mode::Mothership;
        assert!(game.harvest(Source::Belt).is_ok());
        assert_eq!(game.depot.items.get(&el::FE), Some(&8));
        for source in [Source::Atmosphere, Source::Ring, Source::Belt] {
            assert!(source.haul().iter().all(|(id, _)| crate::items::definition(*id).is_some()));
        }
    }
}
