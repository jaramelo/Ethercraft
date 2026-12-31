//! Global equirectangular orbital survey. Samples the same spherical biome
//! generator as the voxels; no voxel chunks are generated for this overview.
use crate::{
    core::math::Vec3d,
    game::Game,
    universe::{biome::Biome, planet::PlanetGenerator},
};
use glam::DVec3;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    mpsc, Arc,
};

const WIDTH: usize = 512;
/// Closest zoom: some 9 km across on an Earth-sized world, for ways on foot.
const LOCAL: u32 = 4096;
const HEIGHT: usize = 256;

pub fn direction(u: f64, v: f64) -> DVec3 {
    let lon = (u - 0.5) * std::f64::consts::TAU;
    let lat = (0.5 - v) * std::f64::consts::PI;
    // North up and east to the right, as `core::compass` has them.
    DVec3::new(lat.cos() * lon.cos(), -lat.sin(), -lat.cos() * lon.sin())
}
fn coordinates(d: DVec3) -> egui::Vec2 {
    let d = d.normalize();
    egui::vec2(
        ((-d.z).atan2(d.x) / std::f64::consts::TAU + 0.5) as f32,
        (0.5 + d.y.asin() / std::f64::consts::PI) as f32,
    )
}
fn biome_at(generator: &PlanetGenerator, d: DVec3, radius: f64) -> Biome {
    // A biome survey does not need sub-pixel drainage plans at 131072
    // unrelated locations; avoid evicting the player's local stream cache.
    let r = generator.macro_surface_radius(Vec3d::new(d.x, d.y, d.z), radius);
    generator.biome_at(Vec3d::new(d.x * r, d.y * r, d.z * r))
}
/// Shades a macro colour by sub-biome: same hue family, distinct value and a
/// small hue offset, so the detailed map still reads as its macro-biome.
fn sub_tint(c: [f32; 3], kind: crate::universe::ecology::SubBiome) -> [f32; 3] {
    let k = kind as u32;
    let value = 0.62 + (k * 7 % 9) as f32 * 0.09;
    let hue = [
        [1.0, 0.92, 0.85],
        [0.88, 1.0, 0.9],
        [0.9, 0.92, 1.0],
        [1.0, 1.0, 0.82],
    ][(k % 4) as usize];
    [0, 1, 2].map(|i| (c[i] * value * hue[i]).clamp(0.0, 1.0))
}
struct Survey {
    image: egui::ColorImage,
    legend: Vec<(u16, usize)>,
    rivers: Vec<DVec3>,
    landmarks: Vec<(DVec3, String)>,
}
#[derive(Default)]
pub struct PlanetScanner {
    pub open: bool,
    seed: Option<u64>,
    /// Land surveyed when the picture was made.
    surveyed: usize,
    result: Option<mpsc::Receiver<Survey>>,
    rows: Arc<AtomicUsize>,
    texture: Option<egui::TextureHandle>,
    legend: Vec<(u16, usize)>,
    zoom: u32,
    center: egui::Vec2,
    /// Toggle for the structure finder overlay (formations).
    pub structure_finder: bool,
    /// Toggle for the ruin & underground dungeon transponder overlay.
    pub ruin_finder: bool,
    /// Toggle for extraordinary wonders, cathedrals, temples & post-human villages.
    pub wonder_finder: bool,
    /// Off by default: the map shows only macro-biomes. On, each macro
    /// colour is shaded by its regional sub-biome.
    pub subbiomes: bool,
    /// Atlas layer: shades the map by altitude.
    pub relief: bool,
    /// Atlas layers drawn from the last survey (regional zoom only).
    rivers: Vec<DVec3>,
    landmarks: Vec<(DVec3, String)>,
    structure_markers: Vec<DVec3>,
    ruin_markers: Vec<(DVec3, crate::universe::ruins::Kind)>,
    wonder_markers: Vec<(DVec3, crate::universe::wonders::WonderKind)>,
}
impl PlanetScanner {
    pub fn open_map(&mut self, direction: DVec3) {
        self.focus_region(direction);
        self.zoom = 64;
    }

    /// The closest view around `direction`.
    pub fn focus_local(&mut self, direction: DVec3) {
        self.focus_region(direction);
        self.zoom = LOCAL;
    }

    pub fn focus_region(&mut self, direction: DVec3) {
        self.open = true;
        self.zoom = 512;
        self.seed = None;
        self.texture = None;
        self.center = coordinates(direction);
        self.center.y = self.center.y.clamp(0.5 / 512.0, 1.0 - 0.5 / 512.0);
    }
    pub fn show(&mut self, ctx: &egui::Context, game: &mut Game) {
        if !self.open {
            return;
        }
        if self.zoom == 0 || self.seed.is_some_and(|seed| seed != game.planet.seed) {
            self.zoom = 1;
            self.center = egui::vec2(0.5, 0.5);
        }
        let creative = game.knows_the_land();
        let (surveyed, area) = game.progress.explored.area(game.planet.seed);
        // New land under the feet refreshes the close views.
        if self.zoom >= 512 && self.result.is_none() && self.surveyed != surveyed {
            self.seed = None;
        }
        if self.seed != Some(game.planet.seed) {
            self.surveyed = surveyed;
            let seen = (self.zoom >= 512 && !creative).then(|| game.progress.explored.seen(game.planet.seed, game.planet.radius_m));
            self.seed = Some(game.planet.seed);
            self.legend.clear();
            self.structure_markers.clear();
            self.ruin_markers.clear();
            self.wonder_markers.clear();
            self.rows = Arc::new(AtomicUsize::new(0));
            let rows = self.rows.clone();
            let (tx, rx) = mpsc::sync_channel(1);
            self.result = Some(rx);
            let seed = game.planet.seed;
            let radius = game.planet.radius_m;
            let zoom = self.zoom;
            let center = self.center;
            let detail = self.subbiomes && crate::universe::formation::subbiomes(seed);
            let relief = self.relief;
            std::thread::Builder::new()
                .name("orbital-survey".into())
                .spawn(move || {
                    crate::core::threads::lower_current_priority();
                    let generator = PlanetGenerator::new(seed);
                    let started = std::time::Instant::now();
                    let workers = std::thread::available_parallelism()
                        .map_or(2, |n| n.get())
                        .saturating_sub(2)
                        .max(1);
                    let sea = generator.sea();
                    let mut pixels = vec![egui::Color32::BLACK; WIDTH * HEIGHT];
                    let mut counts = std::collections::BTreeMap::<u16, usize>::new();
                    let band = (HEIGHT / workers).max(1);
                    let (shared, done, seen) = (&generator, &rows, &seen);
                    // Land nobody saw from close by comes in kilometre-wide
                    // squares, paler: an estimate made from orbit.
                    let block = ((WIDTH as f64 * f64::from(zoom)) / (std::f64::consts::TAU * radius / 1000.0)).round().max(1.0) as usize;
                    std::thread::scope(|scope| {
                        let mut tasks = Vec::new();
                        for (index, slice) in pixels.chunks_mut(band * WIDTH).enumerate() {
                            tasks.push(scope.spawn(move || {
                                crate::core::threads::lower_current_priority();
                                let mut local = std::collections::BTreeMap::<u16, usize>::new();
                                for (row, line) in slice.chunks_mut(WIDTH).enumerate() {
                                    let y = index * band + row;
                                    for (x, pixel) in line.iter_mut().enumerate() {
                                        let place = |x: f64, y: f64| direction(
                                            (center.x as f64 + (x / WIDTH as f64 - 0.5) / zoom as f64).rem_euclid(1.0),
                                            center.y as f64 + (y / HEIGHT as f64 - 0.5) / zoom as f64,
                                        );
                                        let exact = place(x as f64 + 0.5, y as f64 + 0.5);
                                        let known = seen.as_ref().is_none_or(|s| s.holds(exact * radius));
                                        let d = if known {
                                            exact
                                        } else {
                                            let middle = |v: usize| (v / block * block) as f64 + block as f64 * 0.5;
                                            place(middle(x), middle(y))
                                        };
                                        // Biome and open sea only: streams are
                                        // below one pixel at this scale.
                                        let surface = d * radius;
                                        let biome = shared
                                            .biome_at(Vec3d::new(surface.x, surface.y, surface.z));
                                        *local.entry(biome.surface_id()).or_insert(0) += 1;
                                        let ground = shared.macro_surface_radius(Vec3d::new(d.x, d.y, d.z), radius);
                                        let flooded = sea.and_then(|(id, level)| (ground < radius + level).then_some(id));
                                        // Altitude band −130..+500 m mapped to 55..115 % brightness.
                                        let shade = if relief && flooded.is_none() {
                                            (0.55 + 0.6 * ((ground - radius + 130.0) / 630.0).clamp(0.0, 1.0)) as f32
                                        } else {
                                            1.0
                                        };
                                        let c = flooded
                                            .and_then(crate::universe::liquid::get)
                                            .map_or_else(
                                                || {
                                                    if crate::universe::formation::is_flesh_world(
                                                        seed,
                                                    ) {
                                                        let ridge =
                                                            crate::universe::planet::value_noise(
                                                                seed,
                                                                0x4f53_5349,
                                                                Vec3d::new(
                                                                    surface.x, surface.y, surface.z,
                                                                ),
                                                                1.0 / 280.0,
                                                            );
                                                        return if ridge > 0.45 {
                                                            [0.88, 0.84, 0.74]
                                                        } else {
                                                            [0.62, 0.16, 0.21]
                                                        };
                                                    }
                                                    let c = biome.color_rgb();
                                                    if !detail {
                                                        return c;
                                                    }
                                                    let p =
                                                        Vec3d::new(surface.x, surface.y, surface.z);
                                                    let kind = crate::universe::ecology::region(
                                                        seed, biome, p,
                                                    )
                                                    .kind;
                                                    sub_tint(c, kind)
                                                },
                                                |l| l.rgb,
                                            )
                                            .map(|v| if known { v } else { v * 0.6 + 0.12 })
                                            .map(|v| (v * shade * 255.0).clamp(0.0, 255.0) as u8);
                                        *pixel = egui::Color32::from_rgb(c[0], c[1], c[2]);
                                    }
                                    done.fetch_add(1, Ordering::Relaxed);
                                }
                                local
                            }));
                        }
                        for task in tasks {
                            for (id, n) in task.join().expect("survey band") {
                                *counts.entry(id).or_insert(0) += n;
                            }
                        }
                    });
                    eprintln!(
                        "[SCANNER] varredura em {:.2} s",
                        started.elapsed().as_secs_f32()
                    );
                    let mut legend: Vec<_> = counts.into_iter().collect();
                    legend.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
                    // Rivers and catalogued wonders are kilometre-scale: only
                    // the regional views list them (one 512 m tile per sample).
                    let (mut rivers, mut landmarks) = (Vec::new(), Vec::new());
                    if zoom >= 64 {
                        let mid = direction(center.x as f64, center.y as f64) * radius;
                        let reach = std::f64::consts::PI * radius / zoom as f64;
                        landmarks = crate::universe::landmarks_v9::sites_within(&generator, radius, mid, reach)
                            .into_iter()
                            .map(|s| (s.center, s.def().name.clone()))
                            .collect();
                        if zoom >= 512 {
                            for gy in 0..24 {
                                for gx in 0..48 {
                                    let d = direction(
                                        (center.x as f64 + ((gx as f64 + 0.5) / 48.0 - 0.5) / zoom as f64).rem_euclid(1.0),
                                        center.y as f64 + ((gy as f64 + 0.5) / 24.0 - 0.5) / zoom as f64,
                                    );
                                    rivers.extend(crate::universe::hydrology::survey(&generator, radius, d * radius));
                                }
                            }
                        }
                    }
                    let _ = tx.send(Survey {
                        image: egui::ColorImage {
                            size: [WIDTH, HEIGHT],
                            pixels,
                        },
                        legend,
                        rivers,
                        landmarks,
                    });
                })
                .expect("survey worker");
        }
        if let Some(rx) = &self.result {
            if let Ok(survey) = rx.try_recv() {
                self.texture = Some(ctx.load_texture(
                    "planetary-survey",
                    survey.image,
                    egui::TextureOptions::NEAREST,
                ));
                self.legend = survey.legend;
                self.rivers = survey.rivers;
                self.landmarks = survey.landmarks;
                self.result = None;
            }
        }
        let mut open = self.open;
        egui::Window::new("SCANNER ORBITAL · mapa global de biomas")
            .open(&mut open).default_width(760.0).resizable(true)
            .anchor(egui::Align2::CENTER_CENTER,[0.0,0.0])
            // Small screens scroll instead of losing the button to land.
            .vscroll(true).default_height(ctx.screen_rect().height() - 60.0).max_height(ctx.screen_rect().height() - 60.0).show(ctx,|ui| {
                let orbital = game.altitude() > 120.0 && game.mode != crate::game::Mode::Foot;
                let class=game.planet.class();
                let air=game.planet.atmosphere();
                ui.label(format!("{} · {} · {:.0} °C · {:.2} atm · norte no topo",game.navigation.body_label(game.active_planet),class.name,air.surface_temperature_k-273.15,air.surface_pressure_pa/101_325.0));
                if !game.planet.landable() {
                    ui.label("Envelope de hidrogênio/hélio. Sem superfície sólida acessível ao SSTO.");
                    return;
                }
                let aim = game.landing_site.map(DVec3::from_array).unwrap_or_else(|| game.position().normalize());
                let surveyed_here = creative || game.progress.explored.holds(game.planet.seed, game.planet.radius_m, aim * game.planet.radius_m);
                if crate::universe::formation::modern(game.planet.seed) {
                    let d = game.landing_site.map(DVec3::from_array).unwrap_or_else(|| game.position().normalize());
                    let p = d * game.planet.radius_m;
                    let p = crate::core::math::Vec3d::new(p.x,p.y,p.z);
                    let province = crate::universe::geology::province(game.planet.seed,p);
                    let habitat = crate::universe::ecology::sample(game.planet.seed,p);
                    if crate::universe::formation::subbiomes(game.planet.seed) {
                        let local=crate::universe::ecology::community(&game.generator,game.planet.radius_m,DVec3::new(p.x,p.y,p.z));
                        ui.label(format!("{} do destino: {} · cobertura vegetal potencial {:.0}%",if surveyed_here {"Sub-bioma"} else {"Estimativa orbital"},local.kind.label(),local.cover*100.0));
                        let v = local.variant;
                        if surveyed_here { ui.small(format!(
                            "Variante hierárquica {:02}/40 · célula ~{:.0} m · flora ×{:.2} · altura ×{:.2} · solo exposto {:.0}%{}",
                            v.slot + 1,
                            v.radius_m * 2.0,
                            v.flora_density,
                            v.tree_height,
                            v.surface_mix * 100.0,
                            if v.emissive > 0.0 { " · BIOLUMINESCENTE" } else { "" }
                        )); } else { ui.small("Passe por lá, a pé ou voando baixo, para levantar os detalhes deste ponto."); }
                    }
                    ui.small(format!("{} · cobertura florestal potencial {:.0}% · umidade {:.0}%", province.label(),habitat.forest*100.0,habitat.moisture*100.0));
                    ui.small("Indícios regionais, não garantia de jazida. Recursos comuns também existem fora dos depósitos ricos.");
                }
                ui.horizontal(|ui| {
                    for (zoom,label) in [(1,"GLOBO"),(8,"8×"),(64,"64×"),(512,"512×"),(LOCAL,"LOCAL")] {
                        if ui.add_enabled(self.result.is_none(),egui::Button::new(label).selected(self.zoom==zoom)).clicked() {
                            self.zoom=zoom;
                            self.center=if zoom==1 {egui::vec2(0.5,0.5)} else {coordinates(game.landing_site.map(DVec3::from_array).unwrap_or_else(||game.position()))};
                            let half=0.5/zoom as f32;
                            self.center.y=self.center.y.clamp(half,1.0-half);
                            self.seed=None; self.texture=None;
                            ctx.request_repaint();
                        }
                    }
                    ui.label("Zoom centrado no destino marcado");
                });
                ui.horizontal(|ui| {
                    if ui
                        .button(if self.structure_finder {
                            "ESTRUTURAS: ON"
                        } else {
                            "ESTRUTURAS: OFF"
                        })
                        .clicked()
                    {
                        self.structure_finder = !self.structure_finder;
                        if self.structure_finder {
                            self.structure_markers = crate::universe::formations::discover(
                                &game.generator,
                                game.planet.radius_m,
                                game.astronaut,
                            )
                            .into_iter()
                            .map(|f| f.center)
                            .collect();
                        } else {
                            self.structure_markers.clear();
                        }
                    }
                    if self.structure_finder {
                        ui.small(format!("{} estruturas próximas", self.structure_markers.len()));
                    }
                    let focus_pos = game
                        .landing_site
                        .map(|s| {
                            let d = DVec3::from_array(s).normalize();
                            d * game.generator.surface_radius(
                                crate::core::math::Vec3d::new(d.x, d.y, d.z),
                                game.planet.radius_m,
                            )
                        })
                        .unwrap_or_else(|| game.position().normalize() * game.planet.radius_m);
                    if ui
                        .button(if self.ruin_finder {
                            "RUÍNAS / DUNGEONS: ON"
                        } else {
                            "RUÍNAS / DUNGEONS: OFF"
                        })
                        .clicked()
                    {
                        self.ruin_finder = !self.ruin_finder;
                        if self.ruin_finder {
                            self.ruin_markers = crate::universe::ruins::discover(
                                &game.generator,
                                game.planet.radius_m,
                                focus_pos,
                                4,
                            );
                        } else {
                            self.ruin_markers.clear();
                        }
                    }
                    if self.ruin_finder {
                        ui.small(format!("{} ruínas no setor", self.ruin_markers.len()));
                        if ui.button("Marcar ruína mais próxima").clicked() {
                            if let Some((site, _, _)) = crate::universe::ruins::nearest_info(
                                &game.generator,
                                game.planet.radius_m,
                                focus_pos,
                                5,
                            ) {
                                game.landing_site = Some(game.landing_marker(site));
                            }
                        }
                    }
                    if ui
                        .button(if self.wonder_finder {
                            "MARAVILHAS / VILAS: ON"
                        } else {
                            "MARAVILHAS / VILAS: OFF"
                        })
                        .clicked()
                    {
                        self.wonder_finder = !self.wonder_finder;
                        if self.wonder_finder {
                            self.wonder_markers = crate::universe::wonders::discover(
                                &game.generator,
                                game.planet.radius_m,
                                focus_pos,
                                4,
                            );
                        } else {
                            self.wonder_markers.clear();
                        }
                    }
                    if self.wonder_finder {
                        ui.small(format!("{} maravilhas/vilas", self.wonder_markers.len()));
                        if ui.button("Marcar maravilha próxima").clicked() {
                            if let Some((site, _, _)) = crate::universe::wonders::nearest_info(
                                &game.generator,
                                game.planet.radius_m,
                                focus_pos,
                                5,
                            ) {
                                game.landing_site = Some(game.landing_marker(site));
                            }
                        }
                    }
                    if crate::universe::formation::subbiomes(game.planet.seed)
                        && ui
                            .add_enabled(
                                self.result.is_none(),
                                egui::Button::new(if self.subbiomes {
                                    "SUB-BIOMAS: ON"
                                } else {
                                    "SUB-BIOMAS: OFF"
                                })
                                .selected(self.subbiomes),
                            )
                            .clicked()
                    {
                        self.subbiomes = !self.subbiomes;
                        self.seed = None;
                        self.texture = None;
                        ctx.request_repaint();
                    }
                    if ui
                        .add_enabled(
                            self.result.is_none(),
                            egui::Button::new(if self.relief { "RELEVO: ON" } else { "RELEVO: OFF" }).selected(self.relief),
                        )
                        .clicked()
                    {
                        self.relief = !self.relief;
                        self.seed = None;
                        self.texture = None;
                        ctx.request_repaint();
                    }
                });
                if let Some(texture) = &self.texture {
                    ui.label(if self.zoom==1 {"Globo inteiro: cada cor é um bioma. Clique para marcar o destino da SSTO."} else {"Biomas amostrados da região. Clique para marcar o destino."});
                    if creative {
                        ui.small("Modo criativo: o mapa mostra tudo em detalhe.");
                    } else {
                        let area = format!("{area:.0} km² levantados por você neste mundo");
                        ui.small(if self.zoom >= 512 { format!("Nítido: terreno por onde você passou. Pálido, em quadrados: estimativa feita da órbita. {area}.") } else { format!("Estimativa feita da órbita. {area}; aproxime para ver onde.") });
                    }
                    // Leaves room below for the marks and the way to them.
                    let width = ui.available_width().min((ctx.screen_rect().height() - 380.0) * 2.0).clamp(360.0,900.0);
                    let response = ui.add(egui::Image::new((texture.id(),egui::vec2(width,width*0.5))).sense(egui::Sense::click()));
                    let rect = response.rect;
                    let (center, zoom) = (self.center, self.zoom as f32);
                    let project = |d| {
                        let uv=coordinates(d);
                        let dx=(uv.x-center.x+0.5).rem_euclid(1.0)-0.5;
                        rect.min+(egui::vec2(dx,uv.y-center.y)*zoom+egui::vec2(0.5,0.5))*rect.size()
                    };
                    let p = &ui.painter().clone();
                    for i in 1..8 {let x=rect.left()+rect.width()*i as f32/8.0; p.vline(x,rect.y_range(),egui::Stroke::new(0.5_f32,egui::Color32::from_white_alpha(55)));}
                    for i in 1..4 {let y=rect.top()+rect.height()*i as f32/4.0; p.hline(rect.x_range(),y,egui::Stroke::new(0.5_f32,egui::Color32::from_white_alpha(55)));}
                    if let Some(grid)=&game.mothership {
                        let at=project(grid.hull_center());
                        if rect.contains(at) {p.circle_filled(at,4.0,egui::Color32::from_rgb(80,210,255));}
                    }
                    if self.structure_finder {
                        for marker in &self.structure_markers {
                            let at = project(*marker);
                            if rect.contains(at) {
                                p.circle_filled(at, 3.0, egui::Color32::from_rgb(255, 120, 60));
                                p.circle_stroke(at, 3.0, egui::Stroke::new(1.0_f32, egui::Color32::BLACK));
                            }
                        }
                    }
                    if self.ruin_finder {
                        for (marker, _kind) in &self.ruin_markers {
                            let at = project(*marker);
                            if rect.contains(at) {
                                p.circle_filled(at, 4.0, egui::Color32::from_rgb(235, 85, 255));
                                p.circle_stroke(at, 4.0, egui::Stroke::new(1.2_f32, egui::Color32::BLACK));
                            }
                        }
                    }
                    for marker in &self.rivers {
                        let at = project(*marker);
                        if rect.contains(at) {
                            p.circle_filled(at, 1.5, egui::Color32::from_rgb(70, 150, 255));
                        }
                    }
                    let mut hovered_landmark = None;
                    for (marker, name) in &self.landmarks {
                        let at = project(*marker);
                        if rect.contains(at) {
                            p.rect_filled(egui::Rect::from_center_size(at, egui::vec2(6.0, 6.0)), 1.0, egui::Color32::from_rgb(255, 240, 150));
                            if response.hover_pos().is_some_and(|h| h.distance(at) < 8.0) {
                                let known = creative || game.progress.explored.holds(game.planet.seed, game.planet.radius_m, *marker);
                                hovered_landmark = Some(if known { format!("Maravilha: {name}") } else { "Sinal forte visto da órbita. Vá até lá para saber o que é.".into() });
                            }
                        }
                    }
                    if let Some(name) = hovered_landmark {
                        response.clone().on_hover_text(name);
                    }
                    if self.wonder_finder {
                        for (marker, _kind) in &self.wonder_markers {
                            let at = project(*marker);
                            if rect.contains(at) {
                                p.circle_filled(at, 4.5, egui::Color32::from_rgb(255, 212, 64));
                                p.circle_stroke(at, 4.5, egui::Stroke::new(1.2_f32, egui::Color32::BLACK));
                            }
                        }
                    }
                    if response.clicked() {
                        if let Some(at)=response.interact_pointer_pos() {
                            let uv=(at-rect.min)/rect.size();
                            let global=self.center+(uv-egui::vec2(0.5,0.5))/self.zoom as f32;
                            let picked = direction(global.x as f64,global.y as f64);
                            game.landing_site=Some(picked.to_array());
                            if self.ruin_finder {
                                self.ruin_markers = crate::universe::ruins::discover(
                                    &game.generator,
                                    game.planet.radius_m,
                                    picked * game.planet.radius_m,
                                    4,
                                );
                            }
                            if self.wonder_finder {
                                self.wonder_markers = crate::universe::wonders::discover(
                                    &game.generator,
                                    game.planet.radius_m,
                                    picked * game.planet.radius_m,
                                    4,
                                );
                            }
                        }
                    }
                    if let Some(plan) = game.route.as_ref().filter(|r| r.planet == game.planet.seed) {
                        for (i, way) in plan.ways.iter().enumerate() {
                            let line: Vec<egui::Pos2> = way.path.iter().map(|q| project(*q)).collect();
                            let on = plan.chosen.map_or(i == 0, |c| c == i);
                            let color = egui::Color32::from_rgb(120, 235, 200).gamma_multiply(if on { 1.0 } else { 0.45 });
                            for pair in line.windows(2).filter(|w| rect.contains(w[0]) && rect.contains(w[1])) {
                                p.line_segment([pair[0], pair[1]], egui::Stroke::new(if on { 2.0_f32 } else { 1.2 }, color));
                            }
                        }
                    }
                    for m in game.marks() {
                        let at = project(m.at);
                        if rect.contains(at) {
                            super::marks_ui::dot(p, at, &m);
                            if response.hover_pos().is_some_and(|h| h.distance(at) < 9.0) {
                                response.clone().on_hover_text(m.title());
                            }
                        }
                    }
                    let me = project(game.position());
                    if rect.contains(me) {
                        let (east, north) = crate::core::compass::axes(game.position().normalize());
                        let forward = game.forward_direction();
                        super::minimap::arrow(p, me, forward.dot(east).atan2(forward.dot(north)) as f32, 8.0, egui::Color32::YELLOW);
                    }
                    if super::marks_ui::list(ui, game) {
                        // Both ends of the new way in sight.
                        if let Some((from, to, metres)) = game.route.as_ref().map(|r| (game.position().normalize(), r.to.normalize(), r.ways[0].metres)) {
                            let across = std::f64::consts::TAU * game.planet.radius_m;
                            self.zoom = [LOCAL, 512].into_iter().find(|z| metres < across / f64::from(*z) * 0.4).unwrap_or(64);
                            self.center = coordinates((from + to).normalize());
                            let half = 0.5 / self.zoom as f32;
                            self.center.y = self.center.y.clamp(half, 1.0 - half);
                            (self.seed, self.texture) = (None, None);
                            ctx.request_repaint();
                        }
                    }
                    if let Some(site)=game.landing_site {
                        let d=DVec3::from_array(site).normalize();
                        let at=project(d);
                        if rect.contains(at) {p.circle_stroke(at,7.0,egui::Stroke::new(2.0_f32,egui::Color32::YELLOW));}
                        let biome=biome_at(&game.generator,d,game.planet.radius_m);
                        ui.label(format!("DESTINO: {} · lat {:.3}° / lon {:.3}°",biome.name(),crate::core::compass::latitude_longitude(d).0,crate::core::compass::latitude_longitude(d).1));
                        if let Some((r_pos, r_kind, _)) = crate::universe::ruins::nearest_info(
                            &game.generator,
                            game.planet.radius_m,
                            d * game.planet.radius_m,
                            2,
                        ) {
                            let dist = (r_pos.normalize() * game.planet.radius_m)
                                .distance(d * game.planet.radius_m);
                            ui.colored_label(
                                egui::Color32::from_rgb(235, 145, 255),
                                format!("Eco Égide próximo ao pouso: {} (~{:.0} m)", r_kind.label(), dist),
                            );
                        }
                        if let Some((w_pos, w_kind, _)) = crate::universe::wonders::nearest_info(
                            &game.generator,
                            game.planet.radius_m,
                            d * game.planet.radius_m,
                            2,
                        ) {
                            let dist = (w_pos.normalize() * game.planet.radius_m)
                                .distance(d * game.planet.radius_m);
                            ui.colored_label(
                                egui::Color32::from_rgb(255, 218, 92),
                                format!("Maravilha / Assentamento próximo: {} (~{:.0} m)", w_kind.label(), dist),
                            );
                        }
                        ui.horizontal(|ui| {
                            if ui.add_enabled(orbital && game.transfer.is_none(),egui::Button::new("DESCER COM SSTO NO LOCAL MARCADO")).clicked() {
                                game.begin_transfer(true);
                                self.open=false;
                            }
                            if ui.button("Limpar marcação").clicked() {game.landing_site=None;}
                        });
                    }
                    egui::CollapsingHeader::new("Legenda de biomas amostrados (não representa proporções de área)").show(ui,|ui| {
                        egui::ScrollArea::vertical().max_height(110.0).show(ui,|ui| {
                            for (id,_) in &self.legend {if let Some(b)=Biome::from_surface_id(*id) {
                                let c=b.color_rgb();
                                ui.colored_label(egui::Color32::from_rgb((c[0]*255.0) as u8,(c[1]*255.0) as u8,(c[2]*255.0) as u8),format!("■ {}",b.name()));
                            }}
                        });
                    });
                } else {
                    ui.label("Varredura de toda a superfície em worker; o universo continua renderizando.");
                    ui.add(egui::ProgressBar::new(self.rows.load(Ordering::Relaxed) as f32/HEIGHT as f32).show_percentage());
                    ctx.request_repaint();
                }
            });
        self.open &= open;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn map_projection_covers_sphere_and_wraps() {
        assert!(direction(0.0, 0.4).distance(direction(1.0, 0.4)) < 1e-12);
        assert!(direction(0.5, 0.5).distance(DVec3::X) < 1e-12);
        for (u, v) in [(0.1, 0.2), (0.7, 0.8), (0.5, 0.5)] {
            let d = direction(u, v);
            let uv = coordinates(d);
            assert!((uv.x as f64 - u).abs() < 1e-6 && (uv.y as f64 - v).abs() < 1e-6);
            assert!((d.length() - 1.0).abs() < 1e-12);
        }
    }
}
