//! Boot orchestration for the Jaramelocraft binary.

pub mod boot;
mod cli;
mod diagnostics;
mod launch;

use std::io;

use crate::{
    core::math::Vec3d,
    universe::galaxy::{Galaxy, GalaxyCell},
    voxel::{block::Voxel, chunk::ChunkData, storage::DeltaStore},
};

pub fn run() -> io::Result<()> {
    boot::rebase_working_dir()?;
    boot::install_crash_hook();
    let cli = cli::parse();
    if let Some(which) = cli.wonder_report {
        for line in crate::universe::landmarks_v9::report(which) {
            println!("{line}");
        }
        return Ok(());
    }
    if let Some((system, index, dir)) = &cli.dump_planet {
        let version = crate::universe::formation::new_universe_version();
        print!("{}", crate::universe::debug_v10::dump(*system, *index, version, dir)?);
        println!("arquivos em {}", dir.display());
        return Ok(());
    }

    let galaxy = Galaxy::new(cli.seed);
    // The origin is explicitly populated to give the demo a stable starting system.
    let system = galaxy.system_at(GalaxyCell::ORIGIN).expect("origin system");
    let planet = &system.planets[0];
    let generator = crate::universe::planet::PlanetGenerator::new(planet.seed);
    // Anchor the seed row on the *solid* side of the spawn column (see
    // spawn_seed_row for the rule and the regression this fixes).
    let positions = crate::spawn::spawn_seed_row(&generator, planet.radius_m);
    let mut chunks = crate::voxel::workers::generate_batch(&positions, &generator, planet.radius_m);
    if let Some(root) = &cli.save_dir {
        let store = DeltaStore::new(root, cli.seed);
        if !cli.play {
            store.edit(planet.seed, positions[1], [0, 0, 0], Voxel::TITANIUM_PLATE)?;
            println!("delta persisted: titanium at local voxel (0, 0, 0)");
        }
        for (pos, chunk) in positions.into_iter().zip(&mut chunks) {
            store.apply(planet.seed, pos, chunk)?;
        }
    }
    diagnostics::print_surface(&chunks[1], &generator, planet);

    let [left, chunk, right]: [ChunkData; 3] = chunks.try_into().expect("three generated chunks");
    let solid = chunk
        .voxels()
        .iter()
        .filter(|voxel| voxel.is_solid())
        .count();
    let quads = crate::voxel::mesher::greedy_mesh(&chunk, |x, y, z| {
        if x == -1 {
            left.get(31, y as usize, z as usize)
        } else if x == 32 {
            right.get(0, y as usize, z as usize)
        } else {
            Voxel::AIR
        }
    });
    if let Some(path) = cli.obj {
        crate::rendering::pipeline::export_obj(&path, &quads)?;
        println!("mesh exported: {}", path.display());
    }
    let encoded = chunk.encode_rle();
    let runs = encoded.len();
    debug_assert_eq!(ChunkData::decode_rle(&encoded), Some(chunk.clone()));
    let periapsis = crate::universe::star_system::orbital_position(
        planet.semi_major_axis_m,
        planet.eccentricity,
        0.0,
    );
    let relative = crate::rendering::pipeline::camera_relative(
        Vec3d::new(planet.radius_m, 0.0, 0.0),
        Vec3d::new(planet.radius_m - 10.0, 0.0, 0.0),
    );
    let atmosphere = crate::simulation::climate::Atmosphere {
        surface_pressure_pa: 100_000.0,
        surface_temperature_k: 290.0,
        scale_height_m: 8000.0,
        lapse_rate_k_per_m: 0.0065,
        oxygen_fraction: 0.21,
    };
    let climate = atmosphere.sample(1000.0);
    let gravity = crate::simulation::physics::spherical_gravity(
        Vec3d::new(planet.radius_m, 0.0, 0.0),
        planet.radius_m,
        planet.surface_gravity_m_s2,
    );
    let corroded = crate::simulation::chemistry::corrode_exposed(Voxel::STEEL, climate);
    let transmission = crate::rendering::atmosphere::transmittance([0.00001; 3], 1000.0)[0];

    diagnostics::print_summary(&diagnostics::Summary {
        seed: cli.seed,
        system: &system,
        planet,
        periapsis,
        relative,
        solid,
        voxels: chunk.voxels().len(),
        quads: quads.len(),
        runs,
        climate,
        gravity,
        steel_integrity: corroded.state_data,
        transmission,
    });

    if cli.play {
        launch::play(
            planet.clone(),
            positions,
            [left, chunk, right],
            cli.seed,
            cli.save_dir,
            cli.menu,
        )?;
    }
    Ok(())
}
