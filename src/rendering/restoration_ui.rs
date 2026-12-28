//! Panel of the restoration stations, in the expedition page, and the land
//! they look after on the small map.
use crate::{
    game::{sensors::metres, Game},
    restoration::{groups, KINDS, LINK_M, RESERVE},
};
use egui::{Color32, RichText};
use glam::DVec3;

const GREEN: Color32 = Color32::from_rgb(126, 214, 120);
const SOIL: Color32 = Color32::from_rgb(186, 140, 92);
const FAUNA: Color32 = Color32::from_rgb(240, 190, 96);

pub(super) fn show(ui: &mut egui::Ui, game: &Game) {
    let all = game.plots();
    if all.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(format!("Restauração ambiental · {} estação(ões) neste mundo", all.len())).id_source("restoration").default_open(true).show(ui, |ui| {
        for (p, at) in &all {
            ui.label(RichText::new(format!("{} · {}", p.name(), game.bearing_text(*at))).strong());
            if p.fit > 0.0 {
                ui.horizontal(|ui| {
                    let mut bar = |what: &str, share: f64, color| {
                        ui.add(egui::ProgressBar::new(share as f32).desired_width(92.0).fill(color).text(RichText::new(what).small().color(Color32::WHITE)));
                    };
                    bar("solo", p.soil, SOIL.gamma_multiply(0.75));
                    bar("plantas", p.plants, GREEN.gamma_multiply(0.6));
                    if p.living {
                        bar("animais", p.fauna, FAUNA.gamma_multiply(0.65));
                    }
                });
            }
            for line in game.plot_lines(p).into_iter().skip(usize::from(p.fit > 0.0)) {
                ui.label(line);
            }
            if p.seeds.len() < KINDS && !p.seeds.is_empty() {
                let names: Vec<String> = p.seeds.iter().map(|id| super::look_info::item_name(*id)).collect();
                ui.small(format!("Já tem: {}.", names.join(", ")));
            }
        }
        let at: Vec<DVec3> = all.iter().map(|p| p.1).collect();
        let done = groups(&at).iter().map(|g| (g.iter().filter(|i| all[**i].0.complete()).count(), g.len())).max();
        ui.separator();
        match done {
            Some((n, of)) if n >= RESERVE && n == of => ui.colored_label(GREEN, "Reserva natural formada."),
            Some((n, _)) => ui.small(format!("Reserva natural: {} de {RESERVE} estações ligadas e completas. Elas se ligam a menos de {} uma da outra.", n.min(RESERVE), metres(LINK_M))),
            None => ui.small(""),
        };
    });
}

/// `spot` turns a place into an offset from the middle of the map.
pub(super) fn marks(painter: &egui::Painter, rect: egui::Rect, game: &Game, scale: f32, spot: impl Fn(DVec3) -> egui::Vec2) {
    let painter = painter.with_clip_rect(rect);
    for c in game.restoration.care.iter().filter(|c| c.years > 0.0) {
        let (a, b) = (rect.center() + spot(c.a), rect.center() + spot(c.b));
        if c.a == c.b {
            painter.circle_stroke(a, c.reach as f32 * scale, egui::Stroke::new(1.5_f32, GREEN));
        } else {
            painter.line_segment([a, b], egui::Stroke::new(1.5_f32, GREEN.gamma_multiply(0.7)));
        }
    }
    for (_, at) in game.plots() {
        painter.circle_filled(rect.center() + spot(at), 3.5, GREEN);
    }
}
