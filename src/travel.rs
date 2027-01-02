//! Playable warp + assisted SSTO transfers. Distances stay planet-centered f64;
//! the short ascent/descent is an explicit autopilot, not a physical warp drive.
use crate::{
    game::{FlightPhase, Game, Input, Mode},
    universe::galaxy::GalaxyCell,
    voxel::ship_grid::ShipGrid,
};
use glam::DVec3;
pub const ORBIT_ALTITUDE_M: f64 = 250_000.0;
pub const TRANSFER_S: f64 = 8.0;
/// Ground track covered during an assisted descent/ascent. The SSTO comes in
/// on an arc instead of falling straight down the radial line.
pub const DOWNRANGE_M: f64 = 40_000.0;
/// Fraction of the profile after which a landing waits for local terrain.
const TERMINAL_HOLD: f64 = 0.82;
/// Longest hover waiting for the landing site to stream in. Past this the
/// descent resumes anyway (collision falls back to the analytic generator),
/// so a pad chunk that never arrives can no longer strand the SSTO at ~21 km.
pub const MAX_HOLD_S: f64 = 6.0;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Transfer {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub elapsed: f64,
    pub landing: bool,
    /// Set by the renderer while landing-site chunks are not resident yet.
    #[serde(default)]
    pub hold: bool,
    /// Seconds already spent hovering for terrain; capped by MAX_HOLD_S.
    #[serde(default)]
    pub held_s: f64,
    /// Board the mothership on arrival (the "return and dock" button).
    #[serde(default)]
    pub auto_dock: bool,
    #[serde(default)]
    pub free_orbit: bool,
}

impl Transfer {
    pub fn progress(&self) -> f64 {
        (self.elapsed / TRANSFER_S).clamp(0.0, 1.0)
    }

    /// Flight-plan phase, for the HUD and NAV panel.
    pub fn phase(&self) -> &'static str {
        let t = self.progress();
        if self.landing {
            match () {
                _ if self.hold && t >= TERMINAL_HOLD => {
                    "PAIRANDO · AGUARDANDO MAPA DO LOCAL DE POUSO"
                }
                _ if t < 0.15 => "QUEIMA DE DESÓRBITA",
                _ if t < 0.55 => "REENTRADA ATMOSFÉRICA",
                _ if t < 0.85 => "DESCIDA PROPULSADA",
                _ => "POUSO FINAL",
            }
        } else {
            match () {
                _ if t < 0.20 => "DECOLAGEM VERTICAL",
                _ if t < 0.55 => "GIRO GRAVITACIONAL",
                _ if t < 0.85 => "QUEIMA DE CIRCULARIZAÇÃO",
                _ if self.free_orbit => "ÓRBITA PLANETÁRIA INDEPENDENTE",
                _ => "APROXIMAÇÃO E ACOPLAMENTO À NAVE-MÃE",
            }
        }
    }

    /// Position along the profile: zero vertical speed at touchdown/liftoff,
    /// most of the downrange travel high up (landing) or late (ascent).
    pub fn position_at(&self, t: f64) -> DVec3 {
        let from = DVec3::from_array(self.from);
        let to = DVec3::from_array(self.to);
        let s = t * t * (3.0 - 2.0 * t);
        let (radial, track) = if self.landing {
            (s, 1.0 - (1.0 - t).powi(2))
        } else {
            (s, t * t)
        };
        let r = from.length() + (to.length() - from.length()) * radial;
        slerp(from.normalize(), to.normalize(), track) * r
    }
}

fn slerp(a: DVec3, b: DVec3, t: f64) -> DVec3 {
    let angle = a.dot(b).clamp(-1.0, 1.0).acos();
    if angle < 1e-9 {
        return a;
    }
    let tangent = (b - a * a.dot(b))
        .try_normalize()
        .unwrap_or_else(|| downrange(a));
    (a * (t * angle).cos() + tangent * (t * angle).sin()).normalize()
}

/// Surface-tangent "east" at a radial direction (same convention as fauna).
fn downrange(up: DVec3) -> DVec3 {
    let reference = if up.z.abs() > 0.95 {
        DVec3::X
    } else {
        DVec3::Z
    };
    reference.cross(up).normalize()
}
/// Não existe viagem mais rápida que a luz neste universo.
/// Despertar inicial: Ano 6700, exatamente 1 milênio após a Guerra no Céu (5700).
pub const LIGHT_YEARS_PER_CELL: f64 = 12.0;
pub const CRUISE_SPEED_C: f64 = 0.92;
pub const START_YEAR: f64 = 6700.0;


impl Game {
    /// Compatibility migration: old snapshots sometimes parked the hull on
    /// the surface. Move only the hull (and crew if inside), never the rover
    /// or a player who is already exploring the surface.
    pub fn ensure_mothership_orbit(&mut self) {
        let Some(grid) = self.mothership.as_mut() else {
            return;
        };
        if grid.hull_center().length() - self.planet.radius_m < ORBIT_ALTITUDE_M * 0.5 {
            let radial = grid.hull_center().normalize();
            let delta = radial * (self.planet.radius_m + ORBIT_ALTITUDE_M) - grid.hull_center();
            grid.advance(delta);
            if self.mode == Mode::Mothership {
                self.astronaut += delta;
                self.orbit_view = false;
            }
        }
        let _ = self.navigation.enter_planet_orbit(self.active_planet);
    }
    pub fn travel_planet(
        &mut self,
        index: usize,
    ) -> Result<(), crate::navigation::NavigationError> {
        let planet = self
            .navigation
            .planets()
            .get(index)
            .cloned()
            .ok_or(crate::navigation::NavigationError::UnknownPlanet)?;
        self.leave_planet();
        let mut fresh = Game::new(planet, self.navigation.galaxy_seed());
        std::mem::swap(&mut fresh.inventory, &mut self.inventory);
        std::mem::swap(&mut fresh.navigation, &mut self.navigation);
        fresh.navigation.enter_planet_orbit(index)?;
        fresh.active_planet = index;
        fresh.bed_spawn = self.bed_spawn;
        fresh.harvested = std::mem::take(&mut self.harvested);
        fresh.health = self.health;
        fresh.hunger = self.hunger;
        fresh.stations = self.stations.clone();
        fresh.progress = self.progress.clone();
        fresh.crops = self.crops.clone();
        fresh.livestock = self.livestock.clone();
        fresh.stamina = self.stamina;
        fresh.environment.time_s = self.environment.time_s;
        fresh.environment.daylight = fresh
            .environment
            .daylight_at(fresh.astronaut.to_array());
        fresh.environment.oxygen = self.environment.oxygen;
        fresh.environment.battery = self.environment.battery;
        fresh.environment.dose_msv = self.environment.dose_msv;
        fresh.first_person = self.first_person;
        fresh.camera_front = self.camera_front;
        fresh.creative_flying = self.creative_flying;
        fresh.creative_mobs = self.creative_mobs;
        fresh.demiurge = self.demiurge;
        fresh.fly_speed = self.fly_speed;
        fresh.slab_quarters = self.slab_quarters;
        fresh.build_shape = self.build_shape;
        fresh.manual_track = self.manual_track;
        fresh.controls_open = self.controls_open;
        fresh.death_site = self.death_site;
        fresh.ship_systems = std::mem::take(&mut self.ship_systems);
        fresh.depot = std::mem::take(&mut self.depot);
        fresh.drone = std::mem::take(&mut self.drone);
        fresh.producers = std::mem::take(&mut self.producers);
        fresh.waypoints = std::mem::take(&mut self.waypoints);
        fresh.mark_notes = std::mem::take(&mut self.mark_notes);
        fresh.quarter_bank = std::mem::take(&mut self.quarter_bank);
        fresh.saved_hotbars = std::mem::take(&mut self.saved_hotbars);
        // Settings read Vesper's mute, so they go before she is moved.
        crate::preferences::Preferences::capture(self, false).apply(&mut fresh);
        fresh.chat = std::mem::take(&mut self.chat);
        fresh.party = std::mem::take(&mut self.party);
        fresh.vesper = std::mem::take(&mut self.vesper);
        fresh.radio = std::mem::take(&mut self.radio);
        fresh.bot = self.bot.take();
        fresh.mothership = self.mothership.take();
        fresh.space.helm = self.space.helm;
        fresh.park_in_orbit();
        fresh.finish_arrival(self.space.by_ssto);
        *self = fresh;
        Ok(())
    }
    /// Conta a viagem no calendário e devolve o aviso mostrado ao despertar.
    pub fn record_voyage(&mut self, sector: GalaxyCell) -> String {
        self.leave_planet();
        let (from, to) = (self.progress.last_sector, [sector.x, sector.y, sector.z]);
        // Sem energia para o cruzeiro escolhido, a nave vai no de sempre.
        let cruise = Some(self.progress.memory.time.cruise())
            .filter(|c| c.energy <= self.ship_systems.energy)
            .unwrap_or(crate::relativity::CRUISES[0]);
        self.ship_systems.energy -= cruise.energy;
        let years = cruise.years(crate::relativity::light_years(from, to));
        let aboard = self.cross_time(cruise, from, to, years);
        self.chronicle(format!(
            "Partida para o setor [{}, {}, {}]: {years:.0} anos lá fora, {aboard:.0} a bordo.",
            sector.x, sector.y, sector.z
        ));
        self.progress.last_sector = to;
        format!(
            "Despertar concluído: {years:.0} anos no calendário, {aboard:.0} a bordo. Ano {:.0}.",
            START_YEAR + self.progress.years
        )
    }

    pub fn travel_system(&mut self, sector: GalaxyCell) {
        self.navigation.jump_to_new_stellar_system(sector);
        let _ = self.travel_planet(0);
    }
    /// Park the mothership above the current ground track (fresh worlds start
    /// above the +X spawn; an ascent re-docks above where the SSTO climbed).
    pub fn park_in_orbit(&mut self) {
        let radial = self.position().try_normalize().unwrap_or(DVec3::X);
        self.mode = Mode::Foot; // derive planet frame, not the old ship's frame
        self.astronaut = radial * (self.planet.radius_m + ORBIT_ALTITUDE_M);
        let frame = self.basis();
        let anchor = self.astronaut;
        let grid = self
            .mothership
            .get_or_insert_with(|| ShipGrid::docked_hull(anchor, frame));
        // Preserve cells, including holes and constructions, across all jumps.
        grid.anchor = anchor;
        grid.frame = frame;
        let deck = (-grid.half_sizes[1] + 1) as f64 * crate::voxel::chunk::VOXEL_SIZE_M;
        self.astronaut = grid.to_world(DVec3::new(
            0.5,
            deck + crate::core::player::PLAYER_TORSO_HEIGHT_M,
            0.5,
        ));
        self.ship = grid.to_world(DVec3::new(grid.half_sizes[0] as f64 + 6.0, 0.5, 0.5));
        self.ship_velocity = DVec3::ZERO;
        self.mode = Mode::Mothership;
        self.flight_phase = FlightPhase::Vacuum;
        self.orbit_view = false;
        self.first_person = true;
        self.grounded = true;
        self.vertical_speed = 0.0;
        self.foot_velocity = DVec3::ZERO;
        self.input = Input::default();
        self.transfer = None;
    }
    /// Eight-second assisted transfer. Terrain is prefetched at the landing
    /// target from the first frame, not after reaching the ground.
    pub fn begin_transfer(&mut self, landing: bool) -> bool {
        if landing && !self.planet.landable() {
            self.chat.log.push(
                "Sem superfície sólida acessível: selecione outro planeta no navegador.".into(),
            );
            return false;
        }
        if self.transfer.is_some() {
            return false;
        }
        self.ssto_orbiting = false;
        self.ssto_timewarp = 1.0;
        if landing && self.altitude() < 120.0 {
            return false;
        }
        // A manually flown SSTO may start its return from any altitude.
        // Over deep water the height counts from the sea, not from its floor.
        let p = self.position();
        let above_exterior = p.length()
            - self.generator.exterior_radius(
                crate::core::math::Vec3d::new(p.x, p.y, p.z),
                self.planet.radius_m,
            );
        if !landing && self.mode != Mode::Ship && above_exterior > 120.0 {
            return false;
        }
        let radial = self.position().normalize();
        let surface_at = |d: DVec3| {
            self.generator.exterior_radius(
                crate::core::math::Vec3d::new(d.x, d.y, d.z),
                self.planet.radius_m,
            )
        };
        let from = if landing {
            if self.mode == Mode::Mothership {
                // SSTO leaves from the hangar side of the hull, not its deck.
                self.bay().unwrap_or(self.position())
            } else {
                self.ship
            }
        } else if self.mode == Mode::Ship {
            self.ship
        } else {
            radial * (surface_at(radial) + 1.3)
        };
        // Ground track: the ship advances DOWNRANGE_M along the surface.
        let angle = DOWNRANGE_M / self.planet.radius_m;
        let east = downrange(radial);
        let track = (radial * angle.cos() + east * angle.sin()).normalize();
        let landing_direction = self
            .landing_site
            .map(DVec3::from_array)
            .and_then(|p| p.try_normalize())
            .unwrap_or(track);
        // Never touch down in a sea or lake: slide to the nearest dry ground
        // (a new player used to start 300 m offshore, swimming).
        // A spot the player marked on the map is respected (with a warning).
        let marked = self.landing_site.is_some();
        let landing_direction = if landing {
            match dry_landing(&self.generator, self.planet.radius_m, landing_direction) {
                Some((direction, moved)) if !marked => {
                    eprintln!("[LANDING] water below; moved {moved:.0} m to dry ground");
                    self.vesper.announce(
                        "landing_dry",
                        crate::vesper::Mood::Info,
                        format!("O ponto de pouso era água, então eu desviei {moved:.0} m até terra firme."),
                    );
                    direction
                }
                Some((_, moved)) => {
                    self.vesper.announce(
                        "landing_wet",
                        crate::vesper::Mood::Warn,
                        format!("Isso que você marcou é água. A terra firme mais perto fica a {moved:.0} m, se quiser mudar."),
                    );
                    landing_direction
                }
                None => {
                    let d = landing_direction;
                    if self.generator.liquid_over(crate::core::math::Vec3d::new(d.x, d.y, d.z), self.planet.radius_m).is_some() {
                        self.vesper.announce(
                            "landing_ocean",
                            crate::vesper::Mood::Warn,
                            "Não encontrei terra firme em lugar nenhum desse planeta. Vamos ter que pousar na água... o traje flutua, eu acho.",
                        );
                    }
                    landing_direction
                }
            }
        } else {
            landing_direction
        };
        // Never touch down inside a butte, crystal spire or lava pool.
        let landing_direction = if landing {
            crate::universe::minerals::clear_landing(
                &self.generator,
                self.planet.radius_m,
                landing_direction,
            )
        } else {
            landing_direction
        };
        let to = if landing {
            landing_direction * (surface_at(landing_direction) + 1.3)
        } else if let Some(grid) = &self.mothership {
            // Rendezvous beside the existing hull. Never move the mothership
            // to the SSTO and never board automatically on arrival.
            grid.to_world(DVec3::new(grid.half_sizes[0] as f64 + 12.0, 0.5, 3.0))
        } else {
            track * (self.planet.radius_m + ORBIT_ALTITUDE_M)
        };
        // An empty tank climbs on the cable of the mothership.
        let aloft = self.altitude() > crate::game::space::GUN_FLOOR_M;
        let cost = if landing { crate::craft::DESCENT } else if aloft { 0.0 } else { crate::craft::CLIMB };
        if !landing && !self.inventory.creative && self.ship_systems.craft.fuel < cost {
            self.ship_systems.energy = (self.ship_systems.energy - 15.0).max(0.0);
            self.chat.print("Tanque vazio: a Lázaro-09 puxou a SSTO com 15% da energia dela.");
        }
        self.spend_fuel(cost);
        self.ship = from;
        self.mode = Mode::Ship;
        self.ship_velocity = DVec3::ZERO;
        self.transfer = Some(Transfer {
            from: from.to_array(),
            to: to.to_array(),
            elapsed: 0.0,
            landing,
            hold: false,
            held_s: 0.0,
            auto_dock: false,
            free_orbit: false,
        });
        self.input = Input::default();
        if self.navigation.panel_open() {
            self.navigation.toggle_panel();
        }
        self.inventory_open = false;
        true
    }
    /// One-click return: fly the SSTO to the hull and board it on arrival.
    /// Already alongside the hull, it docks immediately.
    pub fn begin_return_and_dock(&mut self) -> bool {
        if self.transfer.is_some() || self.mode == Mode::Mothership {
            return false;
        }
        if self.navigation.panel_open() {
            self.navigation.toggle_panel();
        }
        // On foot, board the SSTO first (altitude is measured from the seabed
        // under a sea, so a transfer check there is the wrong one).
        if self.mode == Mode::Foot && !self.interact() {
            return false;
        }
        if self.mothership_board_from_orbit() {
            return true;
        }
        if !self.begin_transfer(false) {
            return false;
        }
        if let Some(transfer) = self.transfer.as_mut() {
            transfer.auto_dock = true;
        }
        true
    }

    pub fn tick_transfer(&mut self, dt: f64) -> bool {
        let Some(mut transfer) = self.transfer.take() else {
            return false;
        };
        // Hover in the terminal phase until the landing site is streamed in;
        // never touch down on terrain that is not resident yet.
        let holding = transfer.landing
            && transfer.hold
            && transfer.held_s < MAX_HOLD_S
            && transfer.progress() >= TERMINAL_HOLD;
        if holding {
            transfer.held_s += dt;
        } else {
            transfer.elapsed += dt;
        }
        let t = transfer.progress();
        self.ship = transfer.position_at(t);
        self.astronaut = self.ship;
        if t < 1.0 {
            self.transfer = Some(transfer);
        } else if transfer.landing {
            // The mothership stays in this orbit while the SSTO explores.
            self.flight_phase = FlightPhase::Atmospheric;
            self.orbit_view = false;
            self.ship_velocity = DVec3::ZERO;
            self.arrive_on_surface();
        } else {
            self.leave_planet();
            let _ = self.navigation.enter_planet_orbit(self.active_planet);
            self.mode = Mode::Ship;
            self.flight_phase = FlightPhase::Vacuum;
            self.ship_velocity = DVec3::ZERO;
            if transfer.free_orbit {
                self.ship_velocity = downrange(self.ship.normalize())
                    * (self.planet.surface_gravity_m_s2 * self.planet.radius_m.powi(2)
                        / self.ship.length())
                    .sqrt();
                self.ssto_orbiting = true;
            }
            if transfer.auto_dock {
                self.mothership_board_from_orbit();
            }
        }
        true
    }
    pub fn stream_position(&self) -> DVec3 {
        if let Some(t) = &self.transfer {
            if t.landing {
                return DVec3::from_array(t.to);
            }
        }
        if self.mode != Mode::Foot && self.altitude() > 150.0 {
            // Fast ships stream ahead of themselves: the shell centre leads
            // along the ground track by up to half the stream radius, so the
            // terrain in front loads first instead of a ring around the hull.
            let here = self.position();
            let up = here.normalize();
            let ground_velocity = if self.mode == Mode::Ship {
                self.ship_velocity - up * self.ship_velocity.dot(up)
            } else {
                DVec3::ZERO
            };
            let lead = ground_velocity.length().min(self.stream_radius as f64 * 16.0);
            let d = (here + ground_velocity.normalize_or_zero() * lead).normalize();
            return d
                * (self.generator.exterior_radius(
                    crate::core::math::Vec3d::new(d.x, d.y, d.z),
                    self.planet.radius_m,
                ) + 1.0);
        }
        self.position()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::streamer::ChunkStreamer;

    #[test]
    fn mothership_travels_to_a_moon_and_the_save_points_at_it() {
        // An origin system (new universes are v9) with at least one moon.
        let (seed, moon) = (1..400u64)
            .find_map(|seed| {
                let nav = crate::navigation::MothershipNavigationController::new(seed);
                nav.planets().iter().position(|p| p.moon_of.is_some()).map(|m| (seed, m))
            })
            .expect("some origin system has a moon");
        let nav = crate::navigation::MothershipNavigationController::new(seed);
        let mut game = Game::new(nav.planets()[0].clone(), seed);
        crate::rendering::window::dock_mothership(&mut game);
        game.park_in_orbit();
        let target = game.navigation.planets()[moon].clone();
        game.travel_planet(moon).expect("moon is a valid destination");
        assert_eq!(game.active_planet, moon);
        assert_eq!(game.planet.seed, target.seed);
        assert!(game.navigation.body_label(moon).starts_with("Lua "));
        let dir = std::env::temp_dir().join(format!("aether_moon_{seed}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        crate::mothership_store::save(&game, &dir).unwrap();
        let saved = crate::mothership_store::load(&dir).unwrap().expect("saved");
        assert_eq!(saved.active_planet, moon);
        assert_eq!(saved.generation_version, crate::universe::formation::new_universe_version());
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn off_axis_landing_renders_upright_and_one_click_return_docks_from_any_altitude() {
        let nav = crate::navigation::MothershipNavigationController::new(7);
        let mut game = Game::new(nav.planets()[0].clone(), 7);
        crate::rendering::window::dock_mothership(&mut game);
        game.park_in_orbit();
        let anchor = game.mothership.as_ref().unwrap().anchor;
        for site in [
            DVec3::new(0.40, 0.37, 0.84),
            DVec3::new(-0.6, -0.5, 0.2),
            DVec3::new(0.1, 0.2, -0.97),
        ] {
            let site = site.normalize();
            game.landing_site = Some(site.to_array());
            assert!(game.begin_transfer(true));
            // Still in orbit, the frame must already be the landing site's.
            let frame = game.render_basis();
            assert!(frame.1.distance(site) < 1e-9);
            assert!(frame.0.dot(frame.1).abs() < 1e-9 && frame.2.dot(frame.1).abs() < 1e-9);
            for _ in 0..170 {
                game.tick_transfer(0.05);
            }
            assert!(game.altitude() < 2.0);
            // The reported case: SSTO manually climbed above 120 m.
            game.ship = game.ship.normalize() * (game.ship.length() + 305.0);
            assert!(game.altitude() > 120.0);
            assert!(game.begin_return_and_dock());
            for _ in 0..170 {
                game.tick_transfer(0.05);
            }
            assert_eq!(game.mode, Mode::Mothership);
            assert_eq!(game.mothership.as_ref().unwrap().anchor, anchor);
        }
    }

    #[test]
    fn selected_landing_site_and_explicit_docking_keep_mothership_in_orbit() {
        let nav = crate::navigation::MothershipNavigationController::new(7);
        let mut game = Game::new(nav.planets()[0].clone(), 7);
        crate::rendering::window::dock_mothership(&mut game);
        game.park_in_orbit();
        let anchor = game.mothership.as_ref().unwrap().anchor;
        // Opposite hemisphere exercises the antipodal spherical path.
        game.landing_site = Some((-DVec3::X).to_array());
        assert!(game.begin_transfer(true));
        let transfer = game.transfer.as_ref().unwrap();
        assert!(
            DVec3::from_array(transfer.to)
                .normalize()
                .distance(-DVec3::X)
                < 1e-9
        );
        for _ in 0..170 {
            game.tick_transfer(0.05);
            assert!(game.ship.is_finite());
        }
        assert_eq!(game.mothership.as_ref().unwrap().anchor, anchor);
        assert!(!game.mothership_board_from_orbit());
        assert!(game.begin_transfer(false));
        for _ in 0..170 {
            game.tick_transfer(0.05);
        }
        assert_eq!(game.mode, Mode::Ship);
        assert_eq!(game.mothership.as_ref().unwrap().anchor, anchor);
        assert!(game.mothership_board_from_orbit());
        assert_eq!(game.mode, Mode::Mothership);
        assert!(!game.orbit_view);
        for _ in 0..200 {
            game.step(0.05);
        }
        assert_eq!(game.mothership.as_ref().unwrap().anchor, anchor);
        let before = game.mothership.as_ref().unwrap().to_local(game.astronaut);
        game.input.right = true;
        for _ in 0..30 {
            game.step(0.05);
        }
        let after = game.mothership.as_ref().unwrap().to_local(game.astronaut);
        assert!(
            (after.y - before.y).abs() < 0.1,
            "strafe must not move vertically in the rotated hull frame"
        );
        assert!((after.x - before.x).abs() > 0.5);
    }
    #[test]
    fn system_warp_preserves_creative_loadout_and_seed_identity() {
        let nav = crate::navigation::MothershipNavigationController::new(42);
        let mut game = Game::new(nav.planets()[0].clone(), 42);
        crate::rendering::window::dock_mothership(&mut game);
        game.inventory.set_creative(true);
        game.inventory.equip_creative(159);
        if let Some(sector) = game.navigation.galaxy_neighbors().first().copied() {
            game.travel_system(sector);
            assert_eq!(game.navigation.sector(), sector);
            assert_eq!(game.planet.seed, game.navigation.planets()[0].seed);
            assert_eq!(game.inventory.slots[0].id, 159);
            assert!(game.inventory.creative);
            assert_eq!(game.navigation.galaxy_seed(), 42);
        }
    }
    #[test]
    fn ruin_markers_land_in_a_clearing_instead_of_the_walls() {
        let planet = crate::universe::planet::Planet::generate(4242, 0);
        let game = Game::new(planet.clone(), 4242);
        let radius = planet.radius_m;
        let near = DVec3::X * radius;
        let (site, _, _) = crate::universe::ruins::nearest_info(&game.generator, radius, near, 8)
            .expect("scenic planet has ruins");
        let target = DVec3::from_array(game.landing_marker(site));
        assert!(
            target.angle_between(site.normalize()) * radius > 10.0,
            "the SSTO must not land on the ruin centre"
        );
        let column = game.generator.column(
            crate::core::math::Vec3d::new(target.x, target.y, target.z),
            radius,
        );
        assert!(column
            .water_level()
            .map_or(true, |level| level <= column.ground()));
    }

    #[test]
    fn ssto_profile_arcs_downrange_holds_for_terrain_and_redocks_overhead() {
        let nav = crate::navigation::MothershipNavigationController::new(7);
        let mut game = Game::new(nav.planets()[0].clone(), 7);
        crate::rendering::window::dock_mothership(&mut game);
        game.travel_planet(0).unwrap();
        assert!(game.begin_transfer(true));
        let t = game.transfer.clone().unwrap();
        // Continuous endpoints and a real ground track, not a radial drop.
        assert!(t.position_at(0.0).distance(DVec3::from_array(t.from)) < 1e-3);
        assert!(t.position_at(1.0).distance(DVec3::from_array(t.to)) < 1e-3);
        let track = DVec3::from_array(t.from)
            .normalize()
            .angle_between(DVec3::from_array(t.to).normalize());
        // Downrange, or slid to the nearest dry ground (anywhere on the
        // planet) when the downrange point is water.
        assert!(track > 0.0, "a real ground track");
        let to = DVec3::from_array(t.to).normalize();
        assert!(game.generator.liquid_over(crate::core::math::Vec3d::new(to.x, to.y, to.z), game.planet.radius_m).is_none(), "default landing is on dry ground");
        // Zero vertical speed at touchdown.
        let r = |x: f64| t.position_at(x).length();
        assert!((r(1.0) - r(0.999)).abs() < 1.0);
        // Terrain hold: terminal phase does not advance while flagged.
        for _ in 0..400 {
            if let Some(tr) = game.transfer.as_mut() {
                if tr.held_s >= MAX_HOLD_S {
                    break;
                }
                tr.hold = true;
                if tr.held_s > 0.0 && tr.held_s < 1.0 {
                    // Inside the hold window the descent must be frozen.
                    assert!(tr.progress() < 0.9 && tr.phase().contains("PAIRANDO"));
                }
            }
            game.tick_transfer(0.05);
        }
        // The hold is bounded: the SSTO never hovers forever at ~21 km.
        let held = game.transfer.as_ref().expect("still descending");
        assert!(held.held_s >= MAX_HOLD_S, "hold must time out");
        game.transfer.as_mut().unwrap().hold = false;
        for _ in 0..60 {
            game.tick_transfer(0.05);
        }
        assert!(game.altitude() < 2.0);
        assert!(game.interact());
        let ground = game.position().normalize();
        assert!(game.begin_transfer(false));
        for _ in 0..170 {
            game.tick_transfer(0.05);
        }
        assert_eq!(game.mode, Mode::Ship);
        assert!(game.mothership_board_from_orbit());
        assert_eq!(game.mode, Mode::Mothership);
        // Explicit docking enters the original hull, not a relocated one.
        let above = game.position().normalize();
        assert!(above.angle_between(ground) * game.planet.radius_m < DOWNRANGE_M * 1.2);
        assert!(game.altitude() > ORBIT_ALTITUDE_M * 0.9);
    }

    #[test]
    fn landing_from_orbit_descends_to_surface() {
        let nav = crate::navigation::MothershipNavigationController::new(12345);
        let mut game = Game::new(nav.planets()[0].clone(), 12345);
        crate::rendering::window::dock_mothership(&mut game);
        game.mothership
            .as_mut()
            .unwrap()
            .set_cell([12, 0, 0], crate::voxel::block::Voxel::AIR);
        game.mode = Mode::Ship;
        game.grounded = false;
        // Simulate the boots state: the ship is parked in orbit.
        game.ship = game.ship.normalize() * (game.ship.length() + ORBIT_ALTITUDE_M);
        let _chunks = ChunkStreamer::new(17, game.planet.seed, game.planet.radius_m, None);
        assert!(
            game.altitude() > 120.0,
            "test premise: ship must be in orbit, got {:.0}",
            game.altitude()
        );
        assert!(game.begin_transfer(true));
        for _ in 0..600 {
            game.tick_transfer(0.05);
        }
        assert!(
            game.altitude() < 2.0,
            "SSTO must descend to ~1.3 m of altitude, got {:.1}",
            game.altitude()
        );
        assert!(game.interact(), "pressing F must land the astronaut");
        assert_eq!(game.mode, Mode::Foot);
    }

    #[test]
    fn travel_keeps_depot_markers_settings_and_bot() {
        let nav = crate::navigation::MothershipNavigationController::new(12345);
        let mut game = Game::new(nav.planets()[0].clone(), 12345);
        crate::rendering::window::dock_mothership(&mut game);
        game.depot.items.insert(1, 500);
        game.waypoints.push((7, [1.0, 2.0, 3.0]));
        game.ship_systems.energy = 41.0;
        game.producers.insert(
            (7, crate::voxel::chunk::ChunkPos::new(0, 0, 0), [1, 2, 3]),
            9.0,
        );
        game.volume = 0.25;
        game.look_sensitivity = 1.7;
        game.drone.mark = 3;
        game.vesper.muted = true;
        game.environment.oxygen = 33.0;
        game.set_bot(true);
        game.travel_planet(0).unwrap();
        assert_eq!(game.depot.items.get(&1), Some(&500));
        assert_eq!((game.waypoints.len(), game.drone.mark), (1, 3));
        assert_eq!(game.ship_systems.energy, 41.0);
        assert_eq!(game.producers.len(), 1);
        assert_eq!((game.volume, game.look_sensitivity), (0.25, 1.7));
        assert!(game.vesper.muted && game.bot.is_some());
        assert_eq!(game.environment.oxygen, 33.0);
    }

    #[test]
    fn round_trip_keeps_items_hull_and_visits_correct_planet() {
        let nav = crate::navigation::MothershipNavigationController::new(12345);
        let mut game = Game::new(nav.planets()[0].clone(), 12345);
        crate::rendering::window::dock_mothership(&mut game);
        game.mothership
            .as_mut()
            .unwrap()
            .set_cell([12, 0, 0], crate::voxel::block::Voxel::AIR);
        let count = game.inventory.slots[0].count;
        let index = (game.navigation.planets().len() - 1).min(1);
        let seed = game.navigation.planets()[index].seed;
        game.travel_planet(index).unwrap();
        assert_eq!(game.planet.seed, seed);
        assert_eq!(game.active_planet, index);
        assert!(!game.mothership.as_ref().unwrap().is_solid([12, 0, 0]));
        assert!(game.begin_transfer(true));
        for _ in 0..170 {
            game.tick_transfer(0.05);
        }
        assert!(game.altitude() < 2.0);
        assert!(game.interact()); // get out of the SSTO
        assert_eq!(game.mode, Mode::Foot);
        assert!(game.begin_transfer(false));
        for _ in 0..170 {
            game.tick_transfer(0.05);
        }
        assert_eq!(game.mode, Mode::Ship);
        assert!(game.mothership_board_from_orbit());
        assert_eq!(game.mode, Mode::Mothership);
        assert_eq!(game.inventory.slots[0].count, count);
        assert!(!game.mothership.as_ref().unwrap().is_solid([12, 0, 0]));
    }
}

/// The nearest dry landing direction to `dir` (rings out to 51 km), with the
/// distance moved; `None` when the spot is already dry or no land is near.
pub fn dry_landing(generator: &crate::universe::planet::PlanetGenerator, radius: f64, dir: glam::DVec3) -> Option<(glam::DVec3, f64)> {
    use crate::core::math::Vec3d;
    let wet = |d: glam::DVec3| generator.liquid_over(Vec3d::new(d.x, d.y, d.z), radius).is_some();
    if !wet(dir) {
        return None;
    }
    let side = dir.cross(if dir.z.abs() > 0.95 { glam::DVec3::X } else { glam::DVec3::Z }).normalize();
    let other = dir.cross(side);
    // Ocean worlds can be mostly water: search out to ~51 km, with denser
    // rings further out so small islands are not missed.
    for distance in [50.0, 100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0, 12800.0, 25600.0, 51200.0_f64] {
        let samples = ((distance / 120.0) as usize).clamp(24, 512);
        for k in 0..samples {
            let a = k as f64 * std::f64::consts::TAU / samples as f64;
            let d = (dir + (side * a.cos() + other * a.sin()) * (distance / radius)).normalize();
            if !wet(d) {
                // A little further inland so the pad is not on the beach line.
                let inland = (dir + (side * a.cos() + other * a.sin()) * ((distance + 20.0) / radius)).normalize();
                let pick = if wet(inland) { d } else { inland };
                return Some((pick, distance));
            }
        }
    }
    // Mostly-ocean world: the dry point nearest to the target anywhere on the
    // planet (a 4096-point Fibonacci sphere), so islands are found too.
    let n = 4096;
    let golden = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
    let best = (0..n)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f64 + 0.5) / n as f64;
            let r = (1.0 - y * y).sqrt();
            let a = golden * i as f64;
            glam::DVec3::new(r * a.cos(), y, r * a.sin())
        })
        .filter(|d| !wet(*d))
        .max_by(|a, b| a.dot(dir).total_cmp(&b.dot(dir)));
    match best {
        Some(d) => {
            let moved = dir.angle_between(d) * radius;
            eprintln!("[LANDING] no dry ground within 51 km; nearest island at {moved:.0} m");
            Some((d, moved))
        }
        None => {
            eprintln!("[LANDING] ocean world: no dry ground anywhere");
            None
        }
    }
}

