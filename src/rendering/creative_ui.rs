//! Creative catalog: one icon tab per kind of item and named shelves inside,
//! so every item has one fixed place that the search and the hotbar can name.
use crate::{game::Game, items::ItemDef};
use egui::{pos2, vec2, Color32, Rect, Sense, Stroke, Ui};
use std::collections::HashMap;

type Icons = HashMap<u16, egui::TextureHandle>;

struct Tab {
    name: &'static str,
    icon: u16,
    shelves: &'static [&'static str],
}

const fn tab(name: &'static str, icon: u16, shelves: &'static [&'static str]) -> Tab {
    Tab { name, icon, shelves }
}

const BUILD: usize = 0;
const COLOR: usize = 1;
const DECOR: usize = 2;
const NATURE: usize = 3;
const WORLDS: usize = 4;
const MACHINES: usize = 5;
const TOOLS: usize = 6;
const COMBAT: usize = 7;
const FOOD: usize = 8;
const FARM: usize = 9;
const MATERIALS: usize = 10;
const EXPLORE: usize = 11;

const WILD: usize = 12;

const TABS: [Tab; 14] = [
    tab("Construção", 1001, &["Pedra", "Madeira", "Metal", "Vidro"]),
    tab("Blocos coloridos", 1048, &["Concreto", "Cerâmica", "Tecido", "Vidro colorido"]),
    tab("Decoração e luz", 802, &["Luzes", "Móveis", "Quadros", "Estandartes"]),
    tab("Natureza", 1, &["Rochas", "Minérios", "Cristais e gemas", "Solos e substratos", "Plantas", "Fontes termais", "Biomassa"]),
    tab(
        "Solos de outros mundos",
        161,
        &[
            "biosferas exóticas",
            "mundos hiper-áridos",
            "mundos metálicos",
            "mundos de lava",
            "mundos de gelo criogênico",
            "mundos oceânicos e subglaciais",
            "mundos de hidrocarbonetos",
            "mundos de radiação extrema",
            "mundos com acoplamento de maré",
            "atmosferas densas/supercríticas",
        ],
    ),
    tab("Máquinas", 13, &["Estações de trabalho", "Armazenamento e transporte", "Sinais e fios"]),
    tab("Ferramentas", 510, &["Picaretas", "Pás", "Machados", "Especiais", "Sobrevivência", "Drone e Vesper"]),
    tab("Combate e traje", 513, &["Espadas", "Lanças", "Escudo e energia", "Trajes completos", "Peças do traje", "Módulos do traje"]),
    tab("Comida e bebida", 596, &["Colheitas", "Naturais e crus", "Pratos", "Bebidas", "Receitas dos povos", "Poções e estimulantes"]),
    tab("Cultivo", 580, &["Mudas e canteiros", "Trigo", "Sorgo", "Amora", "Mirtilo", "Maçã", "Ameixa"]),
    tab("Materiais", 540, &["Coleta de campo", "Recursos brutos", "Lingotes", "Biomateriais", "Ligas e compostos", "Componentes impressos", "Elementos químicos"]),
    tab("Exploração", 900, &["Livros", "Relíquias", "Achados", "Artefatos dos povos", "Instrumentos", "Brinquedos", "Objetivo"]),
    tab("Explosivos e colossos", 3000, &["Explosivos", "Mísseis", "Robôs de guerra", "Colossos", "Sangue de colosso", "Céu e vulcões", "Fogo", "Gases"]),
    tab(
        "Compêndio",
        2701,
        &[
            "Minerais",
            "Ligas e materiais",
            "Peças mecânicas",
            "Eletrônica",
            "Ferramentas de campo",
            "Exploração",
            "Roupas e trajes",
            "Módulos de traje",
            "Consumíveis",
            "Medicina",
            "Armas de campo",
            "Defesa da base",
            "Biologia",
            "Cultivo",
            "Máquinas",
            "Energia",
            "Propulsão",
            "Peças de nave",
            "Veículos e robôs",
            "Colônia",
        ],
    ),
];
/// Views after the item tabs.
const BACKPACK: usize = TABS.len();
const BUILDER: usize = TABS.len() + 1;

/// The one place of an item: tab index and shelf name.
fn place(item: &ItemDef) -> (usize, &'static str) {
    use crate::tools::ToolKind as K;
    let (id, name) = (item.id, item.name.as_str());
    let starts = |words: &[&str]| words.iter().any(|w| name.starts_with(w));
    if crate::arsenal::in_range(id) {
        return (WILD, item.category);
    }
    if crate::compendium::in_range(id) {
        return (TABS.len() - 1, item.category);
    }
    match item.category {
        "Construção · Pedra" => (BUILD, "Pedra"),
        "Construção · Madeira" => (BUILD, "Madeira"),
        "Construção · Metal" => (BUILD, "Metal"),
        "Construção · Concreto" => (COLOR, "Concreto"),
        "Construção · Cerâmica" => (COLOR, "Cerâmica"),
        "Construção · Tecido" => (COLOR, "Tecido"),
        "Construção · Vidro" => (COLOR, "Vidro colorido"),
        "Construção · Arte" => (DECOR, if starts(&["Quadro"]) { "Quadros" } else { "Estandartes" }),
        "Construção" => match id {
            137 => (BUILD, "Pedra"),
            135 | 136 | 138 => (BUILD, "Madeira"),
            134 | 805 => (BUILD, "Vidro"),
            801 => (DECOR, "Móveis"),
            _ => (BUILD, "Metal"),
        },
        "Luz" => (DECOR, "Luzes"),
        "Arqueologia" if id == crate::rendering::building_blocks::DISPLAY_CASE => (DECOR, "Móveis"),
        "Arqueologia" | "Substratos" => (NATURE, "Solos e substratos"),
        "Rochas" if crate::rendering::rock_blocks::EXCLUSIVE.contains(&id) => (NATURE, "Cristais e gemas"),
        "Rochas" => (NATURE, "Rochas"),
        "Minérios" => (NATURE, "Minérios"),
        "Vegetação" if id != crate::tools::SAPLING => (NATURE, "Plantas"),
        "Fontes termais" => (
            NATURE,
            match id {
                841 | 842 | 847 => "Rochas",
                828 | 830..=840 | 843..=846 => "Cristais e gemas",
                _ => "Fontes termais",
            },
        ),
        "Biomassa" => (NATURE, "Biomassa"),
        "Estações" => match id {
            14 => (MACHINES, "Armazenamento e transporte"),
            crate::voxel::block::BOOKSHELF => (DECOR, "Móveis"),
            _ => (MACHINES, "Estações de trabalho"),
        },
        "Automação" => (MACHINES, if id == 29 { "Armazenamento e transporte" } else { "Sinais e fios" }),
        "Ferramentas" => (
            TOOLS,
            match crate::tools::tool(id).map(|t| t.kind) {
                Some(K::Pick) => "Picaretas",
                Some(K::Shovel) => "Pás",
                Some(K::Axe) => "Machados",
                _ => "Especiais",
            },
        ),
        "Sobrevivência" => (TOOLS, "Sobrevivência"),
        "Companheira" => (TOOLS, "Drone e Vesper"),
        "Armas" => (
            COMBAT,
            match crate::tools::tool(id).map(|t| t.kind) {
                _ if crate::tools::is_spear(id) => "Lanças",
                Some(K::Sword) => "Espadas",
                _ => "Escudo e energia",
            },
        ),
        "Traje" => (COMBAT, if id >= crate::equipment::MARK_BASE { "Trajes completos" } else { "Peças do traje" }),
        "Módulos" => (COMBAT, "Módulos do traje"),
        "Comida" => (
            FOOD,
            match id {
                590..=595 | 750..=785 => "Colheitas",
                _ if crate::orchard::fruit_of(id).is_some() => "Colheitas",
                550 | 551 | 556 | 557 | 569 | 931 | crate::orchard::SYRUP | crate::comfort::FISH => "Naturais e crus",
                952..=956 => "Receitas dos povos",
                _ if starts(&["Suco", "Chá", "Café", "Hidromel"]) => "Bebidas",
                _ => "Pratos",
            },
        ),
        "Poções" | "Substâncias" => (FOOD, "Poções e estimulantes"),
        "Cultivo" => {
            let lineage = crate::universe::food_plants::seed_slot(id).map_or(0, |s| usize::from(s) % 6);
            (FARM, TABS[FARM].shelves[1 + lineage])
        }
        "Ciência" => (MACHINES, "Estações de trabalho"),
        "Agricultura" | "Vegetação" => (FARM, "Mudas e canteiros"),
        "Coleta" => (MATERIALS, "Coleta de campo"),
        "Recursos" => (MATERIALS, "Recursos brutos"),
        "Lingotes" => (MATERIALS, "Lingotes"),
        "Biomateriais" => (MATERIALS, "Biomateriais"),
        "Materiais" => (MATERIALS, "Ligas e compostos"),
        "Componentes" => (MATERIALS, "Componentes impressos"),
        "Elementos" => (MATERIALS, "Elementos químicos"),
        "Livros" => (EXPLORE, "Livros"),
        "Relíquias" => (EXPLORE, "Relíquias"),
        "Achados" => (EXPLORE, "Achados"),
        "Artefatos" => (EXPLORE, "Artefatos dos povos"),
        "Instrumentos" => (EXPLORE, "Instrumentos"),
        "Brinquedos" => (EXPLORE, "Brinquedos"),
        "Objetivo" => (EXPLORE, "Objetivo"),
        // World soils keep the label of their class.
        world => (WORLDS, world),
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// "Aba › Prateleira" of an item, for tooltips.
pub fn whereabouts(id: u16) -> Option<String> {
    let (tab, shelf) = place(&crate::items::definition(id)?);
    Some(format!("{} › {}", TABS[tab].name, capital(shelf)))
}

pub struct CreativeUi {
    /// Every item, already on its shelf: (tab, shelf index, item, folded text).
    stock: Vec<(usize, usize, ItemDef, String)>,
    view: usize,
    search: String,
    /// Shelf to scroll to, then item to point at until the given time.
    jump: Option<usize>,
    found: Option<(u16, f64)>,
}

impl CreativeUi {
    pub fn new() -> Self {
        let mut stock: Vec<_> = crate::items::catalog()
            .into_iter()
            .map(|item| {
                let (tab, shelf) = place(&item);
                let index = TABS[tab].shelves.iter().position(|s| *s == shelf).unwrap_or(0);
                let text = crate::items::fold(&format!("{} {} {} {}", item.name, TABS[tab].name, shelf, item.id));
                (tab, index, item, text)
            })
            .collect();
        // Cultivars of one crop stand together: six lineages repeat in the ids.
        let lineage = |id: u16| if (750..=785).contains(&id) { id % 6 } else { id.wrapping_sub(590).min(6) };
        stock.sort_by_key(|(tab, shelf, item, _)| (*tab, *shelf, if TABS[*tab].shelves[*shelf] == "Colheitas" { lineage(item.id) } else { 0 }, item.id));
        Self { stock, view: 0, search: String::new(), jump: None, found: None }
    }

    /// Opens a view by tab number, or `mochila` / `construtor`.
    pub fn open(&mut self, name: &str) {
        self.view = match name {
            "mochila" => BACKPACK,
            "construtor" => BUILDER,
            n => n.parse().unwrap_or(0).min(BUILDER),
        };
    }

    pub fn shows_backpack(&self) -> bool {
        self.view == BACKPACK
    }

    pub fn shows_builder(&self) -> bool {
        self.view == BUILDER
    }

    /// Opens the shelf of an item and points at it.
    fn locate(&mut self, id: u16, now: f64) {
        if let Some((tab, shelf, ..)) = self.stock.iter().find(|s| s.2.id == id) {
            (self.view, self.jump, self.found) = (*tab, Some(*shelf), Some((id, now + 4.0)));
            self.search.clear();
        }
    }

    /// Tab strip and search; the shelves below unless the backpack or the
    /// builder is open.
    pub fn show(&mut self, ui: &mut Ui, game: &mut Game, icons: &Icons) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            let extra = [("Mochila", 14), ("Construtor e regras do mundo", 2)];
            let tabs = TABS.iter().map(|t| (t.name, t.icon)).chain(extra);
            for (i, (name, icon)) in tabs.enumerate() {
                let on = self.view == i && self.search.is_empty();
                if slot(ui, icons, icon, 44.0, on).on_hover_text(name).clicked() {
                    (self.view, self.jump) = (i, None);
                    self.search.clear();
                    game.sounds.push(crate::audio::Sfx::Click);
                }
            }
        });
        ui.horizontal(|ui| {
            let title = match self.view {
                _ if !self.search.is_empty() => "Busca em todas as abas",
                BACKPACK => "Mochila",
                BUILDER => "Construtor e regras do mundo",
                i => TABS[i].name,
            };
            ui.allocate_ui_with_layout(vec2(240.0, 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_width(240.0);
                ui.label(egui::RichText::new(title).strong().size(17.0).color(super::hud_ui::AMBER));
            });
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Buscar nome, aba ou número…").desired_width(230.0));
            if !self.search.is_empty() && ui.button("Limpar").clicked() {
                self.search.clear();
            }
            let held = game.inventory.slots[game.inventory.selected];
            if ui.add_enabled(held.count > 0, egui::Button::new("Onde fica o item da mão?")).clicked() {
                self.locate(held.id, ui.input(|i| i.time));
            }
        });
        if self.view >= BACKPACK && self.search.is_empty() {
            return;
        }
        self.shelves(ui, game, icons);
    }

    fn shelves(&mut self, ui: &mut Ui, game: &mut Game, icons: &Icons) {
        let query = crate::items::fold(self.search.trim());
        let words: Vec<&str> = query.split_whitespace().collect();
        let searching = !words.is_empty();
        if !searching {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (i, shelf) in TABS[self.view].shelves.iter().enumerate() {
                    if ui.small_button(capital(shelf)).on_hover_text("Ir para esta prateleira").clicked() {
                        self.jump = Some(i);
                    }
                }
            });
        }
        let now = ui.input(|i| i.time);
        let height = (ui.ctx().screen_rect().height() - 355.0).max(180.0);
        let jump = self.jump.take();
        egui::ScrollArea::vertical().id_source(("creative", self.view, searching)).max_height(height).auto_shrink([false, false]).show(ui, |ui| {
            let shown: Vec<_> = self
                .stock
                .iter()
                .filter(|(tab, _, _, text)| if searching { words.iter().all(|w| text.contains(w)) } else { *tab == self.view })
                .collect();
            if shown.is_empty() {
                ui.label("Nada com esse nome. Tente parte da palavra ou o número do item.");
            }
            for group in shown.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
                let (tab, shelf, ..) = group[0];
                let name = capital(TABS[*tab].shelves[*shelf]);
                let title = if searching { format!("{} › {name}", TABS[*tab].name) } else { name };
                let head = ui.label(egui::RichText::new(format!("{title}  ·  {}", group.len())).strong().color(Color32::from_rgb(150, 205, 220)));
                if !searching && jump == Some(*shelf) {
                    head.scroll_to_me(Some(egui::Align::TOP));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                    for (.., item, _) in group {
                        let found = self.found.is_some_and(|(id, until)| id == item.id && now < until);
                        let response = slot(ui, icons, item.id, 42.0, found);
                        if found {
                            ui.ctx().request_repaint();
                        }
                        // Hovering and pressing 1–9 puts the item in that slot.
                        let digit = (response.hovered() && !ui.ctx().wants_keyboard_input()).then(|| ui.input(|i| DIGITS.iter().position(|k| i.key_pressed(*k)))).flatten();
                        if response.clicked() || digit.is_some() {
                            game.inventory.selected = digit.unwrap_or(game.inventory.selected);
                            game.inventory.equip_creative(item.id);
                            game.sounds.push(crate::audio::Sfx::Confirm);
                        }
                        response.on_hover_ui(|ui| {
                            ui.set_max_width(330.0);
                            ui.label(crate::items::tooltip(crate::inventory::Stack { id: item.id, count: 1, wear: 0 }));
                            ui.colored_label(super::hud_ui::AMBER, format!("{} › {}", TABS[*tab].name, capital(TABS[*tab].shelves[*shelf])));
                            ui.small(format!("Nº {} · clique ou 1–9: pôr na barra", item.id));
                        });
                    }
                });
                ui.add_space(4.0);
            }
        });
    }
}

const DIGITS: [egui::Key; 9] = [
    egui::Key::Num1,
    egui::Key::Num2,
    egui::Key::Num3,
    egui::Key::Num4,
    egui::Key::Num5,
    egui::Key::Num6,
    egui::Key::Num7,
    egui::Key::Num8,
    egui::Key::Num9,
];

/// A square inventory slot with a sunken bevel and only the icon in it.
fn slot(ui: &mut Ui, icons: &Icons, id: u16, size: f32, on: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = match (on, response.hovered()) {
            (true, _) => Color32::from_rgb(34, 92, 108),
            (_, true) => Color32::from_rgb(52, 66, 78),
            _ => Color32::from_rgb(24, 32, 40),
        };
        let p = ui.painter();
        p.rect_filled(rect, 2.0, fill);
        let (dark, light) = (Stroke::new(2.0_f32, Color32::from_rgb(10, 14, 18)), Stroke::new(2.0_f32, Color32::from_rgb(70, 84, 96)));
        let r = rect.shrink(1.0);
        p.line_segment([r.left_top(), r.right_top()], dark);
        p.line_segment([r.left_top(), r.left_bottom()], dark);
        p.line_segment([r.right_top(), r.right_bottom()], light);
        p.line_segment([r.left_bottom(), r.right_bottom()], light);
        if on {
            p.rect_stroke(rect, 2.0, Stroke::new(2.0_f32, super::hud_ui::AMBER));
        }
        if let Some(icon) = icons.get(&id) {
            p.image(icon.id(), rect.shrink(5.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_has_one_named_shelf_and_no_shelf_is_empty() {
        let ui = CreativeUi::new();
        for item in crate::items::catalog() {
            let (tab, shelf) = place(&item);
            assert!(TABS[tab].shelves.contains(&shelf), "{} ({}) caiu em {shelf}", item.name, item.category);
        }
        for (t, tab) in TABS.iter().enumerate() {
            assert!(crate::items::definition(tab.icon).is_some_and(|d| place(&d).0 == t), "ícone de {}", tab.name);
            for (s, shelf) in tab.shelves.iter().enumerate() {
                assert!(ui.stock.iter().any(|x| (x.0, x.1) == (t, s)), "{} › {shelf} vazia", tab.name);
            }
        }
    }

    #[test]
    fn locating_an_item_opens_its_shelf() {
        let mut ui = CreativeUi::new();
        ui.search = "x".into();
        ui.locate(crate::universe::geology::GRANITE, 0.0);
        assert_eq!((ui.view, ui.jump), (NATURE, Some(0)));
        assert!(ui.search.is_empty());
        assert_eq!(whereabouts(135).as_deref(), Some("Construção › Madeira"));
    }
}
