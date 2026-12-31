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

/// True when a way was just found and the map should frame it.
pub fn list(ui: &mut egui::Ui, game: &mut Game) -> bool {
    let mut found = false;
    let marks = game.marks();
    egui::CollapsingHeader::new(format!("Meus marcadores ({}/{MAX_WAYPOINTS})", marks.len())).id_source("my_marks").default_open(!marks.is_empty()).show(ui, |ui| {
        if marks.is_empty() {
            ui.small(game.keymap.prompt("Nenhum ainda. A pé, grave o lugar onde está (P)."));
            return;
        }
        let friends = game.party.on && !game.party.peers.is_empty();
        let (mut change, mut gone, mut share, mut land, mut way) = (None, None, None, None, None);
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
                        if ui.small_button("Rota").on_hover_text("Tempo a pé, subidas, água e o que o traje gasta até lá.").clicked() {
                            way = Some((m.at, m.title()));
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
        if let Some((at, title)) = way {
            if let Err(why) = game.plan_route(at, title.clone()) {
                game.route = None;
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("route_refused"), why));
            } else {
                found = true;
                ui.ctx().data_mut(|d| d.remove::<String>(egui::Id::new("route_refused")));
            }
        }
        if let Some(mark) = share {
            game.share_mark(&mark);
        }
        if let Some(at) = gone {
            game.forget_mark(at);
        }
    });
    if let Some(why) = ui.ctx().data(|d| d.get_temp::<String>(egui::Id::new("route_refused"))) {
        ui.colored_label(super::hud_ui::AMBER, why);
    }
    ways(ui, game);
    found
}

/// The ways found to a mark, side by side, for the player to choose.
fn ways(ui: &mut egui::Ui, game: &mut Game) {
    let Some(plan) = game.route.as_mut().filter(|p| p.planet == game.planet.seed) else { return };
    let mut close = false;
    ui.separator();
    ui.horizontal(|ui| {
        ui.strong(format!("Rota a pé: {}", plan.title));
        close = ui.small_button("Fechar").clicked();
    });
    for (i, way) in plan.ways.iter().enumerate() {
        ui.horizontal(|ui| {
            let on = plan.chosen == Some(i);
            let name = if i == 0 { "Direta" } else { "Contorno" };
            if ui.selectable_label(on, name).on_hover_text("Mostra o caminho na bússola e no mapa.").clicked() {
                plan.chosen = (!on).then_some(i);
            }
            ui.small(format!(
                "{} · ~{:.0} min · sobe {:.0} m · água {:.0} m · chega com bateria {:.0}%, O₂ {:.0}%, alimento {:.0}%",
                super::flight_ui::metres(way.metres), (way.seconds / 60.0).max(1.0), way.climb_m, way.water_m, way.battery, way.oxygen, way.hunger
            ));
        });
        match way.risk() {
            Some(why) => ui.label(RichText::new(format!("▲ {why}")).small().color(super::hud_ui::AMBER)),
            None => ui.label(RichText::new("✔ sem barreira conhecida").small().color(super::good())),
        };
    }
    ui.small("Estimativa pelo relevo visto de órbita: não conta árvores, cavernas nem construções.");
    if close {
        game.route = None;
    }
}
