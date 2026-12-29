//! Sounds no asset pack provides, generated at runtime: alien ambience beds
//! and short plant and machine effects. Everything is deterministic noise and
//! oscillators, so it carries no third-party license.
use rodio::Source;
use std::time::Duration;

pub const RATE: u32 = 22_050;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gen {
    /// Howling, thin air over ice.
    Blizzard,
    /// Deep ground rumble with lava crackle.
    Volcano,
    /// Slow bubbling of liquid hydrocarbons.
    Methane,
    /// Sparse detector clicks over a faint hiss.
    Radiation,
    /// Resonant groan of metal plains.
    Metal,
    /// Heavy, pressurised air.
    Pressure,
    /// The almost-nothing heard through a suit in vacuum.
    Vacuum,
    /// Leaves and fibers tearing when harvested (one shot).
    PlantSnap,
    /// Soft swell of a crop growing (one shot).
    CropGrow,
    /// Relay click of a switch (one shot).
    Click,
    /// Energy weapon discharge (one shot).
    Blaster,
    /// A musical note: instrument (0 flute, 1 drum, 2 lyre) and semitones
    /// above A3 (one shot).
    Note(u8, u8),
    /// One breath of wind over a stone pipe; its note in tenths of a hertz.
    Drone(u16),
    /// A struck tuning fork; its note in tenths of a hertz.
    Fork(u16),
}

impl Gen {
    fn seconds(self) -> Option<f32> {
        match self {
            Self::PlantSnap => Some(0.22),
            Self::CropGrow => Some(0.7),
            Self::Click => Some(0.05),
            Self::Blaster => Some(0.28),
            Self::Note(1, _) => Some(0.45),
            Self::Note(2, _) => Some(1.3),
            Self::Note(_, _) => Some(0.9),
            Self::Drone(_) => Some(4.6),
            Self::Fork(_) => Some(2.2),
            _ => None,
        }
    }
}

pub struct Synth {
    kind: Gen,
    n: u64,
    rng: u32,
    low: f32,
    deep: f32,
    click: f32,
}

impl Synth {
    pub fn new(kind: Gen, seed: u32) -> Self {
        Self {
            kind,
            n: 0,
            rng: seed | 1,
            low: 0.0,
            deep: 0.0,
            click: 0.0,
        }
    }

    fn noise(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    fn chance(&mut self, p: f32) -> bool {
        (self.noise() + 1.0) * 0.5 < p
    }

    fn step(&mut self, t: f32) -> f32 {
        use std::f32::consts::TAU;
        let white = self.noise();
        self.low += (white - self.low) * 0.06;
        self.deep += (white - self.deep) * 0.006;
        let swell = |rate: f32, phase: f32| (t * rate + phase).sin() * 0.5 + 0.5;
        match self.kind {
            Gen::Blizzard => {
                let gust = 0.35 + swell(0.23, 0.0) * 0.65;
                let howl = (TAU * (340.0 + swell(0.31, 1.0) * 220.0) * t).sin();
                self.low * gust * 1.6 + howl * 0.05 * gust * gust
            }
            Gen::Volcano => {
                if self.chance(0.0009) {
                    self.click = 0.9;
                }
                self.click *= 0.96;
                self.deep * 7.5 * (0.7 + swell(0.17, 2.0) * 0.3) + white * self.click * 0.5
            }
            Gen::Methane => {
                if self.chance(0.0012) {
                    self.click = 1.0;
                }
                self.click *= 0.9994;
                let pitch = 120.0 + (1.0 - self.click) * 340.0;
                (TAU * pitch * t).sin() * self.click * self.click * 0.5 + self.deep * 2.2
            }
            Gen::Radiation => {
                if self.chance(0.0016) {
                    self.click = 1.0;
                }
                self.click *= 0.82;
                white * self.click * 0.9 + self.low * 0.08
            }
            Gen::Metal => {
                let beat = 0.5 + swell(0.11, 0.5) * 0.5;
                ((TAU * 62.0 * t).sin()
                    + (TAU * 93.3 * t).sin() * 0.6
                    + (TAU * 187.0 * t).sin() * 0.2)
                    * 0.16
                    * beat
                    + self.deep * 1.5
            }
            Gen::Pressure => self.deep * 6.0 * (0.8 + swell(0.09, 0.0) * 0.2) + self.low * 0.25,
            Gen::Vacuum => (TAU * 48.0 * t).sin() * 0.05 + self.deep * 0.7,
            Gen::PlantSnap => white * (1.0 - t / 0.22).max(0.0).powi(3) * 0.8,
            Gen::CropGrow => {
                let envelope = (t / 0.7 * std::f32::consts::PI).sin().max(0.0);
                ((TAU * (260.0 + t * 240.0) * t).sin() * 0.3 + self.low * 0.4) * envelope
            }
            Gen::Click => (TAU * 2200.0 * t).sin() * (1.0 - t / 0.05).max(0.0),
            Gen::Blaster => {
                let tail = (1.0 - t / 0.28).max(0.0);
                (TAU * (1500.0 - t * 4600.0).max(90.0) * t).sin() * tail * tail * 0.8
            }
            Gen::Drone(tenths) => {
                let f = f32::from(tenths) / 10.0;
                let env = (t / 4.6 * std::f32::consts::PI).sin().max(0.0);
                let pipe = overtones(f, t, |_| 1.0);
                (pipe + self.low * 0.35) * env * env * 0.8
            }
            Gen::Fork(tenths) => {
                let f = f32::from(tenths) / 10.0;
                let ring = overtones(f, t, |k| (-t * (0.8 + k * 0.15)).exp());
                ring * (t / 0.01).min(1.0) * (1.0 - t / 2.2).max(0.0)
            }
            Gen::Note(instrument, semitone) => {
                let f = 220.0 * 2.0_f32.powf(f32::from(semitone) / 12.0);
                match instrument {
                    // Bone flute: soft attack, breathy sine with a little vibrato.
                    0 => {
                        let env = (t / 0.05).min(1.0) * (1.0 - t / 0.9).max(0.0);
                        let vib = (TAU * 5.5 * t).sin() * 0.004;
                        ((TAU * f * 2.0 * t * (1.0 + vib)).sin() * 0.55 + self.low * 0.35) * env * 0.6
                    }
                    // Skin drum: a falling low thump plus a short slap.
                    1 => {
                        let env = (-t * 9.0).exp();
                        let pitch = f * 0.35 * (1.0 + (-t * 30.0).exp());
                        ((TAU * pitch * t).sin() * 0.9 + self.noise() * (-t * 60.0).exp() * 0.4) * env
                    }
                    // Copper lyre: plucked string, bright harmonics fading.
                    _ => {
                        let env = (-t * 3.2).exp() * (t / 0.004).min(1.0);
                        let s = (TAU * f * t).sin() + (TAU * f * 2.0 * t).sin() * 0.45 * (-t * 5.0).exp() + (TAU * f * 3.0 * t).sin() * 0.2 * (-t * 8.0).exp();
                        s * env * 0.45
                    }
                }
            }
        }
    }
}

impl Iterator for Synth {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let t = self.n as f32 / RATE as f32;
        if self.kind.seconds().is_some_and(|end| t >= end) {
            return None;
        }
        self.n += 1;
        let t_wrapped = (self.n % (RATE as u64 * 3600)) as f32 / RATE as f32;
        Some(self.step(t_wrapped).clamp(-1.0, 1.0))
    }
}

impl Source for Synth {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        1
    }
    fn sample_rate(&self) -> u32 {
        RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        self.kind.seconds().map(Duration::from_secs_f32)
    }
}

/// A low note told by its overtones, strongest around 80 Hz: the lowest are
/// felt more than heard, and small speakers lose them.
fn overtones(f: f32, t: f32, fade: impl Fn(f32) -> f32) -> f32 {
    let (mut sum, mut all) = (0.0, 0.0);
    for k in 1..=12 {
        let k = k as f32;
        let x = k * f / 80.0;
        let a = x / (1.0 + x * x * x);
        sum += (std::f32::consts::TAU * f * k * t).sin() * a * fade(k);
        all += a;
    }
    sum / all.max(0.01) * 1.6
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Gen; 13] = [
        Gen::Blizzard,
        Gen::Volcano,
        Gen::Methane,
        Gen::Radiation,
        Gen::Metal,
        Gen::Pressure,
        Gen::Vacuum,
        Gen::PlantSnap,
        Gen::CropGrow,
        Gen::Click,
        Gen::Blaster,
        Gen::Drone(280),
        Gen::Fork(280),
    ];

    #[test]
    fn every_generator_is_audible_bounded_and_deterministic() {
        for kind in ALL {
            let a: Vec<f32> = Synth::new(kind, 7).take(RATE as usize / 2).collect();
            let b: Vec<f32> = Synth::new(kind, 7).take(RATE as usize / 2).collect();
            assert_eq!(a, b, "{kind:?}");
            assert!(
                a.iter().all(|s| s.is_finite() && s.abs() <= 1.0),
                "{kind:?}"
            );
            let energy = a.iter().map(|s| s * s).sum::<f32>() / a.len() as f32;
            assert!(energy > 1e-6, "{kind:?} is silent");
        }
    }

    #[test]
    fn one_shots_end_and_ambience_does_not() {
        assert_eq!(
            Synth::new(Gen::Click, 1).count(),
            (0.05 * RATE as f32) as usize + 1
        );
        assert_eq!(Synth::new(Gen::Volcano, 1).take(100_000).count(), 100_000);
    }
}
