//! Saves store only what the player changed: the rest of the land is made
//! again on every visit, so the voxels of each published version must stay
//! bit for bit the same.
use super::{planet::PlanetGenerator, star_system::StarSystem};
use crate::{core::{math::Vec3d, seed::mix64}, voxel::{chunk::{ChunkData, ChunkPos}, cubesphere::Grid}};

/// Three planets, two places each, the surface chunk and the one below it.
fn terrain(version: u8) -> u64 {
    let mut h = 0x7E44_u64;
    let worlds = (0..).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x7E44A), version, s % 2 == 0).planets.into_iter().take(2)).take(3);
    for world in worlds {
        let generator = PlanetGenerator::new(world.seed);
        for d in [glam::DVec3::new(0.3, 0.8, 0.52), glam::DVec3::new(-0.7, 0.1, 0.4)] {
            let d = d.normalize();
            let surface = generator.surface_radius(Vec3d::new(d.x, d.y, d.z), world.radius_m);
            let top = Grid::new(world.radius_m).chunk(d * surface);
            for pos in [top, ChunkPos::new(top.x, top.y, top.z - 1)] {
                for v in ChunkData::generate(pos, &generator, world.radius_m).voxels() {
                    h = mix64(h ^ (u64::from(v.id) << 16) ^ (u64::from(v.orientation) << 8) ^ u64::from(v.state_data));
                }
            }
        }
    }
    h
}

/// Index = version. 0 to 12 were checked against the release of 2026-12-22.
/// Never update a value to make this pass: a mismatch means old saves would
/// open on different land.
const FROZEN: [u64; 22] = [
    0xe55c1d97752b62b0, 0xe55c1d97752b62b0, 0x15a91acdea9f1856, 0x4a422073e41d677,
    0xd81600ccaa64ea85, 0x2786903e31999682, 0x2786903e31999682, 0x8134845a70fd0891,
    0x7c63662f0bb734eb, 0x34bc7e05212e7a7f, 0xa6ea2067ce0ce54f, 0xc9de80c89872b15b,
    0x32b234def1738b8a, 0x5a18c5080679a500, 0x2ae3f029fcbd1f8b,
    0xadbc8104a8d0ea79, 0x7f6cdc5029d040, 0x314de4c26bd709ab,
    0x1afea8568d7ce938, 0xa5b12db105724d17,
    0x03676f2af8fa6969, 0xa3a26a057c4aaf8c,
];

#[test]
fn every_published_version_keeps_its_land() {
    use rayon::prelude::*;
    let now: Vec<u64> = (0..FROZEN.len() as u8).into_par_iter().map(terrain).collect();
    println!("LAND {now:#x?}");
    let changed: Vec<usize> = (0..FROZEN.len()).filter(|v| now[*v] != FROZEN[*v]).collect();
    assert!(changed.is_empty(), "land changed in versions {changed:?}");
}

/// The sample above may miss the nests, which are what v15 added.
#[test]
fn v15_nests_keep_their_voxels() {
    let worlds = (0..).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4255), 15, true).planets).filter(|p| p.landable());
    let mut seen = 0;
    let mut h = 0x7E44_u64;
    for world in worlds {
        let generator = PlanetGenerator::new(world.seed);
        let Some(c) = super::builders::near(&generator, world.radius_m, glam::DVec3::X, 4000.0).into_iter().next() else { continue };
        let pos = Grid::new(world.radius_m).chunk(c.base * 1.000_000_2);
        for v in ChunkData::generate(pos, &generator, world.radius_m).voxels() {
            h = mix64(h ^ (u64::from(v.id) << 16) ^ (u64::from(v.orientation) << 8) ^ u64::from(v.state_data));
        }
        seen += 1;
        if seen == 4 {
            break;
        }
    }
    println!("NESTS {h:#x}");
    assert_eq!(h, 0xb3fc9d1134c75647);
}

/// Nor does it meet the mountains of basalt, which are what v16 added.
#[test]
fn v16_basalt_keeps_its_voxels() {
    use super::resonance::{self, Kind};
    let worlds = (0..).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4241), 16, true).planets).filter(|p| p.landable());
    let mut seen = 0;
    let mut h = 0x7E44_u64;
    for world in worlds {
        let generator = PlanetGenerator::new(world.seed);
        let Some(at) = resonance::closest_region(world.seed, world.radius_m, glam::DVec3::X) else { continue };
        let Some(f) = resonance::near(&generator, world.radius_m, at, 2500.0).into_iter().find(|f| f.kind == Kind::Organ) else { continue };
        for p in [f.base, f.door(), f.summit()] {
            for v in ChunkData::generate(Grid::new(world.radius_m).chunk(p), &generator, world.radius_m).voxels() {
                h = mix64(h ^ (u64::from(v.id) << 16) ^ (u64::from(v.orientation) << 8) ^ u64::from(v.state_data));
            }
        }
        seen += 1;
        if seen == 3 {
            break;
        }
    }
    println!("BASALT {h:#x}");
    assert_eq!(h, 0x5508268b40ec82c1);
}

/// The planets locked by the tide are what v17 added.
#[test]
fn v17_twilight_keeps_its_voxels() {
    let worlds = (0..).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x5457), 17, true).planets).filter(|p| super::twilight::locked(p.seed)).take(2);
    let mut h = 0x7E44_u64;
    for world in worlds {
        let generator = PlanetGenerator::new(world.seed);
        let star = super::twilight::star(world.seed);
        // Belt, dried sea, frozen sea.
        for d in [glam::DVec3::X, glam::DVec3::X + star * 0.5, glam::DVec3::X - star * 0.5] {
            let d = d.normalize();
            let surface = generator.surface_radius(Vec3d::new(d.x, d.y, d.z), world.radius_m);
            let pos = Grid::new(world.radius_m).chunk(d * surface);
            for v in ChunkData::generate(pos, &generator, world.radius_m).voxels() {
                h = mix64(h ^ (u64::from(v.id) << 16) ^ (u64::from(v.orientation) << 8) ^ u64::from(v.state_data));
            }
        }
    }
    println!("TWILIGHT {h:#x}");
    assert_eq!(h, 0xb80d789a648a3d9c);
}

/// Gardens that people abandoned are what v18 added, one for each cause.
#[test]
fn v18_gardens_keep_their_voxels() {
    use super::terragarden::{self, Cause};
    let mut h = 0x7E44_u64;
    let mut left = vec![Cause::War, Cause::Soil, Cause::Cold];
    let worlds = (0..).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4752), 18, true).planets).filter(|p| p.landable());
    for world in worlds {
        let generator = PlanetGenerator::new(world.seed);
        for g in terragarden::near(&generator, world.radius_m, glam::DVec3::X, 9000.0) {
            // One with green and dry beds, so that both are frozen.
            let mixed = g.cause != Cause::War || (2..6).contains(&g.wild(0.0).count_ones());
            let Some(i) = left.iter().position(|c| *c == g.cause && mixed) else { continue };
            left.swap_remove(i);
            for q in [glam::DVec3::ZERO, glam::DVec3::new(18.0, 0.0, 2.0), glam::DVec3::new(-18.0, 0.0, 2.0), glam::DVec3::new(0.0, 18.0, 2.0), glam::DVec3::new(0.0, -18.0, 2.0), glam::DVec3::new(0.0, 8.0, 20.0)] {
                for v in ChunkData::generate(Grid::new(world.radius_m).chunk(g.world(q)), &generator, world.radius_m).voxels() {
                    h = mix64(h ^ (u64::from(v.id) << 16) ^ (u64::from(v.orientation) << 8) ^ u64::from(v.state_data));
                }
            }
        }
        if left.is_empty() {
            break;
        }
    }
    println!("GARDEN {h:#x}");
    assert_eq!(h, 0x6c4dc7fdfc6f97dd);
}

/// Hills made of cities are what v19 added: one of each depth, from the top
/// to the founders.
#[test]
fn v19_hills_keep_their_voxels() {
    use super::tell::{self, Tell, RISE};
    let mut h = 0x7E44_u64;
    let mut left = vec![3, 4, 5];
    let worlds = (0..).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x5445), 19, true).planets).filter(|p| p.landable());
    for world in worlds {
        let generator = PlanetGenerator::new(world.seed);
        let grid = Grid::new(world.radius_m);
        for t in tell::near(&generator, world.radius_m, glam::DVec3::X, 9000.0) {
            let depth = t.layers().len();
            let Some(i) = left.iter().position(|n| *n == depth) else { continue };
            left.swap_remove(i);
            let mut chunks: Vec<_> = [-20, 0, 20]
                .into_iter()
                .flat_map(|x| [-20, 0, 20].map(|y| (x, y)))
                .flat_map(|(x, y)| [RISE + 3, Tell::floor_of(depth - 1)].map(|z| t.cell(grid, (x, y, z)).chunk))
                .collect();
            chunks.sort_by_key(|p| (p.x, p.y, p.z));
            chunks.dedup();
            for pos in chunks {
                for v in ChunkData::generate(pos, &generator, world.radius_m).voxels() {
                    h = mix64(h ^ (u64::from(v.id) << 16) ^ (u64::from(v.orientation) << 8) ^ u64::from(v.state_data));
                }
            }
        }
        if left.is_empty() {
            break;
        }
    }
    println!("HILL {h:#x}");
    assert_eq!(h, 0xbb1c3baf435edbab);
}

/// Magnetic mountains are what v20 added: the mother needle and some others.
#[test]
fn v20_lodes_keep_their_voxels() {
    use super::lodestone;
    let mut h = 0x7E44_u64;
    let mut seen = 0;
    let worlds = (0..).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4c44), 20, true).planets).filter(|p| p.landable());
    for world in worlds {
        let generator = PlanetGenerator::new(world.seed);
        let grid = Grid::new(world.radius_m);
        let Some(l) = lodestone::closest(&generator, world.radius_m, glam::DVec3::X) else { continue };
        for n in l.needles.iter().step_by(5) {
            for z in [0.0, n.height(0) - 1.0] {
                for v in ChunkData::generate(grid.chunk(l.point(grid, n, z)), &generator, world.radius_m).voxels() {
                    h = mix64(h ^ (u64::from(v.id) << 16) ^ (u64::from(v.orientation) << 8) ^ u64::from(v.state_data));
                }
            }
        }
        seen += 1;
        if seen == 3 {
            break;
        }
    }
    println!("LODE {h:#x}");
    assert_eq!(h, 0x88f8e7a3cc8a424b);
}

/// Fallen arks are what v21 added: hull, holds and the forest of year 0.
#[test]
fn v21_arks_keep_their_voxels() {
    use super::hulk;
    let mut h = 0x7E45_u64;
    let mut seen = 0;
    for world in hulk::tests::worlds() {
        let generator = PlanetGenerator::new(world.seed);
        let grid = Grid::new(world.radius_m);
        let Some(t) = hulk::closest(&generator, world.radius_m, glam::DVec3::X) else { continue };
        for x in (-64..=64).step_by(32) {
            for y in (-32..=32).step_by(32) {
                for z in [-4, 14] {
                    for v in ChunkData::generate(t.cell(grid, (x, y, z)).chunk, &generator, world.radius_m).voxels() {
                        h = mix64(h ^ (u64::from(v.id) << 16) ^ (u64::from(v.orientation) << 8) ^ u64::from(v.state_data));
                    }
                }
            }
        }
        seen += 1;
        if seen == 3 {
            break;
        }
    }
    println!("ARK {h:#x}");
    assert_eq!(h, 0x5fed22ee953beed);
}

/// Dead metropolises are what v23 added, one wooded and one bare among them.
#[test]
fn v23_cities_keep_their_voxels() {
    use super::metropolis;
    let mut h = 0x7E45_u64;
    let mut seen = 0;
    for world in metropolis::tests::worlds() {
        let generator = PlanetGenerator::new(world.seed);
        let grid = Grid::new(world.radius_m);
        let Some(m) = metropolis::closest(&generator, world.radius_m, glam::DVec3::X, Some(seen == 0)) else { continue };
        for (x, y) in [(20, 20), (60, 20), (20, 70), (-40, -40)] {
            let p = m.position(grid, x, y, world.radius_m as i64).normalize();
            let land = generator.surface_radius(crate::core::math::Vec3d::new(p.x, p.y, p.z), world.radius_m);
            for z in [-6.0, 26.0] {
                for v in ChunkData::generate(grid.chunk(p * (land + z)), &generator, world.radius_m).voxels() {
                    h = mix64(h ^ (u64::from(v.id) << 16) ^ (u64::from(v.orientation) << 8) ^ u64::from(v.state_data));
                }
            }
        }
        seen += 1;
        if seen == 2 {
            break;
        }
    }
    println!("METROPOLIS {h:#x}");
    assert_eq!((seen, h), (2, 0x94ab_f145_9e77_6e11));
}

/// Buried towns are what v22 added.
#[test]
fn v22_towns_keep_their_voxels() {
    use super::warren;
    let mut h = 0x7E45_u64;
    let mut seen = 0;
    for world in warren::tests::worlds() {
        let generator = PlanetGenerator::new(world.seed);
        let grid = Grid::new(world.radius_m);
        let Some(t) = warren::closest(&generator, world.radius_m, glam::DVec3::X) else { continue };
        for x in [-30, 0, 30] {
            for y in [-30, 0, 30] {
                for z in [2, 24] {
                    for v in ChunkData::generate(grid.chunk(t.position(grid, (x, y, z))), &generator, world.radius_m).voxels() {
                        h = mix64(h ^ (u64::from(v.id) << 16) ^ (u64::from(v.orientation) << 8) ^ u64::from(v.state_data));
                    }
                }
            }
        }
        seen += 1;
        if seen == 3 {
            break;
        }
    }
    println!("TOWN {h:#x}");
    assert_eq!((seen, h), (3, 0x58dc87fa1f20dd46));
}

/// Whoever comes from the north, digs from below or runs with more threads
/// must meet the same blocks: the way in is not part of the seed.
#[test]
fn the_order_of_arrival_does_not_change_the_land() {
    use rayon::prelude::*;
    let hash = |pos: ChunkPos, generator: &PlanetGenerator, radius: f64| {
        ChunkData::generate(pos, generator, radius).voxels().iter().fold(0x7E44_u64, |h, v| {
            mix64(h ^ (u64::from(v.id) << 16) ^ (u64::from(v.orientation) << 8) ^ u64::from(v.state_data))
        })
    };
    for version in [3, 9, 14, 21] {
        let world = (0..).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x7E44A), version, true).planets).find(|p| p.landable()).unwrap();
        let fresh = || PlanetGenerator::new(world.seed);
        let d = glam::DVec3::new(0.3, 0.8, 0.52).normalize();
        let generator = fresh();
        let top = Grid::new(world.radius_m).chunk(d * generator.surface_radius(Vec3d::new(d.x, d.y, d.z), world.radius_m));
        let mut patch: Vec<ChunkPos> = (0..18).map(|i| ChunkPos::new(top.x + i % 3 - 1, top.y + i / 3 % 3 - 1, top.z - i / 9)).collect();
        let walked: Vec<u64> = patch.iter().map(|p| hash(*p, &generator, world.radius_m)).collect();
        // Backwards, with a generator that saw nothing yet, after a visit to the
        // far side of the planet.
        let other = fresh();
        hash(Grid::new(world.radius_m).chunk(-d * world.radius_m), &other, world.radius_m);
        let mut back: Vec<u64> = patch.iter().rev().map(|p| hash(*p, &other, world.radius_m)).collect();
        back.reverse();
        assert_eq!(walked, back, "v{version}: arrival from the other side");
        // Every thread on its own, with no neighbour made before.
        let alone: Vec<u64> = patch.par_iter().map(|p| hash(*p, &fresh(), world.radius_m)).collect();
        assert_eq!(walked, alone, "v{version}: many threads");
        // Shuffled, as the priority queue of a fast ship does.
        let mut order: Vec<usize> = (0..patch.len()).collect();
        order.sort_by_key(|i| mix64(*i as u64 ^ 0x51));
        patch = order.iter().map(|i| patch[*i]).collect();
        let shuffled: Vec<u64> = patch.iter().map(|p| hash(*p, &generator, world.radius_m)).collect();
        assert!(order.iter().zip(&shuffled).all(|(i, h)| walked[*i] == *h), "v{version}: shuffled queue");
    }
}
