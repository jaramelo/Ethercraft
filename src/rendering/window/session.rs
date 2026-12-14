//! World lifecycle: new game, resume, planet/system jumps, fluids and mothership persistence.
//! Split out of window.rs; behaviour unchanged.
use super::*;

// edit_under_player removed: mining is now raycast-based through viewport.mine().

/// Walk on the generated planet, board the ship with F, and accelerate through
/// space. `Space` is jump on foot / lifter in the ship. `Left Shift` sprints
/// on foot and sinks in the ship. `Left Control` crouches on foot. `R` mines the
/// block the astronaut is looking at, `Q` places the selected hotbar block on
/// the far side of the block being looked at. `1`..`9` select the hotbar slot.
/// `B` toggles orbit/surface camera. `Esc` exits.
/// Park the mothership behind the spawn, outside both cameras, while keeping
/// its center inside the 26 m boarding radius.
pub(crate) fn dock_mothership(game: &mut Game) {
    let (east, up, north) = game.basis();
    let half_depth =
        crate::voxel::ship_grid::HULL_HALF_CELLS[2] as f64 * crate::voxel::chunk::VOXEL_SIZE_M;
    // Cells are centered around zero. Subtracting half_width placed the
    // astronaut INSIDE the closed hull, making its walls fill the horizon.
    // Park behind the spawn, with ten meters to its nearest wall, so neither
    // the player nor the chase camera starts inside it or facing a solid wall.
    let hull_anchor = game.astronaut - north * (half_depth + 10.0)
        + up * (crate::voxel::ship_grid::HULL_HALF_CELLS[1] as f64
            * crate::voxel::chunk::VOXEL_SIZE_M
            - crate::core::player::PLAYER_TORSO_HEIGHT_M);
    game.mothership = Some(ShipGrid::docked_hull(hull_anchor, (east, up, north)));
}

#[cfg(test)]
mod spawn_tests {
    use super::*;
    #[test]
    pub(super) fn restore_uses_saved_seed_planet_orbit_and_backpack_not_cli_defaults() {
        let nav = crate::navigation::MothershipNavigationController::new(12345);
        let mut game = Game::new(nav.planets()[0].clone(), 12345);
        dock_mothership(&mut game);
        let index = (game.navigation.planets().len() - 1).min(1);
        game.travel_planet(index).unwrap();
        game.inventory.slots[35] = crate::inventory::Stack {
            id: 159,
            count: 3,
            wear: 0,
        };
        let dir = std::env::temp_dir().join(format!(
            "aether-restore-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        crate::mothership_store::write_snapshot(
            &crate::mothership_store::snapshot(&game).unwrap(),
            &dir,
        )
        .unwrap();
        let (restored, _) = try_restore_mothership(Some(&dir), 98765, Some(dir.clone())).unwrap();
        assert_eq!(restored.navigation.galaxy_seed(), 12345);
        assert_eq!(restored.active_planet, index);
        assert_eq!(restored.planet.seed, game.planet.seed);
        assert_eq!(restored.mode, Mode::Mothership);
        assert_eq!(restored.inventory.slots[35].count, 3);
        assert_eq!(restored.astronaut, game.astronaut);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    pub(super) fn mothership_spawn_does_not_enclose_player_or_third_person_camera() {
        let mut game = Game::new(Planet::generate(12345, 0), 12345);
        dock_mothership(&mut game);
        let grid = game.mothership.as_ref().unwrap();
        let (_, up, north) = game.basis();
        for point in [game.astronaut, game.astronaut - north * 7.0 + up * 3.5] {
            assert!(grid.cell_at(grid.to_local(point)).is_none());
        }
        let near_wall = grid.to_world(DVec3::new(0.0, 0.0, (grid.half_sizes[2] + 1) as f64));
        assert!((near_wall - game.astronaut).dot(north) <= -8.9);
        assert!(game.astronaut.distance(grid.hull_center()) < Game::HULL_BOARDING_REACH_M);
    }
}

/// Warp the mothership to a new star system and re-seed the world there,
/// composing game/chunks/viewport as a unit. Crew inventory, health and
/// stamina carry over; the fresh SSTO docks at the new spawn.
pub(super) fn jump_world_to_new_system(
    game: &mut Game,
    chunks: &mut ChunkStreamer,
    viewport: &mut Viewport,
    save_dir: Option<&std::path::Path>,
    sector: crate::universe::galaxy::GalaxyCell,
    world_seed: u64,
) {
    crate::session_save::save(game, save_dir, true);
    game.travel_system(sector);
    *chunks = ChunkStreamer::new(
        world_seed,
        game.planet.seed,
        game.planet.radius_m,
        save_dir.map(PathBuf::from),
    );
    load_fluids(game, save_dir);
    chunks.request(game.stream_position());
    viewport.remesh(chunks, game);
    save_mothership(game, save_dir);
}

/// Create a completely new game with a fresh random universe seed.
/// The planet comes from the new galaxy's origin system. Nothing carries
/// over from the previous world except the preferences.
pub(super) fn new_game_with_seed(
    game: &mut Game,
    chunks: &mut ChunkStreamer,
    viewport: &mut Viewport,
    save_dir: Option<&std::path::Path>,
    new_seed: u64,
) {
    // Create a new Game with the seed (derives planet from its galaxy origin)
    let new_planet =
        crate::navigation::MothershipNavigationController::new(new_seed).planets()[0].clone();
    let mut fresh = crate::game::Game::new(new_planet.clone(), new_seed);
    crate::preferences::Preferences::capture(game, false).apply(&mut fresh);
    // A new universe starts from zero in survival: the previous world's
    // inventory, creative flag, progress and bases stay with that world.
    fresh.inventory.set_creative(false);
    fresh.creative_flying = false;
    fresh.navigation = crate::navigation::MothershipNavigationController::new(new_seed);
    // World is now spawned with the new planet's chunks
    let (positions, batch) = spawn_row_chunks(&new_planet, new_seed);
    let mut new_chunks = ChunkStreamer::new(
        new_seed,
        new_planet.seed,
        new_planet.radius_m,
        save_dir.map(PathBuf::from),
    );
    let mut batch = batch.into_iter();
    let seed_row = [
        (positions[0], batch.next().expect("spawn row chunk 0")),
        (positions[1], batch.next().expect("spawn row chunk 1")),
        (positions[2], batch.next().expect("spawn row chunk 2")),
    ];
    new_chunks.seed(seed_row);
    new_chunks.request(fresh.stream_position());
    // Dock the mothership on the new planet's surface near spawn
    dock_mothership(&mut fresh);
    fresh.park_in_orbit();
    *game = fresh;
    *chunks = new_chunks;
    viewport.remesh(chunks, game);
    save_mothership(game, save_dir);
    eprintln!("[NEW GAME] Novo universo criado com seed {new_seed}");
}

/// Re-seed the world in place from a saved `mothership.ron` (menu "LOAD"),
/// mirroring the startup restore but applied to the live session: fresh game
/// on the snapshot's system (planet 0), hull painted from RON, crew state
/// restored, fresh spawn-row chunks, terrain re-meshed.
pub(super) fn resume_world_from_save(
    game: &mut Game,
    chunks: &mut ChunkStreamer,
    viewport: &mut Viewport,
    save_dir: Option<&std::path::Path>,
    world_seed: u64,
) -> bool {
    let Some(dir) = save_dir else {
        return false;
    };
    let Ok(Some(save)) = crate::mothership_store::load(dir) else {
        return false;
    };
    let sector = crate::universe::galaxy::GalaxyCell {
        x: save.sector[0],
        y: save.sector[1],
        z: save.sector[2],
    };
    let world_seed = save.master_seed.unwrap_or(world_seed);
    let galaxy = crate::universe::galaxy::Galaxy::with_version(world_seed, save.generation_version);
    let system = galaxy
        .system_at(sector)
        .or_else(|| galaxy.system_at(crate::universe::galaxy::GalaxyCell::ORIGIN))
        .expect("saved sector must resolve to a system");
    let index = if save.location.is_none() {
        save.orbit.unwrap_or(save.active_planet)
    } else {
        save.active_planet
    };
    let planet = system.planets[index.min(system.planets.len() - 1)].clone();
    let mut fresh = Game::new(planet, world_seed);
    crate::preferences::Preferences::capture(game, false).apply(&mut fresh);
    dock_mothership(&mut fresh);
    if let Some(grid) = fresh.mothership.as_mut() {
        grid.cells.clear();
        for cell in &save.cells {
            grid.cells.insert(
                [cell.x, cell.y, cell.z],
                Voxel {
                    id: cell.id,
                    orientation: cell.orientation,
                    state_data: cell.state_data,
                },
            );
        }
        grid.fit_bounds();
    }
    let orbit = save.orbit.filter(|index| *index < system.planets.len());
    fresh.navigation = crate::navigation::MothershipNavigationController::new_restored(
        world_seed, sector, system, orbit,
    );
    crate::mothership_store::apply_carried(&mut fresh, &save);
    crate::mothership_store::apply_location(&mut fresh, &save);
    let (positions, batch) = spawn_row_chunks(&fresh.planet, world_seed);
    let mut new_chunks = ChunkStreamer::new(
        world_seed,
        fresh.planet.seed,
        fresh.planet.radius_m,
        save_dir.map(PathBuf::from),
    );
    let mut batch = batch.into_iter();
    let seed_row = [
        (positions[0], batch.next().expect("spawn row chunk 0")),
        (positions[1], batch.next().expect("spawn row chunk 1")),
        (positions[2], batch.next().expect("spawn row chunk 2")),
    ];
    new_chunks.seed(seed_row);
    new_chunks.request(fresh.stream_position());
    *game = fresh;
    *chunks = new_chunks;
    viewport.remesh(chunks, game);
    save_mothership(game, save_dir);
    true
}

/// Compute the same three-chunk seed row used at startup for an arbitrary
/// planet, so a post-jump world has its spawn surface ready immediately.
pub(super) fn load_fluids(game: &mut Game, save_dir: Option<&std::path::Path>) {
    crate::session_save::load_drops(game, save_dir);
    let Some(dir) = save_dir else {
        return;
    };
    let path = dir.join(format!("fluids-{:016x}.ron", game.planet.seed));
    match crate::simulation::fluids::FluidWorld::load(&path) {
        Ok(world) => {
            eprintln!(
                "Fluido carregado: {} unidades em {} células.",
                world.total_volume(),
                world.cells().len()
            );
            game.fluids = world;
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let radial = game.astronaut.normalize_or_zero();
            let surface = game.generator.surface_radius(
                crate::core::math::Vec3d::new(radial.x, radial.y, radial.z),
                game.planet.radius_m,
            );
            let p = radial * (surface + 2.0) + DVec3::new(0.5, 0.5, 0.5);
            let c = (p / crate::voxel::chunk::VOXEL_SIZE_M).floor();
            let _ = game.fluids.insert(
                [c.x as i64, c.y as i64, c.z as i64],
                crate::simulation::fluids::Liquid {
                    kind: crate::simulation::fluids::FluidKind::Brine,
                    volume: 8,
                },
            );
        }
        Err(error) => eprintln!("Fluid save ignored: {error}"),
    }
}

/// Warp the mothership into orbit around a planet of the current system and
/// re-seed the world there. Crew, inventory, health and stamina carry over;
/// the hull is placed in low orbit and the globe takes over the view.
pub(super) fn jump_world_to_planet(
    game: &mut Game,
    chunks: &mut ChunkStreamer,
    viewport: &mut Viewport,
    save_dir: Option<&std::path::Path>,
    planet_index: usize,
    world_seed: u64,
) {
    crate::session_save::save(game, save_dir, true);
    if let Err(error) = game.travel_planet(planet_index) {
        eprintln!("Viagem recusada: {error}");
        return;
    }
    *chunks = ChunkStreamer::new(
        world_seed,
        game.planet.seed,
        game.planet.radius_m,
        save_dir.map(PathBuf::from),
    );
    chunks.request(game.stream_position());
    load_fluids(game, save_dir);
    viewport.remesh(chunks, game);
}

pub(super) fn spawn_row_chunks(planet: &Planet, _world_seed: u64) -> (Vec<ChunkPos>, Vec<ChunkData>) {
    const VOXEL_STEP: f64 = crate::voxel::chunk::VOXEL_SIZE_M;
    let generator = crate::universe::planet::PlanetGenerator::new(planet.seed);
    // Anchor on the solid side of the spawn column (see main::spawn_seed_row).
    let surface_radius = generator.surface_radius(
        crate::core::math::Vec3d::new(1.0, 0.0, 0.0),
        planet.radius_m,
    );
    let solid_voxel = ((surface_radius - VOXEL_STEP) / VOXEL_STEP).floor() as i64;
    let c = crate::voxel::cubesphere::Grid::new(planet.radius_m)
        .chunk(DVec3::X * ((solid_voxel as f64 + 0.5) * VOXEL_STEP));
    let positions = [
        ChunkPos::new(c.x, c.y, c.z - 1),
        c,
        ChunkPos::new(c.x, c.y, c.z + 1),
    ];
    let chunks = crate::voxel::workers::generate_batch(&positions, &generator, planet.radius_m);
    (positions.to_vec(), chunks)
}

/// Encode the current mothership state to `mothership.ron` (full-grid cell
/// snapshot + sector + orbit) whenever the craft is edited. Cheap enough at
/// the frequency of block edits.
pub(crate) fn save_mothership(game: &Game, save_dir: Option<&std::path::Path>) {
    crate::session_save::save(game, save_dir, false);
}

/// Rebuild the session from a saved mothership state: fresh world on the
/// restored sector's planet 0, restored nav (sector + orbit), restored hull
/// cells and a fresh spawn row for the terrain generators.
pub(super) fn try_restore_mothership(
    save_dir: Option<&std::path::Path>,
    world_seed: u64,
    save_dir_clone: Option<PathBuf>,
) -> Option<(Game, ChunkStreamer)> {
    let dir = save_dir?;
    let save = match crate::mothership_store::load(dir) {
        Ok(Some(save)) => save,
        Ok(None) => return None,
        Err(error) => {
            eprintln!("mothership.ron inválido ({error}); usando a nave-mãe de fábrica.");
            return None;
        }
    };
    let sector = crate::universe::galaxy::GalaxyCell {
        x: save.sector[0],
        y: save.sector[1],
        z: save.sector[2],
    };
    let world_seed = save.master_seed.unwrap_or(world_seed);
    let galaxy = crate::universe::galaxy::Galaxy::with_version(world_seed, save.generation_version);
    let system = galaxy
        .system_at(sector)
        .or_else(|| galaxy.system_at(crate::universe::galaxy::GalaxyCell::ORIGIN))
        .expect("saved sector must resolve to a system");
    let index = if save.location.is_none() {
        save.orbit.unwrap_or(save.active_planet)
    } else {
        save.active_planet
    };
    let planet = system.planets[index.min(system.planets.len() - 1)].clone();
    let mut game = Game::new(planet, world_seed);
    dock_mothership(&mut game);
    if let Some(grid) = game.mothership.as_mut() {
        grid.cells.clear();
        for cell in &save.cells {
            grid.cells.insert(
                [cell.x, cell.y, cell.z],
                Voxel {
                    id: cell.id,
                    orientation: cell.orientation,
                    state_data: cell.state_data,
                },
            );
        }
        grid.fit_bounds();
    }
    let orbit = save.orbit.filter(|index| *index < system.planets.len());
    game.navigation = crate::navigation::MothershipNavigationController::new_restored(
        world_seed, sector, system, orbit,
    );
    crate::mothership_store::apply_carried(&mut game, &save);
    crate::mothership_store::apply_location(&mut game, &save);
    let (positions, batch) = spawn_row_chunks(&game.planet, world_seed);
    let mut chunks = ChunkStreamer::new(
        world_seed,
        game.planet.seed,
        game.planet.radius_m,
        save_dir_clone,
    );
    let mut batch = batch.into_iter();
    let seed_row = [
        (positions[0], batch.next().expect("spawn row chunk 0")),
        (positions[1], batch.next().expect("spawn row chunk 1")),
        (positions[2], batch.next().expect("spawn row chunk 2")),
    ];
    chunks.seed(seed_row);
    chunks.request(game.stream_position());
    Some((game, chunks))
}
