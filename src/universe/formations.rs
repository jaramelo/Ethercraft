//! Bounded, seeded local geology. Every chunk evaluates the same neighboring
//! world-space anchors; no writes into another chunk and no arrival-order RNG.
use super::{
    formation, geology,
    planet::{Planet, PlanetGenerator},
};
use crate::{
    core::{
        math::Vec3d,
        seed::{mix64, spatial_seed, unit_float},
    },
    voxel::{
        block::Voxel,
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::Grid,
    },
};
use glam::DVec3;
const SITE: f64 = 128.0;
pub const HOT_BRINE: u8 = 200;


/// What a v9 vent is made of, from the planet family and its temperature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpringKind {
    /// Living worlds: hot brine and thermophile mats.
    Mats,
    /// Hot volcanic worlds: lava lake ringed by basalt, sulfur and rust.
    Lava,
    /// Cooler volcanic worlds (Io-like): molten sulfur pools.
    Sulfur,
    /// Acid and dense-atmosphere worlds (Dallol-like): sulfate and salt.
    Acid,
    /// Cold hydrocarbon worlds (Titan-like): methane with tholin shores.
    Methane,
    /// Frozen worlds below ~90 K (Triton-like): nitrogen geysers.
    Nitrogen,
    /// Frozen worlds above that: ammonia-water cryovolcanism.
    Ammonia,
    /// Arid and tidally locked worlds: brine on salt pans.
    Salt,
    /// Metallic worlds: iron-oxide and ochre terraces.
    Ochre,
    /// Radiation worlds: glowing autunite crusts.
    Uranium,
}

struct Palette {
    fluid: u16,
    state: u8,
    bowl: u16,
    margin: u16,
    bands: [u16; 4],
    terrace: u16,
    rim: u16,
}

impl SpringKind {
    pub fn for_world(class: super::biome::BiomeClass, temperature_k: f64, living: bool) -> Self {
        use super::biome::BiomeClass as C;
        // Life needs liquid water; extreme cold decides before the family,
        // because a biome's family can outlive the climate that made it.
        if living && (250.0..=340.0).contains(&temperature_k) {
            return Self::Mats;
        }
        if temperature_k < 90.0 {
            return Self::Nitrogen;
        }
        if class == C::HydrocarbonWorld && temperature_k < 200.0 {
            return Self::Methane;
        }
        if temperature_k < 250.0 {
            return Self::Ammonia;
        }
        match class {
            C::ExoticBiosphere => Self::Salt,
            C::VolcanicWorld if temperature_k > 600.0 => Self::Lava,
            C::VolcanicWorld => Self::Sulfur,
            C::DenseAtmosphereWorld => Self::Acid,
            C::HydrocarbonWorld if temperature_k < 200.0 => Self::Methane,
            C::HydrocarbonWorld => Self::Sulfur,
            C::CryoVolatileWorld | C::OceanIceWorld if temperature_k < 90.0 => Self::Nitrogen,
            C::CryoVolatileWorld | C::OceanIceWorld if temperature_k < 250.0 => Self::Ammonia,
            C::CryoVolatileWorld | C::OceanIceWorld => Self::Salt,
            C::HyperAridWorld | C::TidalLockedWorld => Self::Salt,
            C::MetallicWorld => Self::Ochre,
            C::RadiationWorld => Self::Uranium,
        }
    }

    fn palette(self) -> Palette {
        use crate::rendering::spring_blocks::*;
        use super::geology::{GYPSUM, HALITE, SULFUR, THOLIN};
        let p = |fluid, state, bowl, margin, bands, terrace, rim| Palette { fluid, state, bowl, margin, bands, terrace, rim };
        match self {
            Self::Mats => p(275, HOT_BRINE, SINTER, MAT_GREEN, [MAT_GREEN, MAT_YELLOW, MAT_ORANGE, MAT_RUST], SINTER, MAT_RUST),
            Self::Lava => p(273, 0, 1, 1, [1, SULFUR, IRON_OXIDE, GYPSUM], 1, SULFUR),
            Self::Sulfur => p(276, 0, SULFUR, SULFUR, [SULFUR, IRON_OXIDE, SULFUR, 1], 1, IRON_OXIDE),
            Self::Acid => p(274, 0, SULFATE, SULFATE, [SULFATE, SULFUR, HALITE, IRON_OXIDE], HALITE, IRON_OXIDE),
            Self::Methane => p(271, 0, DARK_SAND, DARK_SAND, [DARK_SAND, THOLIN, DARK_SAND, THOLIN], THOLIN, DARK_SAND),
            Self::Nitrogen => p(272, 0, BLUE_ICE, BLUE_ICE, [BLUE_ICE, N2_FROST, PLUME, N2_FROST], N2_FROST, PLUME),
            Self::Ammonia => p(277, 0, BLUE_ICE, BLUE_ICE, [BLUE_ICE, N2_FROST, BLUE_ICE, PLUME], N2_FROST, PLUME),
            Self::Salt => p(275, 0, HALITE, HALITE, [HALITE, GYPSUM, IRON_OXIDE, HALITE], GYPSUM, IRON_OXIDE),
            Self::Ochre => p(275, 0, IRON_OXIDE, IRON_OXIDE, [IRON_OXIDE, OCHRE, IRON_OXIDE, 1], OCHRE, IRON_OXIDE),
            Self::Uranium => p(275, 0, AUTUNITE, AUTUNITE, [AUTUNITE, GYPSUM, AUTUNITE, IRON_OXIDE], GYPSUM, AUTUNITE),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Formation {
    pub center: DVec3,
    pub radius: f64,
    pub spring: bool,
    /// v9: the spring is a banded chemical vent (see [`SpringKind`]).
    pub prismatic: bool,
    pub kind: SpringKind,
    /// No air to hold a liquid: the vent is a dry crater with its crusts.
    pub dry: bool,
    scenic: bool,
    rock: u16,
    hash: u64,
}
fn core(p: DVec3) -> Vec3d {
    Vec3d::new(p.x, p.y, p.z)
}
pub fn discover(generator: &PlanetGenerator, radius: f64, near: DVec3) -> Vec<Formation> {
    if !formation::modern(generator.seed()) {
        return Vec::new();
    }
    let air = Planet::atmosphere_from_seed(generator.seed());
    let base = (near / SITE).floor();
    let mut result = Vec::new();
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                let key = [base.x as i64 + x, base.y as i64 + y, base.z as i64 + z];
                let mut hash = spatial_seed(generator.seed(), 0x4d49_4352, key[0], key[1], key[2]);
                if hash % 100 > 57 {
                    continue;
                }
                let p = DVec3::new(
                    key[0] as f64 + 0.5,
                    key[1] as f64 + 0.5,
                    key[2] as f64 + 0.5,
                ) * SITE;
                if p.length() < 1.0 {
                    continue;
                }
                let up = p.normalize();
                let r = generator.surface_radius(core(up), radius);
                let center = up * r;
                let owner = (center / SITE).floor();
                if [owner.x as i64, owner.y as i64, owner.z as i64] != key {
                    continue;
                }
                if generator.liquid_over(core(up), radius).is_some() {
                    continue;
                }
                let scenic = formation::scenic(generator.seed());
                if scenic {
                    // A region shares a geological silhouette; individuals
                    // vary in size and angle rather than choosing random types.
                    let biome = generator.biome_at(core(center));
                    let identity = mix64(generator.seed() ^ u64::from(biome.surface_id()));
                    let shape = (identity >> 12) % 4;
                    hash = (hash & !(3 << 12)) | (shape << 12);
                }
                let size = if scenic {
                    8.0 + unit_float(mix64(hash)) * 6.0
                } else {
                    4.0 + unit_float(mix64(hash)) * 5.0
                };
                let side = up
                    .cross(if up.z.abs() > 0.95 {
                        DVec3::X
                    } else {
                        DVec3::Z
                    })
                    .normalize();
                let slope = [side, -side, up.cross(side), -up.cross(side)]
                    .into_iter()
                    .map(|direction| {
                        (generator.surface_radius(core(center + direction * size), radius) - r)
                            .abs()
                    })
                    .fold(0.0, f64::max);
                let max_spring_slope = if scenic { 1.6 } else { 2.5 };
                let v9 = formation::v9(generator.seed());
                let kind = SpringKind::for_world(
                    generator.biome_at(core(center)).class(),
                    air.surface_temperature_k,
                    super::ecology::biosphere(generator.seed()),
                );
                let cryo = matches!(kind, SpringKind::Nitrogen | SpringKind::Ammonia);
                // v9: every planet family has its own vents (cryo ones run
                // on tidal heat); v8 keeps its temperate hot springs only.
                let spring = if v9 {
                    hash % 3 == 0
                        && (cryo || geology::heat(generator.seed(), core(center)) > 0.32)
                        && slope < max_spring_slope
                } else {
                    hash % 3 == 0
                        && geology::heat(generator.seed(), core(center)) > 0.32
                        && (265.0..=335.0).contains(&air.surface_temperature_k)
                        && air.surface_pressure_pa > 35_000.0
                        && slope < max_spring_slope
                };
                // An arch needs a readable opening and two supported feet;
                // steep hillsides otherwise swallow the lintel into terrain.
                if !spring && (hash >> 12) % 4 == 1 && slope > 2.0 {
                    continue;
                }
                let raw_rock = geology::province(generator.seed(), core(center)).rock(70.0);
                let rock = if formation::is_flesh_world(generator.seed()) {
                    crate::voxel::block::OSSIFIED_BONE
                } else if scenic && raw_rock == 20 {
                    1
                } else {
                    raw_rock
                };
                // v9 prismatic pools are half again as wide as a v8 spring.
                let prismatic = spring && v9;
                result.push(Formation {
                    center,
                    radius: if prismatic { size * 1.5 } else { size },
                    spring,
                    prismatic,
                    kind,
                    dry: air.surface_pressure_pa < 600.0 && kind != SpringKind::Lava,
                    scenic,
                    rock,
                    hash,
                });
            }
        }
    }
    result
}

impl Formation {
    /// Override only inside the local shape. Brine has a thermal state byte;
    /// nearby geology never claims that a spring guarantees precious metal.
    /// The liquid that fills it, if it is a pool of one.
    pub fn liquid(&self) -> Option<u16> {
        (self.prismatic && !self.dry).then(|| self.kind.palette().fluid)
    }

    pub fn voxel(self, p: DVec3) -> Option<Voxel> {
        let up = self.center.normalize();
        let delta = p - self.center;
        let h = delta.dot(up);
        let tangent = delta - up * h;
        let rough = 1.0
            + (tangent.x * 1.3 + tangent.z * 0.8).sin() * 0.10
            + (tangent.y * 1.7 - tangent.x * 0.6).sin() * 0.06;
        let d = tangent.length() / (self.radius * rough);
        if self.prismatic {
            return self.prismatic_voxel(p, tangent, d, h);
        }
        let id = if self.spring {
            if d > 1.18 || !(-4.2..=3.0).contains(&h) {
                return None;
            }
            if self.scenic {
                let water_r = (self.center.length() - 0.15).floor() + 0.5;
                let hr = p.length() - water_r;
                if d < 0.77 {
                    let bottom = -2.45 + d * d * 1.15;
                    if hr > 0.05 {
                        0
                    } else if hr > bottom {
                        return Some(Voxel {
                            id: 275,
                            orientation: 0,
                            state_data: HOT_BRINE,
                        });
                    } else if hr > bottom - 1.35 {
                        // Warm travertine/carbonate bowl grading into golden sinter.
                        if d < 0.52 {
                            172
                        } else if d < 0.68 {
                            147
                        } else {
                            171
                        }
                    } else {
                        return None;
                    }
                } else {
                    // Low sinter terrace flush with the water sphere: avoids battlements.
                    let lip = (1.0 - ((d - 0.84) / 0.34).abs()).max(0.0) * 0.35;
                    if hr < -1.8 || hr > lip {
                        return None;
                    }
                    if d < 0.88 {
                        172
                    } else if d < 1.01 {
                        if ((tangent.x + tangent.z) * 0.9).sin() > 0.25 {
                            147
                        } else {
                            171
                        }
                    } else {
                        26
                    }
                }
            } else if d < 0.77 {
                let bottom = -2.5 + d * d * 2.0;
                if h > -0.4 {
                    0
                } else if h > bottom {
                    return Some(Voxel {
                        id: 275,
                        orientation: 0,
                        state_data: HOT_BRINE,
                    });
                } else if h > bottom - 1.3 {
                    12
                } else {
                    return None;
                }
            } else {
                let lip = (1.0 - ((d - 0.86) / 0.29).abs()).max(0.0) * 0.7;
                if h < -1.5 || h > lip {
                    return None;
                }
                if d < 0.94 {
                    26
                } else {
                    12
                }
            }
        } else {
            // A site chooses an actual voxel silhouette, not a decorative
            // mesh: low outcrop, arch, pillar or flat-topped mesa. Dimensions
            // remain bounded by the chunk-stamping neighbourhood.
            let skirt = if self.scenic { -3.2 } else { -1.0 };
            if d > 1.15 || h < skirt {
                return None;
            }
            let reference = if up.z.abs() > 0.95 {
                DVec3::X
            } else {
                DVec3::Z
            };
            let east = reference.cross(up).normalize();
            let north = up.cross(east);
            let angle = unit_float(mix64(self.hash ^ 0x4152_4348)) * std::f64::consts::TAU;
            let axis = east * angle.cos() + north * angle.sin();
            let cross = up.cross(axis);
            let x = tangent.dot(axis) / self.radius;
            let z = tangent.dot(cross) / self.radius;
            let solid = match (self.hash >> 12) % 4 {
                0 => {
                    let height = (1.0 - d * d).max(0.0) * (1.8 + (self.hash % 5) as f64 * 0.5);
                    d <= 1.0 && h <= height
                }
                1 => {
                    // Two broad feet and a stepped lintel. Clear the tunnel
                    // during procedural generation; saved edits are replayed
                    // after generation and therefore remain authoritative.
                    let roof = self.radius * (0.85 - x.abs() * 0.12);
                    let feet = x.abs() >= 0.48 && x.abs() <= 0.88;
                    let lintel = x.abs() <= 0.88 && h >= self.radius * 0.58;
                    if x.abs() < 0.48 && z.abs() < 0.30 && h > 0.25 && h < self.radius * 0.58 {
                        return Some(Voxel::AIR);
                    }
                    z.abs() < 0.27 && h <= roof && (feet || lintel)
                }
                2 => {
                    // Narrow, tall pillar with a resistant cap.
                    let neck = if h > self.radius * 1.25 { 0.40 } else { 0.26 };
                    d < neck && h <= self.radius * 1.65
                }
                _ => {
                    // Stepped mesa: a broad flat top over a narrower plinth.
                    let width = if h < self.radius * 0.28 { 0.83 } else { 0.68 };
                    x.abs() < width && z.abs() < width * 0.72 && h <= self.radius * 0.65
                }
            };
            if !solid {
                return None;
            }
            if self.scenic {
                if (h * 0.55 + x * 0.35).floor() as i64 % 5 == 0 {
                    26
                } else {
                    self.rock
                }
            } else if (h * 1.5).floor() as i64 % 3 == 0 {
                26
            } else {
                self.rock
            }
        };
        Some(Voxel {
            id,
            orientation: 0,
            state_data: 0,
        })
    }
}

impl Formation {
    /// Prismatic hot spring (v9). From the vent outwards: a deep pool of hot
    /// brine over white sinter (it reads turquoise), a shallow margin over
    /// green mats, then dry bands of yellow, orange and rust mats as the
    /// run-off cools, streaked by radial channels, and finally stepped
    /// silica sinter terraces that blend into the ground.
    fn prismatic_voxel(self, p: DVec3, tangent: DVec3, d: f64, h: f64) -> Option<Voxel> {
        let pal = self.kind.palette();
        if d > 1.42 || !(-5.0..=3.0).contains(&h) {
            return None;
        }
        let up = self.center.normalize();
        let reference = if up.z.abs() > 0.95 { DVec3::X } else { DVec3::Z };
        let east = reference.cross(up).normalize();
        let north = up.cross(east);
        let angle = tangent.dot(north).atan2(tangent.dot(east));
        // Run-off channels: the colour bands reach further along a few rays.
        let phase = unit_float(mix64(self.hash ^ 0x5052_4953)) * std::f64::consts::TAU;
        let channel = (angle * 7.0 + phase).sin().max(0.0).powi(3) * 0.07;
        let band = d - channel;
        let water_r = (self.center.length() - 0.15).floor() + 0.5;
        let hr = p.length() - water_r;
        // In vacuum the liquid would boil away: an open dry crater instead.
        let brine = if self.dry {
            Voxel::AIR
        } else {
            Voxel {
                id: pal.fluid,
                orientation: 0,
                state_data: pal.state,
            }
        };
        let block = |id: u16| Some(Voxel { id, orientation: 0, state_data: 0 });
        if d < 0.46 {
            // Deep vent pool on a white sinter bowl.
            let bottom = -3.6 + (d / 0.46).powi(2) * 2.4;
            return if hr > 0.05 {
                Some(Voxel::AIR)
            } else if hr > bottom {
                Some(brine)
            } else if hr > bottom - 1.4 {
                block(pal.bowl)
            } else {
                None
            };
        }
        if d < 0.56 {
            // Shallow warm margin: one block of brine over green mat.
            return if hr > 0.05 {
                Some(Voxel::AIR)
            } else if hr > -1.0 {
                Some(brine)
            } else if hr > -2.4 {
                block(pal.margin)
            } else {
                None
            };
        }
        if band < 1.0 {
            // Dry mats flush with the pool rim; air cleared just above.
            if hr > 0.05 && hr < 2.0 {
                return Some(Voxel::AIR);
            }
            if hr > 0.05 || hr < -1.6 {
                return None;
            }
            let id = if band < 0.66 {
                pal.bands[0]
            } else if band < 0.77 {
                pal.bands[1]
            } else if band < 0.89 {
                pal.bands[2]
            } else {
                pal.bands[3]
            };
            return block(id);
        }
        // Sinter terraces, one block lower every few metres outward.
        let step = ((d - 1.0) / 0.14).floor();
        let top = -step;
        if hr > top + 0.05 && hr < top + 2.0 && d < 1.30 {
            return Some(Voxel::AIR);
        }
        if hr > top + 0.05 || hr < top - 1.6 {
            return None;
        }
        // Each terrace rim keeps a lip of rust mat where water spills over.
        let rim = ((d - 1.0) / 0.14).fract() > 0.82;
        block(if rim && d < 1.30 { pal.rim } else { pal.terrace })
    }
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if !formation::modern(generator.seed()) {
        return;
    }
    let grid = Grid::new(radius);
    let center = grid.chunk_center(pos);
    let surface = generator.surface_radius(core(center), radius);
    if (center.length() - surface).abs() > 40.0 {
        return;
    }
    for feature in discover(generator, radius, center) {
        // Include the complete pillar/arch plus the chunk half diagonal.
        if feature.center.distance(center) > 28.0 + feature.radius * 1.8 {
            continue;
        }
        for y in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                // Cheap radial rejection before checking the 32 vertical cells.
                let probe = grid
                    .chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, 0.0)
                    .normalize()
                    * feature.center.length();
                let reach = if feature.prismatic { 1.5 } else { 1.4 };
                if probe.distance(feature.center) > feature.radius * reach {
                    continue;
                }
                for z in 0..CHUNK_SIZE {
                    let p = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                    if let Some(voxel) = feature.voxel(p) {
                        chunk.set(x, y, z, voxel);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "diagnostic search for a real arch capture site"]
    fn probe_arch_capture_site() {
        let nav = crate::navigation::MothershipNavigationController::new(4242);
        let planet = nav.planets()[0].clone();
        let generator = PlanetGenerator::new(planet.seed);
        let site = DVec3::new(-5939216.832629182, -835254.9713854063, 813439.2828765515);
        let up = site.normalize();
        let east = up.cross(DVec3::Z).normalize();
        let north = up.cross(east);
        for ring in 0..30 {
            let distance = f64::from(ring) * 100.0;
            for index in 0..24 {
                let angle = f64::from(index) * std::f64::consts::TAU / 24.0;
                let p = site + east * distance * angle.cos() + north * distance * angle.sin();
                for f in discover(&generator, planet.radius_m, p) {
                    if !f.spring && (f.hash >> 12) % 4 == 1 {
                        eprintln!(
                            "ARCH center={:.6},{:.6},{:.6} radius={:.2}",
                            f.center.x, f.center.y, f.center.z, f.radius
                        );
                        return;
                    }
                }
            }
        }
        panic!("no arch found within search radius");
    }
    #[test]
    fn arches_pillars_and_mesas_have_distinct_solid_voxel_silhouettes() {
        let make = |kind: u64| Formation {
            center: DVec3::X * 6_000_000.0,
            radius: 8.0,
            spring: false,
            prismatic: false,
            kind: SpringKind::Mats,
            dry: false,
            scenic: false,
            rock: 24,
            hash: kind << 12,
        };
        let arch = make(1);
        assert_eq!(
            arch.voxel(arch.center + DVec3::X * 2.0),
            Some(Voxel::AIR),
            "arch opening must be open"
        );
        assert!(
            arch.voxel(arch.center + DVec3::X * 5.5).is_some(),
            "arch lintel absent"
        );
        let pillar = make(2);
        assert!(pillar.voxel(pillar.center + DVec3::X * 12.0).is_some());
        assert!(pillar.voxel(pillar.center + DVec3::X * 15.0).is_none());
        let mesa = make(3);
        assert!(mesa.voxel(mesa.center + DVec3::X * 4.0).is_some());
        assert!(mesa.voxel(mesa.center + DVec3::X * 6.0).is_none());
        for f in [arch, pillar, mesa] {
            assert!(f.voxel(f.center + DVec3::Y * 20.0).is_none());
        }
    }
    #[test]
    fn thermal_pool_has_a_floor_fluid_and_open_air() {
        let f = Formation {
            center: DVec3::X * 6_000_000.0,
            radius: 8.0,
            spring: true,
            prismatic: false,
            kind: SpringKind::Mats,
            dry: false,
            scenic: false,
            rock: 24,
            hash: 12,
        };
        assert_eq!(f.voxel(f.center - DVec3::X).unwrap().state_data, HOT_BRINE);
        assert_eq!(f.voxel(f.center - DVec3::X * 3.0).unwrap().id, 12);
        assert_eq!(f.voxel(f.center + DVec3::X).unwrap(), Voxel::AIR);
        assert!(f.voxel(f.center + DVec3::Y * 30.0).is_none());
    }
    #[test]
    fn formations_are_found_on_the_same_site_from_either_neighbor() {
        let star = super::super::formation::StarPhysics::new(
            12,
            super::super::star_system::StarKind::YellowDwarf,
        );
        let planet = &super::super::formation::planets(12, star, true)[0];
        let g = PlanetGenerator::new(planet.seed);
        let mut seen = 0;
        for i in 0..200 {
            let y = 1.0 - 2.0 * (i as f64 + 0.5) / 200.0;
            let r = (1.0 - y * y).sqrt();
            let a = i as f64 * 2.399963;
            let d = DVec3::new(r * a.cos(), y, r * a.sin());
            let p = d * g.surface_radius(core(d), planet.radius_m);
            for f in discover(&g, planet.radius_m, p) {
                let neighbors = discover(&g, planet.radius_m, f.center + DVec3::Y * 16.0);
                assert!(neighbors.iter().any(|other| other.hash == f.hash));
                seen += 1;
            }
        }
        assert!(seen > 0);
    }

    #[test]
    fn prismatic_spring_bands_mats_from_vent_to_sinter_and_only_in_v9() {
        use crate::rendering::spring_blocks::{MAT_GREEN, MAT_RUST, MAT_YELLOW, SINTER};
        let center = DVec3::new(0.0, 0.0, 6_000_000.4);
        let f = Formation {
            center,
            radius: 15.0,
            spring: true,
            prismatic: true,
            kind: SpringKind::Mats,
            dry: false,
            scenic: true,
            rock: 1,
            hash: 0,
        };
        let water_r = (center.length() - 0.15).floor() + 0.5;
        let up = center.normalize();
        // Sample one block below the pool rim along a ray that avoids the
        // run-off channels (phase from hash 0).
        let at = |d: f64, depth: f64| {
            let side = DVec3::X;
            (up * (water_r + depth) + side * (d * 15.0)).normalize() * (water_r + depth)
        };
        let id = |d: f64, depth: f64| f.voxel(at(d, depth)).map(|v| v.id);
        assert_eq!(id(0.1, -0.5), Some(275), "vent pool holds hot brine");
        assert_eq!(id(0.1, -3.6), Some(SINTER), "white sinter bowl");
        assert_eq!(id(0.5, -1.5), Some(MAT_GREEN), "green mat under the shallow margin");
        // The rim is irregular (±16% of the radius), so sample a span.
        let rings: Vec<u16> = (0..20).map(|i| 0.58 + f64::from(i) * 0.025).filter_map(|d| id(d, -0.5)).collect();
        assert!(rings.contains(&MAT_GREEN) || rings.contains(&MAT_YELLOW), "{rings:?}");
        assert!(rings.iter().any(|r| *r == MAT_RUST || *r == 819), "{rings:?}");
        assert!(matches!(id(1.2, -1.2), Some(SINTER) | Some(MAT_RUST)), "terraces");
        // v8 worlds never get prismatic pools.
        let v8_gen = PlanetGenerator::new(0xA378_0300_1270_0042);
        let found = discover(&v8_gen, 6_000_000.0, DVec3::new(0.0, 6_000_000.0, 0.0));
        assert!(found.iter().all(|f| !f.prismatic));
    }

    #[test]
    fn every_planet_family_gets_its_own_vent_chemistry() {
        use super::super::biome::BiomeClass as C;
        let k = SpringKind::for_world;
        assert_eq!(k(C::VolcanicWorld, 900.0, false), SpringKind::Lava);
        assert_eq!(k(C::VolcanicWorld, 300.0, false), SpringKind::Sulfur);
        assert_eq!(k(C::HydrocarbonWorld, 94.0, false), SpringKind::Methane);
        assert_eq!(k(C::CryoVolatileWorld, 40.0, false), SpringKind::Nitrogen);
        assert_eq!(k(C::CryoVolatileWorld, 200.0, false), SpringKind::Ammonia);
        assert_eq!(k(C::DenseAtmosphereWorld, 700.0, false), SpringKind::Acid);
        assert_eq!(k(C::HyperAridWorld, 320.0, false), SpringKind::Salt);
        assert_eq!(k(C::MetallicWorld, 400.0, false), SpringKind::Ochre);
        assert_eq!(k(C::RadiationWorld, 300.0, false), SpringKind::Uranium);
        assert_eq!(k(C::HyperAridWorld, 300.0, true), SpringKind::Mats);
        // A leftover biosphere biome on a frozen, lifeless world is not alive.
        assert_eq!(k(C::ExoticBiosphere, 60.0, false), SpringKind::Nitrogen);
        assert_eq!(k(C::ExoticBiosphere, 300.0, false), SpringKind::Salt);
        // Each family's palette is distinct and every block exists.
        let kinds = [
            SpringKind::Mats, SpringKind::Lava, SpringKind::Sulfur, SpringKind::Acid, SpringKind::Methane,
            SpringKind::Nitrogen, SpringKind::Ammonia, SpringKind::Salt, SpringKind::Ochre, SpringKind::Uranium,
        ];
        for kind in kinds {
            let p = kind.palette();
            for id in [p.bowl, p.margin, p.terrace, p.rim].into_iter().chain(p.bands) {
                assert!(crate::items::definition(id).is_some(), "{kind:?} uses unknown block {id}");
            }
            assert!(crate::universe::liquid::get(p.fluid).is_some());
        }
    }

    #[test]
    fn airless_vents_are_dry_craters_but_lava_stays_molten() {
        let center = DVec3::new(0.0, 0.0, 6_000_000.4);
        let mut f = Formation {
            center,
            radius: 15.0,
            spring: true,
            prismatic: true,
            kind: SpringKind::Nitrogen,
            dry: true,
            scenic: true,
            rock: 1,
            hash: 0,
        };
        let water_r = (center.length() - 0.15).floor() + 0.5;
        let vent = center.normalize() * (water_r - 0.5);
        assert_eq!(f.voxel(vent).map(|v| v.id), Some(0), "dry crater");
        f.dry = false;
        assert_eq!(f.voxel(vent).map(|v| v.id), Some(272), "liquid nitrogen pool");
        f.kind = SpringKind::Lava;
        assert_eq!(f.voxel(vent).map(|v| v.id), Some(273));
    }
}

