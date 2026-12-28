//! Abandoned gardens in play: the story their core tells, the project that it
//! goes on with, and the beds that dry and come back over the decades.
use super::*;
use crate::{
    ecomemory::YEAR_S,
    restoration::{Plot, HUMUS, KINDS, SOIL_TOLD},
    universe::{
        food_plants,
        terragarden::{self, Cause, Garden, BEDS},
    },
    vesper::Mood,
    voxel::{chunk::ChunkPos, cubesphere::Grid},
};

/// Farthest at which the beds are kept up to date.
const TENDED_M: f64 = 140.0;
const SEEN_M: f64 = 60.0;
const TOLD_M: f64 = 800.0;
/// How far a finished garden knows of others.
const KNOWN_M: f64 = 14_000.0;
const MAX_NOTES: usize = 1024;

/// The beds of one garden as they were last laid, in `ecomemory::Memory`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tended {
    pub planet: u64,
    pub hash: u64,
    pub green: u8,
}

/// The garden around the player.
pub struct Yard {
    pub at: Garden,
    /// The core's own cell.
    pub core: crate::voxel::interaction::Cell,
    cells: Vec<(ChunkPos, [u8; 3], u8, bool)>,
    /// Beds whose turf is green now, whoever made it so.
    pub green: u8,
    look: f64,
}

/// Beds that a project with this share of plants keeps: the ones already
/// green, then the next in order.
fn kept(green: u8, plants: f64) -> u8 {
    let count = (plants * f64::from(BEDS) + 1e-6) as u32;
    (0..BEDS).fold(green, |m, k| if m.count_ones() < count { m | 1 << k } else { m })
}

impl Game {
    /// Keeps `yard` on the closest garden; called now and then.
    pub(super) fn find_garden(&mut self) {
        let radius = self.planet.radius_m;
        match terragarden::near(&self.generator, radius, self.astronaut, TENDED_M).into_iter().next() {
            None => self.yard = None,
            Some(g) if self.yard.as_ref().is_none_or(|y| y.at.hash != g.hash) => {
                self.yard = Some(Yard { at: g, core: g.core(radius), cells: g.living_cells(radius), green: 0, look: 0.0 });
            }
            _ => {}
        }
        let Some(g) = self.yard.as_ref().map(|y| y.at) else { return };
        if self.mode == Mode::Foot && self.astronaut.distance(g.base) < SEEN_M && self.garden_plot().is_none() && self.awakened_ruins.insert(g.hash ^ 0x4741_5244) {
            self.progress.xp += 25;
            self.vesper.announce("garden", Mood::Info, "Torres de ar, estufas, canteiros... Alguém tentou transformar este mundo e foi embora antes do fim. O núcleo no meio da praça ainda tem energia. Vamos ver o que ele diz?");
        }
    }

    /// The project running at the garden around the player.
    fn garden_plot(&self) -> Option<Plot> {
        let key = self.station_key(self.yard.as_ref()?.core);
        self.progress.memory.plots.iter().find(|p| p.key == key).map(|p| p.at(self.world_clock()))
    }

    fn laid(&self, g: &Garden) -> u8 {
        self.progress.memory.gardens.iter().find(|n| n.planet == self.planet.seed && n.hash == g.hash).map_or(g.wild(0.0), |n| n.green)
    }

    fn note_garden(&mut self, g: &Garden, green: u8) {
        let (planet, hash) = (self.planet.seed, g.hash);
        let notes = &mut self.progress.memory.gardens;
        notes.retain(|n| n.planet != planet || n.hash != hash);
        if notes.len() >= MAX_NOTES {
            notes.remove(0);
        }
        notes.push(Tended { planet, hash, green });
    }

    /// The garden whose core stands in this cell.
    pub(super) fn garden_at(&self, cell: crate::voxel::interaction::Cell) -> Option<Garden> {
        let radius = self.planet.radius_m;
        let at = cell.center(Grid::new(radius));
        terragarden::at(&self.generator, radius, at, 4.0).filter(|g| g.core(radius) == cell)
    }

    /// Goes on with the project of a garden from where its people left it.
    pub(super) fn wake_garden(&mut self, g: &Garden, mut p: Plot) -> Plot {
        let kinds = usize::from(g.kinds());
        p.garden = true;
        p.cold = g.cause == Cause::Cold;
        p.humus = g.humus();
        let first = crate::core::seed::mix64(g.hash ^ 0x5345) % u64::from(food_plants::COUNT);
        p.seeds = (0..kinds as u64).map(|i| food_plants::seed_id(((first + i * 5) % u64::from(food_plants::COUNT)) as u8)).collect();
        let lack = match g.cause {
            Cause::War => {
                (p.soil, p.told) = (1.0, SOIL_TOLD);
                p.plants = f64::from(self.laid(g).count_ones()) / f64::from(BEDS);
                format!("\"Fomos chamados para a Guerra no Céu. Só {kinds} dos {KINDS} tipos de semente chegaram. Os canteiros vão ter que se virar sozinhos.\"")
            }
            Cause::Soil => {
                p.soil = f64::from(p.humus) / f64::from(HUMUS);
                "\"O solo adoeceu e tudo o que plantamos morreu. As sementes estão guardadas aqui, todas elas. O que falta é terra boa.\"".into()
            }
            Cause::Cold => format!("\"A célula que aquecia o chão se esgotou e a próxima nave não veio. {kinds} tipos de semente esperam no gelo.\""),
        };
        self.chat.print("Última anotação do jardim:");
        self.chat.print(lack);
        self.progress.xp += 40;
        self.vesper.announce("garden_core", Mood::Info, match g.cause {
            Cause::War => "Eles não desistiram, foram levados. O núcleo aceita as sementes que faltam: de outros tipos, porque repetidas não ajudam.",
            Cause::Soil => "Está tudo aqui, menos o solo. Uns adubos no núcleo e o projeto continua de onde parou.",
            Cause::Cold => "O chão congelou junto com o projeto. Uma célula de radioisótopo no núcleo e as sementes que faltam bastam para recomeçar.",
        });
        self.chronicle("Você retomou um projeto de terraformação abandonado.".into());
        p
    }

    /// Follows the beds: what is green, and what the years made of it.
    pub(super) fn tick_garden(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        let Some(mut y) = self.yard.take() else { return 0 };
        y.look -= dt;
        let mut changed = 0;
        if y.look <= 0.0 && y.cells.iter().all(|c| chunks.chunks.contains_key(&c.0)) {
            y.look = 1.0;
            let project = {
                let key = self.station_key(y.core);
                self.progress.memory.plots.iter().find(|p| p.key == key).map(|p| p.at(self.world_clock()).plants)
            };
            let was = self.laid(&y.at);
            let now = project.map_or_else(|| y.at.wild(self.world_year()), |plants| kept(was, plants));
            let id = |c: &(ChunkPos, [u8; 3], u8, bool)| chunks.chunks[&c.0].get(c.1[0].into(), c.1[1].into(), c.1[2].into());
            if now != was && self.party.leads() {
                // Only what the garden itself laid there turns.
                let cells: Vec<_> = y
                    .cells
                    .iter()
                    .filter(|c| (now ^ was) & 1 << c.2 != 0)
                    .filter(|c| id(c).id == terragarden::living(c.3, was & 1 << c.2 != 0).id)
                    .map(|c| (c.0, c.1, terragarden::living(c.3, now & 1 << c.2 != 0)))
                    .collect();
                self.note_garden(&y.at, now);
                changed = self.lay(&cells, chunks);
            }
            let mut count = [(0, 0); BEDS as usize];
            for c in y.cells.iter().filter(|c| !c.3) {
                let v = chunks.chunks[&c.0].get(c.1[0].into(), c.1[1].into(), c.1[2].into());
                let n = &mut count[usize::from(c.2)];
                n.0 += 1;
                n.1 += usize::from(crate::simulation::turf::is_grass(v.id));
            }
            y.green = (0..BEDS).filter(|k| count[usize::from(*k)].1 * 2 > count[usize::from(*k)].0).fold(0, |m, k| m | 1 << k);
        }
        self.yard = Some(y);
        changed
    }

    /// A finished garden tells where the closest unfinished one is.
    pub(super) fn next_garden(&mut self, from: DVec3) {
        let (radius, planet) = (self.planet.radius_m, self.planet.seed);
        let next = terragarden::near(&self.generator, radius, from, KNOWN_M)
            .into_iter()
            .find(|g| g.base.distance(from) > 100.0 && !self.progress.memory.plots.iter().any(|p| p.key == self.station_key(g.core(radius))));
        let Some(g) = next else { return };
        let marked = self.waypoints.len() < MAX_WAYPOINTS;
        if marked {
            self.waypoints.push((planet, g.base.to_array()));
        }
        self.vesper.announce("garden_next", Mood::Info, format!("Com o jardim completo, o núcleo achou outro da mesma rede: {}.{}", livestorm::whence(from, g.base), if marked { " Marquei no seu mapa." } else { "" }));
    }

    pub(super) fn garden_news(&self, left: f64) -> Vec<String> {
        let (then, now) = (left / YEAR_S, self.world_year());
        let radius = self.planet.radius_m;
        terragarden::near(&self.generator, radius, self.astronaut, TOLD_M)
            .iter()
            .filter(|g| !self.progress.memory.plots.iter().any(|p| p.key == self.station_key(g.core(radius))))
            .filter_map(|g| {
                let (a, b) = (g.wild(then).count_ones(), g.wild(now).count_ones());
                match b.cmp(&a) {
                    std::cmp::Ordering::Less => Some(format!("Sem ninguém para cuidar, canteiros do jardim abandonado perto do pouso secaram: restam {b} verdes.")),
                    std::cmp::Ordering::Greater => Some(format!("As máquinas do jardim abandonado perto do pouso voltaram a regar: {b} canteiros verdes.")),
                    std::cmp::Ordering::Equal => None,
                }
            })
            .take(2)
            .collect()
    }

    /// Lines about the garden at hand for the field guide.
    pub fn garden_reading(&self) -> Option<Vec<String>> {
        let y = self.yard.as_ref().filter(|y| self.mode == Mode::Foot && y.at.base.distance(self.astronaut) < SEEN_M)?;
        let mut lines = vec![format!("{} de {BEDS} canteiros verdes", y.green.count_ones())];
        match self.garden_plot() {
            Some(p) => lines.extend(self.plot_lines(&p)),
            None => lines.push("Projeto parado. Use o núcleo, no meio da praça, para saber por quê.".into()),
        }
        Some(lines)
    }

    /// `/tp jardim`: to the edge of the closest garden.
    pub fn visit_garden(&mut self) -> String {
        let radius = self.planet.radius_m;
        let Some(g) = terragarden::closest(&self.generator, radius, self.astronaut) else {
            return "Nenhum jardim abandonado neste mundo (só em universos v18 ou mais novos, em mundos rochosos com ar).".into();
        };
        let up = g.world(DVec3::new(30.0, 0.0, 0.0)).normalize();
        self.astronaut = up * (self.generator.surface_radius(to_core(up), radius) + 2.0);
        self.foot_velocity = DVec3::ZERO;
        "Teleportado para um jardim de terraformação abandonado.".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        rendering::building_blocks::RESTORATION,
        universe::terragarden::{living, tests::worlds},
        voxel::{block::Voxel, chunk::ChunkData, storage::DeltaStore},
    };
    use std::sync::Arc;

    /// A player beside the core of a garden left for this cause, all loaded.
    fn in_a_garden(cause: Cause) -> (Game, ChunkStreamer, Garden) {
        for planet in worlds() {
            let mut g = Game::new(planet, 11);
            let radius = g.planet.radius_m;
            let Some(f) = terragarden::near(&g.generator, radius, DVec3::X * radius, 14_000.0).into_iter().find(|f| f.cause == cause) else { continue };
            g.mode = Mode::Foot;
            g.astronaut = f.world(DVec3::new(2.0, 0.0, 1.2));
            g.find_garden();
            let mut s = ChunkStreamer::with_store(g.planet.seed, radius, Some(Arc::new(DeltaStore::in_memory())));
            for pos in f.living_cells(radius).into_iter().map(|c| c.0).chain([f.core(radius).chunk]) {
                s.chunks.entry(pos).or_insert_with(|| Arc::new(ChunkData::generate(pos, &g.generator, radius)));
            }
            g.tick_garden(2.0, &mut s);
            return (g, s, f);
        }
        panic!("no garden left for {cause:?}");
    }

    fn core(f: &Garden, g: &Game, s: &ChunkStreamer) -> (crate::voxel::interaction::Cell, Voxel) {
        let c = f.core(g.planet.radius_m);
        (c, s.chunks[&c.chunk].get(c.xyz[0].into(), c.xyz[1].into(), c.xyz[2].into()))
    }

    fn give(g: &mut Game, s: &ChunkStreamer, f: &Garden, id: u16) {
        let slot = g.inventory.selected;
        (g.inventory.slots[slot].id, g.inventory.slots[slot].count) = (id, 1);
        let (cell, block) = core(f, g, s);
        assert!(g.use_plot(cell, block));
        assert_eq!(g.inventory.slots[slot].count, 0, "{id} was taken");
    }

    fn years(g: &mut Game, s: &mut ChunkStreamer, years: f64) -> usize {
        g.progress.years += years;
        g.tick_garden(2.0, s) + g.tick_restoration(2.0, s)
    }

    #[test]
    fn the_missing_seeds_finish_what_the_war_stopped() {
        let (mut g, mut s, f) = in_a_garden(Cause::War);
        let was = g.yard.as_ref().unwrap().green;
        assert_eq!(was, f.wild(g.world_year()));
        let (cell, block) = core(&f, &g, &s);
        assert_eq!(block.id, RESTORATION);
        g.inventory.slots[g.inventory.selected].count = 0;
        assert!(g.use_plot(cell, block));
        let p = g.progress.memory.plots[0].clone();
        assert!(p.garden && p.valid() && p.soil == 1.0 && p.seeds.len() == usize::from(f.kinds()) && p.name().starts_with("Jardim"));
        assert_eq!(p.plants, f64::from(was.count_ones()) / 8.0);
        assert!(p.seeds.iter().all(|s| food_plants::seed_slot(*s).is_some()));
        // Without the seeds it stops where they stopped.
        years(&mut g, &mut s, 80.0);
        assert_eq!(g.yard.as_ref().unwrap().green.count_ones(), u32::from(f.kinds()));
        let missing: Vec<u16> = (0..food_plants::COUNT).map(food_plants::seed_id).filter(|s| !p.seeds.contains(s)).take(KINDS - p.seeds.len()).collect();
        missing.iter().for_each(|id| give(&mut g, &s, &f, *id));
        g.waypoints.clear();
        assert!(years(&mut g, &mut s, 80.0) > 0);
        assert_eq!(g.yard.as_ref().unwrap().green, 0xff);
        let now = g.progress.memory.plots[0].at(g.world_clock());
        assert!(now.complete() && now.reach_m() == 400.0);
        assert!(g.progress.memory.chronicle.iter().any(|e| e.text.contains("Jardim") && e.text.contains("vegetação")));
        let radius = g.planet.radius_m;
        let others = terragarden::near(&g.generator, radius, f.base, KNOWN_M).len() > 1;
        assert_eq!(g.waypoints.len(), usize::from(others), "it knows of the next one");
        for (chunk, x, _, leaf) in f.living_cells(radius) {
            assert_eq!(s.chunks[&chunk].get(x[0].into(), x[1].into(), x[2].into()), living(leaf, true));
        }
        let text = ron::to_string(&g.progress).unwrap();
        assert_eq!(ron::from_str::<crate::progression::Progress>(&text).unwrap().memory, g.progress.memory);
    }

    #[test]
    fn sick_soil_wants_fertiliser_and_frozen_soil_wants_heat() {
        for (cause, id, count) in [(Cause::Soil, crate::comfort::FERTILIZER, 3), (Cause::Cold, crate::tools::RTG_CELL, 1)] {
            let (mut g, mut s, f) = in_a_garden(cause);
            let (cell, block) = core(&f, &g, &s);
            g.inventory.slots[g.inventory.selected].count = 0;
            assert!(g.use_plot(cell, block));
            years(&mut g, &mut s, 60.0);
            assert_eq!(g.yard.as_ref().unwrap().green, 0, "{cause:?}: nothing by itself");
            (0..count).for_each(|_| give(&mut g, &s, &f, id));
            years(&mut g, &mut s, 90.0);
            assert_eq!(g.yard.as_ref().unwrap().green.count_ones(), u32::from(f.kinds()), "{cause:?}");
        }
    }

    #[test]
    fn beds_nobody_tends_follow_the_years_and_spare_the_player() {
        let (mut g, mut s, f) = in_a_garden(Cause::War);
        let radius = g.planet.radius_m;
        let cells = f.living_cells(radius);
        let glass = Voxel { id: 134, orientation: 0, state_data: 0 };
        s.edit(cells[0].0, cells[0].1, glass).unwrap();
        let mut seen = std::collections::HashSet::new();
        for _ in 0..40 {
            let left = g.world_clock();
            let was = f.wild(g.world_year()).count_ones();
            years(&mut g, &mut s, 9.0);
            let now = f.wild(g.world_year());
            assert_eq!(g.yard.as_ref().unwrap().green, now);
            assert_eq!(g.garden_news(left).iter().any(|n| n.contains("jardim")), was != now.count_ones());
            seen.insert(now);
        }
        assert!(seen.len() > 3 && seen.contains(&0));
        let c = &cells[0];
        assert_eq!(s.chunks[&c.0].get(c.1[0].into(), c.1[1].into(), c.1[2].into()), glass);
        // Leaves taken in a season do not grow again in the same one.
        let turned = g.tick_garden(2.0, &mut s);
        assert_eq!(turned, 0);
        assert!(g.garden_reading().unwrap().len() == 2);
    }

    #[test]
    fn plants_stand_on_the_green_beds_only() {
        let (mut g, mut s, f) = in_a_garden(Cause::War);
        let radius = g.planet.radius_m;
        g.progress.years += (0..600).map(f64::from).find(|y| f.wild(*y) != 0 && f.wild(*y).count_ones() < 6).unwrap();
        g.tick_garden(2.0, &mut s);
        g.tick_restoration(2.0, &mut s);
        let green = g.yard.as_ref().unwrap().green;
        let plants = restoration::sward(g.planet.seed, radius, &g.restoration.greens, f.base, &[]);
        assert!(plants.len() > 60, "{}", plants.len());
        for p in &plants {
            let q = f.local(p.position);
            assert!((-0.6..0.6).contains(&q.z), "{q}");
            assert!(matches!(f.part(DVec3::new(q.x, q.y, -0.5)), Some(terragarden::Part::Living(bed, false)) if green & 1 << bed != 0));
        }
    }
}
