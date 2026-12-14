//! Worldgen v8 ("Worldgen V5" in the docs) planet formation.
//! See `docs/WORLDGEN_V8.md` §2-3. Only universes created at version 8 use
//! this; versions 0..=7 keep `formation::planets` byte-for-byte (guarded by
//! `star_system::tests::universes_before_v8_are_frozen`).
//!
//! Two stages per body: the orbit picks a physical **regime**, then a
//! weighted draw (rarity × thermal fit × star fit × mass fit × repetition)
//! picks the class. A system pass then guarantees variety: at least two
//! distinct landable signature classes and, often, one living world.
use super::{
    formation::{StarPhysics, AU},
    planet::Planet,
    planet_class::CLASSES,
    star_system::parameter as p,
};
use crate::core::seed::mix64;

pub const MARKER: u64 = 0xA378_0000_0000_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Regime {
    Gas,
    Infernal,
    Hot,
    Warm,
    Temperate,
    Cold,
    Cryogenic,
    Airless,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Common,
    Uncommon,
    Rare,
}

/// Rarity tier of a class (doc §3).
pub const fn tier(class: u8) -> Tier {
    match class {
        4 | 5 | 6 | 7 | 12 | 13 | 14 | 15 | 38 | 41 | 42 | 43 | 45 | 47 | 59 => Tier::Common,
        3 | 9 | 17 | 18 | 23 | 24 | 25 | 27 | 29 | 30 | 33 | 36 | 39 | 51 | 53 | 54 | 55
        | 56 | 58 => Tier::Rare,
        _ => Tier::Uncommon,
    }
}

/// Classes with a strong visual identity worth the trip (doc §3, column A).
pub const fn signature(class: u8) -> bool {
    matches!(
        class,
        2 | 3 | 8 | 9 | 10 | 16 | 17 | 18 | 20 | 21 | 22 | 23 | 24 | 25 | 27 | 28 | 29 | 30
            | 32 | 33 | 34 | 36 | 39 | 40 | 44 | 49 | 50 | 51 | 52 | 53 | 54 | 55 | 56 | 57
            | 58 | 60
    )
}

/// v8 "plena" biosphere classes (doc §2.5).
pub const fn living(class: u8) -> bool {
    matches!(
        class,
        1 | 2 | 3 | 4 | 22 | 29 | 33 | 44 | 46 | 48 | 49 | 51 | 54 | 56
    )
}

pub const fn landable(class: u8) -> bool {
    !matches!(class, 41 | 42)
}

pub fn candidates(regime: Regime) -> &'static [u8] {
    match regime {
        Regime::Gas => &[41, 42],
        Regime::Infernal => &[9, 43, 26],
        Regime::Hot => &[10, 12, 19, 28, 40, 11, 26, 57],
        Regime::Warm => &[4, 11, 16, 26, 32, 35, 37, 39, 45, 48, 52, 57, 58, 60, 19, 28, 40],
        // Classes whose envelope straddles 228–315 K live in both lists.
        Regime::Temperate => &[
            1, 2, 3, 17, 18, 22, 23, 24, 25, 27, 29, 30, 33, 34, 36, 44, 46, 49, 50, 51, 53, 54,
            55, 56, 39, 58, 52, 57, 60, 48, 37, 35,
        ],
        Regime::Cold => &[6, 8, 13, 15, 47, 59, 50, 22],
        Regime::Cryogenic => &[5, 7, 21, 38, 59],
        Regime::Airless => &[13, 14, 15, 20, 31, 16],
    }
}

pub fn regime(eq_k: f64, radius_earth: f64, gas: bool) -> Regime {
    if gas {
        Regime::Gas
    } else if radius_earth < 0.55 && eq_k < 600.0 {
        Regime::Airless
    } else if eq_k > 700.0 {
        Regime::Infernal
    } else if eq_k > 390.0 {
        Regime::Hot
    } else if eq_k > 315.0 {
        Regime::Warm
    } else if eq_k > 228.0 {
        Regime::Temperate
    } else if eq_k > 145.0 {
        Regime::Cold
    } else {
        Regime::Cryogenic
    }
}

/// Greenhouse warming added to the stored surface temperature (as in v7).
const fn greenhouse(class: u8) -> f64 {
    match class {
        1 | 2 | 22 => 30.0,
        12 => 280.0,
        21 => 8.0,
        _ => 0.0,
    }
}

/// 1 at the centre of the class's thermal envelope, 0.5 at its edges, and a
/// floor up to 45 °C outside it. Narrow-envelope classes (Zeólita 18–25 °C)
/// would otherwise almost never be drawn inside a 70 °C-wide regime; the
/// regime already guarantees the physical plausibility.
fn thermal_fit(class: u8, surface_c: f64) -> f64 {
    let c = &CLASSES[usize::from(class) - 1];
    let half = ((c.max_c - c.min_c) * 0.5).max(1.0);
    let off = (surface_c - (c.min_c + c.max_c) * 0.5).abs();
    if off <= half {
        1.0 - 0.5 * (off / half).powi(2)
    } else if off <= half + 45.0 {
        0.35
    } else {
        0.0
    }
}

fn star_fit(class: u8, star: StarPhysics, a_au: f64) -> f64 {
    match class {
        // Tidally locked twilight worlds belong to close orbits of dim stars.
        22 if star.mass_solar < 0.6 && a_au < 0.3 => 1.4,
        22 => 0.3,
        // Radiation-scarred and storm worlds favour hot, active stars.
        16 | 57 if star.mass_solar > 1.2 => 2.0,
        _ => 1.0,
    }
}

fn mass_fit(class: u8, radius_earth: f64) -> f64 {
    match class {
        // Dense atmospheres need a large body to hold them.
        12 | 24 if radius_earth < 0.9 => 0.15,
        // Small bodies cannot keep thick air or seas.
        2 | 30 | 54 if radius_earth < 0.7 => 0.5,
        _ => 1.0,
    }
}

const fn rarity(class: u8) -> f64 {
    match tier(class) {
        Tier::Common => 4.0,
        Tier::Uncommon => 2.5,
        Tier::Rare => 1.8,
    }
}

#[derive(Clone, Copy)]
struct Body {
    hash: u64,
    a_au: f64,
    eq_k: f64,
    radius_earth: f64,
    regime: Regime,
    class: u8,
    giant: bool,
    neptune: bool,
}

fn draw(
    body: &Body,
    star: StarPhysics,
    used: &[u8],
    filter: impl Fn(u8) -> bool,
    salt: u64,
    relax: bool,
) -> Option<u8> {
    let list = candidates(body.regime);
    let weight = |class: u8, temperature_c: f64| {
        let repeat = if used.contains(&class) { 0.2 } else { 1.0 };
        let thermal = thermal_fit(class, temperature_c);
        // Life is fragile: a mild orbit is necessary, not sufficient.
        let life = if living(class) { 0.7 } else { 1.0 };
        rarity(class)
            * life
            * if relax { thermal.max(0.05) } else { thermal }
            * star_fit(class, star, body.a_au)
            * mass_fit(class, body.radius_earth)
            * repeat
    };
    let weights: Vec<(u8, f64)> = list
        .iter()
        .copied()
        .filter(|c| filter(*c))
        .map(|c| (c, weight(c, body.eq_k + greenhouse(c) - 273.15)))
        .filter(|(_, w)| *w > 0.0)
        .collect();
    let total: f64 = weights.iter().map(|(_, w)| w).sum();
    if total <= 0.0 {
        return None;
    }
    let mut pick = p(body.hash, salt) * total;
    for (class, w) in &weights {
        if pick < *w {
            return Some(*class);
        }
        pick -= w;
    }
    weights.last().map(|(c, _)| *c)
}

pub fn encode(seed: u64, class: u8, temperature_k: f64) -> u64 {
    MARKER | (u64::from(class) << 40) | ((temperature_k.clamp(35.0, 3000.0) as u64) << 28) | (seed & 0x0fff_ffff)
}

pub fn planets(seed: u64, star: StarPhysics, starter: bool) -> Vec<Planet> {
    let count = 6 + (mix64(seed ^ 0x0043_4f55_4e54_0008) % 5) as usize;
    let orbits = orbits(seed, star, starter, count);
    let mut bodies = Vec::with_capacity(count);
    let mut used = Vec::new();
    for (index, &a) in orbits.iter().enumerate() {
        let h = mix64(seed ^ mix64(index as u64 ^ 0x504c_414e_4554_0008));
        let eq_k = 255.0 * (star.luminosity_solar / (a * a)).powf(0.25);
        let beyond_ice = a > star.snow_line_au();
        let giant_chance = (0.08 * 10.0_f64.powf(star.metallicity_dex) * star.mass_solar.sqrt())
            .clamp(0.02, 0.22);
        let giant = index > 0 && p(h, 82) < giant_chance && (beyond_ice || p(h, 83) < 0.10);
        let neptune = index > 0 && !giant && p(h, 84) < if beyond_ice { 0.16 } else { 0.05 };
        let radius_earth = if giant {
            8.0 + p(h, 86) * 4.0 + 1.5 * (-star.age_gyr / 0.5).exp()
        } else if neptune {
            2.1 + p(h, 86) * 2.0
        } else if starter && index == 0 {
            0.95
        } else {
            0.35 + p(h, 86) * 1.25
        };
        let mut body = Body {
            hash: h,
            a_au: a,
            eq_k,
            radius_earth,
            regime: regime(eq_k, radius_earth, giant || neptune),
            class: 0,
            giant,
            neptune,
        };
        body.class = if starter && index == 0 {
            1
        } else if giant {
            41
        } else if neptune {
            42
        } else {
            draw(&body, star, &used, |_| true, 90, false)
                .or_else(|| draw(&body, star, &used, |_| true, 90, true))
                .unwrap_or(43)
        };
        used.push(body.class);
        bodies.push(body);
    }
    guarantee_variety(seed, star, starter, &mut bodies);
    let moons = moons(star, &bodies, &mut used);
    let mut out: Vec<Planet> = bodies
        .into_iter()
        .enumerate()
        .map(|(index, b)| finish(star, starter && index == 0, b, None))
        .collect();
    // Appended after every planet: planet indices never move.
    out.extend(moons.into_iter().map(|(parent, b)| finish(star, false, b, Some(parent))));
    out
}

/// Landable moons of gas giants (1–3) and sub-Neptunes (1–2). The inner
/// moons are tidally heated (+20–80 K on a giant), which is where fumarole
/// and volcanic moons come from, like Io; outer ones are icy, like Europa,
/// Ganymede or Titan. A third of moons are airless rubble.
fn moons(star: StarPhysics, bodies: &[Body], used: &mut Vec<u8>) -> Vec<(usize, Body)> {
    let mut out = Vec::new();
    for (parent, b) in bodies.iter().enumerate() {
        if !(b.giant || b.neptune) {
            continue;
        }
        let n = if b.giant { 1 + b.hash % 3 } else { 1 + b.hash % 2 };
        for k in 0..n {
            let h = mix64(b.hash ^ (k + 1).wrapping_mul(0x4D4F_4F4E_0008));
            let tidal_scale = if b.giant { 1.0 } else { 0.5 };
            let tidal = tidal_scale
                * match k {
                    0 => 20.0 + p(h, 61) * 60.0,
                    1 => p(h, 61) * 20.0,
                    _ => 0.0,
                };
            let eq_k = b.eq_k + tidal;
            let radius_earth = 0.22 + p(h, 62) * 0.50;
            let airless = p(h, 63) < 0.35;
            let mut moon = Body {
                hash: h,
                a_au: b.a_au,
                eq_k,
                radius_earth,
                regime: if airless {
                    Regime::Airless
                } else {
                    regime(eq_k, radius_earth.max(0.56), false)
                },
                class: 0,
                giant: false,
                neptune: false,
            };
            let volcanic = k == 0 && b.giant && p(h, 64) < 0.35;
            moon.class = if volcanic {
                // Tidal heating, not sunlight, sets this moon's surface: draw
                // from the hot list (Io-like fumaroles, mantle and obsidian).
                moon.regime = Regime::Hot;
                draw(&moon, star, used, |c| matches!(c, 10 | 40 | 28), 65, true)
            } else {
                draw(&moon, star, used, |_| true, 66, false)
                    .or_else(|| draw(&moon, star, used, |_| true, 66, true))
            }
            .unwrap_or(13);
            // Icy moons often hide an ocean (Europa) or a methane cycle (Titan).
            if !airless && matches!(moon.class, 5 | 6 | 7 | 38 | 59) && p(h, 67) < 0.35 {
                moon.class = if eq_k > 100.0 { 8 } else { 21 };
            }
            used.push(moon.class);
            out.push((parent, moon));
        }
    }
    out
}

/// Semi-major axes (AU), anchored on the habitable zone: one body (index
/// 0..=3) sits near eq ≈ 268 K and the others are spaced geometrically in
/// and out from it, tighter next to the anchor. Every system therefore has
/// mild worlds instead of only scorched and frozen ones. Spacing ratios
/// ≥ 1.25 with eccentricity ≤ 0.045 keep orbits from crossing.
fn orbits(seed: u64, star: StarPhysics, starter: bool, count: usize) -> Vec<f64> {
    let root = star.luminosity_solar.sqrt();
    let (anchor, a_anchor) = if starter {
        (0, root)
    } else {
        let k = [1usize, 2, 2, 3, 3, 4][(mix64(seed ^ 0x485a) % 6) as usize].min(count - 1);
        (k, root * (255.0 / 268.0_f64).powi(2) * (0.88 + p(seed, 79) * 0.28))
    };
    let compact = p(seed, 80) < 0.40;
    let ratio = |gap: usize| {
        let h = mix64(seed ^ (gap as u64).wrapping_mul(0x9E37_79B9));
        let near = gap == anchor || gap == anchor + 1;
        if near {
            1.25 + p(h, 81) * 0.07
        } else if compact {
            1.38 + p(h, 81) * 0.22
        } else {
            1.50 + p(h, 81) * 0.40
        }
    };
    let mut a = vec![0.0; count];
    a[anchor] = a_anchor;
    for i in (0..anchor).rev() {
        a[i] = a[i + 1] / ratio(i + 1);
    }
    for i in anchor + 1..count {
        a[i] = a[i - 1] * ratio(i);
    }
    // A quarter of systems keep a scorched inner companion hugging the star
    // (eq ≈ 750–1150 K): the only home of magma worlds and lava-scarred rock.
    if !starter && anchor > 0 && p(seed, 78) < 0.28 {
        let hot = root * (0.05 + p(seed, 77) * 0.07);
        if hot * 1.25 < a[1] {
            a[0] = hot;
        }
    }
    a
}

fn rerollable(starter: bool, index: usize, b: &Body) -> bool {
    !(starter && index == 0) && !b.giant && !b.neptune
}

fn guarantee_variety(seed: u64, star: StarPhysics, starter: bool, bodies: &mut [Body]) {
    // 1) At least two distinct landable signature classes per system. Try
    //    every non-signature body (strict thermal fit first, then relaxed)
    //    until the count is met.
    'rounds: for round in 0..2u64 {
        let distinct = |bodies: &[Body]| {
            let mut d: Vec<u8> = bodies
                .iter()
                .map(|b| b.class)
                .filter(|c| landable(*c) && signature(*c))
                .collect();
            d.sort_unstable();
            d.dedup();
            d
        };
        let have = distinct(bodies);
        if have.len() >= 2 {
            break;
        }
        let used: Vec<u8> = bodies.iter().map(|b| b.class).collect();
        for relax in [false, true] {
            for i in (0..bodies.len()).rev() {
                if !rerollable(starter, i, &bodies[i]) || signature(bodies[i].class) {
                    continue;
                }
                let pick = draw(
                    &bodies[i],
                    star,
                    &used,
                    |c| signature(c) && !have.contains(&c),
                    91 + round,
                    relax,
                );
                if let Some(class) = pick {
                    bodies[i].class = class;
                    continue 'rounds;
                }
            }
        }
    }
    // 2) Often one living world when the system has a mild orbit for it.
    let has_life = bodies.iter().any(|b| living(b.class));
    if !has_life && p(seed, 95) < 0.15 {
        let used: Vec<u8> = bodies.iter().map(|b| b.class).collect();
        let target = (0..bodies.len()).find(|&i| {
            rerollable(starter, i, &bodies[i])
                && matches!(bodies[i].regime, Regime::Temperate | Regime::Warm)
                && !signature(bodies[i].class)
        });
        if let Some(i) = target {
            if let Some(class) = draw(&bodies[i], star, &used, living, 96, false) {
                bodies[i].class = class;
            }
        }
    }
}

fn finish(star: StarPhysics, home: bool, b: Body, moon_of: Option<usize>) -> Planet {
    let h = b.hash;
    let t = if home {
        288.0
    } else if b.giant || b.neptune {
        let internal = 110.0 * (-star.age_gyr / 4.0).exp() + 25.0;
        (b.eq_k.powi(4) + internal.powi(4)).powf(0.25)
    } else {
        b.eq_k + greenhouse(b.class)
    };
    let beyond_ice = b.a_au > star.snow_line_au();
    let density = if b.giant {
        1300.0
    } else if b.neptune {
        1800.0
    } else if beyond_ice {
        2200.0 + p(h, 87) * 1300.0
    } else {
        3900.0 + p(h, 87) * 2000.0
    };
    let radius = b.radius_earth * 6_371_000.0;
    Planet {
        seed: encode(h, b.class, t),
        radius_m: radius,
        surface_gravity_m_s2: 4.0 / 3.0 * std::f64::consts::PI * 6.67430e-11 * density * radius,
        semi_major_axis_m: b.a_au * AU,
        // A moon shares its parent's heliocentric orbit.
        eccentricity: if moon_of.is_some() { 0.0 } else { p(h, 88) * 0.045 },
        moon_of,
    }
}
