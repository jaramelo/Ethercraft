//! Panel of the instruments, in the expedition page, and their marks on the
//! small map.
use super::hud_ui::AMBER;
use crate::{
    game::{sensors::{metres, placed, Source}, Game},
    sensors::Kind,
};
use egui::{Color32, RichText};
use glam::DVec3;

const FOUND: Color32 = Color32::from_rgb(255, 150, 70);
const OWN: Color32 = Color32::from_rgb(120, 230, 255);

pub(super) fn show(ui: &mut egui::Ui, game: &Game) {
    let all = placed(game);
    if all.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(format!("Rede de sensores · {} aparelho(s) neste mundo", all.len())).id_source("sensors").default_open(true).show(ui, |ui| {
        let now = game.environment.time_s;
        let seismographs = all.iter().filter(|(i, _)| i.kind == Kind::Seismograph).count();
        for (i, at) in &all {
            let state = if i.listens_since(now).is_none() { " · calibrando" } else { "" };
            ui.label(RichText::new(format!("{} · {}{state}", i.name(), game.bearing_text(*at))).strong());
            for line in game.sensors.reports.iter().filter(|r| r.key == i.key).flat_map(|r| &r.lines) {
                if line.starts_with("Alerta") {
                    ui.colored_label(AMBER, line);
                } else {
                    ui.label(line);
                }
            }
        }
        if seismographs == 0 {
            return;
        }
        ui.separator();
        ui.label(RichText::new("O que o chão conta").strong());
        if game.sensors.signals.is_empty() {
            ui.small("Nada tremeu por perto ainda.");
        }
        for s in game.sensors.signals.iter().take(12) {
            match &s.spots[..] {
                [at] => ui.colored_label(FOUND, format!("{} · {} · {}", s.label, s.detail, game.bearing_text(*at))),
                [a, b] => ui.label(format!("{} · dois lugares possíveis: {} ou {}", s.label, game.bearing_text(*a), game.bearing_text(*b))),
                _ => ui.label(format!("{} · a {} do sismógrafo {}, direção desconhecida", s.label, metres(s.heard[0].1), s.heard[0].0)),
            };
        }
        if seismographs < 3 {
            ui.small("Três sismógrafos em triângulo, a pelo menos 250 m um do outro, acham a origem.");
        }
    });
}

/// `spot` turns a place into an offset from the middle of the map.
pub(super) fn marks(painter: &egui::Painter, rect: egui::Rect, game: &Game, spot: impl Fn(DVec3) -> egui::Vec2) {
    let limit = rect.width() * 0.46;
    let clamp = |v: egui::Vec2| if v.length() > limit { (v.normalized() * limit, 0.85) } else { (v, 1.0) };
    for (_, at) in placed(game) {
        let v = spot(at);
        if v.length() <= limit {
            painter.rect_filled(egui::Rect::from_center_size(rect.center() + v, egui::Vec2::splat(5.0)), 0.0, OWN);
        }
    }
    for s in game.sensors.signals.iter().filter(|s| !s.spots.is_empty()).take(12) {
        for at in &s.spots {
            let (v, faint) = clamp(spot(*at));
            let (c, r) = (rect.center() + v, if s.source == Source::Quake { 5.0 } else { 6.0 });
            let color = FOUND.gamma_multiply(faint);
            if s.spots.len() == 1 {
                painter.add(egui::Shape::convex_polygon(vec![c + egui::vec2(0.0, -r), c + egui::vec2(r, r), c + egui::vec2(-r, r)], color, egui::Stroke::new(1.0_f32, Color32::BLACK)));
            } else {
                painter.circle_stroke(c, r, egui::Stroke::new(2.0_f32, color));
            }
        }
    }
}
