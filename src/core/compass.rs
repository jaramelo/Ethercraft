//! One compass for the whole game: strip, maps, forecasts and arrows.
//!
//! The scene is drawn with the axes (east, up, north) of `surface_axes` taken
//! as a right-handed frame, which they are not, so what the player sees is the
//! mirror image of the planet's coordinates. Every instrument has to say left
//! and right as seen on the screen: facing north, east is on the right hand,
//! and the star rises there.
use glam::DVec3;

const POINTS: [&str; 8] = ["norte", "nordeste", "leste", "sudeste", "sul", "sudoeste", "oeste", "noroeste"];

/// (east, north) on the ground at `up`, as the player sees them.
pub fn axes(up: DVec3) -> (DVec3, DVec3) {
    // Right on the pole itself every way is south: any answer will do there.
    let pole = if up.x.hypot(up.z) < 1e-9 { DVec3::X } else { DVec3::NEG_Y };
    let north = (pole - up * pole.dot(up)).normalize_or_zero();
    (up.cross(north).normalize_or_zero(), north)
}

/// The hand on the right of someone facing `forward` on the screen.
pub fn right_of(forward: DVec3, up: DVec3) -> DVec3 {
    up.cross(forward).normalize_or_zero()
}

/// Name of the compass point toward which `way` goes from `at`.
pub fn point(at: DVec3, way: DVec3) -> &'static str {
    let (east, north) = axes(at.normalize_or_zero());
    let turn = way.dot(east).atan2(way.dot(north)).to_degrees().rem_euclid(360.0);
    POINTS[(turn / 45.0).round() as usize % 8]
}

/// Latitude and longitude in degrees, north and east positive.
pub fn latitude_longitude(at: DVec3) -> (f64, f64) {
    let d = at.normalize_or_zero();
    ((-d.y).clamp(-1.0, 1.0).asin().to_degrees(), (-d.z).atan2(d.x).to_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Vec3};

    /// The camera of the renderer (`viewport_frame`), looking level along `forward`.
    fn screen_x(at: DVec3, from: DVec3, forward: DVec3) -> f32 {
        let up = from.normalize();
        let (e, n) = crate::game::surface_axes(up);
        let local = |v: DVec3| Vec3::new(v.dot(e) as f32, v.dot(up) as f32, v.dot(n) as f32);
        let look = Mat4::perspective_rh(1.2, 1.6, 0.05, 1000.0) * Mat4::look_at_rh(Vec3::ZERO, local(forward), Vec3::Y);
        let clip = look * local(at - from).extend(1.0);
        clip.x / clip.w
    }

    #[test]
    fn east_is_on_the_right_of_the_screen_when_facing_north_everywhere() {
        for d in [DVec3::Y, DVec3::X, DVec3::new(0.3, 0.7, -0.4), DVec3::new(-0.6, -0.2, 0.7), DVec3::new(0.1, 0.99, 0.0), DVec3::new(0.01, 0.0, 1.0)] {
            let from = d.normalize() * 6.0e5;
            let up = from.normalize();
            let (east, north) = axes(up);
            assert!(screen_x(from + north * 20.0 + east * 5.0, from, north) > 0.1, "at {d}");
            assert!(right_of(north, up).distance(east) < 1e-9);
        }
    }

    #[test]
    fn the_star_rises_in_the_east_and_sets_in_the_west() {
        let planet = crate::universe::planet::Planet::generate(72, 0);
        let game = crate::game::Game::new(planet, 17);
        let mut sky = game.environment;
        let here = DVec3::new(1.0, 0.1, 0.2).normalize() * 6.0e5;
        let (east, _) = axes(here.normalize());
        let day = sky.day_period_s();
        let (mut rises, mut sets) = (0, 0);
        for i in 0..200 {
            sky.time_s = day * f64::from(i) / 200.0;
            let was = sky.sun_elevation(here.to_array());
            let side = sky.sun_direction().dot(east);
            sky.time_s += day / 200.0;
            let is = sky.sun_elevation(here.to_array());
            if was < 0.0 && is >= 0.0 {
                rises += 1;
                assert!(side > 0.5, "rises on the west: {side}");
            }
            if was > 0.0 && is <= 0.0 {
                sets += 1;
                assert!(side < -0.5, "sets on the east: {side}");
            }
        }
        assert_eq!((rises, sets), (1, 1));
    }

    /// North used to be another point inside the polar caps: the needle leapt
    /// at their edge.
    #[test]
    fn the_needle_never_leaps_on_a_way_past_the_pole() {
        let up = |a: f64| DVec3::new(0.02, a.cos(), a.sin()).normalize();
        let mut last = axes(up(-0.5)).1;
        for i in -4999..5000 {
            let north = axes(up(f64::from(i) * 1e-4)).1;
            assert!(north.dot(last) > 0.9999, "leap at step {i}");
            last = north;
        }
        for d in [DVec3::new(0.1, 0.99, 0.0), DVec3::new(0.0, -0.995, 0.1)] {
            let at = d.normalize() * 6.0e6;
            assert!(latitude_longitude(at + axes(at.normalize()).1 * 1000.0).0 > latitude_longitude(at).0);
        }
    }

    #[test]
    fn names_and_coordinates_follow_the_same_axes() {
        let at = DVec3::new(0.8, -0.3, 0.4) * 6.0e5;
        let (east, north) = axes(at.normalize());
        assert_eq!((point(at, north), point(at, east), point(at, -north), point(at, north - east)), ("norte", "leste", "sul", "noroeste"));
        let (lat, lon) = latitude_longitude(at);
        let (up_lat, _) = latitude_longitude(at + north * 1000.0);
        let (_, right_lon) = latitude_longitude(at + east * 1000.0);
        assert!(up_lat > lat && right_lon > lon);
    }
}
