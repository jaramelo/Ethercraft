//! Vesper's part of the expedition page: her modules, her last report and
//! the places she remembers, then and now.
use crate::{
    game::{scouting::Module, Game},
    scouting::{Change, Scene, SIDE},
};
use egui::{Color32, RichText};

const VIOLET: Color32 = Color32::from_rgb(196, 150, 255);
const CHANGED: Color32 = Color32::from_rgb(255, 196, 84);
const CELL: f32 = 5.0;

pub(super) fn show(ui: &mut egui::Ui, game: &mut Game) {
    egui::CollapsingHeader::new("Vesper").id_source("vesper").default_open(true).show(ui, |ui| {
        ui.small(format!("{}: ela explora na frente. Em cavernas, pelo eco; ao ar livre, do alto.", game.keymap.now("O")));
        modules(ui, game);
        if !game.scout.report.is_empty() {
            ui.label(RichText::new("Último relato").strong().color(VIOLET));
            for line in &game.scout.report {
                ui.label(line);
            }
        }
        places(ui, game);
    });
}

fn modules(ui: &mut egui::Ui, game: &mut Game) {
    let fitted = game.progress.vesper_modules.clone();
    if fitted.is_empty() {
        return;
    }
    if !game.progress.vesper_humanoid {
        ui.small("Os módulos estão parados: eles só funcionam no corpo sintético.");
    }
    for id in fitted {
        let Some(module) = Module::of(id) else { continue };
        ui.horizontal(|ui| {
            if ui.small_button("Retirar").clicked() {
                game.remove_module(id);
            }
            ui.label(RichText::new(super::look_info::item_name(id)).strong());
        });
        ui.small(module.effect());
    }
}

fn places(ui: &mut egui::Ui, game: &Game) {
    let here: Vec<&Scene> = game.progress.memory.scenes.iter().filter(|s| s.planet == game.planet.seed).collect();
    if here.is_empty() {
        return;
    }
    // One line for each place, the nearest first.
    let mut spots: Vec<&Scene> = Vec::new();
    for s in &here {
        if !spots.iter().any(|o| o.same_place(s.planet, s.place(), s.cave)) {
            spots.push(s);
        }
    }
    spots.sort_by(|a, b| a.place().distance(game.astronaut).total_cmp(&b.place().distance(game.astronaut)));
    ui.label(RichText::new(format!("Lugares na memória dela: {}", spots.len())).strong().color(VIOLET));
    if let Some(c) = &game.scout.compared {
        pair(ui, &c.then, &c.now, &c.change);
    } else {
        ui.horizontal(|ui| map(ui, here.iter().rev().find(|s| s.same_place(spots[0].planet, spots[0].place(), spots[0].cave)).copied().unwrap_or(spots[0]), None));
    }
    for s in spots.iter().take(6) {
        let visits = here.iter().filter(|o| o.same_place(s.planet, s.place(), s.cave)).count();
        ui.small(format!("{} · {} · {visits} registro(s) desde {:.0}", s.name, game.bearing_text(s.place()), crate::travel::START_YEAR + s.year));
    }
}

fn pair(ui: &mut egui::Ui, then: &Scene, now: &Scene, change: &Change) {
    ui.horizontal(|ui| {
        map(ui, then, None);
        map(ui, now, Some(change));
    });
    if change.lines.is_empty() {
        ui.label("Nada mudou.");
    }
    for line in &change.lines {
        ui.label(format!("• {line}"));
    }
}

/// The ground from above, north up; what changed gets a yellow corner.
fn map(ui: &mut egui::Ui, scene: &Scene, change: Option<&Change>) {
    ui.vertical(|ui| {
        ui.small(format!("{} · ano {:.0}", scene.name, crate::travel::START_YEAR + scene.year));
        let side = CELL * SIDE as f32;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
        let mut mesh = egui::Mesh::default();
        for (i, (id, h)) in scene.top.iter().zip(&scene.height).enumerate() {
            let at = rect.min + egui::vec2((i % SIDE) as f32, (i / SIDE) as f32) * CELL;
            let light = (1.0 + f32::from(*h) * 0.035).clamp(0.45, 1.5);
            let color = match id {
                0 => Color32::from_gray(18),
                270 => Color32::from_rgb(40, 96, 160),
                _ => {
                    let [r, g, b] = super::scene::voxel_color(*id).map(|c| (c * light * 255.0).clamp(0.0, 255.0) as u8);
                    Color32::from_rgb(r, g, b)
                }
            };
            mesh.add_colored_rect(egui::Rect::from_min_size(at, egui::Vec2::splat(CELL)), color);
            if change.is_some_and(|c| c.cells.get(i) == Some(&true)) {
                mesh.add_colored_rect(egui::Rect::from_min_size(at, egui::Vec2::splat(2.0)), CHANGED);
            }
        }
        ui.painter().add(mesh);
        ui.painter().circle_stroke(rect.center(), 3.0, egui::Stroke::new(1.5_f32, Color32::WHITE));
    });
}
