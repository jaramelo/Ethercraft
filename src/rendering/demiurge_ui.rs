//! The menu of Demiurge mode: any star and planet at one click, a workshop
//! of planets and another of species. It only asks; `game::demiurge` acts.
use super::{gameplay_hud::{icon_cell, Icon}, minimap::Surveyor};
use crate::{
    game::Game,
    universe::{
        animal_genome, animal_model, arbor,
        demiurge::{self, Beast, Plant, World, WorldOrder},
        ecology, formation, formation_v8,
        galaxy::GalaxyCell,
        planet::Planet,
        planet_class::CLASSES,
        plant_genome::LEAF_COLORS,
        species::{BodyPlan, Diet},
        star_system::StarSystem,
        wildlife::{Beast as Kind, BEASTS, GIANTS},
    },
};
use egui::{pos2, vec2, Color32, RichText, Ui};
use glam::{DVec3, Vec3};

const GOLD: Color32 = Color32::from_rgb(255, 206, 110);
const GREEN: Color32 = Color32::from_rgb(130, 220, 150);
const SKY: Color32 = Color32::from_rgb(130, 205, 245);
const RED: Color32 = Color32::from_rgb(255, 130, 110);
/// Cells around the centre of the list of stars.
const REACH: i64 = 2;

/// Where the player wants to be.
#[derive(Clone, Copy, Debug)]
pub struct Trip {
    pub sector: GalaxyCell,
    pub planet: usize,
    pub land: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Travel,
    World,
    Beast,
    Works,
}

/// The stars around a cell of a galaxy, and how many planets were made when
/// they were listed.
type Around = ((u64, GalaxyCell, usize), Vec<(GalaxyCell, StarSystem)>);

pub struct DemiurgeUi {
    tab: Tab,
    galaxy: Option<u64>,
    center: GalaxyCell,
    around: Option<Around>,
    chosen: GalaxyCell,
    living: bool,
    order: WorldOrder,
    /// What the last order came to, and for which system.
    made: Option<(WorldOrder, u64, Result<World, &'static str>)>,
    surveyor: Surveyor,
    asked: Option<u64>,
    picture: Option<(u64, egui::TextureHandle)>,
    beast: Beast,
    pattern: u8,
    fierce: bool,
    editing: Option<u8>,
    turn: f32,
    /// How many of a new species appear at once.
    herd: u32,
    /// Diagnostics only: the button of the page is down.
    pressed: bool,
    message: Option<(bool, String)>,
}

/// A parameter with its picture in front.
fn mark<T>(ui: &mut Ui, icon: Icon, color: Color32, add: impl FnOnce(&mut Ui) -> T) -> T {
    ui.horizontal(|ui| {
        icon_cell(ui, icon, 17.0, color);
        add(ui)
    })
    .inner
}

fn kinds() -> impl Iterator<Item = &'static Kind> {
    BEASTS.iter().chain(GIANTS)
}
pub(super) fn body_name(body: BodyPlan) -> &'static str {
    match body {
        BodyPlan::Grazer => "Pastador",
        BodyPlan::Crawler => "Rastejante",
        BodyPlan::Glider => "Voador",
        BodyPlan::Hopper => "Saltador",
        BodyPlan::Predator => "Predador",
        BodyPlan::Herptile => "Réptil e afins",
        BodyPlan::Swimmer => "Do mar",
    }
}
const DIETS: [(Diet, &str); 4] = [(Diet::Herbivore, "Plantas"), (Diet::Detritivore, "Restos"), (Diet::Insectivore, "Insetos"), (Diet::Carnivore, "Carne (caça)")];
pub(super) const PATTERNS: [&str; 6] = ["Ventre claro", "Pintado", "Listrado", "Com sela", "Em faixas", "Malhado"];

pub(super) fn diet_name(diet: Diet) -> &'static str {
    DIETS.iter().find(|d| d.0 == diet).map_or("", |d| d.1)
}

fn fresh_beast() -> Beast {
    Beast {
        slot: 0,
        id: 0,
        name: "Minha espécie".into(),
        genus: "Alces".into(),
        diet: Diet::Herbivore,
        size_m: 1.6,
        speed: 2.0,
        color: [0.62, 0.40, 0.22],
        accent: [0.92, 0.86, 0.74],
        glows: false,
        nocturnal: false,
        celsius: [-20.0, 45.0],
        plenty: 0.6,
        planets: Vec::new(),
    }
}

fn describe(planet: &Planet) -> String {
    let air = planet.atmosphere();
    format!(
        "{} · {:.0} °C · {:.2} atm · {:.0} km de raio · {:.2} g · dia de {:.0} min",
        planet.class().name,
        air.surface_temperature_k - 273.15,
        air.surface_pressure_pa / 101_325.0,
        planet.radius_m / 1000.0,
        planet.surface_gravity_m_s2 / 9.80665,
        demiurge::day_minutes(planet.seed),
    )
}

impl DemiurgeUi {
    pub fn new() -> Self {
        Self {
            tab: Tab::default(),
            galaxy: None,
            center: GalaxyCell::ORIGIN,
            around: None,
            chosen: GalaxyCell::ORIGIN,
            living: false,
            order: WorldOrder::default(),
            made: None,
            surveyor: Surveyor::new("demiurge"),
            asked: None,
            picture: None,
            beast: fresh_beast(),
            pattern: 2,
            fierce: false,
            editing: None,
            turn: 0.7,
            herd: 4,
            pressed: false,
            message: None,
        }
    }

    /// Diagnostics only: opens a page by name.
    pub fn open(&mut self, page: &str) {
        self.pressed = page.ends_with("-gerar");
        self.tab = match page.trim_end_matches("-gerar") {
            "planeta" => Tab::World,
            "especie" => Tab::Beast,
            "criacoes" => Tab::Works,
            _ => Tab::Travel,
        };
    }

    pub fn show(&mut self, ctx: &egui::Context, game: &mut Game) -> Option<Trip> {
        // Another universe, another sky.
        if self.galaxy != Some(game.navigation.galaxy_seed()) {
            self.galaxy = Some(game.navigation.galaxy_seed());
            (self.center, self.chosen) = (game.navigation.sector(), game.navigation.sector());
            (self.editing, self.message, self.around) = (None, None, None);
            self.beast = fresh_beast();
        }
        let mut open = true;
        let mut trip = None;
        let screen = ctx.screen_rect();
        egui::Window::new("Demiurgo")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .fixed_size(vec2(860.0_f32.min(screen.width() - 40.0), screen.height() - 120.0))
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    icon_cell(ui, Icon::Demiurge, 34.0, GOLD);
                    ui.add_space(6.0);
                    for (tab, icon, label) in [(Tab::Travel, Icon::Ship, "Viajar"), (Tab::World, Icon::Planet, "Gerar mundo"), (Tab::Beast, Icon::Paw, "Criar espécie"), (Tab::Works, Icon::Book, "Minhas criações")] {
                        icon_cell(ui, icon, 18.0, if self.tab == tab { GOLD } else { Color32::from_gray(150) });
                        if ui.selectable_label(self.tab == tab, RichText::new(label).size(16.0)).clicked() {
                            self.tab = tab;
                            self.message = None;
                        }
                    }
                });
                ui.separator();
                if let Some((good, text)) = &self.message {
                    ui.colored_label(if *good { super::good() } else { super::bad() }, text);
                }
                egui::ScrollArea::vertical().id_source("demiurge").auto_shrink([false, false]).max_height(screen.height() - 220.0).show(ui, |ui| match self.tab {
                    Tab::Travel => trip = self.travel(ui, game),
                    Tab::World => trip = self.world(ui, game),
                    Tab::Beast => self.species(ui, game),
                    Tab::Works => trip = self.works(ui, game),
                });
            });
        // A visit to a species closes it too.
        game.demiurge.open &= open && trip.is_none();
        trip
    }

    fn say(&mut self, result: Result<String, &'static str>) {
        self.message = Some(match result {
            Ok(text) => (true, text),
            Err(why) => (false, why.to_owned()),
        });
    }

    // —— Travel ——

    fn travel(&mut self, ui: &mut Ui, game: &Game) -> Option<Trip> {
        let here = game.navigation.sector();
        ui.label("Escolha uma estrela e um planeta. A viagem é imediata: não gasta energia e o calendário não anda.");
        ui.horizontal(|ui| {
            ui.label("Centro da busca: setor");
            for v in [&mut self.center.x, &mut self.center.y, &mut self.center.z] {
                ui.add(egui::DragValue::new(v).range(-1_000_000..=1_000_000));
            }
            if ui.button("Onde estou").clicked() {
                self.center = here;
            }
            if ui.button("Origem").clicked() {
                self.center = GalaxyCell::ORIGIN;
            }
            if ui.button("Sortear longe").clicked() {
                let mut dice = crate::core::seed::mix64(game.environment.time_s.to_bits() ^ self.center.x as u64 ^ (self.center.y as u64) << 20);
                let mut next = || {
                    dice = crate::core::seed::mix64(dice);
                    (dice % 20_001) as i64 - 10_000
                };
                self.center = GalaxyCell { x: next(), y: next(), z: next() };
            }
            ui.checkbox(&mut self.living, "Só com vida");
        });
        let key = (game.navigation.galaxy_seed(), self.center, game.navigation.works().worlds.len());
        if self.around.as_ref().map(|a| a.0) != Some(key) {
            self.around = Some((key, game.navigation.systems_around(self.center, REACH)));
        }
        let (_, systems) = self.around.as_ref()?;
        let shown: Vec<_> = systems.iter().filter(|s| !self.living || s.1.planets.iter().any(|p| ecology::biosphere(p.seed))).collect();
        ui.separator();
        if shown.is_empty() {
            ui.label("Nenhuma estrela aqui perto. Mude o setor.");
            return None;
        }
        if !shown.iter().any(|s| s.0 == self.chosen) {
            self.chosen = shown[0].0;
        }
        let mut trip = None;
        let mut pick = self.chosen;
        ui.columns(2, |columns| {
            columns[0].strong(format!("Estrelas ({})", shown.len()));
            for (cell, system) in &shown {
                let life = system.planets.iter().filter(|p| ecology::biosphere(p.seed)).count();
                let text = format!(
                    "{}{}\n[{}, {}, {}] · {} · {} mundos{}",
                    if *cell == here { "● " } else { "" },
                    crate::navigation::system_name(system.system_seed),
                    cell.x, cell.y, cell.z,
                    super::nav_map::star_style(system.star_kind).0,
                    system.planets.len(),
                    if life > 0 { format!(" · {life} com vida") } else { String::new() },
                );
                if columns[0].selectable_label(self.chosen == *cell, text).clicked() {
                    pick = *cell;
                }
            }
            let ui = &mut columns[1];
            let Some((cell, system)) = shown.iter().find(|s| s.0 == pick) else { return };
            ui.strong(format!("Mundos de {}", crate::navigation::system_name(system.system_seed)));
            for index in crate::navigation::display_order(&system.planets) {
                let planet = &system.planets[index];
                let current = *cell == here && index == game.active_planet;
                ui.group(|ui| {
                    ui.set_width(ui.available_width());
                    let made = demiurge::name_of(planet.seed).is_some();
                    let title = RichText::new(crate::navigation::body_label(&system.planets, index)).strong();
                    ui.horizontal(|ui| {
                        ui.label(if made { title.color(super::AMBER) } else { title });
                        if ecology::biosphere(planet.seed) {
                            ui.colored_label(super::good(), "vida");
                        }
                        if current {
                            ui.small("você está aqui");
                        }
                    });
                    ui.small(describe(planet));
                    trip = trip.or(go(ui, planet, *cell, index, current));
                });
            }
        });
        self.chosen = pick;
        trip
    }

    // —— Planets ——

    fn world(&mut self, ui: &mut Ui, game: &mut Game) -> Option<Trip> {
        if let Err(why) = game.may_create() {
            ui.label(why);
            return None;
        }
        ui.label(format!("Escolha cada parâmetro. O mundo nasce no sistema {}, na órbita que dá a temperatura pedida, e você pousa nele em seguida.", game.navigation.system_name()));
        let system = game.navigation.active_system().clone();
        let mut born = None;
        ui.columns(2, |columns| {
            let ui = &mut columns[0];
            let order = &mut self.order;
            mark(ui, Icon::Book, GOLD, |ui| {
                ui.label("Nome");
                ui.add(egui::TextEdit::singleline(&mut order.name).char_limit(demiurge::MAX_NAME).desired_width(220.0));
            });
            let before = order.class;
            mark(ui, Icon::Planet, GREEN, |ui| egui::ComboBox::from_label("Tipo").width(260.0).selected_text(class_name(order.class)).show_ui(ui, |ui| {
                for c in CLASSES.iter().filter(|c| formation_v8::landable(c.id)) {
                    ui.selectable_value(&mut order.class, c.id, class_name(c.id));
                }
            }));
            if before != order.class {
                let (c, a) = (order.celsius_range(), order.atm_range());
                (order.celsius, order.atm) = ((c.0 + c.1) / 2.0, (a.0 + a.1) / 2.0);
            }
            let (c, a) = (order.celsius_range(), order.atm_range());
            mark(ui, Icon::Sun, GOLD, |ui| ui.add(egui::Slider::new(&mut order.celsius, c.0..=c.1).fixed_decimals(0).text("Temperatura média, °C")));
            mark(ui, Icon::Cloud, SKY, |ui| ui.add_enabled(a.1 > a.0, egui::Slider::new(&mut order.atm, a.0..=a.1).fixed_decimals(2).text("Pressão do ar, atm")));
            let mut km = order.radius_m / 1000.0;
            mark(ui, Icon::Ruler, SKY, |ui| ui.add(egui::Slider::new(&mut km, demiurge::RADIUS_M.0 / 1000.0..=demiurge::RADIUS_M.1 / 1000.0).fixed_decimals(0).text("Raio, km")));
            order.radius_m = km * 1000.0;
            let mut g = order.gravity / 9.80665;
            mark(ui, Icon::Down, RED, |ui| ui.add(egui::Slider::new(&mut g, 0.05..=2.9).fixed_decimals(2).text("Gravidade, g")));
            order.gravity = g * 9.80665;
            mark(ui, Icon::Clock, GOLD, |ui| ui.add(egui::Slider::new(&mut order.day_min, demiurge::DAY_MIN.0..=demiurge::DAY_MIN.1).fixed_decimals(0).text("Duração do dia, min")));
            mark(ui, Icon::Peak, GREEN, |ui| {
                ui.label("Relevo e mapa: variação");
                ui.add(egui::DragValue::new(&mut order.variation));
                if ui.button("Outra").clicked() {
                    order.variation = order.variation.wrapping_add(1);
                }
            });
            ui.separator();
            plants(ui, order);

            let stale = self.made.as_ref().map_or(true, |(o, s, _)| *o != *order || *s != system.system_seed || game.navigation.works().worlds.iter().any(|w| self.made.as_ref().is_some_and(|m| m.2.as_ref().is_ok_and(|x| x.seed == w.seed))));
            if stale {
                self.made = Some((order.clone(), system.system_seed, order.make(&system, game.navigation.sector())));
            }
            let ui = &mut columns[1];
            let Some((_, _, made)) = &self.made else { return };
            match made {
                Err(why) => {
                    ui.colored_label(super::bad(), *why);
                }
                Ok(world) => {
                    let planet = world.planet();
                    ui.strong("Como ele vai ficar");
                    self.picture(ui, &planet);
                    let Some((_, _, Ok(world))) = &self.made else { return };
                    let planet = world.planet();
                    ui.label(describe(&planet));
                    ui.label(format!("Órbita a {:.2} UA da estrela", world.orbit_m / formation::AU));
                    if ecology::biosphere(planet.seed) {
                        ui.colored_label(super::good(), "Tem vida própria: matas e animais.");
                    } else {
                        ui.label("Sem vida própria. Você ainda pode soltar aqui espécies criadas que aguentem o clima.");
                    }
                    let sea = crate::universe::planet::PlanetGenerator::new(planet.seed).sea();
                    ui.label(sea.and_then(|(id, _)| crate::universe::liquid::get(id)).map_or(if ecology::biosphere(planet.seed) { "Sem oceano; pode ter rios e lagos." } else { "Sem mares." }.into(), |d| format!("Mares de {}", d.name.to_lowercase())));
                    for rule in crate::game::planet_rules::rules(&planet) {
                        ui.small(rule);
                    }
                    ui.add_space(8.0);
                    if ui.button(RichText::new("Gerar mundo e ir para lá").size(17.0).color(GOLD)).clicked() || std::mem::take(&mut self.pressed) {
                        born = Some(self.order.clone());
                    }
                }
            }
        });
        if let Some(order) = born {
            match game.create_world(&order) {
                Ok(planet) => {
                    self.order.variation = self.order.variation.wrapping_add(1);
                    return Some(Trip { sector: game.navigation.sector(), planet, land: true });
                }
                Err(why) => self.say(Err(why)),
            }
        }
        None
    }

    /// The globe over the landing meridian.
    fn picture(&mut self, ui: &mut Ui, planet: &Planet) {
        if let Some(survey) = self.surveyor.answer() {
            let texture = ui.ctx().load_texture("demiurge-map", survey.image, egui::TextureOptions::LINEAR);
            self.picture = Some((survey.seed, texture));
        }
        if self.asked != Some(planet.seed) && self.surveyor.ask(planet.seed, planet.radius_m, DVec3::X * planet.radius_m, planet.radius_m * 2.0) {
            self.asked = Some(planet.seed);
        }
        let side = 230.0;
        match &self.picture {
            Some((seed, texture)) => {
                let tint = if *seed == planet.seed { Color32::WHITE } else { Color32::from_gray(90) };
                ui.add(egui::Image::new((texture.id(), vec2(side, side))).tint(tint));
                if *seed != planet.seed {
                    ui.small("Desenhando o mapa novo…");
                }
            }
            None => {
                ui.allocate_space(vec2(side, side));
                ui.small("Desenhando o mapa…");
            }
        }
    }

    // —— Species ——

    fn species(&mut self, ui: &mut Ui, game: &mut Game) {
        if let Err(why) = game.may_create() {
            ui.label(why);
            return;
        }
        ui.horizontal(|ui| {
            ui.label("O corpo vem de uma linhagem da Terra. O resto é com você. Ela nasce à sua frente.");
            if self.editing.is_some() && ui.button("Começar outra").clicked() {
                (self.editing, self.beast) = (None, fresh_beast());
            }
        });
        let mut done = false;
        ui.columns(2, |columns| {
            let ui = &mut columns[0];
            let b = &mut self.beast;
            mark(ui, Icon::Book, GOLD, |ui| {
                ui.label("Nome");
                ui.add(egui::TextEdit::singleline(&mut b.name).char_limit(demiurge::MAX_NAME).desired_width(220.0));
            });
            let kind = crate::universe::wildlife::find(&b.genus).unwrap_or(&BEASTS[0]);
            let label = |k: &Kind| format!("{} · {}", body_name(k.body), k.taxon.ancestor);
            mark(ui, Icon::Paw, GOLD, |ui| egui::ComboBox::from_label("Corpo").width(260.0).selected_text(label(kind)).show_ui(ui, |ui| {
                for k in kinds() {
                    if ui.selectable_label(b.genus == k.taxon.genus, label(k)).clicked() {
                        b.genus = k.taxon.genus.to_owned();
                    }
                }
            }));
            if b.body() == BodyPlan::Predator {
                b.diet = Diet::Carnivore;
                mark(ui, Icon::Food, RED, |ui| ui.label("Come: carne. Todo predador caça."));
            } else {
                mark(ui, Icon::Food, GREEN, |ui| egui::ComboBox::from_label("Come").selected_text(diet_name(b.diet)).show_ui(ui, |ui| {
                    for (diet, name) in DIETS {
                        ui.selectable_value(&mut b.diet, diet, name);
                    }
                }));
            }
            mark(ui, Icon::Ruler, SKY, |ui| ui.add(egui::Slider::new(&mut b.size_m, demiurge::SIZE_M.0..=demiurge::SIZE_M.1).logarithmic(true).fixed_decimals(2).text("Tamanho, m")));
            mark(ui, Icon::Runner, GREEN, |ui| ui.add(egui::Slider::new(&mut b.speed, demiurge::SPEED.0..=demiurge::SPEED.1).fixed_decimals(1).text("Velocidade, m/s")));
            mark(ui, Icon::Brush, GOLD, |ui| {
                ui.color_edit_button_rgb(&mut b.color);
                ui.label("Cor do corpo");
                ui.color_edit_button_rgb(&mut b.accent);
                ui.label("Cor dos detalhes");
            });
            mark(ui, Icon::Brush, SKY, |ui| egui::ComboBox::from_label("Desenho da pele").selected_text(PATTERNS[usize::from(self.pattern)]).show_ui(ui, |ui| {
                for (i, name) in PATTERNS.iter().enumerate() {
                    ui.selectable_value(&mut self.pattern, i as u8, *name);
                }
            }));
            mark(ui, Icon::Moon, SKY, |ui| {
                ui.checkbox(&mut b.glows, "Brilha no escuro");
                ui.checkbox(&mut b.nocturnal, "Noturna");
            });
            if matches!(b.body(), BodyPlan::Grazer | BodyPlan::Herptile) && b.diet == Diet::Herbivore {
                mark(ui, Icon::Shield, RED, |ui| ui.checkbox(&mut self.fierce, "Defende o território"));
            }
            let [lo, hi] = &mut b.celsius;
            mark(ui, Icon::Diamond, SKY, |ui| ui.add(egui::Slider::new(lo, -270.0..=500.0).fixed_decimals(0).text("Aguenta frio até, °C")));
            mark(ui, Icon::Sun, GOLD, |ui| ui.add(egui::Slider::new(hi, -270.0..=500.0).fixed_decimals(0).text("Aguenta calor até, °C")));
            *hi = hi.max(*lo);
            let mut share = b.plenty * 100.0;
            mark(ui, Icon::Leaf, GREEN, |ui| ui.add(egui::Slider::new(&mut share, 5.0..=100.0).fixed_decimals(0).suffix("%").text("Abundância no planeta")));
            b.plenty = share / 100.0;
            if self.editing.is_none() {
                mark(ui, Icon::Paw, GREEN, |ui| ui.add(egui::Slider::new(&mut self.herd, 1..=12).text("Quantas nascem à sua frente")));
            }
            ui.small("Ela ocupa só os lugares que a natureza deixou vazios: nenhum animal nativo some.");

            let ui = &mut columns[1];
            b.id = demiurge::beast_id(&b.genus, self.pattern, self.fierce, 0x0042_4541 ^ self.editing.map_or_else(|| game.navigation.works().beasts.len() as u64 + 100, u64::from));
            ui.strong("Como ela vai ficar");
            draw(ui, b, &mut self.turn);
            ui.small("Arraste para girar.");
            let air = game.planet.atmosphere().surface_temperature_k - 273.15;
            if (b.celsius[0]..=b.celsius[1]).contains(&air) {
                ui.colored_label(super::good(), format!("Aguenta o clima daqui ({air:.0} °C em média)."));
            } else {
                ui.colored_label(super::bad(), format!("Não vive aqui: a média deste mundo é {air:.0} °C."));
            }
            if b.body() == BodyPlan::Swimmer {
                ui.label("Vive na água funda. Só aparece onde há mar.");
            }
            ui.add_space(8.0);
            let label = if self.editing.is_some() { "Salvar mudanças" } else { "Gerar espécie neste mundo" };
            done = ui.button(RichText::new(label).size(17.0).color(GOLD)).clicked() || std::mem::take(&mut self.pressed);
        });
        if done {
            let name = self.beast.name.trim().to_owned();
            let mut beast = self.beast.clone();
            if self.editing.is_none() {
                beast.planets = vec![game.planet.seed];
            }
            let fresh = self.editing.is_none();
            let result = game.create_beast(beast, self.editing);
            if result.is_ok() {
                (self.editing, self.beast, self.tab) = (None, fresh_beast(), Tab::Works);
            }
            self.say(result.map(|slot| {
                if !fresh {
                    return format!("{name} mudou.");
                }
                let said = game.spawn_beast(slot, self.herd);
                game.chat.print(said.clone());
                said
            }));
        }
    }

    // —— What was made ——

    fn works(&mut self, ui: &mut Ui, game: &mut Game) -> Option<Trip> {
        let works = game.navigation.works().clone();
        let mut trip = None;
        mark(ui, Icon::Planet, GOLD, |ui| ui.heading("Planetas"));
        if works.worlds.is_empty() {
            ui.label("Nenhum ainda.");
        }
        for w in &works.worlds {
            ui.group(|ui| {
                ui.set_width(ui.available_width());
                let [x, y, z] = w.sector;
                let cell = GalaxyCell { x, y, z };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&w.name).strong().color(super::AMBER));
                    ui.small(format!("setor [{x}, {y}, {z}]"));
                });
                let planet = w.planet();
                ui.small(describe(&planet));
                let system = self.around.iter().flat_map(|a| &a.1).find(|s| s.0 == cell).map(|s| &s.1).or_else(|| (cell == game.navigation.sector()).then(|| game.navigation.active_system()));
                let index = match system {
                    Some(s) => s.planets.iter().position(|p| p.seed == w.seed),
                    // Seen from afar: its place is after nature's planets.
                    None => game.navigation.systems_around(cell, 0).first().and_then(|s| s.1.planets.iter().position(|p| p.seed == w.seed)),
                };
                if let Some(index) = index {
                    trip = trip.or(go(ui, &planet, cell, index, game.planet.seed == w.seed));
                }
            });
        }
        ui.add_space(8.0);
        mark(ui, Icon::Paw, GOLD, |ui| ui.heading("Espécies"));
        if works.beasts.is_empty() {
            ui.label("Nenhuma ainda.");
        }
        for b in &works.beasts {
            ui.group(|ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&b.name).strong().color(super::AMBER));
                    ui.small(format!("{} · {:.1} m · vive em {} planeta(s)", body_name(b.body()), b.size_m, b.planets.len()));
                });
                ui.horizontal(|ui| {
                    let mut lives = b.planets.contains(&game.planet.seed);
                    if ui.checkbox(&mut lives, "Vive neste planeta").changed() {
                        let done = game.release(b.slot, game.planet.seed, lives);
                        self.say(done.map(|()| if lives { format!("{} foi solta aqui.", b.name) } else { format!("{} não nasce mais aqui.", b.name) }));
                    }
                    if ui.add_enabled(lives, egui::Button::new("Ir até uma")).on_hover_text("A pé, até a mais próxima.").clicked() {
                        let text = game.visit_beast(&b.name);
                        if game.demiurge.open {
                            self.message = Some((false, text));
                        } else {
                            game.chat.print(text);
                        }
                    }
                    if ui.button("Mudar").clicked() {
                        (self.editing, self.beast, self.tab) = (Some(b.slot), b.clone(), Tab::Beast);
                        if let Some(kind) = crate::universe::wildlife::find(&b.genus) {
                            let g = animal_genome::compose(&kind.taxon, b.id);
                            (self.pattern, self.fierce) = ((g.pattern as u8).min(PATTERNS.len() as u8 - 1), g.temperament == 0);
                        }
                    }
                });
            });
        }
        trip
    }
}

fn class_name(id: u8) -> String {
    format!("{}{}", CLASSES[usize::from(id) - 1].name, if formation_v8::living(id) { " · vida" } else { "" })
}

fn go(ui: &mut Ui, planet: &Planet, sector: GalaxyCell, index: usize, current: bool) -> Option<Trip> {
    let mut trip = None;
    ui.horizontal(|ui| {
        if ui.add_enabled(!current, egui::Button::new("Ir para a órbita")).clicked() {
            trip = Some(Trip { sector, planet: index, land: false });
        }
        if ui.add_enabled(planet.landable(), egui::Button::new("Pousar")).clicked() {
            trip = Some(Trip { sector, planet: index, land: true });
        }
    });
    trip
}

fn plants(ui: &mut Ui, order: &mut WorldOrder) {
    mark(ui, Icon::Leaf, GREEN, |ui| ui.strong("Árvores"));
    if !formation_v8::living(order.class) {
        ui.small("Só os tipos marcados com \"vida\" têm matas.");
        return;
    }
    ui.small("Sem escolha, crescem as da natureza. Com escolha, as matas são só das suas.");
    let mut gone = None;
    let taken: Vec<u8> = order.plants.iter().map(|p| p.arbor).collect();
    for (i, p) in order.plants.iter_mut().enumerate() {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_source(("arbor", i)).width(170.0).selected_text(arbor::ARBORS[usize::from(p.arbor)].name).show_ui(ui, |ui| {
                    for (id, a) in arbor::ARBORS.iter().enumerate() {
                        if id == usize::from(p.arbor) || !taken.contains(&(id as u8)) {
                            ui.selectable_value(&mut p.arbor, id as u8, format!("{} · {:.0}-{:.0} m", a.name, a.height.0, a.height.1));
                        }
                    }
                });
                if ui.small_button("Tirar").clicked() {
                    gone = Some(i);
                }
            });
            ui.horizontal(|ui| {
                ui.add(egui::Slider::new(&mut p.tall, demiurge::TALL.0..=demiurge::TALL.1).fixed_decimals(2).text("altura ×"));
                let leaf = LEAF_COLORS[usize::from(p.leaf)];
                let paint = |c: [f32; 3]| Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8);
                egui::ComboBox::from_id_source(("leaf", i)).width(150.0).selected_text(RichText::new(format!("■ {}", leaf.0)).color(paint(leaf.1))).show_ui(ui, |ui| {
                    for (id, (name, c)) in LEAF_COLORS.iter().enumerate() {
                        ui.selectable_value(&mut p.leaf, id as u8, RichText::new(format!("■ {name}")).color(paint(*c)));
                    }
                });
            });
        });
    }
    if let Some(i) = gone {
        order.plants.remove(i);
    }
    if order.plants.len() < demiurge::MAX_PLANTS && ui.button("Acrescentar árvore").clicked() {
        if let Some(id) = (0..arbor::ARBORS.len() as u8).find(|id| !taken.contains(id)) {
            order.plants.push(Plant { arbor: id, tall: 1.0, leaf: arbor::ARBORS[usize::from(id)].leaves[0] });
        }
    }
}

/// The animal itself, box by box, from the model the world uses.
fn draw(ui: &mut Ui, beast: &Beast, turn: &mut f32) {
    let Some(kind) = crate::universe::wildlife::find(&beast.genus) else { return };
    let genome = animal_genome::compose(&kind.taxon, beast.id);
    let parts = animal_model::build(&kind.taxon, &genome, genome.models[4], 0.6);
    let (response, painter) = ui.allocate_painter(vec2(ui.available_width().min(340.0), 230.0), egui::Sense::drag());
    *turn += response.drag_delta().x * 0.012;
    painter.rect_filled(response.rect, 8.0, Color32::from_rgb(28, 34, 44));
    let (sin, cos) = turn.sin_cos();
    // Seen a little from above.
    let (ts, tc) = 0.35_f32.sin_cos();
    let view = |p: Vec3| {
        let (x, z) = (p.x * cos + p.z * sin, p.z * cos - p.x * sin);
        Vec3::new(x, p.y * tc - z * ts, p.y * ts + z * tc)
    };
    let mut faces = Vec::new();
    for part in &parts {
        let (c, h) = (Vec3::from_array(part.center), Vec3::from_array(part.size) * 0.5);
        let base = match part.material {
            0 => beast.color,
            1 => beast.accent,
            2 => [0.20, 0.17, 0.14],
            3 => [0.03, 0.03, 0.04],
            4 => [0.92, 0.92, 0.90],
            _ => beast.color.map(|c| (c * 0.6 + 0.38).min(1.0)),
        };
        for (n, u, v) in [(Vec3::X, Vec3::Y, Vec3::Z), (Vec3::Y, Vec3::Z, Vec3::X), (Vec3::Z, Vec3::X, Vec3::Y)] {
            for side in [1.0, -1.0] {
                let normal = view(n * side);
                if normal.z <= 0.0 {
                    continue;
                }
                let corners = [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)].map(|(a, b)| view(c + h * (n * side + u * a + v * b)));
                let depth = corners.iter().map(|p| p.z).sum::<f32>() / 4.0;
                let light = 0.55 + 0.45 * normal.dot(Vec3::new(-0.35, 0.8, 0.5).normalize()).max(0.0);
                faces.push((depth, corners, base.map(|c| c * light)));
            }
        }
    }
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let points = || faces.iter().flat_map(|f| f.1);
    let low = points().fold(Vec3::splat(f32::MAX), Vec3::min);
    let high = points().fold(Vec3::splat(f32::MIN), Vec3::max);
    let span = (high - low).max(Vec3::splat(0.01));
    let scale = ((response.rect.width() - 30.0) / span.x).min((response.rect.height() - 30.0) / span.y);
    let middle = (low + high) * 0.5;
    let at = response.rect.center();
    for (_, corners, [r, g, b]) in faces {
        // The world lights them as linear colours.
        let paint = Color32::from(egui::Rgba::from_rgb(r, g, b));
        let shape = corners.map(|p| pos2(at.x + (p.x - middle.x) * scale, at.y - (p.y - middle.y) * scale));
        painter.add(egui::Shape::convex_polygon(shape.to_vec(), paint, egui::Stroke::NONE));
    }
}
