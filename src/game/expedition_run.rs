//! One whole outing without a window (thesis 90): out of the mothership, land,
//! step out, look around, mark, plan the way back, dig, craft, save, open the
//! save, return, dock, visit a second world and come back to the first.
//! Real terrain, real chunk streaming and the same calls the keys make.
use super::*;
use crate::voxel::storage::DeltaStore;
use std::sync::Arc;

const DT: f64 = 1.0 / 60.0;

/// Loads everything wanted around the player, like the frames of a landing.
fn load(chunks: &mut ChunkStreamer, at: DVec3) {
    chunks.set_radius(1);
    let started = std::time::Instant::now();
    loop {
        chunks.request(at);
        chunks.receive().expect("chunks load");
        if chunks.load() == (0, 0) {
            return;
        }
        assert!(started.elapsed().as_secs() < 90, "terrain never finished loading: {:?}", chunks.load());
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn ride(game: &mut Game) {
    for _ in 0..4000 {
        if game.transfer.is_none() {
            return;
        }
        game.tick_transfer(0.05);
    }
    panic!("the ride never ended");
}

fn land(game: &mut Game, store: &Arc<DeltaStore>) -> ChunkStreamer {
    assert_eq!(game.mode, Mode::Mothership);
    assert!(game.interact(), "the SSTO leaves the hangar: {:?}", game.chat.log.last());
    ride(game);
    assert!(game.altitude() < 5.0, "on the ground: {}", game.altitude());
    let mut chunks = ChunkStreamer::with_store(game.planet.seed, game.planet.radius_m, Some(store.clone()));
    load(&mut chunks, game.ship);
    assert_eq!(game.exit_refusal(), None);
    assert!(game.interact_on(Some(&chunks)), "{:?}", game.chat.log.last());
    assert_eq!(game.mode, Mode::Foot);
    walk(game, &chunks, 1.5);
    chunks
}

fn walk(game: &mut Game, chunks: &ChunkStreamer, seconds: f64) {
    for _ in 0..(seconds / DT) as usize {
        game.step_grounded(DT, Some(chunks));
    }
    let feet = game.astronaut - game.astronaut.normalize() * (crate::core::player::PLAYER_TORSO_HEIGHT_M - 0.4);
    assert!(!chunks.voxel_at(feet, &game.generator, game.planet.radius_m).is_solid(), "inside a block");
}

#[test]
fn a_whole_expedition_from_the_ship_and_back() {
    let (seed, near, far) = (7..60u64)
        .find_map(|seed| {
            let nav = crate::navigation::MothershipNavigationController::new(seed);
            let calm: Vec<usize> = (0..nav.planets().len())
                .filter(|&i| {
                    let p = &nav.planets()[i];
                    p.landable() && p.radius_m >= 1000.0
                })
                .collect();
            (calm.len() >= 2).then(|| (seed, calm[0], calm[1]))
        })
        .expect("a system with two worlds to land on");
    let nav = crate::navigation::MothershipNavigationController::new(seed);
    let mut game = Game::new(nav.planets()[0].clone(), seed);
    crate::rendering::window::dock_mothership(&mut game);
    game.mode = Mode::Mothership;
    game.travel_planet(near).unwrap();
    let home = game.planet.seed;
    let store = Arc::new(DeltaStore::in_memory());

    // Land, step out, mark the ship, walk away from it.
    let mut chunks = land(&mut game, &store);
    assert!(game.progress.landed.contains(&home));
    let ship = game.ship;
    assert!(game.mark_waypoint(ship));
    game.input.forward = true;
    game.input.sprint = true;
    let from = game.astronaut;
    walk(&mut game, &chunks, 6.0);
    game.input = Default::default();
    let walked = game.astronaut.distance(from);
    load(&mut chunks, game.stream_position());
    println!("planet {} ({}), walked {walked:.1} m", home, game.planet.class().name);

    // The way back is known before it is needed.
    game.plan_route(ship, "Nave".into()).expect("the ship is a walk away");

    // Dig with the pickaxe the astronaut starts with; the pieces come along.
    game.inventory.selected = game.inventory.slots[..9].iter().position(|s| s.id == 500).expect("a pickaxe in the bar");
    let before = crate::game::goal::contents(&game.inventory);
    let mut dug = Vec::new();
    for _ in 0..6 {
        let up = game.astronaut.normalize();
        let Some(hit) = crate::voxel::interaction::raycast(game.astronaut, -up, &chunks, 5.0) else { break };
        let at = hit.cell.center(chunks.grid);
        if game.finish_break(&mut chunks, hit.cell, hit.block) {
            dug.push(at);
        }
        walk(&mut game, &chunks, 1.0);
    }
    assert!(dug.len() >= 3, "dug {}", dug.len());
    assert_ne!(crate::game::goal::contents(&game.inventory), before, "nothing was picked up");

    // Something can be made with it.
    let tier = game.crafting_tier();
    let recipe = crate::crafting::all_recipes().find(|r| crate::crafting::can_craft(&game.inventory, r, tier)).expect("a first recipe");
    assert!(crate::crafting::craft(&mut game.inventory, recipe, tier));
    println!("dug {}, made {} ({})", dug.len(), crate::rendering::look_info::item_name(recipe.result), recipe.result);

    // Save on foot, open again.
    let hole = dug[0];
    let save = crate::mothership_store::snapshot(&game).unwrap();
    let text = ron::to_string(&save).unwrap();
    let save = ron::from_str(&text).unwrap();
    let (mut game, mut chunks) = {
        let (g, c) = crate::rendering::window::restore(&save, seed, Some(store.clone()));
        assert_eq!(crate::game::goal::contents(&g.inventory), crate::game::goal::contents(&game.inventory), "the bag");
        assert!(g.astronaut.distance(game.astronaut) < 3.0, "stands where it was");
        assert_eq!(g.mode, Mode::Foot);
        assert_eq!(g.marks().len(), game.marks().len());
        (g, c)
    };
    load(&mut chunks, game.stream_position());
    assert!(!chunks.voxel_at(hole, &game.generator, game.planet.radius_m).is_solid(), "the hole was forgotten");

    // Home in one call, then another world, then the first one again.
    game.astronaut = game.ship + game.ship.normalize() * 1.0;
    assert!(game.begin_return_and_dock(), "{:?}", game.chat.log.last());
    ride(&mut game);
    assert_eq!(game.mode, Mode::Mothership);
    game.travel_planet(far).unwrap();
    assert_ne!(game.planet.seed, home);
    game.mode = Mode::Mothership;
    let other = land(&mut game, &store);
    drop(other);
    assert!(game.marks().is_empty(), "marks belong to their world");
    game.astronaut = game.ship + game.ship.normalize() * 1.0;
    assert!(game.begin_return_and_dock());
    ride(&mut game);
    game.travel_planet(near).unwrap();
    assert_eq!(game.planet.seed, home);
    assert_eq!(game.marks().len(), 1, "the mark waited");
    let mut chunks = ChunkStreamer::with_store(home, game.planet.radius_m, Some(store.clone()));
    load(&mut chunks, hole);
    assert!(!chunks.voxel_at(hole, &game.generator, game.planet.radius_m).is_solid(), "the hole waited");
    assert!(game.health > 0.0);
}
