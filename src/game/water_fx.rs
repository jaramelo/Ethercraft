//! What water does when something moves in it: splashes, bubbles, wakes, the
//! lamp of a submarine, and the smoke and heat of the vents of the deep.
use super::{
    blast::{BUBBLE, SMOKE, VAPOUR},
    *,
};
use crate::{compendium::Terrain, universe::vents, voxel::cubesphere::Grid};

const FOAM: [f32; 3] = [0.90, 0.97, 1.0];

impl Game {
    pub(super) fn tick_bubbles(&mut self, dt: f64) {
        if self.mode != Mode::Foot {
            return;
        }
        let (feet, eye, up) = (self.feet(), self.eye_position(), self.astronaut.normalize());
        let speed = self.foot_velocity.length() + self.vertical_speed.abs();
        if self.swimming != self.wild.wet {
            self.wild.wet = self.swimming;
            // In or out, as hard as the fall.
            let hard = (self.vertical_speed.abs() * 0.5).clamp(1.5, 7.0);
            for _ in 0..(14.0 * hard) as u32 {
                let b = self.wild.ball();
                self.wild.spark(feet + up + b * 0.6, b * hard * 0.6 + up * hard * (0.5 + self.wild.roll()), 0.9, 0.0, 0.05, FOAM);
            }
            for _ in 0..12 {
                let b = self.wild.ball();
                self.wild.spark(feet + up + b, b * hard * 0.4 + up, 0.9, VAPOUR, 0.7, FOAM);
            }
        }
        if self.swimming {
            let under = self.eye_liquid.is_some();
            let rides = self.riding_vehicle().map(|r| r.1);
            let ahead = self.forward_direction();
            if rides == Some(Terrain::Deep) && under {
                self.wild.lights.push((eye + ahead * 9.0, [0.75, 0.93, 1.0], 7.0));
                self.wild.lights.push((eye + ahead * 24.0, [0.60, 0.85, 1.0], 12.0));
            }
            let rate = match rides {
                Some(Terrain::Deep) => 6.0 + speed * 8.0,
                _ if under => 1.5 + speed * 3.0,
                _ => speed * 9.0,
            };
            if self.wild.roll() < rate * dt {
                let b = self.wild.ball();
                let back = feet - ahead * if rides.is_some() { 1.8 } else { 0.5 } + up * 0.6;
                if under {
                    let size = 0.03 + self.wild.roll() as f32 * 0.08;
                    self.wild.spark(back + b * 0.4, up * 1.2 - ahead * 0.5 + b * 0.3, 2.6, BUBBLE, size, [0.75, 0.93, 1.0]);
                } else {
                    self.wild.spark(back + up * 0.5 + b * 0.5, b * 0.5 + up * 0.5, 1.3, VAPOUR, 0.55, FOAM);
                }
            }
        }
        self.tick_vents(dt);
    }

    fn tick_vents(&mut self, dt: f64) {
        let (radius, here) = (self.planet.radius_m, self.astronaut);
        let Some(f) = vents::near(&self.generator, radius, here, 140.0).into_iter().next() else { return };
        for m in f.mouths(Grid::new(radius)) {
            let d = m.distance(here);
            if d > 90.0 {
                continue;
            }
            let up = m.normalize();
            self.wild.lights.push((m, [1.0, 0.45, 0.15], 2.5));
            if self.wild.roll() < dt * 9.0 {
                let b = self.wild.ball();
                self.wild.spark(m + b * 0.4, up * 2.4 + b * 0.4, 4.5, SMOKE, 0.9, [0.05, 0.05, 0.06]);
            }
            if self.wild.roll() < dt * 4.0 {
                let b = self.wild.ball();
                self.wild.spark(m + b * 0.6, up * 1.6, 3.5, BUBBLE, 0.09, [0.85, 0.95, 1.0]);
            }
            // Water of 350 °C: nobody swims through the plume.
            let over = (here - m).dot(up);
            let side = (here - m - up * over).length();
            if (-1.0..9.0).contains(&over) && side < 2.2 {
                self.suffer(22.0 * dt, Some(0));
            }
        }
        if self.heard_colossi.insert(f.hash) && here.distance(f.mouths(Grid::new(radius)).next().expect("has chimneys")) < 90.0 {
            self.vesper.announce("vents", crate::vesper::Mood::Info, "Fontes hidrotermais: chaminés de enxofre, pirita e cobre. A água que sai passa de 350 °C; minere pela base.".to_owned());
        }
    }

    /// Creative: beside the nearest field of vents.
    pub fn visit_vents(&mut self) -> String {
        let radius = self.planet.radius_m;
        let Some(f) = vents::closest(&self.generator, radius, self.astronaut) else {
            return "Nenhuma fonte submarina neste mundo (só em universos v23 com mar).".into();
        };
        let m = f.mouths(Grid::new(radius)).next().expect("has chimneys");
        // From the side where the ground is lowest.
        let (e, n) = crate::universe::v10::frame(m.normalize());
        let land = |p: &DVec3| self.generator.surface_radius(to_core(p.normalize()), radius);
        let side = (0..12).map(|k| m + (e * (f64::from(k) * 0.5236).cos() + n * (f64::from(k) * 0.5236).sin()) * 16.0).min_by(|a, b| land(a).total_cmp(&land(b))).expect("twelve sides");
        self.astronaut = side.normalize() * (m.length() + 3.0).max(land(&side) + 3.0);
        self.foot_velocity = DVec3::ZERO;
        self.look_toward(m);
        format!("Fontes hidrotermais a {:.0} m de profundidade.", f.level - m.length())
    }
}
