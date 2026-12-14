//! Graphics quality presets. Every option here is applied at runtime, without
//! rebuilding pipelines: render distance and which optional passes draw.

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Preset {
    Low,
    Medium,
    High,
    Custom,
}

impl Preset {
    pub const CHOICES: [Self; 3] = [Self::Low, Self::Medium, Self::High];

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Baixo",
            Self::Medium => "Médio",
            Self::High => "Alto",
            Self::Custom => "Personalizado",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Graphics {
    pub preset: Preset,
    /// Sun shadow map for nearby terrain.
    pub shadows: bool,
    /// Volumetric cloud layer.
    pub clouds: bool,
    /// Grass, shrubs and other ground cover.
    pub ground_cover: bool,
    /// Frame-rate cap (0 = unlimited). Uncapped rendering pins weak CPUs.
    pub fps_limit: u32,
}

impl Default for Graphics {
    fn default() -> Self {
        Self::preset(Preset::Medium).0
    }
}

impl Graphics {
    pub const FPS_CHOICES: [u32; 5] = [30, 60, 120, 144, 0];

    pub fn fps_label(limit: u32) -> String {
        if limit == 0 { "Ilimitado".into() } else { format!("{limit} FPS") }
    }

    /// The options and render radius (chunks) of a preset.
    pub fn preset(preset: Preset) -> (Self, i64) {
        let (on, chunks) = match preset {
            Preset::Low => (false, 2),
            Preset::Medium | Preset::Custom => (true, 3),
            Preset::High => (true, 5),
        };
        (
            Self {
                preset,
                shadows: on,
                clouds: on,
                ground_cover: on,
                fps_limit: 60,
            },
            chunks,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_scale_cost_and_medium_matches_the_old_default() {
        let (low, low_chunks) = Graphics::preset(Preset::Low);
        let (medium, medium_chunks) = Graphics::preset(Preset::Medium);
        let (high, high_chunks) = Graphics::preset(Preset::High);
        assert!(!low.shadows && !low.clouds && !low.ground_cover);
        assert!(medium.shadows && medium.clouds && medium.ground_cover);
        assert!(low_chunks < medium_chunks && medium_chunks < high_chunks);
        assert_eq!(medium_chunks, crate::preferences::Preferences::default().chunks);
        assert!(high.shadows);
        assert_eq!(Graphics::default(), medium);
    }
}
