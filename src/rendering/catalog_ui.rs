//! Page of the living things already read by the scanner: what each one is,
//! where to find it again, what it is good for, and two of them side by side.
use crate::{game::Game, universe::exobio as life};
use egui::{RichText, Ui};

/// What the page remembers between frames.
#[derive(Clone, Default)]
struct Shelf {
    search: String,
    /// Up to two, to compare.
    beside: Vec<life::Id>,
}

/// Lines of a card. The same for every creature, so that two can be compared.
pub(super) fn card(id: life::Id) -> [(&'static str, String); 6] {
    let p = life::get(id);
    let goods: Vec<String> = p
        .yields
        .iter()
        .filter_map(|z| crate::fabrication::element_item(*z))
        .filter_map(crate::items::definition)
        .map(|d| d.name)
        .collect();
    [
        ("Reino", life::kingdom(id).to_owned()),
        ("Tamanho", format!("{:.1} m", p.size).replace('.', ",")),
        ("Vive em", p.home.label().to_owned()),
        ("Risco", p.risk().to_owned()),
        ("Rende", if goods.is_empty() { "nada que sirva".to_owned() } else { goods.join(", ") }),
        ("Dica", p.advice().to_owned()),
    ]
}

/// Whether every word of `search` is somewhere on the card: a name, a
/// material, a place.
fn matches(id: life::Id, search: &str) -> bool {
    let p = life::get(id);
    let text = card(id).iter().fold(format!("{} {}", p.name, p.latin), |all, (_, v)| all + " " + v);
    let text = crate::items::fold(&text);
    crate::items::fold(search).split_whitespace().all(|word| text.contains(word))
}

pub(super) fn show(ui: &mut Ui, game: &mut Game) {
    let known = life::known(game.planet.seed);
    let seen = &game.progress.phyla;
    let mut track = false;
    egui::CollapsingHeader::new(format!("Filos catalogados · {}/{known}", seen.len())).id_source("phyla").default_open(!seen.is_empty()).show(ui, |ui| {
        ui.small("Mire num ser até o scanner fechar a leitura. A ficha diz onde achar outro e o que ele rende.");
        track = ui.button("Rastrear gigante próximo").clicked();
        if seen.is_empty() {
            return;
        }
        let memory = egui::Id::new("catalog_shelf");
        let mut shelf: Shelf = ui.data(|d| d.get_temp(memory)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label("Buscar");
            ui.add(egui::TextEdit::singleline(&mut shelf.search).desired_width(190.0).hint_text("nome, lugar ou material"));
            if !shelf.beside.is_empty() && ui.small_button("× limpar comparação").clicked() {
                shelf.beside.clear();
            }
        });
        if let [a, b] = shelf.beside[..] {
            egui::Grid::new("catalog_beside").num_columns(3).striped(true).show(ui, |ui| {
                ui.label("");
                for id in [a, b] {
                    ui.label(RichText::new(life::get(id).name).strong().color(super::AMBER));
                }
                ui.end_row();
                ui.label("");
                for id in [a, b] {
                    super::portrait::show(ui, id);
                }
                ui.end_row();
                for ((name, left), (_, right)) in card(a).into_iter().zip(card(b)) {
                    ui.label(RichText::new(name).small().color(super::FAINT));
                    for value in [left, right] {
                        ui.add(egui::Label::new(RichText::new(value).small()).wrap());
                    }
                    ui.end_row();
                }
            });
            ui.separator();
        } else if shelf.beside.len() == 1 {
            ui.small(format!("Comparando {}: escolha mais um.", life::get(shelf.beside[0]).name));
        }
        egui::ScrollArea::vertical().id_source("phyla_scroll").max_height(260.0).min_scrolled_height(260.0).show(ui, |ui| {
            let mut shown = 0;
            for (book, (_, title)) in life::BOOKS.iter().enumerate() {
                let mut ids: Vec<_> = seen.iter().copied().filter(|id| life::book(*id) == book && matches(*id, &shelf.search)).collect();
                if ids.is_empty() {
                    continue;
                }
                ids.sort_unstable();
                shown += ids.len();
                let of = (0..known as life::Id).filter(|id| life::book(*id) == book).count();
                ui.colored_label(super::AMBER, format!("{title} · {}/{of}", ids.len()));
                for id in ids {
                    let p = life::get(id);
                    let mark = if p.hostile() { RichText::new(format!("▲ {} · hostil", p.name)).color(super::bad()) } else { RichText::new(p.name) };
                    egui::CollapsingHeader::new(mark).id_source(("phylum", id)).show(ui, |ui| {
                        ui.label(RichText::new(p.latin).small().italics().color(super::FAINT));
                        ui.horizontal_top(|ui| {
                            super::portrait::show(ui, id);
                            ui.vertical(|ui| {
                                for (name, value) in card(id) {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(RichText::new(name).small().color(super::FAINT));
                                        ui.small(value);
                                    });
                                }
                            });
                        });
                        let on = shelf.beside.contains(&id);
                        if ui.small_button(if on { "Tirar da comparação" } else { "Comparar" }).clicked() {
                            if on {
                                shelf.beside.retain(|k| *k != id);
                            } else {
                                shelf.beside.truncate(1);
                                shelf.beside.push(id);
                            }
                        }
                    });
                }
            }
            if shown == 0 {
                ui.small("Nenhum ser catalogado combina com a busca.");
            }
        });
        ui.data_mut(|d| d.insert_temp(memory, shelf));
    });
    if track {
        let answer = game.phylum_command("gigante");
        game.chat.print(answer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_card_is_whole_and_found_by_what_it_says() {
        for id in 0..life::COUNT as life::Id {
            let card = card(id);
            assert!(card.iter().all(|(_, v)| !v.trim().is_empty()), "{id}: {card:?}");
            assert!(matches(id, life::get(id).name) && matches(id, "") && matches(id, &card[2].1));
            assert!(!matches(id, "zzz"));
        }
    }
}
