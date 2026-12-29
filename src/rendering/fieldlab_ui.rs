//! The portable laboratory on screen: the last reading, the dossiers in the
//! expedition page and their places on the small map.
use crate::{
    fieldlab::{change, describe, Matter},
    game::Game,
};
use egui::{pos2, vec2, Align2, Color32, FontId, RichText, Stroke};
use glam::DVec3;

const LINE: Color32 = Color32::from_rgb(126, 236, 200);

fn color(m: Matter) -> Color32 {
    match m {
        Matter::Rock => Color32::from_rgb(206, 160, 116),
        Matter::Plant => Color32::from_rgb(126, 214, 120),
        Matter::Insect => Color32::from_rgb(244, 208, 90),
        Matter::Tissue => Color32::from_rgb(236, 130, 120),
        Matter::Water => Color32::from_rgb(98, 180, 244),
        Matter::Air => Color32::from_rgb(204, 214, 232),
    }
}

/// One square for each matter: filled when read.
fn boxes(ui: &mut egui::Ui, has: impl Fn(Matter) -> bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(6.0 * 20.0, 18.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    for (i, m) in Matter::ALL.into_iter().enumerate() {
        let r = egui::Rect::from_min_size(rect.min + vec2(i as f32 * 20.0 + 1.0, 1.0), vec2(16.0, 16.0));
        let on = has(m);
        painter.rect(r, 3.0, if on { color(m) } else { Color32::from_rgb(20, 26, 32) }, Stroke::new(1.0_f32, color(m)));
        painter.text(r.center(), Align2::CENTER_CENTER, &m.label()[..1], FontId::proportional(11.0), if on { Color32::BLACK } else { color(m) });
    }
}

pub(super) fn card(ctx: &egui::Context, game: &Game) {
    let Some(c) = &game.lab.card else { return };
    egui::Area::new(egui::Id::new("lab_card")).anchor(Align2::RIGHT_CENTER, [-14.0, 40.0]).interactable(false).show(ctx, |ui| {
        egui::Frame::none().fill(Color32::from_rgba_unmultiplied(8, 18, 22, 226)).stroke(Stroke::new(1.0_f32, color(c.matter))).rounding(6.0).inner_margin(9.0).show(ui, |ui| {
            ui.set_width(300.0);
            ui.label(RichText::new(&c.title).strong().color(color(c.matter)));
            for (i, line) in c.lines.iter().enumerate() {
                ui.label(RichText::new(line).small().color(if i == 0 { Color32::WHITE } else { Color32::from_rgb(190, 206, 210) }));
            }
            if let Some(d) = game.dossier_at(game.astronaut) {
                ui.add_space(3.0);
                boxes(ui, |m| d.has(m));
            }
        });
    });
}

pub(super) fn show(ui: &mut egui::Ui, game: &mut Game) {
    let all: Vec<_> = game.dossiers().into_iter().cloned().collect();
    if all.is_empty() {
        return;
    }
    let mut drop = None;
    egui::CollapsingHeader::new(format!("Laboratório portátil · {} dossiê(s) neste mundo", all.len())).id_source("fieldlab").default_open(true).show(ui, |ui| {
        let year = game.world_year();
        for d in &all {
            ui.horizontal(|ui| {
                boxes(ui, |m| d.has(m));
                ui.colored_label(LINE, RichText::new(format!("{}  {}", d.name, game.bearing_text(d.at))).strong());
                let erase = ui.small_button("Apagar").on_hover_text("Shift+clique apaga o dossiê e o que ele ensinou sobre este mundo.");
                if erase.clicked() && ui.input(|i| i.modifiers.shift) {
                    drop = Some(d.number);
                }
            });
            let missing: Vec<_> = d.missing().iter().map(|m| m.label().to_lowercase()).collect();
            ui.small(if d.done { "Completo".to_string() } else { format!("Falta: {}", missing.join(", ")) });
            egui::CollapsingHeader::new("Leituras").id_source(("lab_samples", d.number)).default_open(all.len() == 1).show(ui, |ui| {
                for s in &d.samples {
                    ui.colored_label(color(s.matter), format!("{} · {}", s.matter.label(), s.name));
                    ui.small(format!("há {:.0} ano(s): {}", (year - s.last.year).max(0.0), describe(s.matter, &s.last.figures)));
                    if s.last.year > s.first.year {
                        let diff = change(s.matter, &s.first.figures, &s.last.figures).unwrap_or_else(|| "nada mudou".into());
                        ui.small(RichText::new(format!("Desde a primeira, {:.0} anos antes: {diff}", s.last.year - s.first.year)).color(LINE));
                    }
                }
            });
        }
        ui.small("Cada tipo de leitura vale para este mundo inteiro. Repetir a amostra no mesmo lugar, anos depois, mostra o que mudou.");
    });
    if let Some(n) = drop {
        game.forget_dossier(n);
    }
}

/// `spot` turns a place into an offset from the middle of the map.
pub(super) fn marks(painter: &egui::Painter, rect: egui::Rect, game: &Game, spot: impl Fn(DVec3) -> egui::Vec2) {
    let painter = painter.with_clip_rect(rect);
    for d in game.dossiers() {
        let c = rect.center() + spot(d.at);
        painter.rect(egui::Rect::from_center_size(pos2(c.x, c.y), vec2(6.0, 6.0)), 1.0, if d.done { LINE } else { Color32::from_rgb(20, 40, 38) }, Stroke::new(1.0_f32, LINE));
    }
}
