//! "Rumo": what to do now, next and later, and the pinned project as a tree
//! from the finished piece down to the ground.
use super::AMBER;
use crate::{game::Game, recipe_chain::{How, Node}};
use egui::{Color32, RichText};

const DIM: Color32 = Color32::from_gray(150);

pub(super) fn show(ui: &mut egui::Ui, game: &mut Game) {
    for path in game.paths() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(path.when).small().strong().color(AMBER));
            ui.strong(path.what);
        });
        ui.label(RichText::new(path.why).color(DIM));
        ui.add_space(4.0);
    }
    ui.separator();
    if game.inventory.creative {
        ui.small("No modo criativo não há projetos: todos os itens estão na aba Itens.");
        return;
    }
    let Some(name) = game.project_name() else {
        ui.label("Nenhum projeto fixado.");
        ui.small("Na aba Fabricação, \"Fixar\" em qualquer receita. Na aba Nave, \"Fixar\" em um módulo. O próximo passo passa a aparecer na tela.");
        return;
    };
    ui.horizontal(|ui| {
        ui.colored_label(AMBER, RichText::new(format!("PROJETO · {name}")).strong());
        if ui.small_button("Soltar").clicked() {
            game.pin(None);
        }
    });
    ui.small("Conta o que está na mochila e no depósito da nave.");
    let mut raw = Vec::new();
    game.project_path.tree.iter().for_each(|n| n.raw(&mut raw));
    if !raw.is_empty() {
        let list: Vec<String> = raw.iter().map(|(name, n)| format!("{n}× {name}")).collect();
        ui.label(format!("Falta coletar: {}.", list.join(", ")));
    }
    ui.add_space(4.0);
    for (i, node) in game.project_path.tree.iter().enumerate() {
        branch(ui, node, 0, &i.to_string());
    }
}

fn branch(ui: &mut egui::Ui, node: &Node, depth: usize, key: &str) {
    let mark = if node.done() { "✔" } else { "•" };
    let color = if node.done() { super::good() } else { Color32::from_rgb(225, 235, 240) };
    let text = RichText::new(format!("{mark} {} {}/{}", node.name, node.have, node.need)).color(color);
    let how = match &node.how {
        _ if node.done() => String::new(),
        How::Craft(r) => format!("{} lote(s) · {}", node.batches, crate::fabrication::station_name(r.tier)),
        How::Smelt => "fornalha".into(),
        How::Gather(from) => from.clone(),
    };
    if node.parts.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(18.0);
            ui.label(text);
            ui.label(RichText::new(how).small().color(DIM));
        });
        return;
    }
    egui::CollapsingHeader::new(text).id_source(("rumo", key)).default_open(depth < 3).show(ui, |ui| {
        ui.label(RichText::new(how).small().color(DIM));
        for (i, part) in node.parts.iter().enumerate() {
            branch(ui, part, depth + 1, &format!("{key}.{i}"));
        }
    });
}
