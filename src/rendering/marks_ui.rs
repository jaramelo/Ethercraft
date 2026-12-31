//! The player's marks inside the planet map: list, names, types, sharing.
use crate::game::{
    waypoints::{Mark, MarkKind, MAX_WAYPOINTS},
    Game,
};
use egui::{Color32, RichText};

pub fn color(kind: MarkKind) -> Color32 {
    let [r, g, b] = kind.rgb();
    Color32::from_rgb(r, g, b)
}

/// The numbered dot of a mark on any map.
pub fn dot(painter: &egui::Painter, at: egui::Pos2, mark: &Mark) {
    painter.circle_filled(at, 8.0, Color32::from_black_alpha(190));
    painter.circle_stroke(at, 8.0, egui::Stroke::new(1.5_f32, color(mark.kind)));
    painter.text(at, egui::Align2::CENTER_CENTER, mark.n.to_string(), egui::FontId::proportional(11.0), color(mark.kind));
}

pub fn list(ui: &mut egui::Ui, game: &mut Game) {
    let marks = game.marks();
    egui::CollapsingHeader::new(format!("Meus marcadores ({}/{MAX_WAYPOINTS})", marks.len())).id_source("my_marks").default_open(!marks.is_empty()).show(ui, |ui| {
        if marks.is_empty() {
            ui.small(game.keymap.prompt("Nenhum ainda. A pé, grave o lugar onde está (P)."));
            return;
        }
        let friends = game.party.on && !game.party.peers.is_empty();
        let (mut change, mut gone, mut share, mut land) = (None, None, None, None);
        egui::ScrollArea::vertical().id_source("marks_scroll").max_height(132.0).show(ui, |ui| {
            egui::Grid::new("marks_grid").num_columns(5).spacing([8.0, 4.0]).show(ui, |ui| {
                for m in &marks {
                    ui.colored_label(color(m.kind), RichText::new(m.n.to_string()).strong());
                    let mut name = m.name.clone();
                    if ui.add(egui::TextEdit::singleline(&mut name).id_source(("mark_name", m.n)).desired_width(170.0).char_limit(32).hint_text(m.kind.label())).changed() {
                        change = Some((m.at, name, m.kind, m.from.clone()));
                    }
                    let mut kind = m.kind;
                    egui::ComboBox::from_id_source(("mark_kind", m.n)).width(92.0).selected_text(RichText::new(kind.label()).color(color(kind))).show_ui(ui, |ui| {
                        for k in MarkKind::ALL {
                            ui.selectable_value(&mut kind, k, RichText::new(k.label()).color(color(k)));
                        }
                    });
                    if kind != m.kind {
                        change = Some((m.at, m.name.clone(), kind, m.from.clone()));
                    }
                    let far = super::flight_ui::metres(m.at.distance(game.position()));
                    ui.small(if m.from.is_empty() { far } else { format!("{far} · de {}", m.from) });
                    ui.horizontal(|ui| {
                        if ui.small_button("Pousar aqui").on_hover_text("Faz deste lugar o destino da SSTO.").clicked() {
                            land = Some(m.at);
                        }
                        if friends && ui.small_button("Enviar").on_hover_text("Manda uma cópia aos amigos da sessão.").clicked() {
                            share = Some(m.clone());
                        }
                        if ui.small_button("Apagar").clicked() {
                            gone = Some(m.at);
                        }
                    });
                    ui.end_row();
                }
            });
        });
        if let Some((at, name, kind, from)) = change {
            game.note_mark(at, &name, kind, &from);
        }
        if let Some(at) = land {
            game.landing_site = Some(at.normalize().to_array());
        }
        if let Some(mark) = share {
            game.share_mark(&mark);
        }
        if let Some(at) = gone {
            game.forget_mark(at);
        }
    });
}
