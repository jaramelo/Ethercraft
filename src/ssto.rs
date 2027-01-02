//! Independent SSTO orbital navigation and remote landing assistance.
//! Routes are planet-centred great-circle arcs, never straight through a globe.
use crate::{
    game::{FlightPhase, Game, Input, Mode},
    voxel::streamer::ChunkStreamer,
};
use glam::{DQuat, DVec3};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Recall {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub elapsed: f64,
    pub duration: f64,
    /// Apex radius of the transfer arc. A ship already in orbit must not climb
    /// another 250 km before descending.
    #[serde(default)]
    pub top: f64,
    #[serde(default)]
    pub hold: bool,
}
impl Recall {
    pub fn progress(&self) -> f64 {
        (self.elapsed / self.duration).clamp(0.0, 1.0)
    }
    pub fn position(&self) -> DVec3 {
        let a = DVec3::from_array(self.from);
        let b = DVec3::from_array(self.to);
        let t = self.progress();
        let angle = a.normalize().angle_between(b.normalize());
        let top = if self.top > 0.0 {
            self.top
        } else {
            a.length().max(b.length()) + 120.0
        };
        let smooth = |x: f64| x * x * (3.0 - 2.0 * x);
        if t < 0.2 {
            return a.normalize() * (a.length() + (top - a.length()) * smooth(t / 0.2));
        }
        if t > 0.8 {
            return b.normalize() * (top + (b.length() - top) * smooth((t - 0.8) / 0.2));
        }
        let from = a.normalize();
        let to = b.normalize();
        let tangent = (to - from * from.dot(to))
            .try_normalize()
            .unwrap_or_else(|| from.any_orthonormal_vector());
        let phase = (t - 0.2) / 0.6 * angle;
        (from * phase.cos() + tangent * phase.sin()).normalize() * top
    }
}

impl Game {
    pub fn begin_ssto_orbit(&mut self) -> bool {
        if self.mode != Mode::Ship || !self.begin_transfer(false) {
            return false;
        }
        let up = self.ship.normalize();
        let tangent = up
            .cross(if up.z.abs() > 0.95 {
                DVec3::X
            } else {
                DVec3::Z
            })
            .normalize();
        let direction = (up * 0.99995 + tangent * 0.01).normalize();
        if let Some(t) = self.transfer.as_mut() {
            t.to =
                (direction * (self.planet.radius_m + crate::travel::ORBIT_ALTITUDE_M)).to_array();
            t.free_orbit = true;
            t.auto_dock = false;
        }
        true
    }

    pub fn tick_ssto_orbit(&mut self, dt: f64) -> bool {
        if !self.ssto_orbiting || self.mode != Mode::Ship {
            return false;
        }
        if self.input.forward
            || self.input.backward
            || self.input.left
            || self.input.right
            || self.input.up
            || self.input.down
        {
            self.ssto_orbiting = false;
            self.ssto_timewarp = 1.0;
            return false;
        }
        let normal = self.ship.cross(self.ship_velocity).normalize_or_zero();
        if normal.length_squared() < 0.5 {
            self.ssto_orbiting = false;
            return false;
        }
        let warp = self.ssto_timewarp.clamp(1.0, 128.0);
        let rotation = DQuat::from_axis_angle(
            normal,
            self.ship_velocity.length() / self.ship.length() * dt * warp,
        );
        self.ship = rotation * self.ship;
        self.ship_velocity = rotation * self.ship_velocity;
        self.astronaut = self.ship;
        self.flight_phase = FlightPhase::Vacuum;
        self.environment.time_s += dt * (warp - 1.0);
        true
    }

    /// Assisted descent to the ground directly under the current orbital
    /// position. The map marker is preserved for later use.
    pub fn begin_landing_below(&mut self) -> bool {
        if self.mode != Mode::Ship || self.transfer.is_some() {
            return false;
        }
        let saved = self.landing_site;
        self.landing_site = Some(self.dry_ground(self.ship.normalize()).to_array());
        let started = self.begin_transfer(true);
        self.landing_site = saved;
        started
    }

    pub fn request_ssto_recall(&mut self, chunks: &ChunkStreamer) -> Result<(), &'static str> {
        if self.training.is_some() {
            return Err("No treino não há nave.");
        }
        if self.mode != Mode::Foot {
            return Err("O chamado remoto é usado a pé, na superfície.");
        }
        if self.transfer.is_some() || self.ssto_recall.is_some() {
            return Err("A SSTO já está executando uma manobra.");
        }
        let up = self.astronaut.normalize();
        let east = up.any_orthonormal_vector();
        let north = up.cross(east);
        let mut pad = None;
        for (x, z) in [
            (12.0, 0.0),
            (-12.0, 0.0),
            (0.0, 12.0),
            (0.0, -12.0),
            (20.0, 12.0),
            (-20.0, -12.0),
            (28.0, 0.0),
        ] {
            let d = (self.astronaut + east * x + north * z).normalize();
            let column = self.generator.column(
                crate::core::math::Vec3d::new(d.x, d.y, d.z),
                self.planet.radius_m,
            );
            let ground = column.ground();
            if column.water_level().is_some_and(|w| w > ground) {
                continue;
            }
            let center = d * ground;
            // Check resident collision cells, including edits and trees, over
            // the landing footprint. Missing data is never treated as air.
            let safe = [-4.5, 0.0, 4.5].iter().all(|a| {
                [-4.5, 0.0, 4.5].iter().all(|b| {
                    let at = center + east * *a + north * *b;
                    let solid = |height: f64| {
                        let (p, xyz) = chunks.grid.cell(at + d * height);
                        chunks.chunks.get(&p).map(|c| {
                            c.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize)
                                .is_solid()
                        })
                    };
                    solid(-0.5) == Some(true) && (2..=8).all(|h| solid(f64::from(h)) == Some(false))
                })
            });
            if safe {
                pad = Some(center + d * 1.3);
                break;
            }
        }
        let to = pad.ok_or(
            "Sem área seca e livre próxima. Vá para uma clareira e aguarde o terreno carregar.",
        )?;
        let distance = self.ship.normalize().angle_between(to.normalize()) * self.planet.radius_m;
        let speed = (self.planet.surface_gravity_m_s2 * self.planet.radius_m).sqrt();
        self.ssto_recall = Some(Recall {
            from: self.ship.to_array(),
            to: to.to_array(),
            elapsed: 0.0,
            // 120x the orbital speed: an antipodal call stays under 30 s.
            duration: (12.0 + (distance / speed / 120.0).min(18.0))
                * if self.ship_module(crate::ship_modules::THRUST) { 0.6 } else { 1.0 },
            top: (self.planet.radius_m + crate::travel::ORBIT_ALTITUDE_M)
                .max(self.ship.length())
                .max(to.length())
                + 100.0,
            hold: false,
        });
        self.ssto_orbiting = false;
        self.ssto_timewarp = 1.0;
        self.inventory_open = false;
        self.input = Input::default();
        Ok(())
    }

    pub fn tick_ssto_recall(&mut self, dt: f64) {
        let Some(mut recall) = self.ssto_recall.take() else {
            return;
        };
        if !recall.hold || recall.progress() < 0.9 {
            recall.elapsed += dt * (1.0 + self.kit.ship.get(crate::compendium::K::Call));
        }
        let old = self.ship;
        self.ship = recall.position();
        self.ship_velocity = (self.ship - old) / dt.max(0.0001);
        if recall.progress() < 1.0 {
            self.ssto_recall = Some(recall);
        } else {
            self.ship_velocity = DVec3::ZERO;
            self.sounds.push(crate::audio::Sfx::Confirm);
            self.chat.log.push(
                "SSTO pousada na clareira próxima. Aproxime-se e use F para embarcar.".into(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recall_route_stays_outside_planet() {
        let mut r = Recall {
            from: [6_000_010.0, 0.0, 0.0],
            to: [0.0, 6_000_010.0, 0.0],
            elapsed: 0.0,
            duration: 30.0,
            top: 6_000_300.0,
            hold: false,
        };
        for step in 0..=100 {
            r.elapsed = step as f64 * 0.3;
            assert!(r.position().length() >= 6_000_009.9);
        }
        assert!(r.position().distance(DVec3::from_array(r.to)) < 0.001);
        for step in 0..=100 {
            r.elapsed = step as f64 * 0.3;
            assert!(
                r.position().length() <= r.top + 0.001,
                "arc climbed above its apex"
            );
        }
    }

    #[test]
    fn scanner_descent_lands_even_if_the_pad_never_streams() {
        let nav = crate::navigation::MothershipNavigationController::new(11778884527487242978);
        let mut game = Game::new(nav.planets()[0].clone(), 11778884527487242978);
        crate::rendering::window::dock_mothership(&mut game);
        game.park_in_orbit();
        game.landing_site = Some(DVec3::new(0.3, 0.5, -0.8).normalize().to_array());
        assert!(game.begin_transfer(true), "descent must start");
        for _ in 0..2000 {
            if let Some(t) = game.transfer.as_mut() {
                t.hold = true; // renderer never sees the pad chunk
            }
            game.step_grounded(crate::core::clock::STEP_S, None);
            if game.transfer.is_none() {
                break;
            }
        }
        assert!(
            game.transfer.is_none(),
            "still in transfer at {:.1} m",
            game.altitude()
        );
        assert!(game.altitude() < 5.0, "stuck at {:.1} m", game.altitude());
    }

    /// Every landable v8 class: build the game, descend from orbit and touch
    /// down. Catches classes whose terrain/spawn/landing logic was never
    /// exercised (magma, pumice, emerged reefs...).
    #[test]
    #[ignore = "slow: one full descent per v8 class (run with --release)"]
    fn every_v8_class_can_be_landed_on() {
        use crate::universe::star_system::StarSystem;
        let mut seen = std::collections::BTreeSet::new();
        let mut failures = Vec::new();
        for s in 0..4000u64 {
            let system = StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x1A4D), 8, false);
            for planet in system.planets {
                let id = planet.class().id;
                if !planet.landable() || !seen.insert(id) {
                    continue;
                }
                let mut game = Game::new(planet, 7);
                crate::rendering::window::dock_mothership(&mut game);
                game.park_in_orbit();
                if !game.begin_transfer(true) {
                    failures.push(format!("{id}: descent refused"));
                    continue;
                }
                for _ in 0..3000 {
                    game.step_grounded(crate::core::clock::STEP_S, None);
                    if game.transfer.is_none() {
                        break;
                    }
                }
                let alt = game.altitude();
                println!("LAND class {id:>2} altitude {alt:.1} {}", game.planet.class().name);
                if game.transfer.is_some() || !(-2.0..5.0).contains(&alt) {
                    failures.push(format!("{id}: stuck at {alt:.1} m"));
                } else if !game.interact() {
                    failures.push(format!("{id}: cannot disembark"));
                }
            }
        }
        assert_eq!(seen.len(), 58, "landable classes seen: {seen:?}");
        assert!(failures.is_empty(), "{failures:#?}");
    }

    #[test]
    fn landing_below_keeps_the_map_marker() {
        let nav = crate::navigation::MothershipNavigationController::new(7);
        let mut game = Game::new(nav.planets()[0].clone(), 7);
        crate::rendering::window::dock_mothership(&mut game);
        game.park_in_orbit();
        game.mode = Mode::Ship;
        game.ship = DVec3::X * (game.planet.radius_m + crate::travel::ORBIT_ALTITUDE_M);
        let marker = DVec3::new(0.2, 0.3, 0.4).normalize().to_array();
        game.landing_site = Some(marker);
        assert!(game.begin_landing_below());
        assert_eq!(
            game.landing_site,
            Some(marker),
            "landing below must not move the marker"
        );
        assert!(game.transfer.as_ref().is_some_and(|t| t.landing));
    }
}
