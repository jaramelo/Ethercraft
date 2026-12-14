//! Worldgen v10 · debug tools: a full planet dump (text + JSON), heat maps
//! (biome, temperature, relief) as PPM images and a time profile per
//! generation stage. `aether_engine --dump-planet <system_seed> <index> <dir>`.
use super::{planet::PlanetGenerator, star_system::StarSystem, v10::Feature};
use crate::core::math::Vec3d;
use glam::DVec3;
use std::{fmt::Write as _, path::Path, time::Instant};

const W: usize = 256;
const H: usize = 128;

fn dir_of(x: usize, y: usize) -> DVec3 {
    let lon = (x as f64 + 0.5) / W as f64 * std::f64::consts::TAU - std::f64::consts::PI;
    let lat = std::f64::consts::FRAC_PI_2 - (y as f64 + 0.5) / H as f64 * std::f64::consts::PI;
    DVec3::new(lat.cos() * lon.cos(), lat.sin(), lat.cos() * lon.sin())
}

fn ramp(t: f64) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    let c = |a: f64, b: f64, k: f64| (a + (b - a) * k) as u8;
    if t < 0.5 {
        let k = t * 2.0;
        [c(30.0, 60.0, k), c(60.0, 200.0, k), c(200.0, 80.0, k)]
    } else {
        let k = (t - 0.5) * 2.0;
        [c(60.0, 230.0, k), c(200.0, 60.0, k), c(80.0, 30.0, k)]
    }
}

fn ppm(path: &Path, pixels: &[[u8; 3]]) -> std::io::Result<()> {
    let mut bytes = format!("P6\n{W} {H}\n255\n").into_bytes();
    bytes.extend(pixels.iter().flatten());
    std::fs::write(path, bytes)
}

/// Writes `planet_<seed>.txt`, `.json` and three heat maps; returns the text.
pub fn dump(system_seed: u64, index: usize, version: u8, out: &Path) -> std::io::Result<String> {
    let mut times = Vec::new();
    let t = Instant::now();
    let system = StarSystem::generate_version(system_seed, version, false);
    times.push(("sistema", t.elapsed()));
    let planet = system.planets.get(index).cloned().ok_or_else(|| std::io::Error::other("índice de planeta inexistente"))?;
    let seed = planet.seed;
    let radius = planet.radius_m;
    let t = Instant::now();
    let generator = PlanetGenerator::new(seed);
    times.push(("gerador", t.elapsed()));

    let base_k = planet.atmosphere().surface_temperature_k;
    let (mut biome, mut heat, mut relief) = (Vec::new(), Vec::new(), Vec::new());
    let mut heights = Vec::with_capacity(W * H);
    let t = Instant::now();
    for y in 0..H {
        for x in 0..W {
            let d = dir_of(x, y);
            heights.push(generator.surface_radius(Vec3d::new(d.x, d.y, d.z), radius) - radius);
        }
    }
    times.push(("relevo (32k colunas)", t.elapsed()));
    let t = Instant::now();
    for y in 0..H {
        for x in 0..W {
            let d = dir_of(x, y);
            let id = generator.biome_at(Vec3d::new(d.x * radius, d.y * radius, d.z * radius)).surface_id();
            let h = crate::core::seed::mix64(u64::from(id));
            biome.push([(h >> 8) as u8, (h >> 16) as u8, (h >> 24) as u8]);
        }
    }
    times.push(("biomas", t.elapsed()));
    let t = Instant::now();
    for y in 0..H {
        for x in 0..W {
            let d = dir_of(x, y);
            let k = super::climate_v10::ambient_k(seed, base_k, d * (radius + heights[y * W + x].max(0.0)), radius, 0.0);
            heat.push(ramp((k - base_k + 60.0) / 120.0));
        }
    }
    times.push(("clima", t.elapsed()));
    let (lo, hi) = heights.iter().fold((f64::MAX, f64::MIN), |(a, b), h| (a.min(*h), b.max(*h)));
    relief.extend(heights.iter().map(|h| ramp((h - lo) / (hi - lo).max(1.0))));

    std::fs::create_dir_all(out)?;
    ppm(&out.join(format!("planet_{seed}_biomas.ppm")), &biome)?;
    ppm(&out.join(format!("planet_{seed}_temperatura.ppm")), &heat)?;
    ppm(&out.join(format!("planet_{seed}_relevo.ppm")), &relief)?;

    let class = super::planet_class::class_of(seed);
    let mut g = super::atlas::Gazetteer::default();
    let strata = super::atlas::strata(seed, &mut g);
    let features: Vec<_> = Feature::ALL.iter().filter(|f| super::v10::on(seed, **f)).map(|f| f.key()).collect();
    let mut txt = String::new();
    let _ = writeln!(txt, "planeta {seed} (sistema {system_seed}, índice {index}, worldgen v{version})");
    let _ = writeln!(txt, "classe {} · {}", class.id, class.name);
    let _ = writeln!(txt, "raio {:.0} km · gravidade {:.2} m/s² · {:.0} K", radius / 1000.0, planet.surface_gravity_m_s2, base_k);
    let _ = writeln!(txt, "tamanho: {}", super::space_v10::size_class(seed).label());
    let _ = writeln!(txt, "mundo-lenda: {}", if super::space_v10::is_legend(seed) { "sim" } else { "não" });
    if let Some(bands) = super::space_v10::giant_bands(seed) {
        let _ = writeln!(txt, "gigante: {} faixas · tempestade lat {:.2} tam {:.2} · camada habitável {:?} km", bands.bands, bands.storm_latitude, bands.storm_size, bands.habitable_layer_km);
    }
    let v10_system = super::formation::v10(seed);
    let outer_au = system.planets.iter().map(|p| p.semi_major_axis_m).fold(0.0, f64::max) / super::formation::AU;
    let comps = super::space_v10::companions(system.system_seed, v10_system, outer_au);
    let _ = writeln!(txt, "estrelas: {} ({} companheira(s))", super::space_v10::multiplicity(&comps), comps.len());
    let belt_list = super::space_v10::belts(system.system_seed, &system.planets);
    let _ = writeln!(txt, "cinturões: {} [{}]", belt_list.len(), belt_list.iter().map(|b| format!("{:.1}–{:.1} UA{}", b.inner_au, b.outer_au, if b.icy { " gelado" } else { "" })).collect::<Vec<_>>().join(", "));
    let comet_list = super::space_v10::comets(system.system_seed, v10_system);
    let _ = writeln!(txt, "cometas: {} · brilho hoje [{}]", comet_list.len(), comet_list.iter().map(|c| format!("{:.2}", c.brightness(0.0))).collect::<Vec<_>>().join(", "));
    let _ = writeln!(txt, "anomalia: {}", super::anomalies::anomaly(seed).map_or("nenhuma", |a| a.label()));
    let _ = writeln!(txt, "estações: {} · ano de {:.1} dias", super::climate_v10::seasons(seed), super::climate_v10::year_days(seed));
    let _ = writeln!(txt, "oceano: {:.0}% · relevo {:.0}..{:.0} m", super::hydrology_v10::ocean_fraction(seed) * 100.0, lo, hi);
    let north = DVec3::Y;
    let _ = writeln!(txt, "estação: {} · declinação {:.1}° · cinturão: {}", super::climate_v10::season_name(seed, north, 0.0), super::climate_v10::declination(seed, 0.0).to_degrees(), super::climate_v10::belt(seed, north).label());
    let forms: Vec<_> = super::relief_v10::forms(seed).iter().map(|f| f.label()).collect();
    let _ = writeln!(txt, "formas de relevo: {}", if forms.is_empty() { "nenhuma".to_string() } else { forms.join(", ") });
    let sample = north * radius;
    let f = super::ecology_v10::factors(seed, north);
    let (tq, hq) = super::ecology_v10::quantiles(&f);
    let _ = writeln!(txt, "fatores ecológicos: clima {:.2} · solo {:+.2} · altitude {:.0} m · água {:.2} · radiação {:.2} → quantis {:.2}/{:.2}", f.climate, f.soil, f.altitude, f.water, f.radiation, tq, hq);
    let _ = writeln!(txt, "sucessão: {} · micro-bioma: {}", super::ecology_v10::succession(seed, sample).label(), super::ecology_v10::micro_biome(seed, sample, radius).map_or("nenhum", |m| m.label()));
    let wet = super::planet_class::sea_of(class.id).is_some() || super::ecology::biosphere(seed);
    let height_at = |d: DVec3| {
        let lon = d.z.atan2(d.x);
        let lat = d.y.clamp(-1.0, 1.0).asin();
        let x = (((lon + std::f64::consts::PI) / std::f64::consts::TAU * W as f64) as usize).min(W - 1);
        let y = (((std::f64::consts::FRAC_PI_2 - lat) / std::f64::consts::PI * H as f64) as usize).min(H - 1);
        radius + heights[y * W + x]
    };
    let (mut hmin, mut hmax, mut hsum, mut hn) = (1.0_f64, 0.0_f64, 0.0_f64, 0usize);
    for y in (0..H).step_by(8) {
        for x in (0..W).step_by(8) {
            let h = super::climate_v10::humidity(seed, dir_of(x, y), wet, radius, height_at);
            hmin = hmin.min(h);
            hmax = hmax.max(h);
            hsum += h;
            hn += 1;
        }
    }
    let _ = writeln!(txt, "umidade: média {:.0}% · faixa {:.0}..{:.0}%", hsum / hn as f64 * 100.0, hmin * 100.0, hmax * 100.0);
    let lake = super::hydrology_v10::lake_kind(seed, base_k, north, radius, 0.0);
    let _ = writeln!(txt, "lago provável: {} · saída: {} · congelado: {}", lake.label(), lake.has_outlet(), super::hydrology_v10::lake_frozen(seed, base_k, north, 0.0));
    let near = north * radius;
    let sites = super::structures_v10::nearby_labels(&generator, radius, near, 60_000.0);
    let _ = writeln!(txt, "estruturas próximas: {}", if sites.is_empty() { "nenhuma".to_string() } else { sites.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join(", ") });
    let zones = super::anomalies::zones_near(seed, radius, near, 120_000.0);
    let _ = writeln!(txt, "zonas extremas: {} [{}]", zones.len(), zones.iter().map(|z| format!("{} {:.0}m", z.hazard.label(), (z.center - near).length())).collect::<Vec<_>>().join(", "));
    let vents = (0..16).map(|i| {
        let d = DVec3::new((i as f64 * 2.39996).cos(), 0.3, (i as f64 * 2.39996).sin()).normalize() * radius;
        super::tectonics::vent_strength(seed, d, radius)
    }).fold(0.0_f64, f64::max);
    let _ = writeln!(txt, "força de respiros: máx {:.2}", vents);
    match super::tectonics::volcano_near(seed, near, radius) {
        Some(v) => {
            let _ = writeln!(txt, "vulcão próximo: {} · raio {:.0} m · altura {:.0} m · ativo: {}", v.kind.label(), v.radius, v.height, v.active);
        }
        None => {
            let _ = writeln!(txt, "vulcão próximo: nenhum");
        }
    }
    let _ = writeln!(txt, "sistemas v10 ativos: {}", features.join(", "));
    for s in &strata {
        let _ = writeln!(txt, "  estrato {} · {:.0} Ma · base {:.1} m", s.name, s.age_ma, s.base_m);
    }
    let _ = writeln!(txt, "tempo por etapa:");
    for (name, d) in &times {
        let _ = writeln!(txt, "  {name}: {:.1} ms", d.as_secs_f64() * 1000.0);
    }
    std::fs::write(out.join(format!("planet_{seed}.txt")), &txt)?;

    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let mut json = format!(
        "{{\"seed\":{seed},\"system\":{system_seed},\"index\":{index},\"version\":{version},\"class\":{},\"class_name\":\"{}\",\"radius_m\":{radius},\"gravity\":{},\"temperature_k\":{base_k},\"relief_min_m\":{lo},\"relief_max_m\":{hi},\"features\":[{}],\"strata\":[",
        class.id,
        esc(class.name),
        planet.surface_gravity_m_s2,
        features.iter().map(|f| format!("\"{f}\"")).collect::<Vec<_>>().join(",")
    );
    json += &strata.iter().map(|s| format!("{{\"name\":\"{}\",\"age_ma\":{},\"base_m\":{},\"block\":{}}}", esc(&s.name), s.age_ma, s.base_m, s.block)).collect::<Vec<_>>().join(",");
    json += "],\"timings_ms\":{";
    json += &times.iter().map(|(n, d)| format!("\"{}\":{:.3}", esc(n), d.as_secs_f64() * 1000.0)).collect::<Vec<_>>().join(",");
    json += "}}";
    std::fs::write(out.join(format!("planet_{seed}.json")), json)?;
    Ok(txt)
}

#[cfg(test)]
mod tests {
    #[test]
    fn dump_writes_text_json_and_three_heat_maps() {
        let dir = std::env::temp_dir().join("aether_dump_test");
        let _ = std::fs::remove_dir_all(&dir);
        let txt = super::dump(42, 0, crate::universe::formation::V10, &dir).unwrap();
        assert!(txt.contains("tempo por etapa"));
        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().into_string().unwrap()).collect();
        assert_eq!(files.iter().filter(|f| f.ends_with(".ppm")).count(), 3, "{files:?}");
        assert!(files.iter().any(|f| f.ends_with(".json")) && files.iter().any(|f| f.ends_with(".txt")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod bench {
    use crate::universe::{formation::V10_MARKER, planet::PlanetGenerator};
    use crate::voxel::chunk::ChunkData;

    /// `cargo test --release chunk_cost_v9_vs_v10 -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn chunk_cost_v9_vs_v10() {
        let radius = 2_000_000.0;
        for (name, seed) in [("v9", 0xA379_0000_0000_0000u64 | (2 << 40) | (288 << 28) | 0x51), ("v10", V10_MARKER | (2 << 40) | (288 << 28) | 0x51)] {
            let g = PlanetGenerator::new(seed);
            let row = crate::spawn::spawn_seed_row(&g, radius);
            let mut positions = Vec::new();
            for dx in -2..=2 {
                for dy in -2..=2 {
                    for p in row {
                        positions.push(crate::voxel::chunk::ChunkPos { x: p.x + dx, y: p.y + dy, z: p.z });
                    }
                }
            }
            let t = std::time::Instant::now();
            for p in &positions {
                std::hint::black_box(ChunkData::generate(*p, &g, radius));
            }
            println!("{name}: {:.2} ms/chunk over {}", t.elapsed().as_secs_f64() * 1000.0 / positions.len() as f64, positions.len());
        }
    }
}
