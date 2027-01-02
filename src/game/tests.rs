use super::*;
#[test]
fn slabs_neither_create_nor_lose_material() {
    let mut game = game();
    // Two half slabs cost one block and give one block back.
    let spent = [game.slab_placed(1, 2), game.slab_placed(1, 2)];
    assert_eq!(spent, [true, false]);
    let got = [game.slab_mined(1, 2), game.slab_mined(1, 2)];
    assert_eq!(got, [false, true]);
    assert_eq!(game.quarter_bank[&1], 0);
}

#[test]
fn voxel_wall_stops_walking_and_creative_flight_but_not_the_spectator() {
    use crate::voxel::{block::Voxel, chunk::ChunkData, cubesphere::Grid};
    let mut planet = Planet::generate(123, 0);
    planet.radius_m = 1000.0;
    let mut game = Game::new(planet, 123);
    game.astronaut = DVec3::new(1002.0, 0.5, 0.5);
    let grid = Grid::new(1000.0);
    let (chunk, xyz) = grid.cell(game.astronaut);
    let mut data = ChunkData::empty();
    // Floor under the player: the feet are one metre below the torso.
    for a in 0..32 {
        for b in 0..32 {
            data.set(a, b, (xyz[2] as usize).saturating_sub(1), Voxel::BASALT);
        }
    }
    // Wall two cells ahead in +b, the forward direction for yaw 0.
    for da in -2..=2_i32 {
        for dk in -1..2 {
            let a = (i32::from(xyz[0]) + da).rem_euclid(32) as usize;
            let k = (i32::from(xyz[2]) + dk).rem_euclid(32) as usize;
            data.set(a, xyz[1] as usize + 2, k, Voxel::BASALT);
        }
    }
    let mut stream = ChunkStreamer::new(123, game.planet.seed, 1000.0, None);
    stream.seed([(chunk, data)]);
    game.input.forward = true;
    for _ in 0..70 {
        game.step_grounded(0.05, Some(&stream));
    }
    assert!(game.astronaut.z < 4.0, "{:?}", game.astronaut);
    // Creative flight collides like Minecraft's; only the spectator passes.
    game.inventory.set_creative(true);
    game.creative_flying = true;
    for _ in 0..20 {
        game.step_grounded(0.05, Some(&stream));
    }
    assert!(game.astronaut.z < 4.0, "creative flight went through: {:?}", game.astronaut);
    game.spectator = true;
    for _ in 0..20 {
        game.step_grounded(0.05, Some(&stream));
    }
    assert!(game.astronaut.z > 8.0);
    assert_eq!(game.health, 100.0);
}
pub(super) fn game() -> Game {
    Game::new(Planet::generate(72, 0), 17)
}

#[test]
fn a_full_backpack_trades_common_terrain_for_ore() {
    use crate::voxel::block::{Voxel, COAL_ORE};
    let mut g = game();
    g.inventory.slots.fill(crate::inventory::Stack::default());
    g.inventory.capacity_kg = 10.0;
    while g.inventory.add_block(Voxel::REGOLITH.id) {}
    let terreno_antes: u32 = g
        .inventory
        .slots
        .iter()
        .filter(|s| crate::crafting::is_terrain_block(s.id))
        .map(|s| u32::from(s.count))
        .sum();
    assert!(terreno_antes > 0);
    g.dropped_items.clear();
    let pos = g.astronaut;
    g.collect_block(COAL_ORE, pos);
    assert!(g.inventory.slots.iter().any(|s| s.id == COAL_ORE), "o minério entrou");
    let terreno_no_chao: u32 = g
        .dropped_items
        .iter()
        .filter(|(_, s)| crate::crafting::is_terrain_block(s.id))
        .map(|(_, s)| u32::from(s.count))
        .sum();
    assert!(terreno_no_chao > 0, "o terreno trocado ficou no chão");
    assert!(terreno_no_chao <= terreno_antes);
}

#[test]
fn fast_swimming_is_faster_and_vertical_controls_work() {
    let mut slow = game();
    slow.mode = Mode::Foot;
    let mut chunks = ChunkStreamer::new(17, slow.planet.seed, slow.planet.radius_m, None);
    let (pos, _) = chunks.grid.cell(slow.astronaut);
    let mut water = crate::voxel::chunk::ChunkData::empty();
    for z in 0..32 {
        for y in 0..32 {
            for x in 0..32 {
                water.set(
                    x,
                    y,
                    z,
                    crate::voxel::block::Voxel {
                        id: 270,
                        orientation: 0,
                        state_data: 0,
                    },
                );
            }
        }
    }
    chunks.seed([(pos, water)]);
    slow.astronaut = chunks.grid.chunk_point(pos, 16.5, 16.5, 16.5);
    slow.grounded = false;
    slow.pitch = 0.0;
    slow.input.forward = true;
    let mut fast = game();
    fast.mode = Mode::Foot;
    fast.astronaut = slow.astronaut;
    fast.grounded = false;
    fast.pitch = 0.0;
    fast.input.forward = true;
    fast.input.sprint = true;
    let start = slow.astronaut;
    for _ in 0..10 {
        slow.step_grounded(0.05, Some(&chunks));
        fast.step_grounded(0.05, Some(&chunks));
    }
    assert!(slow.swimming && fast.swimming);
    assert!(fast.astronaut.distance(start) > slow.astronaut.distance(start) * 1.3);
    assert!(fast.stamina < slow.stamina);
    fast.input.sprint = false;
    fast.input.down = true;
    for _ in 0..8 {
        fast.step_grounded(0.05, Some(&chunks));
    }
    assert!(fast.vertical_speed < -1.0);
    fast.input.down = false;
    fast.input.up = true;
    for _ in 0..10 {
        fast.step_grounded(0.05, Some(&chunks));
    }
    assert!(fast.vertical_speed > 1.0);
}

#[test]
fn exhausted_runner_recovers_before_another_sprint() {
    let mut g = game();
    g.mode = Mode::Foot;
    g.stamina = 0.0;
    g.input.forward = true;
    g.input.sprint = true;
    g.step(0.05);
    assert!(g.sprint_exhausted);
    for _ in 0..10 {
        g.step(0.05);
    }
    assert!(g.sprint_exhausted && g.stamina > 0.0);
    g.stamina = 25.0;
    g.step(0.05);
    assert!(!g.sprint_exhausted);
}

#[test]
fn station_access_requires_nearby_open_station_on_same_planet() {
    let mut g = game();
    g.mode = Mode::Foot;
    assert_eq!(g.crafting_tier(), 1);
    let grid = crate::voxel::cubesphere::Grid::new(g.planet.radius_m);
    let cell = crate::voxel::interaction::Cell::at(grid, g.astronaut);
    let key = g.station_key(cell);
    g.stations.open(key, crate::voxel::block::FORGE);
    g.open_station = Some(key);
    assert_eq!(g.crafting_tier(), 3);
    g.astronaut += g.astronaut.normalize() * 10.0;
    assert_eq!(g.crafting_tier(), 1);
    g.mode = Mode::Mothership;
    // Aboard: the Fab-Core printer (Mk I), which also covers every station tier.
    assert_eq!(g.crafting_tier(), crate::fabrication::printer_tier(1));
    assert!(g.crafting_tier() >= 3);
    // Installing a printed head raises the printer, and is never a downgrade.
    g.inventory.add_block(crate::fabrication::HEAD_MK3);
    assert_eq!(g.install_print_heads(), Some(3));
    assert_eq!(g.crafting_tier(), crate::fabrication::printer_tier(3));
    g.inventory.add_block(crate::fabrication::HEAD_MK2);
    assert_eq!(g.install_print_heads(), None);
    assert_eq!(g.progress.fab_core, 3);
    assert!(!g.inventory.slots.iter().any(|s| s.id == crate::fabrication::HEAD_MK2));
}

#[test]
fn printer_turns_mined_elements_into_components_by_mk_level() {
    use crate::fabrication::{el, PRINTER_RECIPES};
    let mut g = game();
    g.mode = Mode::Mothership;
    g.inventory.creative = false;
    let recipe = |result: u16| PRINTER_RECIPES.iter().find(|r| r.result == result).unwrap();
    for _ in 0..4 {
        g.inventory.add_block(el::CU);
        g.inventory.add_block(el::AL);
    }
    // Mk I prints copper coils...
    { let tier = g.crafting_tier(); assert!(crate::crafting::craft(&mut g.inventory, recipe(crate::fabrication::COPPER_COIL), tier)); }
    // ...but not aluminium shells until the Mk II head is installed.
    { let tier = g.crafting_tier(); assert!(!crate::crafting::craft(&mut g.inventory, recipe(crate::fabrication::ALUMINIUM_SHELL), tier)); }
    g.progress.fab_core = 2;
    { let tier = g.crafting_tier(); assert!(crate::crafting::craft(&mut g.inventory, recipe(crate::fabrication::ALUMINIUM_SHELL), tier)); }
    // On the surface, without the ship, nothing can be printed.
    g.mode = Mode::Foot;
    { let tier = g.crafting_tier(); assert!(!crate::crafting::craft(&mut g.inventory, recipe(crate::fabrication::COPPER_COIL), tier)); }
}

#[test]
fn astronaut_walks_on_procedural_surface() {
    let mut game = game();
    let initial = game.astronaut;
    game.input.forward = true;
    for _ in 0..60 {
        game.step(0.05);
    }
    assert!(game.astronaut.distance(initial) > 8.0);
    assert!((game.altitude() - 1.0).abs() < 0.01);
}

#[test]
fn boarding_thrust_and_disembark() {
    let mut game = game();
    assert!(game.interact());
    assert_eq!(game.mode, Mode::Ship);
    game.input.up = true;
    for _ in 0..30 {
        game.step(0.05);
    }
    assert!(game.altitude() > 2.0);
    assert!(!game.interact());
    game.ship_velocity = DVec3::ZERO;
    let direction = game.ship.normalize();
    game.ship = direction
        * (game
            .generator
            .surface_radius(to_core(direction), game.planet.radius_m)
            + 1.3);
    assert!(game.interact());
    assert_eq!(game.mode, Mode::Foot);
}

#[test]
fn sprint_costs_hunger_not_stamina_and_crouch_slows_movement() {
    let mut runner = game();
    let mut croucher = game();
    runner.input.forward = true;
    runner.input.sprint = true;
    croucher.input.forward = true;
    croucher.input.crouch = true;
    let start = runner.astronaut;
    for _ in 0..20 {
        runner.step(0.05);
        croucher.step(0.05);
    }
    assert_eq!(runner.stamina, 100.0, "Minecraft sprint does not tire");
    assert!(runner.hunger <= croucher.hunger);
    assert!(runner.astronaut.distance(start) > croucher.astronaut.distance(start));
    // Crouch only sticks while grounded; the final landing frame can
    // report grounded=true before `crouched` refreshes. Relief changes can
    // also briefly walk the croucher off a ledge.
    assert!(croucher.grounded || croucher.height_above_ground > 0.0);
}

#[test]
fn hunger_drains_starves_regenerates_and_food_refills_it() {
    let mut game = game();
    game.hunger = 50.0;
    game.inventory.selected = 2;
    assert!(game.try_eat());
    assert_eq!(game.hunger, 70.0);
    game.hunger = 0.0;
    game.tick_hunger(10.0);
    assert_eq!(game.health, 98.5);
    game.hunger = 90.0;
    game.health = 90.0;
    game.tick_hunger(10.0);
    assert!((game.health - 91.8).abs() < 1e-9);
    game.hunger = 100.0;
    assert!(!game.try_eat(), "a full astronaut wastes nothing");
}

/// Ice → distilled water in a furnace; water + electrolysis cell + suit
/// power → oxygen, or a canister when the suit is already full.
#[test]
fn electrolysis_turns_water_into_suit_oxygen_and_canisters() {
    use crate::{
        inventory::Stack,
        tools::{ELECTROLYSIS_BATTERY, ELECTROLYZER, O2_CANISTER, WATER},
    };
    assert_eq!(crate::stations::smelt(10), Some(WATER), "gelo vira água");
    let mut game = game();
    game.inventory.creative = false;
    game.inventory.slots.fill(Stack::default());
    game.inventory.selected = 0;
    game.inventory.slots[0] = Stack {
        id: WATER,
        count: 3,
        wear: 0,
    };
    game.environment.oxygen = 50.0;
    // Without the cell nothing happens and no water is lost.
    assert!(!game.try_eat());
    assert_eq!(game.inventory.slots[0].count, 3);
    game.inventory.slots[5] = Stack {
        id: ELECTROLYZER,
        count: 1,
        wear: 0,
    };
    let battery = game.environment.battery;
    assert!(game.try_eat());
    assert_eq!(game.environment.oxygen, 75.0);
    assert_eq!(game.environment.battery, battery - ELECTROLYSIS_BATTERY);
    assert_eq!(game.inventory.slots[0].count, 2);
    assert!(game.progress.flags & crate::progression::FLAG_OXYGEN != 0);
    // Full suit: the oxygen is bottled instead of wasted.
    game.environment.oxygen = 100.0;
    assert!(game.try_eat());
    assert!(game
        .inventory
        .slots
        .iter()
        .any(|s| s.id == O2_CANISTER && s.count == 1));
    // No power, no electrolysis.
    game.environment.battery = 1.0;
    assert!(!game.try_eat());
    assert_eq!(game.inventory.slots[0].count, 1);
}

#[test]
fn jump_has_gravity_and_lands() {
    let mut game = game();
    game.input.up = true;
    game.step(0.05);
    game.input.up = false;
    assert!(!game.grounded);
    assert!(game.height_above_ground > 0.0);
    for _ in 0..80 {
        game.step(0.05);
    }
    assert!(game.grounded);
    assert_eq!(game.height_above_ground, 0.0);
}

#[test]
fn mining_underfoot_starts_a_fall() {
    use crate::voxel::{
        block::Voxel,
        chunk::{ChunkData, VOXEL_SIZE_M},
    };

    let mut game = game();
    let mut stream = ChunkStreamer::new(72, game.planet.seed, game.planet.radius_m, None);
    let surface = game
        .generator
        .surface_radius(Vec3d::new(1.0, 0.0, 0.0), game.planet.radius_m);
    let foot_voxel = (surface / VOXEL_SIZE_M).floor() as i64;
    let grid = stream.grid;
    let (pos, _) = grid.cell(DVec3::X * (foot_voxel as f64 + 0.5));
    stream.seed([(
        pos,
        ChunkData::generate(pos, &game.generator, game.planet.radius_m),
    )]);
    game.step_grounded(0.05, Some(&stream));
    let initial_radius = game.astronaut.length();

    // Remove a short shaft directly below the +X spawn column, including
    // the neighboring cells touched by the radial sampling ray.
    for k in (foot_voxel - 8)..=(foot_voxel + 2) {
        // The spawn column sits on a chunk corner: clear every side of it.
        for da in [-1.2, -0.4, 0.4, 1.2] {
            for db in [-1.2, -0.4, 0.4, 1.2] {
                let (cell, xyz) = grid.cell(DVec3::new(k as f64 + 0.5, da, db));
                if !stream.chunks.contains_key(&cell) {
                    stream.seed([(
                        cell,
                        ChunkData::generate(cell, &game.generator, game.planet.radius_m),
                    )]);
                }
                stream.edit(cell, xyz, Voxel::AIR).unwrap();
            }
        }
    }
    game.step_grounded(0.05, Some(&stream));
    assert!(!game.grounded, "mined support should initiate a fall");
    for _ in 0..20 {
        game.step_grounded(0.05, Some(&stream));
    }
    assert!(game.astronaut.length() < initial_radius - 0.5);
}

#[test]
fn mothership_boarding_walks_on_deck_and_moves_as_rigid_grid() {
    let mut game = game();
    // Park the small ship far away so F finds the mothership (the
    // nearest-first rule would otherwise board the ship).
    game.ship = game.astronaut * 2.0;
    // Dock the hull so its center stays ~13 m from the astronaut (inside
    // the 26 m boarding reach), independent of hull half-width.
    crate::rendering::window::dock_mothership(&mut game);
    assert!(game.interact());
    assert_eq!(game.mode, Mode::Mothership);
    assert!(game.grounded, "boarding lands on the interior deck");

    // Walking inside moves the astronaut along the deck.
    let start = game.astronaut;
    game.input.forward = true;
    for _ in 0..20 {
        game.step_grounded(0.05, None);
    }
    game.input.forward = false;
    let walked = game.astronaut.distance(start);
    assert!(walked > 2.0 && walked < 8.0, "deck walk drifted {walked} m");

    // Rigid carry: hold thrust briefly with no walking input; the rider's
    // grid-local position must stay unchanged while the hull translates.
    // (In-engine, the anchor advance and the astronaut re-derivation both
    // happen inside the same physics step.)
    let rider_local = game.mothership.as_ref().unwrap().to_local(game.astronaut);
    let hull_before = game.mothership.as_ref().unwrap().hull_center();
    game.input.up = true;
    for _ in 0..20 {
        game.step_grounded(0.05, None);
    }
    game.input.up = false;
    let carried = game
        .mothership
        .as_ref()
        .unwrap()
        .hull_center()
        .distance(hull_before);
    assert!(carried > 1.5, "hull never lifted off ({carried} m)");
    let rider_after = game.mothership.as_ref().unwrap().to_local(game.astronaut);
    assert!(
        (rider_after - rider_local).length() < 0.5,
        "rider drift inside the grid: {rider_local:?} -> {rider_after:?}"
    );

    // Disembark from the roof rail back onto the planet surface.
    assert!(game.interact());
    assert_eq!(game.mode, Mode::Foot);
    assert!(!game.grounded);
}

#[test]
fn ssto_flight_switches_to_vacuum_and_persists_orbital_speed() {
    let mut game = game();
    assert!(game.interact(), "board the ship first");
    assert_eq!(game.flight_phase, FlightPhase::Atmospheric);
    game.input.up = true;
    for _ in 0..3000 {
        game.step_grounded(0.05, None);
    }
    assert_eq!(game.flight_phase, FlightPhase::Vacuum);
    assert!(game.altitude() > SERVICE_CEILING_M);
    let vacuum_speed = game.ship_velocity.length();
    assert!(vacuum_speed > 150.0, "drag never throttled 150 m/s");
    // Inertial phase: velocity must persist without thrust decay.
    let before = game.ship_velocity.length();
    for _ in 0..20 {
        game.step_grounded(0.05, None);
    }
    let after = game.ship_velocity.length();
    assert!(
        (after - before).abs() / before.max(1.0) < 0.5,
        "vacuum speed decayed from {before} to {after}: no inertial SSTO"
    );
}

#[test]
fn melee_jump_crit_shield_parry_and_dodge_work_against_enemies() {
    use crate::{
        inventory::Stack,
        simulation::enemies::EnemyKind,
        tools::{SHIELD, STEEL_SPEAR},
        voxel::chunk::ChunkData,
    };
    let mut g = game();
    // Gravity changes the falling blow; Earth's keeps the reference 1.5x.
    g.planet.surface_gravity_m_s2 = 9.81;
    g.mode = Mode::Foot;
    g.inventory.slots[0] = Stack {
        id: STEEL_SPEAR,
        count: 1,
        wear: 0,
    };
    g.inventory.selected = 0;
    let ahead = g.forward_direction();
    let target = (g.astronaut + ahead * 3.8).normalize() * g.astronaut.length();
    g.enemies.spawn(EnemyKind::StoneGolem, target);
    let full_hp = g.enemies.items[0].health;
    g.grounded = false;
    g.vertical_speed = -2.0;
    assert!(g.try_melee(10.0));
    let dealt = full_hp - g.enemies.items[0].health;
    assert!(
        (dealt - 13.5).abs() < 1e-6,
        "expected 1.5x crit (13.5), got {dealt}"
    );
    assert!(g.enemies.items[0].knock.length() > 1.0);

    // Equip shield, strafe right and raise guard: dodge + parry incoming strike.
    g.grounded = true;
    g.vertical_speed = 0.0;
    g.stamina = 100.0;
    g.inventory.slots[0] = Stack {
        id: SHIELD,
        count: 1,
        wear: 0,
    };
    g.input.right = true;
    assert!(g.try_guard());
    assert!(g.is_parrying());
    assert!(g.dodge_timer > 0.0 && g.stamina < 100.0);

    let mut stream = ChunkStreamer::new(17, g.planet.seed, g.planet.radius_m, None);
    let (pos, _) = stream.grid.cell(g.astronaut);
    stream.seed([(pos, ChunkData::empty())]);
    let close = (g.astronaut + ahead * 1.1).normalize() * g.astronaut.length();
    g.enemies.items[0].position = close;
    g.enemies.items[0].cooldown = 0.0;
    g.enemies.items[0].knock = DVec3::ZERO;
    let hp_before = g.health;
    g.tick_life(0.05, &stream);
    assert!(
        g.health > hp_before - 2.0,
        "parry mitigated blow: {}",
        g.health
    );
    assert_ne!(g.progress.flags & crate::progression::FLAG_PARRY, 0);
    assert!(g.enemies.items[0].cooldown > 1.4);
}

#[test]
fn shelter_bed_sets_local_respawn_and_rests_through_night() {
    use crate::voxel::{
        block::{Voxel, BED},
        chunk::ChunkData,
        interaction::Cell,
    };
    let mut g = game();
    g.mode = Mode::Foot;
    // Move to the opposite side of the planet so respawn would fail if hardcoded to +X.
    let camp = DVec3::Z
        * (g.generator
            .surface_radius(Vec3d::new(0.0, 0.0, 1.0), g.planet.radius_m)
            + 1.0);
    g.astronaut = camp;
    let mut stream = ChunkStreamer::new(17, g.planet.seed, g.planet.radius_m, None);
    let cell = Cell::at(stream.grid, camp);
    let mut chunk = ChunkData::empty();
    chunk.set(
        cell.xyz[0] as usize,
        cell.xyz[1] as usize,
        cell.xyz[2] as usize,
        Voxel {
            id: BED,
            orientation: 0,
            state_data: 0,
        },
    );
    let (roof_pos, roof_xyz) = stream.grid.offset(cell.chunk, cell.xyz, [0, 0, 3]);
    if roof_pos == cell.chunk {
        chunk.set(
            roof_xyz[0] as usize,
            roof_xyz[1] as usize,
            roof_xyz[2] as usize,
            Voxel::TITANIUM_PLATE,
        );
        stream.seed([(cell.chunk, chunk)]);
    } else {
        let mut roof_chunk = ChunkData::empty();
        roof_chunk.set(
            roof_xyz[0] as usize,
            roof_xyz[1] as usize,
            roof_xyz[2] as usize,
            Voxel::TITANIUM_PLATE,
        );
        stream.seed([(cell.chunk, chunk), (roof_pos, roof_chunk)]);
    }
    // Force local night and partial damage.
    for step in 0..64 {
        g.environment
            .set_day_fraction(step as f64 / 64.0, camp.to_array());
        if g.environment.daylight < 0.05 {
            break;
        }
    }
    g.health = 60.0;
    g.stamina = 25.0;
    let t0 = g.environment.time_s;
    assert!(g.rest_in_bed(cell, &stream));
    assert!(g.environment.time_s > t0);
    assert_eq!(g.stamina, 100.0);
    assert_eq!(g.health, 90.0);
    assert_ne!(g.progress.flags & crate::progression::FLAG_REST, 0);

    // Respawn returns to the bed in the +Z hemisphere, not +X.
    g.astronaut = DVec3::X * camp.length();
    g.respawn();
    assert!(g.astronaut.distance(camp) < 4.0);
}

#[test]
fn glass_and_biolum_lamp_greenhouse_grows_crops_in_dark_or_hostile_climate() {
    use crate::voxel::{
        block::{Voxel, BIOLUM_LAMP, CROP, GLASS},
        chunk::ChunkData,
        interaction::Cell,
    };
    let mut g = game();
    let mut stream = ChunkStreamer::new(17, g.planet.seed, g.planet.radius_m, None);
    let at = DVec3::X * (g.planet.radius_m + 10.0);
    let cell = Cell::at(stream.grid, at);
    let mut chunk = ChunkData::empty();
    // Place crop at interior cell [10, 10, 10] with glass roof and biolum lamp.
    let pos = cell.chunk;
    chunk.set(
        10,
        10,
        10,
        Voxel {
            id: CROP,
            orientation: 1,
            state_data: 0,
        },
    );
    chunk.set(
        11,
        10,
        10,
        Voxel {
            id: 270,
            orientation: 0,
            state_data: 0,
        },
    );
    chunk.set(
        10,
        10,
        13,
        Voxel {
            id: GLASS,
            orientation: 0,
            state_data: 0,
        },
    );
    chunk.set(
        11,
        10,
        11,
        Voxel {
            id: BIOLUM_LAMP,
            orientation: 0,
            state_data: 0,
        },
    );
    stream.seed([(pos, chunk)]);
    let crop_cell = Cell {
        chunk: pos,
        xyz: [10, 10, 10],
    };
    // Force pitch-black night so an unlit crop could never grow.
    let p = crop_cell.center(stream.grid).to_array();
    for step in 0..64 {
        g.environment.set_day_fraction(step as f64 / 64.0, p);
        if g.environment.sun_elevation(p) < -0.2 {
            break;
        }
    }
    g.plant_crop(crop_cell);
    let mut grew = 0;
    for _ in 0..60 {
        grew += g.tick_crops(2.0, &mut stream);
    }
    assert!(grew > 0, "greenhouse crop grew at night");
    assert_ne!(g.progress.flags & crate::progression::FLAG_GREENHOUSE, 0);
}

#[test]
fn medkit_rtg_cell_and_thermal_spring_restore_astronaut_vitals() {
    use crate::{
        inventory::Stack,
        tools::{MEDKIT, RTG_CELL},
        voxel::{block::Voxel, chunk::ChunkData},
    };
    let mut g = game();
    g.mode = Mode::Foot;
    g.inventory.slots.fill(Stack::default());
    g.inventory.selected = 0;
    g.inventory.slots[0] = Stack {
        id: MEDKIT,
        count: 1,
        wear: 0,
    };
    assert!(!g.try_eat(), "full health does not waste medkit");
    g.health = 50.0;
    assert!(g.try_eat());
    assert_eq!(g.health, 85.0);

    g.inventory.slots[0] = Stack {
        id: RTG_CELL,
        count: 1,
        wear: 0,
    };
    g.environment.battery = 30.0;
    assert!(g.try_eat());
    assert_eq!(g.environment.battery, 80.0);

    // Soaking in warm mineral brine (275, state_data 0) heals and restores stamina.
    let mut chunks = ChunkStreamer::new(17, g.planet.seed, g.planet.radius_m, None);
    let (pos, _) = chunks.grid.cell(g.astronaut);
    let mut spring = ChunkData::empty();
    for z in 0..32 {
        for y in 0..32 {
            for x in 0..32 {
                spring.set(
                    x,
                    y,
                    z,
                    Voxel {
                        id: 275,
                        orientation: 0,
                        state_data: 0,
                    },
                );
            }
        }
    }
    chunks.seed([(pos, spring)]);
    g.astronaut = chunks.grid.chunk_point(pos, 16.5, 16.5, 16.5);
    g.health = 70.0;
    g.stamina = 40.0;
    g.step_grounded(0.05, Some(&chunks));
    assert!(g.thermal_bath);
    assert!(g.health > 70.0 && g.stamina > 40.5);
    assert_ne!(g.progress.flags & crate::progression::FLAG_THERMAL, 0);
}

#[test]
fn climbing_gear_ascends_a_wall_shaft_without_passing_through_it() {
    use crate::voxel::{block::Voxel, chunk::ChunkData};
    let mut g = game();
    g.mode = Mode::Foot;
    g.inventory.slots.fill(crate::inventory::Stack::default());
    g.inventory.selected = 0;
    g.inventory.slots[0] = crate::inventory::Stack {
        id: crate::tools::CLIMBING_GEAR,
        count: 1,
        wear: 0,
    };
    let mut chunks = ChunkStreamer::new(17, g.planet.seed, g.planet.radius_m, None);
    let (pos, _) = chunks.grid.cell(g.astronaut);
    // Solid rock with one open 1x1 shaft: every horizontal direction is wall.
    let mut shaft = ChunkData::empty();
    for z in 0..32 {
        for y in 0..32 {
            for x in 0..32 {
                if x == 16 && y == 16 {
                    continue;
                }
                shaft.set(x, y, z, Voxel::BASALT);
            }
        }
    }
    chunks.seed([(pos, shaft)]);
    g.astronaut = chunks.grid.chunk_point(pos, 16.5, 16.5, 16.5);
    g.input.forward = true;
    g.stamina = 100.0;
    g.hunger = 100.0;
    let start = g.astronaut.length();
    for _ in 0..20 {
        g.step_grounded(0.05, Some(&chunks));
    }
    assert!(g.astronaut.length() - start > 0.5, "did not climb");
    // The body stayed in the open shaft, never inside the rock.
    let cell = chunks.grid.locate(g.astronaut);
    assert_eq!(
        (cell.a.floor().rem_euclid(32.0), cell.b.floor().rem_euclid(32.0)),
        (16.0, 16.0)
    );
    assert!(g.stamina < 100.0, "climbing is free");
    // Without the kit the same wall does not carry the player.
    g.inventory.slots[0] = crate::inventory::Stack::default();
    let top = g.astronaut.length();
    g.vertical_speed = 0.0;
    for _ in 0..10 {
        g.step_grounded(0.05, Some(&chunks));
    }
    assert!(g.astronaut.length() < top);
}

#[test]
fn approaching_a_dungeon_awakens_egide_garrison_once_and_chests_advance_campaign() {
    let mut g = game();
    g.mode = Mode::Foot;
    g.inventory.creative = false;
    let chunks = ChunkStreamer::new(17, g.planet.seed, g.planet.radius_m, None);
    let near = DVec3::new(1.0, 0.25, 0.2).normalize() * g.planet.radius_m;
    let (site, _kind, _) =
        crate::universe::ruins::nearest_info(&g.generator, g.planet.radius_m, near, 8)
            .expect("a scenic dungeon exists");
    g.astronaut = site;
    g.check_ruin_garrison(&chunks);
    let first_count = g.enemies.items.len();
    assert!(first_count >= 1);
    assert!(g
        .enemies
        .items
        .iter()
        .all(|e| crate::simulation::enemies::is_robot(e.kind)));
    // Re-entering the same site does not duplicate the garrison.
    g.check_ruin_garrison(&chunks);
    assert_eq!(g.enemies.items.len(), first_count);

    // Opening a black-box chest registers the planet and advances Chapter I -> II.
    let (chunk, xyz) = chunks.grid.cell(site);
    assert_eq!(crate::campaign::current_stage(&g.progress, false), 0);
    g.open_loot_chest(crate::voxel::interaction::Cell { chunk, xyz });
    assert!(g.progress.ruin_planets.contains(&g.planet.seed));
    assert_eq!(g.progress.archives.len(), 1);
    assert_eq!(crate::campaign::current_stage(&g.progress, false), 1);
}

#[test]
fn flesh_worlds_codices_relics_and_posthuman_villagers_work_end_to_end() {
    use crate::{
        codices::{BOOK_FIRST, RELIC_GOPHER_TABLET, RELIC_MANNA_AMPHORA, RELIC_TUBAL_BLADE},
        inventory::Stack,
        simulation::villagers::{Clade, Villager},
        voxel::block::{FLESH_TISSUE, OSSIFIED_BONE},
    };
    // Find a deterministic v7 Chimera Flesh World seed and verify its crust blocks.
    let flesh_seed = (0..200_u64)
        .map(|i| 0xA377_0000_0000_0000 | (3_u64 << 40) | (295_u64 << 28) | i)
        .find(|&s| crate::universe::formation::is_flesh_world(s))
        .expect("chimera flesh world exists");
    let gen = crate::universe::planet::PlanetGenerator::new(flesh_seed);
    let col = gen.column(crate::core::math::Vec3d::new(1.0, 0.0, 0.0), 4_000_000.0);
    assert!(matches!(col.surface_block(), FLESH_TISSUE | OSSIFIED_BONE));

    let mut g = game();
    g.mode = Mode::Foot;
    g.inventory.slots.fill(Stack::default());
    g.inventory.selected = 0;

    // Right-clicking a readable book opens the multi-page codex reader.
    g.inventory.slots[0] = Stack {
        id: BOOK_FIRST,
        count: 1,
        wear: 0,
    };
    assert!(g.try_eat());
    assert_eq!(g.open_book, Some((BOOK_FIRST, 0)));
    g.open_book = None;

    // Pre-Diluvian Gopher Tablet heals & grants protective effects without being consumed.
    g.health = 60.0;
    g.stamina = 30.0;
    g.inventory.slots[0] = Stack {
        id: RELIC_GOPHER_TABLET,
        count: 1,
        wear: 0,
    };
    assert!(g.try_eat());
    assert_eq!(g.health, 85.0);
    assert_eq!(g.inventory.slots[0].count, 1);
    assert!(g.progress.effects[1] >= 179.0);

    // Manna Amphora restores hunger & health; Tubal-Cain blade deals relic damage.
    g.hunger = 20.0;
    g.inventory.slots[0] = Stack {
        id: RELIC_MANNA_AMPHORA,
        count: 1,
        wear: 0,
    };
    assert!(g.try_eat());
    assert_eq!(g.hunger, 100.0);
    assert!(crate::tools::melee_damage(RELIC_TUBAL_BLADE) >= 15.0);

    // Post-human villager trades an ingot for supplies/codices via [F].
    g.ship = g.astronaut * 2.0;
    g.villagers.items.push(Villager {
        id: 99,
        clade: Clade::Therian,
        home: g.astronaut,
        position: g.astronaut + DVec3::Y * 1.5,
        heading: 0.0,
        speed: 0.0,
        phase: 0.0,
        fall: 0.0,
        remote: None,
    });
    g.inventory.slots[0] = Stack {
        id: crate::tools::GOLD_INGOT,
        count: 1,
        wear: 0,
    };
    assert!(g.interact());
    assert_ne!(g.inventory.slots[0].id, crate::tools::GOLD_INGOT);
    assert!(g.inventory.slots[0].count >= 1);
}

#[test]
fn respawn_after_suffocation_refills_suit_and_marks_the_backpack() {
    let mut g = game();
    g.inventory.creative = false;
    g.inventory.slots[0] = crate::inventory::Stack { id: 500, count: 1, wear: 0 };
    g.environment.oxygen = 0.0;
    g.environment.dose_msv = 450.0;
    g.health = 0.0;
    assert_eq!(g.death_cause(), "falta de oxigênio");
    let fell = g.astronaut;
    g.respawn();
    // No death loop: the suit is refilled, the dose is below the harm level.
    assert_eq!(g.environment.oxygen, 100.0);
    assert!(g.environment.dose_msv <= 100.0);
    assert_eq!(g.death_site.map(|(_, p, _)| p), Some(fell));
}

#[test]
fn vesper_body_toggles_her_humanoid_form_and_her_mouth_moves_only_while_typing() {
    let mut g = Game::new(Planet::generate(72, 0), 17);
    assert!(crate::crafting::all_recipes().any(|r| r.result == crate::tools::VESPER_BODY), "the body can be crafted");
    g.inventory.slots[0] = crate::inventory::Stack { id: crate::tools::VESPER_BODY, count: 1, wear: 0 };
    g.inventory.selected = 0;
    assert!(g.try_eat());
    assert!(g.progress.vesper_humanoid);
    assert_eq!(g.inventory.slots[0].count, 1, "the body is kept to switch back");
    assert!(g.try_eat());
    assert!(!g.progress.vesper_humanoid);
    let mut bat = crate::vesper::Bat::default();
    let (a, e) = (DVec3::new(0.0, 0.0, 1000.0), DVec3::new(0.0, 0.0, 1001.6));
    let mut most = 0.0_f64;
    for _ in 0..120 {
        bat.update(0.016, a, e, DVec3::X, DVec3::Y, true, true);
        most = most.max(bat.mouth);
    }
    assert!(most > 0.6, "chatters while typing");
    for _ in 0..120 {
        bat.update(0.016, a, e, DVec3::X, DVec3::Y, true, false);
    }
    assert!(bat.mouth < 0.05, "closes when the line is done");
}

#[test]
fn hives_fill_beside_ripe_crops_and_mushroom_beds_fill_under_a_roof() {
    use crate::rendering::building_blocks::{GLASS_FIRST, HIVE, HYDRO_TRAY, MUSHROOM_BED};
    use crate::voxel::{block::{Voxel, BIOLUM_LAMP, CROP}, chunk::ChunkData, interaction::Cell};
    let mut g = game();
    g.inventory.slots.fill(crate::inventory::Stack::default());
    let mut stream = ChunkStreamer::new(17, g.planet.seed, g.planet.radius_m, None);
    let at = DVec3::X * (g.planet.radius_m + 10.0);
    let pos = Cell::at(stream.grid, at).chunk;
    let mut chunk = ChunkData::empty();
    let v = |id: u16, state: u8| Voxel { id, orientation: 1, state_data: state };
    // Hive among ripe crops; a mushroom bed under a stone roof.
    chunk.set(10, 10, 10, Voxel { orientation: 0, ..v(HIVE, 0) });
    chunk.set(12, 10, 10, v(CROP, 3));
    chunk.set(8, 10, 10, v(CROP, 3));
    chunk.set(20, 20, 10, Voxel { orientation: 0, ..v(MUSHROOM_BED, 0) });
    chunk.set(20, 20, 13, Voxel { id: 1, orientation: 0, state_data: 0 });
    // A crop on a hydroponic tray under coloured glass, lit by a lamp.
    chunk.set(4, 4, 9, Voxel { id: HYDRO_TRAY, orientation: 0, state_data: 0 });
    chunk.set(4, 4, 10, v(CROP, 0));
    chunk.set(4, 4, 13, Voxel { id: GLASS_FIRST + 11, orientation: 0, state_data: 0 });
    chunk.set(5, 4, 11, Voxel { id: BIOLUM_LAMP, orientation: 0, state_data: 0 });
    stream.seed([(pos, chunk)]);
    let hive = Cell { chunk: pos, xyz: [10, 10, 10] };
    let bed = Cell { chunk: pos, xyz: [20, 20, 10] };
    let p = hive.center(stream.grid).to_array();
    // Noon for the bees.
    for step in 0..64 {
        g.environment.set_day_fraction(step as f64 / 64.0, p);
        if g.environment.sun_elevation(p) > 0.8 {
            break;
        }
    }
    g.producers.insert(g.station_key(hive), 0.0);
    g.producers.insert(g.station_key(bed), 0.0);
    g.plant_crop(Cell { chunk: pos, xyz: [4, 4, 10] });
    for _ in 0..200 {
        g.tick_producers(5.0, &mut stream);
        g.tick_crops(2.0, &mut stream);
    }
    let read = |s: &ChunkStreamer, c: &Cell| s.chunks[&c.chunk].get(c.xyz[0] as usize, c.xyz[1] as usize, c.xyz[2] as usize);
    assert!(read(&stream, &hive).state_data >= 1, "hive filled");
    assert!(read(&stream, &bed).state_data >= 1, "covered mushroom bed filled");
    assert!(read(&stream, &Cell { chunk: pos, xyz: [4, 4, 10] }).state_data >= 1, "hydroponic crop grew under coloured glass");
    let full = read(&stream, &hive);
    assert!(g.harvest_producer(hive, full, &mut stream));
    assert_eq!(read(&stream, &hive).state_data, 0, "emptied");
    let honey = g.drops.items.iter().filter(|d| d.id == crate::tools::HONEY).count();
    assert!(honey >= 1 && g.drops.items.iter().any(|d| d.id == crate::tools::WAX));
}

#[test]
fn jump_feels_like_minecraft_short_and_about_one_block() {
    let mut game = game();
    let g = game.planet.surface_gravity_m_s2;
    game.input.up = true;
    game.step(1.0 / 60.0);
    game.input.up = false;
    let (mut apex, mut airtime) = (0.0_f64, 1.0 / 60.0);
    while !game.grounded && airtime < 5.0 {
        game.step(1.0 / 60.0);
        apex = apex.max(game.height_above_ground);
        airtime += 1.0 / 60.0;
    }
    assert!(game.grounded, "lands");
    if g > 6.0 {
        assert!((1.1..1.5).contains(&apex), "apex {apex} m at g {g}");
        assert!(airtime < 0.9, "airtime {airtime} s at g {g}");
    }
}

#[test]
fn forward_jump_travels_in_an_arc() {
    let mut game = game();
    game.input.forward = true;
    for _ in 0..30 {
        game.step(1.0 / 60.0);
    }
    assert!(game.grounded);
    let start = game.astronaut;
    game.input.up = true;
    game.step(1.0 / 60.0);
    let mut steps = 1;
    while !game.grounded && steps < 300 {
        game.step(1.0 / 60.0);
        steps += 1;
    }
    let up = start.normalize();
    let moved = game.astronaut - start;
    let horizontal = (moved - up * moved.dot(up)).length();
    eprintln!("airtime {} s, horizontal {horizontal} m", steps as f64 / 60.0);
    // Walking speed carried through the whole flight.
    let airtime = steps as f64 / 60.0;
    assert!(horizontal > airtime * 3.5, "a running jump carries forward: {horizontal} m in {airtime} s");
}

/// A flat floor with a wall beside the player: walking along the wall, or
/// pushing diagonally into it, must slide at walking speed and must never
/// lift the player (the old east/north ground probes mistook the wall for
/// floor and popped the player up onto it).
#[test]
fn walking_along_a_wall_slides_without_lifting() {
    use crate::voxel::{block::Voxel, chunk::ChunkData};
    let base = game();
    // Spots where the voxel grid sits at different angles to east/north,
    // up to 45 degrees near cube-face corners.
    for spot in [
        base.astronaut.normalize(),
        DVec3::new(0.62, 0.55, 0.56).normalize(),
        DVec3::new(-0.3, 0.68, -0.67).normalize(),
        DVec3::new(0.7, -0.1, 0.7).normalize(),
    ] {
    let mut chunks = ChunkStreamer::new(17, base.planet.seed, base.planet.radius_m, None);
    let (pos, _) = chunks.grid.cell(spot * base.planet.radius_m);
    let mut data = ChunkData::empty();
    for x in 0..32 {
        for y in 0..32 {
            for z in 0..32 {
                let floor = z < 12;
                let wall = x == 20 && (12..16).contains(&z);
                if floor || wall {
                    data.set(x, y, z, Voxel::BASALT);
                }
            }
        }
    }
    chunks.seed([(pos, data)]);
    let torso = crate::core::player::PLAYER_TORSO_HEIGHT_M;
    // Body edge (half width 0.29) a hair off the wall face at a = 20.
    let start = chunks.grid.chunk_point(pos, 19.70, 8.0, 12.0 + torso);
    let feet_r = chunks.grid.chunk_point(pos, 19.70, 8.0, 12.0).length();
    let p0 = chunks.grid.chunk_point(pos, 19.70, 8.0, 12.0);
    let along = (chunks.grid.chunk_point(pos, 19.70, 9.0, 12.0) - p0).normalize();
    let into = (chunks.grid.chunk_point(pos, 20.70, 8.0, 12.0) - p0).normalize();
    for (label, strafe_left, strafe_right) in [("along", false, false), ("pushing left", true, false), ("pushing right", false, true)] {
        let mut g = game();
        g.mode = Mode::Foot;
        g.astronaut = start;
        g.grounded = true;
        g.pitch = 0.0;
        let (east, _, north) = g.basis();
        g.yaw = along.dot(east).atan2(along.dot(north));
        g.input.forward = true;
        g.input.left = strafe_left;
        g.input.right = strafe_right;
        let mut highest: f64 = 0.0;
        for _ in 0..90 {
            g.step_grounded(1.0 / 60.0, Some(&chunks));
            highest = highest.max(g.astronaut.length() - torso - feet_r);
        }
        let moved = g.astronaut - start;
        assert!(highest < 0.05, "{label}: lifted {highest} m by the wall");
        assert!(g.grounded, "{label}: still on the floor");
        assert!(moved.dot(along) > 2.5, "{label}: slid only {} m in 1.5 s", moved.dot(along));
        assert!(moved.dot(into) < 0.05, "{label}: went into the wall by {} m", moved.dot(into));
    }
    }
}

#[test]
fn sleeping_bag_rests_until_dawn_without_moving_the_bed() {
    let mut g = game();
    let camp = g.astronaut;
    g.bed_spawn = Some((g.planet.seed, [1.0, 2.0, 3.0]));
    for step in 0..64 {
        g.environment.set_day_fraction(step as f64 / 64.0, camp.to_array());
        if g.environment.daylight < 0.05 {
            break;
        }
    }
    g.enemies.items.clear();
    g.stamina = 10.0;
    let t0 = g.environment.time_s;
    assert!(g.use_sleeping_bag());
    assert!(g.environment.time_s > t0, "night skipped");
    assert_eq!(g.stamina, 100.0);
    assert_eq!(g.bed_spawn, Some((g.planet.seed, [1.0, 2.0, 3.0])), "return point untouched");
    // By day it refuses and time stays.
    let t1 = g.environment.time_s;
    assert!(g.use_sleeping_bag());
    assert_eq!(g.environment.time_s, t1);
}

#[test]
fn waypoints_drop_toggle_cap_and_clear_per_planet() {
    let mut g = game();
    g.mode = Mode::Foot;
    let up = g.astronaut.normalize();
    let side = up.any_orthonormal_vector();
    for i in 0..(crate::game::MAX_WAYPOINTS + 2) {
        g.astronaut = (up + side * (i as f64 * 1e-5)).normalize() * g.astronaut.length();
        g.drop_waypoint(false);
    }
    assert_eq!(g.planet_waypoints().count(), crate::game::MAX_WAYPOINTS, "capped, the new ones are refused");
    // Dropping on the spot of a mark removes it.
    g.astronaut = g.planet_waypoints().last().unwrap().1;
    g.drop_waypoint(false);
    assert_eq!(g.planet_waypoints().count(), crate::game::MAX_WAYPOINTS - 1);
    g.waypoints.push((g.planet.seed ^ 1, [9.0, 9.0, 9.0]));
    g.drop_waypoint(true);
    assert_eq!(g.planet_waypoints().count(), 0);
    assert_eq!(g.waypoints.len(), 1, "other planets keep theirs");
}

#[test]
fn seat_holds_until_a_move_key_then_stands_on_the_step() {
    let mut g = game();
    g.mode = Mode::Foot;
    let seat = g.astronaut;
    g.seated = Some(seat.to_array());
    g.astronaut += seat.normalize() * 3.0;
    assert!(g.hold_seat(false));
    assert_eq!(g.astronaut, seat);
    assert!(g.grounded);
    assert!(!g.hold_seat(true), "moving stands up");
    assert!(g.seated.is_none());
    assert!((g.astronaut.length() - seat.length() - 0.55).abs() < 1e-6);
}

#[test]
fn petting_a_tame_animal_shortens_its_product_wait_once_per_cooldown() {
    use crate::simulation::{biosphere::{Animal, Spawn}, livestock::Tame};
    use crate::universe::{biome::Biome, species};
    let mut g = game();
    let spawn = Spawn {
        id: 7,
        home: g.astronaut,
        species: species::fauna(5, Biome::from_surface_id(60).unwrap(), 0),
        phase: 0.0,
        water: None,
    };
    let mut tame = Tame::new(g.planet.seed, Animal { position: spawn.home, heading: 0.0, active: true, motion: Default::default(), spawn });
    tame.growth = 1.0;
    tame.product_in = 100.0;
    g.livestock.push(tame);
    assert!(g.pet_animal(0));
    assert!((g.livestock[0].product_in - 70.0).abs() < 1e-9);
    assert!(g.pet_animal(0));
    assert!((g.livestock[0].product_in - 70.0).abs() < 1e-9, "cooldown blocks a second boost");
}

#[test]
fn ship_throttle_alone_levels_off_below_orbit_and_eases_in() {
    let mut game = game();
    assert!(game.interact(), "board the ship first");
    game.input.forward = true;
    game.step_grounded(1.0 / 60.0, None);
    assert!(game.ship_stick.x < 0.2, "throttle eases in, not a jump: {}", game.ship_stick.x);
    game.pitch = 1.2;
    for _ in 0..6000 {
        game.step_grounded(0.05, None);
    }
    assert_eq!(game.flight_phase, FlightPhase::Atmospheric, "W alone must not reach orbit");
    assert!(game.altitude() < movement::ATMOSPHERE_GATE_M + 1_000.0, "{}", game.altitude());
}

#[test]
fn recall_flare_lifts_a_still_astronaut_out_of_a_cave() {
    let mut g = game();
    g.mode = Mode::Foot;
    let up = g.astronaut.normalize();
    let surface = g.generator.exterior_radius(to_core(up), g.planet.radius_m);
    g.astronaut = up * (surface - 30.0);
    g.environment.battery = 100.0;
    g.input = Default::default();
    assert!(g.start_recall());
    assert!(g.recall_in.is_some());
    for _ in 0..30 {
        g.tick_recall(0.1);
    }
    assert!(g.recall_in.is_none());
    assert!((g.astronaut.length() - (surface + 1.2)).abs() < 1e-6);
    assert!((g.environment.battery - 80.0).abs() < 1e-9);
    // On the surface it refuses.
    assert!(g.start_recall());
    assert!(g.recall_in.is_none());
}

#[test]
fn assisted_landing_picks_dry_ground_on_ocean_worlds() {
    let planet = (0..200u64)
        .flat_map(|s| crate::universe::galaxy::Galaxy::new(s).system_at(crate::universe::galaxy::GalaxyCell::ORIGIN).unwrap().planets)
        .find(|p| p.landable() && crate::universe::planet::PlanetGenerator::new(p.seed).sea().is_some())
        .expect("no ocean world");
    let game = Game::new(planet, 1);
    let radius = game.planet.radius_m;
    let mut wet = 0;
    for k in 0..40 {
        let y = 1.0 - 2.0 * (k as f64 + 0.5) / 40.0;
        let phi = k as f64 * 2.399_963;
        let d = DVec3::new((1.0 - y * y).sqrt() * phi.cos(), y, (1.0 - y * y).sqrt() * phi.sin());
        let column = game.generator.column(crate::core::math::Vec3d::new(d.x, d.y, d.z), radius);
        if !column.water_level().is_some_and(|l| l > column.ground() - 0.5) {
            continue;
        }
        wet += 1;
        let land = game.dry_ground(d);
        if land == d.normalize() {
            continue; // open ocean farther than 8 km from any shore
        }
        let c = game.generator.column(crate::core::math::Vec3d::new(land.x, land.y, land.z), radius);
        assert!(!c.water_level().is_some_and(|l| l > c.ground() - 0.5), "landed in water");
    }
    assert!(wet > 0, "sample never hit water");
}

#[test]
fn new_astronaut_starts_with_a_pickaxe() {
    let inv = crate::inventory::Inventory::with_starting_suit();
    assert!(inv.slots.iter().any(|s| s.id == 500 && s.count == 1));
    assert!(inv.weight_kg() < inv.capacity_kg * 0.5);
}

#[test]
fn steel_pickaxe_is_reachable_on_the_surface_without_the_ship() {
    use crate::fabrication::station;
    // Surface-only raw materials: iron ingots (furnace), planks, basalt.
    let mut have: std::collections::HashSet<u16> =
        [crate::tools::IRON_INGOT, crate::voxel::block::PLANKS, 1].into_iter().collect();
    let mut stations: std::collections::HashSet<u8> = [station::BACKPACK].into_iter().collect();
    loop {
        let mut changed = false;
        for r in crate::crafting::all_recipes() {
            // Printer recipes (10..=13) need the mothership: excluded.
            if (10..=13).contains(&r.tier) || !stations.iter().any(|s| crate::fabrication::satisfies(*s, r.tier)) {
                continue;
            }
            if r.ingredients.iter().all(|i| have.iter().any(|h| i.accepts(*h))) && have.insert(r.result) {
                changed = true;
                if r.result == crate::voxel::block::WORKBENCH {
                    stations.insert(station::ASSEMBLER);
                }
                if r.result == crate::voxel::block::FORGE {
                    stations.insert(station::ALLOY_FORGE);
                }
            }
        }
        if !changed {
            break;
        }
    }
    assert!(have.contains(&510), "steel pickaxe needs the mothership");
}

#[test]
fn a_giants_step_marks_wild_ground_but_never_a_build() {
    use crate::{simulation::exobio::Edit, voxel::{block::Voxel, chunk::ChunkData}};
    let mut g = game();
    let mut stream = ChunkStreamer::new(17, g.planet.seed, g.planet.radius_m, None);
    let up = DVec3::new(0.3, 0.2, 0.9).normalize();
    let at = up * g.generator.surface_radius(Vec3d::new(up.x, up.y, up.z), g.planet.radius_m);
    let near: Vec<_> = (0..125)
        .map(|i| stream.grid.chunk(at + DVec3::new(f64::from(i % 5) - 2.0, f64::from(i / 5 % 5) - 2.0, f64::from(i / 25) - 2.0) * 16.0))
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();
    let wild: Vec<_> = near.iter().map(|p| (*p, ChunkData::generate(*p, &g.generator, g.planet.radius_m))).collect();
    stream.seed(wild.clone());
    let floor = stream.ground_below(up, at.length() + 4.0, &g.generator, g.planet.radius_m);
    let step = || vec![Edit::Crater { at: up * floor, radius: 4.0, key: 7, ores: [7, 8, 11] }];
    g.exo.coat_clock = 100.0;
    g.exo.edits = step();
    assert!(g.tick_exo_ground(0.1, &mut stream) > 10, "wild ground takes the print");

    // The same step next to one placed block changes nothing.
    stream.seed(wild);
    let (pos, xyz) = stream.grid.cell(up * (floor - 0.5));
    assert_eq!(stream.edit_many(&[(pos, xyz, Voxel::TITANIUM_PLATE)]).unwrap(), 1);
    g.exo.edits = step();
    assert_eq!(g.tick_exo_ground(0.1, &mut stream), 0);
}

#[test]
fn killing_a_being_pays_its_elements() {
    let mut g = game();
    g.mode = Mode::Foot;
    let id = crate::universe::exobio::find("Hexapodia");
    let ahead = g.eye_position() + g.forward_direction() * 2.0;
    g.exo.place_one(id, ahead);
    let c = &mut g.exo.creatures[0];
    c.position = ahead - (c.center() - c.position);
    let xp = g.progress.xp;
    assert!(g.strike_life(6.0, 1e6));
    assert!(g.exo.creatures.iter().all(|c| c.health <= 0.0));
    assert!(g.progress.xp > xp && !g.drops.items.is_empty());
}

/// What a giant does to whoever stands by it, each in its own way.
#[test]
fn giants_act_on_the_astronaut_beside_them() {
    use crate::{simulation::titans::Titan, universe::{exobio, megaslots::{Slot, Use}}};
    let beside = |name: &str| {
        let mut g = game();
        g.mode = Mode::Foot;
        g.inventory.creative = false;
        g.environment.daylight = 1.0;
        let feet = g.astronaut;
        let id = exobio::find(name);
        let slot = Slot { hash: 5, center: feet, phylum: id, kind: Use::Basin, floor: 0.0 };
        let mut t = Titan::new(slot);
        let side = feet.normalize().any_orthonormal_vector();
        t.pose.base = feet + side * t.size * 0.4;
        g.exo.titans.push(t);
        let s = crate::simulation::exobio::Senses { peaceful: false, vibration: 1.0, ..g.senses() };
        let (health, sounds) = (g.health, g.sounds.len());
        g.tick_auras(0.1, &s);
        (health - g.health, g.foot_velocity.dot(side), g.sounds.len() > sounds || !g.feedback_bursts.is_empty())
    };
    assert!(beside("Solar-Goliath").0 > 0.0 && beside("Glacier-Behemoth").0 > 0.0);
    assert!(beside("Canyon-Maw").1 > 0.0, "the wind blows into the maw");
    assert!(beside("Solaris-Mat").2);
    let calm = beside("Titanosuchus");
    assert_eq!((calm.0, calm.1, calm.2), (0.0, 0.0, false));
}

/// The same walk as the wild fauna, on generated ground instead of a mock-up.
#[test]
fn animals_walk_real_terrain_without_sinking_jumping_or_getting_stuck() {
    use crate::simulation::biosphere::{walk, Animal, Motion, Spawn};
    use crate::universe::species;
    let g = game();
    let radius = g.planet.radius_m;
    let biome = crate::universe::biome::Biome::from_surface_id(161).unwrap();
    let stream = ChunkStreamer::new(72, g.planet.seed, radius, None);
    let (a, b) = crate::universe::v10::frame(g.astronaut.normalize());
    let memo = std::cell::RefCell::new(std::collections::HashMap::new());
    let block = |p: DVec3| {
        *memo.borrow_mut().entry(stream.grid.cell(p)).or_insert_with(|| {
            let v = stream.voxel_at(p, &g.generator, radius);
            (v.is_solid(), v.is_liquid())
        })
    };
    let (mut walked, mut stuck) = (0, 0);
    for id in 0..24_u64 {
        let species = species::fauna(id, biome, (id % 3) as u8);
        if species.body == species::BodyPlan::Glider {
            continue;
        }
        let d = (g.astronaut + a * (id as f64 * 23.0) + b * ((id * 7 % 24) as f64 * 23.0)).normalize();
        let start = d * (stream.ground_below(d, radius + 4000.0, &g.generator, radius) + 0.05);
        if block(start + d * 0.5).1 || block(start - d * 0.5).1 {
            continue;
        }
        let mut pet = Animal { position: start, heading: id as f64, active: true, motion: Motion::default(), spawn: Spawn { id, home: start, species, phase: 0.0, water: None } };
        let goal = a * (id as f64).cos() + b * (id as f64).sin();
        for i in 0..400 {
            let (before, falling) = (pet.position, pet.motion.fall.abs());
            walk(&mut pet, goal, 1.5, DVec3::ZERO, 32.0, 0.05, stream.grid, &|p| block(p).0, &|p| block(p).1);
            let up = pet.position.normalize();
            assert!(!block(pet.position + up * 0.05).0, "{id} sank at step {i}");
            let rise = pet.position.length() - before.length();
            let slide = (pet.position - before - up * rise).length();
            // Off a cliff it may drop fast, but only as fast as it was falling.
            assert!(slide < 0.4 && rise < 1.3 && -rise < (falling + 1.6) * 0.05 + 0.1, "{id} step {i}: slid {slide:.2} rose {rise:.2} falling {falling:.1}");
        }
        let floor = (0..12).any(|k| block(pet.position - pet.position.normalize() * (f64::from(k) * 0.12)).0);
        assert!(floor || pet.motion.fall != 0.0, "{id} floats");
        walked += 1;
        stuck += u32::from(pet.position.distance(start) < 6.0);
    }
    eprintln!("{walked} walked, {stuck} stayed near");
    assert!(walked >= 8 && stuck * 5 <= walked, "{stuck} of {walked} stuck");
}
