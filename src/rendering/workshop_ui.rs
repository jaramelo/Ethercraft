//! "Nave": the production line and the modules of the Lázaro-09 and the SSTO.
use super::hud_ui::AMBER;
use crate::{
    game::{workshop::Project, Game, Mode},
    production::{BATCH_S, MAX_ORDERS},
    ship_modules::{MODULES, SSTO_FIRST},
};
use egui::{Color32, RichText};

const DIM: Color32 = Color32::from_gray(150);

pub(super) fn show(ui: &mut egui::Ui, game: &mut Game) {
    let restored = game.restored();
    ui.add(egui::ProgressBar::new(restored as f32).desired_width(360.0).text(format!("Lázaro-09 e SSTO: {:.0}% recuperadas", restored * 100.0)));
    ui.small(format!("{} · depósito {} unidades", game.ship_systems.label(), game.depot.total()));
    ui.separator();
    line(ui, game);
    ui.separator();
    if game.mode == Mode::Mothership {
        ui.label(RichText::new("VIDA A BORDO").small().strong().color(AMBER));
        life_support(ui, game);
        ui.separator();
    }
    list(ui, game, "LÁZARO-09", 0..SSTO_FIRST);
    ui.separator();
    let craft = &game.ship_systems.craft;
    ui.small(format!("SSTO: casco {:.0}% · motores {:.0}% · propelente {:.0}%", craft.hull, craft.engine, craft.fuel));
    if (game.mode != Mode::Foot || game.beside_ssto()) && ui.button("Reparar e abastecer a SSTO").clicked() {
        game.service_ssto();
    }
    list(ui, game, "SSTO", SSTO_FIRST..MODULES.len() as u8);
}

fn line(ui: &mut egui::Ui, game: &mut Game) {
    ui.label(RichText::new("LINHA DE PRODUÇÃO").small().strong().color(AMBER));
    if game.ship_systems.line.orders.is_empty() {
        ui.small("Sem pedidos. Na aba Fabricação, \"Pedir à nave\" funciona também do planeta: o material sai do depósito e o resultado volta para ele.");
        return;
    }
    let mut cancel = None;
    for (i, order) in game.ship_systems.line.orders.iter().enumerate() {
        let name = crate::items::definition(order.result).map_or(String::new(), |d| d.name);
        ui.horizontal(|ui| {
            ui.label(format!("{}× {name}", u32::from(order.amount) * order.left));
            ui.add(egui::ProgressBar::new((order.done_s / BATCH_S).clamp(0.0, 1.0) as f32).desired_width(110.0));
            ui.small(order.state.label());
            if ui.small_button("Cancelar").on_hover_text("O material do lote em andamento volta ao depósito.").clicked() {
                cancel = Some(i);
            }
        });
    }
    ui.small(format!("{}/{MAX_ORDERS} pedidos", game.ship_systems.line.orders.len()));
    if let Some(i) = cancel {
        game.cancel_order(i);
    }
}

fn list(ui: &mut egui::Ui, game: &mut Game, title: &str, range: std::ops::Range<u8>) {
    ui.label(RichText::new(title).small().strong().color(AMBER));
    for i in range {
        let module = &MODULES[usize::from(i)];
        if game.ship_module(i) {
            ui.colored_label(super::good(), format!("✔ {}", module.name)).on_hover_text(module.effect);
            continue;
        }
        let refusal = game.module_refusal(i);
        ui.horizontal(|ui| {
            let button = ui.add_enabled(refusal.is_none(), egui::Button::new(format!("Instalar {}", module.name)));
            if button.on_disabled_hover_text(refusal.clone().unwrap_or_default()).clicked() {
                game.install_module(i);
            }
            let project = Project::Module(i);
            if !game.inventory.creative && ui.selectable_label(game.progress.project == Some(project), "Fixar").on_hover_text("Mostra na tela o próximo passo até este módulo.").clicked() {
                game.pin((game.progress.project != Some(project)).then_some(project));
            }
            if let Some(why) = &refusal {
                ui.label(RichText::new(why).small().color(DIM));
            }
        });
        let cost: Vec<String> = module
            .cost
            .iter()
            .map(|(id, n)| format!("{} {}/{n}", crate::items::definition(*id).map_or(String::new(), |d| d.name), game.stored(*id).min(u32::from(*n))))
            .collect();
        ui.small(format!("{} Peças: {}.", module.effect, cost.join(" · ")));
    }
}

fn life_support(ui: &mut egui::Ui, game: &mut Game) {
    use crate::game::ship::{has_materials, take_materials, ShipSystems};
    ui.horizontal_wrapped(|ui| {
        if game.ship_systems.greenhouse {
            ui.small("Estufa hidropônica: instalada (1 ração/150 s, consome água).");
        } else if ui
            .add_enabled(has_materials(&game.inventory, &ShipSystems::GREENHOUSE_COST), egui::Button::new("Instalar estufa hidropônica"))
            .on_hover_text("Produz rações a bordo enquanto houver energia e água.")
            .clicked()
            && take_materials(&mut game.inventory, &ShipSystems::GREENHOUSE_COST)
        {
            game.ship_systems.greenhouse = true;
            game.sounds.push(crate::audio::Sfx::Confirm);
        }
        if game.ship_systems.infirmary {
            ui.small("Enfermaria: instalada (regenera vida a bordo).");
        } else if ui
            .add_enabled(has_materials(&game.inventory, &ShipSystems::INFIRMARY_COST), egui::Button::new("Instalar enfermaria"))
            .on_hover_text("Regenera vida lentamente enquanto você está a bordo.")
            .clicked()
            && take_materials(&mut game.inventory, &ShipSystems::INFIRMARY_COST)
        {
            game.ship_systems.infirmary = true;
            game.sounds.push(crate::audio::Sfx::Confirm);
        }
    });
}

/// Planetary sensor: what the rocks of a world give, and what of it the
/// pinned project is missing.
pub(super) fn elements(game: &Game, planet: u64) -> String {
    let all = crate::fabrication::common_elements(planet);
    let name = |id: u16| crate::fabrication::element_name(id).unwrap_or_default();
    let top: Vec<String> = all.iter().take(8).map(|(id, _)| name(*id)).collect();
    let mut wanted = Vec::new();
    fn missing(node: &crate::recipe_chain::Node, out: &mut Vec<u16>) {
        if !node.done() && crate::fabrication::element_of(node.id).is_some() && !out.contains(&node.id) {
            out.push(node.id);
        }
        node.parts.iter().for_each(|p| missing(p, out));
    }
    game.route.tree.iter().for_each(|n| missing(n, &mut wanted));
    let mut text = format!("Sensor: rochas com {}.", top.join(", "));
    if !wanted.is_empty() {
        let list: Vec<String> = wanted.iter().map(|id| format!("{} {:.1}%", name(*id), all.iter().find(|e| e.0 == *id).map_or(0.0, |e| e.1) * 100.0)).collect();
        text += &format!(" Para o seu projeto: {}.", list.join(", "));
    }
    text
}
