//! Time in the panels: the cruise of the ship (NAV, Galaxy) and, in the
//! dossier, where the player's time went and the archive of voices.
use crate::{
    game::Game,
    relativity::{self as rel, Tone, CRUISES, LOOPS, LOOP_ENERGY},
};
use egui::{Color32, Ui};

const AMBER: Color32 = Color32::from_rgb(255, 190, 80);
const CYAN: Color32 = Color32::from_rgb(120, 215, 235);
const FAINT: Color32 = Color32::from_rgb(170, 175, 185);

/// Speed of the next trip, and the trip back to the same star. Returns the
/// years outside of the trip the player asked for.
pub fn cruise(ui: &mut Ui, game: &mut Game, busy: bool) -> Option<f64> {
    game.collect_search();
    let mut away = None;
    ui.horizontal(|ui| {
        ui.label("Cruzeiro:");
        for (i, c) in CRUISES.iter().enumerate() {
            let cost = if c.energy > 0.0 { format!(" · {:.0}% de energia", c.energy) } else { String::new() };
            let chosen = usize::from(game.progress.memory.time.cruise) == i;
            let hint = format!("Para cada 10 anos lá fora, {:.1} a bordo.", c.aboard(10.0)).replacen('.', ",", 1);
            if ui.selectable_label(chosen, format!("{}{cost}", c.label())).on_hover_text(hint).clicked() {
                game.progress.memory.time.cruise = i as u8;
            }
        }
    });
    let c = game.progress.memory.time.cruise();
    ui.small(game.ship_systems.label());
    if game.ship_systems.energy < c.energy {
        ui.colored_label(AMBER, "Falta energia para esse cruzeiro. O núcleo recarrega enquanto a nave espera.");
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Ida e volta a esta estrela, em anos lá fora:");
        let may = game.may_loop();
        for years in LOOPS {
            let button = ui.add_enabled(!busy && may.is_ok(), egui::Button::new(format!("{years:.0}")));
            let hint = format!("{years:.0} anos passam aqui; a bordo, {:.0}. Gasta {:.0}% de energia. Não dá para voltar no tempo.", c.aboard(years), LOOP_ENERGY + c.energy);
            let button = button.on_hover_text(hint).on_disabled_hover_text(may.err().unwrap_or("Reacople o SSTO à nave-mãe."));
            if button.clicked() {
                away = Some(years);
            }
        }
    });
    if !game.radio.note.is_empty() {
        ui.colored_label(CYAN, &game.radio.note);
    }
    away
}

/// The two sections of the dossier.
pub fn dossier(ui: &mut Ui, game: &mut Game) {
    let now = game.world_year();
    let sector = game.navigation.sector();
    let here = [sector.x, sector.y, sector.z];
    let time = &game.progress.memory.time;
    let cruise = time.cruise();
    egui::CollapsingHeader::new(format!("Memória relativística · {} mundo(s), {} viagem(ns)", time.visits.len(), time.voyages.len())).id_source("relativity").default_open(false).show(ui, |ui| {
        let (ground, orbit) = time.visits.iter().fold((0.0, 0.0), |(g, o), v| (g + v.ground_s, o + v.orbit_s));
        ui.label(format!(
            "Lá fora: {:.0} anos · hibernando a bordo: {:.0} anos · em órbita: {} · em solo: {}",
            game.progress.years, game.progress.memory.ship_years, rel::lived(orbit), rel::lived(ground)
        ));
        egui::ScrollArea::vertical().id_source("relativity_scroll").max_height(230.0).show(ui, |ui| {
            if !time.visits.is_empty() {
                ui.colored_label(AMBER, "Mundos visitados");
            }
            for v in time.visits.iter().rev() {
                let far = rel::light_years(v.sector, here);
                let since = if v.planet == game.planet.seed {
                    "você está aqui".to_string()
                } else if now - v.last < 1.0 {
                    "visto há menos de um ano".into()
                } else {
                    format!("lá se passaram {:.0} anos desde a sua última visita", now - v.last)
                };
                ui.small(format!("{} · desde o ano {:.0} · em solo {}, em órbita {} · {since}", v.name, rel::calendar(v.first), rel::lived(v.ground_s), rel::lived(v.orbit_s)));
                if far > 0.0 {
                    ui.small(egui::RichText::new(format!("     a {far:.0} anos-luz: daqui só dá para ver esse mundo como era no ano {:.0}", rel::calendar(now - far))).color(FAINT));
                }
            }
            if !time.voyages.is_empty() {
                ui.colored_label(AMBER, "Viagens");
            }
            for t in time.voyages.iter().rev() {
                let route = if t.returns() { "ida e volta à mesma estrela".to_string() } else { format!("setor {:?} → {:?}", t.from, t.to) };
                let speed = format!("{:.2}", t.speed).replace('.', ",");
                ui.small(format!("Ano {:.0} · {route} · {speed} c · {:.0} anos lá fora, {:.0} a bordo", t.year, t.outside, t.aboard));
            }
        });
    });
    let mut land = None;
    egui::CollapsingHeader::new(format!("Arquivo de vozes · {} registro(s)", time.voices.len())).id_source("voices").default_open(false).show(ui, |ui| {
        egui::ScrollArea::vertical().id_source("voices_scroll").max_height(260.0).show(ui, |ui| {
            if time.voices.is_empty() {
                ui.small("Nada gravado. Estações ambientais, de restauração e instalações suas transmitem sozinhas, na velocidade da luz. Em NAV, Galáxia, OUVIR aponta a antena para outra estrela.");
            }
            for (i, v) in time.voices.iter().enumerate().rev() {
                let color = match v.tone { Tone::Station => CYAN, Tone::Ancient => AMBER, Tone::Star => FAINT };
                ui.colored_label(color, format!("{} · {}", v.tone.label(), v.place));
                ui.small(format!("Enviado no ano {:.0}, ouvido no ano {:.0}", rel::calendar(v.sent), rel::calendar(v.heard)));
                ui.label(&v.text);
                let mine = v.site != 0 && game.progress.memory.works.iter().any(|w| (w.planet, w.site) == (v.planet, v.site));
                let reading = if mine { "Hoje essa instalação obedece à gente.".into() } else { v.reading(now, here, cruise) };
                ui.small(egui::RichText::new(format!("Vesper: \"{reading}\"")).italics().color(CYAN));
                let near = v.at.is_some() && v.planet == game.planet.seed && game.altitude() > 120.0;
                if near && ui.button("Pousar perto deste sinal").clicked() {
                    land = Some(i);
                }
                ui.add_space(6.0);
            }
        });
    });
    if let Some(voice) = land.map(|i| time.voices[i].clone()) {
        game.land_at_voice(&voice);
        game.chat.print("Próximo pouso marcado ao lado do sinal.");
    }
}
