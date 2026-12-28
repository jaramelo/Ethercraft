//! The cores in the expedition page, drawn as columns, and what they point at
//! on the small map.
use crate::{
    game::{sensors::metres, strata::block_name, Game},
    strata::{Core, Layer, Trace, DEPTH, DIARY_YEARS},
    universe::tectonics,
    voxel::block::Voxel,
};
use egui::{pos2, vec2, Color32, Pos2, Rect, RichText, Stroke};
use glam::DVec3;

const FOUND: Color32 = Color32::from_rgb(240, 214, 120);
/// Height of the soil and of the rock, in points.
const SOIL: f32 = 90.0;
const ROCK: f32 = 180.0;
const WIDE: f32 = 46.0;

fn color(trace: Trace) -> Color32 {
    let [r, g, b] = match trace {
        Trace::Charcoal => [24, 22, 24],
        Trace::Barren => [168, 176, 84],
        Trace::Debris => [226, 206, 158],
        Trace::Ash => [150, 150, 158],
        Trace::Dust => [120, 104, 150],
        Trace::Glass => [92, 214, 186],
        Trace::Pollen => [244, 200, 60],
        Trace::Human => [214, 92, 66],
    };
    Color32::from_rgb(r, g, b)
}

fn block_color(id: u16) -> Color32 {
    if id == 0 {
        return Color32::from_rgb(8, 10, 14);
    }
    let [r, g, b] = crate::rendering::scene::voxel_color(id).map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
    Color32::from_rgb(r, g, b)
}

fn draw(ui: &mut egui::Ui, core: &Core) {
    let soil = !core.layers.is_empty();
    let tall = ROCK + if soil { SOIL + 6.0 } else { 0.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(WIDE, tall), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let mut top = rect.top();
    if soil {
        // The first metres, magnified: years go down.
        let bed = Rect::from_min_size(rect.min, vec2(WIDE, SOIL));
        painter.rect_filled(bed, 2.0, Color32::from_rgb(92, 68, 46));
        for l in &core.layers {
            let thick = (1.0 + l.cm as f32 * 0.8).min(5.0);
            if let Some(years) = l.years {
                let mut age = years;
                while age < DIARY_YEARS {
                    let y = bed.top() + 1.0 + age as f32 / DIARY_YEARS as f32 * (SOIL - 6.0);
                    painter.rect_filled(Rect::from_min_size(pos2(bed.left(), y), vec2(WIDE, thick)), 0.0, color(l.trace));
                    let Some(every) = l.every else { break };
                    age += every;
                }
            } else {
                // Undated: grains all the way down, more of them when thicker.
                let n = (l.cm * 1.5).clamp(6.0, 40.0) as u64;
                for k in 0..n {
                    let h = crate::core::seed::mix64(l.key ^ k);
                    let at = |shift: u32, span: f32| (h >> shift & 0xffff) as f32 / 65535.0 * span;
                    painter.rect_filled(Rect::from_min_size(bed.min + vec2(at(0, WIDE - 2.0), at(16, SOIL - 2.0)), vec2(2.0, 2.0)), 0.0, color(l.trace));
                }
            }
        }
        top += SOIL + 6.0;
    }
    let metre = ROCK / f32::from(DEPTH);
    for (id, from, metres) in core.depths() {
        let run = Rect::from_min_size(pos2(rect.left(), top + f32::from(from) * metre), vec2(WIDE, f32::from(metres) * metre));
        painter.rect_filled(run, 0.0, block_color(id));
        painter.line_segment([run.left_top(), run.right_top()], Stroke::new(0.5_f32, Color32::from_black_alpha(110)));
    }
}

fn describe(game: &Game, core: &Core, l: &Layer, found: bool) -> String {
    let now = game.world_year();
    let mut text = l.trace.label().to_string();
    if let Some(age) = l.years {
        text += &format!(" · há {:.0} ano(s)", age + now - core.year);
    }
    if let (Some(every), Some(next)) = (l.every, l.next(core.year, now)) {
        if l.years.is_some_and(|y| y + now - core.year > every) {
            text = format!("{} · há {:.0} ano(s)", l.trace.label(), every - next);
        }
        text += &format!(", a cada {every:.0}; próximo em {next:.0}");
    }
    if let Some(far) = l.far {
        text += &format!(" · {:.1} cm, origem a {}", l.cm, metres(far)).replace('.', ",");
        if found {
            text += &format!(": {}", l.name);
        }
    }
    if l.trace == Trace::Ash {
        let day = game.day_now();
        text += &format!(" · próxima erupção em {:.1} dias", tectonics::next_eruption_of(l.key, day) - day).replace('.', ",");
    }
    text
}

pub(super) fn show(ui: &mut egui::Ui, game: &mut Game) {
    let here: Vec<Core> = game.progress.memory.cores.iter().rev().filter(|c| c.planet == game.planet.seed).cloned().collect();
    if here.is_empty() {
        return;
    }
    let sources = game.core_sources();
    let mut drop = None;
    egui::CollapsingHeader::new(format!("Testemunhos do solo · {} neste mundo", here.len())).id_source("strata").default_open(true).show(ui, |ui| {
        for s in &sources {
            ui.colored_label(FOUND, format!("{} · {} · {}", s.trace.label(), s.name, game.bearing_text(s.at.normalize() * game.astronaut.length())));
        }
        if sources.is_empty() && here.iter().any(|c| c.layers.iter().any(|l| l.far.is_some())) {
            ui.small("Três furos a pelo menos 250 m um do outro, fora de uma linha, acham a origem de uma camada.");
        }
        for (i, core) in here.iter().enumerate() {
            let ground = core.at.normalize() * game.astronaut.length();
            let title = format!("Testemunho {}  {}", core.number, game.bearing_text(ground));
            egui::CollapsingHeader::new(RichText::new(title).strong()).id_source(("core", core.number)).default_open(i == 0).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    draw(ui, core);
                    ui.vertical(|ui| {
                        for l in &core.layers {
                            ui.horizontal_wrapped(|ui| {
                                let (dot, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
                                ui.painter().rect(dot, 1.0, color(l.trace), Stroke::new(1.0_f32, Color32::from_gray(120)));
                                ui.label(describe(game, core, l, sources.iter().any(|s| s.key == l.key)));
                            });
                        }
                        ui.separator();
                        for (id, from, metres) in rows(core) {
                            let what = format!("{from} a {} m: {}", from + metres, block_name(id));
                            let ore = Voxel { id, orientation: 0, state_data: 0 }.is_ore();
                            if ore || (id == 0 && metres > 1) {
                                ui.colored_label(FOUND, what);
                            } else {
                                ui.small(what);
                            }
                        }
                        if ui.small_button("Descartar").clicked() {
                            drop = Some(core.number);
                        }
                    });
                });
            });
        }
    });
    if let Some(number) = drop {
        let planet = game.planet.seed;
        game.progress.memory.cores.retain(|c| c.planet != planet || c.number != number);
    }
}

/// What is worth a line: the thick beds, every ore and every void.
fn rows(core: &Core) -> Vec<(u16, u16, u16)> {
    let mut all: Vec<_> = core.depths().collect();
    if all.len() > 12 {
        all.retain(|(id, _, m)| *m > 2 || *id == 0 || Voxel { id: *id, orientation: 0, state_data: 0 }.is_ore());
        all.truncate(14);
    }
    all
}

/// `spot` turns a place into an offset from the middle of the map.
pub(super) fn marks(painter: &egui::Painter, rect: Rect, game: &Game, spot: impl Fn(DVec3) -> egui::Vec2) {
    let limit = rect.width() * 0.46;
    let lift = |at: DVec3| at.normalize() * game.astronaut.length();
    for c in game.progress.memory.cores.iter().filter(|c| c.planet == game.planet.seed) {
        let v = spot(lift(c.at));
        if v.length() <= limit {
            painter.circle(rect.center() + v, 2.5, Color32::from_rgb(196, 150, 96), Stroke::new(1.0_f32, Color32::BLACK));
        }
    }
    for s in game.core_sources() {
        let v = spot(lift(s.at));
        let (v, faint) = if v.length() > limit { (v.normalized() * limit, 0.85) } else { (v, 1.0) };
        let c: Pos2 = rect.center() + v;
        let r = 5.0;
        painter.add(egui::Shape::convex_polygon(vec![c + vec2(0.0, -r), c + vec2(r, 0.0), c + vec2(0.0, r), c + vec2(-r, 0.0)], color(s.trace).gamma_multiply(faint), Stroke::new(1.0_f32, Color32::WHITE)));
    }
}
