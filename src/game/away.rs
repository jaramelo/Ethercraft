//! What happened on a planet while the player was somewhere else.
use super::*;
use crate::simulation::livestock;

use crate::ecomemory::YEAR_S;
/// Shorter trips change nothing.
const MIN_AWAY_S: f64 = 60.0;
/// Growth credited at most: enough for every crop to ripen.
const MAX_GROWTH_S: f64 = 14_400.0;
const BIRTHS_AFTER_S: f64 = 1_200.0;

impl Game {
    /// Seconds on the player's calendar, relativistic trips included.
    pub fn world_clock(&self) -> f64 {
        self.environment.time_s + self.progress.years * YEAR_S
    }

    /// Notes when this planet was left; a later call keeps the first note.
    pub fn leave_planet(&mut self) {
        let seed = self.planet.seed;
        if !self.progress.left.iter().any(|(p, _)| *p == seed) {
            let now = self.world_clock();
            self.progress.left.push((seed, now));
        }
    }

    /// Touchdown: grows what was left here and tells the planet's rules once.
    pub(crate) fn arrive_on_surface(&mut self) {
        self.horizon = super::horizon::Horizon::landed();
        self.scan_landing();
        let mut news = self.catch_up();
        let seed = self.planet.seed;
        if !self.progress.landed.contains(&seed) {
            self.progress.landed.push(seed);
            self.chronicle(format!("Primeiro pouso neste mundo ({}).", self.planet.class().name));
            news = planet_rules::rules(&self.planet);
        }
        if !news.is_empty() {
            self.vesper.announce("arrival", crate::vesper::Mood::Info, news.join(" "));
        }
    }

    fn catch_up(&mut self) -> Vec<String> {
        let seed = self.planet.seed;
        let Some(i) = self.progress.left.iter().position(|(p, _)| *p == seed) else {
            return Vec::new();
        };
        let (_, left) = self.progress.left.swap_remove(i);
        let away = self.world_clock() - left;
        // Somebody who stayed kept everything running.
        let kept = self.party.peers.iter().any(|p| p.pose.is_some_and(|q| q.planet == seed));
        if away < MIN_AWAY_S || kept {
            return Vec::new();
        }
        // shortcut: spent as each chunk loads and not saved; save it if players quit before reaching the farm.
        let grown = away.min(MAX_GROWTH_S);
        self.growth_debt = self
            .crops
            .keys()
            .chain(self.producers.keys())
            .filter(|k| k.0 == seed)
            .map(|k| (*k, grown))
            .collect();
        let crops = self.crops.keys().filter(|k| k.0 == seed).count();
        let births = if away >= BIRTHS_AFTER_S { livestock::births_while_away(&mut self.livestock, seed) } else { 0 };
        let herd = self.herd_news(away / YEAR_S);
        // Stations already run during local trips; only the years were skipped.
        if away > YEAR_S {
            self.stations.run_alone(seed, planet_rules::fuel_yield(planet_rules::oxygen_pa(&self.planet)));
        }
        let mut news = self.ecology_news(left);
        if crops > 0 {
            news.push(format!("Enquanto a gente viajava, {crops} canteiro(s) seguiram crescendo aqui."));
        }
        news.extend(herd);
        if births > 0 {
            news.push(format!("E nasceram {births} filhote(s)!"));
        }
        news
    }

    /// Growth owed to one crop or hive since the last visit, paid once.
    pub(super) fn owed_growth(&mut self, key: &crate::stations::StationKey) -> f64 {
        self.growth_debt.remove(key).unwrap_or(0.0)
    }

    /// A village that grew puts up four lamp posts, wider at each level.
    pub(super) fn light_village(&mut self, chunks: &mut ChunkStreamer) -> usize {
        use crate::voxel::{block::{Voxel, BIOLUM_LAMP, FENCE}, interaction::Cell};
        let Some((site, level)) = self.villagers.grown else {
            return 0;
        };
        let up = site.normalize();
        let side = up.cross(DVec3::Z).try_normalize().unwrap_or(DVec3::X);
        let other = up.cross(side);
        let mut posts = Vec::new();
        for i in 0..4 {
            let angle = f64::from(i) * std::f64::consts::FRAC_PI_2 + f64::from(level) * 0.5;
            let d = (site + (side * angle.cos() + other * angle.sin()) * (9.0 + 3.0 * f64::from(level))).normalize();
            let floor = chunks.ground_below(d, site.length() + 6.0, &self.generator, self.planet.radius_m);
            let base = Cell::at(chunks.grid, d * (floor + 0.5));
            let cells = [0, 1, 2].map(|h| chunks.grid.offset(base.chunk, base.xyz, [0, 0, h]));
            if cells.iter().any(|(p, _)| !chunks.chunks.contains_key(p)) {
                return 0; // tried again once the terrain is in
            }
            posts.push(cells);
        }
        self.villagers.grown = None;
        let mut edits = Vec::new();
        for cells in posts {
            let free = cells.iter().all(|(p, c)| {
                chunks.chunks[p].get(c[0] as usize, c[1] as usize, c[2] as usize) == Voxel::AIR
            });
            if free {
                for ((pos, xyz), id) in cells.into_iter().zip([FENCE, FENCE, BIOLUM_LAMP]) {
                    edits.push((pos, xyz, Voxel { id, orientation: 0, state_data: 0 }));
                }
            }
        }
        self.vesper.announce(
            "village_grew",
            crate::vesper::Mood::Info,
            "A vila cresceu desde a última visita: tem gente nova e postes acesos. Suas trocas ajudaram.",
        );
        chunks.edit_many(&edits).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::{block::Voxel, chunk::ChunkData, interaction::Cell};

    fn game() -> Game {
        Game::new(Planet::generate(72, 0), 17)
    }

    #[test]
    fn a_farm_left_behind_ripens_while_the_player_travels() {
        use crate::rendering::building_blocks::MUSHROOM_BED;
        let mut g = game();
        let mut stream = ChunkStreamer::new(1, g.planet.seed, g.planet.radius_m, None);
        let pos = stream.grid.chunk(DVec3::X * g.planet.radius_m);
        let mut data = ChunkData::empty();
        data.set(5, 5, 5, Voxel { id: MUSHROOM_BED, orientation: 0, state_data: 0 });
        data.set(5, 5, 7, Voxel::BASALT);
        stream.seed([(pos, data)]);
        let key = g.station_key(Cell { chunk: pos, xyz: [5, 5, 5] });
        g.producers.insert(key, 0.0);
        g.leave_planet();
        g.environment.time_s += 1000.0;
        g.leave_planet();
        assert_eq!(g.progress.left.len(), 1, "the first departure counts");
        g.arrive_on_surface();
        g.tick_producers(5.0, &mut stream);
        assert_eq!(stream.chunks[&pos].get(5, 5, 5).state_data, 3, "filled in one visit");
        assert!(g.progress.left.is_empty() && g.growth_debt.is_empty());
        assert!(g.progress.landed.contains(&g.planet.seed));
    }

    #[test]
    fn a_short_hop_owes_nothing_and_years_ripen_everything() {
        let mut g = game();
        let key = (g.planet.seed, crate::voxel::chunk::ChunkPos::new(0, 0, 0), [1, 1, 1]);
        g.crops.insert(key, 0.0);
        g.leave_planet();
        g.environment.time_s += 30.0;
        g.arrive_on_surface();
        assert!(g.growth_debt.is_empty());
        g.leave_planet();
        g.progress.years += 13.0;
        g.arrive_on_surface();
        assert_eq!(g.owed_growth(&key), MAX_GROWTH_S);
        assert_eq!(g.owed_growth(&key), 0.0, "paid once");
    }

    #[test]
    fn hunters_are_drawn_between_two_steps_and_end_where_they_are() {
        let mut g = game();
        let mut stream = ChunkStreamer::new(1, g.planet.seed, g.planet.radius_m, None);
        let at = g.astronaut + g.directions().0 * 6.0;
        g.enemies.spawn(crate::simulation::enemies::EnemyKind::Wolf, at);
        g.advance(1, &mut stream);
        let n = g.enemies.items.len() - 1;
        let here = g.enemies.items[n].position;
        // As if the last step had taken it half a metre.
        let before = here - g.right_direction() * 0.5;
        g.mobs_before[n] = before;
        let real = g.mobs_between(0.25);
        assert!(g.enemies.items[n].position.distance(before) - 0.125 < 1e-6);
        assert!((g.enemies.items[n].position.distance(here) - 0.375).abs() < 1e-6);
        g.mobs_back(&real);
        assert_eq!(g.enemies.items[n].position, here);
        // A blink away is not smeared, and a list that changed is left alone.
        g.mobs_before[n] = here + g.right_direction() * 20.0;
        g.mobs_between(0.5);
        assert_eq!(g.enemies.items[n].position, here);
        g.mobs_before.push(here);
        g.mobs_between(0.5);
        assert_eq!(g.enemies.items[n].position, here);
    }

    #[test]
    fn the_world_runs_without_a_window() {
        let mut g = game();
        let mut stream = ChunkStreamer::new(1, g.planet.seed, g.planet.radius_m, None);
        let before = g.environment.time_s;
        assert!(g.advance(0, &mut stream).is_none());
        for _ in 0..30 {
            assert!(g.advance(2, &mut stream).is_some());
            g.tick_world(2.0 * crate::core::clock::STEP_S, &mut stream);
        }
        assert!(g.environment.time_s > before && !g.paused_by_panel());
        g.inventory_open = true;
        assert!(g.paused_by_panel());
    }
}
