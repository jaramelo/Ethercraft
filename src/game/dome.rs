//! The ship's biosphere in play: living samples taken on foot, quarantine,
//! what the sectors give the ship, and lost kinds taken back to their caves.
use super::*;
use crate::{
    universe::exobio as life,
    vesper::Mood,
    vivarium::{self, Dome, News, Sample},
};

/// Reach of the sampling needle.
const REACH_M: f64 = 4.0;

impl Game {
    /// The ship ages with the crew, wherever the astronaut is.
    pub(super) fn tick_dome(&mut self, dt: f64) {
        let aboard = self.mode == Mode::Mothership;
        self.ship_systems.dome.pass(dt / vivarium::CYCLE_S, aboard);
        self.age_garden(dt / vivarium::CYCLE_S);
        self.work_dome();
    }

    fn work_dome(&mut self) {
        let powered = self.ship_systems.powered();
        let (goods, news) = self.ship_systems.dome.advance(powered);
        for (id, n) in goods {
            let n = n.min(self.depot.free());
            if n > 0 {
                *self.depot.items.entry(id).or_insert(0) += n;
            }
        }
        let mut lost: Vec<&str> = Vec::new();
        for item in news {
            match item {
                News::Lost(id) => lost.push(life::get(id).name),
                News::Balanced(i) => {
                    self.progress.xp += 60;
                    self.chronicle(format!("O setor {} da biosfera de bordo se sustenta sozinho.", i + 1));
                    self.vesper.announce(
                        "dome_balance",
                        Mood::Info,
                        format!("O setor {} da biosfera fechou o ciclo: quem produz, quem come e quem caça. Ele já limpa parte da água do núcleo.", i + 1),
                    );
                }
            }
        }
        if !lost.is_empty() {
            let names = lost.join(", ");
            self.chronicle(format!("Morreu na biosfera de bordo: {names}."));
            self.vesper.announce("dome_lost", Mood::Warn, format!("Perdemos na biosfera da nave: {names}. Faltou comida, clima ou saúde."));
        }
    }

    /// Life goes on behind the glass while the crew sleeps.
    pub(crate) fn age_dome(&mut self, years: f64) {
        self.ship_systems.dome.pass(years, true);
        self.age_garden(years);
    }

    /// The creature within reach of the needle.
    fn sampled(&self) -> Option<(life::Id, u64)> {
        if self.mode != Mode::Foot || self.exo.riding.is_some() {
            return None;
        }
        let (i, _) = self.exo.aimed(self.eye_position(), self.forward_direction(), REACH_M)?;
        let c = &self.exo.creatures[i];
        (c.health > 0.0 && !self.ship_systems.dome.samples.iter().any(|s| s.key == c.key)).then_some((c.id, c.key))
    }

    pub fn sample_prompt(&self) -> Option<String> {
        let (id, _) = self.sampled()?;
        let name = life::get(id).name;
        Some(match vivarium::refusal(id) {
            Some(why) => format!("{name} {why}"),
            None if self.ship_systems.dome.samples.len() >= vivarium::CAPSULES => format!("{name}: as {} cápsulas estão cheias", vivarium::CAPSULES),
            None => format!("F: colher amostra viva de {name}"),
        })
    }

    pub(super) fn take_sample(&mut self) -> bool {
        let Some((id, key)) = self.sampled() else { return false };
        if vivarium::refusal(id).is_some() || self.ship_systems.dome.samples.len() >= vivarium::CAPSULES {
            return false;
        }
        self.ship_systems.dome.samples.push(Sample::taken(id, key, self.planet.seed));
        self.sounds.push(crate::audio::Sfx::Confirm);
        let next = if self.ship_systems.dome.installed { "A quarentena começa a bordo." } else { "Ela espera na cápsula até a nave ter uma biosfera." };
        self.chat.print(format!("Amostra viva: {} · {next}", life::get(id).name));
        true
    }

    pub fn install_dome(&mut self) -> bool {
        let creative = self.inventory.creative;
        let paid = !self.ship_systems.dome.installed && (creative || ship::take_materials(&mut self.inventory, &vivarium::COST));
        if paid {
            self.ship_systems.dome.installed = true;
            self.sounds.push(crate::audio::Sfx::Confirm);
            self.chronicle("A Lázaro-09 ganhou uma biosfera.".into());
        }
        paid
    }

    /// Spends resin on a cure, or explains why not.
    pub fn cure(&mut self, pick: impl FnOnce(&mut Dome) -> Option<&mut bool>) -> bool {
        let Some(sick) = pick(&mut self.ship_systems.dome).filter(|s| **s) else { return false };
        if !self.inventory.creative && !ship::take_materials(&mut self.inventory, &[(crate::biomatter::RESIN, vivarium::CURE)]) {
            return false;
        }
        *sick = false;
        self.sounds.push(crate::audio::Sfx::Confirm);
        true
    }

    /// The first healthy sample of a kind lost in this cave: (sample, slot).
    pub fn homecoming(&self) -> Option<(usize, u8)> {
        let (c, ..) = self.cave_reading()?;
        let clock = self.world_clock();
        let patch = self.progress.memory.patches.iter().find(|p| p.planet == self.planet.seed && p.place == c.place)?;
        self.ship_systems.dome.samples.iter().enumerate().find_map(|(i, s)| {
            let slot = c.slot(s.id).filter(|_| s.healthy() == Some(true))?;
            patch.losses.iter().any(|l| l.niche == slot && l.extinct(clock)).then_some((i, slot))
        })
    }

    /// Frees that sample where its kind had died out.
    pub fn send_home(&mut self) -> bool {
        let Some((i, slot)) = self.homecoming() else { return false };
        let Some((c, ..)) = self.cave_reading() else { return false };
        let (planet, clock) = (self.planet.seed, self.world_clock());
        if !self.progress.memory.reintroduce(planet, c.place, slot, clock) {
            return false;
        }
        let name = life::get(self.ship_systems.dome.samples.remove(i).id).name;
        self.biosphere.thinned = self.progress.memory.thinned(planet, clock).into();
        self.progress.xp += 60;
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.vesper.announce("cave_home", Mood::Info, format!("{name} voltou para casa. Daqui a pouco estas cavernas terão filhotes que nasceram da nossa nave."));
        self.chronicle(format!("Reintrodução no subsolo: {name}, vindo da Lázaro-09."));
        true
    }

    /// `/biosfera`: a stocked dome, to see it at work (creative).
    pub fn stock_dome(&mut self) -> String {
        use vivarium::{role, Climate, Role};
        let dome = &mut self.ship_systems.dome;
        dome.installed = true;
        for (i, climate) in [Climate::Temperate, Climate::Cave, Climate::Water].into_iter().enumerate() {
            dome.sectors[i] = vivarium::Sector { climate, ..Default::default() };
            for (want, count) in [(Role::Producer, 2), (Role::Grazer, 2), (Role::Hunter, 1)] {
                let able = (0..life::COUNT as life::Id).filter(|id| role(*id) == want && vivarium::refusal(*id).is_none() && climate.comfort(*id) >= 1.0);
                for id in able.step_by(7).take(count) {
                    let wait = std::mem::replace(&mut dome.samples, vec![Sample { id, key: 0, planet: self.planet.seed, wait: 0.0, sick: false }]);
                    let _ = dome.settle(0, i);
                    dome.samples = wait;
                }
            }
        }
        "Biosfera povoada: três setores, cada um com sua teia.".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vivarium::{Climate, Colony, CAPSULES};

    fn world() -> Game {
        let planet = crate::universe::star_system::StarSystem::generate_version(77, 14, true).planets.into_iter().find(|p| p.landable()).unwrap();
        Game::new(planet, 3)
    }

    #[test]
    fn a_sample_is_taken_once_and_waits_for_the_ship() {
        let mut g = world();
        g.mode = Mode::Foot;
        g.astronaut = DVec3::Y * (g.planet.radius_m + 400.0);
        let id = (0..life::COUNT as life::Id).find(|id| vivarium::refusal(*id).is_none() && life::get(*id).size > 1.0).unwrap();
        let mut c = crate::simulation::exobio::figure(id, 32, g.astronaut, g.astronaut.any_orthonormal_vector(), 1.0);
        c.position += g.eye_position() + g.forward_direction() * 2.0 - c.center();
        g.exo.creatures.push(c);
        assert!(g.sample_prompt().unwrap().starts_with("F: "));
        assert!(g.take_sample());
        assert!(g.sample_prompt().is_none() && !g.take_sample(), "one per creature");
        g.tick_dome(vivarium::CYCLE_S);
        assert_eq!(g.ship_systems.dome.samples[0].healthy(), None, "no dome, no quarantine");
        g.ship_systems.dome.installed = true;
        g.tick_dome(vivarium::CYCLE_S);
        assert_eq!(g.ship_systems.dome.samples[0].healthy(), None, "not aboard yet");
        g.mode = Mode::Mothership;
        g.tick_dome(vivarium::CYCLE_S);
        assert!(g.ship_systems.dome.samples[0].healthy().is_some());
        g.mode = Mode::Foot;
        while g.ship_systems.dome.samples.len() < CAPSULES {
            g.ship_systems.dome.samples.push(Sample::taken(id, 1, 1));
        }
        g.exo.creatures[0].key = 99;
        assert!(!g.take_sample(), "no capsule left");
    }

    #[test]
    fn a_voyage_ages_the_dome_and_fills_the_depot() {
        let mut g = world();
        g.stock_dome();
        g.age_dome(12.0);
        for _ in 0..200 {
            g.work_dome();
        }
        assert!((g.ship_systems.dome.age - 12.0).abs() < 0.1, "{}", g.ship_systems.dome.age);
        assert!(g.depot.items.get(&crate::biomatter::RESIN).is_some_and(|n| *n > 5), "{:?}", g.depot.items);
        assert!(g.ship_systems.dome.sectors.iter().all(|s| s.balanced()), "{:?}", g.ship_systems.dome.sectors);
    }

    #[test]
    fn the_cure_costs_resin() {
        let mut g = world();
        g.inventory.set_creative(false);
        g.ship_systems.dome.sectors[0].climate = Climate::Cave;
        g.ship_systems.dome.sectors[0].colonies.push(ill_colony());
        fn pick(d: &mut Dome) -> Option<&mut bool> {
            d.sectors[0].colonies.first_mut().map(|c| &mut c.sick)
        }
        assert!(!g.cure(pick), "no resin");
        for _ in 0..vivarium::CURE {
            assert!(g.inventory.add_block(crate::biomatter::RESIN));
        }
        assert!(g.cure(pick) && !g.ship_systems.dome.sectors[0].colonies[0].sick);
        assert!(!g.cure(pick), "already well");
    }

    fn ill_colony() -> Colony {
        ron::from_str("(id: 1, planet: 1, n: 0.5, sick: true)").unwrap()
    }

    #[test]
    fn old_saves_open_without_a_dome() {
        let s: ship::ShipSystems = ron::from_str("(energy: 50.0, water: 40.0, alignment: 0.5, greenhouse: true, infirmary: false)").unwrap();
        assert!(!s.dome.installed && s.greenhouse && s.dome.samples.is_empty());
    }
}
