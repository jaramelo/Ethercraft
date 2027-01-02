//! Opt-in automated QA scenarios (`AETHER_SMOKE_SCENARIO`) and the walk
//! benchmark (`AETHER_BENCH_WALK`). They drive the game through its own
//! actions only, never through operating-system input. Nothing here runs in
//! a normal session: every scenario is gated by an environment variable.
use super::*;
use crate::rendering::journey::Journey;

pub(super) struct Diagnostics {
    pub smoke: String,
    pub smoke_start: Instant,
    pub smoke_stage: i32,
    pub smoke_mark: Instant,
    pub smoke_hull_anchor: Option<DVec3>,
    pub bench_walk_s: Option<f64>,
    pub bench_frames: Vec<f64>,
    pub bench_last: Instant,
    pub bench_origin: DVec3,
    pub bench_check: (Instant, DVec3),
    pub bench_path: f64,
    pub bench_turns: u32,
    pub bench_chunks_max: usize,
    /// `AETHER_UI_SHOT`: interface screen to open once landed on foot.
    pub ui_shot: Option<String>,
    pub ui_shot_done: bool,
    pub spring_found: bool,
    pub wonder_found: bool,
    /// AETHER_CHAT="/cmd a;/cmd b": typed one by one after landing (playtests).
    chat_step: usize,
    chat_next: Option<Instant>,
    /// AETHER_AUTOPLAY_SECONDS: the QA bot playing survival after landing.
    autoplay: Option<super::autoplay::Autoplay>,
}

impl Diagnostics {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            smoke: std::env::var("AETHER_SMOKE_SCENARIO").unwrap_or_default(),
            smoke_start: now,
            smoke_stage: 0,
            smoke_mark: now,
            smoke_hull_anchor: None,
            bench_walk_s: std::env::var("AETHER_BENCH_WALK").ok().and_then(|v| v.parse::<f64>().ok()),
            bench_frames: Vec::new(),
            bench_last: now,
            bench_origin: DVec3::ZERO,
            bench_check: (now, DVec3::ZERO),
            bench_path: 0.0,
            bench_turns: 0,
            bench_chunks_max: 0,
            ui_shot: std::env::var("AETHER_UI_SHOT").ok(),
            ui_shot_done: false,
            spring_found: false,
            chat_step: 0,
            chat_next: None,
            autoplay: None,
            wonder_found: false,
        }
    }

    /// Advances the active smoke scenario by one frame.
    #[allow(clippy::too_many_arguments)]
    pub fn smoke_step(
        &mut self,
        now: Instant,
        game: &mut Game,
        chunks: &mut ChunkStreamer,
        viewport: &mut Viewport,
        app_state: &mut AppState,
        journey: &mut Option<Journey>,
        save_dir: Option<&std::path::Path>,
        target: &winit::event_loop::EventLoopWindowTarget<()>,
    ) {
        // Diagnostic: AETHER_REFIT=<bits> shows those ship modules installed.
        if let Some(bits) = std::env::var("AETHER_REFIT").ok().and_then(|v| v.parse::<u32>().ok()) {
            game.ship_systems.refit = bits & crate::ship_modules::ALL;
        }
        // Interface screenshots: once on foot after the landing, open the
        // requested screen (the open inventory then pauses the scenario).
        if let Some(shot) = self.ui_shot.clone() {
            if !self.ui_shot_done && game.mode == Mode::Foot && game.transfer.is_none() && self.smoke_stage >= 2 {
                self.ui_shot_done = true;
                let el = crate::fabrication::ELEMENT_BASE;
                for (id, n) in [(el, 300), (el + 3, 120), (el + 7, 40), (crate::fabrication::FILAMENT, 12)] {
                    for _ in 0..n {
                        game.inventory.add_block(id);
                    }
                }
                game.depot.items.extend([(el + 1, 900), (el + 5, 64), (crate::fabrication::BENCH_FRAME, 3), (1, 128)]);
                if std::env::var_os("AETHER_SURFACE_REPORT").is_some() {
                    // Top-block census in a 40 m square around the player.
                    let seed = game.planet.seed;
                    let up = game.astronaut.normalize();
                    let east = up.cross(if up.z.abs() > 0.95 { DVec3::X } else { DVec3::Z }).normalize();
                    let north = up.cross(east);
                    let mut counts = std::collections::BTreeMap::<u16, u32>::new();
                    for i in -20..=20 {
                        for j in -20..=20 {
                            let p = (game.astronaut + east * f64::from(i) + north * f64::from(j)).normalize();
                            let column = game.generator.column(crate::core::math::Vec3d::new(p.x, p.y, p.z), game.planet.radius_m);
                            *counts.entry(column.surface_block()).or_insert(0) += 1;
                        }
                    }
                    let mut top: Vec<_> = counts.into_iter().collect();
                    top.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
                    eprintln!(
                        "[SURFACE] marker={:#06x} class={} v8={} v9={} scenic={} geology={} biosphere={} turf_here={}",
                        seed >> 48,
                        game.planet.class().id,
                        crate::universe::formation::v8(seed),
                        crate::universe::formation::v9(seed),
                        crate::universe::formation::scenic(seed),
                        crate::universe::formation::geology(seed),
                        crate::universe::ecology::biosphere(seed),
                        crate::universe::ecology::turf(seed, crate::core::math::Vec3d::new(game.astronaut.x, game.astronaut.y, game.astronaut.z)),
                    );
                    eprintln!("[SURFACE] context={:?}", crate::universe::planet_context::get(seed));
                    eprintln!("[SURFACE] founder={:?}", crate::universe::seed_world::founder(seed));
                    let biome = game.generator.biome_at(crate::core::math::Vec3d::new(game.astronaut.x, game.astronaut.y, game.astronaut.z));
                    for niche in 0..crate::universe::wildlife::land_niches(seed) {
                        let a = crate::universe::species::fauna(seed, biome, niche);
                        eprintln!("[SURFACE] fauna {niche}: {} {:?} · {}", a.name, a.body, a.taxon.summary());
                    }
                    for (id, n) in top.iter().take(6) {
                        eprintln!("[SURFACE] {id} {:?} x{n}", crate::items::definition(*id).map(|d| d.name));
                    }
                }
                match shot.as_str() {
                    "controls" => game.controls_open = true,
                    "demiurgo" | "demiurgo-planeta" | "demiurgo-especie" | "demiurgo-planeta-gerar" | "demiurgo-especie-gerar" | "demiurgo-criacoes" => {
                        game.set_demiurge(true);
                        game.demiurge.open = true;
                        viewport.hud_ui.demiurge.open(shot.trim_start_matches("demiurgo").trim_start_matches('-'));
                    }
                    "config" => {
                        game.rebinding = Some(0);
                        viewport.menu_ui.open_settings();
                        *app_state = AppState::Paused;
                    }
                    "modos" => {
                        viewport.menu_ui.open_modes();
                        *app_state = AppState::Paused;
                    }
                    "hud" => {}
                    // A hostile near by: detector, radar and name.
                    "alerta" => {
                        let at = game.astronaut + game.forward_direction() * 18.0;
                        game.enemies.spawn(crate::simulation::enemies::EnemyKind::Wendigo, at);
                        game.landing_site = Some((game.astronaut + game.forward_direction() * 120.0 + game.right_direction() * 30.0).to_array());
                    }
                    "atualizacoes" => {
                        viewport.menu_ui.open_updates();
                        *app_state = AppState::Paused;
                    }
                    "creditos" => {
                        viewport.menu_ui.open_credits();
                        *app_state = AppState::Paused;
                    }
                    // A dive in the nearest deep sea.
                    "mergulho" => {
                        eprintln!("[DIVE] {}", game.visit_sea());
                        let (up, r) = (game.astronaut.normalize(), game.planet.radius_m);
                        let (e, n) = crate::universe::v10::frame(up);
                        let deep = (1..20_000).find_map(|i| {
                            let (far, turn) = (f64::from(i) * 6.0, f64::from(i) * 2.399_963);
                            let there = (up * r + (e * turn.cos() + n * turn.sin()) * far).normalize();
                            let c = game.generator.column(crate::core::math::Vec3d::new(there.x, there.y, there.z), r);
                            c.liquid().filter(|(_, level)| level - c.ground() > 64.0).map(|l| there * (l.1 - 58.0))
                        });
                        eprintln!("[DIVE] deep={}", deep.is_some());
                        if let Some(at) = deep { game.astronaut = at; }
                        game.first_person = true;
                    }
                    // The planet map with two marks and the way to the first.
                    "mapa" => {
                        let up = game.astronaut.normalize();
                        let side = up.any_orthonormal_vector();
                        for (east, north) in [(2600.0, 900.0), (-700.0, 1500.0)] {
                            let d = (up + (side * east + up.cross(side) * north) / game.planet.radius_m).normalize();
                            game.mark_waypoint(d * game.planet.radius_m);
                        }
                        if let Some(m) = game.marks().first().cloned() {
                            if game.plan_route(m.at, m.title()).is_ok() {
                                game.route.as_mut().expect("just planned").chosen = Some(0);
                            }
                        }
                        viewport.ui.open_scanner_local(up);
                        game.inventory.set_creative(false);
                    }
                    // The flight panel, held in the air (see below).
                    voo if voo.starts_with("voo") => {
                        game.mode = Mode::Ship;
                        if let Some(s) = std::env::var("AETHER_SHIP_HULL").ok().and_then(|v| v.parse().ok()) {
                            game.ship_systems.craft.hull = s;
                        }
                    }
                    "craft" => {
                        game.inventory.set_creative(false);
                        game.inventory_open = true;
                        viewport.hud_ui.select_tab("craft");
                    }
                    "dossie" => {
                        game.progress.phyla = (0..216).step_by(7).collect();
                        game.journal_open = true;
                    }
                    "nav" => {
                        let answered = game.navigation.planets().iter().map(|p| p.seed).step_by(2).take(2).collect();
                        game.progress.ruin_planets = answered;
                        game.navigation.toggle_panel();
                    }
                    // A small working colony ahead; "base" opens its panel.
                    "base" | "aparelhos" => {
                        use crate::voxel::{block::Voxel, interaction::Cell};
                        let (ahead, side) = (game.forward_direction(), game.right_direction());
                        let all: Vec<u16> = crate::compendium::devices().collect();
                        for (i, id) in all.iter().step_by(all.len() / 20).enumerate() {
                            let p = game.astronaut + ahead * (5.0 + (i / 7) as f64 * 2.0) + side * ((i % 7) as f64 - 3.0) * 1.6;
                            let floor = chunks.ground_below(p.normalize(), p.length() + 6.0, &game.generator, game.planet.radius_m);
                            let cell = Cell::at(chunks.grid, p.normalize() * (floor + 0.5));
                            let block = Voxel { id: *id, orientation: 0, state_data: 0 };
                            if matches!(chunks.edit(cell.chunk, cell.xyz, block), Ok(true)) {
                                game.open_device(cell, block);
                            }
                        }
                        if let Some(b) = game.progress.gear.bases.first_mut() {
                            [(534, 80), (540, 30), (563, 25), (530, 40)].into_iter().for_each(|(id, n)| { b.put(id, n); });
                        }
                        // The open window pauses the world: let it work first.
                        for _ in 0..8 {
                            game.tick_world(1.0, chunks);
                        }
                        game.inventory_open = shot == "base";
                    }
                    // A buried town: its kiosk, a hall, the vault.
                    "cidade" | "cidade-sala" | "cidade-cofre" => {
                        eprintln!("[TOWN] {}", game.visit_town());
                        let radius = game.planet.radius_m;
                        let grid = crate::voxel::cubesphere::Grid::new(radius);
                        if let Some(t) = crate::universe::warren::closest(&game.generator, radius, game.astronaut) {
                            let at = match shot.as_str() {
                                "cidade-sala" => t.rooms().last(),
                                "cidade-cofre" => Some(t.heart()),
                                _ => None,
                            };
                            if let Some(c) = at {
                                game.astronaut = t.position(grid, (c.0 + 1, c.1 + 1, c.2 + 1));
                            }
                            // The town must be there before anybody falls through it.
                            let here = grid.chunk(game.astronaut);
                            let around = (0..27).map(|i| grid.offset(here, [16; 3], [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1].map(|d| d * 32)).0);
                            chunks.seed(around.map(|pos| (pos, crate::voxel::chunk::ChunkData::generate(pos, &game.generator, radius))));
                            let (east, _, north) = game.basis();
                            let look = t.position(grid, if shot == "cidade" { t.door() } else { (at.unwrap().0, at.unwrap().1 - 3, at.unwrap().2) }) - game.astronaut;
                            (game.yaw, game.pitch) = (look.dot(east).atan2(look.dot(north)), -0.1);
                        }
                        game.first_person = shot != "cidade";
                    }
                    // Riding the first land vehicle, seen from behind.
                    "veiculo" => {
                        let ride = crate::compendium::ids().find(|id| crate::game::gear::ride(*id).is_some());
                        game.inventory.slots[0] = crate::inventory::Stack { id: ride.unwrap_or(0), count: 1, wear: 0 };
                        game.inventory.selected = 0;
                        game.try_eat();
                        game.first_person = false;
                    }
                    tab => {
                        if tab.starts_with("itens") {
                            game.inventory.set_creative(true);
                        }
                        if tab == "suit" {
                            for id in crate::compendium::ids().filter(|id| crate::game::gear::is_worn(*id)).step_by(7).take(14) {
                                game.inventory.slots[20] = crate::inventory::Stack { id, count: 1, wear: 0 };
                                game.put_on(20);
                            }
                        }
                        if matches!(tab, "route" | "ship") {
                            game.pin(Some(crate::game::workshop::Project::Module(crate::ship_modules::SENSOR)));
                            if let Some(r) = crate::crafting::all_recipes().find(|r| r.result == crate::fabrication::FILAMENT) {
                                game.order_batches(r, 3);
                            }
                        }
                        game.inventory_open = true;
                        viewport.hud_ui.select_tab(tab);
                    }
                }
            }
            if self.ui_shot_done && shot.starts_with("voo") && game.mode == Mode::Ship && game.altitude() < shot[3..].parse().unwrap_or(70.0) {
                game.ship += game.ship.normalize() * 2.0_f64.max(shot[3..].parse().unwrap_or(0.0) * 0.02);
                game.ship_velocity = game.forward_direction() * 14.0;
            }
            // Flown over the land at this speed, for counting what is missing.
            if let Some(speed) = std::env::var("AETHER_SHOT_SPEED").ok().and_then(|v| v.parse::<f64>().ok()).filter(|_| self.ui_shot_done && shot.starts_with("voo") && game.mode == Mode::Ship) {
                let up = game.ship.normalize();
                let ahead = (game.forward_direction() - up * game.forward_direction().dot(up)).normalize_or_zero();
                // The physics carries the ship along; here only the height is held.
                let to = game.ship.normalize();
                let ground = game.generator.exterior_radius(crate::core::math::Vec3d::new(to.x, to.y, to.z), game.planet.radius_m);
                game.ship = to * (ground + shot[3..].parse::<f64>().unwrap_or(70.0));
                game.ship_velocity = ahead * speed;
            }
            // Optional: hover above the nearest v9 prismatic hot spring.
            if self.ui_shot_done {
                if let Ok(script) = std::env::var("AETHER_CHAT") {
                    let lines: Vec<&str> = script.split(';').map(str::trim).filter(|l| !l.is_empty()).collect();
                    let delay = std::env::var("AETHER_CHAT_DELAY").ok().and_then(|v| v.parse().ok()).unwrap_or(4.0);
                    let next = *self.chat_next.get_or_insert(now + std::time::Duration::from_secs_f64(delay));
                    if self.chat_step < lines.len() && now >= next {
                        let line = lines[self.chat_step];
                        let n: Vec<f64> = line.split(' ').skip(1).filter_map(|v| v.parse().ok()).collect();
                        let mut pause = 0.7;
                        match line.split(' ').next() {
                            // `look <turn> <pitch> [1 = first person]` aims a capture.
                            Some("look") => {
                                game.yaw += n[0];
                                game.pitch = n[1];
                                game.first_person = n.len() > 2;
                                game.creative_flying = true;
                            }
                            Some("wait") => pause = n[0],
                            // `ride <start of its name>`: in hand and mounted.
                            Some("ride") => {
                                let name = line.trim_start_matches("ride ");
                                let id = crate::compendium::ids().find(|id| crate::items::definition(*id).is_some_and(|d| d.name.starts_with(name))).unwrap_or(0);
                                game.inventory.slots[0] = crate::inventory::Stack { id, count: 1, wear: 0 };
                                game.inventory.selected = 0;
                                eprintln!("[CHAT] {line} -> {id} {}", game.try_eat());
                            }
                            // `hold <start of its name>`, then `press fire|aim|reload|strike|none`.
                            Some("hold") => {
                                let name = line.trim_start_matches("hold ");
                                let id = (500..600).chain(crate::arsenal::ids()).chain(crate::compendium::ids()).find(|id| crate::items::definition(*id).is_some_and(|d| d.name.starts_with(name))).unwrap_or(0);
                                game.inventory.slots[0] = crate::inventory::Stack { id, count: 1, wear: 0 };
                                game.inventory.selected = 0;
                                eprintln!("[CHAT] {line} -> {id}");
                            }
                            // `deck <x> <z> <yaw> <pitch>` on the mothership, `cabin <x> <z> <yaw> <pitch>` standing.
                            Some("deck") => {
                                if let Some(grid) = &game.mothership {
                                    let deck = (-grid.half_sizes[1] + 1) as f64 + crate::core::player::PLAYER_TORSO_HEIGHT_M;
                                    game.astronaut = grid.to_world(DVec3::new(n[0], deck, n[1]));
                                }
                                (game.yaw, game.pitch, game.first_person) = (n[2], n[3], true);
                            }
                            Some("cabin") => {
                                game.cabin.at = [n[0], n[1]];
                                (game.yaw, game.pitch) = (n[2], n[3]);
                            }
                            // `face <n>`: the n-th thing with a name in the sky.
                            Some("face") => {
                                let marks = game.marks();
                                if let Some(m) = marks.get(n[0] as usize) {
                                    let d = (m.at - game.position()).normalize();
                                    let (e, u, north) = game.basis();
                                    (game.yaw, game.pitch) = (d.dot(e).atan2(d.dot(north)), d.dot(u).asin());
                                }
                                eprintln!("[CHAT] {:?}", marks.iter().map(|m| &m.name).collect::<Vec<_>>());
                            }
                            Some("press") => match line.trim_start_matches("press ") {
                                "fire" => game.input.trigger = true,
                                "aim" => game.input.aim = true,
                                "reload" => game.start_reload(),
                                "use" => eprintln!("[CHAT] use {}", game.interact()),
                                "seat" => eprintln!("[CHAT] seat {}", game.toggle_seat()),
                                "land" => eprintln!("[CHAT] land {}", game.begin_landing_below()),
                                "pulse" => eprintln!("[CHAT] pulse {}", game.pulse()),
                                "jump" => eprintln!("[CHAT] jump {}", game.star_leap()),
                                "strike" => game.swing_arm(),
                                // One of each build, struck down ahead: repeat it to catch the fall.
                                "fell" => {
                                    use crate::simulation::enemies::EnemyKind as K;
                                    let (_, side, up) = game.directions();
                                    let ahead = game.forward_direction();
                                    let ahead = (ahead - up * ahead.dot(up)).normalize();
                                    for (i, kind) in [K::Wolf, K::EnforcerMech, K::ScoutDrone].into_iter().enumerate() {
                                        game.enemies.spawn(kind, game.astronaut + ahead * 4.0 + side * (i as f64 - 1.0) * 2.0 - up * 0.6);
                                        game.fell_enemy(game.enemies.items.len() - 1);
                                    }
                                }
                                "front" => (game.first_person, game.camera_front) = (false, true),
                                _ => (game.input.trigger, game.input.aim) = (false, false),
                            },
                            _ => {
                                let before = game.chat.log.len();
                                game.chat.open_with(line);
                                crate::chat::submit(game);
                                game.chat.open = false;
                                eprintln!("[CHAT] {line} -> {:?}", &game.chat.log[before.min(game.chat.log.len())..]);
                            }
                        }
                        self.chat_step += 1;
                        self.chat_next = Some(now + std::time::Duration::from_secs_f64(pause));
                    }
                }
            }
            if self.ui_shot_done && std::env::var_os("AETHER_GOTO_SPRING").is_some() && !self.spring_found {
                self.spring_found = true;
                let up = game.astronaut.normalize();
                let east = up.cross(if up.z.abs() > 0.95 { DVec3::X } else { DVec3::Z }).normalize();
                let north = up.cross(east);
                let radius = game.planet.radius_m;
                let mut best: Option<crate::universe::formations::Formation> = None;
                'search: for ring in 0..24 {
                    for k in 0..(ring * 6).max(1) {
                        let a = k as f64 / (ring * 6).max(1) as f64 * std::f64::consts::TAU;
                        let p = (game.astronaut + (east * a.cos() + north * a.sin()) * (ring as f64 * 120.0)).normalize() * radius;
                        if let Some(f) = crate::universe::formations::discover(&game.generator, radius, p)
                            .into_iter()
                            .find(|f| f.prismatic)
                        {
                            best = Some(f);
                            break 'search;
                        }
                    }
                }
                match best {
                    Some(f) => {
                        eprintln!("[SPRING] prismatic at {:.0} m, radius {:.1}", f.center.distance(game.astronaut), f.radius);
                        game.inventory.set_creative(true);
                        game.creative_flying = true;
                        game.astronaut = f.center + f.center.normalize() * 30.0;
                        game.first_person = true;
                        game.pitch = -1.45;
                    }
                    None => eprintln!("[SPRING] none within 2.9 km"),
                }
            }
            // Optional: frame the nearest v9 natural wonder from the side.
            // AETHER_GOTO_RUIN=1 [AETHER_RUIN_SCALE=Posto|Complexo|Cidadela]:
            // hover beside the nearest v9 modular ruin, facing it.
            if self.ui_shot_done && std::env::var_os("AETHER_GOTO_RUIN").is_some() && !self.wonder_found {
                self.wonder_found = true;
                let want = std::env::var("AETHER_RUIN_SCALE").ok();
                let radius = game.planet.radius_m;
                let mut sites = crate::universe::ruins_v9::sites_within(&game.generator, radius, game.astronaut, 12_000.0);
                if let Some(w) = want.as_deref() {
                    sites.retain(|s| s.scale.label() == w);
                }
                sites.sort_by(|a, b| {
                    let (pa, pb) = (crate::universe::ruins_v9::position(a, radius), crate::universe::ruins_v9::position(b, radius));
                    pa.distance(game.astronaut).total_cmp(&pb.distance(game.astronaut))
                });
                match sites.first() {
                    Some(s) => {
                        let at = crate::universe::ruins_v9::position(s, radius);
                        eprintln!("[RUIN] {} at {:.0} m: {:?}", s.label(), at.distance(game.astronaut), s.room_names());
                        let up = at.normalize();
                        let side = up.cross(if up.z.abs() > 0.95 { DVec3::X } else { DVec3::Z }).normalize();
                        game.inventory.set_creative(true);
                        game.creative_flying = true;
                        game.first_person = true;
                        let back = s.half_extent() as f64 * 1.6 + 14.0;
                        game.astronaut = at + side * back + up * (back * 0.45 + 6.0);
                        let mut best = (f64::MAX, 0.0);
                        for i in 0..144 {
                            game.yaw = i as f64 / 144.0 * std::f64::consts::TAU;
                            let (_, b) = game.bearing_to(at);
                            if b.abs() < best.0 {
                                best = (b.abs(), game.yaw);
                            }
                        }
                        game.yaw = best.1;
                        game.pitch = -0.38;
                    }
                    None => eprintln!("[RUIN] none within 12 km"),
                }
            }
            if self.ui_shot_done && std::env::var_os("AETHER_GOTO_WONDER").is_some() && !self.wonder_found {
                self.wonder_found = true;
                use crate::universe::landmarks_v9 as lm;
                let up = game.astronaut.normalize();
                let east = up.cross(if up.z.abs() > 0.95 { DVec3::X } else { DVec3::Z }).normalize();
                let north = up.cross(east);
                let radius = game.planet.radius_m;
                let skip: usize = std::env::var("AETHER_GOTO_WONDER").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                let mut found = Vec::new();
                let rings: usize = std::env::var("AETHER_WONDER_RINGS").ok().and_then(|v| v.parse().ok()).unwrap_or(5);
                for ring in 0..rings {
                    for k in 0..(ring * 8).max(1) {
                        let a = k as f64 / (ring * 8).max(1) as f64 * std::f64::consts::TAU;
                        let p = (game.astronaut + (east * a.cos() + north * a.sin()) * (ring as f64 * 900.0)).normalize() * radius;
                        if let Some(s) = lm::nearest(&game.generator, radius, p, 2000.0) {
                            if !found.iter().any(|f: &lm::Site| f.key == s.key) {
                                found.push(s);
                            }
                        }
                    }
                }
                if let Ok(shape) = std::env::var("AETHER_WONDER_SHAPE") {
                    found.retain(|s| format!("{:?}", s.def().shape) == shape);
                }
                match found.get(skip.min(found.len().saturating_sub(1))) {
                    Some(s) => {
                        let def = s.def();
                        eprintln!("[WONDER] nº {} {} ({:?}, {:.0} m) at {:.0} m; {} found", def.id, def.name, def.shape, def.size, s.center.distance(game.astronaut), found.len());
                        let sup = s.center.normalize();
                        let side = sup.cross(if sup.z.abs() > 0.95 { DVec3::X } else { DVec3::Z }).normalize();
                        game.inventory.set_creative(true);
                        game.creative_flying = true;
                        game.first_person = true;
                        // AETHER_WONDER_DIST views it from afar (far-LOD silhouette check).
                        let far = std::env::var("AETHER_WONDER_DIST").ok().and_then(|v| v.parse::<f64>().ok());
                        game.astronaut = match far {
                            Some(d) => s.center + side * d + sup * 14.0,
                            None => s.center + side * (def.size * 1.7 + 20.0) + sup * (def.size * 0.35 + 8.0),
                        };
                        // Turn to face the wonder.
                        let mut best = (f64::MAX, 0.0);
                        for i in 0..144 {
                            game.yaw = i as f64 / 144.0 * std::f64::consts::TAU;
                            let (_, b) = game.bearing_to(s.center);
                            if b.abs() < best.0 {
                                best = (b.abs(), game.yaw);
                            }
                        }
                        game.yaw = best.1;
                        game.pitch = if far.is_some() { -0.04 } else { -0.22 };
                    }
                    None => eprintln!("[WONDER] none within ~4 km"),
                }
            }
            // Hold on the ground for the capture instead of flying home.
            if self.ui_shot_done {
                game.input = crate::game::Input { trigger: game.input.trigger, aim: game.input.aim, ..Default::default() };
                // Optional framing for landscape captures (radians).
                let angle = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<f64>().ok());
                if let Some(pitch) = angle("AETHER_SHOT_PITCH") {
                    game.pitch = pitch;
                }
                if let Some(yaw) = angle("AETHER_SHOT_YAW") {
                    game.yaw = yaw;
                }
                // AETHER_SHOT_SUN=<elevation>: a low sun, seen head on.
                if let Some(height) = angle("AETHER_SHOT_SUN") {
                    let at = game.astronaut.to_array();
                    let mut best = (f64::MAX, 0.0);
                    for i in 0..720 {
                        let f = i as f64 / 720.0;
                        game.environment.set_day_fraction(f, at);
                        let miss = (game.environment.sun_elevation(at) - height).abs();
                        if miss < best.0 {
                            best = (miss, f);
                        }
                    }
                    game.environment.set_day_fraction(best.1, at);
                    let (sun, (east, _, north)) = (game.environment.sun_direction(), game.render_basis());
                    game.yaw = sun.dot(east).atan2(sun.dot(north)) + angle("AETHER_SHOT_YAW").unwrap_or(0.0);
                }
                return;
            }
        }
        if self.smoke=="library" && self.smoke_stage==0 {
            viewport.menu_ui.open_library();
            (*app_state)=AppState::MainMenu;
            self.smoke_stage=1;
        }
        if self.smoke == "creative" {
            if self.smoke_stage == 0 && self.smoke_start.elapsed().as_secs_f64() > 2.0 {
                game.inventory.set_creative(true); game.inventory.equip_creative(159);
                game.creative_flying = true; game.inventory_open = true;
                self.smoke_stage = 1;
            }
            if self.smoke_start.elapsed().as_secs_f64() > 12.0 {
                crate::session_save::save(&*game, save_dir.as_deref(), true);
                eprintln!("[SMOKE COMPLETE] creative catalog={}, equipped={}, slots={}",crate::items::catalog().len(),game.inventory.slots[game.inventory.selected].id,game.inventory.slots.len());
                target.exit();
            }
        } else if self.smoke == "scanner" || self.smoke == "scanner_region" {
            if self.smoke_stage==0 && (*app_state)==AppState::Playing && (*journey).is_none() {
                game.navigation.toggle_panel();
                viewport.ui.open_scanner();
                game.landing_site=Some(crate::rendering::planet_scanner::direction(0.68,0.38).to_array());
                if self.smoke=="scanner_region" {viewport.ui.open_scanner_region(DVec3::from_array(game.landing_site.unwrap()));}
                self.smoke_stage=1; self.smoke_mark=now;
                eprintln!("[SMOKE] scanner open with marked spherical destination.");
            } else if self.smoke_stage==1 && self.smoke_mark.elapsed().as_secs_f64()>14.0 {
                crate::session_save::save(&*game,save_dir.as_deref(),true);
                eprintln!("[SMOKE COMPLETE] scanner rendered; landing marker={:?}",game.landing_site);
                target.exit();
            }
        } else if self.smoke == "craft" {
            if self.smoke_stage == 0 && (*app_state) == AppState::Playing && (*journey).is_none() {
                for (i, (id, count)) in [(198, 6), (1, 3), (217, 3), (181, 7), (209, 2), (266, 4)].into_iter().enumerate() {
                    game.inventory.slots[i + 2] = crate::inventory::Stack { id, count, wear: 0 };
                }
                game.inventory.capacity_kg = 200.0;
                game.inventory_open = true;
                // Aboard, crafting is the Fab-Core printer: print a copper
                // coil from element units (progression P2/P3).
                game.inventory.slots[1] = crate::inventory::Stack { id: crate::fabrication::el::CU, count: 2, wear: 0 };
                let recipe = crate::fabrication::PRINTER_RECIPES.iter().find(|r| r.result == crate::fabrication::COPPER_COIL).unwrap();
                let tier = game.crafting_tier();
                let made = crate::crafting::craft(&mut game.inventory, recipe, tier);
                game.inventory.slots[8] = crate::inventory::Stack { id: 304, count: 1, wear: 0};
                let worn = game.inventory.equip_from(8);
                eprintln!("[SMOKE] printed copper_coil={made} tier={tier} jetpack={worn}");
                self.smoke_stage = 1;
                self.smoke_mark = now;
            } else if self.smoke_stage == 1 && self.smoke_mark.elapsed().as_secs_f64() > 6.0 {
                eprintln!("[SMOKE COMPLETE] craft");
                target.exit();
            }
        } else if self.smoke == "offsite" {
            // Diagnóstico: AETHER_PLANET_CLASS=<id> leva a expedição a
            // um planeta (ou lua) dessa classe na galáxia atual antes do pouso.
            let wanted_class = std::env::var("AETHER_PLANET_CLASS").ok().and_then(|v| v.parse::<u8>().ok());
            if self.smoke_stage == 0 && (*app_state) == AppState::Playing && (*journey).is_none()
                && wanted_class.is_some_and(|class| game.planet.class().id != class)
            {
                let class = wanted_class.unwrap();
                let galaxy = crate::universe::galaxy::Galaxy::with_version(
                    game.navigation.galaxy_seed(),
                    game.navigation.active_system().generation_version,
                );
                let mut found = None;
                'search: for r in 0..=10_i64 {
                    for x in -r..=r { for y in -r..=r { for z in -r..=r {
                        if x.abs().max(y.abs()).max(z.abs()) != r { continue; }
                        let cell = crate::universe::galaxy::GalaxyCell { x, y, z };
                        if let Some(system) = galaxy.system_at(cell) {
                            if let Some(index) = system.planets.iter().position(|p| p.class().id == class) {
                                found = Some((cell, index));
                                break 'search;
                            }
                        }
                    }}}
                }
                match found {
                    Some((cell, index)) => {
                        eprintln!("[WORLDGEN] class {class} found in sector [{}, {}, {}] body {index}", cell.x, cell.y, cell.z);
                        if cell != game.navigation.sector() {
                            jump_world_to_new_system(game, chunks, viewport, save_dir.as_deref(), cell);
                        }
                        jump_world_to_planet(game, chunks, viewport, save_dir.as_deref(), index);
                        crate::rendering::window::dock_mothership(game);
                        game.park_in_orbit();
                    }
                    None => {
                        eprintln!("[WORLDGEN] class {class} not found within 10 sectors");
                        target.exit();
                    }
                }
            } else
            // Marked landing far from the +X meridian, third person.
            if self.smoke_stage == 0 && (*app_state) == AppState::Playing && (*journey).is_none() {
                game.landing_site = Some(crate::rendering::planet_scanner::direction(0.68, 0.38).to_array());
                // Diagnóstico: AETHER_FORCE_SITE="x,y,z" marca o ponto de pouso.
                if let Ok(site) = std::env::var("AETHER_FORCE_SITE") {
                    let parts: Vec<f64> =
                        site.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                    if parts.len() == 3 {
                        game.landing_site = Some([parts[0], parts[1], parts[2]]);
                    }
                }
                // Autoplay mirrors a new player's first descent: no marker.
                if (std::env::var_os("AETHER_AUTOPLAY_SECONDS").is_some() || std::env::var_os("AETHER_NO_MARKER").is_some()) && std::env::var_os("AETHER_FORCE_SITE").is_none() {
                    game.landing_site = None;
                }
                if let Ok(kind) = std::env::var("AETHER_WORLDGEN_SCENE") {
                    let mut mineral_offset = 14.0;
                    // Real generated landforms, not injected screenshot
                    // geometry. A forced site wins over the search so a
                    // capture can target a specific biome; otherwise
                    // search deterministic sites before landing.
                    let mut best = std::env::var_os("AETHER_FORCE_SITE")
                        .and(game.landing_site)
                        .map(|site| {
                            let d = DVec3::from_array(site).normalize();
                            let surface = game.generator.macro_surface_radius(
                                crate::core::math::Vec3d::new(d.x, d.y, d.z),
                                game.planet.radius_m,
                            );
                            (d * surface, 1.0)
                        });
                    if best.is_none() {
                        for i in 0..500 {
                            let y = 1.0 - 2.0 * (i as f64 + 0.5) / 500.0;
                            let r = (1.0-y*y).sqrt(); let a = i as f64 * 2.399963;
                            let d = DVec3::new(r*a.cos(),y,r*a.sin());
                            let core = crate::core::math::Vec3d::new(d.x,d.y,d.z);
                            let surface=game.generator.macro_surface_radius(core,game.planet.radius_m);
                            if game.generator.sea().is_some_and(|(_,level)| surface<game.planet.radius_m+level) { continue; }
                            let home = d*surface;
                            if kind == "forest" {
                                let mask = crate::universe::ecology::sample(game.planet.seed,crate::core::math::Vec3d::new(home.x,home.y,home.z));
                                if best.map_or(true, |(_, score)| mask.forest > score) { best=Some((home,mask.forest)); }
                            } else if kind == "city" || kind == "ruin" {
                                use crate::universe::structures_v10::{nearby, SiteKind};
                                let want = if kind == "city" { SiteKind::City } else { SiteKind::Ruin };
                                if let Some(site) = nearby(&game.generator, game.planet.radius_m, home, 9000.0).into_iter().find(|s| s.kind == want) {
                                    mineral_offset = if kind == "city" { 85.0 } else { 45.0 };
                                    best = Some((site.center, 1.0));
                                    break;
                                }
                            } else if kind == "arbor" {
                                // The densest stand of a v14 lineage (AETHER_ARBOR=<id> picks one).
                                let kelvin = crate::universe::planet::Planet::atmosphere_from_seed(game.planet.seed).surface_temperature_k;
                                let c = crate::universe::ecology::community(&game.generator, game.planet.radius_m, home);
                                let want = std::env::var("AETHER_ARBOR").ok().and_then(|v| v.parse::<usize>().ok());
                                let id = crate::universe::arbor::at(game.planet.seed, kelvin, c.kind.is_damp(), home, 1);
                                if id.is_some_and(|id| want.is_none_or(|w| w == id)) && best.map_or(true, |(_, score)| c.trees > score) {
                                    eprintln!("[WORLDGEN] stand of {} {:?} trees {:.2}", crate::universe::arbor::ARBORS[id.unwrap()].latin, c.kind, c.trees);
                                    best = Some((home, c.trees));
                                }
                            } else if kind == "meadow" {
                                let tufts = crate::universe::ground_cover::discover(game.planet.seed, game.planet.radius_m, home).iter().filter(|p| p.species.is_some()).count() as f64;
                                if best.map_or(true, |(_, most)| tufts > most) { best = Some((home, tufts)); }
                                if tufts > 2500.0 { break; }
                            } else if kind == "shore" {
                                // Open liquid water two to six metres deep.
                                let side = d.cross(DVec3::Z).normalize();
                                let other = d.cross(side);
                                let water = (0..320).map(|k| {
                                    let (a, r) = (f64::from(k % 8) * std::f64::consts::FRAC_PI_4, f64::from(k / 8 + 1) * 12.0);
                                    (home + (side * a.cos() + other * a.sin()) * r).normalize()
                                }).find(|p| {
                                    let column = game.generator.column(crate::core::math::Vec3d::new(p.x, p.y, p.z), game.planet.radius_m);
                                    column.liquid().is_some_and(|(id, level)| id == 270 && (2.0..6.0).contains(&(level - column.ground())))
                                });
                                if let Some(p) = water {
                                    mineral_offset = 32.0;
                                    best = Some((p * surface, 1.0));
                                    break;
                                }
                            } else if kind == "stream" {
                                if let Some(site) = crate::universe::hydrology::survey(&game.generator, game.planet.radius_m, home).into_iter().last() {
                                    mineral_offset = 32.0;
                                    best = Some((site, 1.0));
                                    break;
                                }
                            } else if kind == "river" {
                                if let Some(site) = crate::universe::hydrology::survey(&game.generator,game.planet.radius_m,home).into_iter().next() {
                                    best=Some((site,1.0)); break;
                                }
                            } else if kind == "wonder" {
                                // QA: land outside a cathedral, village or
                                // colossal tree from the 18/11 campaign.
                                // Skip the polar caps: they are flat ice
                                // and hide the architecture's setting.
                                if d.y.abs() > 0.8 {
                                    continue;
                                }
                                let want = std::env::var("AETHER_WONDER_KIND")
                                    .unwrap_or_default()
                                    .to_lowercase();
                                if let Some((site, wonder, _)) =
                                    crate::universe::wonders::nearest_info(
                                        &game.generator,
                                        game.planet.radius_m,
                                        home,
                                        1,
                                    )
                                {
                                    if want.is_empty()
                                        || wonder.label().to_lowercase().contains(&want)
                                    {
                                        eprintln!(
                                            "[WORLDGEN] wonder {} at {:.0} m from sample",
                                            wonder.label(),
                                            site.distance(home)
                                        );
                                        best = Some((site, 1.0));
                                        break;
                                    }
                                }
                            } else if kind == "mineral" {
                                // QA v8: land beside a real mineral-ecology
                                // feature (AETHER_MINERAL_KIND=dune, crystal…).
                                let want = std::env::var("AETHER_MINERAL_KIND").unwrap_or_default().to_lowercase();
                                if let Some(f) = crate::universe::minerals::discover(&game.generator, game.planet.radius_m, home, 30.0)
                                    .into_iter()
                                    .find(|f| want.is_empty() || format!("{:?}", f.kind).to_lowercase().contains(&want))
                                {
                                    eprintln!("[WORLDGEN] mineral {:?} extent {:.1} height {:.1}", f.kind, f.extent, f.height);
                                    mineral_offset = f.extent + 10.0;
                                    best = Some((f.root, 1.0));
                                    break;
                                }
                            } else if let Some(feature) = crate::universe::formations::discover(&game.generator,game.planet.radius_m,home)
                                .into_iter().find(|f| f.spring == (kind == "spring")) {
                                best=Some((feature.center,1.0)); break;
                            }
                        }
                    }
                    if let Some((center,score))=best {
                        self.smoke_hull_anchor=Some(center);
                        let side=center.normalize().cross(DVec3::Z).normalize();
                        game.landing_site=Some(if kind == "wonder" {
                            // Cathedrals and villages are solid wall-to-roof:
                            // land in the dry clearing beside the marker.
                            game.landing_marker(center)
                        } else {
                            // First dry spot around the subject.
                            let other = center.normalize().cross(side);
                            (0..12)
                                .map(|k| f64::from(k) * std::f64::consts::TAU / 12.0)
                                .map(|a| (center + (side * a.cos() + other * a.sin()) * mineral_offset).normalize())
                                .find(|d| {
                                    let c = game.generator.column(crate::core::math::Vec3d::new(d.x, d.y, d.z), game.planet.radius_m);
                                    c.water_level().is_none_or(|w| w <= c.ground())
                                })
                                .unwrap_or((center + side * mineral_offset).normalize())
                                .to_array()
                        });
                        eprintln!("[WORLDGEN] {kind} real site={center:?} score={score:.2}");
                    }
                    game.inventory.set_creative(true);
                }
                if std::env::var_os("AETHER_LAND_RUIN").is_some() {
                    let d = DVec3::from_array(game.landing_site.unwrap()).normalize();
                    let near = d * game.generator.surface_radius(
                        crate::core::math::Vec3d::new(d.x, d.y, d.z),
                        game.planet.radius_m,
                    );
                    if let Some(site) = crate::universe::ruins::nearest(&game.generator, game.planet.radius_m, near, 6) {
                        game.landing_site = Some(game.landing_marker(site));
                        self.smoke_hull_anchor = Some(site);
                    }
                }
                game.begin_transfer(true);
                self.smoke_stage = 1;
            } else if self.smoke_stage == 1 && game.transfer.is_none() && game.altitude() < 5.0 {
                game.interact();
                game.first_person = false;
                if std::env::var_os("AETHER_WORLDGEN_SCENE").is_some() { game.first_person = std::env::var_os("AETHER_THIRD").is_none(); if let Ok(look) = std::env::var("AETHER_THIRD") { game.ship = game.astronaut * 1.001; game.camera_front = true; if look == "bare" { game.inventory.suit = [0; crate::equipment::SUIT_SLOTS]; } }
                    // Capture in local daylight, regardless of which
                    // hemisphere the generated site belongs to. An
                    // explicit AETHER_VISUAL_TIME wins: night captures
                    // need the phase the operator asked for, not noon.
                    if std::env::var_os("AETHER_VISUAL_TIME").is_none() {
                    let position=game.astronaut.to_array();
                    game.environment.set_day_fraction(0.0,position);
                    let c=game.astronaut.normalize().dot(game.environment.sun_direction());
                    game.environment.set_day_fraction(0.25,position);
                    let s=game.astronaut.normalize().dot(game.environment.sun_direction());
                    game.environment.set_day_fraction(s.atan2(c)/std::f64::consts::TAU,position);
                    } else if let Ok(phase)=std::env::var("AETHER_VISUAL_TIME").unwrap_or_default().parse::<f64>() {
                        // Re-apply at the landing site: the phase set at
                        // boot refers to the orbital position.
                        game.environment.set_day_fraction(phase,game.astronaut.to_array());
                    }
                    // A 25 m steeple at 22 m fills and overflows the
                    // frame. Step the QA viewpoint back so the whole
                    // wonder fits, then look at its centre.
                    if std::env::var("AETHER_WORLDGEN_SCENE").as_deref() == Ok("wonder")
                        && std::env::var_os("AETHER_QA_WONDER_VIEW").is_some()
                    {
                        if let Some(center) = self.smoke_hull_anchor {
                            let up = center.normalize();
                            let side = up.cross(DVec3::Z).try_normalize().unwrap_or(DVec3::X);
                            let other = up.cross(side);
                            'view: for distance in [55.0, 45.0, 65.0, 75.0] {
                                for step in 0..12 {
                                    let angle = step as f64 * std::f64::consts::TAU / 12.0;
                                    let direction = (up
                                        + (side * angle.cos() + other * angle.sin())
                                            * (distance / game.planet.radius_m))
                                        .normalize();
                                    let core = crate::core::math::Vec3d::new(
                                        direction.x, direction.y, direction.z,
                                    );
                                    let column = game.generator.column(
                                        core,
                                        game.planet.radius_m,
                                    );
                                    if column
                                        .water_level()
                                        .is_some_and(|level| level > column.ground())
                                    {
                                        continue;
                                    }
                                    let ground = game.generator.exterior_radius(
                                        core,
                                        game.planet.radius_m,
                                    );
                                    game.astronaut = direction * (ground + 1.4);
                                    break 'view;
                                }
                            }
                        }
                    }
                    if let Some(center) = self.smoke_hull_anchor.filter(|_| matches!(std::env::var("AETHER_WORLDGEN_SCENE").as_deref(), Ok("city" | "ruin" | "stream" | "shore" | "meadow"))) {
                        // Clear of the hull, still facing the subject.
                        let d = (game.astronaut + (center - game.astronaut).normalize() * 12.0).normalize();
                        let ground = game.generator.exterior_radius(crate::core::math::Vec3d::new(d.x, d.y, d.z), game.planet.radius_m);
                        game.astronaut = d * (ground + 2.4);
                    }
                    if let Some(center)=self.smoke_hull_anchor {
                        let (east,up,north)=game.render_basis();
                        // The ship lands on the selected centre; a
                        // forest scene looks away from it so the hull
                        // does not fill the frame. Feature scenes
                        // (river, spring) still look at the feature.
                        let forest = std::env::var("AETHER_WORLDGEN_SCENE").as_deref()==Ok("forest");
                        let delta=if forest { game.eye_position()-center } else { center-game.eye_position() };
                        let horizontal=delta-up*delta.dot(up);
                        game.yaw=horizontal.dot(east).atan2(horizontal.dot(north));
                        let mineral = std::env::var("AETHER_WORLDGEN_SCENE").as_deref()==Ok("mineral");
                        game.pitch=if forest { -0.06 } else if mineral { 0.04 } else if std::env::var_os("AETHER_QA_WONDER_VIEW").is_some() { 0.02 } else { -0.3 };
                    }
                    // Diagnostic: AETHER_LOOK_SSTO frames the landed SSTO from the side.
                    if std::env::var_os("AETHER_LOOK_SSTO").is_some() {
                        let up = game.ship.normalize();
                        let side = up.cross(DVec3::Z).normalize();
                        game.astronaut = (game.ship + side * 9.0).normalize() * (game.ship.length() + 1.5);
                        game.first_person = true;
                        let (east, up, north) = game.render_basis();
                        let delta = game.ship - game.astronaut;
                        let horizontal = delta - up * delta.dot(up);
                        game.yaw = horizontal.dot(east).atan2(horizontal.dot(north));
                        game.pitch = -0.15;
                    }
                    // Cloud time advances with a 20 FPS dt cap, so a
                    // long delay can outlive the 9 s self.smoke window on a
                    // slow frame. 2.5 s is enough for all 27 chunks.
                    if let Some(capture)=&mut viewport.capture {
                        let delay = std::env::var("AETHER_LANDING_CAPTURE_DELAY")
                            .ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(2.5);
                        capture.1=viewport.cloud_time+delay;
                    }
                    if std::env::var_os("AETHER_OPEN_INVENTORY").is_some() { game.inventory_open = true; }
                }
                if std::env::var_os("AETHER_SHOW").is_some() || std::env::var_os("AETHER_ENEMIES").is_some() {
                    // Park the landed ship behind the player.
                    let behind = game.astronaut - game.forward_direction() * 40.0;
                    game.ship = behind.normalize() * game.astronaut.length();
                }
                // Diagnostic: AETHER_SHOW=corpo|arvore|drone, a scene for a capture.
                if let Ok(show) = std::env::var("AETHER_SHOW") {
                    let up = game.astronaut.normalize();
                    game.first_person = true;
                    game.drone.mark = 4;
                    game.drone.battery = 100.0;
                    game.drone.out = true;
                    game.inventory.slots[0] = crate::inventory::Stack { id: if show == "drone" { 573 } else { 575 }, count: 1, wear: 0 };
                    game.inventory.selected = 0;
                    match show.as_str() {
                        "corpo" => game.pitch = -1.25,
                        "arvore" => {
                            game.pitch = 0.0;
                            let base = game.astronaut + game.forward_direction() * 9.0 - up * 0.5;
                            let side = up.any_orthonormal_vector();
                            let other = up.cross(side);
                            use crate::universe::vegetation::{BARK, FOLIAGE};
                            let mut blocks: Vec<_> = (0..7).map(|h| (up * f64::from(h), BARK)).collect();
                            for a in -2..=2 {
                                for b in -2..=2 {
                                    blocks.extend((5..8).map(|h| (up * f64::from(h) + side * f64::from(a) + other * f64::from(b), FOLIAGE)));
                                }
                            }
                            // Slowed down so the capture finds it half way.
                            game.falling_trees.push(crate::game::marks::FallingTree { base, axis: game.forward_direction(), age: -1.4, blocks });
                        }
                        _ => game.pitch = 0.1,
                    }
                }
                if std::env::var_os("AETHER_ENEMIES").is_some() {
                    use crate::simulation::enemies::EnemyKind as K;
                    let up = game.astronaut.normalize();
                    let f = game.forward_direction();
                    let side = f.cross(up).normalize();
                    game.first_person = true;
                    let line = if std::env::var("AETHER_ENEMIES").is_ok_and(|v| v == "robos") {
                        [K::Marksman, K::Ram, K::Harpy, K::Guardian]
                    } else {
                        [K::Wendigo, K::LavaBeast, K::StoneGolem, K::Guardian]
                    };
                    for (i, kind) in line.into_iter().enumerate() {
                        let p = game.eye_position() + f * 28.0 + side * ((i as f64 - 1.5) * 5.0);
                        let d = p.normalize();
                        let r = chunks.ground_below(d, p.length() + 6.0, &game.generator, game.planet.radius_m);
                        game.enemies.spawn(kind, d * r);
                    }
                }
                if std::env::var_os("AETHER_LIGHT_BOX").is_some() {
                    // A sealed room with one lamp, to look at voxel light.
                    game.first_person = true;
                    let grid = chunks.grid;
                    let g = grid.locate(game.astronaut);
                    let store = chunks.store.take();
                    for da in -7..=7 {
                        for db in -7..=7 {
                            for dr in -3..=6 {
                                let shell = i32::abs(da) == 7 || i32::abs(db) == 7 || dr == -3 || dr == 6;
                                let at = grid.cell(grid.world(g.face, g.a + f64::from(da), g.b + f64::from(db), g.r + f64::from(dr)));
                                let lamp = at == grid.cell(game.eye_position() + game.forward_direction() * 3.0 + game.astronaut.normalize() * 3.0);
                                let voxel = if lamp { Voxel { id: crate::voxel::block::LAMP_ID, orientation: 0, state_data: 0 } } else if shell { Voxel::BASALT } else { Voxel::AIR };
                                let (pos, xyz) = grid.cell(grid.world(g.face, g.a + f64::from(da), g.b + f64::from(db), g.r + f64::from(dr)));
                                let _ = chunks.edit(pos, xyz, voxel);
                            }
                        }
                    }
                    let up = game.astronaut.normalize();
                    let right = game.forward_direction().cross(up).normalize();
                    for (i, id) in [15, 16, 17, 19, 29, 13, 14, 6].into_iter().enumerate() {
                        let p = game.eye_position() + game.forward_direction() * 5.0 + right * (i as f64 - 3.5) * 1.3 + up * -0.5;
                        let (pos, xyz) = grid.cell(p);
                        let _ = chunks.edit(pos, xyz, Voxel { id, orientation: 0, state_data: if id == 15 { 3 } else { 0 } });
                    }
                    chunks.store = store;
                    chunks.updates.clear();
                    game.drops.spawn(20, 1, game.astronaut + game.forward_direction() * 2.0, DVec3::ZERO);
                }
                // Benchmark: AETHER_BENCH_WALK=<s> runs across the landed
                // world instead of the 9 s self.smoke check.
                self.smoke_stage = if self.bench_walk_s.is_some() { 20 } else { 2 };
                if let Some(seconds) = std::env::var("AETHER_AUTOPLAY_SECONDS").ok().and_then(|v| v.parse::<f64>().ok()) {
                    self.autoplay = Some(super::autoplay::Autoplay::new(seconds, game));
                    self.smoke_stage = 30;
                }
                self.smoke_mark = now;
                self.bench_last = now;
                self.bench_origin = game.astronaut;
                self.bench_check = (now, game.astronaut);
            } else if self.smoke_stage == 30 {
                if let Some(bot) = self.autoplay.as_mut() {
                    if bot.step(now, game, chunks, viewport) {
                        target.exit();
                        self.smoke_stage = 5;
                    }
                }
            } else if self.smoke_stage == 20 {
                let walk_s = self.bench_walk_s.unwrap_or(40.0);
                self.bench_frames.push(now.duration_since(self.bench_last).as_secs_f64() * 1000.0);
                self.bench_last = now;
                self.bench_chunks_max = self.bench_chunks_max.max(chunks.chunks.len());
                game.first_person = true;
                game.input.forward = true;
                game.input.sprint = true;
                game.auto_jump = true;
                // Turn away from walls: < 1.5 m of progress in 3 s.
                if now.duration_since(self.bench_check.0).as_secs_f64() > 3.0 {
                    if game.astronaut.distance(self.bench_check.1) < 1.5 {
                        game.yaw += std::f64::consts::FRAC_PI_2;
                        self.bench_turns += 1;
                    }
                    self.bench_path += game.astronaut.distance(self.bench_check.1);
                    self.bench_check = (now, game.astronaut);
                }
                if self.smoke_mark.elapsed().as_secs_f64() > walk_s {
                    let mut sorted = self.bench_frames.clone();
                    sorted.sort_by(f64::total_cmp);
                    let q = |p: f64| sorted[((sorted.len() - 1) as f64 * p) as usize];
                    let over = |ms: f64| sorted.iter().filter(|f| **f > ms).count();
                    eprintln!(
                        "[BENCH] class {} {} | {:.0} s | frames {} | p50 {:.2} ms p95 {:.2} ms p99 {:.2} ms max {:.1} ms | >33ms {} >50ms {} | path {:.0} m (straight {:.0} m, turns {}) | chunks max {}",
                        game.planet.class().id,
                        game.planet.class().name,
                        walk_s,
                        sorted.len(),
                        q(0.5),
                        q(0.95),
                        q(0.99),
                        q(1.0),
                        over(33.3),
                        over(50.0),
                        self.bench_path,
                        game.astronaut.distance(self.bench_origin),
                        self.bench_turns,
                        self.bench_chunks_max,
                    );
                    game.input = Default::default();
                    target.exit();
                    self.smoke_stage = 5;
                }
            } else if self.smoke_stage == 2 && self.smoke_mark.elapsed().as_secs_f64() > if std::env::var_os("AETHER_MINE_SHOT").is_some() { 35.0 } else { 9.0 } {
                let (e, u, n) = viewport.basis;
                let up = game.astronaut.normalize();
                eprintln!("[SMOKE COMPLETE] offsite mode={:?} render_up_error_deg={:.4} axes_dot={:.6}", game.mode, u.angle_between(up).to_degrees(), e.dot(n));
                game.input = Default::default();
                game.begin_return_and_dock();
                self.smoke_stage = 3;
            } else if self.smoke_stage == 3 && game.transfer.is_none() {
                eprintln!("[SMOKE COMPLETE] return mode={:?}", game.mode);
                target.exit();
            }
        } else if self.smoke == "travel" {
            if self.smoke_stage == 0 && (*app_state) == AppState::Playing && (*journey).is_none() {
                // Same path as the NAV button: (*journey) + loading gate.
                let index = (game.navigation.planets().len()-1).min(1);
                *journey = Some(crate::rendering::journey::Journey::new(crate::rendering::journey::Destination::Planet(index)));
                *app_state = AppState::Loading; self.smoke_stage = 1;
            } else if self.smoke_stage == 1 && (*app_state) == AppState::Playing && (*journey).is_none() {
                eprintln!("[SMOKE] orbit planet={} seed={} mode={:?}",game.active_planet,game.planet.seed,game.mode);
                self.smoke_mark = now; self.smoke_stage = 6;
            } else if self.smoke_stage == 6 && self.smoke_mark.elapsed().as_secs_f64() > 1.0 {
                self.smoke_hull_anchor=game.mothership.as_ref().map(|g|g.anchor);
                game.landing_site=Some(crate::rendering::planet_scanner::direction(0.62,0.45).to_array());
                game.begin_transfer(true); self.smoke_stage = 2;
            } else if self.smoke_stage == 2 && game.transfer.as_ref().is_some_and(|t| t.hold) {
                if self.smoke_mark.elapsed().as_secs_f64() > 0.5 { eprintln!("[SMOKE] SSTO phase: {}", game.transfer.as_ref().unwrap().phase()); self.smoke_mark = now; }
            } else if self.smoke_stage == 2 && game.transfer.is_none() && game.mode == Mode::Ship && game.altitude() < 5.0 {
                game.interact(); self.smoke_stage = 3; self.smoke_mark = now;
                eprintln!("[SMOKE] landed and disembarked altitude={:.2}",game.altitude());
            } else if self.smoke_stage == 3 && self.smoke_mark.elapsed().as_secs_f64() > 2.0 {
                game.begin_transfer(false); self.smoke_stage = 4;
            } else if self.smoke_stage == 4 && game.transfer.is_none() && game.mode == Mode::Ship {
                assert_eq!(game.mothership.as_ref().map(|g|g.anchor),self.smoke_hull_anchor);
                eprintln!("[SMOKE] SSTO waiting for explicit Dock button; mothership unchanged.");
                self.smoke_stage=7; self.smoke_mark=now;
            } else if self.smoke_stage==7 && self.smoke_mark.elapsed().as_secs_f64()>2.0 {
                eprintln!("[SMOKE] SSTO rendezvous; simulating explicit Dock button.");
                assert!(game.mothership_board_from_orbit());
                crate::session_save::save(&*game, save_dir.as_deref(), true);
                eprintln!("[SMOKE COMPLETE] planet={} orbit={:?} hull_cells={} inventory_slots={}",game.active_planet,game.navigation.orbit(),game.mothership.as_ref().map_or(0,|g|g.cells.len()),game.inventory.slots.len());
                target.exit(); self.smoke_stage = 5;
            }
        } else if self.smoke == "warp" {
            if self.smoke_stage == 0 && (*app_state) == AppState::Playing && (*journey).is_none() {
                if let Some(sector) = game.navigation.galaxy_neighbors().first().copied() {
                    eprintln!("[SMOKE] warp to [{}, {}, {}]", sector.x, sector.y, sector.z);
                    *journey = Some(crate::rendering::journey::Journey::new(crate::rendering::journey::Destination::System(sector)));
                    *app_state = AppState::Loading;
                }
                self.smoke_stage = 1; self.smoke_mark = now;
            } else if self.smoke_stage == 1 && (*app_state) == AppState::Playing && (*journey).is_none() {
                eprintln!("[SMOKE COMPLETE] warp sector=[{}, {}, {}] system={} planet seed={} mode={:?} alt={:.0} m",
                    game.navigation.sector().x, game.navigation.sector().y, game.navigation.sector().z,
                    game.navigation.system_name(), game.planet.seed, game.mode, game.altitude());
                self.smoke_stage = 2; self.smoke_mark = now;
            } else if self.smoke_stage == 2 && self.smoke_mark.elapsed().as_secs_f64() > 2.0 {
                target.exit();
            }
        }
    }
}
