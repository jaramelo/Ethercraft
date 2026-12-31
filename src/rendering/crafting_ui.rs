//! The chain of a recipe: every step still missing, on which bench, and where
//! the raw material comes from on the planet under the player's feet.
use crate::{
    game::Game,
    production::{Step, Via},
};
use egui::{Color32, RichText};

/// The chain on show, worked out again only when something changed.
#[derive(Default)]
pub struct ChainView {
    key: Option<(u16, u8, u64, u64)>,
    steps: Vec<Step>,
}

impl ChainView {
    fn refresh(&mut self, game: &Game, id: u16, tier: u8) {
        let key = (id, tier, game.planet.seed, crate::game::goal::contents(&game.inventory));
        if self.key != Some(key) {
            self.key = Some(key);
            self.steps = game.chain_here(id, tier);
        }
    }

    /// The pinned goal in one block: what it is, how far, and what to do now.
    pub fn goal_line(&mut self, ui: &mut egui::Ui, game: &Game, id: u16) {
        self.refresh(game, id, game.crafting_tier());
        let name = crate::items::definition(id).map_or_else(|| format!("#{id}"), |d| d.name);
        let done = self.steps.iter().skip(1).filter(|s| s.have >= s.want).count();
        let of = self.steps.len().saturating_sub(1);
        ui.label(RichText::new(if of > 0 { format!("★ META · {name} · {done}/{of}") } else { format!("★ META · {name}") }).small().strong().color(super::hud_ui::AMBER));
        if let Some(step) = crate::game::goal::next_step(&self.steps) {
            ui.label(RichText::new(crate::game::goal::advice(step)).color(Color32::from_rgb(225, 235, 240)));
        }
    }

    /// Shows how to get `id`; returns an item whose own recipe was asked for.
    pub fn show(&mut self, ui: &mut egui::Ui, game: &mut Game, id: u16, tier: u8) -> Option<u16> {
        self.refresh(game, id, tier);
        if !matches!(self.steps.first().map(|s| &s.via), None | Some(Via::Unknown)) {
            let pinned = game.progress.goal.is_some_and(|g| g.id == id);
            let (text, tip) = if pinned { ("× Soltar meta", "A tela deixa de mostrar o próximo passo") } else { ("★ Fixar como meta", "A tela passa a mostrar o próximo passo até o item ficar pronto") };
            if ui.button(text).on_hover_text(tip).clicked() {
                game.toggle_goal(id);
            }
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
