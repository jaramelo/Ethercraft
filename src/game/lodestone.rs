//! Magnetic lodes in play: the compass is the clue, three readings mark the
//! mother needle, storms lift ore out of the ground, and the needles grow
//! back a little for each decade away.
use super::*;
use crate::{
    ecomemory::YEAR_S,
    rendering::building_blocks::MAGNETITE,
    universe::lodestone::{self, Lode, SHIFT_S},
    vesper::Mood,
    voxel::{block::Voxel, cubesphere::Grid, interaction::Cell},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const ROUND_S: f64 = 0.5;
/// Field that the needle of a compass feels.
const FELT: f64 = 0.12;
/// Metres between two readings, and how many mark the source.
const APART_M: f64 = 110.0;
const READINGS: usize = 3;
const SURVEY_XP: u32 = 90;
/// Needles closer than this charge the suit in a storm.
const CHARGE_M: f64 = 14.0;
const CHARGE_PER_S: f64 = 0.8;
/// Seconds between two lumps that a storm lifts, and how many it does.
const LIFT_S: f64 = 14.0;
const LIFTS: u32 = 6;
const TOLD_M: f64 = 1500.0;
/// Part of the reach of the ore detector that the strongest field takes.
const BLINDS: f64 = 0.8;
pub const MAX_SURVEYS: usize = 128;

/// What is known of one lode, in `ecomemory::Memory`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Survey {
    pub planet: u64,
    pub hash: u64,
    pub at: DVec3,
    /// Where the compass was read, until the source is found.
    pub spots: Vec<DVec3>,
    pub found: bool,
    /// Metres that each needle already got back or gained.
    pub grown: Vec<u8>,
}

impl Survey {
    pub fn valid(&self) -> bool {
        self.at.is_finite() && self.spots.len() <= READINGS && self.spots.iter().all(|s| s.is_finite()) && self.grown.len() <= 64
    }
}

#[derive(Default)]
pub struct Magnetism {
    round: f64,
    /// The lode whose field reaches the player.
    pub lode: Option<Arc<Lode>>,
    pub storm: bool,
    /// Until when `/clima ima` holds a storm.
    forced: f64,
    lift: f64,
    lifted: (i64, u32),
}

impl Game {
    /// Radians that the player's compass is off, clockwise.
    pub fn compass_error(&self) -> f64 {
        let Some(l) = self.magnetism.lode.as_ref().filter(|_| self.mode == Mode::Foot) else { return 0.0 };
        let axes = crate::rendering::minimap::local_axes(self.astronaut.normalize());
        let off = l.deviation(self.astronaut, self.world_year(), axes);
        // A storm shakes it around where it would rest.
        let t = self.environment.time_s;
        let shake = if self.magnetism.storm { ((t * 1.7).sin() + (t * 2.9).sin() * 0.6) * 1.1 * l.strength(self.astronaut) } else { 0.0 };
        off + shake
    }

    /// Part of its reach that the ore detector keeps in the field.
    pub(super) fn detector_keeps(&self) -> f64 {
        1.0 - BLINDS * self.magnetism.lode.as_ref().map_or(0.0, |l| l.strength(self.astronaut))
    }

    fn survey_of(&mut self, l: &Lode) -> usize {
        let planet = self.planet.seed;
        let all = &mut self.progress.memory.surveys;
        all.iter().position(|s| s.planet == planet && s.hash == l.hash).unwrap_or_else(|| {
            if all.len() >= MAX_SURVEYS {
                all.remove(0);
            }
            all.push(Survey { planet, hash: l.hash, at: l.base, spots: Vec::new(), found: false, grown: vec![0; l.needles.len()] });
            all.len() - 1
        })
    }

    fn known_lode(&self, l: &Lode) -> Option<&Survey> {
        self.progress.memory.surveys.iter().find(|s| s.planet == self.planet.seed && s.hash == l.hash)
    }

    pub(super) fn tick_lodestone(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        self.magnetism.round += dt;
        if self.magnetism.round < ROUND_S {
            return 0;
        }
        let past = std::mem::take(&mut self.magnetism.round);
        let here = self.mode != Mode::Mothership;
        self.magnetism.lode = here.then(|| lodestone::at(&self.generator, self.planet.radius_m, self.astronaut)).flatten();
        self.magnetism.storm = false;
        let Some(l) = self.magnetism.lode.clone() else { return 0 };
        self.magnetism.storm = l.storm(self.environment.time_s) || self.environment.time_s < self.magnetism.forced;
        if self.mode == Mode::Foot {
            self.read_field(&l);
            if self.magnetism.storm {
                self.weather_storm(&l, past);
            }
        }
        if self.party.leads() { self.grow_needles(&l, chunks) } else { 0 }
    }

    /// Notes the compass where the player walks; the third reading crosses
    /// with the others at the mother needle.
    fn read_field(&mut self, l: &Lode) {
        let me = self.astronaut;
        if l.strength(me) < FELT {
            return;
        }
        let k = self.survey_of(l);
        let s = &mut self.progress.memory.surveys[k];
        if s.found || s.spots.iter().any(|p| p.distance(me) < APART_M) {
            return;
        }
        s.spots.push(me);
        let count = s.spots.len();
        // Whoever walks into it needs no crossing.
        let there = me.distance(l.base) < 40.0;
        if count < READINGS && !there {
            let text = if count == 1 {
                format!("A bússola está torta: há muito ferro magnético por aqui. Ande uns {APART_M:.0} metros e eu leio de novo. Com {READINGS} leituras eu acho de onde vem.")
            } else {
                "Segunda leitura feita. Falta uma, de outro lado.".into()
            };
            self.vesper.announce("lode_reading", Mood::Info, text);
            return;
        }
        s.found = true;
        s.spots.clear();
        self.progress.xp += SURVEY_XP;
        self.mark_waypoint(l.base);
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.chronicle("Uma montanha magnética achada pelo desvio da bússola.".into());
        self.vesper.announce("lode_found", Mood::Info, format!("Achei! As leituras se cruzam em uma montanha de magnetita, {}. Está marcada no seu mapa. O detector de minério não enxerga bem perto dela.", self.bearing_text(l.base)));
    }

    fn weather_storm(&mut self, l: &Lode, past: f64) {
        let (me, grid) = (self.astronaut, Grid::new(self.planet.radius_m));
        let strength = l.strength(me);
        if strength < FELT || self.cave_depth() > 3.0 {
            return;
        }
        let up = me.normalize();
        let shift = (self.environment.time_s / SHIFT_S).floor() as i64;
        if self.magnetism.lifted.0 != shift {
            self.magnetism.lifted = (shift, 0);
            let first = self.awakened_ruins.insert(crate::sensors::found_key(self.planet.seed, 0x4d53));
            self.vesper.announce("magnetic_storm", Mood::Info, if first { "Tempestade magnética! O campo está arrancando minério do chão, pegue enquanto está solto. Perto das agulhas o traje até recarrega. Só não confie na bússola agora." } else { "Tempestade magnética. O minério solto está subindo do chão." });
        }
        // Filings rise around the player and off the closest needles.
        let hash = |k: u64| crate::core::seed::mix64(l.hash ^ self.environment.time_s.to_bits() ^ k);
        let (east, north) = crate::universe::v10::frame(up);
        for k in 0..3 {
            if self.feedback_bursts.len() >= 24 {
                break;
            }
            let (a, r) = (crate::universe::v10::unit(hash(k), 1) * std::f64::consts::TAU, 2.0 + 9.0 * crate::universe::v10::unit(hash(k), 2));
            let rise = 0.3 + 3.0 * crate::universe::v10::unit(hash(k), 3);
            self.feedback_bursts.push((me + (east * a.cos() + north * a.sin()) * r + up * rise, [0.30, 0.31, 0.38]));
        }
        if l.needles.iter().any(|n| l.point(grid, n, 1.0).distance(me) < CHARGE_M + n.span() as f64 * 0.3) {
            self.environment.battery = (self.environment.battery + CHARGE_PER_S * past).min(100.0);
        }
        self.magnetism.lift += past;
        if self.magnetism.lift >= LIFT_S && self.magnetism.lifted.1 < LIFTS {
            self.magnetism.lift = 0.0;
            self.magnetism.lifted.1 += 1;
            let a = crate::universe::v10::unit(hash(9), 4) * std::f64::consts::TAU;
            let at = me + (east * a.cos() + north * a.sin()) * 4.5 + up * 0.6;
            self.drops.spawn(crate::tools::IRON_LUMP, 1 + (strength * 2.0) as u32, at, up * 6.0);
        }
    }

    /// Adds what the years brought to the needles that are loaded whole.
    fn grow_needles(&mut self, l: &Lode, chunks: &mut ChunkStreamer) -> usize {
        let year = self.world_year();
        let k = self.progress.memory.surveys.iter().position(|s| s.planet == self.planet.seed && s.hash == l.hash);
        for (i, n) in l.needles.iter().enumerate() {
            let now = l.grown(n, year);
            let had = k.and_then(|k| self.progress.memory.surveys[k].grown.get(i).copied()).unwrap_or(0);
            if now <= had {
                continue;
            }
            let Some(cells) = self.new_layers(l, n, now, now - had, chunks) else { continue };
            let k = self.survey_of(l);
            let s = &mut self.progress.memory.surveys[k];
            s.grown.resize(l.needles.len(), 0);
            s.grown[i] = now;
            if !cells.is_empty() {
                return self.lay(&cells, chunks);
            }
        }
        0
    }

    /// The lowest missing layers of a needle, `layers` of them: a whole one
    /// gets taller, and one that was mined grows back from its stump. None
    /// while part of it is not loaded.
    fn new_layers(&self, l: &Lode, n: &lodestone::Needle, grown: u8, layers: u8, chunks: &ChunkStreamer) -> Option<Vec<(crate::voxel::chunk::ChunkPos, [u8; 3], Voxel)>> {
        let (grid, span) = (chunks.grid, n.span());
        let magnet = Voxel { id: MAGNETITE, orientation: 0, state_data: 0 };
        let get = |c: &Cell| chunks.chunks.get(&c.chunk).map(|k| k.get(c.xyz[0].into(), c.xyz[1].into(), c.xyz[2].into()));
        let mut laid = std::collections::HashSet::new();
        let mut cells = Vec::new();
        let mut left = layers;
        for h in 0..=n.height(grown) as i64 {
            let (mut stood, mut missing) = (0, 0);
            for dx in -span..=span {
                for dy in -span..=span {
                    if !n.holds((dx, dy, h), grown) {
                        continue;
                    }
                    let c = l.cell(grid, n, (dx, dy, h));
                    let v = get(&c)?;
                    if n.holds((dx, dy, h), grown - layers) {
                        stood += 1;
                        missing += usize::from(v == Voxel::AIR);
                    }
                    if left == 0 || v != Voxel::AIR || c.center(grid).distance(self.astronaut) < 2.5 {
                        continue;
                    }
                    // It holds on to what is under it or beside its foot.
                    let held = (-1..=1).any(|x| (-1..=1).any(|y| {
                        let low = (dx + x, dy + y, h - 1);
                        laid.contains(&low) || get(&l.cell(grid, n, low)).is_some_and(|v| v.is_solid())
                    }));
                    if held {
                        laid.insert((dx, dy, h));
                        cells.push((c.chunk, c.xyz, magnet));
                    }
                }
            }
            // Getting thicker is free. A layer is spent only above the old tip,
            // or where most of what stood there is gone.
            if left > 0 && (stood == 0 || missing * 2 > stood) {
                left -= 1;
            }
        }
        Some(cells)
    }

    pub(super) fn lode_news(&self, left: f64) -> Vec<String> {
        let (then, now, me) = (left / YEAR_S, self.world_year(), self.astronaut);
        let Some(l) = lodestone::at(&self.generator, self.planet.radius_m, me) else { return Vec::new() };
        if !self.known_lode(&l).is_some_and(|s| s.found) || l.base.distance(me) > TOLD_M {
            return Vec::new();
        }
        let mut news = Vec::new();
        if l.turns(now) != l.turns(then) {
            news.push(if l.draws(now) == l.draws(then) { "O campo da montanha magnética virou mais de uma vez." } else if l.draws(now) { "O campo da montanha magnética virou: a bússola agora aponta para ela." } else { "O campo da montanha magnética virou: a bússola agora aponta para longe dela." }.to_owned());
        }
        if l.needles.iter().any(|n| l.grown(n, now) > l.grown(n, then)) {
            news.push("As agulhas de magnetita cresceram.".into());
        }
        news
    }

    /// Lines about the field for the expedition page.
    pub fn lode_reading(&self) -> Option<Vec<String>> {
        let l = self.magnetism.lode.as_ref().filter(|l| self.mode == Mode::Foot && l.strength(self.astronaut) >= FELT)?;
        let year = self.world_year();
        let known = self.known_lode(l);
        let mut out = vec![format!("Campo: {:.0}% do máximo · bússola torta em {:.0}°", l.strength(self.astronaut) * 100.0, l.deviation(self.astronaut, year, crate::rendering::minimap::local_axes(self.astronaut.normalize())).to_degrees().abs())];
        if known.is_some_and(|s| s.found) {
            out.push(format!("Montanha magnética {}", self.bearing_text(l.base)));
            out.push(format!("A bússola aponta {} · vira em uns {:.0} anos", if l.draws(year) { "para ela" } else { "para longe dela" }, self.turns_in(l)));
        } else {
            out.push(format!("Leituras: {} de {READINGS}, a {APART_M:.0} m uma da outra", known.map_or(0, |s| s.spots.len())));
        }
        if self.magnetism.storm {
            out.push("Tempestade magnética agora".into());
        }
        Some(out)
    }

    /// Years until the field turns over.
    fn turns_in(&self, l: &Lode) -> f64 {
        let year = self.world_year();
        (1..=140).map(f64::from).find(|y| l.turns(year + y) != l.turns(year)).unwrap_or(l.period())
    }

    /// `/tp ima`: near the foot of the closest one.
    pub fn visit_lode(&mut self) -> String {
        let radius = self.planet.radius_m;
        let Some(l) = lodestone::closest(&self.generator, radius, self.astronaut) else {
            return "Nenhuma montanha magnética neste mundo (só em universos v20 ou mais novos, em mundos rochosos).".into();
        };
        let up = (l.base + crate::universe::v10::frame(l.base.normalize()).0 * 60.0).normalize();
        self.astronaut = up * (self.generator.surface_radius(to_core(up), radius) + 2.0);
        self.foot_velocity = DVec3::ZERO;
        format!("Teleportado para uma montanha magnética com {} agulhas.", l.needles.len())
    }

    /// `/clima ima`: a storm of the field, where there is one.
    pub fn force_magnetic_storm(&mut self) -> String {
        if lodestone::at(&self.generator, self.planet.radius_m, self.astronaut).is_none() {
            return "Não há campo magnético forte aqui. Use /tp ima antes.".into();
        }
        self.magnetism.forced = self.environment.time_s + SHIFT_S;
        "Tempestade magnética por dois minutos.".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        universe::lodestone::{tests::worlds, GROWS},
        voxel::{chunk::ChunkData, storage::DeltaStore},
    };

    fn in_the_field() -> (Game, ChunkStreamer, Arc<Lode>) {
        for planet in worlds() {
            let mut g = Game::new(planet, 11);
            let radius = g.planet.radius_m;
            let Some(l) = lodestone::closest(&g.generator, radius, DVec3::X) else { continue };
            g.mode = Mode::Foot;
            g.inventory.set_creative(false);
            let s = ChunkStreamer::with_store(g.planet.seed, radius, Some(Arc::new(DeltaStore::in_memory())));
            return (g, s, l);
        }
        panic!("no lode");
    }

    /// On the ground, `far` metres from the lode at `turn` radians.
    fn stand(g: &mut Game, l: &Lode, far: f64, turn: f64) {
        let (e, n) = crate::universe::v10::frame(l.base.normalize());
        let up = (l.base + (e * turn.cos() + n * turn.sin()) * far).normalize();
        g.astronaut = up * (g.generator.surface_radius(to_core(up), g.planet.radius_m) + 1.0);
        g.vesper.current = None;
    }

    fn load(g: &Game, s: &mut ChunkStreamer, l: &Lode, n: &lodestone::Needle) {
        let span = n.span();
        for x in [-span, 0, span] {
            for y in [-span, 0, span] {
                for h in [-6, 12, 28, 45] {
                    let pos = l.cell(s.grid, n, (x, y, h)).chunk;
                    s.chunks.entry(pos).or_insert_with(|| Arc::new(ChunkData::generate(pos, &g.generator, g.planet.radius_m)));
                }
            }
        }
    }

    #[test]
    fn three_readings_find_the_source() {
        let (mut g, mut s, l) = in_the_field();
        let (xp, marks) = (g.progress.xp, g.planet_waypoints().count());
        for (far, turn) in [(330.0, 0.0), (330.0, 0.1), (330.0, 0.7)] {
            stand(&mut g, &l, far, turn);
            g.tick_lodestone(1.0, &mut s);
        }
        assert_eq!(g.progress.memory.surveys[0].spots.len(), 2, "too close to the first");
        assert!(g.compass_error() != 0.0 && g.lode_reading().unwrap()[1].contains("2 de 3"));
        stand(&mut g, &l, 330.0, 2.0);
        g.tick_lodestone(1.0, &mut s);
        assert!(g.progress.memory.surveys[0].found && g.progress.xp == xp + SURVEY_XP);
        assert!(g.planet_waypoints().count() == marks + 1 && g.planet_waypoints().any(|w| w.1.distance(l.base) < 1.0));
        g.tick_lodestone(1.0, &mut s);
        assert_eq!(g.progress.xp, xp + SURVEY_XP, "found once");
        // Far away nothing is felt.
        stand(&mut g, &l, 2500.0, 1.0);
        g.tick_lodestone(1.0, &mut s);
        assert!(g.compass_error() == 0.0 && g.detector_keeps() == 1.0 && g.lode_reading().is_none());
        let memory: crate::ecomemory::Memory = ron::from_str(&ron::to_string(&g.progress.memory).unwrap()).unwrap();
        assert!(memory.surveys == g.progress.memory.surveys && memory.surveys[0].valid());
        assert!(ron::from_str::<crate::ecomemory::Memory>("()").unwrap().surveys.is_empty());
    }

    #[test]
    fn a_storm_lifts_ore_and_charges_the_suit() {
        let (mut g, mut s, l) = in_the_field();
        g.environment.time_s = (0..).map(|k| f64::from(k) * SHIFT_S + 1.0).find(|t| !l.storm(*t) && !l.storm(t + SHIFT_S)).unwrap();
        stand(&mut g, &l, 9.0, 0.3);
        g.environment.battery = 10.0;
        (0..40).for_each(|_| { g.tick_lodestone(1.0, &mut s); });
        assert!(!g.magnetism.storm && g.environment.battery == 10.0 && g.drops.items.is_empty());
        assert!(g.force_magnetic_storm().contains("dois minutos"));
        for _ in 0..110 {
            g.environment.time_s += 1.0;
            g.tick_lodestone(1.0, &mut s);
        }
        let lumps: u32 = g.drops.items.iter().filter(|d| d.id == crate::tools::IRON_LUMP).map(|d| d.count).sum();
        assert!((LIFTS..=LIFTS * 3 * 2).contains(&lumps), "{lumps}");
        assert!(g.environment.battery > 60.0 && g.environment.battery <= 100.0);
        assert!(g.detector_keeps() < 0.3);
        g.environment.time_s += SHIFT_S;
        g.tick_lodestone(1.0, &mut s);
        assert!(!g.magnetism.storm);
    }

    #[test]
    fn needles_grow_and_grow_back_with_the_decades() {
        let (mut g, mut s, l) = in_the_field();
        let year = g.world_year();
        // Two whole needles; the second was cut to a stump.
        let pair: Vec<_> = l.needles.iter().skip(1).take(2).copied().collect();
        for n in &pair {
            load(&g, &mut s, &l, n);
        }
        let solid = |s: &ChunkStreamer, n: &lodestone::Needle, grown: u8| {
            let span = n.span();
            let mut top = 0;
            for h in 0..45 {
                for x in -span..=span {
                    for y in -span..=span {
                        let c = l.cell(s.grid, n, (x, y, h));
                        if n.holds((x, y, h), grown) && s.chunks[&c.chunk].get(c.xyz[0].into(), c.xyz[1].into(), c.xyz[2].into()).id != 0 {
                            top = h;
                        }
                    }
                }
            }
            top
        };
        let span = pair[1].span();
        for h in 3..45 {
            for x in -span..=span {
                for y in -span..=span {
                    let c = l.cell(s.grid, &pair[1], (x, y, h));
                    s.edit(c.chunk, c.xyz, Voxel::AIR).unwrap();
                }
            }
        }
        stand(&mut g, &l, 300.0, 0.0);
        let settle = |g: &mut Game, s: &mut ChunkStreamer| (0..80).map(|_| g.tick_lodestone(1.0, s)).sum::<usize>();
        let (tall, stump) = (solid(&s, &pair[0], GROWS), solid(&s, &pair[1], GROWS));
        assert_eq!(stump, 2);
        g.progress.years += 45.0;
        settle(&mut g, &mut s);
        let grown = l.grown(&pair[0], g.world_year());
        assert!(g.world_year() > year && grown >= 2);
        assert_eq!(solid(&s, &pair[0], GROWS), tall + i64::from(grown), "taller by its whole growth");
        let back = solid(&s, &pair[1], GROWS);
        assert!(back > stump && back <= stump + i64::from(l.grown(&pair[1], g.world_year())) + 1, "{back} from its stump");
        assert_eq!(settle(&mut g, &mut s), 0, "only once");
        // Known, it is told on the way back.
        g.progress.memory.surveys[0].found = true;
        assert!(g.lode_news(year * YEAR_S).iter().any(|n| n.contains("cresceram")));
    }
}
