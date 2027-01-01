//! Audio output. Without a sound device the game simply runs silent.
pub mod mix;
pub mod soundtrack;
pub mod synth;

use mix::{AudioCtx, Clip, Surface, Theme};
use rodio::{source::Source, Decoder, OutputStream, OutputStreamHandle, Sink};
use std::{
    collections::HashMap,
    fs::File,
    io::{BufReader, Cursor},
    path::PathBuf,
    sync::Arc,
};
use synth::Synth;

/// Something that happened in the game and should be heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sfx {
    Step(Surface),
    Dig(Surface),
    Dug(Surface),
    Place(Surface),
    ToolBreak,
    ChestOpen,
    ChestClose,
    PlayerHurt,
    Swing,
    Hit,
    Fire,
    Plant,
    CropGrown,
    Switch,
    Eat,
    /// A UI control: open, close, select, hover, cancel.
    Click,
    Cancel,
    Confirm,
    Pickup,
    /// A note of a playable instrument (see `synth::Gen::Note`).
    Note(u8, u8),
    /// A positioned clip list: volume already attenuated by distance, stereo
    /// pan from -1 (left) to 1 (right), and whether the source is behind the
    /// listener (rendered slightly muffled so front and back differ).
    /// The place it comes from lets walls in between dull it (`game::muffle`).
    AnyAt(&'static [Clip], f32, f32, bool, glam::DVec3),
    /// One generated tone, placed like `AnyAt`.
    Tone(synth::Gen, f32, f32, bool),
}

/// Equal-power stereo gains for a pan in `-1..=1`.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (angle.cos(), angle.sin())
}

/// Volume, pan and "behind" for a sound `distance` metres away at `bearing`
/// radians (0 = ahead, positive = right), heard up to `range` metres.
/// `None` when it is out of earshot.
pub fn spatialize(base: f32, distance: f64, bearing: f64, range: f64) -> Option<(f32, f32, bool)> {
    if !(distance.is_finite() && bearing.is_finite()) || distance >= range {
        return None;
    }
    // Smooth falloff: full volume inside 2 m, quadratic fade to the range.
    let t = ((distance - 2.0).max(0.0) / (range - 2.0).max(1.0)).clamp(0.0, 1.0);
    let volume = base * (1.0 - t as f32).powi(2);
    // Pan follows the lateral component; close sounds stay nearly centred.
    let spread = (distance / 4.0).clamp(0.0, 1.0);
    let pan = (bearing.sin() * spread) as f32 * 0.85;
    let behind = bearing.cos() < -0.2;
    (volume > 0.005).then_some((volume, pan, behind))
}

struct Layer {
    sink: Sink,
    current: Option<Clip>,
    volume: f32,
    target: f32,
    pending: Option<(Clip, f32)>,
}

const FADE_PER_SECOND: f32 = 0.5;
const MUSIC_LEVEL: f32 = 0.32;
const EFFECT_LEVEL: f32 = 0.8;

/// Everything the audio thread needs for one game frame.
pub struct AudioFrame {
    pub master: f32,
    /// Category gains 0..=1, multiplied by `master`.
    pub music: f32,
    pub effects: f32,
    pub ambience: f32,
    pub sounds: Vec<Sfx>,
    pub dt: f32,
    pub ctx: AudioCtx,
    pub furnace_near: bool,
    pub manual_track: Option<u8>,
}

/// Owns the device on its own thread, so reading and decoding sound files can
/// never delay a rendered frame.
pub struct AudioThread {
    frames: std::sync::mpsc::Sender<AudioFrame>,
}

impl AudioThread {
    pub fn spawn() -> Option<Self> {
        let (frames, input) = std::sync::mpsc::channel::<AudioFrame>();
        let (ready, started) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || {
                let Some(mut engine) = AudioEngine::new() else {
                    let _ = ready.send(false);
                    return;
                };
                let _ = ready.send(true);
                while let Ok(frame) = input.recv() {
                    engine.master = frame.master;
                    engine.music_gain = frame.music;
                    engine.effects_gain = frame.effects;
                    engine.ambience_gain = frame.ambience;
                    for sfx in frame.sounds {
                        engine.echo = mix::echoes(&frame.ctx);
                        engine.play(sfx);
                    }
                    engine.echo = mix::echoes(&frame.ctx);
                    engine.update(frame.dt, &frame.ctx, frame.furnace_near, frame.manual_track);
                }
            })
            .ok()?;
        started.recv().ok()?.then_some(Self { frames })
    }

    pub fn send(&self, frame: AudioFrame) {
        let _ = self.frames.send(frame);
    }
}

pub struct AudioEngine {
    _stream: OutputStream,
    handle: OutputStreamHandle,
    root: PathBuf,
    cache: HashMap<&'static str, Arc<[u8]>>,
    layers: [Layer; 3],
    music: Sink,
    theme: Option<Theme>,
    playing_manual: Option<u8>,
    music_volume: f32,
    music_wait: f32,
    detail_wait: f32,
    furnace_wait: f32,
    rng: u32,
    echo: bool,
    pitch: f32,
    pub master: f32,
    pub music_gain: f32,
    pub effects_gain: f32,
    pub ambience_gain: f32,
}

fn asset_root() -> PathBuf {
    let mut candidates = vec![PathBuf::from("assets/audio")];
    if let Ok(exe) = std::env::current_exe() {
        for parent in exe.ancestors().skip(1).take(4) {
            candidates.push(parent.join("assets/audio"));
        }
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/audio"));
    candidates
        .into_iter()
        .find(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from("assets/audio"))
}

impl AudioEngine {
    /// None when there is no usable output device.
    pub fn new() -> Option<Self> {
        let (stream, handle) = OutputStream::try_default().ok()?;
        let layer = || -> Option<Layer> {
            Some(Layer {
                sink: Sink::try_new(&handle).ok()?,
                current: None,
                volume: 0.0,
                target: 0.0,
                pending: None,
            })
        };
        let layers = [layer()?, layer()?, layer()?];
        let music = Sink::try_new(&handle).ok()?;
        Some(Self {
            root: asset_root(),
            _stream: stream,
            handle,
            cache: HashMap::new(),
            layers,
            music,
            theme: None,
            playing_manual: None,
            music_volume: 0.0,
            music_wait: 2.0,
            detail_wait: 6.0,
            furnace_wait: 0.0,
            rng: 0x1234_5678,
            echo: false,
            pitch: 1.0,
            master: 1.0,
            music_gain: 1.0,
            effects_gain: 1.0,
            ambience_gain: 1.0,
        })
    }

    fn roll(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    fn bytes(&mut self, name: &'static str) -> Option<Arc<[u8]>> {
        if let Some(bytes) = self.cache.get(name) {
            return Some(bytes.clone());
        }
        let bytes: Arc<[u8]> = std::fs::read(self.root.join(name)).ok()?.into();
        self.cache.insert(name, bytes.clone());
        Some(bytes)
    }

    fn one_shot(&mut self, clip: Clip, volume: f32) {
        self.emit(clip, volume * self.effects_gain, None);
    }

    /// Plays one clip at `volume` (category gain already applied), optionally
    /// panned `(pan, behind)`.
    fn emit(&mut self, clip: Clip, volume: f32, spatial: Option<(f32, bool)>) {
        let volume = volume * self.master * EFFECT_LEVEL;
        if volume <= 0.001 {
            return;
        }
        let source: Box<dyn Source<Item = f32> + Send> = match clip {
            Clip::File(name) => {
                let Some(bytes) = self.bytes(name) else {
                    return;
                };
                let Ok(source) = Decoder::new(Cursor::new(bytes)) else {
                    return;
                };
                Box::new(source.amplify(volume).convert_samples())
            }
            Clip::Gen(kind) => {
                let seed = self.roll();
                Box::new(Synth::new(kind, seed).amplify(volume).convert_samples())
            }
        };
        let source: Box<dyn Source<Item = f32> + Send> =
            if self.pitch == 1.0 { source } else { Box::new(source.speed(self.pitch)) };
        let source: Box<dyn Source<Item = f32> + Send> = if self.echo {
            Box::new(source.buffered().reverb(std::time::Duration::from_millis(190), 0.38))
        } else {
            source
        };
        let _ = match spatial {
            None => self.handle.play_raw(source),
            Some((pan, behind)) => {
                let (left, right) = pan_gains(pan);
                let source: Box<dyn Source<Item = f32> + Send> = if behind {
                    Box::new(source.low_pass(2600))
                } else {
                    source
                };
                self.handle
                    .play_raw(rodio::source::ChannelVolume::new(source, vec![left, right]))
            }
        };
    }

    fn pick(&mut self, list: &'static [Clip], volume: f32) {
        if !list.is_empty() {
            let clip = list[self.roll() as usize % list.len()];
            self.one_shot(clip, volume);
        }
    }

    /// An environmental one-shot (birds, insects, thunder): ambience gain.
    fn pick_ambient(&mut self, list: &'static [Clip], volume: f32) {
        if !list.is_empty() {
            let clip = list[self.roll() as usize % list.len()];
            self.emit(clip, volume * self.ambience_gain, None);
        }
    }

    pub fn play(&mut self, sfx: Sfx) {
        const fn f(name: &'static str) -> Clip {
            Clip::File(name)
        }
        // Interface sounds are heard inside the helmet, never in the cave.
        self.echo &= !matches!(sfx, Sfx::Click | Sfx::Cancel | Sfx::Confirm | Sfx::Pickup);
        match sfx {
            Sfx::Step(s) => {
                // A little drift, so a long walk is not one repeated sound.
                self.pitch = mix::step_pitch(s) * (0.94 + (self.roll() % 13) as f32 * 0.01);
                self.pick(mix::steps(s), 0.3);
                self.pitch = 1.0;
            }
            Sfx::Dig(s) => self.pick(mix::dig(s), 0.45),
            Sfx::Dug(s) => self.pick(mix::dug(s), 0.6),
            Sfx::Place(s) => self.pick(mix::placed(s), 0.6),
            Sfx::ToolBreak => self.one_shot(f("blocks/default_tool_breaks.1.ogg"), 0.8),
            Sfx::ChestOpen => self.one_shot(f("blocks/default_chest_open.ogg"), 0.6),
            Sfx::ChestClose => self.one_shot(f("blocks/default_chest_close.ogg"), 0.6),
            Sfx::PlayerHurt => self.one_shot(f("blocks/player_damage.ogg"), 0.8),
            Sfx::Swing => self.pick(
                &[
                    Clip::File("combat/sword_out.ogg"),
                    Clip::File("combat/weapon_out.ogg"),
                ],
                0.5,
            ),
            Sfx::Hit => self.one_shot(f("combat/sword_in.ogg"), 0.7),
            Sfx::Fire => self.one_shot(Clip::Gen(synth::Gen::Blaster), 0.6),
            Sfx::Plant => self.one_shot(Clip::Gen(synth::Gen::PlantSnap), 0.5),
            Sfx::CropGrown => self.one_shot(Clip::Gen(synth::Gen::CropGrow), 0.4),
            Sfx::Switch => self.one_shot(Clip::Gen(synth::Gen::Click), 0.6),
            Sfx::Eat => self.one_shot(Clip::Gen(synth::Gen::PlantSnap), 0.35),
            Sfx::Click => self.one_shot(Clip::Gen(synth::Gen::Click), 0.5),
            Sfx::Note(instrument, note) => self.one_shot(Clip::Gen(synth::Gen::Note(instrument, note)), 0.7),
            Sfx::Cancel => self.one_shot(Clip::Gen(synth::Gen::Click), 0.3),
            Sfx::Confirm => self.one_shot(Clip::File("combat/sword_in.ogg"), 0.4),
            Sfx::Pickup => self.pick(
                &[
                    Clip::File("combat/weapon_in.ogg"),
                    Clip::File("combat/weapon_out.ogg"),
                ],
                0.4,
            ),
            Sfx::Tone(tone, volume, pan, behind) => self.emit(Clip::Gen(tone), volume * self.effects_gain, Some((pan, behind))),
            Sfx::AnyAt(list, volume, pan, behind, _) => {
                if !list.is_empty() {
                    let clip = list[self.roll() as usize % list.len()];
                    self.emit(clip, volume * self.effects_gain, Some((pan, behind)));
                }
            }
        }
    }

    fn start_bed(&mut self, index: usize, clip: Clip) {
        let seed = self.roll();
        if std::env::var_os("AETHER_AUDIO_LOG").is_some() {
            eprintln!("[AUDIO] camada {index}: {clip:?}");
        }
        let bytes = match clip {
            Clip::File(name) => self.bytes(name),
            Clip::Gen(_) => None,
        };
        let layer = &mut self.layers[index];
        layer.sink.clear();
        match clip {
            Clip::File(_) => {
                let Some(bytes) = bytes else {
                    return;
                };
                if let Ok(source) = Decoder::new_looped(Cursor::new(bytes)) {
                    layer.sink.append(source);
                }
            }
            Clip::Gen(kind) => layer.sink.append(Synth::new(kind, seed)),
        }
        layer.sink.play();
        layer.current = Some(clip);
    }

    fn start_relaxing(&mut self, index: u8) {
        let seed = self.roll();
        self.music.clear();
        self.music.append(soundtrack::RelaxingTrackSource::new(
            usize::from(index),
            seed,
        ));
        self.music.play();
    }

    fn start_track(&mut self, theme: Theme) {
        let synth_pool = mix::relaxing_tracks(theme);
        // Use the 20 relaxing procedural compositions primarily across peaceful
        // themes, blending occasionally with the existing .ogg ambience files.
        if !synth_pool.is_empty()
            && (matches!(theme, Theme::Sacred | Theme::Sanctuary) || self.roll() % 4 != 0)
        {
            let pick = synth_pool[self.roll() as usize % synth_pool.len()];
            if std::env::var_os("AETHER_AUDIO_LOG").is_some() {
                eprintln!(
                    "[AUDIO] faixa relaxante {theme:?}: {}",
                    soundtrack::TRACKS[usize::from(pick)].title
                );
            }
            self.start_relaxing(pick);
            return;
        }
        let list = mix::tracks(theme);
        let name = list[self.roll() as usize % list.len()];
        if std::env::var_os("AETHER_AUDIO_LOG").is_some() {
            eprintln!("[AUDIO] tema {theme:?}: {name}");
        }
        let path = self.root.join(format!("music/{name}.ogg"));
        let Ok(file) = File::open(path) else {
            return;
        };
        self.music.clear();
        if theme == Theme::Combat {
            if let Ok(source) = Decoder::new_looped(BufReader::new(file)) {
                self.music.append(source);
            }
        } else if let Ok(source) = Decoder::new(BufReader::new(file)) {
            self.music.append(source);
        }
        self.music.play();
    }

    /// Call every frame with what the player is experiencing.
    pub fn update(
        &mut self,
        dt: f32,
        ctx: &AudioCtx,
        furnace_near: bool,
        manual_track: Option<u8>,
    ) {
        let step = FADE_PER_SECOND * dt;
        let hush = mix::hush(ctx);
        let wanted = mix::beds(ctx).map(|bed| bed.map(|(clip, level)| (clip, level * hush)));
        for (index, want) in wanted.into_iter().enumerate() {
            let layer = &mut self.layers[index];
            match want {
                Some((clip, level)) if layer.current == Some(clip) => {
                    layer.target = level;
                    layer.pending = None;
                }
                Some(next) => {
                    layer.target = 0.0;
                    layer.pending = Some(next);
                }
                None => {
                    layer.target = 0.0;
                    layer.pending = None;
                }
            }
            layer.volume += (layer.target - layer.volume).clamp(-step, step);
            if layer.volume <= 0.01 {
                if let Some((clip, level)) = self.layers[index].pending.take() {
                    self.start_bed(index, clip);
                    self.layers[index].target = level;
                } else if self.layers[index].current.is_some() && self.layers[index].target == 0.0 {
                    self.layers[index].sink.clear();
                    self.layers[index].current = None;
                }
            }
            let layer = &self.layers[index];
            layer.sink.set_volume(layer.volume * self.master * self.ambience_gain);
        }

        if let Some(manual) = manual_track {
            if self.playing_manual != Some(manual) {
                self.playing_manual = Some(manual);
                self.theme = None;
                self.music_volume = MUSIC_LEVEL;
                self.start_relaxing(manual);
            } else if self.music.empty() {
                self.start_relaxing(manual);
            }
            self.music.set_volume(self.music_volume * self.master * self.music_gain);
        } else {
            if self.playing_manual.take().is_some() {
                self.music.clear();
                self.theme = None;
            }
            let theme = mix::theme(ctx);
            if self.theme != Some(theme) {
                // Fade the old theme out first; combat cuts in faster.
                let rate = if theme == Theme::Combat { 3.0 } else { 0.35 };
                self.music_volume = (self.music_volume - rate * dt).max(0.0);
                if self.music_volume <= 0.0 {
                    self.theme = Some(theme);
                    self.start_track(theme);
                    self.music_wait = 0.0;
                }
            } else {
                self.music_volume += (MUSIC_LEVEL * hush - self.music_volume).clamp(-0.25 * dt, 0.25 * dt);
                if self.music.empty() {
                    self.music_wait -= dt;
                    if self.music_wait <= 0.0 {
                        self.start_track(theme);
                        self.music_wait = 12.0 + (self.roll() % 22) as f32;
                    }
                }
            }
            self.music.set_volume(self.music_volume * self.master * self.music_gain);
        }

        self.detail_wait -= dt;
        if self.detail_wait <= 0.0 {
            self.detail_wait = 5.0 + (self.roll() % 13) as f32;
            self.pick_ambient(mix::occasional(ctx), 0.4);
            let thunder_odds = mix::thunder_odds(ctx);
            if thunder_odds > 0 && self.roll() % thunder_odds == 0 {
                // Distant rumble or a close crack, at a varying loudness.
                let loud = 0.45 + (self.roll() % 40) as f32 / 100.0;
                self.pick_ambient(
                    &[
                        Clip::File("ambience/thunder.ogg"),
                        Clip::File("ambience/thunder.ogg"),
                        Clip::File("ambience/lightning_1.ogg"),
                    ],
                    loud,
                );
            }
        }
        self.furnace_wait -= dt;
        if furnace_near && self.furnace_wait <= 0.0 {
            self.furnace_wait = 4.0;
            self.one_shot(Clip::File("blocks/default_furnace_active.ogg"), 0.25);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{pan_gains, spatialize};

    #[test]
    fn spatial_sounds_fade_with_distance_and_pan_to_their_side() {
        let (near, ..) = spatialize(1.0, 1.0, 0.0, 30.0).unwrap();
        let (mid, ..) = spatialize(1.0, 15.0, 0.0, 30.0).unwrap();
        assert!(near > mid && mid > 0.0);
        assert!(spatialize(1.0, 30.0, 0.0, 30.0).is_none(), "out of earshot");
        let (_, right, _) = spatialize(1.0, 10.0, std::f64::consts::FRAC_PI_2, 30.0).unwrap();
        let (_, left, _) = spatialize(1.0, 10.0, -std::f64::consts::FRAC_PI_2, 30.0).unwrap();
        assert!(right > 0.5 && left < -0.5);
        let (.., behind) = spatialize(1.0, 10.0, std::f64::consts::PI, 30.0).unwrap();
        assert!(behind);
        let (l, r) = pan_gains(0.0);
        assert!((l - r).abs() < 1e-6 && (l * l + r * r - 1.0).abs() < 1e-5);
    }
}
