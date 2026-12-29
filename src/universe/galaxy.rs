use super::star_system::StarSystem;
use crate::core::seed::spatial_seed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GalaxyCell {
    pub x: i64,
    pub y: i64,
    pub z: i64,
}

impl GalaxyCell {
    pub const ORIGIN: Self = Self { x: 0, y: 0, z: 0 };
}

pub struct Galaxy {
    seed: u64,
    version: u8,
}

impl Galaxy {
    /// A new universe at the current worldgen version (see
    /// `formation::new_universe_version`); saved universes use `with_version`.
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            version: super::formation::new_universe_version(),
        }
    }

    pub const fn with_version(seed: u64, version: u8) -> Self {
        Self { seed, version }
    }

    /// One potential system per integer cell; occupancy is deterministic (1 in 8).
    pub fn system_at(&self, cell: GalaxyCell) -> Option<StarSystem> {
        let seed = spatial_seed(self.seed, 0x574f_524c_4453, cell.x, cell.y, cell.z);
        if cell != GalaxyCell::ORIGIN && seed & 7 != 0 {
            return None;
        }
        let mut system = StarSystem::generate_version(seed, self.version, cell == GalaxyCell::ORIGIN);
        super::demiurge::extend(self.seed, cell, &mut system);
        Some(system)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_cell_same_system() {
        let galaxy = Galaxy::new(73);
        let cell = GalaxyCell {
            x: -12493,
            y: -842,
            z: 5192,
        };
        assert_eq!(galaxy.system_at(cell), galaxy.system_at(cell));
        assert!(galaxy.system_at(GalaxyCell::ORIGIN).is_some());
    }

    #[test]
    fn legacy_universes_keep_the_exact_old_planet_identity_and_orbits() {
        for master in 0..30 {
            let seed = spatial_seed(master, 0x574f_524c_4453, 0, 0, 0);
            let system = Galaxy::with_version(master, 0)
                .system_at(GalaxyCell::ORIGIN)
                .unwrap();
            assert_eq!(
                system.planets[0],
                crate::universe::planet::Planet::generate(seed, 0)
            );
            assert_eq!(system.generation_version, 0);
            assert_ne!(
                system.planets[0].seed,
                Galaxy::new(master)
                    .system_at(GalaxyCell::ORIGIN)
                    .unwrap()
                    .planets[0]
                    .seed
            );
        }
    }
}
