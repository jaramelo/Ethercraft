//! Panel of the herd, in the expedition page of the inventory.
use super::hud_ui::AMBER;
use crate::{
    game::Game,
    lineage::{self, Gene},
    simulation::livestock::MAX_HERD,
};
use egui::{Color32, RichText};

/// A gene as a mark on a line: middle is what the wild ones have.
fn scale(ui: &mut egui::Ui, gene: Gene, x: f64) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(66.0, 12.0), egui::Sense::hover());
    let paint = ui.painter();
    let at = |x: f64| egui::pos2(rect.center().x + rect.width() * 0.5 * x as f32, rect.center().y);
    paint.line_segment([at(-1.0), at(1.0)], (1.0, Color32::from_gray(90)));
    paint.line_segment([at(0.0) - egui::vec2(0.0, 4.0), at(0.0) + egui::vec2(0.0, 4.0)], (1.0, Color32::from_gray(120)));
    paint.line_segment([at(0.0), at(x)], (4.0, AMBER));
    response.on_hover_text(format!("{}: {:+.0} (0 é a média dos animais soltos)", gene.label(), x * 100.0));
}

pub(super) fn show(ui: &mut egui::Ui, game: &mut Game) {
    let planet = game.planet.seed;
    let mut herd: Vec<_> = game.livestock.iter().filter(|t| t.planet == planet).collect();
    if herd.is_empty() {
        return;
    }
    // Kin together, the newest generation first.
    herd.sort_by(|a, b| a.animal.spawn.species.name.cmp(&b.animal.spawn.species.name).then(b.line.generation.cmp(&a.line.generation)).then(a.animal.spawn.id.cmp(&b.animal.spawn.id)));
    let mut free = None;
    egui::CollapsingHeader::new(format!("Rebanho · {} aqui, {} de {MAX_HERD} ao todo", herd.len(), game.livestock.len())).id_source("herd").default_open(herd.len() <= 12).show(ui, |ui| {
        ui.small("Cada cria recebe metade dos genes de cada pai. Escolha quem alimentar para fixar uma raça, e solte quem não quer manter.");
        for b in game.progress.memory.breeds.iter().filter(|b| b.planet == planet) {
            let kind = herd.iter().find(|t| t.animal.spawn.species.id == b.species).map_or("espécie que não está mais aqui", |t| t.animal.spawn.species.name.as_str());
            ui.label(RichText::new(format!("Raça {} de {kind}: {} vivos", b.gene.breed(b.high).unwrap_or_default(), game.breed_count(b))).color(AMBER));
        }
        let mut kind = 0;
        for t in herd {
            let (s, g) = (&t.animal.spawn, &t.line.genome);
            if s.species.id != kind {
                kind = s.species.id;
                ui.separator();
                ui.label(RichText::new(&s.species.name).strong());
                ui.horizontal(|ui| {
                    ui.add_sized([210.0, 12.0], egui::Label::new(""));
                    for gene in Gene::USEFUL {
                        ui.add_sized([66.0, 12.0], egui::Label::new(RichText::new(gene.label()).small()));
                    }
                });
            }
            ui.horizontal(|ui| {
                let [r, gr, b] = s.species.color.map(|c| (c * 255.0) as u8);
                let (dot, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter().rect_filled(dot, 2.0, Color32::from_rgb(r, gr, b));
                let age = if t.growth < 0.95 { " · filhote" } else { "" };
                let origin = if t.line.generation == 0 { "da natureza".into() } else { format!("{}ª geração", t.line.generation) };
                ui.add_sized([190.0, 14.0], egui::Label::new(format!("{} · {origin}{age}", lineage::name(s.id))).truncate());
                for gene in Gene::USEFUL {
                    scale(ui, gene, g.of(gene));
                }
                let mut notes = Vec::new();
                if g.inbreeding() > 0.0 {
                    notes.push(format!("consanguinidade {:.0}%", g.inbreeding() * 100.0));
                }
                if g.glows() {
                    notes.push("brilha".into());
                } else if g.carries_glow() {
                    notes.push("carrega o gene do brilho".into());
                }
                if ui.small_button("Soltar").on_hover_text("O animal volta para a natureza e não pode ser recuperado.").clicked() {
                    free = Some(s.id);
                }
                ui.small(notes.join(" · "));
            });
        }
    });
    if let Some(id) = free {
        game.release_tame(id);
    }
}
