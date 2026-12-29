//! Panel of the ship's biosphere, in the expedition page of the inventory.
use super::hud_ui::AMBER;
use crate::{
    game::{ship, Game, Mode},
    genetics::{self, Record},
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
    Rebuild(usize),
    Free(usize),
}

fn likes(id: life::Id) -> String {
    let best = Climate::ALL.into_iter().filter(|c| c.comfort(id) >= 0.8).map(Climate::label);
    best.collect::<Vec<_>>().join(" ou ")
}

pub(super) fn show(ui: &mut egui::Ui, game: &mut Game) {
    let dome = &game.ship_systems.dome;
    if !dome.installed && dome.samples.is_empty() && game.progress.memory.genetics.genomes.is_empty() && game.mode != Mode::Mothership {
        return;
    }
    let record = game.genetic_record();
    let mut ask = None;
    egui::CollapsingHeader::new("Laboratório genético").default_open(true).show(ui, |ui| ask = laboratory(ui, game, &record));
    egui::CollapsingHeader::new("Biosfera da Lázaro-09").default_open(true).show(ui, |ui| ask = draw(ui, game).or(ask.take()));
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
        Some(Ask::Rebuild(i)) => {
            game.rebuild_species(i);
        }
        Some(Ask::Free(i)) => {
            game.found_refuge(i);
        }
        Some(Ask::Split(i, j)) => {
            game.ship_systems.dome.split(i, j);
        }
    }
}

/// Lost genomes read so far, and what it takes to bring each one back.
fn laboratory(ui: &mut egui::Ui, game: &Game, record: &Record) -> Option<Ask> {
    let genomes = &game.progress.memory.genetics.genomes;
    let mut ask = None;
    if genomes.is_empty() {
        ui.small("Limpe a terra solta das ruínas com o pincel: alguns achados guardam DNA de espécies que sumiram. Alguns núcleos têm um cofre genético.");
        return None;
    }
    for (i, g) in genomes.iter().enumerate() {
        let named = g.known() >= genetics::NAMED;
        let name = if named { life::get(g.id).name } else { "Espécie desconhecida" };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(name).strong());
            ui.add(egui::ProgressBar::new(g.known() as f32 / genetics::LOCI as f32).desired_width(110.0).text(format!("{} de {}", g.known(), genetics::LOCI)));
        });
        let clues: Vec<String> = (0..genetics::LOCI).filter(|l| g.knows(*l)).filter_map(|l| genetics::clue(g.id, l)).collect();
        if !clues.is_empty() {
            ui.small(clues.join(" · "));
        }
        if g.planet == record.planet {
            if let Some(l) = record.lost.iter().find(|l| l.id == g.id).filter(|_| named) {
                ui.small(format!("Extinta neste mundo: {}.", l.cause.label()));
            }
            if let Some((kin, share)) = record.relative(g.id, g.read) {
                ui.small(format!("Parente mais próximo vivo aqui: {} ({:.0}% do que foi lido).", life::get(kin).name, share * 100.0));
            }
        } else {
            ui.small("Extinta em outro mundo que você visitou.");
        }
        if !named {
            continue;
        }
        let kin = game.donor(g);
        let faith = g.fidelity(kin);
        if let Some(k) = kin.filter(|_| g.known() < genetics::LOCI) {
            ui.small(format!("Com {} de bordo preenchendo as falhas: {:.0}% fiel.", life::get(k).name, faith * 100.0));
        }
        let resin = game.inventory.creative || ship::has_materials(&game.inventory, &[(crate::biomatter::RESIN, genetics::MEDIUM)]);
        let why = if g.known() < genetics::NEEDED {
            Some(format!("Faltam fragmentos: são precisos {} caracteres da própria espécie.", genetics::NEEDED))
        } else if faith < genetics::FAITHFUL {
            Some(format!("Genoma {:.0}% fiel; precisa de {:.0}%. Colha mais fragmentos, ou traga a bordo uma espécie aparentada.", faith * 100.0, genetics::FAITHFUL * 100.0))
        } else if !game.ship_systems.dome.installed {
            Some("Precisa da biosfera instalada.".into())
        } else if game.mode != Mode::Mothership {
            Some("O laboratório fica a bordo.".into())
        } else if !game.ship_systems.powered() {
            Some("O núcleo da nave está sem potência.".into())
        } else if game.ship_systems.dome.samples.len() >= CAPSULES {
            Some("Todas as cápsulas estão ocupadas.".into())
        } else {
            (!resin).then(|| "Falta resina bioativa na mochila.".into())
        };
        let risk = 200.0 * (1.0 - faith);
        let button = ui.add_enabled(why.is_none(), Button::new(format!("Reconstruir ({} resinas)", genetics::MEDIUM)));
        let button = button.on_hover_text(format!("Risco de os fundadores nascerem doentes: {risk:.0}%."));
        if button.on_disabled_hover_text(why.unwrap_or_default()).clicked() {
            ask = Some(Ask::Rebuild(i));
        }
    }
    ask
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
            if game.mode == Mode::Foot && s.healthy() == Some(true) {
                let fit = game.refuge_fit(s.id);
                let button = ui.add_enabled(fit.is_ok(), Button::new("Fundar refúgio aqui"));
                let button = button.on_hover_text("Solta os fundadores neste lugar. A população cresce e se espalha com as décadas.");
                if button.on_disabled_hover_text(format!("Não dá: {}.", fit.err().unwrap_or_default())).clicked() {
                    ask = Some(Ask::Free(i));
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
