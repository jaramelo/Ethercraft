//! User preferences live outside universe saves, so a new world retains them.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub fullscreen: bool,
    pub fov: f32,
    pub sensitivity: f64,
    pub chunks: i64,
    pub volume: f32,
    pub music_volume: f32,
    pub effects_volume: f32,
    pub ambience_volume: f32,
    pub ui_scale: f32,
    pub graphics: crate::graphics::Graphics,
    pub show_compass: bool,
    /// Every HUD piece from the start instead of revealing it step by step.
    pub full_hud: bool,
    pub show_waypoint: bool,
    /// Set after the controls screen has been shown once.
    pub controls_seen: bool,
    pub tutorial: bool,
    #[serde(rename = "auto_jump_obstacles")]
    pub auto_jump: bool,
    pub view_bob: f32,
    pub dynamic_fov: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            fullscreen: true,
            fov: 70.0,
            sensitivity: 1.8,
            chunks: 3,
            volume: 0.7,
            music_volume: 1.0,
            effects_volume: 1.0,
            ambience_volume: 1.0,
            ui_scale: 1.0,
            graphics: Default::default(),
            show_compass: true,
            full_hud: false,
            show_waypoint: true,
            controls_seen: false,
            tutorial: true,
            auto_jump: false,
            view_bob: 0.6,
            dynamic_fov: true,
        }
    }
}

impl Preferences {
    pub fn apply(&self, game: &mut crate::game::Game) {
        game.fov_deg = self.fov;
        game.turn_rate = self.sensitivity;
        game.stream_radius = self.chunks;
        game.volume = self.volume;
        game.music_volume = self.music_volume;
        game.effects_volume = self.effects_volume;
        game.ambience_volume = self.ambience_volume;
        game.ui_scale = self.ui_scale;
        game.graphics = self.graphics;
        game.show_compass = self.show_compass;
        game.full_hud = self.full_hud;
        game.show_waypoint = self.show_waypoint;
        if !self.controls_seen {
            game.controls_open = true;
        }
        game.vesper.muted = !self.tutorial;
        game.auto_jump = self.auto_jump;
        game.view_bob = self.view_bob;
        game.dynamic_fov = self.dynamic_fov;
    }
    pub fn capture(game: &crate::game::Game, fullscreen: bool) -> Self {
        Self {
            fullscreen,
            fov: game.fov_deg,
            sensitivity: game.turn_rate,
            chunks: game.stream_radius,
            volume: game.volume,
            music_volume: game.music_volume,
            effects_volume: game.effects_volume,
            ambience_volume: game.ambience_volume,
            ui_scale: game.ui_scale,
            graphics: game.graphics,
            show_compass: game.show_compass,
            full_hud: game.full_hud,
            show_waypoint: game.show_waypoint,
            // Once shown (and closed or still open), it does not pop up again.
            controls_seen: true,
            tutorial: !game.vesper.muted,
            auto_jump: game.auto_jump,
            view_bob: game.view_bob,
            dynamic_fov: game.dynamic_fov,
        }
    }
    fn path() -> std::path::PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.join("config.ron")))
            .unwrap_or_else(|| "config.ron".into())
    }
    pub fn load() -> Self {
        let mut p: Self = std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| ron::from_str(&s).ok())
            .unwrap_or_default();
        if !p.fov.is_finite() {
            p.fov = 70.0;
        }
        if !p.sensitivity.is_finite() {
            p.sensitivity = 1.8;
        }
        if !p.volume.is_finite() {
            p.volume = 0.7;
        }
        p.fov = p.fov.clamp(55.0, 95.0);
        p.sensitivity = p.sensitivity.clamp(0.9, 3.6);
        p.chunks = p.chunks.clamp(1, 6);
        p.volume = p.volume.clamp(0.0, 1.0);
        for gain in [&mut p.music_volume, &mut p.effects_volume, &mut p.ambience_volume] {
            *gain = if gain.is_finite() { gain.clamp(0.0, 1.0) } else { 1.0 };
        }
        p.ui_scale = if p.ui_scale.is_finite() { p.ui_scale.clamp(0.75, 2.0) } else { 1.0 };
        p.view_bob = if p.view_bob.is_finite() {
            p.view_bob.clamp(0.0, 1.0)
        } else {
            0.6
        };
        p
    }
    pub fn save(&self) {
        if let Ok(text) = ron::ser::to_string_pretty(self, Default::default()) {
            if let Err(e) = std::fs::write(Self::path(), text) {
                eprintln!("[CONFIG] {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn preferences_roundtrip_and_old_files_get_defaults() {
        let default = super::Preferences::default();
        let text = ron::to_string(&default).unwrap();
        assert_eq!(ron::from_str::<super::Preferences>(&text).unwrap(), default);
        let old: super::Preferences = ron::from_str("(fullscreen:false)").unwrap();
        assert!(!old.fullscreen);
        assert_eq!(old.fov, 70.0);
        assert!(!old.auto_jump && old.dynamic_fov);
        assert_eq!(old.view_bob, 0.6);
        assert_eq!(
            (old.music_volume, old.effects_volume, old.ambience_volume),
            (1.0, 1.0, 1.0),
            "configs from before the mixer keep full category gains"
        );
    }
}
