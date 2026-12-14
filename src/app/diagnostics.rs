//! Console diagnostics printed by the headless boot.

use crate::{
    core::math::Vec3d,
    simulation::climate::ClimateSample,
    universe::{
        planet::{Planet, PlanetGenerator},
        star_system::StarSystem,
    },
    voxel::{block::Voxel, chunk::ChunkData},
};

pub struct Summary<'a> {
    pub seed: u64,
    pub system: &'a StarSystem,
    pub planet: &'a Planet,
    pub periapsis: Vec3d,
    pub relative: [f32; 3],
    pub solid: usize,
    pub voxels: usize,
    pub quads: usize,
    pub runs: usize,
    pub climate: ClimateSample,
    pub gravity: Vec3d,
    pub steel_integrity: u8,
    pub transmission: f64,
}

pub fn print_surface(chunk: &ChunkData, generator: &PlanetGenerator, planet: &Planet) {
    use std::collections::BTreeMap;
    let counts = chunk
        .voxels()
        .iter()
        .filter(|voxel| voxel.is_solid())
        .fold(BTreeMap::new(), |mut map: BTreeMap<u16, usize>, voxel| {
            *map.entry(voxel.id).or_default() += 1;
            map
        });
    println!("surface materials: {:?}", counts);
    let biome = generator.biome_at(Vec3d::new(planet.radius_m, 0.0, 0.0));
    println!(
        "biome at spawn (+X prime meridian): {} ({})",
        biome.name(),
        biome.class().label()
    );
}

pub fn print_summary(s: &Summary) {
    println!("Aether-Voxel | seed={} | star={:?}", s.seed, s.system.star_kind);
    println!(
        "planet class: {} {}",
        s.planet.class().id,
        s.planet.class().name
    );
    println!(
        "planet radius={:.0}m | gravity={:.2}m/s²",
        s.planet.radius_m, s.planet.surface_gravity_m_s2
    );
    println!(
        "orbit periapsis={:.0}m | titanium material id={}",
        s.periapsis.length(),
        Voxel::TITANIUM_PLATE.id
    );
    println!(
        "surface chunk: {}/{} solid voxels | camera-relative={:?}",
        s.solid, s.voxels, s.relative
    );
    println!("diagnostic: {} greedy quads, {} RLE runs", s.quads, s.runs);
    println!("analytic sample at 1km: {:.0}Pa, {:.0}K | gravity X={:.2}m/s² | steel integrity={} | transmittance={:.3}", s.climate.pressure_pa, s.climate.temperature_k, s.gravity.x, s.steel_integrity, s.transmission);
    println!(
        "--play: procedural planet, astronaut, ship and streaming terrain (prototype physics)"
    );
}
