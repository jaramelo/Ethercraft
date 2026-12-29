//! Tides of the air: the star and the gas giant that a moon goes round pull on
//! the air as they do on a sea. Pressure rises under them (and on the far side)
//! and falls in between, twice a day, and the air runs after the bulge: a wind
//! that wakes at each turn of the tide and dies at its top and bottom. Star and
//! giant in line pull together. Nothing is stored: a place and an hour always
//! give the same.
use super::v10::unit;
use glam::DVec3;

/// Pull of the star, and of a gas giant seen from its moon at rest distance.
pub const STAR: f64 = 0.28;
pub const GIANT: f64 = 1.0;
/// Share of the pressure that a pull of one moves.
const PRESS: f64 = 0.05;
/// From here on the wind is strong: birds ride it, insects take cover.
pub const STRONG: f64 = 0.8;
/// Below this pull the wind no longer dies faster than the pull does.
const BREEZE: f64 = 0.6;
const GALE: f64 = 1.4;

/// The air at one place and hour.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tide {
    /// Change of the pressure, as a share of its mean.
    pub press: f64,
    /// Where the wind blows to; its length is its strength, 1 for a gale.
    pub wind: DVec3,
}

/// Each world answers a little more or less.
pub fn answer(seed: u64) -> f64 {
    0.85 + unit(seed, 0x4149_5254) * 0.3
}

/// Pull of a giant by its apparent radius against the one at rest distance.
pub fn swollen(ratio: f64) -> f64 {
    GIANT * ratio.powi(3).clamp(0.5, 1.6)
}

/// Sum of the pulls (direction and strength) over a place.
pub fn tide(at: DVec3, pulls: &[(DVec3, f64)]) -> Tide {
    let up = at.normalize_or_zero();
    let mut t = pulls.iter().fold(Tide::default(), |t, (to, pull)| {
        let c = up.dot(*to);
        // The horizontal pull is strongest half way up the sky.
        Tide { press: t.press + PRESS * pull * (1.5 * c * c - 0.5), wind: t.wind + (*to - up * c) * 2.0 * c * *pull }
    });
    // It grows faster than the pull: with star and giant at odds, days go by
    // without a strong wind; with both in line it is a gale.
    t.wind = (t.wind * t.wind.length().max(BREEZE)).clamp_length_max(GALE);
    t
}

/// How much closer an animal feels somebody whose smell the wind brings: above
/// one downwind of the person, below one upwind. `to` goes from the person to
/// the animal.
pub fn scent(wind: DVec3, to: DVec3) -> f64 {
    let strength = wind.length().min(1.2);
    let along = wind.normalize_or_zero().dot(to.normalize_or_zero());
    if along > 0.0 { 1.0 + 0.8 * strength * along } else { 1.0 + 0.45 * strength * along }
}

/// Eight points of the compass, for where a wind comes from or goes to.
pub fn point(at: DVec3, way: DVec3) -> &'static str {
    const POINTS: [&str; 8] = ["norte", "nordeste", "leste", "sudeste", "sul", "sudoeste", "oeste", "noroeste"];
    let (east, north) = super::v10::frame(at.normalize_or_zero());
    let turn = way.dot(east).atan2(way.dot(north)).to_degrees().rem_euclid(360.0);
    POINTS[(turn / 45.0).round() as usize % 8]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(degrees: f64) -> DVec3 {
        let a = degrees.to_radians();
        DVec3::new(a.sin(), a.cos(), 0.0)
    }

    #[test]
    fn pressure_peaks_twice_a_turn_and_the_wind_blows_between() {
        let here = |deg: f64| tide(DVec3::Y * 5e5, &[(at(deg), GIANT)]);
        // Overhead and underfoot: high and still. At the horizon: low and still.
        for (deg, high) in [(0.0, true), (90.0, false), (180.0, true), (270.0, false)] {
            let t = here(deg);
            assert!(t.wind.length() < 1e-9 && (t.press > 0.0) == high, "{deg} {t:?}");
        }
        for deg in [45.0, 135.0, 225.0, 315.0] {
            let t = here(deg);
            assert!((t.wind.length() - 1.0).abs() < 1e-9 && t.wind.y.abs() < 1e-9);
        }
        // It runs after the bulge: towards the giant while that is up, towards
        // the far side once it has set.
        assert!(here(45.0).wind.x > 0.9 && here(135.0).wind.x < -0.9);
    }

    #[test]
    fn star_and_giant_in_line_pull_together() {
        let peak = |star: f64| (0..360).map(|d| tide(DVec3::Y, &[(at(f64::from(d)), GIANT), (at(f64::from(d) + star), STAR)]).wind.length()).fold(0.0, f64::max);
        assert!((peak(0.0) - GALE).abs() < 0.01 && peak(90.0) < STRONG - 0.1, "{} {}", peak(0.0), peak(90.0));
        assert!(STAR * 1.15 < STRONG, "a planet without a giant knows only breezes");
    }

    #[test]
    fn smell_travels_with_the_wind_and_still_air_changes_nothing() {
        let wind = DVec3::X * 0.8;
        assert!(scent(wind, DVec3::X) > 1.6 && scent(wind, -DVec3::X) < 0.75);
        assert!((scent(wind, DVec3::Z) - 1.0).abs() < 1e-9 && scent(DVec3::ZERO, DVec3::X) == 1.0);
    }
}
