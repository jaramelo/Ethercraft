//! Mouse buttons and the controller. The controller presses the same keys and
//! buttons the keyboard and mouse do, so every action has one implementation.
use super::*;
use crate::core::gamepad::{Gamepad, Pad};

/// The world, not a panel, takes the clicks.
pub(super) fn hands_free(game: &Game, viewport: &Viewport, app_state: AppState) -> bool {
    app_state == AppState::Playing
        && !game.paused_by_panel()
        && !game.chat.open
        && !viewport.ui.scanner_open()
}

pub(super) fn mouse_button(
    button: MouseButton,
    pressed: bool,
    game: &mut Game,
    chunks: &mut ChunkStreamer,
    viewport: &mut Viewport,
    save_dir: Option<&std::path::Path>,
) {
    match button {
        MouseButton::Left if game.mode == Mode::Foot && crate::handling::gun(game.held_id()).is_some() => {
            game.input.trigger = pressed;
            game.input.mine = false;
        }
        MouseButton::Left if game.mode == Mode::Ship => game.input.trigger = pressed && game.piloting(),
        MouseButton::Left => {
            game.input.trigger = false;
            let wall = interaction::raycast(game.eye_position(), game.forward_direction(), chunks, 8.0)
                .map_or(f64::MAX, |h| h.cell.center(chunks.grid).distance(game.eye_position()));
            let struck = pressed && game.mode == Mode::Foot
                && (game.try_melee(wall) || game.try_break_non_block(wall));
            game.input.mine = pressed && !struck;
            // A blade cuts the air too.
            if game.input.mine && game.mode == Mode::Foot && game.attack_readiness() >= 1.0
                && game.inventory.selected_tool().is_some_and(|t| t.kind == crate::tools::ToolKind::Sword) {
                game.swing_arm();
            }
        }
        MouseButton::Right if !pressed => game.input.aim = false,
        MouseButton::Right => {
            if game.mode == Mode::Foot {
                game.input.aim = crate::handling::gun(game.held_id()).is_some();
                if viewport.build(chunks, game) { viewport.remesh(chunks, game); }
            } else if game.mode == Mode::Mothership && viewport.build_hull(game) {
                save_mothership(game, save_dir);
            }
        }
        MouseButton::Middle if pressed => {
            if let Some(hit) = interaction::raycast(game.eye_position(), game.forward_direction(), chunks, 12.0) {
                if game.inventory.creative {
                    game.inventory.equip_creative(hit.block.id);
                } else {
                    game.inventory.pick_block(hit.block.id);
                }
            }
        }
        _ => {}
    }
}

/// XInput button bits and the default key each one presses.
const BUTTONS: [(u16, KeyCode); 12] = [
    (0x1000, KeyCode::Space),       // A
    (0x2000, KeyCode::ShiftLeft),   // B
    (0x4000, KeyCode::KeyF),        // X
    (0x8000, KeyCode::KeyE),        // Y
    (0x0010, KeyCode::Escape),      // Start
    (0x0020, KeyCode::KeyN),        // Back
    (0x0040, KeyCode::ControlLeft), // left stick
    (0x0080, KeyCode::KeyV),        // right stick
    (0x0001, KeyCode::KeyK),        // up
    (0x0002, KeyCode::KeyX),        // down
    (0x0004, KeyCode::KeyM),        // left
    (0x0008, KeyCode::KeyQ),        // right
];
const SHOULDERS: [(u16, i32); 2] = [(0x0100, -1), (0x0200, 1)];
const LOOK_RAD_S: f64 = 2.8;

/// Keys that changed between two reads: (key, pressed).
fn key_changes(before: &Pad, now: &Pad) -> Vec<(KeyCode, bool)> {
    let held = |p: &Pad| {
        let mut keys: Vec<(KeyCode, bool)> = BUTTONS.iter().map(|(bit, key)| (*key, p.buttons & bit != 0)).collect();
        keys.extend([
            (KeyCode::KeyW, p.left[1] > 0.3),
            (KeyCode::KeyS, p.left[1] < -0.3),
            (KeyCode::KeyD, p.left[0] > 0.3),
            (KeyCode::KeyA, p.left[0] < -0.3),
        ]);
        keys
    };
    held(now).into_iter().zip(held(before)).filter(|(a, b)| a.1 != b.1).map(|(a, _)| a).collect()
}

/// In a panel the pad is a mouse: only the keys that open and close panels
/// still act, and B goes back.
fn panel_key(code: KeyCode) -> Option<KeyCode> {
    match code {
        KeyCode::ShiftLeft => Some(KeyCode::Escape),
        KeyCode::Escape | KeyCode::KeyE | KeyCode::KeyN | KeyCode::KeyK => Some(code),
        _ => None,
    }
}

const CURSOR_PX_S: f64 = 1100.0;

#[derive(Default)]
pub(super) struct PadInput {
    device: Gamepad,
    last: Pad,
    /// Last known mouse position, also when the pad moves it.
    pub cursor: winit::dpi::PhysicalPosition<f64>,
}

impl PadInput {
    /// Sticks move the pointer and scroll; A and X are the mouse buttons.
    fn point(&mut self, dt: f64, pad: &Pad, last: &Pad, viewport: &mut Viewport, window: &Window) {
        let size = window.inner_size();
        if pad.left != [0.0; 2] {
            let step = CURSOR_PX_S * dt * window.scale_factor();
            self.cursor.x = (self.cursor.x + pad.left[0] * step).clamp(0.0, f64::from(size.width.max(1) - 1));
            self.cursor.y = (self.cursor.y - pad.left[1] * step).clamp(0.0, f64::from(size.height.max(1) - 1));
            let _ = window.set_cursor_position(self.cursor);
        }
        // SAFETY: the id is only carried through egui, never given to winit.
        let device_id = unsafe { winit::event::DeviceId::dummy() };
        let mut events = Vec::new();
        for (bit, button) in [(0x1000, MouseButton::Left), (0x4000, MouseButton::Right)] {
            if (pad.buttons ^ last.buttons) & bit != 0 {
                let state = if pad.buttons & bit != 0 { ElementState::Pressed } else { ElementState::Released };
                events.push(WindowEvent::MouseInput { device_id, state, button });
            }
        }
        if pad.right[1] != 0.0 {
            events.push(WindowEvent::MouseWheel {
                device_id,
                delta: MouseScrollDelta::LineDelta(0.0, (pad.right[1] * dt * 14.0) as f32),
                phase: winit::event::TouchPhase::Moved,
            });
        }
        for event in &events {
            let _ = viewport.ui.on_event(window, event);
            let _ = viewport.menu_ui.on_event(window, event);
            let _ = viewport.hud_ui.on_event(window, event);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn frame(
        &mut self,
        dt: f64,
        keys: &mut keyboard::KeyState,
        game: &mut Game,
        chunks: &mut ChunkStreamer,
        viewport: &mut Viewport,
        app_state: &mut AppState,
        cursor_grabbed: &mut bool,
        window: &Window,
        save_dir: Option<&std::path::Path>,
    ) {
        // Unplugging reads as a neutral pad, which releases everything held.
        let pad = self.device.poll(dt).unwrap_or_default();
        let last = std::mem::replace(&mut self.last, pad);
        let in_panel = !hands_free(game, viewport, *app_state) || game.controls_open;
        if in_panel {
            self.point(dt, &pad, &last, viewport, window);
        }
        for (code, pressed) in key_changes(&last, &pad) {
            // Releases always pass, so nothing stays held behind a panel.
            let code = if in_panel && pressed {
                let Some(code) = panel_key(code) else { continue };
                code
            } else {
                code
            };
            keyboard::handle_code(keys, code, pressed, false, game, chunks, viewport, app_state, cursor_grabbed, window, save_dir);
        }
        let free = hands_free(game, viewport, *app_state);
        if free {
            for (bit, turn) in SHOULDERS {
                if pad.buttons & bit != 0 && last.buttons & bit == 0 {
                    game.inventory.selected = (game.inventory.selected as i32 + turn).rem_euclid(9) as usize;
                }
            }
            let turn = LOOK_RAD_S * dt * game.look_sensitivity / game.hands.zoom();
            game.yaw -= pad.right[0] * turn;
            game.pitch = (game.pitch + pad.right[1] * turn * game.look_up()).clamp(-1.55, 1.55);
        }
        for (now, before, button) in [
            (pad.right_trigger, last.right_trigger, MouseButton::Left),
            (pad.left_trigger, last.left_trigger, MouseButton::Right),
        ] {
            if now != before && (free || !now) {
                mouse_button(button, now, game, chunks, viewport, save_dir);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_a_panel_the_pad_only_navigates() {
        assert_eq!(panel_key(KeyCode::ShiftLeft), Some(KeyCode::Escape));
        assert_eq!(panel_key(KeyCode::KeyE), Some(KeyCode::KeyE));
        assert_eq!(panel_key(KeyCode::KeyQ), None, "must not drop items");
        assert_eq!(panel_key(KeyCode::Space), None);
    }

    #[test]
    fn the_pad_presses_and_releases_the_matching_keys_once() {
        let idle = Pad::default();
        let held = Pad { buttons: 0x1000, left: [0.0, 1.0], ..idle };
        assert_eq!(key_changes(&idle, &held), [(KeyCode::Space, true), (KeyCode::KeyW, true)]);
        assert!(key_changes(&held, &held).is_empty());
        assert_eq!(key_changes(&held, &idle), [(KeyCode::Space, false), (KeyCode::KeyW, false)]);
    }
}
