//! Meeting the buried towns of `universe::warren`: who keeps watch there, and
//! the first words about them.
use super::*;
use crate::{
    simulation::enemies::{hover_m, EnemyKind, MAX_ENEMIES},
    universe::warren,
    vesper::Mood,
    voxel::cubesphere::Grid,
};

/// How close to the kiosk it is pointed out.
const NOTICE_M: f64 = 45.0;

impl Game {
    pub(super) fn meet_town(&mut self) {
        let radius = self.planet.radius_m;
        let grid = Grid::new(radius);
        let Some(t) = warren::near(&self.generator, radius, self.astronaut, warren::REACH + NOTICE_M).into_iter().next() else { return };
        let door = t.position(grid, t.door());
        if door.distance(self.astronaut) < NOTICE_M && self.awakened_ruins.insert(t.hash ^ 1) {
            self.vesper.announce("town", Mood::Info, format!("Aquele quiosque é a entrada de {}, uma cidade enterrada. A escada desce em espiral até o andar de cima; o cofre fica no de baixo.", t.name()));
            if !self.planet_waypoints().any(|w| w.1.distance(door) < 4.0) {
                self.mark_waypoint(door);
                self.name_waypoint(door, t.name());
                self.set_waypoint_kind(door, 4);
            }
        }
        if warren::inside(&self.generator, radius, self.astronaut).is_none() || !self.awakened_ruins.insert(t.hash) {
            return;
        }
        self.chronicle(format!("Entrei em {}, uma cidade enterrada.", t.name()));
        // Nobody is taken by surprise by a machine that was not there.
        let here = self.astronaut;
        let far = |p: &DVec3| p.distance(here) > 12.0;
        let mut rooms: Vec<DVec3> = t.rooms().map(|r| t.position(grid, r)).filter(far).collect();
        rooms.sort_by(|a, b| a.distance_squared(self.astronaut).total_cmp(&b.distance_squared(self.astronaut)));
        let vault = t.position(grid, t.heart());
        let guard = Some((vault, EnemyKind::EnforcerMech)).filter(|g| far(&g.0)).into_iter().chain(rooms.into_iter().step_by(4).zip([EnemyKind::ScrapHound, EnemyKind::ScoutDrone, EnemyKind::Marksman, EnemyKind::ScrapHound]));
        for (at, kind) in guard {
            if self.enemies.items.len() < MAX_ENEMIES {
                let up = at.normalize();
                self.enemies.spawn(kind, at + up * (hover_m(kind) - 0.5));
            }
        }
        self.vesper.announce("town_watch", Mood::Warn, "Há máquinas de guarda nestes corredores. Elas enxergam e ouvem: ande agachado e use as quinas.".to_owned());
    }

    /// Creative: to the nearest buried town.
    pub fn visit_town(&mut self) -> String {
        let radius = self.planet.radius_m;
        let Some(t) = warren::closest(&self.generator, radius, self.astronaut) else {
            return "Nenhuma cidade enterrada neste mundo (só em universos v22 ou mais novos).".into();
        };
        let (x, y, h) = t.door();
        self.astronaut = t.position(Grid::new(radius), (x, y + 3, h + 2));
        self.foot_velocity = DVec3::ZERO;
        format!("Teleportado para {}.", t.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_town_is_pointed_out_once_and_its_guard_waits_inside() {
        let planet = warren::tests::worlds().next().expect("a world with towns");
        let mut g = Game::new(planet, 7);
        g.mode = Mode::Foot;
        assert!(g.visit_town().starts_with("Teleportado"));
        g.meet_town();
        let marks = g.planet_waypoints().count();
        assert!(marks > 0 && g.enemies.items.is_empty());
        g.meet_town();
        assert_eq!(g.planet_waypoints().count(), marks);
        let grid = Grid::new(g.planet.radius_m);
        let t = warren::closest(&g.generator, g.planet.radius_m, g.astronaut).unwrap();
        g.astronaut = t.position(grid, t.heart());
        g.meet_town();
        let n = g.enemies.items.len();
        assert!(n > 0 && g.enemies.items.iter().all(|e| e.position.distance(g.astronaut) > 10.0));
        g.meet_town();
        assert_eq!(g.enemies.items.len(), n);
    }

    #[test]
    fn after_a_landing_at_sea_one_comes_back_on_the_water() {
        let mut g = Game::new(warren::tests::worlds().next().unwrap(), 7);
        let radius = g.planet.radius_m;
        let level = |g: &Game, d: DVec3| {
            let c = g.generator.column(to_core(d), radius);
            c.liquid().map(|l| l.1).filter(|l| l - c.ground() > 30.0)
        };
        let sea = (0..4000).map(|k| f64::from(k) * 0.02).map(|a| DVec3::new(a.cos(), a.sin(), a * 0.01).normalize()).find(|d| level(&g, *d).is_some()).expect("a world without sea");
        g.landing_site = Some((sea * radius).to_array());
        g.respawn();
        assert!(g.astronaut.length() >= level(&g, sea).unwrap());
    }
}
