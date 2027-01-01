//! QA autoplay: a simple bot that plays survival with the game's own rules
//! (no creative, no teleports, no free items) so long sessions can be
//! played, logged and photographed without a human at the keyboard.
//!
//! AETHER_AUTOPLAY_SECONDS=<s> (with AETHER_SMOKE_SCENARIO=offsite) plays for
//! that long after landing; AETHER_AUTOPLAY_SHOTS=<dir> saves a screenshot
//! every two minutes. Every 30 s it prints a `[PLAY]` status line.
//!
//! It follows the objective line: mine rock (digging down through soil when
//! needed), craft the stone pickaxe, the furnace and place it; between those
//! it explores, climbs over steps, eats when hungry and fights back.
use super::*;
use crate::crafting::Family;
use crate::core::seed::{mix64, unit_float};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Task {
    Explore,
    Gather,
    Dig,
    Fight,
}

pub(super) struct Autoplay {
    started: Instant,
    seconds: f64,
    shots: Option<std::path::PathBuf>,
    next_shot: f64,
    next_log: f64,
    task: Task,
    task_until: f64,
    stuck_check: (f64, DVec3),
    turn_bias: f64,
    deaths: u32,
    last_death: Option<f64>,
    mined: u32,
    crafted: Vec<String>,
    placed: u32,
    hits: u32,
    eaten: u32,
    frames: Vec<f64>,
    last_frame: Instant,
    worst_frame_ms: f64,
    start_pos: DVec3,
    max_dist: f64,
    last_inventory: u32,
    events: Vec<String>,
    wet: bool,
    turned_at: f64,
    last_pos: DVec3,
    skipped: std::collections::HashSet<u64>,
    gather_since: (u64, f64),
}

fn rocks(game: &Game) -> u32 {
    game.inventory
        .slots
        .iter()
        .filter(|s| s.count > 0 && crate::crafting::family_of(s.id) == Some(Family::Rock))
        .map(|s| u32::from(s.count))
        .sum()
}

fn total_items(game: &Game) -> u32 {
    game.inventory.slots.iter().map(|s| u32::from(s.count)).sum()
}

impl Autoplay {
    pub(super) fn new(seconds: f64, game: &Game) -> Self {
        let now = Instant::now();
        let class = game.planet.class();
        eprintln!(
            "[PLAY] planet class {} {} · v9={} · sea={}",
            class.id,
            class.name,
            crate::universe::formation::v9(game.planet.seed),
            game.generator.sea().is_some()
        );
        Self {
            started: now,
            seconds,
            shots: std::env::var_os("AETHER_AUTOPLAY_SHOTS").map(std::path::PathBuf::from),
            next_shot: 5.0,
            next_log: 0.0,
            task: Task::Explore,
            task_until: 0.0,
            stuck_check: (0.0, game.astronaut),
            turn_bias: 1.0,
            deaths: 0,
            last_death: game.death_site.map(|(_, _, t)| t),
            mined: 0,
            crafted: Vec::new(),
            placed: 0,
            hits: 0,
            eaten: 0,
            frames: Vec::new(),
            last_frame: now,
            worst_frame_ms: 0.0,
            start_pos: game.astronaut,
            max_dist: 0.0,
            last_inventory: total_items(game),
            events: Vec::new(),
            wet: false,
            turned_at: -100.0,
            last_pos: game.astronaut,
            skipped: Default::default(),
            gather_since: (0, 0.0),
        }
    }

    fn event(&mut self, t: f64, text: impl Into<String>) {
        let line = format!("{:>5.0}s {}", t, text.into());
        eprintln!("[PLAY EVENT] {line}");
        self.events.push(line);
    }

    /// Selects a hotbar slot holding `id`, moving it into the hotbar if needed.
    fn hold(game: &mut Game, id: u16) -> bool {
        let Some(i) = game.inventory.slots.iter().position(|s| s.id == id && s.count > 0) else {
            return false;
        };
        if i < 9 {
            game.inventory.selected = i;
            return true;
        }
        game.inventory.move_stack(i, 8);
        game.inventory.selected = 8;
        game.inventory.slots[8].id == id
    }

    fn craft(&mut self, game: &mut Game, id: u16, t: f64) -> bool {
        let tier = game.crafting_tier();
        let Some(recipe) = crate::crafting::all_recipes().find(|r| r.result == id) else {
            return false;
        };
        if !crate::crafting::can_craft(&game.inventory, recipe, tier) {
            return false;
        }
        if crate::crafting::craft_many(&mut game.inventory, recipe, tier, 1) > 0 {
            let name = crate::items::definition(id).map_or(id.to_string(), |d| d.name);
            self.crafted.push(name.clone());
            self.event(t, format!("fabricou {name}"));
            return true;
        }
        false
    }

    /// One frame of play. Returns true when the session is over.
    pub(super) fn step(&mut self, now: Instant, game: &mut Game, chunks: &mut ChunkStreamer, viewport: &mut Viewport) -> bool {
        let t = now.duration_since(self.started).as_secs_f64();
        let frame_ms = now.duration_since(self.last_frame).as_secs_f64() * 1000.0;
        self.last_frame = now;
        if t > 1.0 {
            self.frames.push(frame_ms);
            self.worst_frame_ms = self.worst_frame_ms.max(frame_ms);
        }
        // Close anything a menu or event opened: the bot plays on foot.
        game.inventory_open = false;
        game.journal_open = false;
        game.open_book = None;
        game.core_open = false;
        game.controls_open = false;
        game.first_person = true;
        if game.mode != Mode::Foot || game.transfer.is_some() {
            game.input = Default::default();
            // Landed in the ship by accident: step out with F, like a player.
            if game.mode == Mode::Ship && game.transfer.is_none() && game.altitude() < 5.0 && game.interact() {
                self.event(t, "saiu da nave (F)");
            }
            return t > self.seconds;
        }
        let jump = game.astronaut.distance(self.last_pos);
        if jump > 60.0 {
            self.event(t, format!("posição saltou {:.0} m (modo {:?}, hp {:.0})", jump, game.mode, game.health));
            self.start_pos = game.astronaut;
        }
        self.last_pos = game.astronaut;
        self.max_dist = self.max_dist.max(game.astronaut.distance(self.start_pos));
        // Deaths.
        let death = game.death_site.map(|(_, _, w)| w);
        if death != self.last_death && death.is_some() {
            self.deaths += 1;
            self.last_death = death;
            self.event(t, format!("morreu ({})", game.death_cause()));
        }
        // Mined blocks: inventory grew.
        let items = total_items(game);
        if items > self.last_inventory {
            self.mined += items - self.last_inventory;
        }
        self.last_inventory = items;

        // Survival upkeep.
        if game.hunger < 45.0 {
            let food = game.inventory.slots.iter().position(|s| s.count > 0 && crate::tools::nutrition(s.id).is_some());
            if let Some(i) = food {
                let keep = game.inventory.selected;
                if i < 9 {
                    game.inventory.selected = i;
                    if game.try_eat() {
                        self.eaten += 1;
                        self.event(t, "comeu");
                    }
                    game.inventory.selected = keep;
                }
            }
        }

        // Crafting progression, the same recipes the player clicks.
        if !game.inventory.slots.iter().any(|s| s.id == 500 && s.count > 0) && rocks(game) >= 3 {
            self.craft(game, 500, t);
        }
        let has_furnace_goal = game.progress.goals & 2 != 0;
        if game.inventory.slots.iter().any(|s| s.id == 500) && !has_furnace_goal && rocks(game) >= 8 {
            self.craft(game, crate::voxel::block::FURNACE, t);
        }
        if game.inventory.slots.iter().any(|s| s.id == crate::voxel::block::FURNACE && s.count > 0) && self.placed == 0 {
            if Self::hold(game, crate::voxel::block::FURNACE) {
                game.pitch = -0.55;
                if viewport.build(chunks, game) {
                    self.placed += 1;
                    self.event(t, "colocou a fornalha");
                }
            }
        }

        // Threats: face and strike the nearest hostile within 6 m.
        let nearest = game
            .enemies
            .items
            .iter()
            .map(|e| (e.position.distance(game.astronaut), e.position))
            .filter(|(d, _)| *d < 6.0)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, at)) = nearest {
            if self.task != Task::Fight {
                self.event(t, "inimigo perto: lutando");
            }
            self.task = Task::Fight;
            self.task_until = t + 2.0;
            let (_, bearing) = game.bearing_to(at);
            game.yaw -= bearing.clamp(-0.2, 0.2);
            game.pitch = -0.1;
            if let Some(sword) = game.inventory.slots.iter().position(|s| s.count > 0 && matches!(crate::tools::tool(s.id).map(|t| t.kind), Some(crate::tools::ToolKind::Sword))) {
                if sword < 9 {
                    game.inventory.selected = sword;
                }
            }
            if game.try_melee(6.0) {
                self.hits += 1;
            }
            game.input.forward = true;
            game.input.mine = false;
        } else if t > self.task_until {
            // Choose the next task: dig when the objective needs rock.
            let need_rock = !game.inventory.slots.iter().any(|s| s.id == 500) && rocks(game) < 3
                || game.progress.goals & 2 == 0 && rocks(game) < 8;
            let boulder = need_rock
                && game.nearby_props.iter().any(|p| p.yields == 406 && !game.harvested.contains(&p.id) && !self.skipped.contains(&p.id) && p.position.distance(game.astronaut) < 60.0);
            self.task = if boulder {
                Task::Gather
            } else if need_rock && unit_float(mix64(t.to_bits())) < 0.75 {
                Task::Dig
            } else {
                Task::Explore
            };
            self.task_until = t + if self.task == Task::Dig { 25.0 } else { 18.0 };
            if self.task == Task::Explore {
                self.turn_bias = if unit_float(mix64(t.to_bits() ^ 1)) < 0.5 { -1.0 } else { 1.0 };
            }
        }

        // In water: swim up and head back the way we came.
        if game.swimming || game.eye_liquid.is_some() {
            // Turn back at most once every 20 s: the swim flag flickers at
            // the surface and must not spin the bot in place.
            if t - self.turned_at > 8.0 {
                self.turned_at = t;
                // Look around for dry land, nearest first, and swim to it.
                let (yaw, pitch) = (game.yaw, game.pitch);
                game.pitch = 0.0;
                let radius = game.planet.radius_m;
                let mut shore = None;
                'look: for dist in [40.0, 80.0, 160.0, 320.0] {
                    for k in 0..16 {
                        game.yaw = yaw + k as f64 * std::f64::consts::TAU / 16.0;
                        let p = (game.astronaut + game.forward_direction() * dist).normalize();
                        if game.generator.liquid_over(crate::core::math::Vec3d::new(p.x, p.y, p.z), radius).is_none() {
                            shore = Some((game.yaw, dist));
                            break 'look;
                        }
                    }
                }
                game.pitch = pitch;
                match shore {
                    Some((y, dist)) => {
                        game.yaw = y;
                        if !self.wet {
                            self.event(t, format!("na água: nadando para terra a {dist:.0} m"));
                        }
                    }
                    None => {
                        game.yaw = yaw;
                        if !self.wet {
                            self.event(t, "na água: nenhuma terra a 320 m, seguindo em frente");
                        }
                    }
                }
            }
            self.wet = true;
            game.input.up = true;
            game.input.forward = true;
            game.input.mine = false;
            game.pitch = 0.1;
            self.task = Task::Explore;
            self.task_until = t + 12.0;
            return t > self.seconds;
        }
        if self.wet {
            // Just out of the water: keep walking inland for a few seconds.
            self.wet = false;
            self.task = Task::Explore;
            self.task_until = t + 6.0;
        }
        // Dig only at a solid block within reach.
        if self.task == Task::Dig {
            let target = crate::voxel::interaction::raycast(game.eye_position(), game.forward_direction(), chunks, 6.0);
            if !target.is_some_and(|h| h.block.is_solid()) && game.pitch <= -0.9 {
                self.task = Task::Explore;
                self.task_until = t + 6.0;
            }
        }
        match self.task {
            Task::Dig => {
                if let Some(pick) = game.inventory.slots.iter().position(|s| s.id == 500 && s.count > 0) {
                    if pick < 9 {
                        game.inventory.selected = pick;
                    } else {
                        Self::hold(game, 500);
                    }
                }
                // Mine the block ahead and below; keep digging down a ramp.
                game.input.forward = false;
                game.input.sprint = false;
                game.pitch = -0.95;
                game.input.mine = true;
                // Step forward now and then so the pit becomes a staircase.
                let phase = (t * 0.5).fract();
                game.input.forward = phase < 0.08;
            }
            Task::Explore => {
                game.input.mine = false;
                game.pitch = -0.15;
                game.input.forward = true;
                game.input.sprint = game.stamina > 40.0;
                game.yaw += self.turn_bias * 0.0025;
                // Stuck: jump, then turn.
                if t - self.stuck_check.0 > 2.5 {
                    let moved = game.astronaut.distance(self.stuck_check.1);
                    if moved < 1.2 {
                        game.input.up = true;
                        game.yaw += self.turn_bias * 1.2;
                    }
                    self.stuck_check = (t, game.astronaut);
                } else {
                    game.input.up = false;
                }
            }
            Task::Gather => {
                // Walk to the nearest loose boulder and pick it up with F.
                let target = game
                    .nearby_props
                    .iter()
                    .filter(|p| p.yields == 406 && !game.harvested.contains(&p.id) && !self.skipped.contains(&p.id))
                    .map(|p| (p.position.distance(game.astronaut), p.position, p.id))
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                // Give up on a boulder that will not come in 8 s.
                if let Some((_, _, id)) = target {
                    if self.gather_since.0 != id {
                        self.gather_since = (id, t);
                    } else if t - self.gather_since.1 > 8.0 {
                        self.skipped.insert(id);
                        self.event(t, "pedra inalcançável: pulando");
                    }
                }
                let target = target.map(|(d, at, _)| (d, at));
                game.input.mine = false;
                game.pitch = -0.3;
                match target {
                    Some((d, at)) if d < 60.0 => {
                        let (_, bearing) = game.bearing_to(at);
                        game.yaw -= bearing.clamp(-0.15, 0.15);
                        game.input.forward = d > 1.8;
                        if d < 2.6 && game.interact() {
                            self.event(t, "pegou uma pedra solta (F)");
                        }
                    }
                    _ => self.task_until = t,
                }
            }
            Task::Fight => {}
        }

        // Periodic status and screenshots.
        if t >= self.next_log {
            self.next_log += 30.0;
            let (title, _) = game.guidance();
            let fps = if self.frames.is_empty() { 0.0 } else { 1000.0 * self.frames.len() as f64 / self.frames.iter().sum::<f64>() };
            eprintln!(
                "[PLAY] {:>4.0}s task={:?} hp={:.0} food={:.0} o2={:.0} bat={:.0} kg={:.1}/{:.0} rock={} xp={} lvl={} goals={} obj=\"{}\" dist={:.0}m enemies={} deaths={} fps={:.0} worst={:.0}ms chunks={}",
                t,
                self.task,
                game.health,
                game.hunger,
                game.environment.oxygen,
                game.environment.battery,
                game.inventory.weight_kg(),
                game.inventory.capacity_kg,
                rocks(game),
                game.progress.xp,
                game.progress.level(),
                game.progress.goals.count_ones(),
                title,
                game.astronaut.distance(self.start_pos),
                game.enemies.items.len(),
                self.deaths,
                fps,
                self.worst_frame_ms,
                chunks.chunks.len(),
            );
            let mut stacks: Vec<(u16, u32)> = Vec::new();
            for st in game.inventory.slots.iter().filter(|s| s.count > 0) {
                match stacks.iter_mut().find(|(id, _)| *id == st.id) {
                    Some(e) => e.1 += u32::from(st.count),
                    None => stacks.push((st.id, u32::from(st.count))),
                }
            }
            stacks.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
            let bag: Vec<String> = stacks.iter().take(5).map(|(id, n)| format!("{}×{n}", crate::items::definition(*id).map_or(id.to_string(), |d| d.name))).collect();
            eprintln!("[PLAY BAG] {}", bag.join(", "));
            if let Some((text, _)) = game.vesper.visible_text() {
                eprintln!("[PLAY VESPER] {text}");
            }
            self.frames.clear();
            self.worst_frame_ms = 0.0;
        }
        if t >= self.next_shot {
            self.next_shot += 120.0;
            if let Some(dir) = &self.shots {
                let path = dir.join(format!("play_{:02}.png", (t / 60.0) as u32));
                viewport.capture = Some((path, 0.0));
            }
        }
        if t > self.seconds {
            game.input = Default::default();
            eprintln!(
                "[PLAY SUMMARY] {:.0} min | items gained {} | crafted {:?} | placed {} | hits {} | ate {} | deaths {} | farthest {:.0} m | goals {} | xp {} | objective \"{}\"",
                t / 60.0,
                self.mined,
                self.crafted,
                self.placed,
                self.hits,
                self.eaten,
                self.deaths,
                self.max_dist,
                game.progress.goals.count_ones(),
                game.progress.xp,
                game.guidance().0,
            );
            for e in &self.events {
                eprintln!("[PLAY LOG] {e}");
            }
            return true;
        }
        false
    }
}
