//! Where the ancient machines live: the core, the round of the drones and the
//! fallen blocks of the larger v9 ruins and the v10 cities. All of it is read
//! from sites the generator already builds; nothing here changes the land.
use super::{planet::PlanetGenerator, ruins::Kind, ruins_v9, structures_v10};
use crate::{
    tools as t,
    voxel::{block::Voxel, chunk::ChunkPos, cubesphere::{split, Grid}},
};
use glam::DVec3;

/// How far from the core the drones and the panel exist.
pub const NEAR_M: f64 = 320.0;
/// Seconds a drone stops at each point of the round, and at the core.
const STOP_S: f64 = 4.0;
const DOCK_S: f64 = 25.0;

/// A block that fell, and where it goes back.
pub type Scar = ((ChunkPos, [u8; 3]), Voxel);

#[derive(Clone, Debug)]
enum Place {
    Ruin(ruins_v9::Site),
    City(structures_v10::Site),
}

#[derive(Clone, Debug)]
pub struct Installation {
    pub key: u64,
    pub name: String,
    /// Where to look for the core.
    pub heart: String,
    pub core: DVec3,
    /// What it fabricates.
    pub product: u16,
    pub drones: usize,
    /// Its defenders only wake when somebody claims the core.
    pub sleeping_guard: bool,
    pub round: Round,
    place: Place,
}

/// A closed path walked by the clock: the same for everybody, never saved.
#[derive(Clone, Debug)]
pub struct Round {
    /// Point, and the moment of the cycle a drone reaches and leaves it.
    stops: Vec<(DVec3, f64, f64)>,
}

impl Round {
    fn new(points: Vec<(DVec3, bool)>, speed: f64) -> Self {
        let last = points.len() - 1;
        let mut stops: Vec<(DVec3, f64, f64)> = Vec::with_capacity(points.len());
        for (i, (p, rests)) in points.into_iter().enumerate() {
            let reach = stops.last().map_or(0.0, |(q, _, left)| left + p.distance(*q) / speed);
            let wait = if i == last { DOCK_S } else if rests && i > 0 { STOP_S } else { 0.0 };
            stops.push((p, reach, reach + wait));
        }
        Self { stops }
    }

    pub fn seconds(&self) -> f64 {
        self.stops.last().map_or(1.0, |s| s.2).max(1.0)
    }

    /// Position, direction of flight and whether it is standing still.
    pub fn at(&self, clock: f64) -> (DVec3, DVec3, bool) {
        let now = clock.rem_euclid(self.seconds());
        let i = self.stops.partition_point(|s| s.1 <= now).max(1) - 1;
        let (here, _, leaves) = self.stops[i];
        let next = self.stops.get(i + 1).map_or(here, |s| s.0);
        let ahead = (next - here).normalize_or_zero();
        let Some(&(_, reach, _)) = self.stops.get(i + 1).filter(|_| now > leaves) else { return (here, ahead, true) };
        (here.lerp(next, ((now - leaves) / (reach - leaves).max(1e-9)).clamp(0.0, 1.0)), ahead, false)
    }
}

impl Installation {
    fn ruin(site: ruins_v9::Site, radius: f64) -> Option<Self> {
        let drones = match site.scale {
            ruins_v9::Scale::Outpost => return None,
            ruins_v9::Scale::Complex => 3,
            ruins_v9::Scale::Citadel => 5,
        };
        let grid = Grid::new(radius);
        let at = |(x, y): (f64, f64), h: f64| grid.world(site.face, site.center.0 as f64 + x, site.center.1 as f64 + y, site.floor as f64 + h);
        let round = site.round();
        let mut points: Vec<_> = round.iter().map(|p| (at(*p, 1.4), true)).collect();
        if points.len() == 1 {
            points.push(points[0]);
        }
        Some(Self {
            key: site.key,
            name: format!("{} · {}", site.scale.label(), site.kind.label()),
            heart: format!("no teto da sala «{}»", site.heart()),
            core: at(round[0], 3.4),
            product: match site.kind {
                Kind::Shelter => t::RATION,
                Kind::Laboratory => t::MEDKIT,
                Kind::Wreck => t::IRON_INGOT,
                Kind::Bunker => t::ENERGY_CELL,
                Kind::RuinedCity => t::BRONZE_INGOT,
                Kind::CommandVault => t::CRYSTAL,
                Kind::RelayTower => t::COPPER_INGOT,
            },
            drones,
            sleeping_guard: false,
            round: Round::new(points, 1.5),
            place: Place::Ruin(site),
        })
    }

    fn city(site: structures_v10::Site, generator: &PlanetGenerator, radius: f64) -> Option<Self> {
        use structures_v10::SiteKind;
        let (name, product, drones) = match site.kind {
            SiteKind::City => ("Cidade antiga", t::IRON_INGOT, 8),
            SiteKind::Unique => ("Grande Estrutura", t::GOLD_INGOT, 6),
            _ => return None,
        };
        let c = site.plaza_corner();
        let points = site.flight(generator, radius).into_iter().map(|(x, y, z, stop)| (site.world(x, y, z), stop)).collect();
        Some(Self {
            key: site.hash,
            name: name.into(),
            heart: "na praça central".into(),
            core: site.world(c, 2.6, c),
            product,
            drones,
            sleeping_guard: true,
            round: Round::new(points, 5.0),
            place: Place::City(site),
        })
    }

    /// Every fallen block, from the ground up: the order of the rebuilding.
    pub fn scars(&self, generator: &PlanetGenerator, radius: f64) -> Vec<Scar> {
        let mut all: Vec<((ChunkPos, [u8; 3]), f64, Voxel)> = match &self.place {
            Place::City(site) => site.scars(generator, radius),
            Place::Ruin(site) => {
                let grid = Grid::new(radius);
                let mid = |v: i64| v as f64 + 0.5;
                site.scars().into_iter().filter_map(|((x, y), h, v)| {
                    let cell = grid.cell(grid.world(site.face, mid(site.center.0 + x), mid(site.center.1 + y), mid(site.floor + h)));
                    (split(cell.0.x).0 == site.face).then_some((cell, h as f64, v))
                }).collect()
            }
        };
        let order = |c: &(ChunkPos, [u8; 3])| (c.0.x, c.0.y, c.0.z, c.1);
        all.sort_by(|a, b| a.1.round().total_cmp(&b.1.round()).then_with(|| order(&a.0).cmp(&order(&b.0))));
        all.into_iter().map(|(cell, _, v)| (cell, v)).collect()
    }

    /// Where drone `i` is, which way it flies and whether it stands still.
    pub fn drone(&self, i: usize, clock: f64) -> (DVec3, DVec3, bool) {
        let share = i as f64 / self.drones as f64;
        let (at, ahead, still) = self.round.at(clock + share * self.round.seconds());
        // Each one keeps its own height, so they pass each other.
        (at + at.normalize() * (0.25 * i as f64), ahead, still)
    }
}

/// A site that holds an installation, before its round is worked out.
pub struct Found {
    pub key: u64,
    pub at: DVec3,
    place: Place,
}

impl Found {
    pub fn open(self, generator: &PlanetGenerator, radius: f64) -> Option<Installation> {
        match self.place {
            Place::Ruin(site) => Installation::ruin(site, radius),
            Place::City(site) => Installation::city(site, generator, radius),
        }
    }
}

/// The closest site with an installation within `reach_m` of a point.
pub fn nearest(generator: &PlanetGenerator, radius: f64, near: DVec3, reach_m: f64) -> Option<Found> {
    within(generator, radius, near, reach_m).into_iter().min_by(|a, b| a.at.distance_squared(near).total_cmp(&b.at.distance_squared(near)))
}

/// Every site with an installation within `reach_m` of a point.
pub fn within(generator: &PlanetGenerator, radius: f64, near: DVec3, reach_m: f64) -> Vec<Found> {
    use structures_v10::SiteKind;
    let ruins = ruins_v9::sites_within(generator, radius, near, reach_m)
        .into_iter()
        .filter(|s| s.scale != ruins_v9::Scale::Outpost)
        .map(|s| Found { key: s.key, at: ruins_v9::position(&s, radius), place: Place::Ruin(s) });
    let cities = structures_v10::nearby(generator, radius, near, reach_m)
        .into_iter()
        .filter(|s| matches!(s.kind, SiteKind::City | SiteKind::Unique))
        .map(|s| Found { key: s.hash, at: s.center, place: Place::City(s) });
    ruins.chain(cities).filter(|f| f.at.distance(near) <= reach_m).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::planet::Planet;

    /// A few installations of each sort from real planets.
    fn found(cities: bool) -> Vec<(Planet, PlanetGenerator, Installation)> {
        let mut out = Vec::new();
        for planet in (0..40_u64).flat_map(|s| crate::universe::star_system::StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x434f), 14, true).planets).filter(|p| p.landable() && p.radius_m > 200_000.0) {
            let generator = PlanetGenerator::new(planet.seed);
            for k in 0..6 {
                let a = f64::from(k) * 1.1 + 0.3;
                let near = DVec3::new(a.cos(), a.sin(), 0.4).normalize() * planet.radius_m;
                let site = if cities {
                    structures_v10::nearby(&generator, planet.radius_m, near, 30_000.0).into_iter().filter(|s| s.kind == structures_v10::SiteKind::City).find_map(|s| Installation::city(s, &generator, planet.radius_m))
                } else {
                    ruins_v9::sites_within(&generator, planet.radius_m, near, 1500.0).into_iter().find_map(|s| Installation::ruin(s, planet.radius_m))
                };
                if let Some(s) = site {
                    out.push((planet.clone(), PlanetGenerator::new(planet.seed), s));
                    break;
                }
            }
            if out.len() == 2 {
                break;
            }
        }
        assert!(!out.is_empty());
        out
    }

    #[test]
    fn the_round_is_closed_and_never_jumps() {
        for (_, _, inst) in found(false).into_iter().chain(found(true)) {
            let cycle = inst.round.seconds();
            assert!(cycle.is_finite() && cycle > 20.0, "{}: {cycle}", inst.name);
            let mut last = inst.round.at(0.0).0;
            let steps = (cycle * 4.0) as usize;
            for i in 1..=steps + 8 {
                let now = inst.round.at(i as f64 * 0.25).0;
                assert!(now.distance(last) < 1.4, "{} jumps {:.1} m", inst.name, now.distance(last));
                last = now;
            }
        }
    }

    #[test]
    fn drones_never_fly_through_what_stands() {
        for (planet, generator, inst) in found(false).into_iter().chain(found(true)) {
            let grid = Grid::new(planet.radius_m);
            let mut chunks = std::collections::HashMap::new();
            let steps = (inst.round.seconds() * 2.0) as usize;
            for drone in [0, inst.drones - 1] {
                for i in 0..steps {
                    let (at, ..) = inst.drone(drone, i as f64 * 0.5);
                    let (pos, x) = grid.cell(at);
                    let chunk = chunks.entry(pos).or_insert_with(|| crate::voxel::chunk::ChunkData::generate(pos, &generator, planet.radius_m));
                    let v = chunk.get(x[0].into(), x[1].into(), x[2].into());
                    assert!(!v.is_solid(), "{} meets block {} at {:.1}s", inst.name, v.id, i as f64 * 0.5);
                }
            }
        }
    }

    #[test]
    fn scars_are_open_cells_where_a_block_belongs() {
        for (planet, generator, inst) in found(false).into_iter().chain(found(true)) {
            let scars = inst.scars(&generator, planet.radius_m);
            assert!(scars.len() > 20, "{}: {}", inst.name, scars.len());
            let mut seen = std::collections::HashSet::new();
            assert!(scars.iter().all(|(cell, v)| seen.insert(*cell) && *v != Voxel::AIR));
            let mut chunks = std::collections::HashMap::new();
            let open = scars.iter().filter(|((pos, x), _)| {
                let chunk = chunks.entry(*pos).or_insert_with(|| crate::voxel::chunk::ChunkData::generate(*pos, &generator, planet.radius_m));
                chunk.get(x[0].into(), x[1].into(), x[2].into()) == Voxel::AIR
            }).count();
            assert!(open * 10 > scars.len() * 6, "{}: {open} of {}", inst.name, scars.len());
            assert_eq!(scars, inst.scars(&generator, planet.radius_m));
        }
    }
}
