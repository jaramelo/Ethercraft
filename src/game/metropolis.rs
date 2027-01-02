//! Walking a dead metropolis of `universe::metropolis`: its name, and the
//! machines that still patrol it, block by block.
use super::*;
use crate::{
    core::seed::mix64,
    simulation::enemies::{hover_m, EnemyKind, MAX_ENEMIES},
    universe::metropolis::{self, PITCH},
    vesper::Mood,
    voxel::cubesphere::Grid,
};

impl Game {
    pub(super) fn meet_metropolis(&mut self) {
        let radius = self.planet.radius_m;
        let grid = Grid::new(radius);
        let Some(m) = metropolis::inside(&self.generator, radius, self.astronaut) else { return };
        if self.awakened_ruins.insert(m.hash) {
            let look = if m.wooded { "A floresta tomou as ruas" } else { "Só restou concreto e poeira" };
            self.vesper.announce("metropolis", Mood::Info, format!("{}: {:.1} km de ruínas. {look}. As torres têm escada, e os baús ficam nos cantos dos andares.", m.name(), m.radius as f64 / 500.0));
            self.chronicle(format!("Entrei em {}, uma metrópole morta.", m.name()));
        }
        // One patrol for every third block, met once.
        let q = grid.locate(self.astronaut);
        let at = ((q.a as i64 - m.center.0).div_euclid(PITCH), (q.b as i64 - m.center.1).div_euclid(PITCH));
        let hash = mix64(m.hash ^ (at.0 as u64) << 32 ^ at.1 as u64 & 0xFFFF_FFFF);
        if !self.awakened_ruins.insert(hash) || hash % 3 != 0 || self.enemies.items.len() >= MAX_ENEMIES {
            return;
        }
        let kind = [EnemyKind::ScrapHound, EnemyKind::ScoutDrone, EnemyKind::Marksman, EnemyKind::ScrapHound, EnemyKind::EnforcerMech, EnemyKind::SpiderCannon, EnemyKind::SpiderMissile, EnemyKind::SpiderFlame, EnemyKind::SpiderCryo][(hash >> 8) as usize % 9];
        // At the next crossing.
        let p = m.position(grid, (at.0 + 1) * PITCH + 5, at.1 * PITCH + 5, radius as i64).normalize();
        let floor = self.generator.surface_radius(to_core(p), radius);
        if (p * floor).distance(self.astronaut) > 14.0 {
            self.enemies.spawn(kind, p * (floor + 0.5 + hover_m(kind)));
        }
    }

    /// Creative: to the middle of the nearest one; `floresta` or `seca` picks.
    pub fn visit_metropolis(&mut self, wish: &str) -> String {
        let radius = self.planet.radius_m;
        let wooded = match wish {
            "" => None,
            "floresta" => Some(true),
            "seca" => Some(false),
            _ => return "Use: /tp metropole [floresta | seca]".into(),
        };
        let Some(m) = metropolis::closest(&self.generator, radius, self.astronaut, wooded) else {
            return "Nenhuma metrópole assim neste mundo (só em universos v23).".into();
        };
        let p = m.position(Grid::new(radius), 5, 5, radius as i64).normalize();
        self.astronaut = p * (self.generator.surface_radius(to_core(p), radius) + 2.5);
        // The ground may still be on its way.
        self.creative_flying = true;
        self.foot_velocity = DVec3::ZERO;
        // Down the street.
        let on = m.position(Grid::new(radius), 5, 200, radius as i64).normalize();
        self.look_toward(on * (self.astronaut.length() + 10.0));
        format!("{}: {:.1} km de largura, {}.", m.name(), m.radius as f64 / 500.0, if m.wooded { "tomada pela floresta" } else { "sem vegetação" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Among the first seeds there is a first world with all of v23 on it.
    #[test]
    fn a_first_world_has_all_of_v23() {
        let all = (0..12_u64).find(|&seed| {
            let planet = crate::navigation::MothershipNavigationController::new(seed).planets()[0].clone();
            let mut g = Game::new(planet, seed);
            let visits: [fn(&mut Game) -> String; 4] = [Game::visit_vents, Game::visit_abyss, |g| g.visit_metropolis("floresta"), |g| g.visit_metropolis("seca")];
            visits.iter().all(|visit| {
                let started = std::time::Instant::now();
                let said = visit(&mut g);
                println!("SEED {seed}, {:.1} s: {said}", started.elapsed().as_secs_f64());
                !said.starts_with("Nenhum")
            })
        });
        assert!(all.is_some());
    }
}
