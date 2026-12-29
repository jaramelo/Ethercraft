//! Pure sound selection: which beds, music and clips fit the current place.
//! No audio device is involved, so all of this is unit tested.
use super::synth::Gen;
use crate::{
    crafting::{family_of, Family},
    simulation::environment::Weather,
    universe::biome::{Biome, BiomeClass},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clip {
    File(&'static str),
    Gen(Gen),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioCtx {
    pub class: Option<BiomeClass>,
    pub cold: bool,
    pub night: bool,
    pub underground: bool,
    pub underwater: bool,
    pub near_sea: bool,
    pub airless: bool,
    pub weather: Weather,
    /// Strength of the wind, 1 for a gale.
    pub gust: f32,
    pub aboard: bool,
    pub flying: bool,
    pub combat: bool,
    pub sacred: bool,
    pub sanctuary: bool,
    /// The world has a biosphere: birds, insects and frogs can be heard.
    pub living: bool,
    /// Something hunts the player and has not reached them yet.
    pub stalked: bool,
}

impl Default for AudioCtx {
    fn default() -> Self {
        Self {
            class: None,
            cold: false,
            night: false,
            underground: false,
            underwater: false,
            near_sea: false,
            airless: false,
            gust: 0.0,
            weather: Weather::Clear,
            aboard: false,
            flying: false,
            combat: false,
            sacred: false,
            sanctuary: false,
            living: false,
            stalked: false,
        }
    }
}

/// Up to three looping layers: base air, local detail, weather.
pub fn beds(c: &AudioCtx) -> [Option<(Clip, f32)>; 3] {
    use Clip::{File, Gen as G};
    if c.aboard {
        return [
            Some((File("../seed_world/audio/reactor_hum.wav"), 0.35)),
            Some((File("../seed_world/audio/suit_fan.wav"), 0.12)),
            None,
        ];
    }
    if c.flying {
        return [Some((G(Gen::Vacuum), 0.5)), None, None];
    }
    if c.underwater {
        return [
            Some((G(Gen::Pressure), 0.7)),
            Some((File("ambience/river_quiet.ogg"), 0.18)),
            None,
        ];
    }
    if c.underground {
        return [Some((File("ambience/cave.ogg"), 0.75)), None, None];
    }
    if c.airless {
        // No air carries wind: only the suit and the ground underfoot.
        return [
            Some((G(Gen::Vacuum), 0.6)),
            Some((File("../seed_world/audio/suit_fan.wav"), 0.10)),
            None,
        ];
    }
    let base = match c.class {
        Some(BiomeClass::OceanIceWorld | BiomeClass::CryoVolatileWorld) => (G(Gen::Blizzard), 0.55),
        Some(BiomeClass::VolcanicWorld) => (G(Gen::Volcano), 0.7),
        Some(BiomeClass::HydrocarbonWorld) => (G(Gen::Methane), 0.7),
        Some(BiomeClass::RadiationWorld) => (G(Gen::Radiation), 0.5),
        Some(BiomeClass::MetallicWorld) => (G(Gen::Metal), 0.55),
        Some(BiomeClass::DenseAtmosphereWorld) => (G(Gen::Pressure), 0.7),
        Some(BiomeClass::ExoticBiosphere) => (File("ambience/leaves.ogg"), 0.55),
        _ if c.cold => (G(Gen::Blizzard), 0.45),
        _ => (File("ambience/wind.ogg"), 0.45),
    };
    // Still air: fog hangs without wind, and nights are calmer than days.
    let calm = match c.weather {
        Weather::Fog => 0.45,
        _ if c.night => 0.8,
        _ => 1.0,
    };
    let base = (base.0, (base.1 * calm * (1.0 + (c.gust - 0.35).max(0.0))).min(0.9));
    let detail = if c.near_sea {
        Some((File("ambience/river_quiet.ogg"), 0.4))
    } else if c.class == Some(BiomeClass::VolcanicWorld) {
        Some((File("ambience/fire.ogg"), 0.28))
    } else if c.living && !c.cold && !c.night && c.weather == Weather::Clear {
        // Rustling canopy on calm, inhabited days.
        Some((File("ambience/leaves.ogg"), 0.22))
    } else {
        None
    };
    let weather = match c.weather {
        Weather::AcidRain => Some((File("ambience/rain.ogg"), 0.6)),
        Weather::Rain => Some((File("ambience/rain.ogg"), 0.5)),
        Weather::DustStorm => Some((File("ambience/wind.ogg"), 0.7)),
        Weather::CryoBlizzard => Some((G(Gen::Blizzard), 0.8)),
        // v8 family climates.
        Weather::AshFall => Some((G(Gen::Volcano), 0.45)),
        Weather::MethaneRain => Some((File("ambience/rain.ogg"), 0.38)),
        Weather::VolatileSnow => Some((G(Gen::Blizzard), 0.35)),
        Weather::ElectricStorm => Some((File("ambience/rain.ogg"), 0.75)),
        Weather::IonStorm => Some((G(Gen::Radiation), 0.6)),
        _ => None,
    };
    [Some(base), detail, weather]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Cold,
    Desert,
    Jungle,
    Ocean,
    Volcanic,
    Frontier,
    Cave,
    Combat,
    Space,
    Sacred,
    Sanctuary,
}

pub fn theme(c: &AudioCtx) -> Theme {
    if c.combat {
        return Theme::Combat;
    }
    if c.sacred {
        return Theme::Sacred;
    }
    if c.sanctuary {
        return Theme::Sanctuary;
    }
    if c.aboard || c.flying || c.airless {
        return Theme::Space;
    }
    if c.underground {
        return Theme::Cave;
    }
    if c.near_sea {
        return Theme::Ocean;
    }
    match c.class {
        Some(BiomeClass::OceanIceWorld | BiomeClass::CryoVolatileWorld) => Theme::Cold,
        Some(BiomeClass::HyperAridWorld | BiomeClass::TidalLockedWorld) => Theme::Desert,
        Some(BiomeClass::ExoticBiosphere) => Theme::Jungle,
        Some(BiomeClass::VolcanicWorld) => Theme::Volcanic,
        Some(_) => Theme::Frontier,
        None if c.cold => Theme::Cold,
        None => Theme::Space,
    }
}

/// Indices into the 20 original relaxing ambient tracks (`soundtrack::TRACKS`)
/// curated for each theme so every biome, cathedral, village and orbit has a
/// rich, peaceful musical identity.
pub const fn relaxing_tracks(theme: Theme) -> &'static [u8] {
    match theme {
        Theme::Space => &[0, 3, 18, 19],
        Theme::Frontier => &[1, 11, 18, 19],
        Theme::Jungle => &[1, 2, 13],
        Theme::Ocean => &[4, 5],
        Theme::Cave => &[6, 7],
        Theme::Cold => &[8, 9],
        Theme::Desert => &[10, 11],
        Theme::Volcanic => &[12, 6],
        Theme::Sacred => &[14, 15, 16],
        Theme::Sanctuary => &[13, 17, 2],
        Theme::Combat => &[],
    }
}

pub const fn tracks(theme: Theme) -> &'static [&'static str] {
    match theme {
        Theme::Cold => &["a_cold_breeze_blows", "snowtop_volume", "winter_falls"],
        Theme::Desert => &["desert_at_night", "desert_horizons"],
        Theme::Jungle => &[
            "jungle_ambient",
            "verdant_glades",
            "moonlit_canopy",
            "the_undergrowth",
        ],
        Theme::Ocean => &["oceania"],
        Theme::Volcanic => &["raising_below_like_thunder", "the_heavens_weep"],
        Theme::Frontier | Theme::Sanctuary => {
            &["into_the_dark_forest", "ethereal_bonds", "lost_among_vast"]
        }
        Theme::Cave => &[
            "down_the_rabbit_hole",
            "mineral_deposits",
            "stars_like_stalactites",
        ],
        Theme::Combat => &["combat_loop"],
        Theme::Space | Theme::Sacred => &["stargazing", "lost_among_vast", "ethereal_bonds"],
    }
}

/// One-in-N chance of thunder per ambient roll (0 = never).
pub fn thunder_odds(c: &AudioCtx) -> u32 {
    if c.aboard || c.flying || c.underwater || c.airless {
        return 0;
    }
    match c.weather {
        Weather::ElectricStorm => 2,
        Weather::AcidRain => 4,
        // Ordinary rain: an occasional distant storm.
        Weather::Rain => 9,
        _ => 0,
    }
}

/// Short sounds that happen now and then, chosen from where you stand.
pub fn occasional(c: &AudioCtx) -> &'static [Clip] {
    use Clip::File as F;
    if c.aboard || c.flying || c.underground || c.underwater || c.airless || c.stalked {
        return &[];
    }
    // Animals go quiet under rain, storms and blizzards.
    let sheltering = !matches!(c.weather, Weather::Clear | Weather::Fog);
    if c.class != Some(BiomeClass::ExoticBiosphere) && c.living {
        return match (sheltering, c.night, c.cold) {
            (true, ..) => &[],
            (false, false, false) => &[
                F("ambience/birdcall_01.ogg"),
                F("ambience/birdcall_02.ogg"),
                F("ambience/birdcall_03.ogg"),
                F("ambience/birdcall_04.ogg"),
                F("ambience/birdcall_05.ogg"),
            ],
            (false, false, true) => &[F("ambience/birdcall_04.ogg"), F("ambience/birdcall_05.ogg")],
            (false, true, false) => &[
                F("ambience/crickets_1.ogg"),
                F("ambience/crickets_2.ogg"),
                F("ambience/owl_1.ogg"),
            ],
            (false, true, true) => &[F("ambience/owl_1.ogg")],
        };
    }
    if sheltering && c.class == Some(BiomeClass::ExoticBiosphere) {
        return &[F("ambience/frog_croak_1.ogg")];
    }
    match (c.class, c.night) {
        (Some(BiomeClass::ExoticBiosphere), false) => &[
            F("ambience/birdcall_01.ogg"),
            F("ambience/birdcall_02.ogg"),
            F("ambience/birdcall_03.ogg"),
            F("ambience/birdcall_04.ogg"),
            F("ambience/birdcall_05.ogg"),
            F("ambience/bees_1.ogg"),
            F("ambience/frog_croak_1.ogg"),
        ],
        (Some(BiomeClass::ExoticBiosphere), true) => &[
            F("ambience/crickets_1.ogg"),
            F("ambience/crickets_2.ogg"),
            F("ambience/crickets_3.ogg"),
            F("ambience/owl_1.ogg"),
            F("ambience/frog_croak_1.ogg"),
        ],
        (Some(BiomeClass::HyperAridWorld), true) => &[F("ambience/crickets_3.ogg")],
        _ => &[],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Stone,
    Dirt,
    Grass,
    Sand,
    Snow,
    Ice,
    Wood,
    Metal,
    Water,
}

pub fn surface_of(id: u16) -> Surface {
    if matches!(id, 270..=277) {
        return Surface::Water;
    }
    if matches!(id, 130..=132) {
        return Surface::Wood;
    }
    let class = Biome::from_surface_id(id).map(|b| b.class());
    match family_of(id) {
        Some(Family::Metal | Family::Alloy) => Surface::Metal,
        Some(Family::Ice) if class == Some(BiomeClass::CryoVolatileWorld) => Surface::Snow,
        Some(Family::Ice) => Surface::Ice,
        Some(Family::Organic) => Surface::Grass,
        Some(Family::Sediment) => Surface::Sand,
        Some(Family::Carbon) => Surface::Dirt,
        _ => Surface::Stone,
    }
}

/// How much of the beds and music is left: the world holds its breath while
/// something approaches.
pub fn hush(c: &AudioCtx) -> f32 {
    if c.stalked { 0.18 } else { 1.0 }
}

/// Caves answer back; water swallows the echo.
pub fn echoes(c: &AudioCtx) -> bool {
    c.underground && !c.underwater
}

/// Pitch that tells apart surfaces sharing the same recordings.
pub fn step_pitch(s: Surface) -> f32 {
    match s {
        Surface::Ice => 1.35,
        Surface::Metal => 1.5,
        Surface::Sand => 0.8,
        _ => 1.0,
    }
}

pub fn steps(s: Surface) -> &'static [Clip] {
    match s {
        Surface::Stone | Surface::Ice => &[
            Clip::File("steps/stone_step_1.ogg"),
            Clip::File("steps/stone_step_2.ogg"),
            Clip::File("steps/stone_step_3.ogg"),
        ],
        Surface::Dirt | Surface::Sand => &[
            Clip::File("steps/stepdirt_1.ogg"),
            Clip::File("steps/stepdirt_2.ogg"),
            Clip::File("steps/stepdirt_3.ogg"),
        ],
        Surface::Grass => &[
            Clip::File("steps/stepgrass_1.ogg"),
            Clip::File("steps/stepgrass_2.ogg"),
            Clip::File("steps/stepgrass_3.ogg"),
        ],
        Surface::Snow => &[
            Clip::File("steps/snow_step_1.ogg"),
            Clip::File("steps/snow_step_2.ogg"),
            Clip::File("steps/snow_step_3.ogg"),
        ],
        Surface::Wood | Surface::Metal => &[
            Clip::File("steps/wood_step_1.ogg"),
            Clip::File("steps/wood_step_2.ogg"),
        ],
        Surface::Water => &[
            Clip::File("steps/water_splash_1.ogg"),
            Clip::File("steps/water_splash_2.ogg"),
        ],
    }
}

pub fn dig(s: Surface) -> &'static [Clip] {
    match s {
        Surface::Stone => &[
            Clip::File("blocks/default_dig_cracky.1.ogg"),
            Clip::File("blocks/default_dig_cracky.2.ogg"),
        ],
        Surface::Dirt | Surface::Sand | Surface::Snow => {
            &[Clip::File("blocks/default_dig_crumbly.ogg")]
        }
        Surface::Grass => &[
            Clip::Gen(Gen::PlantSnap),
            Clip::File("blocks/default_dig_snappy.ogg"),
        ],
        Surface::Ice => &[Clip::File("blocks/default_ice_dig.1.ogg")],
        Surface::Wood => &[Clip::File("blocks/default_dig_choppy.1.ogg")],
        Surface::Metal => &[Clip::File("blocks/default_dig_metal.ogg")],
        Surface::Water => &[],
    }
}

pub fn dug(s: Surface) -> &'static [Clip] {
    match s {
        Surface::Metal => &[Clip::File("blocks/default_dug_metal.1.ogg")],
        Surface::Ice => &[Clip::File("blocks/default_ice_dug.ogg")],
        Surface::Sand | Surface::Dirt | Surface::Snow => {
            &[Clip::File("blocks/default_gravel_dug.1.ogg")]
        }
        Surface::Water => &[],
        _ => &[
            Clip::File("blocks/default_dug_node.1.ogg"),
            Clip::File("blocks/default_dug_node.2.ogg"),
        ],
    }
}

pub fn placed(s: Surface) -> &'static [Clip] {
    match s {
        Surface::Metal => &[Clip::File("blocks/default_place_node_metal.1.ogg")],
        Surface::Stone | Surface::Ice => &[Clip::File("blocks/default_place_node_hard.1.ogg")],
        _ => &[
            Clip::File("blocks/default_place_node.1.ogg"),
            Clip::File("blocks/default_place_node.2.ogg"),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(class: BiomeClass) -> AudioCtx {
        AudioCtx {
            class: Some(class),
            ..Default::default()
        }
    }

    #[test]
    fn every_surface_steps_differently_and_danger_brings_silence() {
        use Surface::*;
        let all = [Stone, Dirt, Grass, Sand, Snow, Ice, Wood, Metal, Water];
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(steps(*a) != steps(*b) || step_pitch(*a) != step_pitch(*b), "{a:?} = {b:?}");
            }
        }
        let calm = AudioCtx { living: true, ..ctx(BiomeClass::ExoticBiosphere) };
        let hunted = AudioCtx { stalked: true, ..calm };
        assert!(!occasional(&calm).is_empty() && occasional(&hunted).is_empty());
        assert!(hush(&hunted) < 0.5 && hush(&calm) == 1.0);
        assert!(echoes(&AudioCtx { underground: true, ..calm }) && !echoes(&calm));
    }

    fn base(c: &AudioCtx) -> Clip {
        beds(c)[0].unwrap().0
    }

    #[test]
    fn each_world_type_sounds_like_itself() {
        assert_eq!(
            base(&ctx(BiomeClass::CryoVolatileWorld)),
            Clip::Gen(Gen::Blizzard)
        );
        assert_eq!(
            base(&ctx(BiomeClass::VolcanicWorld)),
            Clip::Gen(Gen::Volcano)
        );
        assert_eq!(
            base(&ctx(BiomeClass::RadiationWorld)),
            Clip::Gen(Gen::Radiation)
        );
        assert_eq!(theme(&ctx(BiomeClass::OceanIceWorld)), Theme::Cold);
        assert_eq!(theme(&ctx(BiomeClass::HyperAridWorld)), Theme::Desert);
        assert_eq!(theme(&ctx(BiomeClass::ExoticBiosphere)), Theme::Jungle);
    }

    #[test]
    fn inhabited_worlds_have_day_and_night_fauna_that_hides_from_rain() {
        let mut c = ctx(BiomeClass::TidalLockedWorld);
        c.living = true;
        assert!(occasional(&c).contains(&Clip::File("ambience/birdcall_01.ogg")));
        c.night = true;
        assert!(occasional(&c).contains(&Clip::File("ambience/crickets_1.ogg")));
        c.weather = Weather::Rain;
        assert!(occasional(&c).is_empty(), "animals shelter from the rain");
        assert!(thunder_odds(&c) > 0);
        c.living = false;
        c.weather = Weather::Clear;
        assert!(occasional(&c).is_empty(), "a sterile world stays silent");
        c.airless = true;
        c.weather = Weather::ElectricStorm;
        assert_eq!(thunder_odds(&c), 0, "no thunder without air");
    }

    #[test]
    fn fog_and_night_calm_the_wind() {
        let day = ctx(BiomeClass::TidalLockedWorld);
        let mut fog = day;
        fog.weather = Weather::Fog;
        let level = |c: &AudioCtx| beds(c)[0].unwrap().1;
        assert!(level(&fog) < level(&day));
        let mut night = day;
        night.night = true;
        assert!(level(&night) < level(&day));
    }

    #[test]
    fn situation_overrides_biome_and_combat_overrides_all() {
        let mut c = ctx(BiomeClass::ExoticBiosphere);
        c.underground = true;
        assert_eq!(base(&c), Clip::File("ambience/cave.ogg"));
        assert_eq!(theme(&c), Theme::Cave);
        assert!(occasional(&c).is_empty(), "no birds inside a cave");
        c.combat = true;
        assert_eq!(theme(&c), Theme::Combat);
    }

    #[test]
    fn airless_worlds_have_no_wind_and_weather_adds_a_layer() {
        let mut c = ctx(BiomeClass::HyperAridWorld);
        c.airless = true;
        assert_eq!(base(&c), Clip::Gen(Gen::Vacuum));
        let mut wet = ctx(BiomeClass::ExoticBiosphere);
        wet.weather = Weather::AcidRain;
        assert_eq!(beds(&wet)[2].unwrap().0, Clip::File("ambience/rain.ogg"));
    }

    #[test]
    fn v8_climates_have_their_own_sound_layer() {
        for (weather, expect) in [
            (Weather::AshFall, Clip::Gen(Gen::Volcano)),
            (Weather::MethaneRain, Clip::File("ambience/rain.ogg")),
            (Weather::VolatileSnow, Clip::Gen(Gen::Blizzard)),
            (Weather::ElectricStorm, Clip::File("ambience/rain.ogg")),
            (Weather::IonStorm, Clip::Gen(Gen::Radiation)),
        ] {
            let mut c = ctx(BiomeClass::HyperAridWorld);
            c.weather = weather;
            assert_eq!(beds(&c)[2].unwrap().0, expect, "{weather:?}");
            // Vacuum still silences every weather layer.
            c.airless = true;
            assert!(beds(&c)[2].is_none(), "{weather:?} audible in vacuum");
        }
    }

    #[test]
    fn birds_sing_by_day_and_crickets_at_night() {
        let mut c = ctx(BiomeClass::ExoticBiosphere);
        assert!(occasional(&c).contains(&Clip::File("ambience/birdcall_01.ogg")));
        c.night = true;
        assert!(occasional(&c).contains(&Clip::File("ambience/crickets_1.ogg")));
    }

    #[test]
    fn every_named_file_exists_on_disk() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/audio");
        let themes = [
            Theme::Cold,
            Theme::Desert,
            Theme::Jungle,
            Theme::Ocean,
            Theme::Volcanic,
            Theme::Frontier,
            Theme::Cave,
            Theme::Combat,
            Theme::Space,
        ];
        for name in themes.iter().flat_map(|t| tracks(*t)) {
            assert!(root.join(format!("music/{name}.ogg")).is_file(), "{name}");
        }
        let surfaces = [
            Surface::Stone,
            Surface::Dirt,
            Surface::Grass,
            Surface::Sand,
            Surface::Snow,
            Surface::Ice,
            Surface::Wood,
            Surface::Metal,
            Surface::Water,
        ];
        let mut clips: Vec<Clip> = surfaces
            .iter()
            .flat_map(|s| [steps(*s), dig(*s), dug(*s), placed(*s)])
            .flatten()
            .copied()
            .collect();
        for class in [
            BiomeClass::ExoticBiosphere,
            BiomeClass::HyperAridWorld,
            BiomeClass::VolcanicWorld,
        ] {
            for night in [false, true] {
                let c = AudioCtx {
                    night,
                    near_sea: true,
                    ..ctx(class)
                };
                clips.extend(occasional(&c));
                clips.extend(beds(&c).iter().flatten().map(|b| b.0));
            }
        }
        for clip in clips {
            if let Clip::File(name) = clip {
                assert!(root.join(name).is_file(), "{name}");
            }
        }
    }
}
