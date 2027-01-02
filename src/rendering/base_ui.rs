//! "Base": the stock, the machines and the terminals of the colony around
//! the astronaut; also the worn pieces (Traje) and the ship parts (Nave).
use super::hud_ui::AMBER;
use crate::{
    compendium::{self as comp, SLOTS},
    game::{base, gear, Game},
};
use egui::{Color32, RichText};

const DIM: Color32 = Color32::from_gray(150);

fn head(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).small().strong().color(AMBER));
}

/// Shift moves a whole stack.
fn many(ui: &egui::Ui) -> u32 {
    if ui.input(|i| i.modifiers.shift) { 999 } else { 1 }
}

pub(super) fn show(ui: &mut egui::Ui, game: &mut Game) {
    let Some(i) = game.base_here() else {
        ui.label("Nenhuma base por perto.");
        ui.small("Coloque um aparelho do Compêndio no chão (gerador, máquina, terminal, caixa). Os que ficam a até 48 m dividem energia e estoque.");
        ui.small("Um Terminal de estoque deixa mexer na base de qualquer lugar do planeta.");
        return;
    };
    let base = game.progress.gear.bases[i].clone();
    let power = game.base_power(i);
    let reach = game.base_reach(i);
    let total: u32 = base.stock.values().sum();
    let color = if power.used > 0.0 && power.met < 0.99 { super::bad() } else { super::good() };
    ui.colored_label(color, format!("Energia: gera {:.1} kW, usa {:.1} kW · atende {:.0}% · bateria {:.0}/{:.0} kJ", power.made, power.used, power.met * 100.0, base.charge, power.bank));
    ui.add(egui::ProgressBar::new(total as f32 / base.room().max(1) as f32).desired_width(360.0).text(format!("Estoque {total}/{}", base.room())));
    egui::ScrollArea::vertical().id_source("base_scroll").max_height(470.0).show(ui, |ui| {
        stock(ui, game, i, &base, reach);
        ui.separator();
        devices(ui, game, i, &base, &power);
        terminals(ui, game, i, &base);
        ui.separator();
        head(ui, "DIÁRIO");
        if base.log.is_empty() {
            ui.small("O que acontecer na sua ausência aparece aqui.");
        }
        base.log.iter().rev().for_each(|l| drop(ui.small(l)));
    });
}

fn stock(ui: &mut egui::Ui, game: &mut Game, i: usize, base: &base::Base, reach: bool) {
    head(ui, "ESTOQUE");
    ui.horizontal(|ui| {
        if ui.add_enabled(reach, egui::Button::new("Guardar o que as máquinas usam")).on_hover_text("Da mochila, sem mexer na barra rápida.").clicked() {
            game.base_store_useful(i);
        }
        let held = game.inventory.slots[game.inventory.selected];
        if held.count > 0 && ui.add_enabled(reach, egui::Button::new(format!("Guardar {}", comp::item_name(held.id)))).clicked() {
            game.base_store(i, game.inventory.selected);
        }
    });
    egui::CollapsingHeader::new("Guardar da mochila").id_source("base_pack").show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for slot in 9..crate::inventory::PACK_SLOTS {
                let s = game.inventory.slots[slot];
                if s.count > 0 && ui.add_enabled(reach, egui::Button::new(format!("{}× {}", s.count, comp::item_name(s.id))).small()).clicked() {
                    game.base_store(i, slot);
                }
            }
        });
    });
    if base.stock.is_empty() {
        ui.small("Vazio.");
    }
    ui.horizontal_wrapped(|ui| {
        for (id, n) in &base.stock {
            let tip = crate::items::tooltip(crate::inventory::Stack { id: *id, count: 1, wear: 0 });
            if ui.add_enabled(reach, egui::Button::new(format!("{n}× {}", comp::item_name(*id))).small()).on_hover_text(format!("{tip}\nClique pega 1; Shift pega tudo que couber.")).clicked() {
                let n = many(ui);
                game.base_take(i, *id, n);
            }
        }
    });
}

fn devices(ui: &mut egui::Ui, game: &mut Game, i: usize, base: &base::Base, power: &base::Power) {
    head(ui, &format!("APARELHOS ({})", base.devices.len()));
    for (k, d) in base.devices.iter().enumerate() {
        ui.horizontal(|ui| {
            let mut on = !d.off;
            if ui.checkbox(&mut on, "").on_hover_text("Ligado").changed() {
                game.progress.gear.bases[i].devices[k].off = !on;
            }
            let mut first = d.first;
            if ui.toggle_value(&mut first, "⚡").on_hover_text("Recebe energia antes dos outros").changed() {
                game.progress.gear.bases[i].devices[k].first = first;
            }
            let tip = comp::describe(d.id).unwrap_or_default();
            ui.label(comp::item_name(d.id)).on_hover_text(tip);
            let recipes = base::recipes_of(d.id);
            if recipes.len() > 1 {
                let name = |p: u8| if p == 0 { "automático".to_owned() } else { recipes.get(usize::from(p) - 1).map_or(String::new(), |r| comp::pack_text(r.1)) };
                let mut pick = d.pick;
                egui::ComboBox::from_id_source(("device", k)).selected_text(name(pick)).show_ui(ui, |ui| {
                    for p in 0..=recipes.len() as u8 {
                        ui.selectable_value(&mut pick, p, name(p));
                    }
                });
                if pick != d.pick {
                    let d = &mut game.progress.gear.bases[i].devices[k];
                    (d.pick, d.clock) = (pick, 0.0);
                }
            }
            ui.label(RichText::new(base.status(d, power)).small().color(DIM));
        });
    }
}

fn terminals(ui: &mut egui::Ui, game: &mut Game, i: usize, base: &base::Base) {
    if let Some(c) = base.contract.as_ref().filter(|_| base.terminal("mission")) {
        ui.separator();
        head(ui, "PEDIDO");
        ui.label(format!("{}: {}/{} · paga {} de experiência e {}", comp::item_name(c.item), c.given, c.need, c.xp, comp::item_name(c.reward)))
            .on_hover_text(crate::items::tooltip(crate::inventory::Stack { id: c.item, count: 1, wear: 0 }));
        ui.horizontal(|ui| {
            let have = base.stock.get(&c.item).copied().unwrap_or(0);
            if ui.add_enabled(have > 0, egui::Button::new(format!("Entregar {}", have.min(c.need - c.given)))).on_hover_text("Entrega parcial conta.").clicked() {
                game.base_deliver(i);
            }
            if ui.button("Trocar de pedido").on_hover_text("O que já foi entregue neste não volta.").clicked() {
                game.base_skip_contract(i);
            }
        });
    }
    if base.terminal("study") {
        ui.separator();
        head(ui, "PESQUISA");
        let new = base.stock.keys().filter(|id| comp::found_in(**id).is_some() && !game.progress.gear.studied.contains(id)).count();
        ui.small(format!("{} tipos de amostra já estudados.", game.progress.gear.studied.len()));
        if ui.add_enabled(new > 0, egui::Button::new(format!("Estudar {new} amostras novas"))).on_hover_text("Gasta uma de cada tipo; 30 de experiência por tipo.").clicked() {
            game.base_study(i);
        }
    }
    if base.terminal("trade") {
        ui.separator();
        head(ui, "TROCAS DE HOJE");
        for (k, (give, n, get)) in base.offers(game.trade_day()).into_iter().enumerate() {
            let have = base.stock.get(&give).copied().unwrap_or(0);
            if ui.add_enabled(have >= n, egui::Button::new(format!("{n} {} → 1 {}", comp::item_name(give), comp::item_name(get)))).on_hover_text(format!("No estoque: {have}")).clicked() {
                game.base_trade(i, k);
            }
        }
    }
}

/// Worn pieces of the Compendium, under the suit's own slots.
pub(super) fn worn(ui: &mut egui::Ui, game: &mut Game) {
    head(ui, "VESTIDO");
    ui.small("Vista com o botão direito, com a peça na mão, ou pelos botões abaixo. Clique no que está vestido para tirar.");
    for at in 0..gear::WORN {
        let id = game.progress.gear.worn[at];
        let place = SLOTS[at.min(gear::MODULES_AT)].1;
        if id == 0 {
            if at <= gear::MODULES_AT || game.progress.gear.worn[at - 1] != 0 {
                ui.label(RichText::new(format!("{place}: vazio")).small().color(DIM));
            }
        } else if ui.button(format!("{place}: {}", comp::item_name(id))).on_hover_text(comp::describe(id).unwrap_or_default()).clicked() {
            game.take_off(at);
        }
    }
    let can: Vec<(usize, u16)> = game.inventory.slots.iter().enumerate().filter(|(_, s)| s.count > 0 && gear::is_worn(s.id)).map(|(i, s)| (i, s.id)).collect();
    ui.horizontal_wrapped(|ui| {
        for (slot, id) in can {
            if ui.small_button(format!("Vestir {}", comp::item_name(id))).on_hover_text(comp::describe(id).unwrap_or_default()).clicked() {
                game.put_on(slot);
            }
        }
    });
    let gear = &game.progress.gear;
    for (id, left) in &gear.buffs {
        ui.small(format!("{}: mais {left:.0} s", comp::item_name(*id)));
    }
    for b in &gear.bots {
        ui.small(format!("{}: em missão, mais {:.0} s", comp::item_name(b.item), b.left));
    }
    if !gear.report.is_empty() {
        egui::CollapsingHeader::new("Relatório da última queda").show(ui, |ui| gear.report.iter().for_each(|l| drop(ui.small(l))));
    }
    let all = game.kit.stats.text();
    if !all.is_empty() {
        ui.small(format!("Somado: {all}."));
    }
}

/// Parts fitted on both ships and those at hand.
pub(super) fn parts(ui: &mut egui::Ui, game: &mut Game) {
    for (ssto, title, max) in [(true, "PEÇAS DA SSTO", gear::SSTO_MASS), (false, "PEÇAS DA LÁZARO-09", gear::LAZARO_MASS)] {
        head(ui, &format!("{title} · {:.0}/{max:.0} t", game.fitted_mass(ssto)));
        let fitted: Vec<(usize, u16)> = game.progress.gear.ship.iter().copied().enumerate().filter(|(_, id)| gear::part(*id).is_some_and(|p| p.0 == ssto)).collect();
        for (i, id) in fitted {
            if ui.button(format!("✔ {}", comp::item_name(id))).on_hover_text(format!("{}\nClique para desmontar: volta ao depósito.", comp::describe(id).unwrap_or_default())).clicked() {
                game.strip_part(i);
                return;
            }
        }
        let mut have: Vec<u16> = game.depot.items.keys().copied().chain(game.inventory.slots.iter().filter(|s| s.count > 0).map(|s| s.id)).filter(|id| gear::part(*id).is_some_and(|p| p.0 == ssto)).collect();
        have.sort_unstable();
        have.dedup();
        if have.is_empty() {
            ui.small("Nenhuma peça pronta. Fabrique as de Propulsão e de Peças de nave; elas saem do depósito ou da mochila.");
        }
        for id in have {
            let refusal = game.part_refusal(id);
            ui.horizontal(|ui| {
                if ui.add_enabled(refusal.is_none(), egui::Button::new(format!("Instalar {}", comp::item_name(id)))).on_hover_text(comp::describe(id).unwrap_or_default()).clicked() {
                    game.fit_part(id);
                }
                if let Some(why) = refusal {
                    ui.label(RichText::new(why).small().color(DIM));
                }
            });
        }
    }
}
