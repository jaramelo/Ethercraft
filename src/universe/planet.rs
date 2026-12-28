use super::biome::{Biome, BiomeGenerator};
use super::star_system::parameter;
use crate::core::{
    math::Vec3d,
    seed::{mix64, spatial_seed, unit_float},
};
use crate::simulation::climate::Atmosphere;
use crate::voxel::block::Voxel;

#[derive(Clone, Debug, PartialEq)]
pub struct Planet {
    pub seed: u64,
    pub radius_m: f64,
    pub surface_gravity_m_s2: f64,
    pub semi_major_axis_m: f64,
    pub eccentricity: f64,
    /// v8 moons: index of the parent planet in the same `StarSystem.planets`.
    /// Moons are always appended after every planet, so planet indices
    /// (saved in `MothershipSave.active_planet`) never shift.
    /// `semi_major_axis_m` of a moon is its parent's heliocentric orbit.
    pub moon_of: Option<usize>,
}

impl Planet {
    pub fn landable(&self) -> bool {
        !matches!(self.class().id, 41 | 42)
    }
    pub const fn is_moon(&self) -> bool {
        self.moon_of.is_some()
    }
    pub fn generate(system_seed: u64, index: usize) -> Self {
        let seed = mix64(system_seed ^ mix64(index as u64 ^ 0x504c_414e_4554));
        Self {
            seed,
            radius_m: 2_000_000.0 + parameter(seed, 1) * 6_000_000.0,
            surface_gravity_m_s2: 2.0 + parameter(seed, 2) * 18.0,
            semi_major_axis_m: (index as f64 + 1.0) * 75_000_000_000.0,
            eccentricity: parameter(seed, 3) * 0.2,
            moon_of: None,
        }
    }

    /// Deterministic per-planet atmosphere. ~6% of worlds are near-airless
    /// (thin CO₂ exosphere), the rest range 40–140 kPa with a 6–10 km scale
    /// height. Feeds SSTO drag and headless diagnostics alike.
    pub fn atmosphere(&self) -> Atmosphere {
        Self::atmosphere_from_seed(self.seed)
    }

    /// The air of the planet as it is at `at`: only worlds locked by the tide
    /// have a mean temperature that depends on the place.
    pub fn air_at(seed: u64, at: glam::DVec3) -> Atmosphere {
        let mut air = Self::atmosphere_from_seed(seed);
        if super::twilight::locked(seed) {
            air.surface_temperature_k = super::twilight::air_k(seed, at);
        }
        air
    }

    /// How much colder than the mean it is at sine of latitude `y`. A world
    /// locked by the tide has no cold poles, only a cold side.
    pub fn polar_chill(seed: u64, y: f64) -> f64 {
        if super::twilight::locked(seed) { 0.0 } else { y.abs().powf(1.6) * 18.0 }
    }

    pub fn atmosphere_from_seed(seed: u64) -> Atmosphere {
        let class = super::planet_class::class_of(seed);
        let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
        let celsius = super::formation::temperature(seed).map_or_else(
            || lerp(class.min_c, class.max_c, parameter(seed, 5)),
            |k| k - 273.15,
        );
        let atm = lerp(class.min_atm, class.max_atm, parameter(seed, 4));
        let breathable = (-20.0..=60.0).contains(&celsius)
            && (0.5..=3.0).contains(&atm)
            && (!super::formation::modern(seed) || matches!(class.id, 1 | 2 | 3 | 22));
        if atm <= 0.0 {
            // Vacuum classes: a nominal 1 Pa keeps ratios finite.
            return Atmosphere {
                surface_pressure_pa: 1.0,
                surface_temperature_k: celsius + 273.15,
                scale_height_m: 20_000.0,
                lapse_rate_k_per_m: 0.002,
                oxygen_fraction: 0.0,
            };
        }
        Atmosphere {
            surface_pressure_pa: atm * 101_325.0,
            surface_temperature_k: celsius + 273.15,
            scale_height_m: 6_000.0 + parameter(seed, 6) * 4_000.0,
            lapse_rate_k_per_m: 0.0045,
            oxygen_fraction: if breathable {
                0.12 + parameter(seed, 7) * 0.13
            } else {
                parameter(seed, 7) * 0.01
            },
        }
    }

    pub fn class(&self) -> &'static super::planet_class::PlanetClass {
        super::planet_class::class_of(self.seed)
    }

    /// Density ratio used by aerodynamic drag: pressure ratio times the
    /// exponential lapse. 1.0 at sea level on an "Earth-like" 100 kPa world.
    pub fn air_density_ratio(&self, altitude_m: f64) -> f64 {
        let atmosphere = self.atmosphere();
        let scale = if atmosphere.scale_height_m > 0.0 {
            (-altitude_m.max(0.0) / atmosphere.scale_height_m).exp()
        } else {
            0.0
        };
        // Gameplay cap: at 95 atm the SSTO's thrust could never leave the ground.
        scale * (atmosphere.surface_pressure_pa / 100_000.0).min(3.0)
    }
}

pub struct PlanetGenerator {
    seed: u64,
}

/// Shared radial-column context. Expensive terrain/climate/province fields are
/// evaluated once per column, not 32 times by the streaming worker.
/// Block of the thin snow skin ("Tundra Congelada", textured as snow).
pub const SNOW_LAYER: u16 = 10;

/// Surfaces that are lying snow rather than ground.
pub const fn is_snow_surface(id: u16) -> bool {
    matches!(id, SNOW_LAYER | 74)
}

pub struct Column {
    surface: f64,
    surface_id: u16,
    substrate: u16,
    province: super::geology::Province,
    sea: Option<(u16, f64)>,
    bank: bool,
    biome: Biome,
    region: super::ecology::Region,
    /// Ground under a thin snow layer (v10 snow): the column reads as snow
    /// (`surface_block`, far ring, ecology) but voxels hold this ground with
    /// a quarter-block of snow on top.
    under_snow: Option<u16>,
    /// Frozen sea of a locked world: `surface` is the top of the ice.
    ice: Option<Shelf>,
}

/// What an ice sheet covers.
#[derive(Clone, Copy)]
struct Shelf {
    bed: f64,
    bed_id: u16,
    thickness: f64,
}

impl Column {
    /// Standing on the ice of a frozen sea or river.
    pub fn on_ice(&self) -> bool {
        self.ice.is_some()
    }
    /// Radius of the bed under that ice.
    #[cfg(test)]
    pub fn under_ice(&self) -> Option<f64> {
        self.ice.map(|s| s.bed)
    }
    pub fn snowy(&self) -> bool {
        self.under_snow.is_some()
    }
    pub fn surface_block(&self) -> u16 {
        self.surface_id
    }
    pub fn ground(&self) -> f64 {
        self.surface
    }
    pub fn water_level(&self) -> Option<f64> {
        self.sea.map(|(_, level)| level)
    }
    /// Liquid id and level covering this column, if any.
    pub fn liquid(&self) -> Option<(u16, f64)> {
        self.sea
    }
    pub fn bank(&self) -> bool {
        self.bank
    }
    pub fn biome(&self) -> Biome {
        self.biome
    }
    pub fn region(&self) -> super::ecology::Region {
        self.region
    }
}

impl PlanetGenerator {
    pub fn column(&self, direction: Vec3d, radius: f64) -> Column {
        let length = direction.length();
        let p = Vec3d::new(
            direction.x / length * radius,
            direction.y / length * radius,
            direction.z / length * radius,
        );
        let biome = self.biome_at(p);
        let ground = self.macro_surface_radius(direction, radius);
        let water = super::hydrology::column(self, radius, direction, ground);
        let ocean = self.sea().map(|(id, level)| (id, radius + level));
        let at_ground = Vec3d::new(
            direction.x / length * ground,
            direction.y / length * ground,
            direction.z / length * ground,
        );
        let region = super::ecology::region(self.seed, biome, at_ground);
        // Sub-biome micro-relief: dunes, ice flats and cracked ground. It is
        // skipped on banks and under water so rivers keep their carved bed.
        let mut surface = water.bed;
        if !water.bank
            && super::formation::geology(self.seed)
            && water.level.map_or(true, |level| surface > level)
        {
            surface += super::ecology::micro_relief(self.seed, at_ground, region);
        }
        // Open-ocean floor: depth bands carve shore ripples, reef platforms,
        // shelf plains, slope gullies, seamounts and trenches.
        let seabed = ocean
            .filter(|(_, sea)| {
                !water.bank && *sea > surface && super::formation::geology(self.seed)
            })
            .map(|(_, sea)| sea - surface);
        if let Some(depth) = seabed {
            surface += super::marine::relief(self.seed, at_ground, depth);
        }
        let flesh_world = super::formation::is_flesh_world(self.seed);
        let substrate = if flesh_world {
            crate::voxel::block::FLESH_TISSUE
        } else if matches!(super::planet_class::class_of(self.seed).id, 5..=8 | 21) {
            23
        } else if super::formation::scenic(self.seed)
            && biome.class() == super::biome::BiomeClass::ExoticBiosphere
        {
            26
        } else {
            biome.class().substrate_id()
        };
        let province = super::geology::province(self.seed, p);
        let geology_surface = province.surface();
        let scenic = super::formation::scenic(self.seed);
        let cliff_rock = (!water.bank && seabed.is_none() && scenic)
            .then(|| {
                let u = glam::DVec3::new(direction.x, direction.y, direction.z).normalize();
                let e = u
                    .cross(if u.z.abs() > 0.95 {
                        glam::DVec3::X
                    } else {
                        glam::DVec3::Z
                    })
                    .normalize();
                let n = u.cross(e);
                let center_p = u * ground;
                let slope = [e, -e, n, -n]
                    .into_iter()
                    .map(|side| {
                        let q = center_p + side * 8.0;
                        (self.macro_surface_radius(Vec3d::new(q.x, q.y, q.z), radius) - ground)
                            .abs()
                            / 8.0
                    })
                    .fold(0.0, f64::max)
                    * super::ecology::living_slope_factor(self.seed);
                // v10: gentler slopes already break into scree patches, so
                // 1 m steps do not read as green/brown contour stripes.
                let v10 = super::formation::v10(self.seed);
                let threshold = if v10 { 0.34 } else { 0.62 };
                if slope <= threshold {
                    return None;
                }
                // v10: wider scree patches (8-25 m) instead of 1x1 checker noise.
                let scree_freq = if v10 { 1.0 / 24.0 } else { 1.0 / 7.5 };
                let scree = (value_noise(self.seed, 0x434c_4946, at_ground, scree_freq) + 1.0) * 0.5;
                let rock_share = ((slope - threshold) / if v10 { 0.30 } else { 0.22 }).clamp(0.0, 1.0);
                (scree < rock_share).then(|| {
                    if flesh_world {
                        return crate::voxel::block::OSSIFIED_BONE;
                    }
                    let band_depth = if super::formation::v9(self.seed) {
                        // v9: wide, noise-warped strata (~12 m) so slopes read as
                        // geology, not a stack of 3 m horizontal stripes.
                        let warp = value_noise(self.seed, 0x5354_5241, at_ground, 1.0 / 40.0) * 9.0;
                        ((ground - radius).abs() * 0.25 + warp).rem_euclid(36.0)
                    } else {
                        ((ground - radius).abs() * 0.8) % 36.0
                    };
                    province.rock(band_depth)
                })
            })
            .flatten();
        let surface_id = if let Some(rock) = cliff_rock {
            rock
        } else if flesh_world {
            let bone_ridge = value_noise(self.seed, 0x4f53_5349, at_ground, 1.0 / 28.0);
            if bone_ridge > 0.52 {
                crate::voxel::block::OSSIFIED_BONE
            } else {
                crate::voxel::block::FLESH_TISSUE
            }
        } else if scenic {
            super::ecology::scenic_surface(
                self.seed,
                radius,
                at_ground,
                biome,
                region,
                water.bank,
                geology_surface,
            )
        } else if water.bank {
            5
        } else if let Some(block) = geology_surface {
            block
        } else if super::ecology::turf(self.seed, at_ground) {
            super::ecology::TURF_BIOME
        } else {
            biome.surface_id()
        };
        let v10_surface = super::surface_v10::surface_block(
                self.seed,
                &super::surface_v10::Ground {
                    dir: glam::DVec3::new(direction.x, direction.y, direction.z).normalize(),
                    surface_m: surface,
                    radius_m: radius,
                    under_water: seabed.is_some() || water.level.is_some_and(|l| l > surface),
                    bank: water.bank,
                    cliff: cliff_rock.is_some(),
                    wet_world: ocean.is_some(),
                },
            );
        let ground_id = if flesh_world || water.bank || cliff_rock.is_some() {
                surface_id
            } else if let Some(depth) = seabed {
                let rock = province.rock(3.0);
                super::marine::floor_block(self.seed, at_ground, depth, rock)
            } else {
                super::ecology::surface_patch(self.seed, at_ground, biome, region)
                    .unwrap_or(surface_id)
            };
        let final_surface = v10_surface.unwrap_or(ground_id);
        let submerged = seabed.is_some() || water.level.is_some_and(|l| l > surface);
        let under_snow = if submerged || flesh_world {
            None
        } else if v10_surface == Some(super::surface_v10::SNOW) {
            Some(ground_id)
        } else if is_snow_surface(final_surface) {
            // Snowfields: the frozen ground below with a thin snow skin.
            Some(if is_snow_surface(substrate) { super::surface_v10::SNOW } else { substrate })
        } else {
            None
        };
        let sea = water
            .level
            .map(|level| {
                ocean.map_or((270, level), |(id, sea)| {
                    if sea > level {
                        (id, sea)
                    } else {
                        (270, level)
                    }
                })
            })
            .or(ocean);
        let up = glam::DVec3::new(p.x, p.y, p.z);
        if let Some((level, thickness)) = self.frozen_over(up, surface, sea.map(|s| s.1)) {
            let snowy = super::twilight::drift(self.seed, up);
            return Column {
                bank: false,
                surface: level,
                surface_id: if snowy { SNOW_LAYER } else { super::twilight::SEA_ICE },
                under_snow: snowy.then_some(super::twilight::SEA_ICE),
                substrate,
                province,
                sea: None,
                biome,
                region,
                ice: Some(Shelf { bed: surface, bed_id: ground_id, thickness }),
            };
        }
        Column {
            bank: water.bank,
            surface,
            // Patches of bare soil and rock break the uniform ground.
            surface_id: final_surface,
            under_snow,
            substrate,
            province,
            sea,
            biome,
            region,
            ice: None,
        }
    }

    /// Level and thickness of the ice over water deeper than `bed`, if any.
    fn frozen_over(&self, up: glam::DVec3, bed: f64, level: Option<f64>) -> Option<(f64, f64)> {
        let level = level.filter(|l| *l > bed)?;
        Some((level, super::twilight::ice_sheet(self.seed, up)?))
    }

    pub fn voxel_in_column(&self, p: Vec3d, radius: f64, column: &Column) -> Voxel {
        if matches!(super::planet_class::class_of(self.seed).id, 41 | 42) {
            return Voxel::AIR;
        }
        let mut depth = (column.surface - p.length()).round();
        let mut skin = column.under_snow.unwrap_or(column.surface_id);
        if let Some(ice) = column.ice.filter(|_| depth > 0.0) {
            let below = (ice.bed - p.length()).round();
            if below <= 0.0 {
                let id = if depth <= ice.thickness.round() { super::twilight::SEA_ICE } else { 270 };
                return Voxel { id, orientation: 0, state_data: 0 };
            }
            (depth, skin) = (below, ice.bed_id);
        }
        if depth == 0.0 && column.under_snow.is_some() && column.sea.is_none_or(|(_, level)| p.length() >= level) {
            // Thin snow: a quarter-block skin over the ground, not a snow cube.
            return Voxel { id: SNOW_LAYER, orientation: 0, state_data: 0 }.with_quarters(1);
        }
        let id = if depth <= 0.0 {
            column
                .sea
                .filter(|(_, level)| p.length() < *level)
                .map_or(0, |(id, _)| id)
        } else if super::megaslots::tunnel(self, radius, glam::DVec3::new(p.x, p.y, p.z), depth) {
            column.sea.filter(|(_, level)| p.length() < *level).map_or(0, |(id, _)| id)
        } else if depth > 20.0 && self.cave_positive(p, radius, depth) {
            // Carve a real cave void: air, subterranean water, or magma by cave biome.
            let surface_biome = self.biome_at(p);
            let submerged_sea = column.liquid();
            // v10: humid regions flood cave voids into navigable aquifers.
            let class = super::planet_class::class_of(self.seed).id;
            let wet = super::planet_class::sea_of(class).is_some()
                || super::ecology::biosphere(self.seed);
            if crate::universe::hydrology_v10::aquifer(
                self.seed,
                glam::DVec3::new(p.x, p.y, p.z),
                depth,
                wet,
            ) {
                let water = super::planet_class::sea_of(class).map_or(270, |(id, _)| id);
                return Voxel { id: water, orientation: 0, state_data: 0 };
            }
            crate::universe::caves::void_voxel(
                self.seed,
                p,
                radius,
                depth,
                submerged_sea,
                surface_biome,
            )
            .unwrap_or(0)
        } else if depth
            < if super::formation::scenic(self.seed) {
                1.12
            } else {
                2.0
            }
        {
            skin
        } else if depth
            < if super::formation::geology(self.seed) {
                3.5
            } else {
                7.0
            }
        {
            column.substrate
        } else {
            super::geology::ore(self.seed, p, depth, column.province)
                .unwrap_or_else(|| column.province.rock(depth))
        };
        Voxel {
            id,
            orientation: 0,
            state_data: 0,
        }
    }
    pub const fn new(seed: u64) -> Self {
        Self { seed }
    }

    /// World-seed of the generator, for HUD/menus.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Liquid id and level, for classes that have seas.
    pub fn sea(&self) -> Option<(u16, f64)> {
        let sea = super::planet_class::sea_of(super::planet_class::class_of(self.seed).id)?;
        if super::formation::modern(self.seed) {
            let air = Planet::atmosphere_from_seed(self.seed);
            let t = air.surface_temperature_k;
            let p = air.surface_pressure_pa;
            // Approximate phase windows, not full mixture phase diagrams.
            // Incompatible liquids become frozen/dry terrain, never oceans
            // of water in vacuum or liquid nitrogen at room temperature.
            let stable = match sea.0 {
                270 => p > 611.0 && t >= 273.0 && t < 373.0 + (p / 101_325.0).ln() * 28.0,
                271 => p > 10_000.0 && (90.0..180.0).contains(&t),
                272 => p > 12_500.0 && (63.0..126.0).contains(&t),
                273 => t >= 1200.0,
                274 | 275 => p > 5000.0 && (240.0..430.0).contains(&t),
                276 => (388.0..720.0).contains(&t),
                277 => p > 10_000.0 && (176.0..240.0).contains(&t),
                _ => false,
            };
            if !stable {
                return None;
            }
        }
        Some(sea)
    }

    /// Top of whatever is exposed: ground, or the sea covering it.
    pub fn exterior_radius(&self, direction: Vec3d, radius_m: f64) -> f64 {
        if super::formation::hydrology(self.seed) {
            let column = self.column(direction, radius_m);
            return column
                .sea
                .map_or(column.surface, |(_, level)| column.surface.max(level));
        }
        let ground = self.surface_radius(direction, radius_m);
        self.sea()
            .map_or(ground, |(_, level)| ground.max(radius_m + level))
    }

    /// The liquid covering this column, if the ground is below sea level.
    pub fn liquid_over(&self, direction: Vec3d, radius_m: f64) -> Option<u16> {
        if super::formation::hydrology(self.seed) {
            let column = self.column(direction, radius_m);
            return column
                .sea
                .filter(|(_, level)| column.surface < *level)
                .map(|(id, _)| id);
        }
        let (id, level) = self.sea()?;
        (self.surface_radius(direction, radius_m) < radius_m + level).then_some(id)
    }

    pub fn biome_at(&self, position_m: Vec3d) -> Biome {
        BiomeGenerator::new(self.seed).sample(position_m)
    }

    pub fn sample_voxel(&self, position_m: Vec3d, radius_m: f64) -> Voxel {
        if super::formation::modern(self.seed) {
            return self.voxel_in_column(position_m, radius_m, &self.column(position_m, radius_m));
        }
        let density = self.sample_density(position_m, radius_m);
        if density >= 0.0 {
            // Seas fill the open exterior only, never sealed caves.
            if let Some((id, level)) = self.sea() {
                if position_m.length() < radius_m + level
                    && self.sample_surface_density(position_m, radius_m) >= 0.0
                {
                    return Voxel {
                        id,
                        orientation: 0,
                        state_data: 0,
                    };
                }
            }
            return Voxel::AIR;
        }
        let surface_depth = -density;
        if surface_depth < 2.0 {
            return Voxel {
                id: self.biome_at(position_m).surface_id(),
                orientation: 0,
                state_data: 0,
            };
        }
        // Class substrate between the biome shell and the deep rock: every
        // world type now exposes its own thermochemistry below the crust.
        if surface_depth < 7.0 {
            return Voxel {
                id: self.biome_at(position_m).class().substrate_id(),
                orientation: 0,
                state_data: 0,
            };
        }
        if surface_depth > 11.0
            && value_noise(self.seed, 0x4f52_4502, position_m, 1.0 / 16.0) > 0.66
        {
            let cell =
                [position_m.x, position_m.y, position_m.z].map(|v| (v / 24.0).floor() as i64);
            let roll = spatial_seed(self.seed, 0x4f52_4503, cell[0], cell[1], cell[2]) % 100;
            return Voxel {
                id: ore_for(roll, surface_depth),
                orientation: 0,
                state_data: 0,
            };
        }
        if surface_depth > 4.0 + 7.0
            && value_noise(self.seed, 0x4f52_4501, position_m, 1.0 / 28.0) > 0.68
        {
            return Voxel::IRON_ORE;
        }
        Voxel::BASALT
    }

    /// Signed distance approximation in meters. Negative is solid; caves are positive.
    pub fn sample_density(&self, position_m: Vec3d, radius_m: f64) -> f64 {
        let density = self.sample_surface_density(position_m, radius_m);
        // Preserve a crust below the ACTUAL exterior, not only below the
        // planet's reference radius. Otherwise low terrain opens into caves
        // everywhere and walking across the spawn drops the player through.
        if density < -10.0 {
            let depth = -density;
            if self.cave_positive(position_m, radius_m, depth) {
                1.0
            } else {
                density
            }
        } else {
            density
        }
    }

    /// True where the determinstic cave field carves the terrain (only below a
    /// 10 m skid, so surface shells stay intact). Shared by chunk generation
    /// and the macro-voxel far ring so both views agree on cave mouths.
    /// Deep cave voids carved below the crust on *every* planet class, not just
    /// terralike scenic worlds. Uses the same multi-architecture SDF as
    /// `caves::is_carved` so worm tunnels, cathedral halls, tectonic ravines
    /// and lava tubes appear on ice, desert, volcanic and exotic planets too.
    pub fn cave_positive(&self, position_m: Vec3d, radius_m: f64, depth: f64) -> bool {
        // Never break through the +X spawn column on frame 0.
        if depth < 22.0
            && position_m.x > 0.0
            && (position_m.y * position_m.y + position_m.z * position_m.z) < 36.0 * 36.0
        {
            return false;
        }
        crate::universe::caves::is_carved(self.seed, position_m, radius_m, depth)
    }

    /// Continuous exterior terrain field without caves, for walking/landing.
    ///
    /// The relief is region-mixed: a low-frequency "style field" selects —
    /// per area — among *ridged mountain belts*, *mesa plateaus*, *dune
    /// fields* and *rolling plains*. Both chunk generation and the far-ring
    /// columns sample this same field, so the streamed neighborhood, the
    /// macro ring and the analytic globe all share the same varied horizont.
    pub fn sample_surface_density(&self, position_m: Vec3d, radius_m: f64) -> f64 {
        if super::formation::hydrology(self.seed) {
            return position_m.length() - self.surface_radius(position_m, radius_m);
        }
        self.macro_surface_density(position_m, radius_m)
    }

    fn macro_surface_density(&self, position_m: Vec3d, radius_m: f64) -> f64 {
        let height = position_m.length() - radius_m;
        // Keep relief constant along a radial column: one exterior crossing.
        let scale = radius_m / position_m.length().max(1.0);
        let position_m = Vec3d::new(
            position_m.x * scale,
            position_m.y * scale,
            position_m.z * scale,
        );
        let base = value_noise(self.seed, 1, position_m, 1.0 / 1500.0) * 180.0;
        let detail = value_noise(self.seed, 2, position_m, 1.0 / 80.0) * 12.0;

        // Region style selector (0..1, ~1 km-cell, smoothstep-interpolated).
        let style = (value_noise(self.seed, 0x5453_544c, position_m, 1.0 / 900.0) + 1.0) * 0.5;

        let mountains = {
            // Ridged mountain belts: 2-octave absolute-noise peaks.
            // Sized so peaks stay climbable: slopes rarely pass about 60°.
            let ridge_a = (1.0 - value_noise(self.seed, 4, position_m, 1.0 / 620.0).abs()).powi(3);
            let ridge_b = 1.0 - value_noise(self.seed, 5, position_m, 1.0 / 150.0).abs();
            base * 0.5 + ridge_a * 200.0 + ridge_b * 28.0 + detail * 0.5
        };
        let mesa = {
            // Continuous 3-D fBm on the reference sphere, never an XZ map.
            // No height quantization: the voxel lattice supplies the steps.
            let mut sum = 0.0;
            let mut weight = 0.0;
            let mut amplitude = 1.0;
            let mut frequency = 1.0 / 380.0;
            for octave in 0..5 {
                sum +=
                    value_noise(self.seed, 0x4642_4d00 + octave, position_m, frequency) * amplitude;
                weight += amplitude;
                amplitude *= 0.5;
                frequency *= 2.03;
            }
            base * 0.7 + sum / weight * 95.0 + detail * 0.5
        };
        let dunes = {
            // Dune fields: ridged harmonic drifts on a softened base.
            let dune = (1.0 - value_noise(self.seed, 6, position_m, 1.0 / 27.0).abs()).powi(2);
            base * 0.7 + dune * 16.0 + detail * 0.6
        };
        let basin = {
            // Erosion basins: broad bowls with a flat bottom.
            let bowl = value_noise(self.seed, 7, position_m, 1.0 / 1300.0)
                .abs()
                .powi(2);
            base * 0.6 - bowl * 130.0 + detail
        };
        let plains = base + detail;
        // Smoothly blend neighboring regional styles instead of switching
        // between unrelated heights at exact noise thresholds.
        let blend = |a: f64, b: f64, low: f64, high: f64| {
            let t = ((style - low) / (high - low)).clamp(0.0, 1.0);
            a + (b - a) * t * t * (3.0 - 2.0 * t)
        };
        let relief = blend(mesa, dunes, 0.18, 0.32);
        let relief = blend(relief, basin, 0.43, 0.55);
        let relief = blend(relief, plains, 0.57, 0.67);
        let relief = blend(relief, mountains, 0.68, 0.82);
        let class = super::planet_class::class_of(self.seed).id;
        // v8: per-class relief profile (canyons, mesas, volcanoes...).
        let (profile_scale, profile_add) = if super::formation::v8(self.seed) {
            super::relief_v8::reshape(self.seed, class, position_m)
        } else {
            (1.0, 0.0)
        };
        let mut relief = relief * super::planet_class::relief_scale(class) * profile_scale
            + profile_add
            + super::geology::relief(self.seed, position_m);
        if super::planet_class::cratered(class) {
            relief += self.craters(position_m);
        }
        if super::planet_class::sea_of(class).is_some() {
            // Worlds with seas get true continents and ocean basins, sized
            // with the planet, so coastlines are not local relief noise.
            let d = Vec3d::new(
                position_m.x / radius_m,
                position_m.y / radius_m,
                position_m.z / radius_m,
            );
            relief += (value_noise(self.seed, 0x434f_4e54, d, 1.7)
                + value_noise(self.seed, 0x434f_4e55, d, 3.9) * 0.45)
                * 420.0;
        }
        // Positive relief is elevation: density is negative inside the ground.
        height - relief
    }

    /// Bowl plus raised rim from up to eight seeded impacts near this point.
    fn craters(&self, p: Vec3d) -> f64 {
        const CELL: f64 = 900.0;
        // Largest influence is 875 m < CELL, so one ring holds every crater
        // that can reach this point: none can pop in at a cell boundary.
        let base = [p.x, p.y, p.z].map(|v| (v / CELL).floor() as i64);
        let mut total = 0.0;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let h = spatial_seed(
                        self.seed,
                        0x4352_4154,
                        base[0] + dx,
                        base[1] + dy,
                        base[2] + dz,
                    );
                    let at = |offset: i64, shift: u32, v: f64| {
                        let c = (offset as f64 + unit_float(mix64(h >> shift))) * CELL;
                        (c - v) * (c - v)
                    };
                    let distance = (at(base[0] + dx, 1, p.x)
                        + at(base[1] + dy, 2, p.y)
                        + at(base[2] + dz, 3, p.z))
                    .sqrt();
                    let size = 90.0 + unit_float(h) * 260.0;
                    let d = distance / size;
                    if d < 2.5 {
                        let depth = size * 0.22;
                        // Faded to exactly zero at the cutoff: no seams.
                        let fade = (1.0 - d / 2.5).min(1.0);
                        let bowl = if d < 1.0 { depth * (d * d - 1.0) } else { 0.0 };
                        let rim = depth * 0.35 * (-((d - 1.0) / 0.3).powi(2)).exp();
                        total += (bowl + rim) * fade.min(1.0);
                    }
                }
            }
        }
        total
    }

    /// Surface crossing along any outward radial direction. Relief is bounded
    /// (max ~+500 m ridges / ~-130 m basins), so a fixed bracket is sufficient
    /// for the current world version.
    pub fn surface_radius(&self, direction: Vec3d, radius_m: f64) -> f64 {
        let ground = self.macro_surface_radius(direction, radius_m);
        let water = super::hydrology::column(self, radius_m, direction, ground);
        let mut bed = water.bed;
        if !water.bank && super::formation::geology(self.seed) {
            let length = direction.length();
            let at_ground = Vec3d::new(
                direction.x / length * ground,
                direction.y / length * ground,
                direction.z / length * ground,
            );
            let biome = self.biome_at(at_ground);
            let region = super::ecology::region(self.seed, biome, at_ground);
            if water.level.map_or(true, |level| bed > level) {
                bed += super::ecology::micro_relief(self.seed, at_ground, region);
            }
            // Same seabed relief as `column`, so both agree on the floor.
            if let Some((_, level)) = self.sea() {
                let sea = radius_m + level;
                if sea > bed {
                    bed += super::marine::relief(self.seed, at_ground, sea - bed);
                }
            }
        }
        if super::twilight::locked(self.seed) {
            let up = glam::DVec3::new(direction.x, direction.y, direction.z).normalize() * radius_m;
            let sea = self.sea().map(|(_, level)| radius_m + level);
            let level = water.level.map(|l| sea.map_or(l, |s| s.max(l))).or(sea);
            return self.frozen_over(up, bed, level).map_or(bed, |(top, _)| top);
        }
        bed
    }

    pub fn macro_surface_radius(&self, direction: Vec3d, radius_m: f64) -> f64 {
        let raw = self.raw_surface_radius(direction, radius_m);
        if !super::formation::v12(self.seed) {
            return raw;
        }
        radius_m + super::megaslots::shape(self, radius_m, glam::DVec3::new(direction.x, direction.y, direction.z), raw - radius_m)
    }

    /// Relief before the mega-slot pass (`megaslots`) levels its basins.
    pub(super) fn raw_surface_radius(&self, direction: Vec3d, radius_m: f64) -> f64 {
        let length = direction.length();
        assert!(length > 0.0 && radius_m > 400.0);
        let n = Vec3d::new(
            direction.x / length,
            direction.y / length,
            direction.z / length,
        );
        let impact = if super::formation::geology(self.seed)
            && !matches!(super::planet_class::class_of(self.seed).id, 41 | 42)
        {
            super::landmarks::Impact::for_planet(self.seed, radius_m)
                .relief(glam::DVec3::new(n.x, n.y, n.z), radius_m)
        } else {
            0.0
        };
        let relief = impact
            - self.macro_surface_density(
                Vec3d::new(n.x * radius_m, n.y * radius_m, n.z * radius_m),
                radius_m,
            );
        if !super::formation::v10(self.seed) {
            return radius_m + relief;
        }
        let class = super::planet_class::class_of(self.seed).id;
        let at = glam::DVec3::new(n.x, n.y, n.z) * radius_m;
        let relief = super::relief_v10::reshape(self.seed, class, at, radius_m, relief);
        if !super::twilight::locked(self.seed) {
            return radius_m + relief;
        }
        radius_m + self.sea().map_or(relief, |(_, sea)| super::twilight::dry_seas(self.seed, at / radius_m, relief, sea))
    }
}

pub(crate) fn value_noise(seed: u64, domain: u64, p: Vec3d, scale: f64) -> f64 {
    let scaled = [p.x * scale, p.y * scale, p.z * scale];
    let base = scaled.map(|v| v.floor() as i64);
    let weight = std::array::from_fn::<_, 3, _>(|i| {
        let t = scaled[i] - base[i] as f64;
        t * t * (3.0 - 2.0 * t)
    });
    let mut result = 0.0;
    for dz in 0..=1 {
        for dy in 0..=1 {
            for dx in 0..=1 {
                let offsets = [dx, dy, dz];
                let w = (0..3)
                    .map(|i| {
                        if offsets[i] == 1 {
                            weight[i]
                        } else {
                            1.0 - weight[i]
                        }
                    })
                    .product::<f64>();
                let hash = spatial_seed(
                    seed,
                    domain,
                    base[0].saturating_add(dx),
                    base[1].saturating_add(dy),
                    base[2].saturating_add(dz),
                );
                result += (unit_float(hash) * 2.0 - 1.0) * w;
            }
        }
    }
    result
}

/// Which ore a vein holds; rarer metals only exist deeper down.
fn ore_for(roll: u64, depth: f64) -> u16 {
    use crate::voxel::block::{COAL_ORE, COPPER_ORE, CRYSTAL_ORE, GOLD_ORE, TIN_ORE};
    match roll {
        0..=44 => COAL_ORE,
        45..=69 => COPPER_ORE,
        70..=84 if depth > 25.0 => TIN_ORE,
        85..=94 if depth > 60.0 => GOLD_ORE,
        95..=99 if depth > 110.0 => CRYSTAL_ORE,
        _ => COAL_ORE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modern_column_cache_matches_analytic_samples_and_common_ores_exist() {
        let system = super::super::galaxy::Galaxy::new(4242)
            .system_at(super::super::galaxy::GalaxyCell::ORIGIN)
            .unwrap();
        let planet = &system.planets[0];
        let generator = PlanetGenerator::new(planet.seed);
        let mut iron = 0;
        let mut copper = 0;
        for i in 0..160 {
            let d = Vec3d::new(planet.radius_m, i as f64 * 11.0, 371.0);
            let column = generator.column(d, planet.radius_m);
            for depth in [1.0, 4.0, 8.0, 17.0, 37.0, 68.0, 120.0] {
                let r = column.surface - depth;
                let l = d.length();
                let point = Vec3d::new(d.x / l * r, d.y / l * r, d.z / l * r);
                let voxel = generator.voxel_in_column(point, planet.radius_m, &column);
                assert_eq!(voxel, generator.sample_voxel(point, planet.radius_m));
                iron += usize::from(voxel.id == 20);
                copper += usize::from(voxel.id == 7);
            }
        }
        assert!(iron > 0 && copper > 0, "iron={iron} copper={copper}");
    }

    #[test]
    fn modern_liquid_seas_obey_their_phase_window() {
        for seed in 0..100 {
            let star = super::super::formation::StarPhysics::new(
                seed,
                super::super::star_system::StarKind::RedDwarf,
            );
            for planet in super::super::formation::planets(seed, star, false) {
                let t = planet.atmosphere().surface_temperature_k;
                if let Some((id, _)) = PlanetGenerator::new(planet.seed).sea() {
                    if id == 270 {
                        assert!(t >= 273.0 && planet.atmosphere().surface_pressure_pa > 611.0);
                    }
                    if id == 272 {
                        assert!((63.0..126.0).contains(&t));
                    }
                    if id == 273 {
                        assert!(t >= 1200.0);
                    }
                }
            }
        }
    }
    #[test]
    fn exterior_has_one_radial_crossing_and_continuous_style_transitions() {
        let radius = 5_000_000.0;
        for seed in [1, 12, 12345, u64::MAX] {
            let generator = PlanetGenerator::new(seed);
            for i in -100..100 {
                let y = f64::from(i) * 21.3;
                let direction = Vec3d::new(radius, y, 123.0);
                let r = generator.surface_radius(direction, radius);
                let point = |offset: f64| {
                    let scale = (r + offset) / direction.length();
                    Vec3d::new(
                        direction.x * scale,
                        direction.y * scale,
                        direction.z * scale,
                    )
                };
                for offset in [-10.0, -0.01, 0.0, 0.01, 10.0] {
                    assert!(
                        (generator.sample_surface_density(point(offset), radius) - offset).abs()
                            < 1e-6
                    );
                }
                let adjacent =
                    generator.surface_radius(Vec3d::new(radius, y + 0.001, 123.0), radius);
                assert!(
                    (adjacent - r).abs() < 0.1,
                    "discontinuous terrain seed {seed}"
                );
            }
        }
    }

    #[test]
    fn inside_and_outside_and_deterministic() {
        let gen = PlanetGenerator::new(123);
        let radius = 5_000_000.0;
        let p = Vec3d::new(radius + 500.0, -30.0, 10.0);
        assert!(gen.sample_density(p, radius) > 0.0);
        assert!(
            gen.sample_density(Vec3d::new(radius - 500.0, 0.0, 0.0), radius) < 0.0
                || gen.sample_density(Vec3d::new(radius - 500.0, 0.0, 0.0), radius) == 1.0
        );
        assert_eq!(gen.sample_density(p, radius), gen.sample_density(p, radius));
    }

    #[test]
    fn surface_search_works_on_opposite_hemispheres() {
        let generator = PlanetGenerator::new(123);
        for direction in [Vec3d::new(1.0, 0.0, 0.0), Vec3d::new(-1.0, 0.3, 0.2)] {
            let r = generator.surface_radius(direction, 5_000_000.0);
            let len = direction.length();
            let p = Vec3d::new(
                direction.x * r / len,
                direction.y * r / len,
                direction.z * r / len,
            );
            assert!(generator.sample_surface_density(p, 5_000_000.0).abs() < 0.01);
        }
    }

    fn seed_of_class(class: u8) -> u64 {
        (0..)
            .find(|s| crate::universe::planet_class::class_of(*s).id == class)
            .unwrap()
    }

    #[test]
    fn positive_relief_is_elevation_and_seas_fill_only_low_ground() {
        let radius = 5_000_000.0;
        let g = PlanetGenerator::new(seed_of_class(1));
        let (id, level) = g.sea().unwrap();
        let (mut wet, mut dry) = (0, 0);
        for i in 0..4000 {
            let a = f64::from(i) * 0.7;
            let d = Vec3d::new(a.cos(), (a * 0.37).sin() * 0.8, a.sin());
            let r = g.surface_radius(d, radius);
            let len = d.length();
            let at = |rr: f64| Vec3d::new(d.x * rr / len, d.y * rr / len, d.z * rr / len);
            assert!(
                g.sample_surface_density(at(r + 3.0), radius) > 0.0,
                "air is above ground"
            );
            assert!(g.sample_voxel(at(r - 1.0), radius).is_solid());
            if r < radius + level - 2.0 {
                wet += 1;
                assert_eq!(g.sample_voxel(at(r + 1.0), radius).id, id);
                assert!(g.sample_voxel(at(radius + level + 2.0), radius) == Voxel::AIR);
                assert_eq!(g.liquid_over(d, radius), Some(id));
                assert!(!Voxel {
                    id,
                    orientation: 0,
                    state_data: 0
                }
                .is_solid());
            } else {
                dry += 1;
            }
        }
        assert!(wet > 100 && dry > 100, "wet {wet} dry {dry}");
    }

    #[test]
    fn sealed_caves_stay_dry_and_craters_are_continuous() {
        let radius = 4_000_000.0;
        let g = PlanetGenerator::new(seed_of_class(2));
        let (_, level) = g.sea().unwrap();
        let mut caves = 0;
        for i in 0..20000 {
            // Rock under the sea, wherever the local seabed happens to be.
            let d = Vec3d::new(radius, f64::from(i) * 3.1, f64::from(i % 97) * 7.0);
            let below = g.surface_radius(d, radius).min(radius + level.min(0.0)) - 40.0;
            let s = below / d.length();
            let p = Vec3d::new(d.x * s, d.y * s, d.z * s);
            if g.sample_density(p, radius) == 1.0 {
                caves += 1;
                assert!(g.sample_voxel(p, radius) == Voxel::AIR);
            }
        }
        assert!(caves > 0);
        let moon = PlanetGenerator::new(seed_of_class(13));
        for i in 0..3000 {
            let y = f64::from(i) * 2.0;
            let a = moon.surface_radius(Vec3d::new(radius, y, 77.0), radius);
            let b = moon.surface_radius(Vec3d::new(radius, y + 0.01, 77.0), radius);
            assert!((a - b).abs() < 0.2);
        }
    }

    #[test]
    fn ores_get_rarer_with_depth_and_never_touch_the_surface() {
        use crate::voxel::block::{COAL_ORE, CRYSTAL_ORE, GOLD_ORE, TIN_ORE};
        assert_eq!(ore_for(75, 20.0), COAL_ORE);
        assert_eq!(ore_for(75, 30.0), TIN_ORE);
        assert_eq!(ore_for(90, 30.0), COAL_ORE);
        assert_eq!(ore_for(90, 70.0), GOLD_ORE);
        assert_eq!(ore_for(97, 70.0), COAL_ORE);
        assert_eq!(ore_for(97, 120.0), CRYSTAL_ORE);
        let radius = 5_000_000.0;
        let g = PlanetGenerator::new(9);
        let (mut shallow, mut veins) = (0, 0);
        for i in 0..60000 {
            let d = Vec3d::new(radius, f64::from(i) * 2.3, f64::from(i % 211) * 3.0);
            let top = g.surface_radius(d, radius);
            for (depth, counter) in [(1.0, &mut shallow), (40.0, &mut veins)] {
                let s = (top - depth) / d.length();
                let p = Vec3d::new(d.x * s, d.y * s, d.z * s);
                *counter += usize::from(g.sample_voxel(p, radius).is_ore());
            }
        }
        assert_eq!(shallow, 0);
        assert!(veins > 100, "{veins}");
    }

    #[test]
    fn surface_voxel_uses_biome_and_deep_voxel_uses_rock() {
        let generator = PlanetGenerator::new(123);
        let radius = 5_000_000.0;
        let r = generator.surface_radius(Vec3d::new(1.0, 0.0, 0.0), radius);
        let p = Vec3d::new(r - 0.5, 0.0, 0.0);
        assert_eq!(
            generator.sample_voxel(p, radius).id,
            generator.biome_at(p).surface_id()
        );
        assert!(generator.sample_voxel(Vec3d::new(r + 20.0, 0.0, 0.0), radius) == Voxel::AIR);
    }

    #[test]
    fn caves_preserve_crust_even_when_surface_is_below_reference_radius() {
        let radius = 3_467_524.0;
        for seed in [123, 12345, 67474] {
            let generator = PlanetGenerator::new(seed);
            for z in -100..=100 {
                let d = Vec3d::new(radius, 0.0, f64::from(z));
                let r = generator.surface_radius(d, radius) - 0.5;
                let s = r / d.length();
                assert!(generator.sample_density(Vec3d::new(d.x * s, 0.0, d.z * s), radius) < 0.0);
            }
        }
    }

    #[test]
    fn atmosphere_is_deterministic_and_ssto_drag_fades_with_altitude() {
        let planet = Planet::generate(123, 0);
        let density = |alt: f64| planet.air_density_ratio(alt);
        assert!(density(0.0) > density(1_000.0));
        assert!(density(10_000.0) < 0.4);
        // Drag must fade to a whisper far above the SSTO service ceiling.
        assert!(density(100_000.0) < 1e-3);
        assert!(density(crate::game::SERVICE_CEILING_M) < density(0.0));
        let a = planet.atmosphere();
        assert_eq!(a, planet.atmosphere());
        assert!(a.surface_pressure_pa > 0.0 && a.scale_height_m > 0.0);
    }
}
