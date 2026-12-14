//! Home comforts: a lit, roofed shelter with a bed or hearth heals slowly,
//! stairs make seats, and tame animals can be petted.
use super::*;

/// Half-width (m) of the box searched for light, bed and hearth.
const REACH: i32 = 3;
const RECHECK_S: f64 = 1.0;
const PET_COOLDOWN_S: f64 = 30.0;

impl Game {
    pub(super) fn tick_cozy(&mut self, dt: f64, stream: &ChunkStreamer) {
        for tame in &mut self.livestock {
            tame.petted_in = (tame.petted_in - dt).max(0.0);
        }
        self.cozy_timer -= dt;
        if self.cozy_timer <= 0.0 {
            self.cozy_timer = RECHECK_S;
            let was = self.cozy;
            self.cozy = self.mode == Mode::Foot && self.shelter_is_cozy(stream);
            if self.cozy && !was {
                self.vesper.announce(
                    "cozy_home",
                    crate::vesper::Mood::Info,
                    "Abrigo aconchegante: teto, luz e cama ou fogo por perto. Aqui o corpo se recupera devagar.",
                );
            }
        }
        if self.inventory.creative || self.mode != Mode::Foot {
            return;
        }
        if self.cozy {
            self.health = (self.health + dt * 0.35).min(100.0);
            self.stamina = (self.stamina + dt * 10.0).min(100.0);
        }
        if self.seated.is_some() {
            self.stamina = (self.stamina + dt * 20.0).min(100.0);
        }
    }

    fn shelter_is_cozy(&self, stream: &ChunkStreamer) -> bool {
        let up = self.astronaut.normalize_or_zero();
        let (a, b) = up.any_orthonormal_pair();
        let radius = self.planet.radius_m;
        let at = |p: DVec3| stream.voxel_at(p, &self.generator, radius);
        let roofed = (2..=6).any(|h| at(self.astronaut + up * (f64::from(h) + 0.5)).is_solid());
        if !roofed {
            return false;
        }
        let (mut light, mut hearth) = (false, false);
        for i in -REACH..=REACH {
            for j in -REACH..=REACH {
                for k in -1..=3 {
                    let v = at(self.astronaut + a * f64::from(i) + b * f64::from(j) + up * (f64::from(k) + 0.5));
                    light |= v.emission() > 0;
                    hearth |= matches!(v.id, crate::voxel::block::BED | crate::voxel::block::FURNACE);
                }
            }
        }
        let home_bed = self.bed_spawn.is_some_and(|(seed, p)| {
            seed == self.planet.seed && DVec3::from_array(p).distance(self.astronaut) < 8.0
        });
        light && (hearth || home_bed)
    }

    /// Right click with an empty hand on stairs: sit on the lower step.
    pub fn sit_on(&mut self, cell: crate::voxel::interaction::Cell, chunks: &ChunkStreamer) {
        if self.mode != Mode::Foot || self.enemies.near(self.astronaut) {
            return;
        }
        let center = cell.center(chunks.grid);
        if center.distance(self.astronaut) > 3.0 {
            return;
        }
        self.seated = Some(center.to_array());
        self.astronaut = center;
        self.foot_velocity = DVec3::ZERO;
        self.vertical_speed = 0.0;
        self.chat.print("Sentado. Qualquer tecla de movimento levanta.".to_owned());
    }

    /// While seated: hold the seat; moving or jumping stands up on the step.
    /// Returns true when the frame's foot movement should be skipped.
    pub(super) fn hold_seat(&mut self, moving: bool) -> bool {
        let Some(seat) = self.seated else {
            return false;
        };
        let seat = DVec3::from_array(seat);
        if moving || self.input.up || self.mode != Mode::Foot {
            self.seated = None;
            self.astronaut = seat + seat.normalize_or_zero() * 0.55;
            return false;
        }
        self.astronaut = seat;
        self.foot_velocity = DVec3::ZERO;
        self.vertical_speed = 0.0;
        self.grounded = true;
        true
    }

    /// F with an empty hand beside a tame adult: affection shortens its
    /// product wait a little, at most every 30 s.
    pub(super) fn pet_animal(&mut self, i: usize) -> bool {
        let tame = &mut self.livestock[i];
        if tame.petted_in > 0.0 {
            self.chat.print("♥ Já recebeu carinho há pouco.".to_owned());
            return true;
        }
        tame.petted_in = PET_COOLDOWN_S;
        tame.product_in *= 0.7;
        let at = tame.animal.position + self.astronaut.normalize_or_zero() * 0.9;
        if self.feedback_bursts.len() < 32 {
            self.feedback_bursts.push((at, [0.98, 0.45, 0.62]));
        }
        self.progress.xp += 1;
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.chat.print("♥ Carinho! O animal fica mais tranquilo e produz um pouco antes.".to_owned());
        true
    }
}
