//! The chain of a recipe: every step still missing, on which bench, and where
//! the raw material comes from on the planet under the player's feet.
use crate::{
    game::Game,
    production::{self, Step, Via},
};
use egui::{Color32, RichText};

/// The chain on show, worked out again only when something changed.
#[derive(Default)]
pub struct ChainView {
    key: Option<(u16, u8, u64, u64)>,
    steps: Vec<Step>,
}

/// Cheap mark of what the backpack holds.
fn contents(inventory: &crate::inventory::Inventory) -> u64 {
    inventory.slots.iter().fold(0, |h, s| crate::core::seed::mix64(h ^ (u64::from(s.id) << 32 | u64::from(s.count))))
}

impl ChainView {
    /// Shows how to get `id`; returns an item whose own recipe was asked for.
    pub fn show(&mut self, ui: &mut egui::Ui, game: &Game, id: u16, tier: u8) -> Option<u16> {
        let planet = game.planet.seed;
        let key = (id, tier, planet, contents(&game.inventory));
        if self.key != Some(key) {
            self.key = Some(key);
            let here = |raw: u16| {
                let general = production::source(raw)?;
                Some(crate::fabrication::element_of(raw).map_or(general, |z| production::element_hint(z, planet)))
            };
            self.steps = production::chain(id, 1, &game.inventory, tier, &here);
        }
        if self.steps.len() < 2 && !matches!(self.steps.first().map(|s| &s.via), Some(Via::Gather(_) | Via::Unknown)) {
            return None;
        }
        let missing = self.steps.iter().skip(1).filter(|s| s.have < s.want).count();
        let mut asked = None;
        egui::CollapsingHeader::new(if missing == 0 { "Cadeia completa: nada falta".to_owned() } else { format!("Cadeia completa: {missing} passo(s) faltando") })
            .id_source(("chain", id))
            .default_open(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().id_source("chain_scroll").max_height(210.0).show(ui, |ui| {
                    for step in &self.steps {
                        let done = step.have >= step.want;
                        let color = if done { super::good() } else { Color32::from_rgb(225, 238, 245) };
                        ui.horizontal(|ui| {
                            ui.add_space(f32::from(step.depth) * 14.0);
                            // Shape and count, not only the colour, tell what is done.
                            let text = format!("{} {} {}/{}", if done { "✔" } else { "○" }, step.label, step.have.min(step.want), step.want);
                            let line = ui.add(egui::Label::new(RichText::new(text).color(color)).sense(egui::Sense::click()));
                            if step.id != 0 && step.depth > 0 && line.on_hover_text("Clique para ver só este item").clicked() {
                                asked = Some(step.id);
                            }
                            let how = match &step.via {
                                Via::Stock => String::new(),
                                Via::Craft(station, true) => format!("faça aqui ({})", crate::crafting::tier_name(*station)),
                                Via::Craft(station, false) => format!("em: {}", crate::crafting::tier_name(*station)),
                                Via::Smelt(_) => "funda na fornalha".into(),
                                Via::Gather(place) => place.clone(),
                                Via::Unknown => "origem desconhecida".into(),
                            };
                            let tint = if matches!(step.via, Via::Craft(_, false)) { super::hud_ui::AMBER } else { Color32::from_rgb(150, 180, 195) };
                            ui.add(egui::Label::new(RichText::new(how).small().color(tint)).truncate());
                        });
                    }
                });
            });
        asked
    }
}
