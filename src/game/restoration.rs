//! Restoration stations in play: what the player gives them, the turf and the
//! trees that they set in the ground, the kinds they bring back and the
//! network that they make together.
use super::*;
use crate::{
    ecomemory::{Memory, YEAR_S},
    rendering::building_blocks::RESTORATION,
    restoration::{self, Care, Plot, FAUNA_TOLD, FROZEN_K, HUMUS, KINDS, MAX_PLOTS, PLANTS_TOLD, RESERVE, RESERVE_TOLD, SOIL_TOLD},
    universe::{biome::Biome, food_plants, props::{self, Prop, PropKind}, vegetation::{BARK, FOLIAGE, VINE}},
    vesper::Mood,
    voxel::{block::Voxel, chunk::ChunkPos, cubesphere::Grid, interaction::Cell},
};
use std::sync::Arc;

const ROUND_S: f64 = 1.0;
/// Columns of turf looked at in one step.
const TURF_STEP: usize = 160;
const TREES: u32 = 10;
/// Lichen turf, for lands with no grass of their own.
const TURF: u16 = 149;
/// Vesper speaks of a station from this far.
const HEARD_M: f64 = 80.0;
/// Colder than this not even a cell melts the soil.
const TOO_COLD_K: f64 = 205.0;
const TOO_HOT_K: f64 = 316.0;
/// Pace of a warmed bed.
const COLD_FIT: f64 = 0.4;
/// Air that can feed a first cover, on worlds with no life of their own.
const THIN_AIR_PA: f64 = 8000.0;

/// A disc of new plants for the ground cover to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Green {
    pub at: DVec3,
    pub reach: f64,
    /// Plants per square metre.
    pub density: f64,
    pub seed: u64,
    /// Plants grow on these beds of a garden only.
    pub beds: Option<(crate::universe::terragarden::Garden, u8)>,
}

/// What the stations of this planet do now, worked out once per second.
pub struct Nursery {
    round: f64,
    step: f64,
    turn: usize,
    pub care: Arc<[Care]>,
    pub greens: Arc<[Green]>,
    /// Changes with `greens`, in steps large enough to be seen.
    pub stamp: usize,
    /// How far the turf of each station was followed since the land loaded.
    turf: std::collections::HashMap<crate::stations::StationKey, usize>,
}

impl Default for Nursery {
    fn default() -> Self {
        Self { round: 0.0, step: 0.0, turn: 0, care: Arc::new([]), greens: Arc::new([]), stamp: 0, turf: Default::default() }
    }
}

/// Where the tree number `i` of a station stands, in cells from it.
fn tree_offset(i: u32) -> (i32, i32) {
    let (turn, far) = (f64::from(i) * 2.399_963, 7.0 + 14.0 * (f64::from(i) / f64::from(TREES)).sqrt());
    ((turn.cos() * far).round() as i32, (turn.sin() * far).round() as i32)
}

/// Plants that a tree of number `i` waits for.
fn tree_due(i: u32) -> f64 {
    0.25 + 0.07 * f64::from(i)
}

/// Offsets of the turf disc, the nearest first.
fn disc() -> &'static [(i32, i32)] {
    static DISC: std::sync::OnceLock<Vec<(i32, i32)>> = std::sync::OnceLock::new();
    DISC.get_or_init(|| {
        let r = restoration::TURF_M as i32;
        let mut all: Vec<(i32, i32)> = (-r..=r).flat_map(|a| (-r..=r).map(move |b| (a, b))).filter(|(a, b)| a * a + b * b <= r * r).collect();
        all.sort_by_key(|(a, b)| (a * a + b * b, *a, *b));
        all
    })
}

/// The open ground of a column near the height of the station: the cell of
/// the ground, or nothing if it is not loaded, wet or roofed.
fn ground(chunks: &ChunkStreamer, home: (ChunkPos, [u8; 3]), a: i32, b: i32) -> Option<(ChunkPos, [u8; 3], Voxel)> {
    let mut above = Voxel::AIR;
    for h in (-9..=9).rev() {
        let (pos, x) = chunks.grid.offset(home.0, home.1, [a, b, h]);
        let v = chunks.chunks.get(&pos)?.get(x[0].into(), x[1].into(), x[2].into());
        if v.is_solid() && !matches!(v.id, BARK | FOLIAGE | VINE) {
            return (above == Voxel::AIR).then_some((pos, x, v));
        }
        above = v;
    }
    None
}

/// Natural bare ground that turf can take.
fn bare(id: u16) -> bool {
    use crate::{crafting::{family_of, Family}, simulation::turf};
    !turf::is_grass(id) && (turf::is_soil(id) || Biome::from_surface_id(id).is_some() || family_of(id) == Some(Family::Sediment)) && !crate::rendering::building_blocks::in_range(id)
}

/// The new plants around the stations, for ground that has few of its own.
pub fn sward(planet: u64, radius: f64, greens: &[Green], anchor: DVec3, wild: &[Prop]) -> Vec<Prop> {
    use crate::universe::{cover_species as cover, ground_cover::RANGE, planet::PlanetGenerator};
    let near: Vec<&Green> = greens.iter().filter(|g| g.at.distance(anchor) < RANGE + g.reach).collect();
    if near.is_empty() {
        return Vec::new();
    }
    let generator = PlanetGenerator::new(planet);
    let mut out: Vec<Prop> = Vec::new();
    for g in near {
        let beside: Vec<DVec3> = wild.iter().filter(|p| p.kind != PropKind::Boulder && p.position.distance(g.at) < g.reach + 2.0).map(|p| p.position).collect();
        let (east, north) = crate::universe::v10::frame(g.at.normalize());
        for (i, (a, b)) in disc().iter().enumerate() {
            let hash = crate::core::seed::mix64(g.seed ^ crate::core::seed::mix64(i as u64));
            let roll = |salt: u64| crate::core::seed::unit_float(crate::core::seed::mix64(hash ^ salt));
            let (x, y) = (f64::from(*a) + roll(1) * 0.8 - 0.4, f64::from(*b) + roll(2) * 0.8 - 0.4);
            if x.hypot(y) > g.reach || x.hypot(y) < 1.2 || roll(3) >= g.density {
                continue;
            }
            let spot = g.at + east * x + north * y;
            let d = spot.normalize();
            let home = match g.beds {
                Some((yard, _)) => yard.world(DVec3::new(x, y, 0.0)),
                None => d * generator.surface_radius(to_core(d), radius),
            };
            if g.beds.is_some_and(|(yard, green)| {
                use crate::universe::terragarden::Part;
                let free = matches!(yard.part(DVec3::new(x, y, 0.5)), Some(Part::Set(v)) if v == Voxel::AIR);
                !free || !matches!(yard.part(DVec3::new(x, y, -0.5)), Some(Part::Living(bed, _)) if green & 1 << bed != 0)
            }) {
                continue;
            }
            if home.distance(anchor) > RANGE || beside.iter().any(|p| p.distance_squared(home) < 0.8) {
                continue;
            }
            let biome = generator.biome_at(to_core(home));
            let kind = match hash % 9 {
                0 | 1 => PropKind::Flower,
                2 => PropKind::Fern,
                _ => PropKind::Grass,
            };
            let mut params = props::genome(planet, biome, kind);
            params.anchor_depth = 0.0;
            let mut cutout = match kind {
                PropKind::Flower => 5,
                PropKind::Fern => 3,
                _ => 0,
            };
            let mut species = None;
            (params.height, params.width) = ((0.35 + roll(4) * 0.35) as f32, 0.8);
            if crate::universe::formation::v10(planet) {
                let id = cover::at(planet, biome.surface_id(), kind, home, hash);
                let genes = cover::genes(planet, id, kind);
                (params.height, params.width) = ((f64::from(genes.height_m) * (0.7 + roll(4) * 0.4)).clamp(0.15, 1.6) as f32, genes.width_m);
                cutout = cover::sprite(id, kind);
                species = Some(cover::Species { id, genes });
            }
            out.push(Prop {
                cutout,
                id: crate::core::seed::mix64(hash ^ 0x53_5741_5244),
                species,
                position: d * ((home.length() + 0.5).floor() + 0.012),
                yaw: (roll(5) * std::f64::consts::TAU) as f32,
                scale: 1.0,
                kind,
                params,
                yields: kind.yield_item(false),
                emissive: 0.0,
            });
        }
    }
    out
}

/// Kinds lost in the region of a finished station that found their way back:
/// five years after they were lost, or as soon as the station was ready.
fn settle(memory: &mut Memory, planet: u64, radius: f64, clock: f64) -> Vec<(u16, u8)> {
    const RETURN_YEARS: f64 = 5.0;
    let ready: Vec<([i64; 3], f64)> = memory
        .plots
        .iter()
        .filter(|p| p.key.0 == planet)
        .filter_map(|p| Some((crate::ecomemory::place(0, spot(p, radius)).1, p.at(clock).whole?)))
        .collect();
    let mut back = Vec::new();
    for patch in memory.patches.iter_mut().filter(|p| p.planet == planet && Biome::from_surface_id(p.place.0).is_some()) {
        let Some(since) = ready.iter().filter(|r| r.0 == patch.place.1).map(|r| r.1).min_by(f64::total_cmp) else { continue };
        for loss in &mut patch.losses {
            let due = since.max(loss.clock + RETURN_YEARS * YEAR_S);
            if loss.extinct(clock) && due <= clock {
                *loss = crate::ecomemory::Loss { niche: loss.niche, left: crate::ecomemory::SETTLERS, clock: due };
                back.push((patch.place.0, loss.niche));
            }
        }
    }
    back
}

fn spot(p: &Plot, radius: f64) -> DVec3 {
    Cell { chunk: p.key.1, xyz: p.key.2 }.center(Grid::new(radius))
}

fn percent(x: f64) -> String {
    format!("{:.0}%", (x * 100.0).floor())
}

impl Game {
    /// The stations of this planet, brought up to now, and where they stand.
    pub fn plots(&self) -> Vec<(Plot, DVec3)> {
        let clock = self.world_clock();
        self.progress.memory.plots.iter().filter(|p| p.key.0 == self.planet.seed).map(|p| (p.at(clock), spot(p, self.planet.radius_m))).collect()
    }

    /// Why nothing would grow at a place, or how well it would and whether
    /// the soil needs warming.
    fn plot_fit(&self, at: DVec3) -> Result<(f64, bool), &'static str> {
        let (planet, radius) = (self.planet.seed, self.planet.radius_m);
        let k = food_plants::temperature(planet, radius, at);
        let floor = self.generator.surface_radius(to_core(at), radius);
        if at.length() < floor - 4.0 {
            return Err("ela precisa de céu aberto, e aqui é debaixo da terra");
        }
        if at.length() > floor + 12.0 {
            return Err("ela está alta demais para alcançar o solo");
        }
        if self.planet.atmosphere().surface_pressure_pa < THIN_AIR_PA {
            return Err("o ar deste mundo é ralo demais para qualquer planta");
        }
        if !(TOO_COLD_K..=TOO_HOT_K).contains(&k) {
            return Err(if k < TOO_COLD_K { "aqui é frio demais até para uma célula de radioisótopo aquecer o solo" } else { "aqui é quente demais: a água do solo evapora" });
        }
        let climate = if k < FROZEN_K { COLD_FIT } else { (1.0 - (k - 291.0).abs() / 40.0).clamp(COLD_FIT, 1.0) };
        Ok((if self.environment.living { climate } else { climate.min(0.5) }, k < FROZEN_K))
    }

    pub(super) fn may_set_plot(&mut self, block: u16) -> bool {
        let full = block == RESTORATION && self.progress.memory.plots.len() >= MAX_PLOTS;
        if full {
            self.chat.print(format!("Você já cuida de {MAX_PLOTS} estações de restauração. Recolha uma antes."));
        }
        !full
    }

    pub(super) fn set_plot(&mut self, cell: Cell, block: u16) {
        if block != RESTORATION {
            return;
        }
        let garden = self.garden_at(cell);
        let key = self.station_key(cell);
        let at = cell.center(Grid::new(self.planet.radius_m));
        let fit = self.plot_fit(at);
        let clock = self.world_clock();
        let plots = &mut self.progress.memory.plots;
        plots.retain(|p| p.key != key);
        let number = (1..).find(|n| !plots.iter().any(|p| p.key.0 == key.0 && p.number == *n)).unwrap_or(1);
        let (pace, cold) = fit.unwrap_or((0.0, false));
        let plot = Plot { cold, ..Plot::new(key, number, clock, pace, self.environment.living) };
        if let Some(garden) = garden.filter(|_| pace > 0.0) {
            let plot = self.wake_garden(&garden, plot);
            self.progress.memory.plots.push(plot);
            self.restoration.round = 0.0;
            return;
        }
        plots.push(plot);
        self.restoration.round = 0.0;
        match fit {
            Err(why) => self.vesper.announce("plot_unfit", Mood::Warn, format!("Esta estação não vai servir: {why}.")),
            Ok((_, true)) => self.vesper.announce("plot_cold", Mood::Info, format!("Aqui o solo vive congelado. Uma célula de radioisótopo na estação o aquece. Depois, são {HUMUS} adubos e {KINDS} tipos de semente ou muda, como em qualquer lugar.")),
            Ok(_) if self.environment.living => self.vesper.announce("plot", Mood::Info, format!("Estação pronta. Dê a ela {HUMUS} adubos para o solo e {KINDS} sementes ou mudas de tipos diferentes. O resto é com o tempo.")),
            Ok(_) => self.vesper.announce("plot_dead", Mood::Info, format!("Nada vive neste mundo, mas o ar daqui segura plantas. Com {HUMUS} adubos e {KINDS} tipos de semente ou muda, este pode ser o primeiro lugar verde.")),
        }
    }

    /// What a station says about itself.
    pub fn plot_lines(&self, p: &Plot) -> Vec<String> {
        if p.fit <= 0.0 {
            return vec!["Nada cresce aqui: o lugar é frio, quente, alto, fundo ou sem ar.".into()];
        }
        let mut lines = vec![format!("Solo {} · plantas {}{}", percent(p.soil), percent(p.plants), if p.living { format!(" · animais {}", percent(p.fauna)) } else { String::new() })];
        let (humus, kinds) = (HUMUS - p.humus, KINDS - p.seeds.len());
        let frozen = p.cold && !p.warmed;
        if humus > 0 || kinds > 0 || frozen {
            let mut need = Vec::new();
            if frozen {
                need.push("1 célula de radioisótopo para aquecer o solo".to_owned());
            }
            if humus > 0 {
                need.push(format!("{humus} adubo(s)"));
            }
            if kinds > 0 {
                need.push(format!("{kinds} tipo(s) de semente ou muda"));
            }
            lines.push(format!("Falta receber: {}.", need.join(", ")));
        } else if p.complete() {
            lines.push("Recuperado: este lugar já se sustenta.".into());
        } else if let Some(years) = p.years_left() {
            lines.push(format!("Recuperação completa em uns {:.0} ano(s).", years.max(1.0)));
        }
        if p.links > 0 {
            lines.push(format!("Ligada a {} estação(ões): {:.0}% mais rápida.", p.links, (p.pace() / p.fit - 1.0) * 100.0));
        }
        lines
    }

    /// Right click on a station: gives it what is in hand, or asks how it is.
    pub fn use_plot(&mut self, cell: Cell, block: Voxel) -> bool {
        if block.id != RESTORATION {
            return false;
        }
        let key = self.station_key(cell);
        let Some(i) = self.progress.memory.plots.iter().position(|p| p.key == key) else {
            if self.may_set_plot(block.id) {
                self.set_plot(cell, block.id);
                if let Some(p) = self.progress.memory.plots.iter().find(|p| p.key == key && p.garden).cloned() {
                    for line in self.plot_lines(&p) {
                        self.chat.print(line);
                    }
                }
            }
            return true;
        };
        let held = self.inventory.slots[self.inventory.selected];
        let sapling = crate::orchard::sapling_slot(held.id);
        let seed = held.count > 0 && (sapling.is_some() || food_plants::seed_slot(held.id).is_some());
        let humus = held.count > 0 && held.id == crate::comfort::FERTILIZER;
        let mut p = self.progress.memory.plots[i].at(self.world_clock());
        let given = if p.fit <= 0.0 {
            false
        } else if humus && p.humus < HUMUS {
            p.humus += 1;
            true
        } else if p.cold && !p.warmed && held.count > 0 && held.id == crate::tools::RTG_CELL {
            p.warmed = true;
            true
        } else if seed && p.seeds.contains(&held.id) {
            self.chat.print("Ela já tem este tipo. O que falta é variedade.");
            return true;
        } else if seed && p.seeds.len() < KINDS {
            p.seeds.push(held.id);
            p.lineage = sapling.and_then(|s| s.checked_sub(1)).or(p.lineage);
            true
        } else {
            false
        };
        if given {
            self.inventory.consume_selected();
            self.sounds.push(crate::audio::Sfx::Plant);
            self.progress.xp += 2;
            self.progress.memory.plots[i] = p.clone();
        }
        self.chat.print(format!("{}:", p.name()));
        for line in self.plot_lines(&p) {
            self.chat.print(line);
        }
        true
    }

    /// Works out the care and the green discs of this planet.
    fn refresh_plots(&mut self) {
        let (planet, clock, radius) = (self.planet.seed, self.world_clock(), self.planet.radius_m);
        restoration::relink(&mut self.progress.memory.plots, planet, clock, |p| spot(p, radius));
        let all = self.plots();
        let mut greens: Vec<Green> = all
            .iter()
            .filter(|(p, _)| p.soil > 0.1 && p.fit > 0.0 && !p.garden)
            .map(|(p, at)| Green {
                at: *at,
                reach: (p.turf_m() / 4.0).floor() * 4.0,
                density: 0.06 + 0.66 * (p.plants * 12.0).floor() / 12.0,
                seed: crate::core::seed::mix64(at.x.to_bits() ^ at.y.to_bits().rotate_left(21) ^ at.z.to_bits().rotate_left(42)),
                beds: None,
            })
            .collect();
        if let Some(y) = self.yard.as_ref().filter(|y| y.green != 0) {
            greens.push(Green { at: y.at.base, reach: restoration::TURF_M, density: 0.66, seed: y.at.hash, beds: Some((y.at, y.green)) });
        }
        if greens[..] != self.restoration.greens[..] {
            self.restoration.greens = greens.into();
            self.restoration.stamp += 1;
        }
        let mut care = restoration::care(&all);
        care.extend(self.grove_care());
        care.extend(self.reserve_care());
        if care[..] != self.restoration.care[..] {
            self.restoration.care = care.into();
        }
        self.biosphere.tended = self.restoration.care.clone();
    }

    pub(super) fn tick_restoration(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        self.restoration.round -= dt;
        if self.restoration.round <= 0.0 {
            self.restoration.round = ROUND_S;
            let planet = self.planet.seed;
            // Someone took it away.
            self.progress.memory.plots.retain(|p| {
                p.key.0 != planet || chunks.chunks.get(&p.key.1).is_none_or(|c| c.get(p.key.2[0].into(), p.key.2[1].into(), p.key.2[2].into()).id == RESTORATION)
            });
            self.restoration.turf.retain(|k, _| k.0 == planet && chunks.chunks.contains_key(&k.1));
            self.refresh_plots();
            if self.party.leads() {
                self.welcome_back();
                self.tell_plots();
            }
        }
        self.restoration.step -= dt;
        if self.restoration.step > 0.0 || self.mode != Mode::Foot {
            return 0;
        }
        self.restoration.step = 0.2;
        let near: Vec<(Plot, DVec3)> = self.plots().into_iter().filter(|(p, _)| p.soil > 0.0 && p.fit > 0.0 && !p.garden && chunks.chunks.contains_key(&p.key.1)).collect();
        if near.is_empty() {
            return 0;
        }
        self.restoration.turn = (self.restoration.turn + 1) % near.len();
        let (p, at) = &near[self.restoration.turn];
        if self.party.keeper(*at) != self.party.me {
            return 0;
        }
        self.lay_turf(p, *at, chunks) + self.set_trees(p, *at, chunks)
    }

    /// Turns the next bare columns of a station green.
    fn lay_turf(&mut self, p: &Plot, at: DVec3, chunks: &mut ChunkStreamer) -> usize {
        let from = self.restoration.turf.get(&p.key).copied().unwrap_or(0);
        let reach = p.turf_m();
        if from >= disc().len() {
            return 0;
        }
        let grass = self.local_grass(at);
        let mut made = std::collections::HashMap::new();
        let mut edits = Vec::new();
        let mut done = from;
        for (a, b) in disc()[from..].iter().take(TURF_STEP).take_while(|(a, b)| f64::from(a * a + b * b) <= reach * reach) {
            done += 1;
            let Some((pos, x, v)) = ground(chunks, (p.key.1, p.key.2), *a, *b).filter(|g| bare(g.2.id)) else { continue };
            // What the player laid there stays as it is.
            let index = crate::voxel::chunk::ChunkData::index(x[0].into(), x[1].into(), x[2].into()) as u16;
            let ours = chunks.store.as_ref().is_some_and(|store| {
                made.entry(pos).or_insert_with(|| store.load(p.key.0, pos).ok()).as_ref().is_none_or(|edits| edits.contains_key(&index))
            });
            if !ours {
                edits.push((pos, x, Voxel { id: grass, ..v }));
            }
        }
        self.restoration.turf.insert(p.key, done);
        if edits.is_empty() {
            return 0;
        }
        chunks.edit_many(&edits).unwrap_or_else(|error| {
            eprintln!("[RESTAURO] gramado não gravado: {error}");
            0
        })
    }

    /// The grass of the closest land that has its own.
    fn local_grass(&self, at: DVec3) -> u16 {
        let (east, north) = crate::universe::v10::frame(at.normalize());
        let around = [0.0, 60.0, 150.0, 300.0].into_iter().flat_map(|far| (0..8).map(move |k| (far, f64::from(k) * std::f64::consts::FRAC_PI_4)));
        around
            .map(|(far, turn)| self.generator.biome_at(to_core(at + (east * turn.cos() + north * turn.sin()) * far)).surface_id())
            .find(|id| crate::simulation::turf::is_grass(*id))
            .unwrap_or(TURF)
    }

    /// Sets the first tree that is due.
    fn set_trees(&mut self, p: &Plot, at: DVec3, chunks: &mut ChunkStreamer) -> usize {
        let planet = p.key.0;
        let Some(i) = (0..TREES).find(|i| p.stood & 1 << i == 0 && p.plants >= tree_due(*i)) else { return 0 };
        let (a, b) = tree_offset(i);
        let foot = ground(chunks, (p.key.1, p.key.2), a, b).map(|(pos, x, _)| chunks.grid.offset(pos, x, [0, 0, 1]));
        let mut grown = 0;
        if let Some((pos, x)) = foot {
            if !ecology::surrounded(chunks, pos, x) {
                return 0;
            }
            if ecology::rooted(chunks, pos, x) && !ecology::built(chunks, planet, pos, x) {
                let salt = crate::core::seed::mix64(at.x.to_bits() ^ at.y.to_bits().rotate_left(17) ^ u64::from(i));
                // One in three is of the lineage that was given.
                grown = match p.lineage.map(usize::from) {
                    Some(k) if i % 3 == 0 && crate::universe::arbor_life::thrives(k, planet) => farming::grow_lineage(chunks, pos, x, salt, k),
                    _ => 0,
                };
                if grown == 0 {
                    let leaf = [0, 4, 3, 5][(crate::core::seed::mix64(planet) % 4) as usize];
                    grown = farming::grow_tree(chunks, pos, x, salt, leaf);
                }
            }
        }
        // A place that is taken, wet or built on is passed over for good.
        if let Some(note) = self.progress.memory.plots.iter_mut().find(|q| q.key == p.key) {
            note.stood |= 1 << i;
        }
        grown
    }

    fn welcome_back(&mut self) {
        let (planet, clock, radius) = (self.planet.seed, self.world_clock(), self.planet.radius_m);
        for (biome, niche) in settle(&mut self.progress.memory, planet, radius, clock) {
            let Some(biome) = Biome::from_surface_id(biome) else { continue };
            let name = crate::universe::species::fauna(planet, biome, niche).name;
            self.progress.xp += 40;
            self.vesper.announce("plot_back", Mood::Info, format!("{name} estava extinto por aqui e voltou. A área restaurada deu abrigo e comida a quem veio de longe."));
            self.chronicle(format!("{name} voltou à região por causa de uma estação de restauração."));
        }
    }

    /// The milestones of each station, once each.
    fn tell_plots(&mut self) {
        let all = self.plots();
        let at: Vec<DVec3> = all.iter().map(|p| p.1).collect();
        let mut news: Vec<(crate::stations::StationKey, u8, u32, String)> = Vec::new();
        for (p, _) in &all {
            let steps = [
                (SOIL_TOLD, p.soil >= 1.0, 30, "o solo está recuperado. Agora é a vez das plantas"),
                (PLANTS_TOLD, p.plants >= 1.0, 60, "a vegetação fechou"),
                (FAUNA_TOLD, p.fauna >= 1.0, 100, "os animais voltaram. O lugar já se sustenta sozinho"),
            ];
            news.extend(steps.into_iter().filter(|s| s.1 && p.told & s.0 == 0).map(|s| (p.key, s.0, s.2, format!("{}: {}.", p.name(), s.3))));
        }
        let mut reserve = false;
        for group in restoration::groups(&at).into_iter().filter(|g| g.len() >= RESERVE && g.iter().all(|i| all[*i].0.complete())) {
            for i in &group {
                let note = self.progress.memory.plots.iter_mut().find(|p| p.key == all[*i].0.key);
                // The group is one work, told once however it grows.
                if let Some(note) = note {
                    reserve |= group.iter().all(|i| all[*i].0.told & RESERVE_TOLD == 0);
                    note.told |= RESERVE_TOLD;
                }
            }
        }
        let mut finished = None;
        for (key, bit, xp, text) in news {
            if bit == PLANTS_TOLD {
                finished = all.iter().find(|p| p.0.key == key && p.0.garden).map(|p| p.1).or(finished);
            }
            if let Some(note) = self.progress.memory.plots.iter_mut().find(|p| p.key == key) {
                note.told |= bit;
            }
            self.progress.xp += xp;
            let beside = all.iter().find(|p| p.0.key == key).is_some_and(|p| p.1.distance(self.position()) < HEARD_M);
            if beside {
                self.vesper.announce("plot_step", Mood::Info, text.clone());
            }
            if bit != SOIL_TOLD {
                self.chronicle(text);
            }
        }
        if let Some(at) = finished {
            self.next_garden(at);
        }
        if reserve {
            self.progress.xp += 250;
            self.sounds.push(crate::audio::Sfx::Confirm);
            self.vesper.announce("plot_reserve", Mood::Info, format!("{RESERVE} estações ligadas e completas: isto agora é uma reserva natural. Um pedaço deste mundo está melhor do que quando a gente chegou."));
            self.chronicle(format!("Uma reserva natural nasceu de {RESERVE} estações de restauração ligadas."));
        }
    }

    /// What became of the stations since `left`.
    pub(super) fn restoration_news(&mut self, left: f64) -> Vec<String> {
        self.refresh_plots();
        if self.party.leads() {
            self.welcome_back();
        }
        let planet = self.planet.seed;
        let mut news = Vec::new();
        for note in self.progress.memory.plots.iter().filter(|p| p.key.0 == planet && p.fit > 0.0) {
            let (then, now) = (note.at(left), note.at(self.world_clock()));
            let text = if now.complete() && !then.complete() {
                if now.living { "o lugar se recuperou por inteiro, dos bichos ao solo" } else { "o verde fechou onde antes não havia nada" }
            } else if now.plants > then.plants + 0.01 {
                "a mata nova cresceu"
            } else if now.soil > then.soil + 0.01 {
                "o solo melhorou, mas faltam sementes"
            } else {
                continue;
            };
            news.push(format!("{}: {text} (plantas {}).", now.name(), percent(now.plants)));
        }
        if news.len() > 3 {
            let more = news.len() - 3;
            news.truncate(3);
            news.push(format!("Mais {more} estação(ões) de restauração avançaram."));
        }
        news
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::{chunk::ChunkData, storage::DeltaStore};

    /// Sand at the feet of the player, loaded far enough for every tree, with
    /// a station in the middle.
    fn desert() -> (Game, ChunkStreamer, Cell) {
        let mut g = Game::new(Planet::generate(72, 0), 17);
        g.mode = Mode::Foot;
        g.environment.living = true;
        g.environment.time_s = 5000.0;
        let store = Arc::new(DeltaStore::in_memory());
        let mut s = ChunkStreamer::with_store(g.planet.seed, g.planet.radius_m, Some(store));
        let up = g.astronaut.normalize();
        let floor = g.generator.surface_radius(to_core(up), g.planet.radius_m);
        let home = s.grid.chunk(up * (floor + 1.0));
        let mut land = std::collections::HashMap::new();
        for a in -2..=2 {
            for b in -2..=2 {
                for h in [0, 1] {
                    let pos = s.grid.offset(home, [16, 16, 16], [a * 32, b * 32, h * 32]).0;
                    let mut c = ChunkData::empty();
                    if h == 0 {
                        (0..32).for_each(|x| (0..32).for_each(|y| c.set(x, y, 15, Voxel { id: crate::simulation::turf::LOAM, ..Voxel::AIR })));
                    }
                    land.insert(pos, c);
                }
            }
        }
        s.seed(land);
        let cell = Cell { chunk: home, xyz: [16, 16, 16] };
        s.edit(home, cell.xyz, Voxel { id: RESTORATION, ..Voxel::AIR }).unwrap();
        g.set_plot(cell, RESTORATION);
        g.progress.memory.plots[0].fit = 1.0;
        (g, s, cell)
    }

    fn hold(g: &mut Game, id: u16, count: u16) {
        let i = g.inventory.selected;
        g.inventory.slots[i] = crate::inventory::Stack { id, count: count.into(), ..Default::default() };
    }

    fn feed(g: &mut Game, cell: Cell) {
        let block = Voxel { id: RESTORATION, ..Voxel::AIR };
        hold(g, crate::comfort::FERTILIZER, 5);
        (0..5).for_each(|_| assert!(g.use_plot(cell, block)));
        for k in 0..KINDS as u16 {
            hold(g, crate::orchard::SAPLING_FIRST + k, 1);
            g.use_plot(cell, block);
        }
    }

    fn work(g: &mut Game, s: &mut ChunkStreamer, seconds: f64) -> usize {
        (0..(seconds * 5.0) as usize).map(|_| { g.environment.time_s += 0.2; g.tick_restoration(0.2, s) }).sum()
    }

    fn count(s: &ChunkStreamer, wanted: impl Fn(u16) -> bool) -> usize {
        s.chunks.values().map(|c| (0..32).flat_map(|x| (0..32).flat_map(move |y| (0..32).map(move |z| (x, y, z)))).filter(|(x, y, z)| wanted(c.get(*x, *y, *z).id)).count()).sum()
    }

    #[test]
    fn a_station_takes_only_what_it_needs() {
        let (mut g, _, cell) = desert();
        g.inventory.set_creative(false);
        let block = Voxel { id: RESTORATION, ..Voxel::AIR };
        hold(&mut g, crate::comfort::FERTILIZER, 9);
        (0..9).for_each(|_| assert!(g.use_plot(cell, block)));
        assert_eq!((g.progress.memory.plots[0].humus, g.inventory.slots[g.inventory.selected].count), (HUMUS, 5));
        hold(&mut g, food_plants::SEED_FIRST, 9);
        (0..3).for_each(|_| assert!(g.use_plot(cell, block)));
        assert_eq!((g.progress.memory.plots[0].seeds.len(), g.inventory.slots[g.inventory.selected].count), (1, 8), "a second one of a kind is not wasted");
        assert!(!g.use_plot(cell, Voxel::BASALT));
        // A frozen bed takes one cell; a mild one has no use for it.
        for cold in [false, true] {
            g.progress.memory.plots[0].cold = cold;
            hold(&mut g, crate::tools::RTG_CELL, 3);
            (0..2).for_each(|_| assert!(g.use_plot(cell, block)));
            assert_eq!((g.progress.memory.plots[0].warmed, g.inventory.slots[g.inventory.selected].count), (cold, if cold { 2 } else { 3 }));
        }
        let text = ron::to_string(&g.progress.memory).unwrap();
        assert_eq!(ron::from_str::<Memory>(&text).unwrap(), g.progress.memory);
        assert!(ron::from_str::<Memory>("()").unwrap().plots.is_empty(), "old saves open");
    }

    #[test]
    fn turf_spreads_in_minutes_and_a_wood_stands_after_the_years() {
        let (mut g, mut s, cell) = desert();
        let grass = |s: &ChunkStreamer| count(s, crate::simulation::turf::is_grass);
        work(&mut g, &mut s, 10.0);
        assert_eq!(grass(&s), 0, "nothing without fertiliser");
        // A floor that the player laid stays.
        let (pos, x) = s.grid.offset(cell.chunk, cell.xyz, [3, 0, -1]);
        s.edit(pos, x, Voxel { id: crate::simulation::turf::LOAM, orientation: 1, state_data: 0 }).unwrap();
        feed(&mut g, cell);
        g.environment.time_s += 450.0;
        work(&mut g, &mut s, 20.0);
        let half = grass(&s);
        g.environment.time_s += 450.0;
        work(&mut g, &mut s, 20.0);
        let full = grass(&s);
        assert!((300..700).contains(&half) && full > half * 3, "{half} {full}");
        assert_eq!(s.chunks[&pos].get(x[0].into(), x[1].into(), x[2].into()).orientation, 1);
        assert!(!crate::simulation::turf::is_grass(s.chunks[&pos].get(x[0].into(), x[1].into(), x[2].into()).id));
        assert_eq!(count(&s, |id| id == BARK), 0);
        let left = g.world_clock();
        g.progress.years += 5.0;
        work(&mut g, &mut s, 10.0);
        let young = count(&s, |id| id == BARK);
        g.progress.years += 45.0;
        assert!(g.restoration_news(left)[0].contains("se recuperou por inteiro"));
        work(&mut g, &mut s, 10.0);
        let old = count(&s, |id| id == BARK);
        assert!(young > 0 && old > young, "{young} {old}");
        assert_eq!(g.progress.memory.plots[0].told, SOIL_TOLD | PLANTS_TOLD | FAUNA_TOLD);
        assert_eq!(work(&mut g, &mut s, 20.0), 0, "it is done");
        // Taken away, the wood stays and the care ends.
        s.edit(cell.chunk, cell.xyz, Voxel::AIR).unwrap();
        work(&mut g, &mut s, 3.0);
        assert!(g.progress.memory.plots.is_empty() && g.restoration.care.is_empty() && count(&s, |id| id == BARK) == old);
    }

    #[test]
    fn new_plants_are_drawn_only_where_the_station_works() {
        let (mut g, _, cell) = desert();
        feed(&mut g, cell);
        g.refresh_plots();
        assert!(g.restoration.greens.is_empty());
        let mut last = 0;
        for years in [1.0, 6.0, 20.0] {
            g.progress.years = years;
            let stamp = g.restoration.stamp;
            g.refresh_plots();
            assert_ne!(stamp, g.restoration.stamp);
            let radius = g.planet.radius_m;
            let new = sward(g.planet.seed, radius, &g.restoration.greens, g.astronaut, &[]);
            let at = g.restoration.greens[0].at;
            assert!(new.len() > last + 100 && new.iter().all(|p| p.position.distance(at) < 40.0), "{} {last}", new.len());
            assert_eq!(new, sward(g.planet.seed, radius, &g.restoration.greens, g.astronaut + at.normalize(), &[]));
            assert!(sward(g.planet.seed, radius, &g.restoration.greens, g.astronaut, &new).len() < new.len() / 2, "no two plants share a spot");
            last = new.len();
        }
    }

    #[test]
    fn a_lost_kind_returns_sooner_to_restored_land() {
        let (mut g, _, cell) = desert();
        let planet = g.planet.seed;
        let place = crate::ecomemory::place(161, cell.center(Grid::new(g.planet.radius_m)));
        let clock = g.world_clock();
        g.progress.memory.thin(planet, place, 0, 1.0, clock);
        let wild = g.progress.memory.clone();
        feed(&mut g, cell);
        g.progress.years = 20.0;
        g.welcome_back();
        assert_eq!(g.progress.memory.thinned(planet, g.world_clock())[&place][0], 0.0);
        g.progress.years = 30.0;
        g.welcome_back();
        assert!(g.progress.memory.thinned(planet, g.world_clock())[&place][0] > 0.9, "back and grown while away");
        assert_eq!(wild.thinned(planet, g.world_clock())[&place][0], 0.0, "elsewhere it takes forty years");
    }

    #[test]
    fn a_tended_scar_is_ahead_of_the_wild_one() {
        use crate::universe::succession::{self, Stage};
        const PLANET: u64 = 0xA37E << 48 | 4242;
        let r = 6.0e6;
        let (scar, year) = (0..60)
            .flat_map(|i| succession::near(PLANET, r, DVec3::new(1.0, 0.03 * f64::from(i), 0.3).normalize() * r, 2000.0))
            .find_map(|s| (0..200).map(f64::from).find(|y| s.stage(*y) == Stage::Bare && s.since(*y) > 0.2).map(|y| (s, y)))
            .unwrap();
        let mut p = Plot::new((PLANET, ChunkPos::new(0, 0, 0), [0; 3]), 1, 0.0, 1.0, true);
        let mut stage = |plants: f64| {
            p.plants = plants;
            succession::over(&[scar], &restoration::care(&[(p.clone(), scar.center)]), scar.center, year).map(|s| s.1)
        };
        assert_eq!([0.0, 0.15, 0.6, 1.0].map(&mut stage), [Some(Stage::Bare), Some(Stage::Pioneer), Some(Stage::Thicket), None]);
    }

    #[test]
    fn four_finished_stations_make_a_reserve_once() {
        let (mut g, _, cell) = desert();
        feed(&mut g, cell);
        let first = g.progress.memory.plots[0].clone();
        for k in 1..4 {
            let key = (first.key.0, ChunkPos { x: first.key.1.x + 10 * k, ..first.key.1 }, first.key.2);
            g.progress.memory.plots.push(Plot { key, number: k as u16 + 1, ..first.clone() });
        }
        g.progress.years = 60.0;
        g.refresh_plots();
        assert_eq!(g.progress.memory.plots.iter().map(|p| p.links).collect::<Vec<_>>(), [1, 2, 2, 1]);
        let reserves = |g: &Game| g.progress.memory.chronicle.iter().filter(|e| e.text.contains("reserva natural")).count();
        g.tell_plots();
        assert_eq!(reserves(&g), 1);
        let xp = g.progress.xp;
        g.tell_plots();
        assert_eq!((reserves(&g), g.progress.xp), (1, xp));
    }

    #[test]
    fn the_place_decides_if_anything_can_grow() {
        let (mut g, _, _) = desert();
        let up = g.astronaut.normalize();
        let floor = g.generator.surface_radius(to_core(up), g.planet.radius_m);
        assert!(g.plot_fit(up * (floor - 30.0)).is_err() && g.plot_fit(up * (floor + 60.0)).is_err());
        let (mut good, mut bad) = (0, 0);
        for i in 0..40 {
            g.planet = Planet::generate(i, 0);
            g.generator = PlanetGenerator::new(g.planet.seed);
            let at = up * (g.generator.surface_radius(to_core(up), g.planet.radius_m) + 1.0);
            match g.plot_fit(at) {
                Ok((fit, _)) => { assert!((0.2..=1.0).contains(&fit)); good += 1 }
                Err(_) => bad += 1,
            }
        }
        assert!(good > 0 && bad > 0, "{good} {bad}");
        assert!(crate::simulation::turf::is_grass(TURF));
    }

    #[test]
    fn some_lifeless_worlds_of_new_universes_can_be_made_green() {
        use crate::universe::{ecology, formation, star_system::StarSystem};
        let worlds = (0..60_u64).flat_map(|s| StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x5245), formation::new_universe_version(), true).planets);
        let (mut dead, mut ready) = (0, std::collections::BTreeMap::new());
        for planet in worlds.filter(|p| p.landable() && !ecology::biosphere(p.seed)) {
            dead += 1;
            let mut g = Game::new(planet, 17);
            g.environment.living = false;
            let good = (0..60).filter(|i| {
                let a = f64::from(*i);
                let up = DVec3::new((a * 0.61).cos(), (a * 0.61).sin(), (a * 1.37).sin()).normalize();
                g.plot_fit(up * g.generator.surface_radius(to_core(up), g.planet.radius_m)).is_ok_and(|(f, cold)| f <= 0.5 && cold)
            });
            if good.count() > 0 {
                *ready.entry(g.planet.class().name).or_insert(0) += 1;
            }
        }
        println!("GREEN {dead} dead, {ready:?}");
        assert!(!ready.is_empty() && ready.values().sum::<i32>() < dead, "{ready:?} of {dead}");
    }
}
