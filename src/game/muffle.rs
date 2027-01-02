//! Walls between the ear and a sound: it comes through lower and duller.
use super::*;
use crate::audio::Sfx;

/// Metres between two looks along the way, and the longest way looked at.
const STEP_M: f64 = 0.5;
const LOOK_M: f64 = 40.0;
/// Left out at each end: the block stood on, the body that makes the sound.
const ENDS_M: f64 = 1.2;
/// What a metre of rock lets through, and what always gets through.
const PER_METRE: f64 = 0.78;
const LEAST: f64 = 0.25;

/// Volume that passes `wall_m` metres of wall, and whether it is dulled.
fn through(wall_m: f64) -> (f64, bool) {
    (PER_METRE.powf(wall_m).max(LEAST), wall_m >= STEP_M)
}

impl Game {
    /// The sounds of this frame as they reach the ear.
    pub fn heard(&mut self, chunks: &ChunkStreamer) -> Vec<Sfx> {
        let mut sounds = std::mem::take(&mut self.sounds);
        if self.mode != Mode::Foot {
            return sounds;
        }
        for sound in &mut sounds {
            if let Sfx::AnyAt(_, volume, _, dull, at) = sound {
                let (left, muffled) = through(self.wall_towards(*at, chunks));
                *volume *= left as f32;
                *dull |= muffled;
            }
        }
        sounds
    }

    /// Metres of opaque blocks on the straight way to `at`. Ground that is
    /// not loaded counts as open.
    fn wall_towards(&self, at: DVec3, s: &ChunkStreamer) -> f64 {
        let eye = self.eye_position();
        // From the middle of what makes it, not from under its feet.
        let way = at + at.normalize_or_zero() * 0.6 - eye;
        let far = (way.length() - ENDS_M).min(LOOK_M);
        let way = way.normalize_or_zero();
        let mut wall = 0.0;
        let mut d = 0.4;
        while d < far {
            let p = eye + way * d;
            if s.chunks.contains_key(&s.grid.cell(p).0) {
                let v = s.voxel_at(p, &self.generator, self.planet.radius_m);
                if v.is_solid() && !v.is_see_through() {
                    wall += STEP_M;
                }
            }
            d += STEP_M;
        }
        wall
    }
}
