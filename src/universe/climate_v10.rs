//! Worldgen v10 · climate: latitude zones around the planet's own spin axis,
//! obliquity-driven seasons (four, two or none), global wind belts and
//! monsoons, rain shadow, precipitation by temperature and extreme events.
//! Pure functions of seed, position and game day: deterministic everywhere.
use super::{
    twilight,
    v10::{noise, on, smooth, unit, Feature},
};
use glam::DVec3;
use std::f64::consts::{PI, TAU};

/// Spin axis. Matches `Environment::sun_direction`: the sun circles in the
/// plane spanned by X and (0, sin t, cos t), so the pole is their normal.
pub fn pole(seed: u64) -> DVec3 {
    let tilt = (unit(seed, 0x4158_4953) - 0.5) * 0.7;
    DVec3::new(0.0, -tilt.cos(), tilt.sin())
}

/// Obliquity in radians (0..~0.8).
pub fn obliquity(seed: u64) -> f64 {
    let r = unit(seed, 0x4f42_4c51);
    if r < 0.18 { r * 0.2 } else { 0.1 + r * 0.7 }
}

pub fn seasons(seed: u64) -> u8 {
    if !on(seed, Feature::Climate) || obliquity(seed) < 0.06 || twilight::locked(seed) {
        0
    } else if unit(seed, 0x5345_4153) < 0.3 {
        2
    } else {
        4
    }
}

/// Game days (sun cycles) per year.
pub fn year_days(seed: u64) -> f64 {
    8.0 + unit(seed, 0x5945_4152) * 16.0
}

pub fn latitude(seed: u64, dir: DVec3) -> f64 {
    dir.normalize_or_zero().dot(pole(seed)).clamp(-1.0, 1.0).asin()
}

/// Year phase 0..1 → solar declination (radians) for four-season worlds.
pub fn declination(seed: u64, day: f64) -> f64 {
    if seasons(seed) != 4 {
        return 0.0;
    }
    obliquity(seed) * (TAU * day / year_days(seed)).sin()
}

pub fn season_name(seed: u64, dir: DVec3, day: f64) -> &'static str {
    let phase = (day / year_days(seed)).rem_euclid(1.0);
    let north = latitude(seed, dir) >= 0.0;
    match seasons(seed) {
        0 => "sem estações",
        2 => {
            if phase < 0.5 { "estação úmida" } else { "estação seca" }
        }
        _ => {
            let q = ((phase * 4.0) as usize + if north { 0 } else { 2 }) % 4;
            ["primavera", "verão", "outono", "inverno"][q]
        }
    }
}

/// Mean annual temperature offset (K) from the planet average: hot equator,
/// cold poles (the sphere mean of sin² is 1/3, so the average is kept), plus
/// an altitude lapse.
pub fn mean_offset(seed: u64, dir: DVec3, altitude_m: f64) -> f64 {
    if !on(seed, Feature::Climate) {
        return 0.0;
    }
    if twilight::locked(seed) {
        let base = super::formation::temperature(seed).unwrap_or(287.0);
        return twilight::air_k(seed, dir) - base - altitude_m.max(0.0) * 0.0055;
    }
    let s = latitude(seed, dir).sin();
    let spread = 26.0 + obliquity(seed) * 10.0;
    spread * (1.0 / 3.0 - s * s) * 1.5 - altitude_m.max(0.0) * 0.0055
}

/// Seasonal swing (K) at this place and day.
pub fn seasonal_offset(seed: u64, dir: DVec3, day: f64) -> f64 {
    let phase = TAU * day / year_days(seed);
    match seasons(seed) {
        4 => 22.0 * obliquity(seed) / 0.8 * latitude(seed, dir).sin() * phase.sin() * 1.6,
        2 => 3.0 * phase.cos(),
        _ => 0.0,
    }
}

/// Air temperature the player feels at `pos` (planet-centred metres) on
/// game day `day`: planet mean + latitude/altitude + season, plus the heat
/// or cold of an extreme-danger zone. v9 worlds get `base_k` back unchanged.
pub fn ambient_k(seed: u64, base_k: f64, pos: DVec3, radius: f64, day: f64) -> f64 {
    if !on(seed, Feature::Climate) || pos.length() < 1.0 {
        return base_k;
    }
    let dir = pos.normalize();
    let altitude = pos.length() - radius;
    let mut k = base_k + mean_offset(seed, dir, altitude) + seasonal_offset(seed, dir, day);
    if let Some(z) = super::anomalies::zone_at(seed, radius, pos) {
        let i = z.intensity(pos) * f64::from(z.severity);
        k += match z.hazard {
            super::anomalies::Hazard::Heat => 45.0 * i,
            super::anomalies::Hazard::Cold => -45.0 * i,
            _ => 0.0,
        };
    }
    k.max(3.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Belt {
    Trade,
    Westerlies,
    Polar,
    /// From the night side to the star, on worlds locked by the tide.
    Dusk,
}

impl Belt {
    pub const fn label(self) -> &'static str {
        match self {
            Belt::Trade => "alísios",
            Belt::Westerlies => "ventos de oeste",
            Belt::Polar => "lestes polares",
            Belt::Dusk => "da noite para o dia",
        }
    }
}

pub fn belt(seed: u64, dir: DVec3) -> Belt {
    if twilight::locked(seed) {
        return Belt::Dusk;
    }
    let lat = latitude(seed, dir).abs();
    if lat < PI / 6.0 {
        Belt::Trade
    } else if lat < PI / 3.0 {
        Belt::Westerlies
    } else {
        Belt::Polar
    }
}

/// Prevailing wind as a tangent unit vector (blows toward).
pub fn wind(seed: u64, dir: DVec3, day: f64) -> DVec3 {
    let up = dir.normalize_or_zero();
    let pole = pole(seed);
    let east = pole.cross(up).normalize_or_zero();
    let north = up.cross(east);
    let hemi = latitude(seed, dir).signum();
    let mut w = match belt(seed, dir) {
        Belt::Trade => -east - north * hemi * 0.35,
        Belt::Westerlies => east + north * hemi * 0.25,
        Belt::Polar => -east - north * hemi * 0.2,
        Belt::Dusk => return twilight::wind(seed, up),
    };
    // Monsoon: on seasonal worlds the trades reverse half the year.
    if seasons(seed) > 0 && belt(seed, dir) == Belt::Trade && (TAU * day / year_days(seed)).sin() > 0.3 {
        w = -w;
    }
    w.normalize_or_zero()
}

/// Moisture 0..1 before rain shadow: wet equator (ITCZ), dry ~30°, wetter
/// mid-latitudes, dry poles; seas and noise add regional variety.
pub fn base_humidity(seed: u64, dir: DVec3, wet_world: bool) -> f64 {
    if twilight::locked(seed) {
        return twilight::humidity(seed, dir);
    }
    let lat = latitude(seed, dir).abs();
    let zonal = 0.55 + 0.35 * (lat * 6.0).cos() * (1.0 - lat / (PI / 2.0)) - lat * 0.18;
    let sea = if wet_world { 0.15 } else { -0.2 };
    (zonal + sea + noise(seed, 0x4855_4d49, dir * 1000.0, 1.0 / 260.0) * 0.18).clamp(0.0, 1.0)
}

/// Rain shadow: compare ground height here with the ground the wind crossed
/// (`height` gives metres above datum for a unit direction).
pub fn humidity(seed: u64, dir: DVec3, wet_world: bool, radius: f64, height: impl Fn(DVec3) -> f64) -> f64 {
    let base = base_humidity(seed, dir, wet_world);
    if !on(seed, Feature::Climate) {
        return base;
    }
    let w = wind(seed, dir, 0.0);
    let here = height(dir);
    let upwind = (1..=3)
        .map(|k| height((dir - w * (k as f64 * 1500.0 / radius)).normalize()))
        .fold(f64::MIN, f64::max);
    let windward = (here - upwind).max(0.0) / 120.0;
    let leeward = (upwind - here - 30.0).max(0.0) / 140.0;
    (base + windward * 0.25 - leeward * 0.55).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precip {
    Rain,
    Snow,
    Hail,
    Acid,
    Methane,
}

pub fn precipitation(class: u8, temperature_k: f64, stormy: bool) -> Precip {
    if matches!(class, 12 | 43 | 26 | 28) {
        Precip::Acid
    } else if temperature_k < 120.0 {
        Precip::Methane
    } else if temperature_k < 271.0 {
        Precip::Snow
    } else if stormy && temperature_k < 290.0 {
        Precip::Hail
    } else {
        Precip::Rain
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extreme {
    Hurricane,
    Tornado,
    Sandstorm,
    Electric,
    IceStorm,
    AcidDownpour,
}

impl Extreme {
    pub const fn label(self) -> &'static str {
        match self {
            Extreme::Hurricane => "Furacão",
            Extreme::Tornado => "Tornado",
            Extreme::Sandstorm => "Tempestade de areia",
            Extreme::Electric => "Tempestade elétrica",
            Extreme::IceStorm => "Tempestade de gelo",
            Extreme::AcidDownpour => "Chuva ácida torrencial",
        }
    }
    /// Existing weather the renderer and survival rules already understand.
    pub const fn weather(self) -> crate::simulation::environment::Weather {
        use crate::simulation::environment::Weather::*;
        match self {
            Extreme::Hurricane => Rain,
            Extreme::Tornado | Extreme::Electric => ElectricStorm,
            Extreme::Sandstorm => DustStorm,
            Extreme::IceStorm => CryoBlizzard,
            Extreme::AcidDownpour => AcidRain,
        }
    }
    /// Horizontal push on the player (m/s²) while it lasts.
    pub const fn wind_push(self) -> f64 {
        match self {
            Extreme::Hurricane => 3.5,
            Extreme::Tornado => 6.0,
            Extreme::Sandstorm => 2.0,
            Extreme::IceStorm => 1.5,
            _ => 0.0,
        }
    }
}

/// Extreme event over this region on this day, if any (~1 in 12 days).
pub fn extreme(seed: u64, class: u8, dir: DVec3, day: f64, temperature_k: f64, humidity: f64, airless: bool) -> Option<Extreme> {
    if airless || !on(seed, Feature::Climate) {
        return None;
    }
    let region = (dir * 6.0).floor();
    let slot = (day * 2.0).floor();
    let h = crate::core::seed::spatial_seed(seed, slot as u64 ^ 0x4558_5452, region.x as i64, region.y as i64, region.z as i64);
    if unit(h, 1) > 0.085 {
        return None;
    }
    let lat = latitude(seed, dir).abs();
    let ocean = super::planet_class::sea_of(class).is_some();
    Some(if matches!(class, 12 | 43) {
        Extreme::AcidDownpour
    } else if temperature_k < 255.0 {
        Extreme::IceStorm
    } else if humidity < 0.3 {
        Extreme::Sandstorm
    } else if ocean && lat < 0.5 && temperature_k > 290.0 {
        Extreme::Hurricane
    } else if unit(h, 2) < 0.4 && lat > 0.35 {
        Extreme::Tornado
    } else {
        Extreme::Electric
    })
}

/// 0 = arid, 1 = humid, cheap and terrain-safe (no height sampling).
pub fn aridity(seed: u64, dir: DVec3, wet_world: bool) -> f64 {
    1.0 - base_humidity(seed, dir, wet_world)
}

/// Mean annual temperature at a surface point (K).
pub fn mean_temperature(seed: u64, planet_k: f64, dir: DVec3, altitude_m: f64) -> f64 {
    planet_k + mean_offset(seed, dir, altitude_m)
}

/// Snowline factor 0..1 for terrain dressing.
pub fn frozen(seed: u64, planet_k: f64, dir: DVec3, altitude_m: f64) -> f64 {
    smooth(262.0, 250.0, mean_temperature(seed, planet_k, dir, altitude_m))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::formation::V10_MARKER;

    fn tilted() -> u64 {
        (0..10_000u64)
            .map(|i| V10_MARKER | (1 << 40) | (288 << 28) | i)
            .find(|s| seasons(*s) == 4 && obliquity(*s) > 0.4)
            .unwrap()
    }

    #[test]
    fn seasons_change_mean_temperature_on_tilted_worlds() {
        let seed = tilted();
        let north = (pole(seed) + DVec3::X * 0.8).normalize();
        let year = year_days(seed);
        let summer = seasonal_offset(seed, north, year * 0.25);
        let winter = seasonal_offset(seed, north, year * 0.75);
        assert!(summer - winter > 8.0, "{summer} {winter}");
        // Opposite hemisphere has the opposite season.
        let south = (-pole(seed) + DVec3::X * 0.8).normalize();
        assert!(seasonal_offset(seed, south, year * 0.25) < 0.0);
        assert_ne!(season_name(seed, north, year * 0.3), season_name(seed, south, year * 0.3));
    }

    #[test]
    fn ambient_temperature_follows_latitude_and_leaves_v9_alone() {
        let seed = tilted();
        let r = 2_000_000.0;
        let axis = pole(seed);
        let equator = axis.any_orthonormal_vector() * r;
        assert!(ambient_k(seed, 280.0, equator, r, 0.0) > ambient_k(seed, 280.0, axis * r, r, 0.0));
        assert_eq!(ambient_k(288 << 28, 280.0, equator, r, 3.0), 280.0);
    }

    #[test]
    fn poles_are_colder_than_the_equator() {
        let seed = tilted();
        let eq = pole(seed).cross(DVec3::X).normalize();
        assert!(mean_offset(seed, eq, 0.0) > mean_offset(seed, pole(seed), 0.0) + 20.0);
    }

    #[test]
    fn rain_shadow_dries_the_leeward_slope() {
        let seed = tilted();
        let r = 1_000_000.0;
        let dir = pole(seed).cross(DVec3::X).normalize();
        let w = wind(seed, dir, 0.0);
        // A ridge 3 km upwind of the leeward point, 3 km downwind of the windward one.
        let ridge = (dir - w * (1500.0 / r)).normalize();
        let height = |d: DVec3| 400.0 * (-(d.distance(ridge) * r / 900.0).powi(2)).exp();
        let lee = humidity(seed, dir, true, r, height);
        let windward_point = (ridge - w * (300.0 / r)).normalize();
        let wet = humidity(seed, windward_point, true, r, height);
        assert!(wet > lee + 0.2, "windward {wet} leeward {lee}");
    }
}
