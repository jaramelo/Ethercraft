//! Twenty original, license-clean relaxing ambient & acoustic compositions
//! synthesized in real time (`rodio::Source`, true stereo with lush Schroeder
//! hall reverb, warm low-pass filtering and 6 expressive instruments).
use rodio::Source;
use std::time::Duration;

pub const SAMPLE_RATE: u32 = 32_000;
pub const TRACK_COUNT: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timbre {
    FeltPiano,
    WarmPad,
    Harp,
    Celesta,
    ChoirOrgan,
    BowedStrings,
}

#[derive(Clone, Copy, Debug)]
pub struct TrackSpec {
    pub index: u8,
    pub title: &'static str,
    pub mood: &'static str,
    pub root_midi: u8,
    pub scale: &'static [i8],
    /// Four chord roots as scale-degree offsets (0-based) for lush 7th/9th voicings.
    pub progression: [u8; 4],
    pub bpm: f32,
    pub lead: Timbre,
    pub pad: Timbre,
    pub duration_s: f32,
    pub reverb_wet: f32,
}

const LYDIAN: &[i8] = &[0, 2, 4, 6, 7, 9, 11];
const MAJOR: &[i8] = &[0, 2, 4, 5, 7, 9, 11];
const DORIAN: &[i8] = &[0, 2, 3, 5, 7, 9, 10];
const AEOLIAN: &[i8] = &[0, 2, 3, 5, 7, 8, 10];
const MIXOLYDIAN: &[i8] = &[0, 2, 4, 5, 7, 9, 10];
const PENTATONIC: &[i8] = &[0, 2, 4, 7, 9, 12, 14];

pub const TRACKS: [TrackSpec; TRACK_COUNT] = [
    TrackSpec {
        index: 0,
        title: "01 · Alvorada em Lázaro-09",
        mood: "Espaço & Despertar",
        root_midi: 50, // D3
        scale: LYDIAN,
        progression: [0, 4, 1, 3],
        bpm: 52.0,
        lead: Timbre::FeltPiano,
        pad: Timbre::WarmPad,
        duration_s: 118.0,
        reverb_wet: 0.46,
    },
    TrackSpec {
        index: 1,
        title: "02 · Brisa nas Clareiras",
        mood: "Campos & Bosques",
        root_midi: 48, // C3
        scale: MAJOR,
        progression: [0, 5, 3, 4],
        bpm: 60.0,
        lead: Timbre::FeltPiano,
        pad: Timbre::Harp,
        duration_s: 112.0,
        reverb_wet: 0.36,
    },
    TrackSpec {
        index: 2,
        title: "03 · Pétalas Sob Dois Sóis",
        mood: "Bosques Floridos",
        root_midi: 53, // F3
        scale: LYDIAN,
        progression: [0, 1, 5, 4],
        bpm: 58.0,
        lead: Timbre::Harp,
        pad: Timbre::Celesta,
        duration_s: 110.0,
        reverb_wet: 0.42,
    },
    TrackSpec {
        index: 3,
        title: "04 · Deriva Relativística (0,92 c)",
        mood: "Cruzeiro Interestelar",
        root_midi: 51, // Eb3
        scale: LYDIAN,
        progression: [0, 3, 5, 4],
        bpm: 46.0,
        lead: Timbre::Celesta,
        pad: Timbre::WarmPad,
        duration_s: 132.0,
        reverb_wet: 0.54,
    },
    TrackSpec {
        index: 4,
        title: "05 · Marés Tranquilas",
        mood: "Costas & Recifes",
        root_midi: 55, // G3
        scale: MIXOLYDIAN,
        progression: [0, 6, 3, 4],
        bpm: 55.0,
        lead: Timbre::FeltPiano,
        pad: Timbre::WarmPad,
        duration_s: 116.0,
        reverb_wet: 0.44,
    },
    TrackSpec {
        index: 5,
        title: "06 · Fossa Bioluminescente",
        mood: "Oceano Profundo",
        root_midi: 52, // E3
        scale: DORIAN,
        progression: [0, 3, 1, 6],
        bpm: 48.0,
        lead: Timbre::Celesta,
        pad: Timbre::WarmPad,
        duration_s: 124.0,
        reverb_wet: 0.52,
    },
    TrackSpec {
        index: 6,
        title: "07 · Cristais na Penumbra",
        mood: "Subsolo & Geodos",
        root_midi: 57, // A3
        scale: AEOLIAN,
        progression: [0, 5, 2, 6],
        bpm: 50.0,
        lead: Timbre::Celesta,
        pad: Timbre::WarmPad,
        duration_s: 114.0,
        reverb_wet: 0.50,
    },
    TrackSpec {
        index: 7,
        title: "08 · Águas Subterrâneas",
        mood: "Cavernas & Grutas",
        root_midi: 50, // D3
        scale: DORIAN,
        progression: [0, 2, 5, 3],
        bpm: 54.0,
        lead: Timbre::Harp,
        pad: Timbre::FeltPiano,
        duration_s: 108.0,
        reverb_wet: 0.48,
    },
    TrackSpec {
        index: 8,
        title: "09 · Neve Sobre o Escudo Antigo",
        mood: "Tundra & Taiga",
        root_midi: 46, // Bb2
        scale: MAJOR,
        progression: [0, 3, 5, 4],
        bpm: 51.0,
        lead: Timbre::FeltPiano,
        pad: Timbre::BowedStrings,
        duration_s: 120.0,
        reverb_wet: 0.44,
    },
    TrackSpec {
        index: 9,
        title: "10 · Aurora Criogênica",
        mood: "Mundos Gelados",
        root_midi: 56, // Ab3
        scale: LYDIAN,
        progression: [0, 4, 5, 3],
        bpm: 47.0,
        lead: Timbre::Celesta,
        pad: Timbre::WarmPad,
        duration_s: 126.0,
        reverb_wet: 0.52,
    },
    TrackSpec {
        index: 10,
        title: "11 · Dunas ao Luar",
        mood: "Savana & Deserto",
        root_midi: 52, // E3
        scale: DORIAN,
        progression: [0, 6, 3, 0],
        bpm: 56.0,
        lead: Timbre::Harp,
        pad: Timbre::BowedStrings,
        duration_s: 112.0,
        reverb_wet: 0.40,
    },
    TrackSpec {
        index: 11,
        title: "12 · Oásis Termal",
        mood: "Piscinas Minerais",
        root_midi: 55, // G3
        scale: PENTATONIC,
        progression: [0, 2, 3, 1],
        bpm: 59.0,
        lead: Timbre::FeltPiano,
        pad: Timbre::Harp,
        duration_s: 106.0,
        reverb_wet: 0.38,
    },
    TrackSpec {
        index: 12,
        title: "13 · Cinzas Que Esfriam",
        mood: "Basalto & Bruma",
        root_midi: 49, // C#3
        scale: AEOLIAN,
        progression: [0, 5, 3, 6],
        bpm: 49.0,
        lead: Timbre::BowedStrings,
        pad: Timbre::WarmPad,
        duration_s: 118.0,
        reverb_wet: 0.46,
    },
    TrackSpec {
        index: 13,
        title: "14 · Cerne da Árvore Colossal",
        mood: "Dossel & Âmbar",
        root_midi: 57, // A3
        scale: MAJOR,
        progression: [0, 3, 5, 4],
        bpm: 58.0,
        lead: Timbre::Harp,
        pad: Timbre::ChoirOrgan,
        duration_s: 122.0,
        reverb_wet: 0.48,
    },
    TrackSpec {
        index: 14,
        title: "15 · Cúpulas do Exílio",
        mood: "Catedral Ortodoxa",
        root_midi: 50, // D3
        scale: DORIAN,
        progression: [0, 6, 2, 0],
        bpm: 45.0,
        lead: Timbre::ChoirOrgan,
        pad: Timbre::BowedStrings,
        duration_s: 128.0,
        reverb_wet: 0.58,
    },
    TrackSpec {
        index: 15,
        title: "16 · Luz na Rosácea",
        mood: "Catedral Gótica",
        root_midi: 53, // F3
        scale: LYDIAN,
        progression: [0, 5, 3, 4],
        bpm: 47.0,
        lead: Timbre::FeltPiano,
        pad: Timbre::ChoirOrgan,
        duration_s: 130.0,
        reverb_wet: 0.58,
    },
    TrackSpec {
        index: 16,
        title: "17 · Coral das Estrelas",
        mood: "Capela Reformada",
        root_midi: 48, // C3
        scale: MAJOR,
        progression: [0, 4, 5, 3],
        bpm: 53.0,
        lead: Timbre::ChoirOrgan,
        pad: Timbre::Harp,
        duration_s: 118.0,
        reverb_wet: 0.52,
    },
    TrackSpec {
        index: 17,
        title: "18 · Lareira dos Clados",
        mood: "Vilas Pós-Humanas",
        root_midi: 55, // G3
        scale: MIXOLYDIAN,
        progression: [0, 3, 6, 4],
        bpm: 64.0,
        lead: Timbre::Harp,
        pad: Timbre::FeltPiano,
        duration_s: 110.0,
        reverb_wet: 0.36,
    },
    TrackSpec {
        index: 18,
        title: "19 · Memórias Antes do Dilúvio",
        mood: "Relíquias & Noite",
        root_midi: 50, // D3
        scale: AEOLIAN,
        progression: [0, 5, 2, 4],
        bpm: 52.0,
        lead: Timbre::FeltPiano,
        pad: Timbre::BowedStrings,
        duration_s: 124.0,
        reverb_wet: 0.46,
    },
    TrackSpec {
        index: 19,
        title: "20 · O Chamado da Terra",
        mood: "Horizonte & Esperança",
        root_midi: 48, // C3
        scale: MAJOR,
        progression: [0, 4, 5, 3],
        bpm: 56.0,
        lead: Timbre::FeltPiano,
        pad: Timbre::WarmPad,
        duration_s: 138.0,
        reverb_wet: 0.50,
    },
];

fn midi_hz(midi: f32) -> f32 {
    440.0 * 2.0_f32.powf((midi - 69.0) / 12.0)
}

fn degree_midi(root: u8, scale: &[i8], degree: i32) -> f32 {
    let len = scale.len() as i32;
    let oct = degree.div_euclid(len);
    let idx = degree.rem_euclid(len) as usize;
    f32::from(root) + (oct * 12 + i32::from(scale[idx])) as f32
}

#[derive(Clone, Copy, Default)]
struct Voice {
    active: bool,
    freq: f32,
    phase: f32,
    age: f32,
    duration: f32,
    velocity: f32,
    pan: f32,
    timbre: Option<Timbre>,
    lp_state: f32,
}

impl Voice {
    fn sample(&mut self, dt: f32, noise: f32) -> (f32, f32) {
        let Some(timbre) = self.timbre.filter(|_| self.active) else {
            return (0.0, 0.0);
        };
        self.age += dt;
        if self.age >= self.duration {
            self.active = false;
            return (0.0, 0.0);
        }
        let t = self.age;
        let tau = std::f32::consts::TAU;
        let vib = match timbre {
            Timbre::ChoirOrgan | Timbre::BowedStrings => {
                (t * 4.6 * tau).sin() * 0.0028 * (t / 0.9).min(1.0)
            }
            Timbre::WarmPad => (t * 0.7 * tau).sin() * 0.0018,
            _ => 0.0,
        };
        self.phase = (self.phase + self.freq * (1.0 + vib) * dt).fract();
        let p = self.phase * tau;

        let (raw, cutoff) = match timbre {
            Timbre::FeltPiano => {
                let env = (t / 0.014).min(1.0)
                    * (-t * 1.15).exp()
                    * ((self.duration - t) / 0.25).clamp(0.0, 1.0);
                let hammer = noise * (-t * 42.0).exp() * 0.035;
                let s = p.sin() * 0.74
                    + (p * 2.0).sin() * 0.20 * (-t * 2.4).exp()
                    + (p * 3.0).sin() * 0.06 * (-t * 4.5).exp()
                    + hammer;
                (s * env, 0.14)
            }
            Timbre::Harp => {
                let env = (t / 0.008).min(1.0)
                    * (-t * 1.45).exp()
                    * ((self.duration - t) / 0.20).clamp(0.0, 1.0);
                let s = p.sin() * 0.66
                    + (p * 2.0).sin() * 0.24 * (-t * 2.6).exp()
                    + (p * 3.0).sin() * 0.10 * (-t * 4.2).exp()
                    + (p * 4.0).sin() * 0.04 * (-t * 6.0).exp();
                (s * env, 0.22)
            }
            Timbre::Celesta => {
                let env = (t / 0.016).min(1.0)
                    * (-t * 1.65).exp()
                    * ((self.duration - t) / 0.20).clamp(0.0, 1.0);
                let s = p.sin() * 0.78
                    + (p * 2.0).sin() * 0.16 * (-t * 2.8).exp()
                    + (p * 4.01).sin() * 0.06 * (-t * 5.2).exp();
                (s * env, 0.30)
            }
            Timbre::WarmPad => {
                let attack = (t / 2.2).clamp(0.0, 1.0);
                let release = ((self.duration - t) / 2.4).clamp(0.0, 1.0);
                let env = attack * attack * (3.0 - 2.0 * attack) * release;
                let det1 = (p + (t * 0.43 * tau).sin() * 0.35).sin();
                let det2 = (p - (t * 0.37 * tau).cos() * 0.35).sin();
                let sub = (p * 0.5).sin() * 0.38;
                let fifth = (p * 1.4983).sin() * 0.12;
                let breath = 0.07 + 0.04 * (t * 0.22 * tau).sin();
                ((det1 * 0.42 + det2 * 0.42 + sub + fifth) * env, breath)
            }
            Timbre::ChoirOrgan => {
                let attack = (t / 1.5).clamp(0.0, 1.0);
                let release = ((self.duration - t) / 1.8).clamp(0.0, 1.0);
                let env = attack * release;
                // Gentle pipe-flute & choir "ah/oo" harmonic balance
                let s = p.sin() * 0.56
                    + (p * 2.0).sin() * 0.26
                    + (p * 3.0).sin() * 0.11
                    + (p * 4.0).sin() * 0.05;
                (s * env, 0.12)
            }
            Timbre::BowedStrings => {
                let attack = (t / 1.4).clamp(0.0, 1.0);
                let release = ((self.duration - t) / 1.6).clamp(0.0, 1.0);
                let env = attack * release;
                let s = p.sin() * 0.54
                    + (p * 2.0).sin() * 0.25
                    + (p * 3.0).sin() * 0.13
                    + (p * 4.0).sin() * 0.06;
                (s * env, 0.13)
            }
        };

        self.lp_state += (raw - self.lp_state) * cutoff;
        let sig = self.lp_state * self.velocity;
        let angle = (self.pan.clamp(-1.0, 1.0) + 1.0) * 0.25 * std::f32::consts::PI;
        (sig * angle.cos(), sig * angle.sin())
    }
}

/// Lush stereo Schroeder hall/cathedral reverb (4 combs + 2 allpasses per channel).
struct StereoReverb {
    comb_l: [Vec<f32>; 4],
    comb_r: [Vec<f32>; 4],
    idx_l: [usize; 4],
    idx_r: [usize; 4],
    lp_l: [f32; 4],
    lp_r: [f32; 4],
    ap_l: [Vec<f32>; 2],
    ap_r: [Vec<f32>; 2],
    ap_idx_l: [usize; 2],
    ap_idx_r: [usize; 2],
}

impl StereoReverb {
    fn new() -> Self {
        let cl = [1116_usize, 1356, 1491, 1617];
        let cr = [1139_usize, 1379, 1514, 1640];
        let al = [225_usize, 556];
        let ar = [248_usize, 579];
        Self {
            comb_l: cl.map(|n| vec![0.0; n]),
            comb_r: cr.map(|n| vec![0.0; n]),
            idx_l: [0; 4],
            idx_r: [0; 4],
            lp_l: [0.0; 4],
            lp_r: [0.0; 4],
            ap_l: al.map(|n| vec![0.0; n]),
            ap_r: ar.map(|n| vec![0.0; n]),
            ap_idx_l: [0; 2],
            ap_idx_r: [0; 2],
        }
    }

    fn process(&mut self, in_l: f32, in_r: f32, wet: f32) -> (f32, f32) {
        let feedback = 0.84;
        let damp = 0.28;
        let mut out_l = 0.0;
        let mut out_r = 0.0;
        let mono = (in_l + in_r) * 0.25;
        for i in 0..4 {
            let dl = self.comb_l[i][self.idx_l[i]];
            self.lp_l[i] = dl * (1.0 - damp) + self.lp_l[i] * damp;
            self.comb_l[i][self.idx_l[i]] = mono + self.lp_l[i] * feedback;
            self.idx_l[i] = (self.idx_l[i] + 1) % self.comb_l[i].len();
            out_l += dl;

            let dr = self.comb_r[i][self.idx_r[i]];
            self.lp_r[i] = dr * (1.0 - damp) + self.lp_r[i] * damp;
            self.comb_r[i][self.idx_r[i]] = mono + self.lp_r[i] * feedback;
            self.idx_r[i] = (self.idx_r[i] + 1) % self.comb_r[i].len();
            out_r += dr;
        }
        for i in 0..2 {
            let bl = self.ap_l[i][self.ap_idx_l[i]];
            let nl = -out_l * 0.5 + bl;
            self.ap_l[i][self.ap_idx_l[i]] = out_l + bl * 0.5;
            self.ap_idx_l[i] = (self.ap_idx_l[i] + 1) % self.ap_l[i].len();
            out_l = nl;

            let br = self.ap_r[i][self.ap_idx_r[i]];
            let nr = -out_r * 0.5 + br;
            self.ap_r[i][self.ap_idx_r[i]] = out_r + br * 0.5;
            self.ap_idx_r[i] = (self.ap_idx_r[i] + 1) % self.ap_r[i].len();
            out_r = nr;
        }
        let dry = 1.0 - wet * 0.35;
        (in_l * dry + out_l * wet, in_r * dry + out_r * wet)
    }
}

pub struct RelaxingTrackSource {
    spec: TrackSpec,
    frame: u64,
    total_frames: u64,
    right_channel_next: bool,
    cached_right: f32,
    rng: u32,
    voices: [Voice; 10],
    next_voice: usize,
    next_chord_s: f32,
    next_note_s: f32,
    chord_step: usize,
    melody_deg: i32,
    reverb: StereoReverb,
}

impl RelaxingTrackSource {
    pub fn new(track_index: usize, seed: u32) -> Self {
        let spec = TRACKS[track_index % TRACK_COUNT];
        let total_frames = (spec.duration_s * SAMPLE_RATE as f32) as u64;
        Self {
            spec,
            frame: 0,
            total_frames,
            right_channel_next: false,
            cached_right: 0.0,
            rng: (seed ^ (track_index as u32 + 1).wrapping_mul(0x9e37_79b9)) | 1,
            voices: [Voice::default(); 10],
            next_voice: 0,
            next_chord_s: 0.05,
            next_note_s: 0.85,
            chord_step: 0,
            melody_deg: 4,
            reverb: StereoReverb::new(),
        }
    }

    fn rand_unit(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng & 0xFFFF) as f32 / 65535.0
    }

    fn spawn_voice(&mut self, midi: f32, duration: f32, velocity: f32, pan: f32, timbre: Timbre) {
        let slot = self
            .voices
            .iter()
            .position(|v| !v.active)
            .unwrap_or_else(|| {
                let s = self.next_voice;
                self.next_voice = (self.next_voice + 1) % self.voices.len();
                s
            });
        self.voices[slot] = Voice {
            active: true,
            freq: midi_hz(midi),
            phase: self.rand_unit() * 0.2,
            age: 0.0,
            duration,
            velocity,
            pan,
            timbre: Some(timbre),
            lp_state: 0.0,
        };
    }

    fn step_stereo(&mut self) -> (f32, f32) {
        let dt = 1.0 / SAMPLE_RATE as f32;
        let t = self.frame as f32 * dt;
        let beat_s = 60.0 / self.spec.bpm;
        let bar_s = beat_s * 4.0;

        if t >= self.next_chord_s && t + 4.5 < self.spec.duration_s {
            let deg = i32::from(self.spec.progression[self.chord_step % 4]);
            self.chord_step += 1;
            self.next_chord_s = t + bar_s;
            // Warm open 9th chord voicing: bass root, fifth, seventh, ninth/third
            let chord_tones = [
                (deg - 7, 0.16, -0.15),
                (deg + 4, 0.13, 0.25),
                (deg + 6, 0.11, -0.35),
                (deg + 8, 0.11, 0.38),
            ];
            for (d, vel, pan) in chord_tones {
                let m = degree_midi(self.spec.root_midi, self.spec.scale, d);
                self.spawn_voice(m, bar_s * 1.28, vel, pan, self.spec.pad);
            }
        }

        if t >= self.next_note_s && t + 3.0 < self.spec.duration_s {
            let r = self.rand_unit();
            // Sparse, breathing phrasing with frequent rests (C418-like calm space)
            let wait_beats = match (self.rng >> 9) % 5 {
                0 => 1.0,
                1 | 2 => 1.5,
                3 => 2.0,
                _ => 3.0,
            };
            self.next_note_s = t + beat_s * wait_beats;
            if r > 0.22 {
                let step = match (self.rng >> 4) % 5 {
                    0 => -2,
                    1 => -1,
                    2 => 1,
                    3 => 2,
                    _ => 0,
                };
                self.melody_deg = (self.melody_deg + step).clamp(2, 13);
                let midi = degree_midi(self.spec.root_midi + 12, self.spec.scale, self.melody_deg);
                let pan = (self.rand_unit() - 0.5) * 0.55;
                let vel = 0.19 + self.rand_unit() * 0.08;
                self.spawn_voice(midi, beat_s * 3.4, vel, pan, self.spec.lead);
                // Occasional gentle harmonic sixth/third echo
                if r > 0.78 {
                    let harm = degree_midi(
                        self.spec.root_midi + 12,
                        self.spec.scale,
                        (self.melody_deg - 2).max(0),
                    );
                    self.spawn_voice(harm, beat_s * 3.0, vel * 0.62, -pan, self.spec.lead);
                }
            }
        }

        let noise = self.rand_unit() * 2.0 - 1.0;
        let mut dry_l = 0.0;
        let mut dry_r = 0.0;
        for v in &mut self.voices {
            let (l, r) = v.sample(dt, noise);
            dry_l += l;
            dry_r += r;
        }
        let (wet_l, wet_r) = self.reverb.process(dry_l, dry_r, self.spec.reverb_wet);
        let fade_in = (t / 3.5).clamp(0.0, 1.0);
        let fade_out = ((self.spec.duration_s - t) / 5.5).clamp(0.0, 1.0);
        let master_env = fade_in * fade_out;
        (
            (wet_l * master_env * 0.92).tanh(),
            (wet_r * master_env * 0.92).tanh(),
        )
    }
}

impl Iterator for RelaxingTrackSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.right_channel_next {
            self.right_channel_next = false;
            return Some(self.cached_right);
        }
        if self.frame >= self.total_frames {
            return None;
        }
        let (l, r) = self.step_stereo();
        self.frame += 1;
        self.cached_right = r;
        self.right_channel_next = true;
        Some(l)
    }
}

impl Source for RelaxingTrackSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        2
    }

    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f32(self.spec.duration_s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_twenty_relaxing_tracks_are_distinct_audible_stereo_and_bounded() {
        assert_eq!(TRACKS.len(), 20);
        let mut names = std::collections::HashSet::new();
        for (i, spec) in TRACKS.iter().enumerate() {
            assert_eq!(usize::from(spec.index), i);
            assert!(names.insert(spec.title), "duplicate title {}", spec.title);
            assert!((100.0..=145.0).contains(&spec.duration_s));
            let src = RelaxingTrackSource::new(i, 42);
            assert_eq!(src.channels(), 2);
            assert_eq!(src.sample_rate(), SAMPLE_RATE);
            // Sample the first 2.5 seconds (stereo = 2 * 2.5 * SAMPLE_RATE samples)
            let samples: Vec<f32> = src.take(SAMPLE_RATE as usize * 5).collect();
            assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
            let energy = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
            assert!(energy > 1e-5, "track {} is silent ({energy})", spec.title);
        }
    }
}
