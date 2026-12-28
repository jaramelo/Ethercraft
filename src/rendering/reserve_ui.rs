//! The nature reserves in the expedition page and on the small map.
use crate::game::Game;
use egui::{Color32, RichText, Stroke};
use glam::DVec3;

const LINE: Color32 = Color32::from_rgb(236, 214, 120);

pub(super) fn show(ui: &mut egui::Ui, game: &Game) {
    let all = game.reserves();
    if all.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(format!("Reservas naturais · {} neste mundo", all.len())).id_source("reserves").default_open(true).show(ui, |ui| {
        let clock = game.world_clock();
        for (r, at) in &all {
            ui.colored_label(LINE, RichText::new(format!("{}  {}", r.name, game.bearing_text(*at))).strong());
            for line in game.reserve_lines(r) {
                ui.label(line);
            }
            if r.kinds > 0 {
                ui.add(egui::ProgressBar::new(r.fullness(clock) as f32).desired_width(220.0).fill(LINE.gamma_multiply(0.5)).text(RichText::new("vida selvagem").small().color(Color32::WHITE)));
            }
        }
        ui.small("Dentro delas ninguém caça nem escava. O que foi construído continua podendo ser desmontado, e quem é atacado pode se defender.");
    });
}

/// `spot` turns a place into an offset from the middle of the map.
pub(super) fn marks(painter: &egui::Painter, rect: egui::Rect, game: &Game, scale: f32, spot: impl Fn(DVec3) -> egui::Vec2) {
    let painter = painter.with_clip_rect(rect);
    for (r, at) in game.reserves() {
        let c = rect.center() + spot(at);
        painter.circle_stroke(c, f32::from(r.reach) * scale, Stroke::new(1.5_f32, LINE));
        painter.circle_filled(c, 3.0, LINE);
    }
}
