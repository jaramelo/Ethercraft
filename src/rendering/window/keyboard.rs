//! Keyboard input while the game window has focus.
use super::*;

/// Modifier and double-tap state carried between key events.
#[derive(Default)]
pub(super) struct KeyState {
    pub f3_held: bool,
    pub f3_combo: bool,
    pub ctrl_held: bool,
    pub w_sprint: bool,
    pub last_w: Option<Instant>,
    pub last_space: Option<Instant>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_key(
    keys: &mut KeyState,
    event: &winit::event::KeyEvent,
    game: &mut Game,
    chunks: &ChunkStreamer,
    viewport: &mut Viewport,
    app_state: &mut AppState,
    cursor_grabbed: &mut bool,
    window: &Window,
    save_dir: Option<&std::path::Path>,
) {
    let PhysicalKey::Code(raw) = event.physical_key else {
        return;
    };
    let pressed = event.state == ElementState::Pressed;
    if let Some(action) = game.rebinding.filter(|_| pressed) {
        // Reserved keys leave the question open; Esc drops it.
        if raw == KeyCode::Escape || game.keymap.bind(action, raw) {
            game.rebinding = None;
        }
        return;
    }
    if let Some(code) = game.keymap.translate(raw) {
        handle_code(keys, code, pressed, event.repeat, game, chunks, viewport, app_state, cursor_grabbed, window, save_dir);
    }
}

/// True when the key was taken by the flight.
fn flight_key(code: KeyCode, pressed: bool, game: &mut Game) -> bool {
    let free = game.transfer.is_none();
    match code {
        KeyCode::KeyC if game.mode == Mode::Ship => {
            if pressed {
                game.toggle_seat();
            }
        }
        KeyCode::KeyR if game.space.helm || game.piloting() => {
            if pressed && free {
                game.pulse();
            }
        }
        KeyCode::KeyJ if game.space.helm => {
            if pressed {
                game.star_leap();
            }
        }
        KeyCode::KeyQ if game.piloting() => game.input.slide_left |= pressed,
        KeyCode::KeyE if game.piloting() => game.input.slide_right |= pressed,
        KeyCode::KeyG if game.piloting() => {
            if pressed && free && game.space.drive.is_none() {
                let low = game.altitude() < 120.0;
                let sent = if low { game.begin_return_and_dock() } else if game.landing_site.is_some() { game.begin_transfer(true) } else { game.begin_landing_below() };
                if !sent {
                    game.chat.print("Aqui o piloto automático não consegue pousar.");
                }
            }
        }
        KeyCode::KeyH if game.piloting() => {
            if pressed && free && game.space.drive.is_none() && !game.begin_return_and_dock() {
                game.chat.print("A volta automática não pôde começar.");
            }
        }
        _ => return false,
    }
    true
}

/// `code` is the default key of the action, whatever key or button caused it.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_code(
    keys: &mut KeyState,
    code: KeyCode,
    pressed: bool,
    repeat: bool,
    game: &mut Game,
    chunks: &ChunkStreamer,
    viewport: &mut Viewport,
    app_state: &mut AppState,
    cursor_grabbed: &mut bool,
    window: &Window,
    save_dir: Option<&std::path::Path>,
) {
    {
        // A released key always lets go, even while a menu, the chat or the
        // pause screen swallows the rest of the input: otherwise W released
        // behind the inventory keeps the astronaut walking.
        if !pressed {
            match code {
                KeyCode::KeyW => {
                    game.input.forward = false;
                    keys.w_sprint = false;
                    game.input.sprint = keys.ctrl_held;
                }
                KeyCode::KeyS => game.input.backward = false,
                KeyCode::KeyA => game.input.left = false,
                KeyCode::KeyD => game.input.right = false,
                KeyCode::Space => game.input.up = false,
                KeyCode::ShiftLeft | KeyCode::ShiftRight => {
                    game.input.crouch = false;
                    game.input.down = false;
                }
                KeyCode::ControlLeft | KeyCode::ControlRight => {
                    keys.ctrl_held = false;
                    game.input.sprint = keys.w_sprint;
                }
                KeyCode::ArrowLeft => game.input.turn_left = false,
                KeyCode::ArrowRight => game.input.turn_right = false,
                KeyCode::ArrowUp => game.input.pitch_up = false,
                KeyCode::ArrowDown => game.input.pitch_down = false,
                KeyCode::KeyR => game.input.mine = false,
                KeyCode::KeyQ => game.input.slide_left = false,
                KeyCode::KeyE => game.input.slide_right = false,
                _ => {}
            }
        }
        if game.chat.open {
            if pressed && code == KeyCode::Escape {
                game.chat.open = false;
                game.chat.input.clear();
            }
            return;
        }
        if game.inventory_open && viewport.hud_ui.wants_keyboard()
            && !matches!(code, KeyCode::Escape) { return; }
          let modal = game.inventory_open || game.journal_open || game.open_book.is_some() || game.core_open || game.demiurge.open || game.space.shop || game.navigation.panel_open() || game.controls_open;
         // Its fields take text: no letter is a shortcut there.
         if game.demiurge.open && !matches!(code, KeyCode::Escape) && !(code == KeyCode::KeyU && !viewport.hud_ui.wants_keyboard()) { return; }
         if modal && !matches!(code, KeyCode::Escape | KeyCode::KeyN | KeyCode::KeyK | KeyCode::KeyU)
             && !(code == KeyCode::KeyE && !viewport.hud_ui.wants_keyboard()) { return; }
         if (*app_state) != AppState::Playing && code != KeyCode::Escape { return; }
         if code == KeyCode::F3 {
             if pressed && !repeat {
                 keys.f3_held = true;
                 keys.f3_combo = false;
             } else if !pressed {
                 keys.f3_held = false;
                 if !keys.f3_combo { game.debug_overlay = !game.debug_overlay; }
             }
             return;
         }
         if keys.f3_held && pressed && !repeat {
             let combo = match code {
                 KeyCode::KeyF => {
                     let step = if game.input.crouch { -1 } else { 1 };
                     game.stream_radius = (game.stream_radius + step).clamp(1, 6);
                     game.chat.print(format!("Distância de renderização: {}", game.stream_radius));
                     true
                 }
                 KeyCode::KeyH => {
                     game.advanced_tooltips = !game.advanced_tooltips;
                     true
                 }
                 KeyCode::KeyT => {
                     viewport.remesh(chunks, game);
                     game.chat.print("Malhas refeitas; as texturas vêm embutidas no jogo.");
                     true
                 }
                 KeyCode::KeyS => {
                     let folder = save_dir.map(std::path::Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
                     let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
                     let path = folder.join(format!("diagnostico-{stamp}.txt"));
                     let text = game.diagnostic(chunks.load(), (viewport.config.width, viewport.config.height), &viewport.gpu_name);
                     game.chat.print(match std::fs::write(&path, text) {
                         Ok(()) => format!("Diagnóstico salvo em {}", path.display()),
                         Err(error) => format!("Falha ao salvar o diagnóstico: {error}"),
                     });
                     true
                 }
                 KeyCode::KeyD => {
                     game.chat.log.clear();
                     true
                 }
                 _ => false,
             };
             if combo {
                 keys.f3_combo = true;
                 return;
             }
         }
         // The seat of the SSTO and the helm have their own letters.
         if flight_key(code, pressed && !repeat, game) { return; }
         match code {
            KeyCode::F1 if pressed && !repeat => game.hud_hidden = !game.hud_hidden,
            KeyCode::F2 if pressed && !repeat => {
                let folder = save_dir.map(std::path::Path::to_path_buf).unwrap_or_else(|| PathBuf::from(".")).join("screenshots");
                match std::fs::create_dir_all(&folder) {
                    Ok(()) => {
                        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
                        let path = folder.join(format!("aether-{stamp}.png"));
                        game.chat.print(format!("Captura salva em {}", path.display()));
                        viewport.capture = Some((path, 0.0));
                    }
                    Err(error) => game.chat.print(format!("Falha na captura: {error}")),
                }
            }
            KeyCode::F5 if pressed && !repeat => {
                // First person, third person behind, third person in front.
                match (game.first_person, game.camera_front) {
                    (true, _) => { game.first_person = false; game.camera_front = false; }
                    (false, false) => game.camera_front = true,
                    (false, true) => { game.first_person = true; game.camera_front = false; }
                }
            }
            KeyCode::F11 if pressed && !repeat => {
                let next = if window.fullscreen().is_some() { None } else { Some(winit::window::Fullscreen::Borderless(None)) };
                window.set_fullscreen(next);
                }
            KeyCode::Tab => game.show_players = pressed,
            KeyCode::KeyT if pressed && !repeat => {
                game.input = Default::default();
                game.chat.open_with("");
            }
            KeyCode::Slash if pressed && !repeat => {
                game.input = Default::default();
                game.chat.open_with("/");
            }
            KeyCode::KeyE if pressed && !repeat => {
                game.inventory_open = !game.inventory_open;
                game.input = Default::default();
                if game.navigation.panel_open() { game.navigation.toggle_panel(); }
            }
            KeyCode::KeyG if pressed && !repeat && game.inventory.creative => {
                game.creative_flying = !game.creative_flying;
                game.vertical_speed = 0.0;
            }
             KeyCode::Escape if pressed && modal => {
                 game.inventory_open = false;
                 game.journal_open = false;
                 game.open_book = None;
                 game.core_open = false;
                 game.controls_open = false;
                 game.demiurge.open = false;
                 game.space.shop = false;
                if game.navigation.panel_open() { game.navigation.toggle_panel(); }
            }
            KeyCode::Escape if pressed => {
                match *app_state {
                    AppState::Playing => {
                        *app_state = AppState::Paused;
                        // Libera o cursor travado do modo 1ª pessoa ao entrar no menu.
                        if *cursor_grabbed {
                            *cursor_grabbed = false; capture_mouse(window, false);
                        }
                        eprintln!("[SISTEMA] Simulação suspensa — modo de baixa energia ativado no visor.");
                    }
                    AppState::Paused => {
                        *app_state = AppState::Playing;
                        viewport.menu_ui.unsaved = false;
                        eprintln!("[SISTEMA] Fluxo de simulação ativa retomado.");
                    }
                    AppState::MainMenu => viewport.menu_ui.back(),
                    AppState::Loading => {}
                }
            }
            KeyCode::KeyL if pressed && !repeat && game.inventory.creative && (*app_state) == AppState::Playing => {
                // Debug canister: eight finite units, not an infinite source.
                let point = game.astronaut + game.forward_direction() * 2.0;
                let cell = (point / crate::voxel::chunk::VOXEL_SIZE_M).floor();
                if !chunks.voxel_at(point, &game.generator, game.planet.radius_m).is_solid() {
                    let _ = game.fluids.insert([cell.x as i64,cell.y as i64,cell.z as i64], crate::simulation::fluids::Liquid { kind: crate::simulation::fluids::FluidKind::Brine, volume: 8 });
                    save_mothership(game, save_dir.as_deref());
                }
            }
            KeyCode::KeyW => {
                game.input.forward = pressed;
                if pressed && !repeat {
                    // Double tap W sprints until W is released.
                    if keys.last_w.is_some_and(|t| t.elapsed().as_secs_f64() < 0.3) {
                        keys.w_sprint = true;
                        game.input.sprint = true;
                    }
                    keys.last_w = Some(Instant::now());
                } else if !pressed && keys.w_sprint {
                    keys.w_sprint = false;
                    game.input.sprint = keys.ctrl_held;
                }
            }
            KeyCode::KeyS => game.input.backward = pressed,
            KeyCode::KeyA => game.input.left = pressed,
            KeyCode::KeyD => game.input.right = pressed,
            KeyCode::Space => {
                game.input.up = pressed;
                if pressed && !repeat {
                    // Double tap toggles flight in creative mode.
                    if game.inventory.creative && keys.last_space.is_some_and(|t| t.elapsed().as_secs_f64() < 0.3) {
                        game.creative_flying = !game.creative_flying;
                        game.vertical_speed = 0.0;
                        keys.last_space = None;
                    } else {
                        keys.last_space = Some(Instant::now());
                    }
                }
            }
            KeyCode::ShiftLeft | KeyCode::ShiftRight => {
                game.input.crouch = pressed;
                game.input.down = pressed;
            }
            KeyCode::ControlLeft | KeyCode::ControlRight => {
                keys.ctrl_held = pressed;
                game.input.sprint = pressed || keys.w_sprint;
            }
            KeyCode::KeyQ if pressed && !repeat && matches!(game.mode, Mode::Foot | Mode::Mothership) => {
                game.drop_selected(keys.ctrl_held);
            }
            KeyCode::Digit1 => game.inventory.selected = 0,
            KeyCode::Digit2 => game.inventory.selected = 1,
            KeyCode::Digit3 => game.inventory.selected = 2,
            KeyCode::Digit4 => game.inventory.selected = 3,
            KeyCode::Digit5 => game.inventory.selected = 4,
            KeyCode::Digit6 => game.inventory.selected = 5,
            KeyCode::Digit7 => game.inventory.selected = 6,
            KeyCode::Digit8 => game.inventory.selected = 7,
            KeyCode::Digit9 => game.inventory.selected = 8,                        KeyCode::ArrowLeft => game.input.turn_left = pressed,
            KeyCode::ArrowRight => game.input.turn_right = pressed,
            KeyCode::ArrowUp => {
                if pressed
                    && game.mode == Mode::Mothership
                    && game.navigation.panel_open()
                {
                    game.navigation.cycle_selection(-1);
                    eprintln!("sel: {}", game.navigation.panel_text());
                } else {
                    game.input.pitch_up = pressed;
                }
            }
            KeyCode::ArrowDown => {
                if pressed
                    && game.mode == Mode::Mothership
                    && game.navigation.panel_open()
                {
                    game.navigation.cycle_selection(1);
                    eprintln!("sel: {}", game.navigation.panel_text());
                } else {
                    game.input.pitch_down = pressed;
                }
            }
            KeyCode::KeyR if crate::handling::gun(game.held_id()).is_some() => if pressed && !repeat { game.start_reload() },
            KeyCode::KeyR => game.input.mine = pressed,
            KeyCode::KeyF if pressed && !repeat => { game.interact_on(Some(chunks)); },
            KeyCode::KeyB if pressed && !repeat => game.orbit_view = !game.orbit_view,
            KeyCode::KeyX if pressed && !repeat => { if game.input.crouch { game.order_survey() } else { game.toggle_drone() } }
            KeyCode::KeyO if pressed && !repeat => game.send_vesper(),
            KeyCode::KeyP if pressed && !repeat => game.drop_waypoint(game.input.crouch),
            KeyCode::KeyU if pressed && !repeat && (*app_state) == AppState::Playing => {
                if game.demiurge.on {
                    game.demiurge.open = !game.demiurge.open;
                    game.input = Default::default();
                } else if !modal {
                    game.chat.print("O menu do demiurgo pede o modo demiurgo: /gamemode demiurgo");
                }
            }
            KeyCode::KeyK if pressed && !repeat && (*app_state) == AppState::Playing => {
                game.journal_open = !game.journal_open;
            }
            // J: Vesper repeats the current objective; Shift+J mutes/unmutes her.
            KeyCode::KeyJ if pressed && !repeat => {
                if game.input.crouch {
                    game.vesper.muted = !game.vesper.muted;
                } else {
                    game.vesper.muted = false;
                    let step = game.guidance();
                    game.vesper.remind(step);
                }
            }
            KeyCode::KeyV if pressed && !repeat => {
                // The cursor grab follows the game state each frame.
                game.first_person = !game.first_person;
                eprintln!("Câmera: {}", if game.first_person { "1ª pessoa" } else { "3ª pessoa" });
            }
            KeyCode::KeyZ if pressed && !repeat => {
                // Cycle: 1/4, 1/2, 3/4, whole block, stairs, wall.
                let mode = if game.build_shape > 0 { 3 + game.build_shape } else { game.slab_quarters - 1 };
                let next = (mode + 1) % 6;
                (game.slab_quarters, game.build_shape) = if next < 4 { (next + 1, 0) } else { (4, next - 3) };
                let label = ["1/4 de bloco", "meio bloco", "3/4 de bloco", "bloco inteiro", "escada", "muro"];
                game.chat.print(format!("Colocar: {} (Z troca)", label[usize::from(next)]));
            }
            KeyCode::KeyM if pressed && !repeat => {
                viewport.ui.toggle_map(game.position().normalize());
                game.input = Default::default();
            }
KeyCode::KeyN if pressed && !repeat =>
            {
                game.navigation.toggle_panel();
                game.inventory_open = false;
                game.input = Default::default();
                eprintln!("{}", game.navigation.panel_text());
            }
            _ => {},
        }
    }
}
