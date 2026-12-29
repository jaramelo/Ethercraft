//! The core drill in play: a few seconds of noise on natural ground, and the
//! history of the place comes up in a tube (see `strata`).
use super::*;
use crate::{
    comfort::CORE_DRILL,
    sensors::found_key,
    strata::{self, Core, Layer, Source, Trace, DEPTH, MAX_CORES},
    universe::{formation, landmarks::Impact, livestorm, planet_class, quakes::Region, resonance, ruins_v9, succession},
    vesper::Mood,
    voxel::{block::Voxel, chunk::ChunkData},
};

const DRILL_S: f64 = 6.0;
const BATTERY: f64 = 8.0;
/// Stepping farther than this pulls the drill out.
const STILL_M: f64 = 1.5;
/// Below this under the ground no soil is left to read.
const TOPSOIL_M: f64 = 4.0;
/// Patches this close leave something in the wind, the closest few.
const BLOWN_M: f64 = 900.0;
const BLOWN: usize = 4;
const DUST_M: f64 = 1800.0;
const RUINS_M: f64 = 2500.0;
const NOISE_M: f64 = 70.0;
const NEW_LAYER_XP: u32 = 10;
const SOURCE_XP: u32 = 40;
const FORESEEN_XP: u32 = 40;

#[derive(Default)]
pub struct Drill {
    /// Where it stands and for how many seconds.
    job: Option<(DVec3, f64)>,
    beat: f64,
}

pub(crate) fn block_name(id: u16) -> String {
    match id {
        0 => "vazio".into(),
        _ => crate::items::definition(id).map_or_else(|| "rocha desconhecida".into(), |d| d.name),
    }
}

impl Game {
    /// Right-click with the drill: starts it, or pulls it out.
    pub(super) fn use_core_drill(&mut self) -> bool {
        if self.drill.job.take().is_some() {
            self.sounds.push(crate::audio::Sfx::Cancel);
            return true;
        }
        if self.mode != Mode::Foot || self.swimming || !self.grounded {
            self.chat.print("A sonda precisa de chão firme sob os seus pés.");
            return false;
        }
        if !self.inventory.creative {
            if self.environment.battery < BATTERY {
                self.vesper.announce("drill_battery", Mood::Warn, "A sonda de testemunhos precisa de mais bateria do traje do que resta.");
                return false;
            }
            self.environment.battery -= BATTERY;
        }
        self.drill = Drill { job: Some((self.astronaut, 0.0)), beat: 0.0 };
        true
    }

    pub(super) fn tick_core_drill(&mut self, dt: f64, chunks: &ChunkStreamer) {
        let Some((at, mut spent)) = self.drill.job else { return };
        let holding = self.inventory.slots[self.inventory.selected].id == CORE_DRILL;
        if self.mode != Mode::Foot || !holding || self.astronaut.distance(at) > STILL_M {
            self.drill.job = None;
            self.chat.print("A sonda saiu do furo antes de terminar. Fique parado com ela na mão.");
            return;
        }
        spent += dt;
        self.drill.beat -= dt;
        if self.drill.beat <= 0.0 {
            self.drill.beat = 0.45;
            self.arm_active = 1.0;
            self.sounds.push(crate::audio::Sfx::Dig(crate::audio::mix::Surface::Stone));
            self.biosphere.bang = Some((at, NOISE_M));
        }
        self.drill.job = Some((at, spent));
        if spent >= DRILL_S {
            self.drill.job = None;
            self.finish_core(at, chunks);
        }
    }

    pub fn drill_hint(&self) -> Option<String> {
        if self.inventory.slots[self.inventory.selected].id != CORE_DRILL {
            return None;
        }
        Some(match self.drill.job {
            Some((_, s)) => format!("Sonda a {:.0} m de {DEPTH} m · fique parado", (s / DRILL_S).min(1.0) * f64::from(DEPTH)),
            None => "Sonda de testemunhos · botão direito perfura o chão sob os seus pés".into(),
        })
    }

    /// The blocks of the ground, metre by metre, as they are now.
    fn column_under(&self, at: DVec3, chunks: &ChunkStreamer) -> Vec<u16> {
        let (up, radius) = (at.normalize(), self.planet.radius_m);
        let top = chunks.ground_below(up, at.length(), &self.generator, radius);
        let mut made: Option<(crate::voxel::chunk::ChunkPos, ChunkData)> = None;
        (0..DEPTH)
            .map(|k| {
                let (pos, [x, y, z]) = chunks.grid.cell(up * (top - 0.5 - f64::from(k)));
                let get = |c: &ChunkData| c.get(x.into(), y.into(), z.into());
                let v = if let Some(c) = chunks.chunks.get(&pos) {
                    get(c)
                } else {
                    // Below what is loaded the land is as it was made.
                    if made.as_ref().is_none_or(|m| m.0 != pos) {
                        made = Some((pos, ChunkData::generate(pos, &self.generator, radius)));
                    }
                    made.as_ref().map_or(Voxel::AIR, |m| get(&m.1))
                };
                v.id
            })
            .collect()
    }

    /// Everything that left a layer on this ground.
    fn layers_at(&self, at: DVec3) -> Vec<Layer> {
        let (seed, radius, year) = (self.planet.seed, self.planet.radius_m, self.world_year());
        let at = at.normalize() * radius;
        let mut all = Vec::new();
        if self.environment.living {
            let mut scars = succession::near(seed, radius, at, BLOWN_M);
            scars.sort_by(|a, b| a.center.distance(at).total_cmp(&b.center.distance(at)));
            all.extend(scars.iter().filter(|s| !s.covers(at)).take(BLOWN).filter_map(|s| Layer::blown(s, at, year)));
            all.extend(scars.iter().chain(self.plague.scars.iter()).filter_map(|s| Layer::struck(s, at, year)));
        }
        for b in livestorm::beds(seed, radius, at, 0.0) {
            let (since, every) = b.since(year);
            all.push(Layer { trace: Trace::Pollen, key: b.hash, cm: 1.2, years: Some(since), every: Some(every), far: None, name: String::new() });
        }
        let volcanoes = Region::around(seed, radius, at).volcanoes;
        all.extend(volcanoes.iter().filter_map(|v| Layer::drifted(Trace::Ash, v.hash, v.center, at, v.kind.label().into())));
        for f in resonance::near(&self.generator, radius, at, DUST_M).iter().filter(|f| f.kind == resonance::Kind::Organ) {
            if let Some(mut l) = Layer::drifted(Trace::Dust, f.hash, f.base, at, "Montanha oca de basalto".into()) {
                let (since, every) = f.silting(year);
                l.years = Some(since);
                l.every = Some(every);
                all.push(l);
            }
        }
        if formation::geology(seed) && !matches!(planet_class::class_of(seed).id, 41 | 42) {
            all.extend(Layer::drifted(Trace::Glass, found_key(seed, 0x494d_5041), Impact::for_planet(seed, radius).direction * radius, at, "Cratera do grande impacto".into()));
        }
        let mut ruins = ruins_v9::sites_within(&self.generator, radius, at, RUINS_M);
        let far = |s: &ruins_v9::Site| ruins_v9::position(s, radius).distance(at);
        ruins.sort_by(|a, b| far(a).total_cmp(&far(b)));
        all.extend(ruins.iter().take(3).filter_map(|s| Layer::drifted(Trace::Human, s.key, ruins_v9::position(s, radius), at, s.label())));
        all
    }

    fn finish_core(&mut self, at: DVec3, chunks: &ChunkStreamer) {
        let (planet, year) = (self.planet.seed, self.world_year());
        let up = at.normalize();
        let floor = chunks.ground_below(up, at.length(), &self.generator, self.planet.radius_m);
        let hill = self.hill_under(up * (floor + 0.5));
        if hill.is_none() && self.natural(chunks, up * (floor - 0.1)).is_none() {
            self.chat.print("Aqui o chão foi feito por alguém, e a sonda não lê nada. Procure terra natural.");
            return;
        }
        let deep = self.cave_depth() > TOPSOIL_M;
        let layers = if deep { Vec::new() } else { self.layers_at(at) };
        let before = strata::sources(&self.progress.memory.cores, planet).len();
        let list = &mut self.progress.memory.cores;
        let number = list.iter().map(|c| c.number).max().unwrap_or(0).wrapping_add(1).max(1);
        if list.len() >= MAX_CORES {
            list.remove(0);
        }
        let core = Core::new(number, planet, up * self.planet.radius_m, year, self.column_under(at, chunks), layers);
        self.progress.memory.cores.push(core.clone());
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.feedback_bursts.push((at, [0.55, 0.45, 0.34]));
        for l in &core.layers {
            if self.awakened_ruins.insert(found_key(planet, l.key ^ 0x4c41_5945)) {
                self.progress.xp += NEW_LAYER_XP;
            }
        }
        self.tell_core(&core, deep, hill);
        if strata::sources(&self.progress.memory.cores, planet).len() > before {
            self.tell_sources();
        }
    }

    fn tell_core(&mut self, core: &Core, deep: bool, hill: Option<String>) {
        let mut parts: Vec<String> = hill.into_iter().collect();
        if let Some((_, from, tall)) = core.depths().find(|(id, _, tall)| *id == 0 && *tall >= 2) {
            parts.push(format!("há um vazio de {tall} m a {from} m de profundidade"));
        }
        let ore = |id: u16| Voxel { id, orientation: 0, state_data: 0 }.is_ore();
        if let Some((id, from, _)) = core.depths().find(|(id, _, _)| ore(*id)) {
            parts.push(format!("{} a {from} m", block_name(id).to_lowercase()));
        }
        let dated = core.layers.iter().filter_map(|l| Some((l, l.next(core.year, core.year)?)));
        if let Some((l, next)) = dated.min_by(|a, b| a.1.total_cmp(&b.1)) {
            let place = l.far.map_or("aqui".into(), |far| format!("a {} daqui", crate::game::sensors::metres(far)));
            parts.push(format!("próximo evento: {} {place}, em {next:.0} ano(s)", l.trace.event()));
        } else if deep {
            parts.push("tão fundo não há solo com datas para ler".into());
        }
        let strange = core.layers.iter().filter(|l| l.far.is_some()).count();
        if strange > 0 {
            parts.push(format!("{strange} camada(s) vieram de outro lugar"));
        }
        let text = if parts.is_empty() { "só rocha e terra comuns".into() } else { parts.join("; ") };
        self.vesper.announce("core", Mood::Info, format!("Testemunho {}: {text}. A coluna está em Expedição.", core.number));
    }

    fn tell_sources(&mut self) {
        let planet = self.planet.seed;
        for s in strata::sources(&self.progress.memory.cores, planet) {
            if self.awakened_ruins.insert(found_key(planet, s.key ^ 0x534f_5552)) {
                self.progress.xp += SOURCE_XP;
                let text = format!("Três testemunhos apontam o mesmo lugar: {}, {}.", s.name, self.bearing_text(s.at.normalize() * self.astronaut.length()));
                self.chat.print(text.clone());
                self.vesper.announce("core_source", Mood::Info, text);
                self.chronicle(format!("Testemunhos de rocha levaram a: {}.", s.name));
            }
        }
    }

    pub fn core_sources(&self) -> Vec<Source> {
        strata::sources(&self.progress.memory.cores, self.planet.seed)
    }

    /// What came true of what the cores had said, once each.
    pub(super) fn core_news(&mut self, left: f64) -> Vec<String> {
        let (from, to, planet) = (left / crate::ecomemory::YEAR_S, self.world_year(), self.planet.seed);
        let mut told = Vec::new();
        for c in self.progress.memory.cores.iter().filter(|c| c.planet == planet) {
            for l in &c.layers {
                let Some(when) = l.strikes(c.year, from.max(c.year), to) else { continue };
                if self.awakened_ruins.insert(found_key(planet, l.key ^ when.round().to_bits())) {
                    self.progress.xp += FORESEEN_XP;
                    told.push(format!("O testemunho {} acertou: {} há {:.0} ano(s).", c.number, l.trace.event(), to - when));
                }
            }
        }
        told.truncate(2);
        told
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Stack;

    fn stand(g: &mut Game, dir: DVec3) -> ChunkStreamer {
        let up = dir.normalize();
        g.astronaut = up * (g.generator.surface_radius(to_core(up), g.planet.radius_m) + 1.0);
        g.grounded = true;
        g.drill = Default::default();
        let mut s = ChunkStreamer::with_store(g.planet.seed, g.planet.radius_m, None);
        let top = s.chunk_at(g.astronaut);
        let made = (-1..=1).map(|r| {
            let mut p = top;
            p.z += r;
            (p, ChunkData::generate(p, &g.generator, g.planet.radius_m))
        });
        let made: Vec<_> = made.collect();
        s.seed(made);
        s
    }

    fn worlds() -> impl Iterator<Item = Game> {
        (0..60_u64)
            .flat_map(|s| crate::universe::star_system::StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x434f), 17, true).planets)
            .filter(|p| p.landable() && crate::universe::ecology::biosphere(p.seed))
            .map(|p| {
                let mut g = Game::new(p, 17);
                g.mode = Mode::Foot;
                g.inventory.set_creative(false);
                g.inventory.selected = 0;
                g.inventory.slots[0] = Stack { id: CORE_DRILL, count: 1, wear: 0 };
                g.environment.battery = 100.0;
                g
            })
    }

    fn drill(g: &mut Game, s: &ChunkStreamer) -> bool {
        let had = g.progress.memory.cores.last().map(|c| c.number);
        assert!(g.use_core_drill());
        for _ in 0..70 {
            g.tick_core_drill(0.1, s);
        }
        g.progress.memory.cores.last().map(|c| c.number) != had
    }

    #[test]
    fn a_core_is_the_real_ground_and_foresees_what_strikes_it() {
        let dirs = || (0..80).map(|i| DVec3::new(1.0, 0.004 * f64::from(i), 0.1));
        let (mut g, dir) = worlds()
            .find_map(|g| {
                let r = g.planet.radius_m;
                let hit = dirs().find(|d| {
                    let p = d.normalize() * r;
                    let dry = g.generator.column(to_core(d.normalize()), r);
                    dry.liquid().is_none_or(|(_, level)| level <= dry.ground()) && succession::near(g.planet.seed, r, p, 0.0).iter().any(|s| s.covers(p))
                })?;
                Some((g, hit))
            })
            .expect("no scarred land");
        let s = stand(&mut g, dir);
        // Walking away spoils it.
        g.use_core_drill();
        let home = g.astronaut;
        g.astronaut += crate::universe::v10::frame(home.normalize()).0 * 3.0;
        g.tick_core_drill(0.1, &s);
        assert!(g.drill.job.is_none() && g.progress.memory.cores.is_empty());
        g.astronaut = home;
        assert!(drill(&mut g, &s));
        assert!(g.environment.battery < 100.0 - 2.0 * BATTERY + 0.1);
        let core = g.progress.memory.cores[0].clone();
        assert!(core.valid());
        // Block by block the same as the world.
        let up = home.normalize();
        let top = s.ground_below(up, home.length(), &g.generator, g.planet.radius_m);
        for (id, from, _) in core.depths() {
            let p = up * (top - 0.5 - f64::from(from));
            let (pos, [x, y, z]) = s.grid.cell(p);
            assert_eq!(ChunkData::generate(pos, &g.generator, g.planet.radius_m).get(x.into(), y.into(), z.into()).id, id, "{from} m");
        }
        // The forecast comes true on the day it said.
        let l = core.layers.iter().find(|l| l.every.is_some() && l.far.is_none() && l.trace != Trace::Pollen).expect("no dated layer").clone();
        let left = g.world_clock();
        let next = l.next(core.year, core.year).unwrap();
        assert!(g.core_news(left).is_empty());
        g.progress.years += next + 0.5;
        let xp = g.progress.xp;
        assert!(g.core_news(left).join(" ").contains("acertou"));
        assert!(g.progress.xp > xp && g.core_news(left).is_empty(), "once");
        let (scar, stage) = g.scar_at(home).expect("struck");
        assert!(scar.since(g.world_year()) < 1.0, "{stage:?}");
        // A save keeps it, and an old save has none.
        let text = ron::to_string(&g.progress.memory).unwrap();
        let back: crate::ecomemory::Memory = ron::from_str(&text).unwrap();
        assert_eq!(back.cores, g.progress.memory.cores);
        assert!(ron::from_str::<crate::ecomemory::Memory>("()").unwrap().cores.is_empty());
    }

    #[test]
    fn three_cores_lead_to_a_ruin_nobody_saw() {
        for mut g in worlds() {
            let r = g.planet.radius_m;
            for i in 0..12 {
                let dir = DVec3::new(1.0, 0.03 * f64::from(i), 0.3).normalize();
                let (east, north) = crate::universe::v10::frame(dir);
                let spots = [(0.0, 0.0), (420.0, 0.0), (0.0, 420.0)].map(|(x, y)| (dir * r + east * x + north * y).normalize());
                let dry = |d: &DVec3| {
                    let c = g.generator.column(to_core(*d), r);
                    c.liquid().is_none_or(|(_, level)| level <= c.ground())
                };
                if !spots.iter().all(dry) || !g.layers_at(dir * r).iter().any(|l| l.trace == Trace::Human) {
                    continue;
                }
                g.progress.memory.cores.clear();
                for d in spots {
                    let s = stand(&mut g, d);
                    drill(&mut g, &s);
                }
                let found = g.core_sources();
                let Some(human) = found.iter().find(|s| s.trace == Trace::Human) else { continue };
                let real = ruins_v9::sites_within(&g.generator, r, human.at, 200.0);
                assert!(real.iter().any(|s| s.key == human.key && (ruins_v9::position(s, r).normalize() * r).distance(human.at) < 60.0));
                assert!(g.progress.memory.chronicle.iter().any(|e| e.text.contains("Testemunhos")));
                return;
            }
        }
        panic!("no ruin found");
    }

    #[test]
    #[ignore = "timing"]
    fn cost() {
        let g = worlds().next().unwrap();
        for i in 0..5 {
            let at = DVec3::new(1.0, 0.1 * f64::from(i), 0.2).normalize() * g.planet.radius_m;
            let t = std::time::Instant::now();
            let n = g.layers_at(at).len();
            println!("{n} layers in {:?}", t.elapsed());
        }
    }
}
