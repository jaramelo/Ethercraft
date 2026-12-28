//! The stone of `universe::petrify` in play: it is laid over what stands
//! under the open sky, a little more for each year of the world, whether or
//! not somebody was there; and it clings to the suit while it rains.
use super::*;
use crate::{
    ecomemory::YEAR_S,
    rendering::{building_blocks::{PETRIFIED_LEAVES, PETRIFIED_WOOD}, spring_blocks::TRAVERTINE},
    simulation::environment::Weather,
    universe::{petrify::{self, Region, GROUND_YEARS, WOOD_YEARS}, vegetation::{BARK, FOLIAGE, VINE}},
    vesper::Mood,
    voxel::{
        block::{Voxel, CHEST},
        chunk::{ChunkPos, CHUNK_SIZE},
    },
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

const ROUND_S: f64 = 0.25;
/// Columns looked at in a round; it ends with the first that changes.
const LOOKS: usize = 5;
/// Highest thing over the ground that keeps the rain off it, chunks.
const SKY: i64 = 3;
/// Seconds of rain that make the suit stiff, and of shelter that free it.
const STIFF_S: f64 = 120.0;
const FREE_S: f64 = 45.0;
/// Part of the pace that a stiff suit takes.
const SLOWS: f64 = 0.35;
const FOUND_XP: u32 = 60;
/// Years that a roof stays clean.
const COAT_YEARS: f64 = 15.0;
const TOLD_M: f64 = 1500.0;
pub const MAX_CRUSTS: usize = 4096;

type Cells = Vec<(ChunkPos, [u8; 3], Voxel)>;

/// Up to when a chunk was covered, in `ecomemory::Memory`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crust {
    pub planet: u64,
    pub chunk: ChunkPos,
    pub year: f64,
}

#[derive(Default)]
pub struct Petrifying {
    round: f64,
    planet: u64,
    /// The region around the player.
    pub region: Option<Region>,
    /// Chunks already looked at, and in which year.
    done: HashMap<ChunkPos, i64>,
    /// Crust on the suit, 0..1.
    pub suit: f64,
    /// It rains lime on the player's land.
    pub raining: bool,
}

fn tree(id: u16) -> bool {
    matches!(id, BARK | FOLIAGE | VINE | PETRIFIED_WOOD | PETRIFIED_LEAVES)
}

const fn block(id: u16) -> Voxel {
    Voxel { id, orientation: 0, state_data: 0 }
}

impl Game {
    /// Pace that the crust on the suit leaves.
    pub(super) fn crust_factor(&self) -> f64 {
        1.0 - SLOWS * self.petrifying.suit
    }

    /// Lays the stone that the years brought. Only who leads writes it.
    pub(super) fn tick_petrify(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        self.petrifying.round += dt;
        if self.petrifying.round < ROUND_S {
            return 0;
        }
        let past = std::mem::take(&mut self.petrifying.round);
        let planet = self.planet.seed;
        let region = petrify::at(planet, self.planet.radius_m, self.astronaut).filter(|_| self.mode != Mode::Mothership);
        if self.petrifying.planet != planet || self.petrifying.region != region {
            self.petrifying.done.clear();
            (self.petrifying.planet, self.petrifying.region) = (planet, region);
        }
        self.wet_suit(past, chunks);
        let Some(r) = region else { return 0 };
        self.tell_stone(&r);
        if !self.party.leads() {
            return 0;
        }
        let year = self.world_year();
        for _ in 0..LOOKS {
            let Some(next) = self.next_chunk(&r, year, chunks) else { return 0 };
            // A column at once: each write draws all its neighbours again.
            let mut column: Vec<ChunkPos> = chunks.chunks.keys().filter(|p| (p.x, p.y) == (next.x, next.y) && self.petrifying.done.get(p).is_none_or(|y| *y != i64::MIN && *y < year as i64)).copied().collect();
            column.sort_by_key(|p| p.z);
            let mut cells = Cells::new();
            for pos in column {
                cells.extend(self.cover_chunk(&r, pos, year, chunks));
            }
            if !cells.is_empty() {
                return self.lay(&cells, chunks);
            }
        }
        0
    }

    /// The stone a chunk is due this year; notes that it got it.
    fn cover_chunk(&mut self, r: &Region, pos: ChunkPos, year: f64, chunks: &ChunkStreamer) -> Cells {
        let planet = self.planet.seed;
        let old = self.progress.memory.crusts.iter().position(|c| c.planet == planet && c.chunk == pos);
        let then = old.map(|k| self.progress.memory.crusts[k].year);
        let Some(cells) = self.stone_for(r, pos, then, year, chunks) else {
            // The sky over it is not loaded yet: looked at again later.
            self.petrifying.done.insert(pos, i64::MIN);
            return Cells::new();
        };
        self.petrifying.done.insert(pos, year as i64);
        let all = &mut self.progress.memory.crusts;
        if let Some(k) = old {
            all[k].year = year;
        } else if !cells.is_empty() {
            if all.len() >= MAX_CRUSTS {
                all.remove(0);
            }
            all.push(Crust { planet, chunk: pos, year });
        }
        cells
    }

    /// The closest loaded chunk that this year has not looked at.
    fn next_chunk(&mut self, r: &Region, year: f64, chunks: &ChunkStreamer) -> Option<ChunkPos> {
        let (grid, me, done) = (chunks.grid, self.astronaut, &mut self.petrifying.done);
        let reach = r.reach(year) + 40.0;
        let far = |p: &ChunkPos| grid.chunk_center(*p).distance_squared(me);
        let near = |p: &&ChunkPos| {
            let c = grid.chunk_center(**p);
            (c.normalize() * r.center.length()).distance(r.center) < reach
        };
        let next = chunks.chunks.keys().filter(|p| done.get(p).is_none_or(|y| *y != i64::MIN && *y < year as i64)).filter(near).min_by(|a, b| far(a).total_cmp(&far(b))).copied();
        if next.is_none() {
            // Those that waited for their sky get another turn.
            done.retain(|_, y| *y != i64::MIN);
        }
        next
    }

    /// What the rain of the years between adds to one chunk; none while the
    /// land over it is missing.
    fn stone_for(&self, r: &Region, pos: ChunkPos, then: Option<f64>, now: f64, chunks: &ChunkStreamer) -> Option<Cells> {
        let grid = chunks.grid;
        let chunk = chunks.chunks.get(&pos)?;
        let mut cells = Cells::new();
        // Highest first: the land that could hide this one.
        let above: Vec<_> = (1..=SKY).rev().filter_map(|k| chunks.chunks.get(&ChunkPos { z: pos.z + k, ..pos })).collect();
        let sky = chunks.chunks.contains_key(&ChunkPos { z: pos.z + 1, ..pos });
        let mut edits: Option<BTreeMap<u16, Voxel>> = None;
        let size = CHUNK_SIZE as i64;
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                let p = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, 16.0);
                let hash = crate::core::seed::spatial_seed(r.hash, 0x434f_4c55, pos.x * size + x as i64, pos.y * size + y as i64, 0);
                let age = r.age(p, now);
                if age <= 0.0 {
                    continue;
                }
                let mut top = None;
                for z in (0..CHUNK_SIZE).rev() {
                    let v = chunk.get(x, y, z);
                    let xyz = [x as u8, y as u8, z as u8];
                    let grain = crate::core::seed::mix64(hash ^ z as u64);
                    match v.id {
                        // Leaves go first, or they would fall from dead wood.
                        FOLIAGE if age >= 1.0 + (grain % 6) as f64 => cells.push((pos, xyz, if grain >> 8 & 7 < 5 { block(PETRIFIED_LEAVES) } else { Voxel::AIR })),
                        VINE if age >= 1.0 => cells.push((pos, xyz, Voxel::AIR)),
                        BARK if age >= WOOD_YEARS => cells.push((pos, xyz, block(PETRIFIED_WOOD))),
                        _ => {}
                    }
                    if top.is_none() && v.id != 0 && !tree(v.id) {
                        top = Some((z, v));
                    }
                }
                let Some((z, v)) = top else { continue };
                if age < GROUND_YEARS || !v.is_solid() {
                    continue;
                }
                let covered = |c: &&std::sync::Arc<crate::voxel::chunk::ChunkData>| (0..CHUNK_SIZE).any(|z| { let id = c.get(x, y, z).id; id != 0 && !tree(id) });
                if above.iter().any(covered) {
                    continue;
                }
                if !sky {
                    return None;
                }
                let here = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                let side = |q: DVec3| (here - q - here.normalize() * (here - q).dot(here.normalize())).length();
                if side(self.astronaut) < 1.6 || side(self.ship) < 9.0 {
                    continue;
                }
                let xyz = [x as u8, y as u8, z as u8];
                let edits = edits.get_or_insert_with(|| chunks.store.as_ref().and_then(|s| s.load(self.planet.seed, pos).ok()).unwrap_or_default());
                let made = edits.contains_key(&(crate::voxel::chunk::ChunkData::index(x, y, z) as u16));
                let over = |cells: &mut Cells, quarters: u8| {
                    let (up, at) = grid.offset(pos, xyz, [0, 0, 1]);
                    let free = chunks.chunks.get(&up).is_some_and(|c| c.get(at[0].into(), at[1].into(), at[2].into()) == Voxel::AIR);
                    if free {
                        cells.push((up, at, block(TRAVERTINE).with_quarters(quarters)));
                    }
                };
                let owed = r.crust(p, age).saturating_sub(then.map_or(0, |t| r.crust(p, r.age(p, t))));
                let built = |v: Voxel, made: bool| v.id != TRAVERTINE && (made || crate::rendering::building_blocks::in_range(v.id));
                if built(v, made){
                    // What people built gets a thin coat and stays as it is.
                    let coats = |age: f64| (age.max(0.0) / COAT_YEARS) as u32;
                    if coats(age) > then.map_or(0, |t| coats(r.age(p, t))) && v.is_cube() && v.id != CHEST {
                        over(&mut cells, 1);
                    }
                    continue;
                }
                if v.is_shaped() || v.id == CHEST || v.id == crate::voxel::block::CROP {
                    continue;
                }
                if v.id == TRAVERTINE && made {
                    let (low, at) = grid.offset(pos, xyz, [0, 0, -1]);
                    let index = crate::voxel::chunk::ChunkData::index(at[0].into(), at[1].into(), at[2].into()) as u16;
                    let under = chunks.chunks.get(&low).map(|c| c.get(at[0].into(), at[1].into(), at[2].into()));
                    let made = if low == pos { edits.contains_key(&index) } else { chunks.store.as_ref().and_then(|s| s.load(self.planet.seed, low).ok()).is_some_and(|e| e.contains_key(&index)) };
                    // The coat of a roof does not thicken.
                    if under.is_some_and(|u| built(u, made)) {
                        continue;
                    }
                }
                // Laid by a friend who led here before: nothing is owed twice.
                let owed = if then.is_none() && made { 0 } else { owed };
                let full = if v.id == TRAVERTINE { v.quarters() } else { v.quarters().max(1) };
                let level = (full + owed).min(4);
                let next = block(TRAVERTINE).with_quarters(level);
                if v != next {
                    cells.push((pos, xyz, next));
                }
                if full + owed > 4 {
                    over(&mut cells, (full + owed - 4).min(4));
                }
            }
        }
        Some(cells)
    }

    /// Crust on the suit: it comes with the rain and goes under a roof or in
    /// water.
    fn wet_suit(&mut self, past: f64, chunks: &ChunkStreamer) {
        let raining = self.environment.weather == Weather::Rain && self.petrifying.region.is_some_and(|r| r.covers(self.astronaut));
        self.petrifying.raining = raining;
        let open = || {
            let up = self.astronaut.normalize();
            !(2..24).any(|h| chunks.voxel_at(self.astronaut + up * f64::from(h), &self.generator, self.planet.radius_m).is_solid())
        };
        let wet = raining && self.mode == Mode::Foot && !self.inventory.creative && !self.swimming && open();
        let before = self.petrifying.suit;
        let change = if wet { past / STIFF_S } else if self.swimming { -past / 4.0 } else { -past / FREE_S };
        self.petrifying.suit = (before + change).clamp(0.0, 1.0);
        if before < 0.35 && self.petrifying.suit >= 0.35 {
            self.vesper.announce("crusted_suit", Mood::Info, "A chuva está virando pedra nas juntas do seu traje, e você está ficando mais lento. Entre debaixo de alguma coisa ou lave na água.");
        }
    }

    fn tell_stone(&mut self, r: &Region) {
        let (planet, year) = (self.planet.seed, self.world_year());
        if self.mode != Mode::Foot || r.age(self.astronaut, year) < 0.0 || self.cave_depth() > 3.0 || !self.awakened_ruins.insert(crate::sensors::found_key(planet, r.hash)) {
            return;
        }
        self.progress.xp += FOUND_XP;
        self.chronicle(format!("Uma mata de pedra: a chuva petrifica tudo em {:.0} m.", r.reach(year)));
        let ahead = if r.grows(year) { format!(" A borda anda uns {} metros por ano. Se construir aqui perto, faça telhado.", format!("{:.1}", r.pace).replace('.', ",")) } else { String::new() };
        self.vesper.announce("stone_rain", Mood::Info, format!("Aqui a chuva é cheia de calcário. Folha, tronco e chão que ficam no tempo viram pedra.{ahead}"));
    }

    pub(super) fn stone_news(&self, left: f64) -> Vec<String> {
        let Some(r) = petrify::at(self.planet.seed, self.planet.radius_m, self.astronaut) else { return Vec::new() };
        let (then, now) = (r.reach(left / YEAR_S), r.reach(self.world_year()));
        let known = self.awakened_ruins.contains(&crate::sensors::found_key(self.planet.seed, r.hash));
        let near = (self.astronaut.normalize() * r.center.length()).distance(r.center) < TOLD_M;
        if known && near && now - then >= 5.0 { vec![format!("A mata de pedra avançou {:.0} m.", now - then)] } else { Vec::new() }
    }

    /// Lines about the rain of stone for the field guide.
    pub fn stone_reading(&self) -> Option<Vec<String>> {
        let r = self.petrifying.region.filter(|_| self.mode == Mode::Foot)?;
        let year = self.world_year();
        let age = r.age(self.astronaut, year);
        let mut out = vec![if age >= 0.0 {
            format!("Aqui a chuva petrifica há uns {age:.0} anos.")
        } else if r.covers(self.astronaut) {
            format!("A pedra chega aqui em uns {:.0} anos.", -age)
        } else {
            "A pedra não chega até aqui.".into()
        }];
        out.push(if r.grows(year) { format!("Alcance: {:.0} m; cresce {} m por ano", r.reach(year), format!("{:.1}", r.pace).replace('.', ",")) } else { format!("Alcance: {:.0} m; parou de crescer", r.reach(year)) });
        if self.petrifying.suit > 0.05 {
            out.push(format!("Crosta no traje: {:.0}%", self.petrifying.suit * 100.0));
        }
        Some(out)
    }

    /// `/tp pedra`: inside the closest one.
    pub fn visit_stone(&mut self) -> String {
        let radius = self.planet.radius_m;
        let Some(r) = petrify::closest(&self.generator, radius, self.astronaut) else {
            return "Não chove pedra neste mundo (só em universos v19 ou mais novos, em mundos vivos com chuva de água).".into();
        };
        let up = r.center.normalize();
        self.astronaut = up * (self.generator.surface_radius(to_core(up), radius) + 4.0);
        self.foot_velocity = DVec3::ZERO;
        "Teleportado para uma mata de pedra.".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        universe::{petrify::tests::worlds, vegetation},
        voxel::{chunk::ChunkData, storage::DeltaStore},
    };
    use std::sync::Arc;

    /// A player in the middle of a region with trees, the land around loaded.
    fn in_the_rain() -> (Game, ChunkStreamer, Region) {
        for planet in worlds() {
            let mut g = Game::new(planet, 11);
            let radius = g.planet.radius_m;
            let Some(r) = petrify::closest(&g.generator, radius, DVec3::X) else { continue };
            g.mode = Mode::Foot;
            g.inventory.set_creative(false);
            g.visit_stone();
            let mut s = ChunkStreamer::with_store(g.planet.seed, radius, Some(Arc::new(DeltaStore::in_memory())));
            let home = s.grid.chunk(g.astronaut);
            for x in -1..=1 {
                for y in -1..=1 {
                    for z in -2..=3 {
                        let pos = ChunkPos { x: home.x + x, y: home.y + y, z: home.z + z };
                        s.chunks.insert(pos, Arc::new(ChunkData::generate(pos, &g.generator, radius)));
                    }
                }
            }
            if count(&s, |v| v.id == BARK) > 40 {
                return (g, s, r);
            }
        }
        panic!("no forest");
    }

    fn count(s: &ChunkStreamer, what: impl Fn(Voxel) -> bool) -> usize {
        s.chunks.values().map(|c| c.voxels().iter().filter(|v| what(**v)).count()).sum()
    }

    fn crust(s: &ChunkStreamer) -> usize {
        s.chunks.values().map(|c| c.voxels().iter().filter(|v| v.id == TRAVERTINE).map(|v| usize::from(v.quarters())).sum::<usize>()).sum()
    }

    /// Lets it finish what this year has to give.
    fn settle(g: &mut Game, s: &mut ChunkStreamer) -> usize {
        (0..200).map(|_| { g.vesper.current = None; g.tick_petrify(0.3, s) }).sum()
    }

    /// Highest cell that is not air over a place.
    fn top(s: &ChunkStreamer, p: DVec3) -> Option<(ChunkPos, [u8; 3], Voxel)> {
        let up = p.normalize();
        (-40..60).rev().find_map(|h| {
            let (pos, x) = s.grid.cell(p + up * f64::from(h));
            let v = s.chunks.get(&pos)?.get(x[0].into(), x[1].into(), x[2].into());
            (v.id != 0).then_some((pos, x, v))
        })
    }

    #[test]
    fn a_forest_turns_to_stone_with_the_years() {
        let (mut g, mut s, r) = in_the_rain();
        let slowest = s.chunks.keys().map(|p| { let t = std::time::Instant::now(); let _ = g.stone_for(&r, *p, None, 0.0, &s); t.elapsed().as_micros() }).max();
        println!("slowest chunk {slowest:?} us");
        let xp = g.progress.xp;
        assert!(settle(&mut g, &mut s) > 500);
        assert_eq!(g.progress.xp, xp + FOUND_XP);
        // The middle has been in the rain long enough for the wood.
        assert!(r.age(r.center, 0.0) > WOOD_YEARS + 5.0);
        let (wood, leaves, first) = (count(&s, |v| v.id == PETRIFIED_WOOD), count(&s, |v| v.id == PETRIFIED_LEAVES), crust(&s));
        println!("wood {wood} leaves {leaves} crust {first}");
        assert!(leaves > 50 && first > 1000);
        assert_eq!(settle(&mut g, &mut s), 0, "once a year is enough");
        let left = g.world_clock();
        g.progress.years += 40.0;
        assert!(settle(&mut g, &mut s) > 300);
        assert!(crust(&s) > first + 1000 && count(&s, |v| v.id == PETRIFIED_WOOD) >= wood && g.stone_news(left)[0].contains("avançou"));
        assert_eq!(count(&s, |v| matches!(v.id, vegetation::FOLIAGE | vegetation::BARK)), 0, "nothing green is left here");
        // Coming back in the same state, with the edits read from the store.
        let memory: crate::ecomemory::Memory = ron::from_str(&ron::to_string(&g.progress.memory).unwrap()).unwrap();
        assert!(memory.crusts == g.progress.memory.crusts && !memory.crusts.is_empty());
        g.petrifying = Default::default();
        assert_eq!(settle(&mut g, &mut s), 0, "loading again adds nothing");
        assert!(ron::from_str::<crate::ecomemory::Memory>("()").unwrap().crusts.is_empty());
    }

    #[test]
    fn a_roof_keeps_the_stone_off_and_only_gets_a_coat() {
        let (mut g, mut s, r) = in_the_rain();
        settle(&mut g, &mut s);
        let (east, north) = crate::universe::v10::frame(r.center.normalize());
        // A platform five metres over the ground, away from the player.
        let mut below = Vec::new();
        let mut roof = Vec::new();
        for a in 5..9 {
            for b in 5..9 {
                let p = g.astronaut + east * f64::from(a) + north * f64::from(b);
                let Some(t) = top(&s, p) else { continue };
                if t.2.id != TRAVERTINE {
                    continue;
                }
                let (pos, x) = s.grid.offset(t.0, t.1, [0, 0, 5]);
                s.edit(pos, x, block(crate::voxel::block::PLANKS)).unwrap();
                below.push(t);
                roof.push((pos, x));
            }
        }
        assert!(roof.len() > 3);
        g.progress.years += 60.0;
        settle(&mut g, &mut s);
        let get = |s: &ChunkStreamer, pos: ChunkPos, x: [u8; 3]| s.chunks[&pos].get(x[0].into(), x[1].into(), x[2].into());
        for (t, r) in below.iter().zip(&roof) {
            assert_eq!(get(&s, t.0, t.1), t.2, "dry under the roof");
            assert_eq!(get(&s, r.0, r.1).id, crate::voxel::block::PLANKS, "what was built stays");
        }
        let coats = |s: &ChunkStreamer| roof.iter().filter(|r| { let (p, x) = s.grid.offset(r.0, r.1, [0, 0, 1]); get(s, p, x) == block(TRAVERTINE).with_quarters(1) }).count();
        assert!(coats(&s) * 2 > roof.len(), "{} of {}", coats(&s), roof.len());
        g.progress.years += 60.0;
        settle(&mut g, &mut s);
        let thick = roof.iter().filter(|r| { let (p, x) = s.grid.offset(r.0, r.1, [0, 0, 1]); get(&s, p, x).quarters() > 1 && get(&s, p, x).id != 0 }).count();
        assert_eq!(thick, 0, "the coat does not thicken");
    }

    #[test]
    fn the_suit_stiffens_in_the_rain_and_frees_under_a_roof() {
        let (mut g, mut s, r) = in_the_rain();
        g.party = Default::default();
        let up = r.center.normalize();
        // On a spot open to the sky.
        g.astronaut = up * (g.astronaut.length() + 40.0);
        g.environment.weather = Weather::Clear;
        (0..100).for_each(|_| { g.wet_suit(1.0, &s); });
        assert_eq!(g.crust_factor(), 1.0);
        g.petrifying.region = Some(r);
        g.environment.weather = Weather::Rain;
        (0..130).for_each(|_| { g.wet_suit(1.0, &s); });
        assert!((g.crust_factor() - (1.0 - SLOWS)).abs() < 1e-9 && g.petrifying.raining);
        let (pos, x) = s.grid.cell(g.astronaut + up * 4.0);
        s.edit(pos, x, block(crate::voxel::block::PLANKS)).unwrap();
        (0..50).for_each(|_| { g.wet_suit(1.0, &s); });
        assert_eq!(g.petrifying.suit, 0.0);
    }

    #[test]
    fn a_guest_waits_for_who_leads() {
        let (mut g, mut s, _) = in_the_rain();
        g.party.as_guest();
        assert_eq!(settle(&mut g, &mut s), 0);
        assert!(g.progress.memory.crusts.is_empty() && g.petrifying.region.is_some());
    }
}
