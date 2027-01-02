//! The glass in space: names of worlds, stars and ships, the crosshair of the
//! drive, the streaks of a pulse and the counter of a station.
use super::gameplay_hud::{glass, CYAN, GREEN};
use crate::game::{
    space::{Aim, CHARGE_S},
    Game, Mode,
};
use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Stroke};

/// A mark of the game with its place on the screen, -1..1, y up.
pub struct Sign {
    pub at: [f32; 2],
    pub name: String,
    pub note: String,
    pub tint: [u8; 3],
    pub aim: Option<Aim>,
}

fn words(p: &egui::Painter, at: Pos2, s: &str, size: f32, color: Color32) {
    p.text(at + vec2(1.0, 1.0), Align2::LEFT_CENTER, s, FontId::proportional(size), Color32::from_black_alpha(210));
    p.text(at, Align2::LEFT_CENTER, s, FontId::proportional(size), color);
}

pub(super) fn show(ctx: &egui::Context, game: &mut Game, signs: &[Sign]) {
    let flying = game.piloting() && !game.orbit_view;
    if flying || game.space.helm {
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("space_signs")));
        let screen = ctx.screen_rect();
        let place = |at: [f32; 2]| pos2(screen.center().x + at[0] * screen.width() * 0.5, screen.center().y - at[1] * screen.height() * 0.5);
        if let Some(drive) = game.space.drive {
            streaks(&p, screen, drive.way() as f32, drive.age as f32);
            let text = if drive.age < CHARGE_S { format!("Carregando… {:.0}%  ·  a mesma tecla cancela", drive.age / CHARGE_S * 100.0) } else { "Pulso".into() };
            words(&p, screen.center_bottom() + vec2(-90.0, -120.0), &text, 17.0, CYAN);
        } else {
            let mut taken: Vec<Pos2> = Vec::new();
            for s in signs {
                let (c, [r, g, b]) = (place(s.at), s.tint);
                // A moon lies over its planet: its words go below.
                let mut text = c;
                while taken.iter().any(|t| (t.x - text.x).abs() < 130.0 && (t.y - text.y).abs() < 30.0) {
                    text.y += 31.0;
                }
                taken.push(text);
                let picked = s.aim.is_some() && s.aim == game.space.aim;
                let color = Color32::from_rgba_unmultiplied(r, g, b, if picked { 255 } else { 190 });
                p.circle_stroke(c, if picked { 15.0 } else { 6.0 }, Stroke::new(if picked { 2.5_f32 } else { 1.5 }, color));
                words(&p, text + vec2(if picked { 22.0 } else { 12.0 }, -7.0), &s.name, if picked { 15.0 } else { 12.0 }, color);
                words(&p, text + vec2(if picked { 22.0 } else { 12.0 }, 8.0), &s.note, 11.0, Color32::from_white_alpha(170));
            }
            let c = screen.center();
            let pen = Stroke::new(1.6_f32, if game.space.aim.is_some() { GREEN } else { Color32::from_white_alpha(200) });
            for d in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
                p.line_segment([c + d * 5.0, c + d * 13.0], pen);
            }
            p.circle_filled(c, 1.6, pen.color);
            let hint = match game.space.aim {
                Some(Aim::Body(_)) => Some("R: pulso até este mundo"),
                Some(Aim::Star(_)) => Some("J: salto até esta estrela"),
                None => None,
            };
            if let Some(hint) = hint {
                let hint = game.keymap.prompt(hint);
                words(&p, c + vec2(-80.0, 44.0), &hint, 14.0, GREEN);
            }
        }
    }
    if game.space.shop {
        counter(ctx, game);
    }
}

fn streaks(p: &egui::Painter, screen: egui::Rect, way: f32, age: f32) {
    if way <= 0.0 {
        return;
    }
    let (c, far) = (screen.center(), screen.width() * 0.7);
    let strength = (way * 8.0).min(1.0) * ((1.0 - way) * 6.0).min(1.0);
    for i in 0..90_u32 {
        let h = crate::core::seed::mix64(u64::from(i) * 7919);
        let a = (h % 6283) as f32 / 1000.0;
        let run = ((h >> 20) % 1000) as f32 / 1000.0 + age * (0.5 + ((h >> 32) % 100) as f32 / 90.0);
        let r = run.fract().powi(2);
        let v = vec2(a.cos(), a.sin());
        let (from, to) = (c + v * (far * (0.10 + r * 0.9)), c + v * (far * (0.10 + r * 0.9) + 30.0 + 260.0 * r * strength));
        p.line_segment([from, to], Stroke::new(1.0 + r * 1.6, Color32::from_rgba_unmultiplied(180, 226, 255, (200.0 * r * strength + 20.0 * strength) as u8)));
    }
}

fn counter(ctx: &egui::Context, game: &mut Game) {
    let mut open = true;
    let name = |id: u16| crate::items::definition(id).map_or(String::new(), |d| d.name);
    egui::Window::new("Balcão da estação").open(&mut open).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).frame(glass(CYAN)).show(ctx, |ui| {
        ui.label("Aqui se troca, não se vende. Vale o que está na mochila e no depósito da Lázaro-09.");
        ui.separator();
        for (i, (give, n, get, m)) in game.offers().into_iter().enumerate() {
            let held = game.stored(give);
            ui.horizontal(|ui| {
                let can = game.inventory.creative || held >= u32::from(n);
                if ui.add_enabled(can, egui::Button::new("Trocar")).clicked() && !game.trade_offer(i) {
                    game.chat.print("Depósito da nave cheio.");
                }
                ui.label(format!("{n} {}  →  {m} {}", name(give), name(get)));
                ui.small(format!("você tem {held}"));
            });
        }
        ui.small("Esc fecha.");
    });
    if !open {
        game.space.shop = false;
    }
}

/// Signs of the frame: where each mark falls on the screen.
pub fn signs(game: &Game, on_glass: impl Fn(glam::DVec3) -> Option<[f32; 2]>) -> Vec<Sign> {
    if game.mode == Mode::Foot || game.transfer.is_some() {
        return Vec::new();
    }
    game.space_marks().into_iter().filter_map(|m| Some(Sign { at: on_glass(m.at)?, name: m.name, note: m.note, tint: m.tint, aim: m.aim })).collect()
}
