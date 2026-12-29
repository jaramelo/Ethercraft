//! Panel of the plant diseases, in the expedition page, and their fronts on
//! the small map.
use crate::{
    game::{plague::CLEAN_BATTERY, sensors::metres, Game, Mode},
    plague::SAMPLES,
};
use egui::{Color32, RichText};
use glam::DVec3;

const SICK: Color32 = Color32::from_rgb(226, 122, 84);
const HEALED: Color32 = Color32::from_rgb(126, 214, 120);

pub(super) fn show(ui: &mut egui::Ui, game: &mut Game) {
    let (all, year) = (game.outbreaks(), game.world_year());
    let spores = game.progress.memory.plague.spores;
    let here = game.strain_at(game.astronaut);
    if all.is_empty() && spores.is_none() && here.is_none() {
        return;
    }
    egui::CollapsingHeader::new("Pragas das plantas").id_source("plague").default_open(true).show(ui, |ui| {
        if let Some(s) = spores {
            ui.colored_label(SICK, format!("Esporos de {} no traje ({:.0}%).", s.strain.name(), s.load * 100.0));
            if game.mode == Mode::Foot {
                ui.small("Entre na água ou use a câmara de ar da nave para limpar.");
            } else if ui.button(format!("Limpar o traje ({CLEAN_BATTERY:.0}% da bateria)")).clicked() {
                let said = game.clean_suit();
                game.chat.print(said);
            }
        }
        let book = &game.progress.memory.plague;
        if let Some(s) = here.filter(|s| !all.iter().any(|o| o.strain.id == s.id)) {
            ui.label(format!("Aqui: {}. Mata {}. Nasceu neste lugar e passa sozinha. Amostras: {} de {SAMPLES}.", s.name(), s.victims(), book.read(s.id)));
        }
        for o in &all {
            let alive = o.alive(year);
            ui.colored_label(if alive { SICK } else { HEALED }, RichText::new(format!("{}  {}", o.strain.name(), game.bearing_text(o.at))).strong());
            let state = match o.ended {
                Some(e) => format!("Contida há {:.0} ano(s), a {} de onde começou.", year - e, metres(o.front(year))),
                None if alive => format!("Mata {}. Já chega a {} e avança {} por ano.", o.strain.victims(), metres(o.front(year)), metres(o.strain.pace())),
                None => format!("Perdeu a força a {} de onde começou.", metres(o.front(year))),
            };
            ui.label(state);
            if alive {
                let n = book.read(o.strain.id);
                ui.small(if n < SAMPLES {
                    format!("Amostras: {n} de {SAMPLES}. Colha plantas na borda doente.")
                } else {
                    format!("Tratamento: {} dose(s) de biofungicida no chão doente.", o.cure(year).saturating_sub(o.doses).max(1))
                });
            }
        }
    });
}

/// `spot` turns a place into an offset from the middle of the map.
pub(super) fn marks(painter: &egui::Painter, rect: egui::Rect, game: &Game, scale: f32, spot: impl Fn(DVec3) -> egui::Vec2) {
    let (painter, year) = (painter.with_clip_rect(rect), game.world_year());
    for o in game.outbreaks() {
        let color = if o.alive(year) { SICK } else { HEALED.gamma_multiply(0.6) };
        painter.circle_stroke(rect.center() + spot(o.at), o.front(year) as f32 * scale, egui::Stroke::new(1.5_f32, color));
    }
}
