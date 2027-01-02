//! Land the player has seen from close by (theses 31 and 32). The generator
//! knows the whole planet; the map must tell apart what was surveyed on the
//! way from what the orbital scanner only estimates.
use super::*;
use crate::voxel::cubesphere::Grid;

/// Side of a surveyed square, in metres.
const CELL_M: f64 = 512.0;
/// Squares kept over all planets; the oldest are forgotten first.
const KEPT: usize = 6000;
/// What a person on foot takes in around them.
const EYE_M: f64 = 400.0;
/// The most a ship takes in, however high.
const SWATH_M: f64 = 1500.0;

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Explored {
    /// (planet, squares in the order they were seen).
    worlds: Vec<(u64, Vec<u64>)>,
}

fn key(grid: Grid, at: DVec3) -> u64 {
    let g = grid.locate(at);
    let square = |v: f64| (v * crate::voxel::chunk::VOXEL_SIZE_M / CELL_M).max(0.0) as u64 & 0xffff;
    (g.face as u64) << 32 | square(g.a) << 16 | square(g.b)
}

/// A frozen copy for the map's worker.
pub struct Seen {
    grid: Grid,
    squares: std::collections::HashSet<u64>,
}

impl Seen {
    pub fn holds(&self, at: DVec3) -> bool {
        self.squares.contains(&key(self.grid, at))
    }
}

impl Explored {
    /// Squares surveyed on a planet, and the land they cover in km².
    pub fn area(&self, planet: u64) -> (usize, f64) {
        let n = self.worlds.iter().find(|(p, _)| *p == planet).map_or(0, |(_, s)| s.len());
        (n, n as f64 * (CELL_M / 1000.0).powi(2))
    }

    pub fn holds(&self, planet: u64, radius_m: f64, at: DVec3) -> bool {
        let k = key(Grid::new(radius_m), at);
        self.worlds.iter().any(|(p, s)| *p == planet && s.contains(&k))
    }

    pub fn seen(&self, planet: u64, radius_m: f64) -> Seen {
        Seen {
            grid: Grid::new(radius_m),
            squares: self.worlds.iter().filter(|(p, _)| *p == planet).flat_map(|(_, s)| s.iter().copied()).collect(),
        }
    }

    /// Everything within `reach` metres of `at`.
    pub fn survey(&mut self, planet: u64, radius_m: f64, at: DVec3, reach: f64) {
        let grid = Grid::new(radius_m);
        let up = at.normalize_or_zero();
        let east = up.any_orthonormal_vector();
        let north = up.cross(east);
        let i = self.worlds.iter().position(|(p, _)| *p == planet).unwrap_or_else(|| {
            self.worlds.push((planet, Vec::new()));
            self.worlds.len() - 1
        });
        let squares = &mut self.worlds[i].1;
        let steps = (reach / (CELL_M * 0.5)).ceil() as i32;
        for x in -steps..=steps {
            for y in -steps..=steps {
                let (dx, dy) = (f64::from(x) * CELL_M * 0.5, f64::from(y) * CELL_M * 0.5);
                if dx * dx + dy * dy > reach * reach {
                    continue;
                }
                let k = key(grid, up * radius_m + east * dx + north * dy);
                if !squares.contains(&k) {
                    squares.push(k);
                }
            }
        }
        let mut over = self.worlds.iter().map(|(_, s)| s.len()).sum::<usize>().saturating_sub(KEPT);
        for (_, squares) in &mut self.worlds {
            let n = over.min(squares.len());
            squares.drain(..n);
            over -= n;
        }
        self.worlds.retain(|(p, s)| *p == planet || !s.is_empty());
    }
}

impl Game {
    /// Creative builders and spectators read the whole map.
    pub fn knows_the_land(&self) -> bool {
        self.inventory.creative || self.spectator
    }

    pub(super) fn tick_explored(&mut self) {
        let (planet, radius) = (self.planet.seed, self.planet.radius_m);
        let at = self.position();
        if self.mode == Mode::Mothership || self.explored_at.is_some_and(|(p, old)| p == planet && old.distance(at) < 100.0) {
            return;
        }
        let height = self.altitude();
        if height > SKY_M {
            return;
        }
        self.explored_at = Some((planet, at));
        self.progress.explored.survey(planet, radius, at, (EYE_M + height.max(0.0)).min(SWATH_M));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_land_that_was_seen_is_known_and_the_file_stays_small() {
        let (r, here) = (6_371_000.0, DVec3::new(0.3, 0.5, 0.8).normalize());
        let mut e = Explored::default();
        e.survey(7, r, here * r, EYE_M);
        assert!(e.holds(7, r, here * (r + 90.0)), "at any height");
        assert!(!e.holds(8, r, here * r), "another planet");
        let side = here.any_orthonormal_vector();
        assert!(!e.holds(7, r, here * r + side * 5000.0));
        let few = e.area(7).0;
        e.survey(7, r, here * r, EYE_M);
        assert_eq!(e.area(7).0, few, "the same place counts once");
        // A long flight, then another world: bounded, newest kept.
        for i in 0..1500 {
            e.survey(7, r, here * r + side * (f64::from(i) * 1000.0), SWATH_M);
        }
        e.survey(9, r, here * r, EYE_M);
        let all: usize = e.worlds.iter().map(|w| w.1.len()).sum();
        assert!(all <= KEPT, "{all}");
        assert!(e.holds(9, r, here * r) && !e.holds(7, r, here * r));
        assert!(e.seen(9, r).holds(here * r));
        assert!(ron::to_string(&e).unwrap().len() < 120_000);
    }

    #[test]
    fn walking_surveys_and_orbit_does_not() {
        let mut g = Game::new(Planet::generate(72, 0), 17);
        g.mode = Mode::Foot;
        g.tick_explored();
        assert!(g.progress.explored.area(g.planet.seed).0 > 0);
        let mut g = Game::new(Planet::generate(72, 0), 17);
        g.mode = Mode::Ship;
        g.ship = g.ship.normalize() * (g.planet.radius_m + 80_000.0);
        g.tick_explored();
        assert_eq!(g.progress.explored.area(g.planet.seed).0, 0);
    }
}
