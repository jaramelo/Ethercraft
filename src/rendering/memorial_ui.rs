//! Panel of the memorial garden, in the expedition page of the inventory.
use super::hud_ui::AMBER;
use crate::{
    game::{sensors::metres, Game, Mode},
    memorial::{BEDS, CASE},
};
use egui::{Color32, RichText};

const GREEN: Color32 = Color32::from_rgb(130, 220, 150);
const FAINT: Color32 = Color32::from_rgb(150, 160, 170);

pub(super) fn show(ui: &mut egui::Ui, game: &mut Game) {
    let garden = &game.ship_systems.garden;
    let groves = game.groves_here();
    let planted = garden.planted().count();
    if planted == 0 && garden.held.is_empty() && groves.is_empty() && game.mode != Mode::Mothership {
        return;
    }
    egui::CollapsingHeader::new(format!("Jardim memorial · {planted} de {BEDS} canteiros")).id_source("memorial").default_open(true).show(ui, |ui| {
        if !garden.held.is_empty() {
            ui.colored_label(AMBER, format!("No estojo: {} de {CASE}", garden.held.len()));
            for c in &garden.held {
                ui.label(format!("{} ({}), {} · {}", c.name(), c.leaf.label(), if c.rooted { "enraizada" } else { "cortada" }, c.world));
            }
        }
        for (i, b) in garden.planted() {
            let Some(plate) = game.plate(i) else { continue };
            let color = if b.ripe() { GREEN } else if b.alive() { Color32::WHITE } else { FAINT };
            ui.colored_label(color, format!("{}. {plate}", i + 1));
        }
        if planted > 0 {
            ui.small(format!("As adultas devolvem {:.1}% da água do núcleo. Sem energia, todas morrem em 6 anos.", garden.recycling() * 100.0));
        } else {
            ui.small("Leve mudas no Estojo de mudas até a sala de popa, à esquerda do corredor.");
        }
        for (g, reach) in &groves {
            ui.colored_label(GREEN, RichText::new(format!("Bosque de {}  {}", g.plant.name(), game.bearing_text(g.at))).strong());
            ui.small(format!("Cobre {} em volta{}.", metres(*reach), if g.home() { ", no lugar de origem" } else { "" }));
        }
    });
}
