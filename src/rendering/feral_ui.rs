//! Panel of the crops that left the old laboratories, in the expedition page
//! and at the core, and the land they hold on the small map.
use crate::{
    automata::Order,
    game::{feral::{Sight, SAMPLES}, sensors::metres, Game},
};
use egui::{Color32, RichText};
use glam::DVec3;

const LOOSE: Color32 = Color32::from_rgb(220, 116, 204);
const HELD: Color32 = Color32::from_rgb(126, 214, 120);

/// What the crop does now.
fn state(s: &Sight) -> String {
    let w = &s.works;
    if !w.powered() {
        "Sem energia na instalação, ele segue avançando.".into()
    } else if w.order != Order::Contain {
        "A instalação tem energia: ele não avança, mas também não recua.".into()
    } else if w.years_left() < w.containment_years() {
        format!("Os drones o arrancam, mas a energia acaba em {:.0} ano(s) e faltam {:.0}.", w.years_left(), w.containment_years())
    } else {
        format!("Os drones o arrancam: faltam uns {:.0} ano(s).", w.containment_years().max(1.0))
    }
}

pub(super) fn show(ui: &mut egui::Ui, game: &mut Game) {
    let all = game.escaped();
    if all.is_empty() {
        return;
    }
    egui::CollapsingHeader::new("Cultivos fugidos").id_source("feral").default_open(true).show(ui, |ui| {
        for s in &all {
            let d = s.crop.design;
            let known = s.samples >= SAMPLES;
            let color = if s.works.powered() { HELD } else { LOOSE };
            ui.colored_label(color, RichText::new(format!("{}  {}", s.crop.name(), game.bearing_text(s.at))).strong());
            ui.label(format!("Toma {} em volta de uma instalação antiga. {}", metres(s.reach), state(s)));
            ui.small(if known {
                format!("É {}. {}. Colher rende {}.", d.label(), d.harm(), d.gift())
            } else {
                format!("Amostras: {} de {SAMPLES}. Colha as plantas dele.", s.samples)
            });
            if known && !(s.claimed && s.works.powered() && s.works.order == Order::Contain) {
                ui.small("Para conter: assuma o núcleo da instalação, dê energia e escolha Conter o cultivo.");
            }
        }
    });
}

/// Line at the core of the installation that made it.
pub(super) fn core_section(ui: &mut egui::Ui, s: &Sight) {
    if s.reach > 0.0 {
        ui.colored_label(LOOSE, format!("Cultivo fugido: {} toma {} em volta. {}", s.crop.name(), metres(s.reach), state(s)));
    } else {
        ui.colored_label(HELD, format!("Os drones seguram aqui um cultivo de laboratório, {}. Sem energia, ele foge.", s.crop.name()));
    }
    ui.separator();
}

/// `spot` turns a place into an offset from the middle of the map.
pub(super) fn marks(painter: &egui::Painter, rect: egui::Rect, game: &Game, scale: f32, spot: impl Fn(DVec3) -> egui::Vec2) {
    let painter = painter.with_clip_rect(rect);
    for s in game.escaped() {
        let color = if s.works.powered() { HELD.gamma_multiply(0.7) } else { LOOSE };
        // The edge is ragged; this is its mean.
        painter.circle_stroke(rect.center() + spot(s.at), (s.reach * 0.8) as f32 * scale, egui::Stroke::new(1.5_f32, color));
    }
}
