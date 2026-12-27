//! Panel of the ship's biosphere, in the expedition page of the inventory.
use super::hud_ui::AMBER;
use crate::{
    game::{ship, Game, Mode},
    universe::exobio as life,
    vivarium::{self, Climate, Dome, Role, CAPSULES, COST, CURE, PER_SECTOR, SPARE},
};
use egui::{Button, Color32, RichText};

const GREEN: Color32 = Color32::from_rgb(130, 220, 150);
const RED: Color32 = Color32::from_rgb(230, 110, 95);

/// What a click asks for; applied once the panel is drawn.
enum Ask {
    Install,
    Climate(usize, Climate),
    Settle(usize, usize),
    Discard(usize),
    CureSample(usize),
    CureColony(usize, usize),
    Split(usize, usize),
}

fn likes(id: life::Id) -> String {
    let best = Climate::ALL.into_iter().filter(|c| c.comfort(id) >= 0.8).map(Climate::label);
    best.collect::<Vec<_>>().join(" ou ")
}

pub(super) fn show(ui: &mut egui::Ui, game: &mut Game) {
    let dome = &game.ship_systems.dome;
    if !dome.installed && dome.samples.is_empty() && game.mode != Mode::Mothership {
        return;
    }
    let mut ask = None;
    egui::CollapsingHeader::new("Biosfera da Lázaro-09").default_open(true).show(ui, |ui| ask = draw(ui, game));
    match ask {
        None => {}
        Some(Ask::Install) => {
            game.install_dome();
        }
        Some(Ask::Climate(i, climate)) => game.ship_systems.dome.sectors[i].climate = climate,
        Some(Ask::Settle(sample, sector)) => match game.ship_systems.dome.settle(sample, sector) {
            Ok(_) => game.sounds.push(crate::audio::Sfx::Confirm),
            Err(why) => game.chat.print(format!("Não foi possível soltar a amostra: {why}.")),
        },
        Some(Ask::Discard(i)) => {
            game.ship_systems.dome.samples.remove(i);
        }
        Some(Ask::CureSample(i)) => {
            game.cure(|d: &mut Dome| d.samples.get_mut(i).map(|s| &mut s.sick));
        }
        Some(Ask::CureColony(i, j)) => {
            game.cure(|d: &mut Dome| d.sectors[i].colonies.get_mut(j).map(|c| &mut c.sick));
        }
        Some(Ask::Split(i, j)) => {
            game.ship_systems.dome.split(i, j);
        }
    }
}

fn draw(ui: &mut egui::Ui, game: &Game) -> Option<Ask> {
    let dome = &game.ship_systems.dome;
    let aboard = game.mode == Mode::Mothership;
    let creative = game.inventory.creative;
    let mut ask = None;
    if !dome.installed {
        ui.label("Três setores de vidro onde as espécies colhidas vivem, se comem e se multiplicam, inclusive durante as viagens.");
        let cost: Vec<String> = COST.iter().map(|(id, n)| format!("{n} {}", crate::items::definition(*id).map_or_else(String::new, |d| d.name))).collect();
        ui.small(format!("Custa: {}.", cost.join(", ")));
        let able = aboard && (creative || ship::has_materials(&game.inventory, &COST));
        let why = if aboard { "Faltam materiais na mochila." } else { "A instalação é feita a bordo." };
        if ui.add_enabled(able, Button::new("Instalar biosfera")).on_disabled_hover_text(why).clicked() {
            ask = Some(Ask::Install);
        }
    }
    let resin = creative || ship::has_materials(&game.inventory, &[(crate::biomatter::RESIN, CURE)]);
    let cure = |ui: &mut egui::Ui| ui.add_enabled(resin, Button::new(format!("Tratar ({CURE} resinas)"))).on_disabled_hover_text("Falta resina bioativa na mochila.").clicked();
    ui.label(RichText::new(format!("Cápsulas de amostra: {} de {CAPSULES}", dome.samples.len())).strong());
    if dome.samples.is_empty() {
        ui.small("Mire uma criatura de até 3 m, a menos de 4 m, e use Interagir para colher uma amostra sem matá-la.");
    }
    for (i, s) in dome.samples.iter().enumerate() {
        let p = life::get(s.id);
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} · {}", p.name, vivarium::role(s.id).label()));
            ui.small(format!("prefere {}", likes(s.id)));
            match s.healthy() {
                None if !dome.installed => {}
                None if aboard => {
                    ui.colored_label(AMBER, format!("quarentena: {:.0} min", (s.wait * vivarium::CYCLE_S / 60.0).ceil()));
                }
                None => {
                    ui.colored_label(AMBER, "a quarentena corre a bordo");
                }
                Some(true) => {
                    ui.colored_label(GREEN, "saudável");
                }
                Some(false) => {
                    ui.colored_label(RED, "contaminada");
                    if cure(ui) {
                        ask = Some(Ask::CureSample(i));
                    }
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if dome.installed && aboard {
                for (j, sector) in dome.sectors.iter().enumerate() {
                    let room = sector.colonies.len() < PER_SECTOR || sector.colonies.iter().any(|c| c.id == s.id);
                    let hint = match s.healthy() {
                        None => "Ainda em quarentena: uma amostra doente contamina o setor inteiro.",
                        Some(false) => "Contaminada: vai adoecer o setor inteiro.",
                        Some(true) if sector.climate.comfort(s.id) < 0.4 => "Este clima não serve para ela.",
                        Some(true) => "Funda uma colônia, ou reforça a que já existe.",
                    };
                    if ui.add_enabled(room, Button::new(format!("Soltar no setor {}", j + 1))).on_hover_text(hint).clicked() {
                        ask = Some(Ask::Settle(i, j));
                    }
                }
            }
            if ui.small_button("Descartar").clicked() {
                ask = Some(Ask::Discard(i));
            }
        });
    }
    if !dome.installed {
        return ask;
    }
    if !game.ship_systems.powered() {
        ui.colored_label(RED, "Núcleo sem potência: os setores estão no escuro e esfriando.");
    }
    for (i, sector) in dome.sectors.iter().enumerate() {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Setor {}", i + 1)).strong());
            ui.add_enabled_ui(aboard, |ui| {
                egui::ComboBox::from_id_source(("dome_climate", i)).selected_text(sector.climate.label()).show_ui(ui, |ui| {
                    for c in Climate::ALL {
                        if ui.selectable_label(c == sector.climate, c.label()).clicked() && c != sector.climate {
                            ask = Some(Ask::Climate(i, c));
                        }
                    }
                });
            });
            if sector.balanced() {
                ui.colored_label(GREEN, "em equilíbrio: recicla água do núcleo e rende mais");
            } else if let Some(missing) = [(Role::Producer, "produtores"), (Role::Grazer, "quem come os produtores"), (Role::Hunter, "um caçador")].iter().find(|(r, _)| sector.sum(*r) <= 0.2).filter(|_| !sector.colonies.is_empty()) {
                ui.colored_label(AMBER, format!("falta: {}", missing.1));
            } else if !sector.colonies.is_empty() {
                ui.small("ainda se ajustando");
            }
        });
        if sector.colonies.is_empty() {
            ui.small("Vazio.");
        }
        for (j, c) in sector.colonies.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} · {} · {:.0}%", life::get(c.id).name, vivarium::role(c.id).label(), c.n * 100.0));
                if sector.climate.comfort(c.id) < 0.4 {
                    ui.colored_label(RED, "clima errado");
                }
                if c.sick {
                    ui.colored_label(RED, "doente");
                    if aboard && cure(ui) {
                        ask = Some(Ask::CureColony(i, j));
                    }
                }
                if aboard && c.n >= SPARE {
                    let room = dome.samples.len() < CAPSULES;
                    if ui.add_enabled(room, Button::new("Separar matriz").small()).on_hover_text("Tira 20% da colônia para uma cápsula: serve para outro setor ou para repovoar um lugar de onde a espécie sumiu.").clicked() {
                        ask = Some(Ask::Split(i, j));
                    }
                }
            });
        }
    }
    ui.small("Um ciclo da biosfera dura 30 min de jogo ou 1 ano de viagem a bordo. O que ela produz vai para o depósito da nave.");
    ask
}
