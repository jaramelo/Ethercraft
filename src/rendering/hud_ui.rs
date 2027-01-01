//! Minimal gameplay HUD: the "ACOPLAR À NAVE MÃE" button that appears when
//! the SSTO reaches stable orbit (`FlightPhase::Vacuum`). Painted centered
//! at the bottom of the screen with a CRT-styled frame so it reads as part
//! of the ship's stack, not a modal dialog.
use crate::game::{Game, Mode};
use egui_wgpu::ScreenDescriptor;
use winit::event::WindowEvent;

#[derive(Clone, Copy, Debug)]
pub enum HudCommand {
    /// Dock the SSTO into the mothership (ship → deck of the hull).
    DockMothership,
    /// Fly the SSTO back from anywhere and board on arrival.
    ReturnAndDock,
    /// Call the SSTO to land beside the astronaut.
    RecallSsto,
    /// Climb the SSTO to an independent parking orbit.
    SstoOrbit,
    /// Descend from orbit directly below the craft.
    LandSstoBelow,
    /// Descend from orbit to the map marker.
    LandSstoMarker,
    /// Leave the automatic orbit and hand control back to the pilot.
    StopOrbit,
    /// Demiurge mode: to any planet of any star.
    Leap(super::demiurge_ui::Trip),
}

/// egui context + winit bridge + wgpu renderer for the dock HUD.
pub struct HudUi {
    minimap: super::minimap::Minimap,
    atlas: super::atlas_ui::AtlasView,
    pub demiurge: super::demiurge_ui::DemiurgeUi,
    ctx: egui::Context,
    state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    commands: Vec<HudCommand>,
    /// Other players in sight: name, place on the screen (-1..1), health.
    pub name_tags: Vec<(String, [f32; 2], f32)>,
    /// Walls the last echo touched: place on the screen, metres, strength,
    /// and whether they are out of sight.
    pub echo_walls: Vec<([f32; 2], f32, f32, bool)>,
    /// Animals it came back from, and their names.
    pub echo_life: Vec<([f32; 2], f32, f32, String)>,
    /// Everyone else: name, round trip in ms, through a relay.
    pub players: Vec<(String, Option<(u32, bool)>)>,
    creative: super::creative_ui::CreativeUi,
    builder_radius: f64,
    builder_height: f64,
    recipe_search: String,
    recipe_category: u8,
    only_craftable: bool,
    /// Recipe-book focus: (item, true = "para que serve", false = "como fazer").
    recipe_focus: Option<(u16, bool)>,
    chain: super::crafting_ui::ChainView,
    goal: super::crafting_ui::ChainView,
    move_from: Option<usize>,
    inventory_tab: InventoryTab,
    depot_message: String,
    depot_search: String,
    last_station: Option<crate::stations::StationKey>,
    icons: std::collections::HashMap<u16, egui::TextureHandle>,
    /// Block under the crosshair (set each frame by the outline pass).
    pub look: Option<u16>,
    /// Chunks waiting for a generator and being generated (F3).
    pub chunk_load: (usize, usize),
}


/// Pages of the single inventory window (E).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InventoryTab {
    Pack,
    Craft,
    Suit,
    Samples,
    Depot,
    Expedition,
}

impl InventoryTab {
    const ALL: [Self; 6] = [Self::Pack, Self::Craft, Self::Suit, Self::Samples, Self::Depot, Self::Expedition];
    fn label(self) -> &'static str {
        match self {
            Self::Pack => "Mochila",
            Self::Craft => "Fabricação",
            Self::Suit => "Traje e progresso",
            Self::Samples => "Amostras",
            Self::Depot => "Depósito da nave",
            Self::Expedition => "Expedição",
        }
    }
}

/// On foot, and in the small ship while the ground still guides it.
fn compass_shown(game: &Game) -> bool {
    let near = match game.mode {
        Mode::Foot => true,
        Mode::Ship => game.ship_height() < crate::game::flight::COMPASS_M,
        Mode::Mothership => false,
    };
    near && game.show_compass && game.transfer.is_none() && !game.ssto_orbiting && game.hud_stage() >= 1
}

/// Heading strip at the top of the screen: cardinal points plus the SSTO,
/// the map marker and the lost backpack, within ±90° of the view.
fn compass(ctx: &egui::Context, game: &Game) {
    const HALF_W: f32 = 210.0;
    const SPAN_DEG: f64 = 90.0;
    const COMPASS_MARKS: usize = 4;
    let me = game.position();
    // Geographic heading, the same frame as the minimap (not the player's
    // local yaw frame, which is not aligned with the planet's north).
    let up = me.normalize_or_zero();
    let (east, north) = super::minimap::local_axes(up);
    let forward = game.forward_direction();
    // Only the points of the compass follow the magnetic field: the marks
    // below come from the suit's radio.
    let error = game.compass_error().to_degrees();
    let heading = forward.dot(east).atan2(forward.dot(north)).to_degrees() - error;
    // A needle that lies has to say so.
    let astray = error.abs() > 4.0;
    let center_x = ctx.screen_rect().center().x;
    let top = 4.0;
    let rect = egui::Rect::from_min_max(
        egui::pos2(center_x - HALF_W, top),
        egui::pos2(center_x + HALF_W, top + 36.0),
    );
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("compass")));
    painter.rect_filled(rect, 6.0, egui::Color32::from_rgba_unmultiplied(8, 16, 24, 190));
    let x_of = |rel: f64| center_x + (rel / SPAN_DEG) as f32 * (HALF_W - 12.0);
    let wrap = |deg: f64| (deg + 540.0).rem_euclid(360.0) - 180.0;
    for (i, label) in ["N", "NE", "L", "SE", "S", "SO", "O", "NO"].iter().enumerate() {
        let rel = wrap(i as f64 * 45.0 - heading);
        if rel.abs() > SPAN_DEG {
            continue;
        }
        let major = i % 2 == 0;
        let color = if astray {
            super::AMBER.gamma_multiply(if major { 1.0 } else { 0.6 })
        } else if i == 0 {
            egui::Color32::from_rgb(255, 120, 100)
        } else if major {
            egui::Color32::from_gray(225)
        } else {
            egui::Color32::from_gray(140)
        };
        painter.text(
            egui::pos2(x_of(rel), top + 12.0),
            egui::Align2::CENTER_CENTER,
            *label,
            egui::FontId::monospace(if major { 13.0 } else { 10.0 }),
            color,
        );
    }
    for tick in (0..360).step_by(15) {
        let rel = wrap(f64::from(tick) - heading);
        if rel.abs() <= SPAN_DEG && tick % 45 != 0 {
            let x = x_of(rel);
            painter.line_segment(
                [egui::pos2(x, top + 18.0), egui::pos2(x, top + 22.0)],
                egui::Stroke::new(1.0_f32, egui::Color32::from_gray(110)),
            );
        }
    }
    let taken = std::cell::RefCell::new(Vec::<egui::Rect>::new());
    let marker = |at: glam::DVec3, glyph: &str, color: egui::Color32| {
        let (distance, bearing) = game.bearing_to(at);
        // Off-strip markers stick to the nearer edge, so they still guide.
        // Straight behind, left and right are the same: keep the side it had,
        // or the mark leaps from one end to the other at every step.
        let bearing = ctx.data_mut(|d| {
            let side = d.get_temp_mut_or(egui::Id::new(("compass side", glyph)), 1.0_f64);
            if bearing.abs() < 2.8 { *side = bearing.signum(); }
            if bearing.abs() < 2.8 { bearing } else { bearing.abs() * *side }
        });
        let rel = bearing.to_degrees().clamp(-SPAN_DEG, SPAN_DEG);
        let far = if distance < 1000.0 { format!("{distance:.0} m") } else { format!("{:.1} km", distance / 1000.0) };
        // Off the strip: which way to turn.
        let (before, after) = match bearing.to_degrees() { b if b < -SPAN_DEG => ("‹ ", ""), b if b > SPAN_DEG => ("", " ›"), _ => ("", "") };
        let text = painter.layout_no_wrap(format!("{before}{glyph} · {far}{after}"), egui::FontId::proportional(10.5), color);
        let x = (x_of(rel) - text.size().x * 0.5).clamp(rect.left(), (rect.right() - text.size().x).max(rect.left()));
        // Markers in the same direction stack instead of printing over each
        // other; only three rows fit above the messages.
        let mut taken = taken.borrow_mut();
        let spot = (0..3).map(|row| egui::Rect::from_min_size(egui::pos2(x, top + 22.0 + row as f32 * 12.0), text.size())).find(|r| !taken.iter().any(|t| t.expand2(egui::vec2(4.0, -1.0)).intersects(*r)));
        if let Some(spot) = spot {
            if spot.bottom() > rect.bottom() {
                painter.rect_filled(spot.expand2(egui::vec2(3.0, 0.0)), 3.0, egui::Color32::from_rgba_unmultiplied(8, 16, 24, 170));
            }
            painter.galley(spot.min, text, color);
            taken.push(spot);
        }
    };
    // The training ground has no ship.
    if game.training.is_none() && game.ship.distance(me) > 6.0 && game.ship.length() < game.planet.radius_m + 2_000.0 {
        marker(game.ship, "▲ SSTO", egui::Color32::from_rgb(130, 210, 235));
    }
    for peer in &game.party.peers {
        if peer.pose.is_some_and(|p| p.planet == game.planet.seed && p.mode != 2) {
            let at = if peer.pose.is_some_and(|p| p.mode == 1) { peer.ship } else { peer.at };
            marker(at, &format!("☺ {}", peer.name), egui::Color32::from_rgb(255, 214, 120));
        }
    }
    if let Some(site) = game.landing_site {
        let at = glam::DVec3::from_array(site).normalize_or_zero() * me.length();
        if at.distance(me) > 8.0 {
            marker(at, "◆ marcador", egui::Color32::from_rgb(150, 230, 150));
        }
    }
    if let Some(at) = game.route_ahead() {
        marker(at, "➤ rota", egui::Color32::from_rgb(120, 235, 200));
    }
    // The nearest few: the rest is on the map.
    let mut marks: Vec<_> = game.marks().into_iter().map(|m| (m.at.distance(me), m)).filter(|m| m.0 > 4.0).collect();
    marks.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, m) in marks.iter().take(COMPASS_MARKS) {
        marker(m.at, &format!("● {}", m.title()), super::marks_ui::color(m.kind));
    }
    if let Some((_, at, _)) = game.death_site.filter(|(seed, ..)| *seed == game.planet.seed) {
        marker(at, "✚ mochila", super::AMBER);
    }
    if let Some((at, def)) = game.nearby_landmark {
        let name = &crate::universe::landmarks_v9::catalog()[def].name;
        if at.distance(me) > 25.0 {
            marker(at, &format!("◈ {name}"), egui::Color32::from_rgb(214, 170, 255));
        }
    }
    // Migration route of the nearest giant, as fading steps.
    if let Some(t) = game.exo.titans.iter().filter(|t| t.pose.base.distance(me) < 40_000.0).min_by(|a, b| a.pose.base.distance(me).total_cmp(&b.pose.base.distance(me))) {
        let violet = egui::Color32::from_rgb(196, 150, 235);
        marker(t.pose.base, &format!("▲ {}", crate::universe::exobio::get(t.id).name), violet);
    }
    if astray {
        let why = if game.magnetism.storm { "▲ tempestade magnética: a agulha não é confiável" } else { "▲ campo magnético: a agulha está torta" };
        let at = egui::pos2(rect.right() + 8.0, top + 8.0);
        // In a narrow window it folds before the minimap.
        let room = (ctx.screen_rect().right() - super::minimap::TAKES - at.x - 8.0).max(80.0);
        let text = painter.layout(why.into(), egui::FontId::proportional(11.0), super::AMBER, room);
        painter.rect_filled(egui::Rect::from_min_size(at, text.size()).expand(4.0), 4.0, egui::Color32::from_rgba_unmultiplied(8, 16, 24, 190));
        painter.galley(at, text, super::AMBER);
    }
    painter.line_segment(
        [egui::pos2(center_x, top), egui::pos2(center_x, top + 5.0)],
        egui::Stroke::new(2.0_f32, super::AMBER),
    );
}

/// Reference of every control. Opens on the first boot and from the menu.
fn controls_window(ctx: &egui::Context, game: &mut Game) {
    const SECTIONS: &[(&str, &[(&str, &str)])] = &[
        ("Movimento", &[
            ("W A S D", "andar"),
            ("W duas vezes · Ctrl", "correr"),
            ("Espaço", "pular / subir nadando"),
            ("Shift", "agachar / descer nadando"),
            ("Mouse · setas", "olhar"),
            ("V · F5", "1ª / 3ª pessoa"),
            ("B", "visão orbital (câmera afastada)"),
        ]),
        ("Ação", &[
            ("Botão esquerdo · R", "minerar / atacar"),
            ("Botão direito", "colocar bloco, usar, guarda com espada ou escudo"),
            ("Direito + A/D/S", "esquiva lateral ou para trás (gasta estamina)"),
            ("Botão do meio", "copiar bloco (modo criativo)"),
            ("F", "interagir, coletar, embarcar"),
            ("Q · Ctrl+Q", "largar item / largar a pilha"),
            ("1–9 · roda", "escolher item da hotbar"),
            ("Z", "tamanho do bloco a colocar"),
            ("X · Shift+X", "drone: soltar / recolher; mapear a ruína por perto"),
            ("O", "Vesper: explorar a caverna ou ver do alto / chamar de volta"),
            ("P · Shift+P", "gravar/remover marcador na bússola / apagar todos"),
        ]),
        ("Painéis", &[
            ("E", "inventário: mochila, fabricação, traje, amostras, depósito"),
            ("R · U (mouse no item)", "receitas: como fazer / para que serve"),
            ("M", "mapa do planeta"),
            ("N", "navegação (sistema e galáxia)"),
            ("K", "dossiê: campanha, arquivos, códices, objetivos"),
            ("U", "menu do demiurgo: viajar, criar planetas e espécies (modo demiurgo)"),
            ("J · Shift+J", "Vesper repete o objetivo / silenciar"),
            ("T · /", "chat / comandos"),
            ("Tab", "jogadores na sessão"),
            ("Esc", "fechar painel / pausa"),
        ]),
        ("Controle (Xbox)", &[
            ("Analógicos", "andar · olhar"),
            ("RT · LT", "minerar e atacar · usar e colocar"),
            ("A · B · X · Y", "pular · agachar · interagir · inventário"),
            ("LB · RB", "item da hotbar"),
            ("Start · Back", "pausa e fechar painel · navegação"),
            ("L3 · R3", "correr · câmera"),
            ("Direcional", "dossiê · drone · mapa · largar item"),
            ("Nos painéis", "analógico esquerdo move o cursor · A clica · X botão direito · B volta"),
        ]),
        ("Sistema", &[
            ("F1", "esconder o HUD"),
            ("F2", "captura de tela"),
            ("F3", "depuração (F3+F distância, F3+H dicas, F3+T malhas, F3+S diagnóstico em arquivo, F3+D limpa o chat)"),
            ("G · Espaço duas vezes", "voar (modo criativo)"),
            ("F11", "tela cheia"),
        ]),
    ];
    let mut open = true;
    egui::Window::new("Controles")
        .id(egui::Id::new("controls_window"))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            let id = egui::Id::new("controls_query");
            let mut query: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
            ui.add(egui::TextEdit::singleline(&mut query).hint_text("Buscar tecla ou ação…").desired_width(260.0));
            let needle = query.trim().to_lowercase();
            let shown = |keys: &str, what: &str| needle.is_empty() || keys.to_lowercase().contains(&needle) || what.to_lowercase().contains(&needle);
            ui.columns(2, |cols| {
                for (index, (title, rows)) in SECTIONS.iter().enumerate() {
                    if !rows.iter().any(|(k, w)| shown(k, w)) { continue; }
                    let ui = &mut cols[index % 2];
                    ui.label(egui::RichText::new(*title).strong().color(super::AMBER));
                    egui::Grid::new(format!("controls_{index}")).num_columns(2).spacing([12.0, 3.0]).show(ui, |ui| {
                        for (keys, what) in rows.iter().filter(|(k, w)| shown(k, w)) {
                            let shown: Vec<String> = keys.split(' ').map(|k| if k.len() == 1 { game.keymap.now(k) } else { k.to_string() }).collect();
                            ui.label(egui::RichText::new(shown.join(" ")).monospace());
                            ui.label(*what);
                            ui.end_row();
                        }
                    });
                    ui.add_space(8.0);
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Entendi (Enter)").clicked() {
                    game.controls_open = false;
                }
                ui.small("Troque em Pausa → Configurações → Trocar teclas.");
            });
            ui.data_mut(|d| d.insert_temp(id, query));
        });
    if !open || ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape)) {
        game.controls_open = false;
    }
}

fn form_name(form: crate::universe::species::FloraForm) -> &'static str {
    use crate::universe::species::FloraForm as F;
    match form {
        F::Canopy => "copa",
        F::Spire => "cone",
        F::Umbrella => "guarda-chuva",
        F::Rosette => "roseta",
        F::Fungus => "fungo",
        F::Flower => "flor",
    }
}

/// Who is here with the player: health, distance and connection.
fn friends(ctx: &egui::Context, game: &Game, routes: &[(String, Option<(u32, bool)>)]) {
    use egui::{Color32, RichText};
    egui::Area::new(egui::Id::new("friends")).anchor(egui::Align2::RIGHT_CENTER, [-10.0, 0.0]).interactable(false).show(ctx, |ui| {
        egui::Frame::none().fill(Color32::from_black_alpha(130)).rounding(6.0).inner_margin(8.0).show(ui, |ui| {
            ui.small("Amigos (Tab)");
            for peer in &game.party.peers {
                let there = match peer.pose {
                    None => "chegando".to_owned(),
                    Some(p) if p.planet != game.planet.seed => game.navigation.planets().iter().position(|b| b.seed == p.planet).map_or("outro sistema".into(), |i| game.navigation.body_label(i)),
                    Some(_) => match peer.at.distance(game.position()) {
                        d if d < 1000.0 => format!("{d:.0} m"),
                        d => format!("{:.0} km", d / 1000.0),
                    },
                };
                ui.label(RichText::new(&peer.name).strong());
                let health = peer.pose.map_or(0.0, |p| (p.health / 100.0).clamp(0.0, 1.0));
                let (bar, _) = ui.allocate_exact_size(egui::vec2(96.0, 5.0), egui::Sense::hover());
                ui.painter().rect_filled(bar, 2.0, Color32::from_gray(50));
                let full = egui::Rect::from_min_size(bar.min, egui::vec2(bar.width() * health, bar.height()));
                ui.painter().rect_filled(full, 2.0, if health > 0.35 { Color32::from_rgb(110, 210, 130) } else { Color32::from_rgb(235, 100, 80) });
                let ping = routes.iter().find(|r| r.0 == peer.name).and_then(|r| r.1).map_or(String::new(), |(ms, _)| format!(" · {ms} ms"));
                ui.small(format!("{there}{ping}"));
            }
        });
    });
}

/// The mothership depot: send cargo up from anywhere (battery cost on a
/// planet), take it back out aboard.
fn depot_panel(
    ui: &mut egui::Ui,
    game: &mut Game,
    icons: &std::collections::HashMap<u16, egui::TextureHandle>,
    message: &mut String,
    search: &mut String,
) {
    use crate::inventory::{PACK_SLOTS, SAMPLES};
    let aboard = game.mode == Mode::Mothership;
    ui.label(format!(
        "Depósito da Lázaro-09 · {} / {} unidades{}",
        game.depot.total(),
        crate::depot::CAPACITY,
        if aboard { " · a bordo: transferência livre" } else { "" }
    ));
    let mut send = |ui: &mut egui::Ui, label: &str, slots: std::ops::Range<usize>, game: &mut Game| {
        let kg = crate::depot::Depot::mass_of(&game.inventory, slots.clone());
        let cost = if aboard { 0.0 } else { crate::depot::send_cost(kg) };
        let tip = if aboard {
            format!("{kg:.1} kg · sem custo a bordo")
        } else {
            format!("{kg:.1} kg · custa {cost:.0}% de bateria (reserva mínima {:.0}%)", crate::depot::BATTERY_RESERVE)
        };
        if ui.add_enabled(kg > 0.0, egui::Button::new(label)).on_hover_text(tip).clicked() {
            match game.send_to_depot(slots) {
                Ok(n) => {
                    *message = format!("{n} unidades enviadas ao depósito.");
                    game.sounds.push(crate::audio::Sfx::Confirm);
                }
                Err(why) => {
                    *message = why;
                    game.sounds.push(crate::audio::Sfx::Cancel);
                }
            }
        }
    };
    ui.horizontal(|ui| {
        send(ui, "Enviar estojo de amostras", SAMPLES, game);
        send(ui, "Enviar mochila (sem hotbar)", 9..PACK_SLOTS, game);
    });
    if !message.is_empty() {
        ui.small(message.as_str());
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(search).hint_text("Buscar no depósito…").desired_width(220.0));
        ui.small(if aboard {
            "Clique: retirar uma pilha · direito: retirar 1"
        } else {
            "Retirar só a bordo da nave-mãe."
        });
    });
    let query = crate::items::fold(search.trim());
    let listed: Vec<(u16, u32)> = game.depot.items.iter().map(|(id, n)| (*id, *n)).collect();
    if listed.is_empty() {
        ui.label("O depósito está vazio.");
        return;
    }
    egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (id, count) in listed {
                let name = crate::items::definition(id).map_or(String::new(), |d| d.name);
                if !query.is_empty() && !crate::items::fold(&name).contains(&query) {
                    continue;
                }
                let response = ui
                    .add_enabled(aboard, item_button(&mut game.sounds, icons, id, 30.0, format!("{count}× {name}")))
                    .on_hover_text(name.clone())
                    .on_disabled_hover_text(format!("{name}
Retire a bordo da nave-mãe."));
                let amount = if response.clicked() {
                    u32::from(crate::items::max_stack(id))
                } else if response.secondary_clicked() {
                    1
                } else {
                    0
                };
                if amount > 0 {
                    let taken = game.depot.withdraw(&mut game.inventory, id, amount);
                    *message = if taken > 0 {
                        format!("{taken}× {name} retirado.")
                    } else {
                        "Mochila cheia ou pesada demais.".into()
                    };
                    game.sounds.push(if taken > 0 { crate::audio::Sfx::Pickup } else { crate::audio::Sfx::Cancel });
                }
            }
        });
    });
}

/// The sample case: elements, printed components and complex materials in
/// their own 81 slots (stacks of 256), outside the 36-slot backpack.
fn samples_panel(
    ui: &mut egui::Ui,
    game: &mut Game,
    icons: &std::collections::HashMap<u16, egui::TextureHandle>,
    move_from: &mut Option<usize>,
) {
    use crate::inventory::{PACK_SLOTS, SAMPLES, SAMPLE_SLOTS};
    let used = game.inventory.slots[SAMPLES].iter().filter(|s| s.count > 0).count();
    ui.horizontal(|ui| {
        ui.label(format!("Estojo de amostras · {used}/{SAMPLE_SLOTS} espaços · pilhas de {}", crate::items::SAMPLE_STACK));
        if ui.button("Guardar amostras da mochila").on_hover_text("Move elementos, componentes e materiais da mochila e da hotbar para o estojo.").clicked() {
            let moved = game.inventory.stow_samples();
            game.sounds.push(if moved > 0 { crate::audio::Sfx::Confirm } else { crate::audio::Sfx::Cancel });
            *move_from = None;
        }
        if ui.button("Organizar").clicked() {
            game.inventory.organize_samples();
            game.sounds.push(crate::audio::Sfx::Confirm);
            *move_from = None;
        }
    });
    ui.small("Elementos, componentes impressos e materiais complexos vão direto para cá. Shift+clique tira para a mochila.");
    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
        egui::Grid::new("sample_slots").num_columns(9).spacing([4.0, 4.0]).show(ui, |ui| {
            for i in SAMPLES {
                let s = game.inventory.slots[i];
                let label = if s.count == 0 { " - ".into() } else { s.count.to_string() };
                let shown = if s.count == 0 { 0 } else { s.id };
                let response = ui
                    .add_sized([68.0, 42.0], item_button(&mut game.sounds, icons, shown, 32.0, label).selected(*move_from == Some(i)))
                    .on_hover_text(crate::items::tooltip(s));
                if response.clicked() {
                    game.sounds.push(crate::audio::Sfx::Click);
                    if ui.input(|input| input.modifiers.shift) {
                        game.inventory.quick_move(i);
                        *move_from = None;
                    } else if let Some(from) = move_from.take() {
                        game.inventory.move_stack(from, i);
                    } else if s.count > 0 {
                        *move_from = Some(i);
                    }
                }
                if response.secondary_clicked() {
                    *move_from = game.inventory.split_stack(i);
                }
                if (i - PACK_SLOTS) % 9 == 8 {
                    ui.end_row();
                }
            }
        });
    });
}

/// Dose (mSv) at which accumulated radiation starts to hurt (see
/// `Environment::tick`).
const DOSE_HARM_MSV: f64 = 300.0;

/// Rasterizes the alphabet once per text scale: a glyph first seen in play
/// re-uploaded the font atlas in the middle of a frame.
fn warm_glyphs(ctx: &egui::Context) {
    let id = egui::Id::new("warm_glyphs");
    let scale = ctx.pixels_per_point();
    if ctx.data(|d| d.get_temp(id)) == Some(scale) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(id, scale));
    let text: String = (' '..='ÿ').chain("₀₁₂₃₄₅₆₇₈₉–—·•…«»“”≥≤×→←↑↓↗↘↙↖▲▼◆●◈✚✔★♥".chars()).filter(|c| !c.is_control()).collect();
    let fonts: Vec<egui::FontId> = ctx.style().text_styles.values().cloned().collect();
    for font in fonts {
        ctx.fonts(|f| f.layout_no_wrap(text.clone(), font, egui::Color32::WHITE));
    }
}

/// True for `seconds` after `value` last changed (and when first seen), so
/// a panel appears with news and then leaves the screen alone.
fn news(ctx: &egui::Context, id: &str, value: impl std::hash::Hash, seconds: f64) -> bool {
    use std::hash::Hasher;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    let (hash, now, id) = (hasher.finish(), ctx.input(|i| i.time), egui::Id::new(("news", id)));
    ctx.data_mut(|d| {
        let seen = d.get_temp_mut_or(id, (hash, now));
        if seen.0 != hash {
            *seen = (hash, now);
        }
        now - seen.1 < seconds
    })
}

/// Compact suit telemetry, bottom-left: outside temperature, dose and each
/// planet hazard against the worn protection. Uncovered hazards get a ▲ and a
/// red tint, so the warning does not rely on colour alone.
fn suit_telemetry(ctx: &egui::Context, game: &Game) {
    let env = &game.environment;
    let mark = crate::equipment::suit_mark(game.inventory.suit[1]);
    let gap = env.hazard_gap();
    let danger = gap.iter().any(|g| *g > 0) || env.dose_msv >= DOSE_HARM_MSV * 0.6;
    let state = (env.hazards, mark, (env.temperature_k / 10.0) as i32, (env.dose_msv / 25.0) as i32);
    if !danger && !game.full_hud && !news(ctx, "telemetry", state, 10.0) {
        return;
    }
    let celsius = env.temperature_k - 273.15;
    let dose_color = match env.dose_msv {
        d if d >= DOSE_HARM_MSV => super::bad(),
        d if d >= DOSE_HARM_MSV * 0.6 => super::AMBER,
        _ => egui::Color32::from_gray(205),
    };
    egui::Area::new(egui::Id::new("suit_telemetry"))
        .anchor(egui::Align2::LEFT_BOTTOM, [14.0, -14.0])
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(egui::Color32::from_rgba_unmultiplied(8, 16, 24, 200))
                .rounding(8.0)
                .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let suit = mark.map_or("SEM TRAJE".to_string(), |m| format!("TRAJE MARK {m}"));
                        ui.label(egui::RichText::new(suit).small().strong().color(egui::Color32::from_rgb(130, 210, 235)));
                        ui.label(egui::RichText::new(format!("{celsius:.0} °C")).small().color(egui::Color32::from_gray(205)));
                        ui.label(egui::RichText::new(format!("dose {:.0}/{DOSE_HARM_MSV:.0} mSv", env.dose_msv)).small().color(dose_color));
                    });
                    // Aboard, the ship's own life support shares the telemetry
                    // strip so the ZPE state is visible while walking the hull.
                    if game.mode == Mode::Mothership {
                        let ship = &game.ship_systems;
                        let color = if ship.powered() {
                            super::good()
                        } else {
                            super::bad()
                        };
                        ui.label(
                            egui::RichText::new(format!("NAVE · {}", ship.label()))
                                .small()
                                .color(color),
                        );
                    }
                    if env.hazards.iter().all(|h| *h == 0) {
                        ui.label(egui::RichText::new("Ambiente sem perigos de traje").small().color(super::good()));
                        return;
                    }
                    ui.horizontal(|ui| {
                        for (i, name) in crate::equipment::HAZARDS.iter().enumerate() {
                            let level = env.hazards[i];
                            if level == 0 {
                                continue;
                            }
                            let have = env.suit.protection[i];
                            let (mark, color) = if gap[i] > 0 {
                                ("▲ ", super::bad())
                            } else {
                                ("", super::good())
                            };
                            // "level/protection": above the suit's protection the damage grows gradually.
                            ui.label(egui::RichText::new(format!("{mark}{name} {level}/{have}")).small().color(color));
                        }
                    });
                });
        });
}

/// The cave as the last echo heard it: faint where the eye sees it too,
/// violet where it is behind the rock.
fn echo_overlay(ctx: &egui::Context, walls: &[([f32; 2], f32, f32, bool)], life: &[([f32; 2], f32, f32, String)]) {
    if walls.is_empty() && life.is_empty() {
        return;
    }
    let screen = ctx.screen_rect();
    let spot = |at: &[f32; 2]| egui::pos2(screen.center().x + at[0] * screen.width() * 0.5, screen.center().y - at[1] * screen.height() * 0.5);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("echo")));
    let mut dots = egui::Mesh::default();
    for (at, far, glow, unseen) in walls {
        // Half a metre of wall, nearer ones brighter.
        let near = 1.0 - (far / 60.0).min(0.75);
        let color = if *unseen { egui::Color32::from_rgba_unmultiplied(196, 110, 255, (glow * near * 190.0) as u8) } else { egui::Color32::from_rgba_unmultiplied(130, 235, 255, (glow * near * 90.0) as u8) };
        let side = (0.45 * screen.height() / far.max(1.0)).clamp(3.0, 26.0);
        dots.add_colored_rect(egui::Rect::from_center_size(spot(at), egui::Vec2::splat(if *unseen { side } else { side * 0.4 })), color);
    }
    painter.add(dots);
    let mut names: Vec<egui::Pos2> = Vec::new();
    for (at, far, glow, name) in life {
        let color = egui::Color32::from_rgba_unmultiplied(255, 190, 90, (glow * 255.0) as u8);
        painter.circle_stroke(spot(at), (60.0 / far.max(1.0)).clamp(5.0, 22.0), (2.0, color));
        // A herd is one crowd of circles, but only one name can be read there.
        let under = spot(at) + egui::vec2(0.0, 24.0);
        if names.iter().any(|n| (n.x - under.x).abs() < 110.0 && (n.y - under.y).abs() < 14.0) {
            continue;
        }
        names.push(under);
        painter.text(under, egui::Align2::CENTER_CENTER, format!("{name} · {far:.0} m"), egui::FontId::proportional(12.0), color);
    }
}

fn progress_panel(ui: &mut egui::Ui, game: &mut Game) {
    ui.strong(format!(
        "Expedições de campo: {}/{}",
        game.progress
            .surveyed_planets
            .len()
            .min(crate::progression::MAX_EXPEDITIONS),
        crate::progression::MAX_EXPEDITIONS
    ));
    ui.small("Explore a pé por 2 minutos em cada planeta distinto: +50 XP e +2 kg de carga por expedição (até +16 kg). Não conta no criativo.");
    if game.progress.survey_planet == Some(game.planet.seed)
        && !game.progress.surveyed_planets.contains(&game.planet.seed)
    {
        ui.add(
            egui::ProgressBar::new((game.progress.survey_seconds / 120.0) as f32)
                .text("Pesquisa de campo"),
        );
    }
    let biomes = game.progress.surveyed_biomes.len();
    let bat_bonus = ((1.0 - game.progress.research_battery_factor()) * 100.0).round();
    ui.small(format!(
        "Biomas catalogados: {biomes} · bateria -{bat_bonus:.0}% · scanner {} m",
        game.progress.scanner_depth()
    ));
    ui.separator();
    let (camp_title, _, camp_dir) = crate::campaign::status(&game.progress, game.has_star_core());
    ui.colored_label(super::AMBER, egui::RichText::new(camp_title).strong());
    ui.small(format!(
        "Planetas com ruínas: {}/5 · Arquivos: {}/18 (tecla K)",
        game.progress.ruin_planets.len(),
        game.progress.archives.len()
    ));
    ui.small(camp_dir);
    ui.separator();
    let (stage, action) = game.guidance();
    ui.strong(format!("Próxima etapa: {stage}"));
    ui.label(action);
    ui.separator();
    ui.label(format!(
        "Nível {} · {} XP · {} ponto(s)",
        game.progress.level(),
        game.progress.xp,
        game.progress.points()
    ));
    for (index, (name, effect)) in crate::progression::PERKS.iter().enumerate() {
        let text = format!(
            "{name} {}/{}",
            game.progress.perks[index],
            crate::progression::MAX_RANK
        );
        if ui
            .add_enabled(
                game.progress.points() > 0
                    && game.progress.perks[index] < crate::progression::MAX_RANK,
                egui::Button::new(text),
            )
            .on_hover_text(*effect)
            .clicked()
        {
            game.sounds.push(crate::audio::Sfx::Confirm);
            game.buy_perk(index);
        }
    }
    for (index, name) in crate::progression::EFFECTS.iter().enumerate() {
        if game.progress.effects[index] > 0.0 {
            ui.small(format!("{name}: {:.0} s", game.progress.effects[index]));
        }
    }
    let done = (0..crate::progression::GOALS.len())
        .filter(|i| game.progress.goals & (1 << i) != 0)
        .count();
    egui::CollapsingHeader::new(format!(
        "Objetivos {done}/{}",
        crate::progression::GOALS.len()
    ))
    .show(ui, |ui| {
        for (index, (name, _)) in crate::progression::GOALS.iter().enumerate() {
            ui.small(format!(
                "{} {name}",
                if game.progress.goals & (1 << index) != 0 {
                    "[x]"
                } else {
                    "[ ]"
                }
            ));
        }
    });
}

/// Button with the item's 3D thumbnail when it has one.
fn item_button(
    _sounds: &mut Vec<crate::audio::Sfx>,
    icons: &std::collections::HashMap<u16, egui::TextureHandle>,
    id: u16,
    size: f32,
    text: String,
) -> egui::Button<'static> {
    match icons.get(&id) {
        Some(texture) => egui::Button::image_and_text(
            egui::Image::new((texture.id(), egui::vec2(size, size))),
            text,
        ),
        None => egui::Button::new(text),
    }
}

impl HudUi {
    pub fn new(
        window: &winit::window::Window,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Self {
        let ctx = super::ui_context();
        ctx.style_mut(|style| {
            style.spacing.item_spacing = egui::vec2(8.0, 7.0);
            style.spacing.button_padding = egui::vec2(10.0, 7.0);
        });
        let state = egui_winit::State::new(ctx.clone(), egui::ViewportId::ROOT, window, None, None);
        let renderer = egui_wgpu::Renderer::new(device, format, None, 1);
        Self {
            minimap: super::minimap::Minimap::new(),
            atlas: super::atlas_ui::AtlasView::new(),
            demiurge: super::demiurge_ui::DemiurgeUi::new(),
            ctx,
            state,
            renderer,
            commands: Vec::new(),
            name_tags: Vec::new(),
            echo_walls: Vec::new(),
            echo_life: Vec::new(),
            players: Vec::new(),
            creative: super::creative_ui::CreativeUi::new(),
            builder_radius: 6.0,
            builder_height: 8.0,
            recipe_search: String::new(),
            recipe_category: 0,
            only_craftable: false,
            recipe_focus: None,
            chain: Default::default(),
            goal: Default::default(),
            move_from: None,
            inventory_tab: InventoryTab::Pack,
            depot_message: String::new(),
            depot_search: String::new(),
            last_station: None,
            icons: Default::default(),
            look: None,
            chunk_load: (0, 0),
        }
    }

    pub fn set_icons(&mut self, images: std::collections::HashMap<u16, egui::ColorImage>) {
        self.icons = images
            .into_iter()
            .map(|(id, image)| {
                let name = format!("item-icon-{id}");
                (
                    id,
                    self.ctx
                        .load_texture(name, image, egui::TextureOptions::NEAREST),
                )
            })
            .collect();
    }

    pub fn on_event(&mut self, window: &winit::window::Window, event: &WindowEvent) -> bool {
        self.state.on_window_event(window, event).consumed
    }

    pub fn drain_commands(&mut self) -> Vec<HudCommand> {
        std::mem::take(&mut self.commands)
    }

    /// Diagnostics only: selects an inventory tab by name.
    pub fn select_tab(&mut self, name: &str) {
        if let Some(view) = name.strip_prefix("itens") {
            self.creative.open(view);
        }
        self.inventory_tab = match name {
            "craft" => InventoryTab::Craft,
            "suit" => InventoryTab::Suit,
            "samples" => InventoryTab::Samples,
            "depot" => InventoryTab::Depot,
            "expedition" => InventoryTab::Expedition,
            _ => InventoryTab::Pack,
        };
    }

    pub fn wants_keyboard(&self) -> bool {
        self.ctx.wants_keyboard_input()
    }

    /// Paint the dock prompt; only when the small ship is in vacuum orbit.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        target_size: [u32; 2],
        window: &winit::window::Window,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        game: &mut Game,
        show_crosshair: bool,
    ) {
        let visible = game.mode == Mode::Ship
            && game.flight_phase == crate::game::FlightPhase::Vacuum
            && game
                .mothership
                .as_ref()
                .is_some_and(|g| game.ship.distance(g.hull_center()) <= 150.0)
            && game.transfer.is_none();
        let probe = std::time::Instant::now();
        let mut minimap_ms = 0.0;
        self.ctx.set_zoom_factor(game.ui_scale);
        let raw_input = self.state.take_egui_input(window);
        let ctx = self.ctx.clone();
        let full_output = self.ctx.run(raw_input, |ctx| {
            let t = std::time::Instant::now();
            warm_glyphs(ctx);
            // New players start with a quiet screen: the minimap arrives
            // with the furnace (see `Game::hud_stage`).
            if game.hud_stage() >= 2 {
                self.minimap.show(ctx, game);
            }
            minimap_ms = t.elapsed().as_secs_f64() * 1000.0;
            let docked = game.mode == Mode::Mothership && game.transfer.is_none();
            let ship_box = news(ctx, "aboard", docked, 15.0) && docked;
            if ship_box {
                egui::Area::new(egui::Id::new("mothership_interior_status"))
                    .anchor(egui::Align2::LEFT_TOP,[14.0,14.0]).show(ctx,|ui| {
                        egui::Frame::none().fill(egui::Color32::from_black_alpha(190)).inner_margin(10.0).show(ui,|ui| {
                            ui.label(egui::RichText::new(format!("NAVE-MÃE · ÓRBITA ESTÁVEL · {:.0} km",game.altitude()/1000.0)).color(egui::Color32::from_rgb(130,210,235)));
                            ui.small(game.keymap.prompt("mapa (M) · embarcar e descer (F)"));
                            ui.small(format!("Ano {:.0} · {:.0} anos após a Guerra no Céu", crate::travel::START_YEAR + game.progress.years, crate::travel::START_YEAR + game.progress.years - 5700.0));
                        });
                    });
            }
            // Vesper, the capsule A.I.: one typed line at a time, top centre.
            if let Some((text, mood)) = game.vesper.visible_text() {
                use crate::vesper::Mood;
                let blink = (game.environment.time_s * 4.0).sin() > 0.0;
                let (accent, label) = match mood {
                    Mood::Info => (egui::Color32::from_rgb(110, 210, 225), "VESPER"),
                    Mood::Warn => (egui::Color32::from_rgb(255, 184, 64), "VESPER · AVISO"),
                    Mood::Alert if blink => (super::bad(), "VESPER · ALERTA"),
                    Mood::Alert => (egui::Color32::from_rgb(170, 50, 45), "VESPER · ALERTA"),
                };
                let compass = if compass_shown(game) { 42.0 } else { 0.0 };
                let vesper_y = if game.transfer.is_some() || game.ssto_recall.is_some() {
                    128.0
                } else if game.ssto_orbiting {
                    64.0
                } else {
                    20.0 + compass
                };
                egui::Area::new("vesper".into())
                    .anchor(egui::Align2::CENTER_TOP, [0.0, vesper_y])
                    .interactable(false)
                    .show(ctx, |ui| {
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgba_unmultiplied(8, 16, 22, 225))
                            .stroke(egui::Stroke::new(1.5_f32, accent))
                            .rounding(12.0)
                            .inner_margin(egui::Margin::symmetric(14.0, 9.0))
                            .show(ui, |ui| {
                                // Fixed width: the box must not grow letter by
                                // letter while the line is being typed.
                                let width=(ctx.screen_rect().width()*0.40).clamp(280.0,520.0);
                                ui.set_min_width(width);
                                ui.set_max_width(width);
                                ui.horizontal_top(|ui| {
                                    vesper_portrait(ui, &game.bat, accent);
                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            ui.colored_label(accent, egui::RichText::new(label).strong().small());
                                            ui.small("/ CANAL DO TRAJE");
                                        });
                                        ui.label(egui::RichText::new(game.keymap.prompt(text)).color(egui::Color32::from_rgb(225, 235, 240)));
                                        ui.small(egui::RichText::new(game.keymap.prompt("repetir objetivo (J) · Shift+J silenciar")).color(egui::Color32::from_gray(130)));
                                    });
                                });
                            });
                    });
            }
            egui::Area::new("hotbar".into()).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -10.0]).show(ctx, |ui| {
                egui::Frame::none().fill(egui::Color32::from_rgba_unmultiplied(8,16,24,235))
                    .stroke(egui::Stroke::new(1.0_f32,egui::Color32::from_rgb(50,102,120)))
                    .rounding(12.0).inner_margin(10.0).show(ui, |ui| {
                    // Held food previews its gain on the bars it will fill.
                    let held = game.inventory.slots[game.inventory.selected];
                    let food = (held.count > 0).then(|| crate::tools::nutrition(held.id)).flatten().unwrap_or(0.0);
                    let heal = (held.count > 0).then(|| crate::cuisine::dish(held.id).map(|d| d.healing)).flatten().unwrap_or(0.0);
                    let always = game.full_hud || game.hud_stage() < 2;
                    ui.horizontal(|ui| {
                        for (name,value,color,gain) in [
                            ("VIDA",game.health,super::bad(),heal),
                            ("O₂",game.environment.oxygen,egui::Color32::from_rgb(105,209,231),0.0),
                            ("ENERGIA",game.environment.battery,egui::Color32::from_rgb(234,190,92),0.0),
                            ("ALIMENTO",game.hunger,super::good(),food),
                        ] {
                            let gain = gain.min(100.0 - value).max(0.0);
                            // A full, steady bar is not news: it shows when low or on every tenth lost.
                            if !(news(ctx, name, (value / 10.0) as i32, 6.0) || always || value < 50.0 || gain >= 0.5) {
                                continue;
                            }
                            // Health that is coming back says so: the player can
                            // see that eating enough is what heals.
                            let regen = name == "VIDA" && value < 100.0 && value > 0.0
                                && game.hunger >= crate::simulation::nutrition::REGEN_HUNGER;
                            let text = if gain >= 0.5 { format!("{name} {value:.0} (+{gain:.0})") }
                                else if regen { format!("{name} {value:.0} ♥ regenerando") }
                                else { format!("{name} {value:.0}") };
                            let bar = ui.add(egui::ProgressBar::new((value/100.0).clamp(0.0,1.0) as f32)
                                .desired_width(140.0).desired_height(15.0).fill(color));
                            // White over a bright bar did not read; the dark
                            // edge works on the full and on the empty part.
                            for (dx, dy, ink) in [(-1.0, 0.0, 0), (1.0, 0.0, 0), (0.0, -1.0, 0), (0.0, 1.0, 0), (0.0, 0.0, 255)] {
                                ui.painter().text(bar.rect.left_center() + egui::vec2(8.0 + dx, dy), egui::Align2::LEFT_CENTER, &text,
                                    egui::FontId::proportional(12.0), egui::Color32::from_gray(ink));
                            }
                            if gain >= 0.5 {
                                let r = bar.rect;
                                let from = r.left() + r.width() * (value / 100.0).clamp(0.0, 1.0) as f32;
                                let to = r.left() + r.width() * ((value + gain) / 100.0).clamp(0.0, 1.0) as f32;
                                let pulse = 0.35 + 0.25 * (ui.input(|i| i.time) * 4.0).sin().abs() as f32;
                                ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(from, r.top()), egui::pos2(to, r.bottom())),
                                    2.0, color.gamma_multiply(pulse));
                                ui.ctx().request_repaint();
                            }
                        }
                    });
                    let held = game.inventory.slots[game.inventory.selected];
                    let heavy = game.inventory.weight_kg() > game.inventory.capacity_kg * 0.85;
                    if always || heavy || news(ctx, "held", (game.inventory.selected, held.id), 3.0) {
                        let mut name = crate::items::definition(held.id).filter(|_| held.count > 0).map_or("Mão vazia".into(), |i| i.name);
                        if let Some(tool) = game.inventory.selected_tool() {
                            name += &format!(" {}/{}", tool.durability - held.wear, tool.durability);
                        }
                        ui.horizontal(|ui| {
                            ui.colored_label(egui::Color32::from_rgb(205,230,236),name);
                            ui.small(format!("· {:.1}/{:.0} kg",game.inventory.weight_kg(),game.inventory.capacity_kg));
                            if always {
                                ui.small(game.keymap.prompt("· mochila (E) · mapa (M) · arquivos (K) · Esc menu"));
                            }
                        });
                    }
                    if let Some(why) = game.slowed() {
                        ui.label(egui::RichText::new(format!("▼ {why}")).small().color(super::AMBER));
                    }
                    ui.horizontal(|ui| {
                        for i in 0..9 {
                            let stack = game.inventory.slots[i];
                            let item = crate::items::definition(stack.id);
                            let text = if stack.count == 0 { format!("{}\n -", i+1) }
                                else if game.inventory.creative { (i+1).to_string() }
                                else { format!("{}\n{}", i+1, stack.count) };
                            let shown = if stack.count == 0 { 0 } else { stack.id };
                            let button = ui.add_sized([66.0, 46.0], item_button(&mut game.sounds, &self.icons, shown, 34.0, text).selected(i == game.inventory.selected));
                            let mut hint = item.map_or("Vazio".into(), |d| d.name);
                            if game.inventory.creative && stack.count > 0 {
                                hint += &format!("\n{}\nBotão direito: esvaziar", super::creative_ui::whereabouts(stack.id).unwrap_or_default());
                                if button.secondary_clicked() { game.inventory.slots[i] = Default::default(); }
                            }
                            if button.on_hover_text(hint).clicked() { game.inventory.selected = i; game.sounds.push(crate::audio::Sfx::Click); }
                        }
                    });
                });
            });
            if game.journal_open {
                let mut open = true;
                egui::Window::new("Dossiê Lázaro-09 · Campanha & Arquivos (K)")
                    .open(&mut open)
                    .default_width(620.0)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        egui::ScrollArea::vertical().id_source("dossier").max_height(ctx.screen_rect().height() - 110.0).show(ui, |ui| {
                        let (camp_title, camp_summary, camp_dir) =
                            crate::campaign::status(&game.progress, game.has_star_core());
                        ui.colored_label(super::AMBER, egui::RichText::new(camp_title).heading());
                        ui.label(camp_summary);
                        ui.colored_label(
                            egui::Color32::from_rgb(120, 215, 235),
                            format!("Diretriz: {camp_dir}"),
                        );
                        ui.small(format!(
                            "Planetas com ruínas investigadas: {}/5  ·  Arquivos da Guerra no Céu: {}/18  ·  Ano {:.0}",
                            game.progress.ruin_planets.len(),
                            game.progress.archives.len(),
                            crate::travel::START_YEAR + game.progress.years
                        ));
                        ui.separator();
                        let memory = &game.progress.memory;
                        egui::CollapsingHeader::new(format!("Memória do universo · {} registro(s)", memory.chronicle.len())).default_open(false).show(ui, |ui| {
                            ui.label(format!("Lá fora passaram {:.0} anos · a bordo, {:.1}.", game.progress.years, memory.ship_years));
                            egui::ScrollArea::vertical().id_source("chronicle_scroll").max_height(200.0).min_scrolled_height(200.0).show(ui, |ui| {
                                if memory.chronicle.is_empty() {
                                    ui.small("Nada escrito ainda. Pousos, partidas, extinções e retornos ficam registrados aqui.");
                                }
                                for e in memory.chronicle.iter().rev() {
                                    let here = if e.planet == game.planet.seed { " · este mundo" } else { "" };
                                    ui.small(format!("Ano {:.0}{here} · {}", e.year, e.text));
                                }
                            });
                        });
                        if !game.vesper.said.is_empty() {
                            egui::CollapsingHeader::new("O que Vesper disse").default_open(false).show(ui, |ui| {
                                egui::ScrollArea::vertical().id_source("vesper_said").max_height(180.0).min_scrolled_height(180.0).show(ui, |ui| {
                                    for (at, mood, text) in game.vesper.said.iter().rev() {
                                        let ago = ((game.vesper.now() - at) / 60.0) as u32;
                                        let when = if ago == 0 { "agora há pouco".to_owned() } else { format!("há {ago} min") };
                                        use crate::vesper::Mood;
                                        let mark = match mood { Mood::Info => "", Mood::Warn => "▲ ", Mood::Alert => "▲▲ " };
                                        ui.small(format!("{mark}{when} · {text}"));
                                    }
                                });
                            });
                        }
                        super::relativity_ui::dossier(ui, game);
                        let seed = game.planet.seed;
                        if crate::universe::formation::v9(seed) && crate::universe::ecology::biosphere(seed) {
                            ui.separator();
                            egui::CollapsingHeader::new("Fauna deste mundo").default_open(false).show(ui, |ui| {
                                use crate::universe::species::BodyPlan as B;
                                match crate::universe::seed_world::founder(seed) {
                                    Some(founder) => {
                                        ui.colored_label(super::AMBER, format!("Mundo-semente · linhagem fundadora: {}", founder.name()));
                                        ui.label(founder.story());
                                        for (niche, body) in [
                                            ("Pastadores", B::Grazer),
                                            ("Planadores", B::Glider),
                                            ("Saltadores", B::Hopper),
                                            ("Predadores", B::Predator),
                                            ("Encouraçados", B::Herptile),
                                            ("Nadadores", B::Swimmer),
                                        ] {
                                            if let Some(t) = founder.taxon(body) {
                                                let note = if t.adaptation.is_empty() { t.ancestor } else { t.adaptation };
                                                ui.small(format!("{niche}: {} ({}) · {note}", t.genus, t.family));
                                            }
                                        }
                                        ui.small("No solo: minhocas, besouros, caracóis e aranhas vieram como companheiros do lote.");
                                    }
                                    None => {
                                        ui.colored_label(super::AMBER, "Arca da Diáspora · fauna mista");
                                        ui.label("Este mundo recebeu um banco de embriões completo: dezenas de linhagens terrestres dividem os nichos.");
                                    }
                                }
                                ui.small(egui::RichText::new(
                                    "Vesper: \"Mil anos não bastam para a evolução fazer isso sozinha. Os lotes de terraformação \
                                     pré-guerra levavam pacotes de radiação adaptativa projetada: genes de plasticidade que \
                                     aceleram a especiação até o planeta estar cheio. É o mesmo princípio do Protocolo Quimera, \
                                     só que com freio.\"",
                                ).italics().color(egui::Color32::from_rgb(120, 215, 235)));
                            });
                        }
                        if crate::universe::formation::v10(seed) {
                            ui.separator();
                            let today = (game.environment.time_s
                                / game.environment.day_period_s().max(1.0)) as i64;
                            let has_moon = game.has_moon();
                            let magnetic = crate::universe::atmosphere_v10::magnetosphere(seed) > 0.35;
                            let events = crate::universe::atlas::calendar(seed, has_moon, magnetic, today + 1, 30);
                            egui::CollapsingHeader::new("Atlas planetário · estratos, calendário e anomalia")
                                .default_open(false)
                                .show(ui, |ui| {
                                    if let Some(a) = crate::universe::anomalies::anomaly(seed) {
                                        ui.colored_label(super::AMBER, format!("Anomalia catalogada · {}", a.label()));
                                        ui.label(a.lore());
                                    }
                                    ui.label("Estratos expostos · formação, idade, profundidade, rocha");
                                    let strata = crate::universe::atlas::strata(seed, &mut game.progress.gazetteer);
                                    egui::ScrollArea::vertical().id_source("strata_scroll").max_height(150.0).min_scrolled_height(150.0).show(ui, |ui| {
                                        for s in &strata {
                                            let rock = crate::items::definition(s.block)
                                                .map_or_else(|| format!("bloco {}", s.block), |d| d.name);
                                            ui.small(format!("{} · {} Ma · {:.1} m · {}", s.name, s.age_ma, s.base_m, rock));
                                        }
                                    });
                                    let depth = (game.planet.radius_m - game.astronaut.length()).max(0.0);
                                    if let Some(s) = crate::universe::atlas::stratum_at(&strata, depth) {
                                        ui.small(format!("Estrato sob você · {} · {} Ma", s.name, s.age_ma));
                                    }
                                    ui.label("Calendário astronômico · próximos 30 dias");
                                    if events.is_empty() {
                                        ui.small("Nenhum evento previsto.");
                                    }
                                    for (day, e) in events.iter().take(8) {
                                        ui.small(format!("D+{} · {}", day - today, game.sky_label(*e)));
                                    }
                                    for line in game.sky_reading() {
                                        ui.small(line);
                                    }
                                    ui.separator();
                                    if let Some(c) = crate::universe::atmosphere_v10::composition(seed) {
                                        ui.small(format!("Atmosfera · {}", c.describe()));
                                        let optics = crate::universe::atmosphere_v10::optics(seed, game.environment.living);
                                        if !optics.is_empty() {
                                            ui.small(format!("Fenômenos ópticos · {}", optics.join(", ")));
                                        }
                                    }
                                    let dir = game.astronaut.normalize_or_zero();
                                    let day_now = game.environment.time_s / game.environment.day_period_s().max(1.0);
                                    ui.small(format!(
                                        "Estação · {} · vento {} · declinação {:.0}°",
                                        crate::universe::climate_v10::season_name(seed, dir, day_now),
                                        crate::universe::climate_v10::belt(seed, dir).label(),
                                        crate::universe::climate_v10::declination(seed, day_now).to_degrees()
                                    ));
                                    if let Some(e) = game.environment.extreme {
                                        ui.colored_label(super::AMBER, format!("Evento extremo · {}", e.label()));
                                    }
                                    if let Some(next) = events.first() {
                                        ui.small(format!("Próximo evento · {} em {} dia(s)", game.sky_label(next.1), next.0 - today));
                                    }
                                });
                        }
                        if !game.progress.wonder_ids.is_empty() || crate::universe::formation::v9(game.planet.seed) {
                            ui.separator();
                            let total = crate::universe::landmarks_v9::catalog().len();
                            egui::CollapsingHeader::new(format!(
                                "Maravilhas catalogadas · {}/{total}",
                                game.progress.wonder_ids.len()
                            ))
                            .show(ui, |ui| {
                                if game.progress.wonder_ids.is_empty() {
                                    ui.label("Nenhuma ainda. Siga o marcador ◈ na bússola quando uma estiver a menos de 600 m.");
                                }
                                egui::ScrollArea::vertical().id_source("wonders_scroll").max_height(200.0).min_scrolled_height(200.0).show(ui, |ui| {
                                    let mut seen: Vec<_> = crate::universe::landmarks_v9::catalog()
                                        .iter()
                                        .filter(|d| game.progress.wonder_ids.contains(&d.id))
                                        .collect();
                                    seen.sort_by_key(|d| d.id);
                                    for d in seen {
                                        egui::CollapsingHeader::new(format!("nº {} · {}", d.id, d.name))
                                            .id_source(("wonder", d.id))
                                            .show(ui, |ui| { ui.label(&d.text); });
                                    }
                                });
                                // Looked up again only after a walk or a find.
                                let here = game.position().normalize_or_zero();
                                let spot = (game.planet.seed, (here * 400.0).as_ivec3(), game.progress.wonder_ids.len());
                                let memory = egui::Id::new("wonders_missing");
                                let (_, left, kinds) = ui.data(|d| d.get_temp::<((u64, glam::IVec3, usize), Vec<String>, usize)>(memory)).filter(|m| m.0 == spot).unwrap_or_else(|| {
                                    let (left, kinds) = crate::universe::landmarks_v9::missing_at(&game.generator, here, &game.progress.wonder_ids);
                                    let found = (spot, left.iter().map(|d| format!("nº {} · {}", d.id, d.name)).collect(), kinds);
                                    ui.data_mut(|d| d.insert_temp(memory, found.clone()));
                                    found
                                });
                                if kinds > 0 {
                                    egui::CollapsingHeader::new(format!("Faltam nesta região · {} de {kinds}", left.len())).id_source("wonders_left").show(ui, |ui| {
                                        ui.small("Maravilhas que podem existir em terra firme de um lugar como este, das mais comuns às mais raras.");
                                        egui::ScrollArea::vertical().id_source("wonders_left_scroll").max_height(160.0).min_scrolled_height(160.0).show(ui, |ui| {
                                            for name in &left {
                                                ui.small(name);
                                            }
                                        });
                                    });
                                }
                            });
                        }
                        if crate::universe::formation::v10(game.planet.seed) {
                            ui.separator();
                            super::catalog_ui::show(ui, game);
                        }
                        if !game.progress.giants.is_empty() {
                            ui.separator();
                            egui::CollapsingHeader::new(format!("Gigantes do mar · {}", game.progress.giants.len())).default_open(true).show(ui, |ui| {
                                for g in game.progress.giants.iter().rev() {
                                    let length = f32::from(g.length_dm) / 10.0;
                                    ui.small(match &g.manner {
                                        Some(m) => format!("{} · {length:.1} m · {} · {m}{}{} · ponto fraco: {}", g.name, game.world_name(g.planet), if g.eats.is_empty() { "" } else { " · " }, g.eats, crate::simulation::leviathan::Spot::weak(g.species).label()),
                                        None => format!("Silhueta de uns {length:.0} m · {} · hábitos ainda desconhecidos", game.world_name(g.planet)),
                                    });
                                }
                            });
                        }
                        ui.separator();
                        ui.heading("Caixas-pretas recuperadas");
                        ui.small("Registros humanos encontrados em bunkers, laboratórios, silos e cidades destruídas. K abre ou fecha este dossiê.");
                        if game.progress.archives.is_empty() {
                            ui.label("Nenhum arquivo recuperado. Localize uma ruína no Scanner Orbital (M) ou rastreie abaixo e abra um cofre de caixa-preta.");
                        }
                        egui::ScrollArea::vertical().max_height(280.0).min_scrolled_height(280.0).show(ui, |ui| {
                            for (index, key) in game.progress.archives.iter().enumerate().rev() {
                                let (title, text) =
                                    crate::universe::archives::record_by_order(index, *key);
                                egui::CollapsingHeader::new(title)
                                    .id_source(*key)
                                    .show(ui, |ui| { ui.label(text); });
                            }
                        });
                        ui.separator();
                        ui.label("Busca de eco de transponder Égide / diáspora");
                        ui.small("Localiza bunkers, laboratórios, silos ou cidades destruídas nas redondezas e marca na bússola.");
                        let focus = game.position();
                        let near_ruin = crate::universe::ruins::nearest_info(
                            &game.generator,
                            game.planet.radius_m,
                            focus,
                            3,
                        );
                        let near_wonder = crate::universe::wonders::nearest_info(
                            &game.generator,
                            game.planet.radius_m,
                            focus,
                            3,
                        );
                        ui.horizontal(|ui| {
                            if ui.button("Rastrear ruína / dungeon próxima").clicked() {
                                if let Some((site, _, _)) = near_ruin {
                                    game.landing_site = Some(game.landing_marker(site));
                                    game.sounds.push(crate::audio::Sfx::Confirm);
                                }
                            }
                            if ui
                                .button("Rastrear maravilha / catedral / vila")
                                .clicked()
                            {
                                if let Some((site, _, _)) = near_wonder {
                                    game.landing_site = Some(game.landing_marker(site));
                                    game.sounds.push(crate::audio::Sfx::Confirm);
                                }
                            }
                        });
                        if let Some((site, kind, _)) = near_ruin {
                            let d = (site.normalize() * focus.length()).distance(focus);
                            ui.small(format!("Sinal Égide: {} a {:.0} m", kind.label(), d));
                        }
                        if let Some((site, kind, _)) = near_wonder {
                            let d = (site.normalize() * focus.length()).distance(focus);
                            ui.small(format!("Maravilha / Assentamento: {} a {:.0} m", kind.label(), d));
                        }
                        if crate::universe::formation::v10(seed) {
                            if let Some(zone) = crate::universe::anomalies::zone_at(seed, game.planet.radius_m, focus) {
                                ui.colored_label(super::AMBER, format!("Zona extrema · {}", zone.hazard.label()));
                            }
                            let zones = crate::universe::anomalies::zones_near(seed, game.planet.radius_m, focus, 60_000.0);
                            if !zones.is_empty() {
                                ui.small(format!("Zonas extremas próximas · {}", zones.len()));
                                for z in zones.iter().take(4) {
                                    ui.small(format!("· {} a {:.0} m", z.hazard.label(), (z.center - focus).length()));
                                }
                                if let Some(a) = crate::universe::anomalies::anomaly(seed) {
                                    ui.small(format!("Anomalia deste mundo · {} · chave {:#x}", a.label(), crate::universe::anomalies::catalogue_key(seed).unwrap_or(0)));
                                }
                            }
                            let sites = crate::universe::structures_v10::nearby_labels(&game.generator, game.planet.radius_m, focus, 8000.0);
                            if !sites.is_empty() {
                                ui.separator();
                                ui.label("Estruturas próximas (v10)");
                                for (_, label) in sites.iter().take(6) {
                                    ui.small(label);
                                }
                            }
                        }
                        if let Some(site) = game.landing_site {
                            let mark_pos = glam::DVec3::from_array(site).normalize() * focus.length();
                            ui.label(format!("Destino marcado: {:.0} m", mark_pos.distance(focus)));
                        }
                        ui.separator();
                        egui::CollapsingHeader::new("Trilha Sonora Relaxante · 20 Faixas Originais")
                            .default_open(false)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if ui
                                        .selectable_label(
                                            game.manual_track.is_none(),
                                            "Modo Automático (por bioma/catedral/espaço)",
                                        )
                                        .clicked()
                                    {
                                        game.manual_track = None;
                                    }
                                    if let Some(cur) = game.manual_track {
                                        ui.small(format!(
                                            "Tocando: {}",
                                            crate::audio::soundtrack::TRACKS[usize::from(cur)].title
                                        ));
                                    }
                                });
                                egui::ScrollArea::vertical().max_height(170.0).min_scrolled_height(170.0).show(ui, |ui| {
                                    for spec in &crate::audio::soundtrack::TRACKS {
                                        let label = format!("{}  ·  {}", spec.title, spec.mood);
                                        if ui
                                            .selectable_label(
                                                game.manual_track == Some(spec.index),
                                                label,
                                            )
                                            .clicked()
                                        {
                                            game.manual_track = Some(spec.index);
                                        }
                                    }
                                });
                            });
                        });
                    });
                game.journal_open &= open;
            }
            if game.core_open {
                core_window(ctx, game);
            }
            if game.demiurge.open {
                self.commands.extend(self.demiurge.show(ctx, game).map(HudCommand::Leap));
            }
            if let Some((book_id, mut page)) = game.open_book {
                let mut keep_open = true;
                if let Some(codex) = crate::codices::codex(book_id) {
                    page = page.min(codex.pages.len().saturating_sub(1));
                    egui::Window::new("Leitor de Códices & Escrituras da Diáspora")
                        .open(&mut keep_open)
                        .default_width(600.0)
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                        .show(ctx, |ui| {
                            ui.colored_label(super::AMBER, egui::RichText::new(codex.title).heading());
                            ui.small(codex.subtitle);
                            ui.separator();
                            egui::Frame::none()
                                .fill(egui::Color32::from_rgb(24, 22, 18))
                                .stroke(egui::Stroke::new(
                                    1.0_f32,
                                    egui::Color32::from_rgb(138, 112, 62),
                                ))
                                .rounding(8.0)
                                .inner_margin(16.0)
                                .show(ui, |ui| {
                                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                                        ui.label(
                                            egui::RichText::new(codex.pages[page])
                                                .color(egui::Color32::from_rgb(238, 228, 206)),
                                        );
                                    });
                                });
                            ui.separator();
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(page > 0, egui::Button::new("◀ Página anterior"))
                                    .clicked()
                                {
                                    page = page.saturating_sub(1);
                                    game.sounds.push(crate::audio::Sfx::Click);
                                }
                                ui.label(format!("Página {} / {}", page + 1, codex.pages.len()));
                                if ui
                                    .add_enabled(
                                        page + 1 < codex.pages.len(),
                                        egui::Button::new("Próxima página ▶"),
                                    )
                                    .clicked()
                                {
                                    page += 1;
                                    game.sounds.push(crate::audio::Sfx::Click);
                                }
                            });
                        });
                } else {
                    keep_open = false;
                }
                game.open_book = keep_open.then_some((book_id, page));
            }
            if game.inventory_open {
                // Opening a workstation shows what it is for: benches open on
                // Fabrication, chests and furnaces next to the backpack.
                if game.open_station != self.last_station {
                    self.last_station = game.open_station;
                    if let Some(station) = game.open_station.and_then(|key| game.stations.map.get(&key)) {
                        self.inventory_tab = if station.crafting > 0 { InventoryTab::Craft } else { InventoryTab::Pack };
                    }
                }
                let tier = game.crafting_tier();
                egui::Window::new("Inventário")
                    .id(egui::Id::new("inventory_main"))
                    // Explicit width and position: an auto-sized, anchored
                    // window grew past the left edge of the screen.
                    .fixed_pos(egui::pos2(
                        (ctx.screen_rect().width() - inventory_width(ctx)) * 0.5,
                        if game.open_station.is_some() { 150.0 } else { 40.0 },
                    ))
                    .min_width(inventory_width(ctx))
                    .max_width(inventory_width(ctx))
                    .max_height((ctx.screen_rect().height() - if game.open_station.is_some() { 260.0 } else { 150.0 }).max(240.0))
                    .vscroll(true)
                    .collapsible(false)
                    .resizable(false)
                    .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        for tab in InventoryTab::ALL {
                            if ui.selectable_label(self.inventory_tab == tab, if tab == InventoryTab::Pack && game.inventory.creative { "Itens" } else { tab.label() }).clicked() && self.inventory_tab != tab {
                                self.inventory_tab = tab;
                                game.sounds.push(crate::audio::Sfx::Click);
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Fechar (E / Esc)").clicked() { game.sounds.push(crate::audio::Sfx::Cancel); game.inventory_open = false; }
                            let pesado = game.inventory.heaviest().map(|(id, _, kg)| {
                                let nome = crate::items::definition(id).map_or_else(|| format!("#{id}"), |d| d.name);
                                format!(" · mais pesado: {nome} ({kg:.1} kg)")
                            }).unwrap_or_default();
                            ui.small(format!("{:.1} / {:.0} kg{pesado}", game.inventory.weight_kg(), game.inventory.capacity_kg));
                        });
                    });
                    ui.separator();
                    match self.inventory_tab {
                    InventoryTab::Pack => {
                    // An open chest needs the backpack beside it.
                    let catalog = game.inventory.creative && game.open_station.is_none();
                    if catalog {
                        self.creative.show(ui, game, &self.icons);
                        if self.creative.shows_builder() {
                            builder_panel(ui, game, &mut self.builder_radius, &mut self.builder_height);
                        }
                    }
                    if !catalog || self.creative.shows_backpack() {
                    ui.horizontal(|ui| {
                        ui.small("Shift+clique: mover rápido · direito: dividir / mover 1");
                        if ui.button("Organizar mochila").on_hover_text("Agrupa pilhas e ordena a mochila sem alterar a hotbar.").clicked() {
                            game.inventory.organize_backpack();
                            self.move_from = None;
                            game.sounds.push(crate::audio::Sfx::Confirm);
                        }
                    });
                    egui::Grid::new("inventory_slots").num_columns(9).spacing([4.0,4.0]).show(ui, |ui| {
                        for i in 0..crate::inventory::PACK_SLOTS {
                            let s = game.inventory.slots[i];
                            let label = if s.count == 0 { " - ".into() } else { s.count.to_string() };
                            let name = crate::items::tooltip(s);
                            let name = if game.advanced_tooltips && s.count > 0 { format!("{name}\nID {} · desgaste {}", s.id, s.wear) } else { name };
                            let name = if s.count > 0 { format!("{name}\nR: como fazer · U: para que serve") } else { name };
                            let shown = if s.count == 0 { 0 } else { s.id };
                            let response = ui.add_sized([68.0,42.0], item_button(&mut game.sounds, &self.icons, shown, 32.0, label).selected(self.move_from == Some(i))).on_hover_text(name);
                            if s.count > 0 && response.hovered() && !ui.ctx().wants_keyboard_input() {
                                let (how, uses) = ui.input(|input| (input.key_pressed(egui::Key::R), input.key_pressed(egui::Key::U)));
                                if how || uses {
                                    self.recipe_focus = Some((s.id, uses));
                                    self.inventory_tab = InventoryTab::Craft;
                                }
                            }
                            if response.clicked() {
                                game.sounds.push(crate::audio::Sfx::Click);
                                let station = game.open_station
                                    .and_then(|key| game.stations.map.get_mut(&key));
                                if ui.input(|input| input.modifiers.shift) && station.is_some() {
                                    if let Some(station) = station {
                                        station.quick_insert(&mut game.inventory.slots[i]);
                                    }
                                    self.move_from = None;
                                } else if ui.input(|input| input.modifiers.shift) {
                                    game.inventory.quick_move(i);
                                    self.move_from = None;
                                } else if let Some(from) = self.move_from.take() { game.inventory.move_stack(from, i); }
                                else if s.count > 0 { self.move_from = Some(i); }
                            }
                            if response.secondary_clicked() {
                                if let Some(from) = self.move_from {
                                    if from == i { self.move_from = None; }
                                    else {
                                        game.inventory.move_amount(from, i, 1);
                                        if game.inventory.slots[from].count == 0 { self.move_from = None; }
                                    }
                                } else { self.move_from = game.inventory.split_stack(i); }
                            }
                            if i % 9 == 8 { ui.end_row(); }
                        }
                    });
                    }
                    }
                    InventoryTab::Craft if game.inventory.creative => {
                        ui.label("Modo criativo: todos os itens estão na aba Itens.");
                    }
                    InventoryTab::Craft => {

                         ui.label(format!("Estação: {}", crate::crafting::tier_name(tier)));
                         if game.mode == crate::game::Mode::Mothership {
                             let stations = game.aboard_stations();
                             ui.horizontal_wrapped(|ui| {
                                 ui.small("Bancadas no casco:");
                                 let mk = game.progress.fab_core.clamp(1, 4);
                                 if ui
                                     .selectable_label(game.aboard_station.is_none(), format!("Impressora Mk {mk}"))
                                     .clicked()
                                 {
                                     game.aboard_station = None;
                                 }
                                 for code in stations {
                                     let name = crate::fabrication::station_name(code);
                                     if ui
                                         .selectable_label(game.aboard_station == Some(code), name)
                                         .clicked()
                                     {
                                         game.aboard_station = Some(code);
                                     }
                                 }
                             });
                             if game.aboard_stations().is_empty() {
                                 ui.small("Instale bancadas dentro do casco para fabricar a bordo.");
                             }
                             ui.horizontal_wrapped(|ui| {
                                 ui.small(game.ship_systems.label());
                                 let has_water = game
                                     .inventory
                                     .slots
                                     .iter()
                                     .any(|s| s.id == crate::tools::WATER && s.count > 0);
                                 if ui
                                     .add_enabled(has_water, egui::Button::new("Reabastecer água (+25)"))
                                     .on_hover_text("Consome 1 Água do inventário.")
                                     .clicked()
                                 {
                                     if let Some(slot) = game
                                         .inventory
                                         .slots
                                         .iter_mut()
                                         .find(|s| s.id == crate::tools::WATER && s.count > 0)
                                     {
                                         slot.count -= 1;
                                         if slot.count == 0 {
                                             *slot = Default::default();
                                         }
                                         game.ship_systems.water =
                                             (game.ship_systems.water + 25.0).min(100.0);
                                         game.sounds.push(crate::audio::Sfx::Confirm);
                                     }
                                 }
                                 if ui
                                     .add_enabled(
                                         game.ship_systems.energy >= 5.0,
                                         egui::Button::new("Realinhar núcleo (−5 energia)"),
                                     )
                                     .on_hover_text("Recupera 50% de alinhamento do núcleo ZPE.")
                                     .clicked()
                                 {
                                     game.ship_systems.energy -= 5.0;
                                     game.ship_systems.alignment =
                                         (game.ship_systems.alignment + 0.5).min(1.0);
                                     game.sounds.push(crate::audio::Sfx::Confirm);
                                 }
                             });
                             if !game.ship_systems.powered() {
                                 ui.colored_label(
                                     egui::Color32::from_rgb(255, 170, 80),
                                     "Núcleo ZPE sem potência: só receitas de mochila.",
                                 );
                             }
                             ui.separator();
                             ui.small("Módulos da nave");
                             ui.horizontal_wrapped(|ui| {
                                 use crate::game::ship::{self, ShipSystems};
                                 if game.ship_systems.greenhouse {
                                     ui.small("Estufa hidropônica: instalada (1 ração/150 s, consome água).");
                                 } else if ui
                                     .add_enabled(
                                         ship::has_materials(&game.inventory, &ShipSystems::GREENHOUSE_COST),
                                         egui::Button::new("Instalar estufa hidropônica"),
                                     )
                                     .on_hover_text("Produz rações a bordo enquanto houver energia e água.")
                                     .clicked()
                                     && ship::take_materials(&mut game.inventory, &ShipSystems::GREENHOUSE_COST)
                                 {
                                     game.ship_systems.greenhouse = true;
                                     game.sounds.push(crate::audio::Sfx::Confirm);
                                 }
                                 if game.ship_systems.infirmary {
                                     ui.small("Enfermaria: instalada (regenera vida a bordo).");
                                 } else if ui
                                     .add_enabled(
                                         ship::has_materials(&game.inventory, &ShipSystems::INFIRMARY_COST),
                                         egui::Button::new("Instalar enfermaria"),
                                     )
                                     .on_hover_text("Regenera vida lentamente enquanto você está a bordo.")
                                     .clicked()
                                     && ship::take_materials(&mut game.inventory, &ShipSystems::INFIRMARY_COST)
                                 {
                                     game.ship_systems.infirmary = true;
                                     game.sounds.push(crate::audio::Sfx::Confirm);
                                 }
                             });
                         }
                         if tier == 1 { ui.small("Cada bancada fabrica a sua especialidade. Componentes saem da impressora 3D da nave-mãe."); }
                         if let Some(tool) = game.inventory.selected_tool() {
                             if let Some(material) = crate::crafting::repair_material(game.inventory.slots[game.inventory.selected].id) {
                                 let mut preview = game.inventory.clone();
                                 let ready = crate::crafting::repair_selected(&mut preview, tier);
                                 if ui.add_enabled(ready, egui::Button::new("Reparar ferramenta da mão"))
                                     .on_hover_text(format!("Restaura até {} usos por {}.", tool.durability.div_ceil(4), material.describe())).clicked()
                                     && crate::crafting::repair_selected(&mut game.inventory, tier) {
                                         game.sounds.push(crate::audio::Sfx::Confirm);
                                         self.move_from = None;
                                 }
                             }
                         }
                         // One row: the list below is what the window is for.
                         ui.horizontal(|ui| {
                         ui.add(egui::TextEdit::singleline(&mut self.recipe_search).hint_text("Buscar receita ou material…").desired_width(225.0));
                         const CATEGORIES: [&str; 7] = ["Tudo", "Ferramentas", "Armas", "Traje", "Comida", "Construção", "Recursos"];
                         egui::ComboBox::from_id_source("recipe_category")
                             .selected_text(CATEGORIES[usize::from(self.recipe_category)])
                             .show_ui(ui, |ui| {
                                 for (index, name) in CATEGORIES.iter().enumerate() {
                                     ui.selectable_value(&mut self.recipe_category, index as u8, *name);
                                 }
                             });
                        ui.checkbox(&mut self.only_craftable, "Somente disponíveis").on_hover_text("Shift+clique numa receita: fabricar até 64 lotes, enquanto couber.");
                         });
                        let query = crate::items::fold(self.recipe_search.trim());
                        if let Some((id, uses)) = self.recipe_focus {
                            let item = crate::items::definition(id).map_or_else(|| format!("#{id}"), |d| d.name);
                            let count = crate::crafting::all_recipes().filter(|r| crate::crafting::focus_matches(r, id, uses)).count();
                            ui.horizontal(|ui| {
                                ui.colored_label(super::AMBER, format!("{} {item} ({count})", if uses { "Para que serve:" } else { "Como fazer:" }));
                                if ui.small_button(if uses { "ver como fazer" } else { "ver para que serve" }).clicked() {
                                    self.recipe_focus = Some((id, !uses));
                                }
                                if ui.small_button("× limpar").clicked() { self.recipe_focus = None; }
                            });
                            if !uses {
                                if let Some(next) = self.chain.show(ui, game, id, tier) {
                                    self.recipe_focus = Some((next, false));
                                }
                            }
                            if count == 0 {
                                ui.small(if uses { "Nenhuma receita usa este item." } else { "Não se fabrica: coleta, mineração, troca ou achado." });
                            }
                        }
                        let focus = self.recipe_focus;
                        ready_to_craft(ui, game, tier, &self.icons);
                        egui::ScrollArea::vertical().max_height(470.0).show(ui, |ui| {
                             for recipe in crate::crafting::all_recipes() {
                                if let Some((id, uses)) = focus {
                                    if !crate::crafting::focus_matches(recipe, id, uses) { continue; }
                                } else if self.recipe_category != 0 && crate::crafting::category(recipe.result) != self.recipe_category { continue; }
                                let name = crate::items::definition(recipe.result).map_or(String::new(), |d| d.name);
                                let ready = crate::crafting::can_craft(&game.inventory, recipe, tier);
                                let needs = recipe.ingredients.iter().map(|i| i.describe()).collect::<Vec<_>>().join(" + ");
                                if focus.is_none() && self.only_craftable && !ready { continue; }
                                if focus.is_none() && !query.is_empty() && !crate::items::fold(&format!("{name} {needs}")).contains(&query) { continue; }
                                ui.separator();
                                ui.horizontal(|ui| {
                                let tip = crate::items::tooltip(crate::inventory::Stack { id: recipe.result, count: recipe.amount, wear: 0 });
                                let tip = format!("{tip}\nBotão direito: para que serve");
                                let response = ui.add_enabled(ready, item_button(&mut game.sounds, &self.icons, recipe.result, 28.0, format!("{}× {name}", recipe.amount)))
                                    .on_hover_text(&tip).on_disabled_hover_text(&tip);
                                // Disabled widgets swallow clicks: read the right button by hover instead.
                                if response.hovered() && ui.input(|i| i.pointer.secondary_clicked()) {
                                    self.recipe_focus = Some((recipe.result, true));
                                }
                                if response.clicked() {
                                    game.sounds.push(crate::audio::Sfx::Confirm);
                                    let limit = if ui.input(|i| i.modifiers.shift) { 64 } else { 1 };
                                    let made = crate::crafting::craft_many(&mut game.inventory, recipe, tier, limit);
                                    game.spend_craft_energy(made);
                                    game.install_print_heads();
                                    self.move_from = None;
                                }
                                let required = crate::crafting::required_tier(recipe);
                                let allowed = crate::crafting::station_allows(tier, recipe);
                                ui.vertical(|ui| {
                                    let missing = !crate::crafting::has_ingredients(&game.inventory, recipe);
                                    ui.horizontal_wrapped(|ui| {
                                        for ingredient in recipe.ingredients {
                                            let have: u32 = game.inventory.slots.iter()
                                                .filter(|s| s.id != recipe.result && ingredient.accepts(s.id))
                                                .map(|s| u32::from(s.count)).sum();
                                            let enough = have >= u32::from(ingredient.count);
                                            // A mark as well as the colour tells what is short.
                                            let text = if enough { format!("✔ {}", ingredient.describe()) } else { format!("○ {} (tem {have})", ingredient.describe()) };
                                            ui.label(egui::RichText::new(text).small().color(if enough { super::good() } else { egui::Color32::from_gray(190) }));
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        if !allowed {
                                            ui.label(egui::RichText::new(format!("em: {}", crate::crafting::tier_name(required))).small().color(super::AMBER));
                                        } else if !ready && !missing {
                                            ui.small("Materiais prontos: libere espaço ou carga na mochila.");
                                        }
                                        if focus.is_none() && !ready && ui.small_button("↳ ver a cadeia e o que falta").clicked() {
                                            self.recipe_focus = Some((recipe.result, false));
                                        }
                                    });
                                });
                                });
                            }
                        });
                                        }
                    InventoryTab::Suit => {

                        ui.small("Clique uma peça na mochila e depois o slot. Clique num slot ocupado para tirar.");
                        for (slot, (place, piece, effect)) in crate::equipment::PIECES.iter().enumerate() {
                            let worn = game.inventory.suit[slot];
                            let id = if worn != 0 { worn } else { crate::equipment::SUIT_BASE + slot as u16 };
                            let label = if worn != 0 { format!("{place}: {piece}") } else { format!("{place}: vazio") };
                            let response = ui.add(item_button(&mut game.sounds, &self.icons, if worn != 0 { id } else { 0 }, 26.0, label)
                                .selected(worn != 0)).on_hover_text(format!("{piece}\n{effect}"));
                            if response.clicked() {
                                game.sounds.push(crate::audio::Sfx::Click);
                                match self.move_from.take() {
                                    Some(from) if game.inventory.slots[from].id == id => {
                                        game.inventory.equip_from(from);
                                    }
                                    Some(_) => {}
                                    None => {
                                        game.inventory.unequip(slot);
                                    }
                                }
                            }
                        }
                        ui.separator();
                        ui.small(format!(
                            "O₂ {:.0}%  ·  Bateria {:.0}%  ·  Dose {:.0} mSv  ·  {:.0} °C",
                            game.environment.oxygen,
                            game.environment.battery,
                            game.environment.dose_msv,
                            game.environment.temperature_k - 273.15
                        ));
                        egui::CollapsingHeader::new("Progresso, habilidades e objetivos")
                            .show(ui, |ui| {
                                egui::ScrollArea::vertical().id_source("progress_scroll")
                                    .max_height(180.0).show(ui, |ui| progress_panel(ui, game));
                            });
                                        }
                    InventoryTab::Samples => samples_panel(ui, game, &self.icons, &mut self.move_from),
                    InventoryTab::Depot => {
                        depot_panel(ui, game, &self.icons, &mut self.depot_message, &mut self.depot_search);
                        self.move_from = None;
                    }
                    InventoryTab::Expedition => {

                    if game.inventory.creative && ui.button("Voltar ao modo sobrevivência").clicked() {
                        game.inventory.set_creative(false);
                        game.creative_flying = false;
                    }
                    let sky_profile=crate::rendering::sky_profile::SkyProfile::for_planet(&game.planet);
                    ui.label(format!("Atmosfera: {} | fauna proxima: {}",sky_profile.name,game.biosphere.animals.iter().filter(|a|a.active).count()));
                    if game.inventory.creative {
                        let mut phase=(game.environment.time_s/game.environment.day_period_s()).rem_euclid(1.0);
                        if ui.add(egui::Slider::new(&mut phase,0.0..=1.0).text("Hora: 0 dia / 0.25 crepusculo / 0.5 noite")).changed() {
                            game.environment.set_day_fraction(phase,game.astronaut.to_array());
                        }
                    }
                    if !game.air.lines.is_empty() {
                        egui::CollapsingHeader::new("Maré do ar").default_open(true).show(ui, |ui| {
                            for line in &game.air.lines {
                                ui.label(line);
                            }
                        });
                    }
                    if let Some(lines) = game.twilight_reading() {
                        egui::CollapsingHeader::new("Crepúsculo eterno").default_open(true).show(ui, |ui| {
                            for line in lines {
                                ui.label(line);
                            }
                        });
                    }
                    super::vesper_ui::show(ui, game);
                    super::fieldwork_ui::show(ui, game);
                    self.atlas.show(ui, game);
                    super::reserve_ui::show(ui, game);
                    super::restoration_ui::show(ui, game);
                    super::plague_ui::show(ui, game);
                    super::feral_ui::show(ui, game);
                    super::memorial_ui::show(ui, game);
                    super::fieldlab_ui::show(ui, game);
                    super::strata_ui::show(ui, game);
                    super::sensors_ui::show(ui, game);
                    super::herd_ui::show(ui, game);
                    super::dome_ui::show(ui, game);
                    if let Some((c, numbers, year)) = game.cave_reading() {
                        use crate::universe::{foodweb::plenty, underworld};
                        egui::CollapsingHeader::new(format!("Vida desta caverna · {}", c.cave.label())).default_open(true).show(ui, |ui| {
                            let energy = c.energy(year);
                            let (state, next, color) = if c.dormant(year) {
                                ("adormecida", "deve despertar", super::AMBER)
                            } else {
                                ("desperta", "deve adormecer", egui::Color32::from_rgb(130, 220, 150))
                            };
                            ui.colored_label(color, format!("Província {state} · energia {:.0}% · {next} em {} ano(s)", energy * 100.0, c.turns_in(year)));
                            ui.small(format!("Não depende do sol. Fonte: {}.", underworld::source(c.cave)));
                            for (i, n) in numbers.iter().enumerate() {
                                ui.label(format!("{} · {} · {}", c.kind(i, year).name, c.cast[i].1.label(), plenty(*n)));
                            }
                            if let Some((i, _)) = game.homecoming() {
                                let name = crate::universe::exobio::get(game.ship_systems.dome.samples[i].id).name;
                                if ui.button(format!("Soltar a matriz de {name}")).on_hover_text("Esta espécie sumiu daqui. A amostra saudável que você carrega pode recomeçar a população.").clicked() {
                                    game.send_home();
                                }
                            }
                        });
                    }
                    if let Some((kind, lines)) = game.nest_reading() {
                        egui::CollapsingHeader::new(kind.label()).default_open(true).show(ui, |ui| {
                            for line in lines {
                                ui.label(line);
                            }
                        });
                    }
                    if let Some(lines) = game.ark_reading() {
                        egui::CollapsingHeader::new("Arca caída").default_open(true).show(ui, |ui| {
                            for line in lines {
                                ui.label(line);
                            }
                        });
                    }
                    if let Some(lines) = game.woods_reading() {
                        egui::CollapsingHeader::new("Dona-da-mata").default_open(true).show(ui, |ui| {
                            for line in lines {
                                ui.label(line);
                            }
                        });
                    }
                    if let Some(lines) = game.lode_reading() {
                        egui::CollapsingHeader::new("Campo magnético").default_open(true).show(ui, |ui| {
                            for line in lines {
                                ui.label(line);
                            }
                        });
                    }
                    if let Some(lines) = game.stone_reading() {
                        egui::CollapsingHeader::new("Chuva que petrifica").default_open(true).show(ui, |ui| {
                            for line in lines {
                                ui.label(line);
                            }
                        });
                    }
                    if let Some(lines) = game.hill_reading() {
                        egui::CollapsingHeader::new("Colina de ruínas").default_open(true).show(ui, |ui| {
                            for line in lines {
                                ui.label(line);
                            }
                        });
                    }
                    if let Some(lines) = game.garden_reading() {
                        egui::CollapsingHeader::new("Jardim abandonado").default_open(true).show(ui, |ui| {
                            for line in lines {
                                ui.label(line);
                            }
                        });
                    }
                    if let Some(lines) = game.organ_reading() {
                        egui::CollapsingHeader::new("Montanha ressonante").default_open(true).show(ui, |ui| {
                            for line in lines {
                                ui.label(line);
                            }
                        });
                    }
                    egui::CollapsingHeader::new("Guia de especies locais (base procedural)").show(ui,|ui| {
                        let p=game.astronaut; let biome=game.generator.biome_at(crate::core::math::Vec3d::new(p.x,p.y,p.z));
                        ui.label(biome.name());
                        if !crate::universe::species::inhabited(game.planet.seed, biome) { ui.label("Bioma sem habitat para estas linhagens terrestres."); }
                        else {
                            let fauna_niches = crate::universe::wildlife::land_niches(game.planet.seed);
                            for niche in 0..3 {
                                let plant=crate::universe::species::flora(game.planet.seed,biome,niche);
                                ui.label(format!("Flora: {} | {} | {:.1} m",plant.name,form_name(plant.form),plant.height_m));
                                if crate::universe::formation::geology(game.planet.seed) { ui.small(crate::universe::plant_genome::tree_in(biome,&plant.taxon,plant.id).describe()); }
                            }
                            use crate::universe::arbor_life::{self, Stage};
                            if let Some(id) = arbor_life::standing(&game.generator, game.planet.radius_m, p) {
                                let a = &crate::universe::arbor::ARBORS[id];
                                ui.label(format!("Árvore deste bosque: {} ({}) | {:.0}-{:.0} m", a.name, a.latin, a.height.0, a.height.1));
                                let life = &arbor_life::LIVES[id];
                                let day = game.environment.time_s / game.environment.day_period_s().max(1.0);
                                let now = match arbor_life::stage(id, game.planet.seed, p.normalize_or_zero(), day) {
                                    Stage::Flower => "em flor",
                                    Stage::Fruit => "com frutos",
                                    Stage::Leaf => "só folhas",
                                };
                                let sap = crate::items::definition(crate::orchard::sap(life.sap)).map_or_else(String::new, |i| i.name);
                                ui.small(format!("{now} · {:.2}-{:.1} atm · até {:.1} mSv/h · madeira de {} · seiva: {sap}", life.atm.0, life.atm.1, life.dose, crate::orchard::WOODS[a.build as usize].name));
                            }
                            ui.separator();
                            use crate::universe::foodweb::{plenty, Who};
                            let _ = game.read_region();
                            let reading = game.eco_reading.as_ref();
                            if let Some(r) = reading {
                                let color = if r.verdict() == "íntegro" { egui::Color32::from_rgb(130, 220, 150) } else { super::AMBER };
                                ui.colored_label(color, format!("Ecossistema {} · estabilidade {:.0}% · biomassa {:.0}% · diversidade {:.0}%", r.verdict(), r.stability * 100.0, r.biomass * 100.0, r.diversity * 100.0));
                            }
                            if let Some(f) = game.field_at(p) {
                                ui.small(format!("Cultivo fugido: {}, {}.", f.crop.name(), f.crop.design.label()));
                            }
                            if let Some((scar, stage)) = game.scar_at(p).filter(|s| !s.0.upset.lasts()) {
                                ui.small(format!("Sucessão: {}, {} há {:.0} ano(s).", stage.label(), scar.upset.label(), scar.since_at(p, game.world_year()).unwrap_or(0.0)));
                            }
                            if let Some((toward, days)) = game.passage() {
                                ui.small(format!("Manadas de passagem rumo a {toward}, por mais {days} dia(s)."));
                            }
                            let plants: [_; 3] = std::array::from_fn(|n| crate::universe::species::flora(game.planet.seed, biome, n as u8).name);
                            for made in crate::universe::demiurge::beasts(game.planet.seed).iter() {
                                ui.label(format!("Criada: {} | {} · come {} | {:.1} m", made.name, super::demiurge_ui::body_name(made.body()), super::demiurge_ui::diet_name(made.diet).to_lowercase(), made.size_m));
                            }
                            for niche in 0..fauna_niches {
                                let animal=crate::universe::species::fauna(game.planet.seed,biome,niche);
                                let g = crate::universe::animal_genome::compose(&animal.taxon, animal.id);
                                ui.small(match crate::universe::registry::citation(animal.taxon.genus) {
                                    Some(source) => format!("{} · {source}", animal.taxon.summary()),
                                    None => animal.taxon.summary(),
                                });
                                ui.label(format!(
                                    "Fauna: {} | {} · come {} (pele: {}) | {:.1} m | {}{}",
                                    animal.name,
                                    super::demiurge_ui::body_name(animal.body),
                                    super::demiurge_ui::diet_name(animal.diet).to_lowercase(),
                                    super::demiurge_ui::PATTERNS.get(g.pattern as usize).map_or("luminosa".into(), |p| p.to_lowercase()),
                                    animal.size_m,
                                    if animal.nocturnal {"noturna"} else {"diurna"},
                                    if animal.bioluminescent {" · bioluminescente"} else {""}
                                ));
                                if let Some((web, numbers)) = reading.map(|r| (&r.web, &r.numbers)) {
                                    let ties: Vec<String> = web.links.iter().filter(|l| l.from == niche).map(|l| {
                                        let other = match l.to { Who::Plant(k) => &plants[usize::from(k)], Who::Animal(k) => &web.animals[usize::from(k)].name };
                                        format!("{} {other}", l.tie.verb())
                                    }).collect();
                                    let roams = if crate::universe::foodweb::migrates(&animal) { " · migra com as estações" } else { "" };
                                    ui.small(format!("{} aqui · {}{roams}", plenty(numbers[usize::from(niche)]), ties.join(", ")));
                                }
                            }
                        }
                    });
                    egui::CollapsingHeader::new("SSTO · controle remoto").default_open(true).show(ui, |ui| {
                        let distance = game.ship.distance(game.astronaut);
                        let status = if game.ssto_recall.is_some() { "em rota de pouso".to_string() }
                            else if game.ssto_orbiting { format!("em órbita própria · aceleração ×{:.0}", game.ssto_timewarp) }
                            else if game.mode == Mode::Ship { format!("altitude {:.0} m", game.altitude()) }
                            else { format!("{:.0} m de você", distance) };
                        ui.label(format!("Estado: {status}"));
                        let cost = game.repair_cost();
                        if cost > 0 {
                            ui.label(format!("Casco {:.0}% · {}", (1.0 - game.progress.ship_strain) * 100.0, game.ship_condition().label()));
                            if ui.button(format!("Consertar com {cost} de aço")).on_hover_text("Lingotes de aço da mochila, com a SSTO pousada ao seu lado. Na nave-mãe o conserto é de graça.").clicked() {
                                let said = match game.repair_ship() {
                                    Ok(n) => format!("SSTO consertada com {n} de aço."),
                                    Err(why) => why,
                                };
                                game.chat.print(said);
                            }
                        }
                        ui.horizontal(|ui| {
                            if ui.add_enabled(game.mode == Mode::Foot && game.ssto_recall.is_none() && distance > 30.0,
                                egui::Button::new("Chamar e pousar aqui")).clicked() {
                                self.commands.push(HudCommand::RecallSsto);
                            }
                            if ui.add_enabled(game.mode == Mode::Ship && !game.ssto_orbiting
                                && game.transfer.is_none() && game.altitude() < 120.0,
                                egui::Button::new("Subir para órbita")).clicked() {
                                self.commands.push(HudCommand::SstoOrbit);
                            }
                        });
                        if game.mode == Mode::Ship && game.altitude() >= 120.0 && game.transfer.is_none() {
                            ui.horizontal(|ui| {
                                if ui.button("Pousar sob a nave").clicked() { self.commands.push(HudCommand::LandSstoBelow); }
                                if game.landing_site.is_some()
                                    && ui.button("Pousar no marcador").clicked() {
                                    self.commands.push(HudCommand::LandSstoMarker);
                                }
                            });
                        }
                        if game.ssto_orbiting {
                            ui.add(egui::Slider::new(&mut game.ssto_timewarp, 1.0..=128.0).logarithmic(true).text("Aceleração do tempo orbital"));
                            if ui.button("Cancelar órbita automática").clicked() { self.commands.push(HudCommand::StopOrbit); }
                            ui.small("Marque um destino no mapa (M), feche o menu e use Pousar. Grandes travessias usam a aceleração acima.");
                        }
                    });
                    }
                    }
                });
            }
            if !game.inventory_open && game.open_station.take().is_some() {
                game.sounds.push(crate::audio::Sfx::ChestClose);
            }
            if let Some(index) = game.enemies.aimed(game.eye_position(), game.forward_direction(), crate::tools::BLASTER_RANGE_M) {
                let enemy = &game.enemies.items[index];
                let sp = crate::simulation::enemies::spec(enemy.kind);
                egui::Area::new(egui::Id::new("enemy_target"))
                    .anchor(egui::Align2::CENTER_TOP, [0.0, 70.0])
                    .show(ctx, |ui| {
                        ui.label(format!("{} · {:.0}/{:.0}", sp.name, enemy.health.max(0.0), sp.health));
                    });
            }
            if let Some(key) = game.open_station {
                if let Some(station) = game.stations.map.get_mut(&key) {
                    let title = if station.crafting > 0 { crate::crafting::tier_name(station.crafting) }
                        else if station.furnace { "Fornalha" } else if station.funnel { "Funil" } else { "Baú" };
                    egui::Window::new(title)
                        .anchor(egui::Align2::CENTER_TOP, [0.0, 8.0])
                        .collapsible(false)
                        .resizable(false)
                        .show(ctx, |ui| {
                            ui.small("Clique na mochila e depois aqui para guardar. Clique aqui para retirar.");
                            let mut clicked = None;
                            let mut confirm = false;
                            let mut slot = |ui: &mut egui::Ui, index: usize, s: crate::inventory::Stack| {
                                let name = crate::items::tooltip(s);
                                let label = if s.count == 0 { " - ".to_string() } else { s.count.to_string() };
                                let shown = if s.count == 0 { 0 } else { s.id };
                                if ui.add_sized([68.0, 42.0], item_button(&mut game.sounds, &self.icons, shown, 32.0, label)).on_hover_text(name).clicked() {
                                    game.sounds.push(crate::audio::Sfx::Click);
                                    clicked = Some(index);
                                }
                            };
                            if station.crafting > 0 {
                                ui.label("Use o painel Fabricação à esquerda. Selecione uma ferramenta na hotbar para reparar.");
                                ui.small(format!(
                                    "{}: marque \"Somente disponíveis\" para ver o que ela fabrica. Mantenha-se a até 6 m da estação.",
                                    crate::fabrication::station_name(station.crafting)
                                ));
                            } else if station.furnace {
                                ui.horizontal(|ui| {
                                    ui.label("Material");
                                    slot(ui, crate::stations::INPUT, station.slots[crate::stations::INPUT]);
                                    ui.label("Combustível");
                                    slot(ui, crate::stations::FUEL, station.slots[crate::stations::FUEL]);
                                    ui.label("Resultado");
                                    slot(ui, crate::stations::OUTPUT, station.slots[crate::stations::OUTPUT]);
                                });
                                let required = crate::stations::process_temperature(station.slots[crate::stations::INPUT].id);
                                ui.label(format!("Cadinho: {:.0} K", station.temperature_k));
                                if required.is_finite() {
                                    ui.small(format!("Processo exige {required:.0} K · carvão para ferro e cobre"));
                                }
                                let status = station.status();
                                ui.add(egui::ProgressBar::new((station.progress / crate::stations::COOK_SECONDS) as f32).text(status));
                                let fire = if station.burn_total > 0.0 { station.burn_left / station.burn_total } else { 0.0 };
                                ui.add(egui::ProgressBar::new(fire as f32).text("Fogo"));
                            } else {
                                if !station.funnel {
                                    ui.horizontal(|ui| {
                                        if ui.button("Guardar iguais").on_hover_text("Guarda da mochila só o que este baú já contém. A hotbar fica intacta.").clicked() {
                                            station.deposit_backpack(&mut game.inventory, true);
                                            confirm = true;
                                        }
                                        if ui.button("Guardar tudo").on_hover_text("Guarda toda a mochila, exceto a hotbar.").clicked() {
                                            station.deposit_backpack(&mut game.inventory, false);
                                            confirm = true;
                                        }
                                        if ui.button("Pegar tudo").clicked() {
                                            station.take_all(&mut game.inventory);
                                            confirm = true;
                                        }
                                        if ui.button("Organizar").clicked() {
                                            station.organize();
                                            confirm = true;
                                        }
                                    });
                                    ui.small("Shift+clique: na mochila guarda a pilha; aqui pega a pilha.");
                                }
                                egui::Grid::new("chest_slots").num_columns(9).spacing([4.0, 4.0]).show(ui, |ui| {
                                    for i in 0..station.slots.len() {
                                        slot(ui, i, station.slots[i]);
                                        if i % 9 == 8 { ui.end_row(); }
                                    }
                                });
                            }
                            if confirm {
                                self.move_from = None;
                                game.sounds.push(crate::audio::Sfx::Confirm);
                            }
                            if let Some(index) = clicked {
                                game.sounds.push(crate::audio::Sfx::Click);
                                match self.move_from.take() {
                                    _ if ui.input(|i| i.modifiers.shift) => {
                                        station.take(index, &mut game.inventory);
                                    }
                                    Some(from) => {
                                        station.put(index, &mut game.inventory.slots[from]);
                                    }
                                    None => station.take(index, &mut game.inventory),
                                }
                            }
                        });
                }
            }
            if game.debug_overlay {
                let p = game.astronaut;
                let core = crate::core::math::Vec3d::new(p.x, p.y, p.z);
                let g = crate::voxel::cubesphere::Grid::new(game.planet.radius_m).locate(p);
                egui::Area::new(egui::Id::new("debug_overlay"))
                    .anchor(egui::Align2::LEFT_TOP, [8.0, 8.0])
                    .show(ctx, |ui| {
                        egui::Frame::none().fill(egui::Color32::from_black_alpha(170)).inner_margin(6.0).show(ui, |ui| {
                            ui.monospace(format!("FPS {:.0}", game.fps));
                            ui.monospace(format!("XYZ {:.1} {:.1} {:.1}", p.x, p.y, p.z));
                            ui.monospace(format!("Face {} · coluna {:.0} {:.0} · camada {:.0}", g.face, g.a, g.b, g.r));
                            ui.monospace(format!("Altitude {:.1} m", game.altitude()));
                            ui.monospace(format!("Movimento {} · {:.1} m/s · vertical {:+.1}", game.stance().label(), game.foot_velocity.length(), game.vertical_speed));
                            ui.monospace(format!("SSTO {} · {:.0} m/s · casco {:.0}%", game.ship_state().label(), game.ship_velocity.length(), (1.0 - game.progress.ship_strain) * 100.0));
                            ui.monospace(format!("Terreno v{} · fila {} · gerando {}", game.navigation.generation_version(), self.chunk_load.0, self.chunk_load.1));
                            ui.monospace(format!("Bioma {}", game.generator.biome_at(core).name()));
                            ui.monospace(format!("Planeta {}", game.planet.seed));
                            ui.monospace(format!("Distância de renderização {}", game.stream_radius));
                            // Espectrômetro: lê a rocha 8 m abaixo dos pés, que
                            // é onde a química do substrato começa.
                            {
                                use crate::universe::geochemistry as chem;
                                let radius = game.planet.radius_m;
                                let column = game.generator.column(core, radius);
                                let depth = 8.0;
                                let r = column.ground() - depth;
                                let n = p.normalize();
                                let sample = crate::core::math::Vec3d::new(
                                    n.x * r,
                                    n.y * r,
                                    n.z * r,
                                );
                                let rock = game
                                    .generator
                                    .voxel_in_column(sample, radius, &column)
                                    .id;
                                let geo = chem::Geophysics::of_planet(game.planet.seed);
                                match chem::assay(rock, depth, &geo, game.planet.seed, sample) {
                                    Some(assay) => {
                                        ui.monospace(format!(
                                            "Espectro {} · {:.1} Mohs · {:.0} kJ/kg{}",
                                            assay.host.label(),
                                            assay.hardness_mohs,
                                            assay.energy_kj_per_kg,
                                            if assay.blackbox { " · CAIXA-PRETA" } else { "" }
                                        ));
                                        let top: Vec<String> = assay
                                            .yields
                                            .iter()
                                            .take(5)
                                            .filter_map(|(z, w)| {
                                                chem::element(*z)
                                                    .map(|e| format!("{} {:.1}%", e.symbol, w * 100.0))
                                            })
                                            .collect();
                                        ui.monospace(format!("  {}", top.join(" · ")));
                                        // Massa dominante por tonelada. Não é
                                        // o que a refinaria vende — o oxigênio
                                        // do quartzo também conta — mas é o
                                        // número que fecha o balanço.
                                        if let Some((z, _)) = assay.yields.first() {
                                            ui.monospace(format!(
                                                "  massa dominante {:.0} kg/t de {}",
                                                assay.fraction_of(*z) * 1000.0,
                                                chem::element(*z).map_or("?", |e| e.symbol)
                                            ));
                                        }
                                        // O elemento mais raro presente é o que
                                        // decide o recipiente a levar.
                                        if let Some((z, _)) = assay
                                            .yields
                                            .iter()
                                            .filter(|(z, _)| {
                                                chem::element(*z)
                                                    .is_some_and(|e| e.abundance_log < 4.0)
                                            })
                                            .min_by(|a, b| {
                                                let v = |z: u8| {
                                                    chem::element(z)
                                                        .map_or(99.0, |e| e.abundance_log)
                                                };
                                                v(a.0).total_cmp(&v(b.0))
                                            })
                                        {
                                            if let Some(e) = chem::element(*z) {
                                                ui.monospace(format!(
                                                    "  raro: {} ({}) · {:?}",
                                                    e.name, e.symbol, e.containment
                                                ));
                                            }
                                        }
                                    }
                                    None => {
                                        ui.monospace("Espectro: material sem química modelada");
                                    }
                                }
                            }
                        });
                    });
            }
            if game.party.on && !game.party.peers.is_empty() && !game.show_players {
                friends(ctx, game, &self.players);
            }
            if game.show_players {
                egui::Area::new(egui::Id::new("player_list"))
                    .anchor(egui::Align2::CENTER_TOP, [0.0, 40.0])
                    .show(ctx, |ui| {
                        egui::Frame::none().fill(egui::Color32::from_black_alpha(190)).inner_margin(10.0).show(ui, |ui| {
                            ui.label(format!("{} (você)", game.player_name));
                            for (name, route) in &self.players {
                                let ping = route.map_or(String::new(), |(ms, relay)| format!("  ·  {ms} ms{}", if relay { " via retransmissor" } else { "" }));
                                ui.label(format!("{name}{ping}"));
                            }
                        });
                    });
            }
            if game.chat.open || !game.chat.log.is_empty() {
                let open = game.chat.open;
                egui::Area::new(egui::Id::new("chat"))
                    .anchor(egui::Align2::LEFT_BOTTOM, [8.0, -175.0])
                    .show(ctx, |ui| {
                        egui::Frame::none().fill(egui::Color32::from_black_alpha(150)).inner_margin(6.0).show(ui, |ui| {
                            ui.set_max_width(460.0);
                            let shown = if open { 10 } else { 3 };
                            let start = game.chat.log.len().saturating_sub(shown);
                            for line in &game.chat.log[start..] {
                                ui.label(line);
                            }
                            if open {
                                let edit = ui.add(egui::TextEdit::singleline(&mut game.chat.input).desired_width(440.0).lock_focus(true));
                                edit.request_focus();
                                let (enter, tab, older, newer) = ui.input(|i| (
                                    i.key_pressed(egui::Key::Enter),
                                    i.key_pressed(egui::Key::Tab),
                                    i.key_pressed(egui::Key::ArrowUp),
                                    i.key_pressed(egui::Key::ArrowDown),
                                ));
                                if tab { game.chat.autocomplete(); }
                                if older { game.chat.browse_history(-1); }
                                if newer { game.chat.browse_history(1); }
                                if enter { crate::chat::submit(game); }
                            }
                        });
                    });
            }
            if let Some(bot) = &game.bot {
                // What the in-game bot is doing, while it plays for you.
                egui::Area::new(egui::Id::new("bot_status"))
                    .anchor(egui::Align2::RIGHT_TOP, [-14.0, 46.0])
                    .interactable(false)
                    .show(ctx, |ui| {
                        egui::Frame::none()
                            .fill(egui::Color32::from_black_alpha(170))
                            .rounding(6.0)
                            .inner_margin(8.0)
                            .show(ui, |ui| {
                                ui.colored_label(super::AMBER, "BOT");
                                if let Some(voyage) = game.voyage_status() {
                                    ui.small(format!("viagem: {voyage}"));
                                }
                                ui.small(format!("objetivo: {}", bot.agent.goal));
                                ui.small(format!(
                                    "{:.0} s · quebrou {} · colocou {} · fabricou {}",
                                    bot.clock,
                                    bot.agent.stats.broken,
                                    bot.agent.stats.placed,
                                    bot.agent.stats.crafted
                                ));
                            });
                    });
            }
            if game.hurt_flash > 0.0 {
                // Red damage flash over the whole view.
                let alpha = (game.hurt_flash / 0.45 * if game.calm_view { 30.0 } else { 110.0 }) as u8;
                ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("hurt_flash")))
                    .rect_filled(ctx.screen_rect(), 0.0, egui::Color32::from_rgba_unmultiplied(200, 20, 15, alpha));
            }
            if let Some(error) = crate::session_save::last_error() {
                egui::Area::new(egui::Id::new("save_failure"))
                    .anchor(egui::Align2::CENTER_TOP, [0.0, 8.0])
                    .show(ctx, |ui| {
                        egui::Frame::none().fill(egui::Color32::from_rgb(70, 20, 20))
                            .inner_margin(10.0).show(ui, |ui| {
                                ui.set_max_width(580.0);
                                ui.colored_label(egui::Color32::from_rgb(255, 190, 170),
                                    "Falha ao salvar — seu progresso recente pode não estar no disco.");
                                ui.small(error);
                                ui.small("Verifique espaço e permissão da pasta. Tente salvar novamente antes de sair.");
                            });
                    });
            }
            if game.controls_open {
                controls_window(ctx, game);
            }
            if !game.inventory_open && !game.hud_hidden {
                echo_overlay(ctx, &self.echo_walls, &self.echo_life);
            }
            if compass_shown(game) {
                for (name, at, health) in &self.name_tags {
                    let screen = ctx.screen_rect();
                    let spot = egui::pos2(screen.center().x + at[0] * screen.width() * 0.5, screen.center().y - at[1] * screen.height() * 0.5);
                    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("name_tags")));
                    let color = if *health < 30.0 { egui::Color32::from_rgb(255, 130, 110) } else { egui::Color32::WHITE };
                    let text = painter.layout_no_wrap(name.clone(), egui::FontId::proportional(13.0), color);
                    let back = egui::Rect::from_center_size(spot, text.size() + egui::vec2(10.0, 4.0));
                    painter.rect_filled(back, 3.0, egui::Color32::from_black_alpha(120));
                    painter.galley(back.min + egui::vec2(5.0, 2.0), text, color);
                }
                compass(ctx, game);
            }
            if !game.inventory_open && !game.hud_hidden && game.transfer.is_none() {
                objective_line(ctx, game, &mut self.goal, if ship_box { 96.0 } else { 14.0 });
            }
            if let Some(text) = game.deck_prompt().filter(|_| !game.journal_open && !game.inventory_open && !game.navigation.panel_open() && game.transfer.is_none()) {
                egui::Area::new(egui::Id::new("deck_prompt"))
                    .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -148.0])
                    .interactable(false)
                    .show(ctx, |ui| {
                        ui.set_max_width(720.0);
                        egui::Frame::none().fill(egui::Color32::from_rgba_unmultiplied(8, 16, 24, 210)).rounding(6.0).inner_margin(8.0).show(ui, |ui| {
                            ui.vertical_centered(|ui| ui.label(game.keymap.prompt(&text)));
                        });
                    });
            }
            if game.mode == Mode::Foot && !game.inventory_open {
                if game.telemetry_needed() {
                    suit_telemetry(ctx, game);
                }
                if let Some((_, at, when)) = game.death_site.filter(|(seed, ..)| *seed == game.planet.seed) {
                    let (distance, bearing) = game.bearing_to(at);
                    const ARROWS: [&str; 8] = ["↑", "↗", "→", "↘", "↓", "↙", "←", "↖"];
                    let sector = ((bearing.to_degrees() + 382.5).rem_euclid(360.0) / 45.0) as usize % 8;
                    let left = ((600.0 - (game.environment.time_s - when)).clamp(0.0, 600.0) / 60.0).ceil();
                    egui::Area::new(egui::Id::new("death_marker"))
                        .anchor(egui::Align2::CENTER_TOP, [0.0, 150.0])
                        .interactable(false)
                        .show(ctx, |ui| {
                            ui.label(egui::RichText::new(format!(
                                "{} MOCHILA PERDIDA · {distance:.0} m · some em ~{left:.0} min",
                                ARROWS[sector]
                            )).strong().color(super::AMBER));
                        });
                }
            }
            if game.mode == Mode::Foot {
                if game.guard_timer > 0.0 || game.thermal_bath || game.cozy || game.seated.is_some() {
                    egui::Area::new(egui::Id::new("status_badges"))
                        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -118.0])
                        .interactable(false)
                        .show(ctx, |ui| {
                            ui.horizontal(|ui| {
                                if game.guard_timer > 0.0 {
                                    let (label, col) = if game.is_parrying() {
                                        ("APARAR ATIVO", egui::Color32::from_rgb(110, 235, 255))
                                    } else {
                                        ("GUARDA DEFENSIVA", egui::Color32::from_rgb(165, 205, 230))
                                    };
                                    ui.colored_label(col, egui::RichText::new(label).strong().small());
                                }
                                if game.cozy {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(255, 196, 120),
                                        egui::RichText::new("ACONCHEGO · +VIDA / +ESTAMINA").strong().small(),
                                    );
                                }
                                if game.seated.is_some() {
                                    ui.colored_label(egui::Color32::from_rgb(220, 210, 180), egui::RichText::new("SENTADO").strong().small());
                                }
                                if game.thermal_bath {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(95, 230, 205),
                                        egui::RichText::new("FONTE TERMAL · +VIDA / +ESTAMINA")
                                            .strong()
                                            .small(),
                                    );
                                }
                            });
                        });
                }
                if let Some(text) = game.core_prompt().or_else(|| game.villager_prompt()).or_else(|| game.animal_prompt().map(|p| game.herd_label().map_or_else(|| p.to_owned(), |who| format!("{who}\n{p}")))).or_else(|| game.sample_prompt()).filter(|_| !game.journal_open && !game.inventory_open && !game.core_open) {
                    egui::Area::new(egui::Id::new("animal_prompt"))
                        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -172.0])
                        .interactable(false)
                        .show(ctx, |ui| {
                            ui.label(game.keymap.prompt(&text));
                        });
                }
                if let Some(prop) = game.nearest_prop().filter(|_| !game.controls_open && !game.journal_open && !game.inventory_open) {
                    let mut name = crate::items::definition(prop.yields).map_or(String::new(), |d| d.name);
                    if let Some(s) = prop.species {
                        name = format!("{name} · {}", crate::universe::cover_species::name(s.id, prop.kind));
                    }
                    egui::Area::new(egui::Id::new("harvest_prompt"))
                        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -148.0])
                        .interactable(false)
                        .show(ctx, |ui| {
                            ui.label(format!("{}: coletar {name}", game.keymap.now("F")));
                            if let Some(slot) = crate::universe::food_plants::seed_slot(prop.yields) {
                                let s = crate::universe::food_plants::species(game.planet.seed, slot);
                                ui.small(format!("{} · {}", s.name(game.planet.seed), s.taxon.summary()));
                            }
                        });
                }
            }
            let lines: Vec<String> = [game.survey_hint(), game.drone_hint()].into_iter().flatten().collect();
            if !lines.is_empty() {
                let hint = lines.join("\n");
                egui::Area::new(egui::Id::new("drone_hint"))
                    .anchor(egui::Align2::LEFT_BOTTOM, [14.0, -84.0])
                    .interactable(false)
                    .show(ctx, |ui| {
                        egui::Frame::none().fill(egui::Color32::from_rgba_unmultiplied(8, 16, 24, 210)).rounding(6.0).inner_margin(5.0).show(ui, |ui| {
                            ui.add(egui::Label::new(egui::RichText::new(hint).small().color(egui::Color32::from_rgb(170, 210, 235))).extend());
                        });
                    });
            }
            if let Some(hint) = game.scout_hint().or_else(|| game.ore_detector_hint()).or_else(|| game.fork_hint()).or_else(|| game.drill_hint()).or_else(|| game.compass_hint()).or_else(|| game.cutting_hint()).or_else(|| game.lab_hint()) {
                // Over the hotbar: the top belongs to Vesper.
                egui::Area::new(egui::Id::new("ore_detector"))
                    .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -182.0])
                    .interactable(false)
                    .show(ctx, |ui| {
                        ui.set_max_width(720.0);
                        egui::Frame::none().fill(egui::Color32::from_rgba_unmultiplied(8, 16, 24, 210)).rounding(6.0).inner_margin(6.0).show(ui, |ui| {
                            ui.label(egui::RichText::new(hint).strong().color(egui::Color32::from_rgb(120, 230, 255)));
                        });
                    });
            }
            super::fieldlab_ui::card(ctx, game);
            if let Some(text) = &game.geoscan {
                egui::Area::new(egui::Id::new("geoscan"))
                    .anchor(egui::Align2::RIGHT_BOTTOM, [-14.0, -14.0])
                    .show(ctx, |ui| {
                        ui.label(text);
                    });
            }


            if show_crosshair {
                if game.swimming {
                    egui::Area::new(egui::Id::new("swim_controls"))
                        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -136.0])
                        .show(ctx, |ui| egui::Frame::none().fill(egui::Color32::from_black_alpha(150)).inner_margin(egui::Margin::symmetric(8.0, 4.0)).rounding(4.0).show(ui, |ui| {
                            let key = |k: &str| game.keymap.say(k);
                            if let Some(bath) = game.bath_reading() {
                                ui.label(bath);
                            }
                            if game.bank_ahead {
                                ui.colored_label(super::AMBER, format!("{}: subir na margem", key("W")));
                            }
                            ui.small(format!("Nado: {} + {} acelera · {} sobe · {} desce", key("ControlLeft"), key("W"), key("Space"), key("ShiftLeft")));
                        }));
                }
                let ready = game.attack_readiness();
                if ready < 1.0 {
                    egui::Area::new(egui::Id::new("weapon_recovery"))
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 23.0])
                        .show(ctx, |ui| {
                            ui.add(egui::ProgressBar::new(ready).desired_width(48.0).desired_height(4.0));
                        });
                }
                egui::Area::new(egui::Id::new("crosshair"))
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.label(egui::RichText::new("+").size(18.0).monospace().color(super::AMBER));
                    });
                let warnings = game.exo_warnings();
                if !warnings.is_empty() {
                    egui::Area::new(egui::Id::new("exo_warnings"))
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 58.0])
                        .interactable(false)
                        .show(ctx, |ui| {
                            ui.horizontal(|ui| {
                                for (text, danger) in warnings {
                                    let tint = if danger { egui::Color32::from_rgb(240, 120, 90) } else { super::AMBER };
                                    ui.label(egui::RichText::new(text).small().strong().color(tint));
                                }
                            });
                        });
                }
                if let Some(text) = game.deep.seen.as_ref().filter(|_| game.exo.reading.is_none()) {
                    egui::Area::new(egui::Id::new("deep_scanner"))
                        .anchor(egui::Align2::CENTER_CENTER, [150.0, 0.0])
                        .interactable(false)
                        .show(ctx, |ui| {
                            egui::Frame::none().fill(egui::Color32::from_black_alpha(160)).inner_margin(6.0).show(ui, |ui| {
                                ui.set_max_width(230.0);
                                ui.label(egui::RichText::new(text).small().color(super::AMBER));
                            });
                        });
                }
                if let Some(r) = &game.exo.reading {
                    egui::Area::new(egui::Id::new("exo_scanner"))
                        .anchor(egui::Align2::CENTER_CENTER, [150.0, 0.0])
                        .interactable(false)
                        .show(ctx, |ui| {
                            egui::Frame::none().fill(egui::Color32::from_black_alpha(160)).inner_margin(6.0).show(ui, |ui| {
                                ui.set_max_width(230.0);
                                ui.label(egui::RichText::new(&r.title).strong().color(super::AMBER));
                                ui.label(egui::RichText::new(&r.domain).small());
                                ui.label(egui::RichText::new(&r.resource).small().color(egui::Color32::from_rgb(140, 220, 140)));
                                let tint = if r.danger { egui::Color32::from_rgb(240, 130, 100) } else { egui::Color32::LIGHT_GRAY };
                                ui.label(egui::RichText::new(&r.action).small().color(tint));
                            });
                        });
                } else if let Some(block) = self.look {
                    let held = game.inventory.slots[game.inventory.selected];
                    let offering = (held.count > 0
                        && crate::archaeology::is_museum_piece(held.id)
                        && !game.progress.museum.contains(&held.id))
                    .then_some(held.id);
                    let info = super::look_info::describe_museum(
                        block,
                        game.inventory.selected_tool(),
                        game.progress.museum.len(),
                        crate::archaeology::museum_pieces().len(),
                        game.progress.museum.last().copied(),
                        offering,
                    );
                    // Below Vesper's box while she speaks.
                    let top = game.vesper.visible_text().and_then(|_| ctx.memory(|m| m.area_rect("vesper"))).map_or(64.0, |r| r.bottom() + 8.0);
                    egui::Area::new(egui::Id::new("look_info"))
                        .anchor(egui::Align2::CENTER_TOP, [0.0, top])
                        .interactable(false)
                        .show(ctx, |ui| {
                            egui::Frame::none().fill(egui::Color32::from_black_alpha(170)).inner_margin(6.0).show(ui, |ui| {
                                ui.label(egui::RichText::new(&info.name).strong().color(super::AMBER));
                                ui.label(egui::RichText::new(&info.tool_line).small());
                                let tint = if info.yields { egui::Color32::from_rgb(140, 220, 140) } else { egui::Color32::from_rgb(235, 110, 90) };
                                ui.label(egui::RichText::new(&info.drop_line).small().color(tint));
                            });
                        });
                }
            }
            if let Some(transfer) = &game.transfer {
                // SSTO flight plan: phase, altitude and progress, top center.
                egui::Area::new(egui::Id::new("ssto_flight_plan"))
                    .anchor(egui::Align2::CENTER_TOP, [0.0, 18.0])
                    .show(ctx, |ui| {
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgba_unmultiplied(8, 16, 28, 215))
                            .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(83, 160, 190)))
                            .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                            .show(ui, |ui| {
                                ui.set_width(420.0);
                                ui.label(egui::RichText::new(if transfer.landing { "SSTO · DESCIDA ASSISTIDA" } else { "SSTO · SUBIDA PARA A NAVE-MÃE" })
                                    .size(12.0).color(egui::Color32::from_rgb(120, 180, 205)));
                                ui.label(egui::RichText::new(transfer.phase()).size(18.0).color(egui::Color32::from_rgb(225, 238, 245)));
                                ui.label(format!("Altitude {:.1} km", game.altitude() / 1000.0));
                                ui.add(egui::ProgressBar::new(transfer.progress() as f32).desired_height(6.0));
                            });
                    });
            }
            if let Some(recall) = &game.ssto_recall {
                egui::Area::new(egui::Id::new("ssto_recall_status"))
                    .anchor(egui::Align2::CENTER_TOP, [0.0, 18.0])
                    .show(ctx, |ui| {
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgba_unmultiplied(8, 16, 28, 215))
                            .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(83, 160, 190)))
                            .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                            .show(ui, |ui| {
                                ui.set_width(360.0);
                                ui.label(egui::RichText::new("SSTO · CHAMADA REMOTA")
                                    .size(12.0).color(egui::Color32::from_rgb(120, 180, 205)));
                                ui.label(egui::RichText::new("Rota orbital de retorno e pouso")
                                    .size(16.0).color(egui::Color32::from_rgb(225, 238, 245)));
                                ui.label(format!("{:.0} s restantes · procure a clareira",
                                    (recall.duration - recall.elapsed).max(0.0)));
                                ui.add(egui::ProgressBar::new(recall.progress() as f32).desired_height(6.0));
                            });
                    });
            } else if game.ssto_orbiting && game.transfer.is_none() {
                egui::Area::new(egui::Id::new("ssto_orbit_status"))
                    .anchor(egui::Align2::CENTER_TOP, [0.0, 18.0])
                    .show(ctx, |ui| {
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgba_unmultiplied(8, 16, 28, 200))
                            .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(83, 160, 190)))
                            .inner_margin(egui::Margin::symmetric(14.0, 8.0))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(format!(
                                    "SSTO EM ÓRBITA AUTÔNOMA · ×{:.0}   |   MAPA (M) PARA MARCAR O POUSO",
                                    game.ssto_timewarp
                                )).size(13.0).color(egui::Color32::from_rgb(225, 238, 245)));
                            });
                    });
            }
            if !visible && game.mode == Mode::Ship && game.transfer.is_none() {
                egui::Area::new(egui::Id::new("return_hud"))
                    .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -112.0])
                    .show(ctx, |ui| {
                        if ui
                            .button(
                                egui::RichText::new(" ▲  RETORNAR E ACOPLAR À NAVE-MÃE ")
                                    .monospace()
                                    .size(20.0),
                            )
                            .clicked()
                        {
                            game.sounds.push(crate::audio::Sfx::Confirm);
                            self.commands.push(HudCommand::ReturnAndDock);
                        }
                    });
            }
            super::flight_ui::panel(ctx, game);
            if visible {
                // Full-width strip: zero distraction, impossible to miss.
                egui::Area::new(egui::Id::new("dock_hud"))
                    // Above the hotbar strip (~80 px tall) so neither covers the other.
                    .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -112.0])
                    .show(ctx, |ui| {
                        egui::Frame::none()
                            .stroke(egui::Stroke::new(2.0_f32, super::AMBER))
                            .fill(egui::Color32::from_black_alpha(180))
                            .inner_margin(egui::Margin::symmetric(18.0, 10.0))
                            .show(ui, |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.label("Nave-mãe à vista, em órbita estável");
                                    if ui
                                        .button(
                                            egui::RichText::new(" ▲  ACOPLAR À NAVE MÃE ")
                                                .monospace()
                                                .size(20.0),
                                        )
                                        .clicked()
                                    {
                                        game.sounds.push(crate::audio::Sfx::Confirm);
                                        self.commands.push(HudCommand::DockMothership);
                                    }
                                });
                            });
                    });
            }
        });
        self.state
            .handle_platform_output(window, full_output.platform_output);
        for (id, image_delta) in &full_output.textures_delta.set {
            self.renderer
                .update_texture(device, queue, *id, image_delta);
        }
        for id in &full_output.textures_delta.free {
            self.renderer.free_texture(id);
        }
        let run_ms = probe.elapsed().as_secs_f64() * 1000.0;
        let paint_jobs = ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
        let screen = ScreenDescriptor {
            size_in_pixels: target_size,
            pixels_per_point: full_output.pixels_per_point,
        };
        self.renderer
            .update_buffers(device, queue, encoder, &paint_jobs, &screen);
        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("dock hud overlay pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            self.renderer.render(&mut render_pass, &paint_jobs, &screen);
            let total = probe.elapsed().as_secs_f64() * 1000.0;
            if total > 20.0 && std::env::var_os("AETHER_FRAME_LOG").is_some() {
                eprintln!("[HUD SPIKE] total {total:.1} ms: run {run_ms:.1} (minimap {minimap_ms:.1}), textures+draw {:.1}", total - run_ms);
            }
        }
    }
}

/// Creative "Construtor": selection, fill, shapes, clipboard, history, and
/// the world rules, as buttons. Every action uses the block in hand and runs
/// through the same queue as the chat commands.
fn builder_panel(ui: &mut egui::Ui, game: &mut crate::game::Game, radius: &mut f64, height: &mut f64) {
    use crate::builder::Op;
    ui.separator();
    ui.vertical(|ui| {
        let hand = game.inventory.selected_block();
        let hand_name = hand
            .and_then(|v| crate::items::definition(v.id))
            .map_or("nenhum bloco na mão".to_string(), |d| d.name.to_string());
        let selection = match game.builder.size() {
            Some(s) => format!("{}×{}×{} = {} blocos", s[0], s[1], s[2], s[0] * s[1] * s[2]),
            None => "marque dois cantos".into(),
        };
        let (undo, redo) = game.builder.history();
        ui.small(format!(
            "Bloco da mão: {hand_name} · seleção: {selection} · copiados: {} · desfazer {undo} / refazer {redo}",
            game.builder.clipboard_len()
        ));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Canto 1 (mira)").clicked() {
                game.builder.queue(Op::Pos1);
            }
            if ui.button("Canto 2 (mira)").clicked() {
                game.builder.queue(Op::Pos2);
            }
            let has = hand.is_some();
            for (label, op) in [
                ("Preencher", hand.map(Op::Fill)),
                ("Paredes", hand.map(Op::Walls)),
                ("Caixa oca", hand.map(Op::Hollow)),
            ] {
                if ui.add_enabled(has, egui::Button::new(label)).clicked() {
                    if let Some(op) = op {
                        game.builder.queue(op);
                    }
                }
            }
            if ui.button("Esvaziar").clicked() {
                game.builder.queue(Op::Fill(crate::voxel::block::Voxel::AIR));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Slider::new(radius, 1.0..=40.0).text("raio"));
            ui.add(egui::Slider::new(height, 1.0..=128.0).text("altura"));
        });
        ui.horizontal_wrapped(|ui| {
            if let Some(v) = hand {
                if ui.button("Esfera na mira").clicked() {
                    game.builder.queue(Op::Sphere(*radius, v));
                }
                if ui.button("Cilindro na mira").clicked() {
                    game.builder.queue(Op::Cylinder(*radius, *height, v));
                }
            }
            if ui.button("Copiar").clicked() {
                game.builder.queue(Op::Copy);
            }
            if ui.button("Girar 90°").clicked() {
                game.builder.queue(Op::Rotate);
            }
            if ui.button("Colar na mira").clicked() {
                game.builder.queue(Op::Paste);
            }
            if ui.add_enabled(undo > 0, egui::Button::new("Desfazer")).clicked() {
                game.builder.queue(Op::Undo);
            }
            if ui.add_enabled(redo > 0, egui::Button::new("Refazer")).clicked() {
                game.builder.queue(Op::Redo);
            }
        });
        ui.small("Cada ação vale para o bloco no centro da tela (a mira). No chat, /construtor lista os comandos.");
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let mut spectator = game.spectator;
            if ui.checkbox(&mut spectator, "Espectador (atravessa blocos)").changed() {
                game.spectator = spectator;
                game.creative_flying = true;
            }
            let mut flying = game.creative_flying;
            if ui.checkbox(&mut flying, "Voando (G)").changed() {
                game.creative_flying = flying;
            }
            let mut frozen = game.environment.time_frozen;
            if ui.checkbox(&mut frozen, "Parar o dia").changed() {
                game.environment.time_frozen = frozen;
            }
            let mut mobs = game.creative_mobs;
            if ui.checkbox(&mut mobs, "Inimigos").changed() {
                game.creative_mobs = mobs;
                if !mobs {
                    game.enemies.items.clear();
                }
            }
        });
        ui.add(egui::Slider::new(&mut game.fly_speed, 1.0..=10.0).text("velocidade de voo"));
        use crate::simulation::environment::Weather as W;
        ui.horizontal_wrapped(|ui| {
            ui.label("Clima:");
            if ui.selectable_label(game.environment.weather_lock.is_none(), "natural").clicked() {
                game.environment.weather_lock = None;
            }
            for (name, w) in [
                ("limpo", W::Clear),
                ("chuva", W::Rain),
                ("neblina", W::Fog),
                ("tempestade", W::ElectricStorm),
                ("neve", W::CryoBlizzard),
                ("poeira", W::DustStorm),
                ("cinzas", W::AshFall),
            ] {
                if ui.selectable_label(game.environment.weather_lock == Some(w), name).clicked() {
                    game.environment.weather_lock = Some(w);
                    game.environment.weather = w;
                }
            }
        });
    });
}

/// Inventory window width in points: up to 860, never wider than the screen.
fn inventory_width(ctx: &egui::Context) -> f32 {
    (ctx.screen_rect().width() - 32.0).clamp(380.0, 860.0)
}

/// The current objective in one short line, top left. It stays for new
/// players; later it shows when it changes, and J brings it back.
fn objective_line(ctx: &egui::Context, game: &Game, chain: &mut super::crafting_ui::ChainView, y: f32) {
    let text = game.short_objective();
    // What the player pinned speaks louder than the campaign, and stays.
    let goal = game.progress.goal.filter(|_| game.mode != Mode::Ship);
    if text.is_empty() && goal.is_none() {
        return;
    }
    // A lesson already names the keys the player chose.
    let text = if game.training.is_some() { text.as_str().into() } else { game.keymap.prompt(&text) };
    let recalled = game.vesper.current.as_ref().is_some_and(|l| l.key == "step");
    let lesson = game.lesson();
    if goal.is_none() && lesson.is_none() && !(news(ctx, "objective", &text, 14.0) || recalled || game.full_hud || game.hud_stage() < 2) {
        return;
    }
    egui::Area::new(egui::Id::new("objective_line"))
        .anchor(egui::Align2::LEFT_TOP, [14.0, y])
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(egui::Color32::from_rgba_unmultiplied(8, 16, 24, 190))
                .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(60, 120, 140)))
                .rounding(8.0)
                .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                .show(ui, |ui| {
                    ui.set_max_width(330.0);
                    if let Some(goal) = goal {
                        chain.goal_line(ui, game, goal.id);
                        return;
                    }
                    let head = lesson.as_ref().map_or("OBJETIVO".to_owned(), |(n, of, _)| format!("TREINO · {n}/{of}"));
                    ui.label(egui::RichText::new(head).small().strong().color(super::AMBER));
                    ui.label(egui::RichText::new(text.as_ref()).color(egui::Color32::from_rgb(225, 235, 240)));
                    if lesson.is_some() {
                        return;
                    }
                    // The craft that finishes the step is already possible.
                    if game.mode == Mode::Foot && !game.inventory.creative {
                        let tier = game.crafting_tier();
                        let ready = crate::crafting::all_recipes()
                            .filter(|r| crate::crafting::can_craft(&game.inventory, r, tier))
                            .filter(|r| objective_item(game) == Some(r.result))
                            .count();
                        if ready > 0 {
                            ui.label(egui::RichText::new(format!("✔ Materiais prontos: {}, aba Fabricação", game.keymap.now("E"))).small().color(super::good()));
                        }
                    }
                    ui.small(egui::RichText::new(game.keymap.prompt("J: detalhes")).color(egui::Color32::from_gray(130)));
                });
        });
}

/// The item that completes the current guided step, when it is a craft.
fn objective_item(game: &Game) -> Option<u16> {
    match game.progress.next_action().0 {
        "Coleta e ferramentas" => Some(500),
        "Preparar a fundição" => Some(crate::voxel::block::FURNACE),
        "Primeiro abrigo" => Some(crate::voxel::block::DOOR),
        _ => None,
    }
}

/// Top of the craft tab: the recipes the player can make right now, the
/// objective's own item first, so the first pickaxe never means reading the
/// whole list.
fn ready_to_craft(ui: &mut egui::Ui, game: &mut Game, tier: u8, icons: &std::collections::HashMap<u16, egui::TextureHandle>) {
    let goal = objective_item(game);
    let mut ready: Vec<&crate::crafting::Recipe> = crate::crafting::all_recipes()
        .filter(|r| crate::crafting::can_craft(&game.inventory, r, tier))
        // Useful crafts only: plain block conversions crowd out the pickaxe.
        .filter(|r| {
            Some(r.result) == goal
                || crate::crafting::category(r.result) <= 4
                || crate::tools::is_station(r.result)
        })
        .collect();
    if ready.is_empty() {
        return;
    }
    ready.sort_by_key(|r| (Some(r.result) != goal, crate::crafting::category(r.result)));
    ui.separator();
    ui.label(egui::RichText::new("PRONTO PARA FABRICAR").small().strong().color(super::good()));
    ui.horizontal_wrapped(|ui| {
        for recipe in ready.into_iter().take(4) {
            let name = crate::items::definition(recipe.result).map_or(String::new(), |d| d.name);
            let star = if Some(recipe.result) == goal { "★ " } else { "" };
            let button = item_button(&mut game.sounds, icons, recipe.result, 26.0, format!("{star}{}× {name}", recipe.amount));
            if ui.add(button).on_hover_text("Objetivo atual: ★").clicked() {
                let made = crate::crafting::craft_many(&mut game.inventory, recipe, tier, 1);
                if made == 0 {
                    game.chat.log.push(
                        "Fabricação travada: sem espaço ou peso livre na mochila para o resultado."
                            .to_string(),
                    );
                } else {
                    game.sounds.push(crate::audio::Sfx::Confirm);
                    game.spend_craft_energy(made);
                    game.install_print_heads();
                }
            }
        }
    });
}

/// Vesper's moe portrait for her message panel: the bat (or her humanoid
/// form), blinking, with a mouth that opens and closes while she types.
fn vesper_portrait(ui: &mut egui::Ui, bat: &crate::vesper::Bat, accent: egui::Color32) {
    use egui::{vec2, Color32, Shape, Stroke};
    let (rect, _) = ui.allocate_exact_size(vec2(52.0, 52.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let c = rect.center() + vec2(0.0, 3.0);
    let bob = (bat.flap * 0.5).sin() as f32 * 1.2;
    let c = c + vec2(0.0, bob);
    p.rect_filled(rect, 10.0, Color32::from_rgb(20, 30, 40));
    p.rect_stroke(rect, 10.0, Stroke::new(1.0_f32, accent));
    // Always a bat; standing up she wears a pink scarf.
    let (head, ear, inner) = (Color32::from_rgb(70, 52, 88), Color32::from_rgb(70, 52, 88), Color32::from_rgb(220, 128, 158));
    if bat.humanoid {
        p.rect_filled(egui::Rect::from_center_size(c + vec2(0.0, 18.0), vec2(30.0, 6.0)), 3.0, Color32::from_rgb(220, 128, 158));
    }
    // Big bat ears.
    for side in [-1.0_f32, 1.0] {
        let base = c + vec2(side * 9.0, -12.0);
        let tip = c + vec2(side * 14.0, -27.0);
        p.add(Shape::convex_polygon(vec![base + vec2(-6.0, 0.0), base + vec2(6.0, 0.0), tip], ear, Stroke::NONE));
        p.add(Shape::convex_polygon(vec![base + vec2(-3.0, -1.0), base + vec2(3.0, -1.0), tip + vec2(0.0, 5.0)], inner, Stroke::NONE));
    }
    p.circle_filled(c, 16.0, head);
    // Cream muzzle and a tiny pink nose.
    p.circle_filled(c + vec2(0.0, 9.0), 6.0, Color32::from_rgb(238, 222, 210));
    p.circle_filled(c + vec2(0.0, 5.2), 1.3, Color32::from_rgb(220, 128, 158));
    // Big shiny eyes, or a closed line when she blinks.
    for side in [-1.0_f32, 1.0] {
        let e = c + vec2(side * 6.5, -1.0);
        if bat.blink > 4.05 {
            p.line_segment([e + vec2(-3.5, 0.0), e + vec2(3.5, 0.0)], Stroke::new(1.5_f32, Color32::from_rgb(30, 20, 40)));
        } else {
            p.add(Shape::ellipse_filled(e, vec2(3.8, 4.6), Color32::from_rgb(46, 158, 219)));
            p.add(Shape::ellipse_filled(e + vec2(0.0, 1.3), vec2(2.2, 2.6), Color32::from_rgb(15, 40, 76)));
            p.circle_filled(e + vec2(-side * 1.2, -1.8), 1.3, Color32::WHITE);
        }
        p.add(Shape::ellipse_filled(c + vec2(side * 11.0, 5.0), vec2(3.2, 1.6), Color32::from_rgba_unmultiplied(250, 140, 160, 170)));
    }
    // Mouth: a small "v" when closed, an open oval while she talks.
    let m = c + vec2(0.0, 7.0);
    let open = bat.mouth as f32;
    if open > 0.12 {
        p.add(Shape::ellipse_filled(m, vec2(2.6, 0.8 + 2.6 * open), Color32::from_rgb(90, 22, 40)));
    } else {
        p.line_segment([m + vec2(-2.5, -0.5), m], Stroke::new(1.2_f32, Color32::from_rgb(60, 20, 35)));
        p.line_segment([m, m + vec2(2.5, -0.5)], Stroke::new(1.2_f32, Color32::from_rgb(60, 20, 35)));
        p.add(Shape::convex_polygon(vec![m + vec2(1.0, -0.3), m + vec2(2.6, -0.3), m + vec2(1.8, 2.2)], Color32::WHITE, Stroke::NONE));
    }
}

/// The frozen genetic bank some cores keep.
fn bank_section(ui: &mut egui::Ui, game: &mut Game, dark: f64, powered: bool) {
    use crate::genetics::LOCI;
    let bank = game.gene_bank();
    if bank.is_empty() {
        return;
    }
    ui.label(egui::RichText::new("Cofre genético").strong());
    let legible: u32 = bank.iter().map(|f| f.legible.count_ones()).sum();
    let share = 100 * legible / (LOCI * bank.len() as u32);
    ui.label(match (powered, dark > 0.0) {
        (true, false) => format!("{} espécie(s) perdida(s), sempre no frio: {share}% legível.", bank.len()),
        (true, true) => format!("{} espécie(s) perdida(s). Ficou {dark:.0} ano(s) sem energia: {share}% legível.", bank.len()),
        (false, _) => format!("{} espécie(s) perdida(s), descongelando há {dark:.0} ano(s): {share}% legível. Sem energia, continua se perdendo.", bank.len()),
    });
    if game.bank_copied() {
        ui.small("Já copiado para o laboratório da Lázaro-09.");
    } else if ui.add_enabled(legible > 0, egui::Button::new("Copiar os genomas")).clicked() {
        game.copy_bank();
    }
    ui.separator();
}

/// Panel of an ancient installation's core.
fn core_window(ctx: &egui::Context, game: &mut Game) {
    use crate::automata::{Order, CELL_YEARS, STORE};
    let (Some(state), Some(near)) = (game.works_state(), &game.works) else {
        game.core_open = false;
        return;
    };
    let (name, product, claimed) = (near.site.name.clone(), near.site.product, near.claimed(game));
    let fallen = near.fallen();
    let item = crate::items::definition(product).map_or_else(String::new, |d| d.name);
    let cells: u32 = game.inventory.slots.iter().filter(|s| s.id == crate::tools::RTG_CELL).map(|s| u32::from(s.count)).sum();
    let mut open = true;
    egui::Window::new(format!("Núcleo · {name}"))
        .id(egui::Id::new("core_window"))
        .open(&mut open)
        .default_width(420.0)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            if state.powered() {
                ui.colored_label(super::AMBER, format!("Ligado · {} · energia para {:.0} ano(s) neste ritmo", state.order.label(), state.years_left()));
            } else {
                ui.colored_label(egui::Color32::from_rgb(200, 90, 80), "Apagado · os drones pararam");
            }
            ui.label(format!("Depósito: {:.0} de {STORE:.0} · {item}", state.goods.floor()));
            if fallen != Some(0) {
                ui.label(format!("Prédio restaurado: {:.0}%{}", state.mended * 100.0, fallen.map_or(String::new(), |n| format!(" · {n} blocos caídos"))));
            }
            ui.separator();
            if !claimed {
                ui.label("Esta instalação ainda segue ordens de quem a construiu. Assuma o controle para dar as suas.");
                if ui.button("Assumir o controle").clicked() {
                    game.claim_core();
                }
                return;
            }
            bank_section(ui, game, state.dark, state.powered());
            let crop = game.core_crop();
            if let Some(s) = &crop {
                super::feral_ui::core_section(ui, s);
            }
            for order in Order::ALL.into_iter().filter(|o| *o != Order::Contain || crop.is_some()) {
                if ui.add_enabled(state.powered(), egui::RadioButton::new(state.order == order, order.label())).clicked() {
                    game.order_core(order);
                }
                ui.small(order.about());
            }
            ui.separator();
            ui.horizontal(|ui| {
                let feed = ui.add_enabled((cells > 0 || game.inventory.creative) && !state.full(), egui::Button::new(format!("Instalar célula RTG (+{CELL_YEARS:.0} anos)")));
                if feed.on_disabled_hover_text(if state.full() { "O núcleo está cheio." } else { "Você não tem uma célula RTG na mochila." }).clicked() {
                    game.feed_core();
                }
                if ui.add_enabled(state.goods >= 1.0, egui::Button::new("Recolher o depósito")).clicked() {
                    game.collect_core();
                }
            });
            ui.small("O trabalho continua enquanto você viaja, até a energia acabar.");
        });
    game.core_open &= open;
}
