//! Headless runs of the agent in a real generated world: survival rules,
//! real chunks, real recipes; no rendering.
use super::*;
use crate::game::{Game, Mode};
use crate::universe::planet::Planet;
use crate::voxel::chunk::ChunkData;

/// A landed astronaut with the terrain around it generated synchronously.
pub fn world(system: u64, index: usize, radius_m: f64) -> (Game, ChunkStreamer) {
    let mut game = Game::new(Planet::generate(system, index), 17);
    game.mode = Mode::Foot;
    game.first_person = true;
    let dir = game.dry_ground(DVec3::new(0.3, 0.2, 1.0).normalize());
    let ground = game.generator.surface_radius(crate::core::math::Vec3d::new(dir.x, dir.y, dir.z), game.planet.radius_m);
    game.astronaut = dir * (ground + 1.8);
    let mut chunks = ChunkStreamer::new(17, game.planet.seed, game.planet.radius_m, None);
    stream_around(&game, &mut chunks, radius_m);
    (game, chunks)
}

/// Generates missing chunks around the astronaut (stands in for the
/// streaming worker threads).
pub fn stream_around(game: &Game, chunks: &mut ChunkStreamer, radius_m: f64) {
    let up = game.astronaut.normalize();
    let side = up.any_orthonormal_vector();
    let other = up.cross(side);
    let mut wanted = std::collections::HashSet::new();
    let step = 12.0;
    let n = (radius_m / step) as i32;
    for i in -n..=n {
        for j in -n..=n {
            for k in -4..=4 {
                let p = game.astronaut + side * (f64::from(i) * step) + other * (f64::from(j) * step) + up * (f64::from(k) * 12.0);
                let pos = chunks.grid.chunk(p);
                if !chunks.chunks.contains_key(&pos) {
                    wanted.insert(pos);
                }
            }
        }
    }
    let generated: Vec<_> = wanted.into_iter().map(|pos| (pos, ChunkData::generate(pos, &game.generator, game.planet.radius_m))).collect();
    if !generated.is_empty() {
        chunks.seed(generated);
    }
}

/// Steps physics and the agent for `seconds` of game time.
pub fn run(agent: &mut Agent, game: &mut Game, chunks: &mut ChunkStreamer, seconds: f64) {
    let dt = crate::core::clock::STEP_S;
    let mut t = 0.0;
    let mut streamed = 0.0;
    let mut last = game.astronaut;
    while t < seconds {
        game.step_grounded(dt, Some(chunks));
        agent.tick(game, chunks, dt, t);
        t += dt;
        if std::env::var_os("AETHER_AGENT_DEBUG").is_some() && (t % 2.0) < dt {
            let up = game.astronaut.normalize();
            let flat = |v: DVec3| (v - up * v.dot(up)).normalize_or_zero();
            let moved = flat(game.astronaut - last);
            let want = flat(agent.heading - game.astronaut);
            let (_, bearing) = game.bearing_to(agent.heading);
            eprintln!("[AGENT STEER] {t:>6.1}s moved {:.1} m, along goal {:.2}, bearing {:.2}, yaw {:.2}", (game.astronaut - last).length(), moved.dot(want), bearing, game.yaw);
            last = game.astronaut;
            eprintln!(
                "[AGENT BODY] {t:>6.1}s v={:.2} grounded={} crouched={} swim={} input fwd={} up={} sprint={} load={:.2} stamina={:.0}",
                game.foot_velocity.length(),
                game.grounded,
                game.crouched,
                game.swimming,
                game.input.forward,
                game.input.up,
                game.input.sprint,
                game.inventory.weight_kg() / game.inventory.capacity_kg,
                game.stamina
            );
        }
        if t - streamed > 3.0 {
            streamed = t;
            stream_around(game, chunks, 48.0);
        }
        if game.health <= 0.0 {
            game.respawn();
        }
    }
}

#[test]
fn agent_settles_mines_and_starts_the_house() {
    let (mut game, mut chunks) = world(72, 0, 60.0);
    let mut agent = Agent::new("teste", 7);
    run(&mut agent, &mut game, &mut chunks, 600.0);
    for line in agent.log.iter().filter(|l| !l.contains("novo item")).take(60) {
        eprintln!("{line}");
    }
    let (done, total) = agent.progress(&chunks);
    eprintln!("stats {:?} base {done}/{total}", agent.stats);
    for st in game.inventory.slots.iter().filter(|s| s.count > 0) {
        eprintln!("bag {} x{} family {:?} placeable {} stone {}", item_name(st.id), st.count, crate::crafting::family_of(st.id), crate::items::is_placeable(st.id), Mat::Stone.accepts(st.id));
    }
    eprintln!("drops on ground: {}", game.drops.items.len());
    let home = agent.memory.home.unwrap();
    let mut shown = 0;
    for p in agent.plan.pieces.iter().filter(|p| p.mat != Mat::Air) {
        let cell = senses::offset(&chunks, home, p.at);
        let v = senses::block(&chunks, cell);
        if v.is_some_and(|v| p.mat.satisfied_by(v) || agent.mat_for(p.mat).satisfied_by(v) || matches!(p.mat, Mat::Planks | Mat::Log) && Mat::Stone.satisfied_by(v)) {
            continue;
        }
        eprintln!("todo {:?} {:?} {:?} now {:?} hopeless {}", p.stage, p.mat, p.at, v.map(|v| item_name(v.id)), agent.memory.hopeless(cell));
        shown += 1;
        if shown > 12 {
            break;
        }
    }
    assert!(agent.memory.home.is_some(), "never chose a site");
    assert!(agent.stats.broken >= 10, "mined too little: {:?}", agent.stats);
    assert!(agent.stats.placed >= 5, "built nothing: {:?}", agent.stats);
}

/// One game hour on the real new-game planet; writes a playtest report to
/// `target/bot_playtest_<seed>.log`. Run with
/// `AETHER_BOT_SEED=<n> cargo test --release agent_plays_one_hour -- --ignored`.
#[test]
#[ignore]
fn agent_plays_one_hour() {
    use std::fmt::Write as _;
    let seed: u64 = std::env::var("AETHER_BOT_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(12345);
    let seconds: f64 = std::env::var("AETHER_BOT_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(3600.0);
    let planet = crate::navigation::MothershipNavigationController::new(seed).planets()[0].clone();
    let mut game = Game::new(planet, seed);
    game.mode = Mode::Foot;
    game.first_person = true;
    let dir = game.dry_ground(DVec3::new(0.3, 0.2, 1.0).normalize());
    let ground = game.generator.surface_radius(crate::core::math::Vec3d::new(dir.x, dir.y, dir.z), game.planet.radius_m);
    game.astronaut = dir * (ground + 1.8);
    let mut chunks = ChunkStreamer::new(seed, game.planet.seed, game.planet.radius_m, None);
    stream_around(&game, &mut chunks, 60.0);
    let mut agent = Agent::new("bot", seed);
    let mut out = String::new();
    let _ = writeln!(out, "# Bot playtest seed {seed}, planeta raio {:.0} m, gravidade {:.1} m/s², {seconds:.0} s de jogo", game.planet.radius_m, game.planet.surface_gravity_m_s2);
    let start_items: std::collections::BTreeMap<u16, u32> = game.inventory.slots.iter().filter(|s| s.count > 0).fold(Default::default(), |mut m, s| {
        *m.entry(s.id).or_default() += u32::from(s.count);
        m
    });
    let _ = writeln!(out, "kit inicial: {}", start_items.iter().map(|(id, n)| format!("{}×{n}", item_name(*id))).collect::<Vec<_>>().join(", "));
    let _ = writeln!(out, "\n## Linha do tempo (a cada 2 min)\nmin | objetivo | vida | fome | noite | quebrou | colocou | fabricou | fundiu | comeu | base | setores | itens vistos | kg | mortes");
    let dt = crate::core::clock::STEP_S;
    let (mut t, mut streamed, mut deaths, mut next_snap) = (0.0, 0.0, 0u32, 0.0);
    let mut night_s = 0.0;
    let mut min_hunger: f64 = 100.0;
    let mut min_health: f64 = 100.0;
    while t < seconds {
        game.step_grounded(dt, Some(&chunks));
        agent.tick(&mut game, &mut chunks, dt, t);
        t += dt;
        min_hunger = min_hunger.min(game.hunger);
        min_health = min_health.min(game.health);
        if Body::is_night(&game) {
            night_s += dt;
        }
        if t - streamed > 3.0 {
            streamed = t;
            stream_around(&game, &mut chunks, 48.0);
        }
        if std::env::var_os("AETHER_AGENT_DEBUG").is_some() && (t % 2.0) < dt {
            eprintln!(
                "[AGENT BODY] {t:>6.1}s v={:.2} grounded={} crouched={} swim={} fwd={} up={} load={:.2} hp={:.0} food={:.0}",
                game.foot_velocity.length(),
                game.grounded,
                game.crouched,
                game.swimming,
                game.input.forward,
                game.input.up,
                game.inventory.weight_kg() / game.inventory.capacity_kg,
                game.health,
                game.hunger
            );
        }
        if game.health <= 0.0 {
            deaths += 1;
            let _ = writeln!(out, "!! morte aos {:.1} min: {}", t / 60.0, game.death_cause());
            game.respawn();
        }
        if t >= next_snap {
            next_snap += 120.0;
            let (done, total) = agent.progress(&chunks);
            let s = &agent.stats;
            let _ = writeln!(
                out,
                "{:>3.0} | {} | {:.0} | {:.0} | {} | {} | {} | {} | {} | {} | {done}/{total} | {} | {} | {:.0}/{:.0} | {deaths}",
                t / 60.0,
                agent.goal,
                game.health,
                game.hunger,
                if Body::is_night(&game) { "sim" } else { "não" },
                s.broken,
                s.placed,
                s.crafted,
                s.smelted,
                s.meals,
                agent.memory.sectors_seen(),
                agent.memory.discovered.len(),
                game.inventory.weight_kg(),
                game.inventory.capacity_kg
            );
        }
    }
    let (done, total) = agent.progress(&chunks);
    let _ = writeln!(out, "\n## Final\nstats {:?}\nbase {done}/{total} peças, mortes {deaths}, fome mínima {min_hunger:.0}, vida mínima {min_health:.0}, noite {:.0} min", agent.stats, night_s / 60.0);
    // Trava de regressão: antes do conserto da saída da casa o bot parava em
    // 94/382 peças; hoje chega a ~299. Falhar aqui = o replay estagnou.
    assert!(done >= 250, "o bot estagnou em {done}/{total} peças");
    let _ = writeln!(out, "estações conhecidas: {}", agent.memory.stations.keys().map(|id| item_name(*id)).collect::<Vec<_>>().join(", "));
    let _ = writeln!(out, "desistências: {}", agent.memory.gave_up.iter().cloned().collect::<Vec<_>>().join(", "));
    let _ = writeln!(out, "itens descobertos ({}): {}", agent.memory.discovered.len(), agent.memory.discovered.iter().map(|id| item_name(*id)).collect::<Vec<_>>().join(", "));
    let _ = writeln!(out, "mochila: {}", game.inventory.slots.iter().filter(|s| s.count > 0).map(|s| format!("{}×{}", item_name(s.id), s.count)).collect::<Vec<_>>().join(", "));
    let _ = writeln!(out, "\n## Diário do bot (sem 'novo item')");
    let mut last = String::new();
    for line in agent.log.iter().filter(|l| !l.contains("novo item")) {
        let body = line.split_once(']').map_or(line.as_str(), |(_, b)| b);
        if body != last {
            let _ = writeln!(out, "{line}");
            last = body.to_string();
        }
    }
    let path = format!("target/bot_playtest_{seed}.log");
    std::fs::write(&path, &out).unwrap();
    eprintln!("{out}");
    eprintln!("relatório: {path}");
}

#[test]
#[ignore]
fn chunk_generation_cost() {
    let planet = crate::navigation::MothershipNavigationController::new(12345).planets()[0].clone();
    let mut game = Game::new(planet, 12345);
    let dir = game.dry_ground(DVec3::new(0.3, 0.2, 1.0).normalize());
    let ground = game.generator.surface_radius(crate::core::math::Vec3d::new(dir.x, dir.y, dir.z), game.planet.radius_m);
    game.astronaut = dir * (ground + 1.8);
    let chunks = ChunkStreamer::new(12345, game.planet.seed, game.planet.radius_m, None);
    let up = game.astronaut.normalize();
    let side = up.any_orthonormal_vector();
    let mut pos = Vec::new();
    for i in 0..48 {
        let p = game.astronaut + side * (f64::from(i) * 32.0);
        pos.push(chunks.grid.chunk(p));
    }
    let start = std::time::Instant::now();
    for p in &pos {
        let _ = ChunkData::generate(*p, &game.generator, game.planet.radius_m);
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / pos.len() as f64;
    eprintln!("[GEN] {ms:.2} ms per surface chunk ({} chunks)", pos.len());
    let start = std::time::Instant::now();
    let _ = crate::voxel::workers::generate_batch(&pos, &game.generator, game.planet.radius_m);
    eprintln!("[GEN] batch {:.2} ms per chunk with all cores", start.elapsed().as_secs_f64() * 1000.0 / pos.len() as f64);
    {
        use crate::universe as u;
        let g = &game.generator;
        let rad = game.planet.radius_m;
        type Stamp = fn(&mut ChunkData, crate::voxel::chunk::ChunkPos, &crate::universe::planet::PlanetGenerator, f64);
        let stamps: [(&str, Stamp); 12] = [
            ("formations", u::formations::stamp),
            ("minerals", u::minerals::stamp),
            ("vegetation", u::vegetation::stamp),
            ("ruins", u::ruins::stamp),
            ("wonders", u::wonders::stamp),
            ("landmarks_v9", u::landmarks_v9::stamp),
            ("ruins_v9", u::ruins_v9::stamp),
            ("arches", u::relief_v10::stamp_arches),
            ("structures_v10", u::structures_v10::stamp),
            ("caves", u::caves::decorate_chunk),
            ("formations2", u::formations::stamp),
            ("minerals2", u::minerals::stamp),
        ];
        let base: Vec<_> = pos.iter().map(|p| ChunkData::generate(*p, g, rad)).collect();
        for (name, f) in stamps.iter().take(10) {
            let start = std::time::Instant::now();
            for (p, c) in pos.iter().zip(&base) {
                let mut c = c.clone();
                f(&mut c, *p, g, rad);
            }
            eprintln!("[GEN] stamp {name}: {:.2} ms/chunk", start.elapsed().as_secs_f64() * 1000.0 / pos.len() as f64);
        }
    }
    let r = game.planet.radius_m;
    let dirs: Vec<_> = (0..1024).map(|i| (game.astronaut + side * f64::from(i % 32) + up.cross(side) * f64::from(i / 32)).normalize()).collect();
    let start = std::time::Instant::now();
    let cols: Vec<_> = dirs.iter().map(|d| game.generator.column(crate::core::math::Vec3d::new(d.x, d.y, d.z), r)).collect();
    eprintln!("[GEN] column() {:.1} us each", start.elapsed().as_secs_f64() * 1e6 / 1024.0);
    let start = std::time::Instant::now();
    let g = ground;
    for (d, c) in dirs.iter().zip(&cols) {
        for z in 0..32 {
            let rr = g - 16.0 + f64::from(z);
            let _ = game.generator.voxel_in_column(crate::core::math::Vec3d::new(d.x * rr, d.y * rr, d.z * rr), r, c);
        }
    }
    eprintln!("[GEN] voxel_in_column {:.2} us each (32 per column)", start.elapsed().as_secs_f64() * 1e6 / 32768.0);
}

#[test]
#[ignore]
fn far_ring_cost() {
    let planet = crate::navigation::MothershipNavigationController::new(12345).planets()[0].clone();
    let mut game = Game::new(planet, 12345);
    let dir = game.dry_ground(DVec3::new(0.3, 0.2, 1.0).normalize());
    let ground = game.generator.surface_radius(crate::core::math::Vec3d::new(dir.x, dir.y, dir.z), game.planet.radius_m);
    game.astronaut = dir * (ground + 1.8);
    let registry = crate::rendering::blocks_registry::DynamicBlockRegistry::load_default();
    for i in 0..3 {
        let at = game.astronaut + game.astronaut.normalize().any_orthonormal_vector() * (f64::from(i) * 16.0);
        let start = std::time::Instant::now();
        let mesh = crate::rendering::scene::far_terrain(&game.generator, game.planet.radius_m, at, at, game.basis(), &std::collections::HashMap::new(), &registry);
        eprintln!("[FAR] build {:.0} ms, {} indices", start.elapsed().as_secs_f64() * 1000.0, mesh.indices.len());
    }
}
