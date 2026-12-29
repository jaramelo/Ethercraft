//! The changing land in play: patches that grow back, herds passing through.
use super::*;
use crate::{
    ecomemory::YEAR_S,
    universe::{
        climate_v10, foodweb, species,
        succession::{self, Scar, Stage, Upset},
    },
    vesper::Mood,
};

/// The patch at the landing site is told about from this far.
const TOLD_M: f64 = 600.0;

impl Game {
    pub fn world_year(&self) -> f64 {
        self.world_clock() / YEAR_S
    }

    /// The patch that is growing back at a place.
    pub fn scar_at(&self, at: DVec3) -> Option<(Scar, Stage)> {
        let mut scars = succession::near(self.planet.seed, self.planet.radius_m, at, 0.0);
        scars.extend_from_slice(&self.plague.scars);
        scars.extend_from_slice(&self.feral.scars);
        succession::over(&scars, &self.restoration.care, at, self.world_year()).filter(|_| self.environment.living)
    }

    /// Enough plants grow here for a patch to show.
    pub(super) fn verdant(&self, at: DVec3) -> bool {
        use crate::universe::{ground_cover, props::PropKind};
        let ground = at.normalize() * self.generator.surface_radius(to_core(at.normalize()), self.planet.radius_m);
        let cover = ground_cover::discover(self.planet.seed, self.planet.radius_m, ground);
        cover.iter().filter(|p| p.kind != PropKind::Boulder).count() > 150
    }

    /// Ash feeds what is sown on it.
    pub(super) fn ash(&self, at: DVec3) -> f64 {
        match self.scar_at(at) {
            Some((s, Stage::Bare | Stage::Pioneer)) if s.upset == Upset::Fire => 1.5,
            _ => 1.0,
        }
    }

    /// Herds on the move here today: where to, and for how many days yet.
    pub fn passage(&self) -> Option<(&'static str, i64)> {
        let (planet, day) = (self.planet.seed, self.ecology_day());
        if !self.environment.living {
            return None;
        }
        let toward = foodweb::passage(planet, self.astronaut, day)?;
        let days = (1..30).find(|d| foodweb::passage(planet, self.astronaut, day + d).is_none()).unwrap_or(30);
        let (east, north) = crate::rendering::minimap::local_axes(self.astronaut.normalize());
        let turn = toward.dot(east).atan2(toward.dot(north)).to_degrees().rem_euclid(360.0);
        let names = ["norte", "nordeste", "leste", "sudeste", "sul", "sudoeste", "oeste", "noroeste"];
        Some((names[(turn / 45.0).round() as usize % 8], days))
    }

    /// Migrating animals walk within sight.
    pub(super) fn herds_moving(&self) -> bool {
        self.biosphere.animals.iter().any(|a| a.active && !a.motion.dead() && a.spawn.water.is_none() && foodweb::migrates(&a.spawn.species) && a.position.distance(self.astronaut) < 70.0)
    }

    /// Vesper points out a patch and a passage the first time each is met.
    pub(super) fn notice_changes(&mut self) {
        if self.mode != Mode::Foot || !self.environment.living || self.creative_flying {
            return;
        }
        // An escaped crop is told about by `tick_feral`.
        if let Some((scar, stage)) = self.scar_at(self.astronaut).filter(|s| !s.0.upset.lasts()) {
            let plants = self.nearby_props.iter().filter(|p| p.kind != crate::universe::props::PropKind::Boulder).count();
            // A front is told about by `tick_plague`.
            let front = stage == Stage::Bare && matches!(scar.upset, Upset::Rust | Upset::Wilt | Upset::Rot);
            // In a desert there is nothing to notice.
            if !front && plants > 90 && self.seen_changes.insert(scar.hash) {
                let years = scar.since_at(self.astronaut, self.world_year()).unwrap_or(0.0);
                let when = if years < 1.0 { "há menos de um ano".into() } else { format!("há {years:.0} ano(s)") };
                let hint = match stage {
                    Stage::Bare if scar.upset == Upset::Fire => "Quase nada vive aqui agora, mas a cinza alimenta o que você plantar.",
                    Stage::Bare => "Quase nada vive aqui agora. Volte em alguns anos.",
                    Stage::Pioneer => "O capim chegou primeiro e trouxe os animais que pastam.",
                    _ => "Os arbustos já fecham o chão. Em algumas décadas não dará para notar.",
                };
                self.vesper.announce("scar", Mood::Info, format!("Passou {} por aqui {when}. Agora é {}. {hint}", scar.upset.label(), stage.label()));
            }
        }
        if !self.herds_moving() {
            return;
        }
        let Some((toward, days)) = self.passage() else { return };
        let season = (self.ecology_day() as f64 / climate_v10::year_days(self.planet.seed) * 2.0).round() as u64;
        if self.seen_changes.insert(crate::core::seed::mix64(self.planet.seed ^ season)) {
            self.vesper.announce("passage", Mood::Info, format!("É época de migração: as manadas seguem para {toward} atrás do verão. Devem passar por mais uns {days} dia(s) daqui."));
        }
    }

    /// What struck or healed the land around the landing site since `left`.
    pub(super) fn scar_news(&self, left: f64) -> Vec<String> {
        let (then, now) = (left / YEAR_S, self.world_year());
        if !self.environment.living {
            return Vec::new();
        }
        let near = succession::near(self.planet.seed, self.planet.radius_m, self.astronaut, TOLD_M);
        let struck = near.iter().filter(|s| s.since(now) < now - then).min_by(|a, b| a.since(now).total_cmp(&b.since(now)));
        if let Some(s) = struck {
            return vec![format!("Perto do pouso passou {} há {:.0} ano(s); o lugar hoje é {}.", s.upset.label(), s.since(now), s.stage(now).label())];
        }
        let grown = near.iter().find(|s| s.stage(then) != s.stage(now));
        grown.map(|s| format!("Perto do pouso, o que era {} virou {}.", s.stage(then).label(), s.stage(now).label())).into_iter().collect()
    }

    /// `/tp clareira`: to the closest patch that is still open.
    pub fn visit_scar(&mut self) -> String {
        let (planet, radius, year) = (self.planet.seed, self.planet.radius_m, self.world_year());
        if !self.environment.living {
            return "Este mundo não tem vegetação para se recompor.".into();
        }
        let mut open: Vec<Scar> = succession::near(planet, radius, self.astronaut, 12_000.0).into_iter().filter(|s| matches!(s.stage(year), Stage::Bare | Stage::Pioneer)).collect();
        open.sort_by(|a, b| a.center.distance(self.astronaut).total_cmp(&b.center.distance(self.astronaut)));
        let land = |s: &&Scar| {
            let column = self.generator.column(to_core(s.center.normalize()), radius);
            let dry = column.liquid().is_none_or(|(_, level)| level <= column.ground());
            dry && species::inhabited(planet, column.biome()) && self.verdant(s.center)
        };
        let Some(scar) = open.iter().find(land).copied() else {
            return "Nenhuma clareira recente a menos de 12 km (só em universos v14).".into();
        };
        let up = scar.center.normalize();
        self.astronaut = up * (self.generator.surface_radius(to_core(up), radius) + 2.0);
        self.foot_velocity = DVec3::ZERO;
        format!("Clareira: {}, {} há {:.0} ano(s).", scar.stage(year).label(), scar.upset.label(), scar.since(year))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A player in a young patch of a living v14 world.
    fn in_a_patch() -> Game {
        for planet in (0..60_u64).flat_map(|s| crate::universe::star_system::StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x5343), 14, true).planets) {
            if !planet.landable() || !crate::universe::ecology::biosphere(planet.seed) {
                continue;
            }
            let mut g = Game::new(planet, 17);
            g.mode = Mode::Foot;
            if g.visit_scar().starts_with("Clareira: ") {
                return g;
            }
        }
        panic!("no patch found");
    }

    #[test]
    fn a_patch_is_told_once_and_closes_while_the_player_travels() {
        let mut g = in_a_patch();
        let (scar, stage) = g.scar_at(g.astronaut).unwrap();
        assert!(matches!(stage, Stage::Bare | Stage::Pioneer));
        g.notice_changes();
        assert!(g.seen_changes.is_empty(), "nothing grows in sight");
        g.nearby_props = crate::universe::ground_cover::discover(g.planet.seed, g.planet.radius_m, g.astronaut);
        g.creative_flying = false;
        g.notice_changes();
        assert!(g.seen_changes.contains(&scar.hash));
        assert_eq!(g.ash(g.astronaut) > 1.0, scar.upset == Upset::Fire);
        let left = g.world_clock();
        assert!(g.scar_news(left).is_empty(), "nothing happened yet");
        g.progress.years += 14.0;
        let news = g.scar_news(left).join(" ");
        assert!(news.contains("Perto do pouso"), "{news}");
        assert_eq!(g.scar_at(g.astronaut).map(|s| s.1), Some(Stage::Thicket));
        g.progress.years += 32.0;
        assert_ne!(g.scar_at(g.astronaut).map(|s| s.0), Some(scar), "grown over");
        g.environment.living = false;
        assert!(g.scar_at(g.astronaut).is_none() && g.scar_news(0.0).is_empty());
    }
}
