//! Deterministic local weather and suit resource budget (gameplay model,
//! not a fluid-dynamic atmosphere or a calibrated radiation transport model).
use crate::universe::{airtide, twilight};
use crate::core::seed::{mix64, unit_float};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weather {
    Clear,
    DustStorm,
    AcidRain,
    CryoBlizzard,
    /// Temperate water rain on worlds with a biosphere.
    Rain,
    /// Low ground fog: still air, no precipitation.
    Fog,
    // —— worldgen v8 family climates ——
    /// Volcanic worlds: grey ash drifting down from distant vents.
    AshFall,
    /// Titan-like worlds: slow, heavy drops of liquid methane.
    MethaneRain,
    /// Frozen worlds: windless snowfall of nitrogen / CO₂ frost.
    VolatileSnow,
    /// Permanent-storm worlds: downpour with constant lightning.
    ElectricStorm,
    /// Radiation worlds: glowing ionised motes; raises the suit dose.
    IonStorm,
}

impl Weather {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Clear => "Céu limpo",
            Self::DustStorm => "Tempestade de poeira",
            Self::AcidRain => "Chuva ácida",
            Self::CryoBlizzard => "Nevasca",
            Self::Rain => "Chuva",
            Self::Fog => "Névoa",
            Self::AshFall => "Chuva de cinzas",
            Self::MethaneRain => "Chuva de metano",
            Self::VolatileSnow => "Neve de voláteis",
            Self::ElectricStorm => "Tempestade elétrica",
            Self::IonStorm => "Tempestade iônica",
        }
    }
}

/// Heat and cold levels, 0..=5, of air at `t` kelvin.
fn thermal_hazards(t: f64) -> [u8; 2] {
    let heat = match t {
        t if t < 330.0 => 0,
        t if t < 370.0 => 1,
        t if t < 430.0 => 2,
        t if t < 600.0 => 3,
        t if t < 900.0 => 4,
        _ => 5,
    };
    let cold = match t {
        t if t >= 255.0 => 0,
        t if t >= 220.0 => 1,
        t if t >= 180.0 => 2,
        t if t >= 130.0 => 3,
        t if t >= 80.0 => 4,
        _ => 5,
    };
    [heat, cold]
}

/// Hazard levels 0..=5 of a world, in `equipment::HAZARDS` order (heat,
/// cold, pressure, radiation, corrosion). Derived from the planet's real
/// surface temperature and pressure plus its class chemistry. A Mark N suit
/// fully protects up to level N on every hazard.
pub fn planet_hazards(planet: &crate::universe::planet::Planet) -> [u8; 5] {
    let air = planet.atmosphere();
    let t = air.surface_temperature_k;
    let atm = air.surface_pressure_pa / 101_325.0;
    let class = planet.class().id;
    let [heat, cold] = thermal_hazards(t);
    // Vacuum needs a sealed suit; thick air crushes.
    let pressure = match atm {
        a if a < 0.01 => 2,
        a if a < 0.3 => 1,
        a if a < 3.0 => 0,
        a if a < 10.0 => 1,
        a if a < 30.0 => 2,
        a if a < 60.0 => 3,
        a if a < 90.0 => 4,
        _ => 5,
    };
    let airless = atm < 0.01;
    let radiation = match class {
        16 | 31 => 4,
        13 | 14 | 15 | 20 | 43 => 2,
        9 | 10 | 40 | 57 => 1,
        _ => 0,
    }
    .max(if airless { 2 } else { 0 });
    let toxic = match class {
        11 | 12 | 23 => 4,
        10 => 3,
        6 | 19 | 21 | 26 | 37 | 38 => 2,
        24 => 1,
        _ => 0,
    } + u8::from(crate::universe::formation::is_flesh_world(planet.seed));
    [heat, cold, pressure, radiation, toxic.min(5)]
}

/// v8 per-class climate: (storm chance, weathers with weights). Classes
/// without an entry keep the legacy temperature-based rules.
fn v8_climate(class: u8) -> Option<(f64, &'static [(Weather, u32)])> {
    use Weather::*;
    Some(match class {
        9 | 10 | 40 | 43 | 60 | 28 => (0.45, &[(AshFall, 3), (DustStorm, 1)]),
        11 | 12 | 23 => (0.45, &[(AcidRain, 3), (Fog, 1)]),
        21 => (0.50, &[(MethaneRain, 3), (Fog, 1)]),
        5 | 6 | 7 | 8 | 38 | 59 | 47 | 50 => (0.40, &[(VolatileSnow, 3), (CryoBlizzard, 2)]),
        15 | 30 | 32 | 34 | 35 | 37 | 45 => (0.45, &[(DustStorm, 1)]),
        16 | 31 => (0.35, &[(IonStorm, 2), (DustStorm, 1)]),
        57 => (0.85, &[(ElectricStorm, 1)]),
        _ => return None,
    })
}

#[derive(Clone)]
pub struct Environment {
    pub time_s: f64,
    pub oxygen: f64,
    pub battery: f64,
    pub dose_msv: f64,
    pub temperature_k: f64,
    /// Air temperature of a place that keeps its own, whatever the sky does.
    pub refuge_k: Option<f64>,
    pub daylight: f64,
    pub weather: Weather,
    /// Too little air for storms or rain.
    pub airless: bool,
    /// A biosphere exists: temperate storms bring water rain or fog, not dust.
    pub living: bool,
    /// Another body goes round this world, or this one round a gas giant:
    /// either can cover the sun.
    pub moon: bool,
    /// That body is a gas giant.
    pub giant: bool,
    /// The moon or the rings stand between this place and the sun.
    pub shaded: bool,
    /// v8 planet class: selects the family climate table (`None` = legacy).
    pub climate_class: Option<u8>,
    /// Planet hazard levels 0..=5 (heat, cold, pressure, radiation,
    /// corrosion), compared against the suit's protection (progression P4).
    pub hazards: [u8; 5],
    pub suit: crate::equipment::SuitStats,
    /// Local background dose, mSv per second of game time.
    pub radiation_msv_s: f64,
    /// Damage per second from the liquid the torso is in.
    pub liquid_dps: f64,
    /// Creative rule: the sun stays where it is (`/regra ciclo_dia off`).
    pub time_frozen: bool,
    /// Creative rule: weather pinned by `/clima`.
    pub weather_lock: Option<Weather>,
    /// A volcano at work covers this place.
    pub ash: bool,
    /// v10 extreme event over this region today (`None` elsewhere).
    pub extreme: Option<crate::universe::climate_v10::Extreme>,
    seed: u64,
}

impl Environment {
    pub fn day_period_s(&self) -> f64 {
        day_period_of(self.seed)
    }

    /// Planet-space sunlight. All renderers and the daylight budget use this
    /// same direction; the seed gives the planet a stable axial tilt.
    pub fn sun_direction(&self) -> glam::DVec3 {
        self.sun_then(self.time_s)
    }
    fn sun_then(&self, time_s: f64) -> glam::DVec3 {
        if twilight::locked(self.seed) {
            return twilight::star_at(self.seed, time_s / self.day_period_s());
        }
        let phase = time_s / self.day_period_s() * std::f64::consts::TAU;
        let tilt = self.tilt();
        glam::DVec3::new(
            phase.cos(),
            phase.sin() * tilt.sin(),
            phase.sin() * tilt.cos(),
        )
    }
    pub fn sun_elevation(&self, position: [f64; 3]) -> f64 {
        // v10 rogue worlds have no star: permanent night.
        if crate::universe::space_v10::is_rogue(self.seed) {
            return -1.0;
        }
        glam::DVec3::from_array(position)
            .normalize_or_zero()
            .dot(self.sun_direction())
    }
    /// Daylight as life and people feel it, 0..1. On a world locked by the
    /// tide the glow of the horizon counts, or its belt would be all night.
    pub fn daylight_at(&self, position: [f64; 3]) -> f64 {
        let sine = self.sun_elevation(position);
        let open = if twilight::locked(self.seed) { twilight::daylight(sine) } else { sine.max(0.0) };
        open * self.light_at(position)
    }

    /// Sunlight left by the moon and the rings, 0..1.
    pub fn light_at(&self, position: [f64; 3]) -> f64 {
        use crate::universe::heavens;
        let day = self.time_s / self.day_period_s().max(1.0);
        heavens::eclipse(self.seed, self.moon, day, self.noon_at(position))
            * heavens::ring(self.seed, glam::DVec3::from_array(position), self.sun_direction())
    }

    /// Fraction of the day when the sun stands highest over a place.
    pub fn noon_at(&self, position: [f64; 3]) -> f64 {
        if twilight::locked(self.seed) {
            return 0.5;
        }
        let tilt = self.tilt();
        let p = glam::DVec3::from_array(position);
        let east = glam::DVec3::new(0.0, tilt.sin(), tilt.cos());
        (p.dot(east).atan2(p.x) / std::f64::consts::TAU).rem_euclid(1.0)
    }

    /// Direction and apparent radius of the brightest moon, seen from a place.
    pub fn moon_at(&self, position: [f64; 3]) -> Option<(glam::DVec3, f64)> {
        self.moon_then(position, self.time_s)
    }
    fn moon_then(&self, position: [f64; 3], time_s: f64) -> Option<(glam::DVec3, f64)> {
        let day = time_s / self.day_period_s().max(1.0);
        let (angle, size) = crate::universe::heavens::moon(self.seed, (self.moon, self.giant), day, self.noon_at(position))?;
        let sun = self.sun_then(time_s);
        let (sin, cos) = self.tilt().sin_cos();
        let axis = glam::DVec3::X.cross(glam::DVec3::new(0.0, sin, cos));
        // Its path leans a little from the sun's: it only covers it on the day.
        Some(((sun * angle.cos() + axis.cross(sun) * angle.sin() + axis * angle.sin() * 0.09).normalize(), size))
    }

    /// Tide of the air over a place at any hour (see `airtide`).
    pub fn air_tide(&self, at: glam::DVec3, time_s: f64) -> airtide::Tide {
        use crate::universe::{heavens, space_v10};
        if self.airless || !crate::universe::formation::v10(self.seed) {
            return Default::default();
        }
        let answer = airtide::answer(self.seed);
        let mut pulls = [(glam::DVec3::X, 0.0); 2];
        // Where the star never moves it raises no tide.
        if !space_v10::is_rogue(self.seed) && !twilight::locked(self.seed) {
            pulls[0] = (self.sun_then(time_s), airtide::STAR * answer);
        }
        if let Some((to, size)) = self.moon_then(at.to_array(), time_s).filter(|_| self.giant) {
            // It is close for one whole day: the pull swells and ebbs with it.
            let hour = (time_s / self.day_period_s()).rem_euclid(1.0) * std::f64::consts::PI;
            pulls[1] = (to, airtide::swollen(1.0 + (size / heavens::GIANT_RAD - 1.0) * hour.sin().powi(2)) * answer);
        }
        airtide::tide(at, &pulls)
    }

    /// All the wind over a place: the tide and the steady wind of the belt.
    pub fn wind_at(&self, at: glam::DVec3, time_s: f64) -> glam::DVec3 {
        if self.airless || !crate::universe::formation::v10(self.seed) {
            return glam::DVec3::ZERO;
        }
        let steady = crate::universe::climate_v10::wind(self.seed, at, time_s / self.day_period_s().max(1.0));
        self.air_tide(at, time_s).wind + steady * 0.2
    }

    fn tilt(&self) -> f64 {
        (unit_float(mix64(self.seed ^ 0x4158_4953)) - 0.5) * 0.7
    }

    /// Time to sleep: darker than `below`; where the sun never sets, the half
    /// of the day in which it stands lower.
    pub fn resting_time(&self, below: f64) -> bool {
        if twilight::locked(self.seed) {
            return (0.25..0.75).contains(&(self.time_s / self.day_period_s()).rem_euclid(1.0));
        }
        // A shadow at noon is no night.
        self.daylight < below && !self.shaded
    }

    pub fn set_day_fraction(&mut self, fraction: f64, position: [f64; 3]) {
        if !fraction.is_finite() {
            return;
        }
        self.time_s = fraction.rem_euclid(1.0) * self.day_period_s();
        self.daylight = self.daylight_at(position);
    }
    pub fn new(seed: u64) -> Self {
        Self {
            time_s: 0.0,
            oxygen: 100.0,
            battery: 100.0,
            dose_msv: 0.0,
            temperature_k: 273.0,
            refuge_k: None,
            daylight: 1.0,
            weather: Weather::Clear,
            airless: false,
            living: false,
            moon: false,
            giant: false,
            shaded: false,
            climate_class: None,
            hazards: [0; 5],
            suit: Default::default(),
            radiation_msv_s: 0.0,
            liquid_dps: 0.0,
            time_frozen: false,
            weather_lock: None,
            ash: false,
            extreme: None,
            seed,
        }
    }

    /// Weather and extreme event at a place and time. Nothing else decides it.
    fn sky(&self, time_s: f64, position: [f64; 3], base_temperature: f64) -> (Weather, Option<crate::universe::climate_v10::Extreme>) {
        let epoch = (time_s / 120.0).floor() as u64;
        let region = (position[0] / 2000.0).floor() as i64;
        let storm = unit_float(mix64(self.seed ^ epoch ^ mix64(region as u64)));
        let family = self.climate_class.and_then(v8_climate);
        let mut weather = if twilight::locked(self.seed) && !self.airless {
            // Dust over the hot side, rain where both airs meet, snow behind.
            match (twilight::zone(base_temperature), storm) {
                (_, s) if s >= 0.45 => Weather::Clear,
                (twilight::Zone::Night | twilight::Zone::Cold, _) => Weather::CryoBlizzard,
                (twilight::Zone::Belt, s) if s < 0.12 => Weather::Fog,
                (twilight::Zone::Belt, s) if s < 0.17 => Weather::ElectricStorm,
                (twilight::Zone::Belt, _) => Weather::Rain,
                _ => Weather::DustStorm,
            }
        } else if let (Some((chance, table)), false) = (family, self.airless) {
            if storm >= chance {
                Weather::Clear
            } else {
                let total: u32 = table.iter().map(|(_, w)| w).sum();
                let mut pick = (mix64(self.seed ^ epoch ^ 0x57) % u64::from(total)) as u32;
                table
                    .iter()
                    .find(|(_, w)| {
                        let hit = pick < *w;
                        if !hit {
                            pick -= w;
                        }
                        hit
                    })
                    .map_or(Weather::Clear, |(weather, _)| *weather)
            }
        } else if storm < 0.65 || self.airless {
            Weather::Clear
        } else if base_temperature < 260.0 {
            Weather::CryoBlizzard
        } else if base_temperature > 305.0 {
            Weather::AcidRain
        } else if self.living && storm < 0.76 {
            Weather::Fog
        } else if self.living {
            Weather::Rain
        } else {
            Weather::DustStorm
        };
        // v10: regional extreme events and the precipitation the temperature
        // actually allows. v8/v9 keep their family tables untouched.
        let mut extreme = None;
        if crate::universe::formation::v10(self.seed) {
            use crate::universe::climate_v10 as climate;
            let dir = glam::DVec3::from_array(position).normalize_or_zero();
            let day = time_s / self.day_period_s().max(1.0);
            let class = self.climate_class.unwrap_or(1);
            let wet = self.living || crate::universe::planet_class::sea_of(class).is_some();
            let humidity = climate::base_humidity(self.seed, dir, wet);
            extreme = climate::extreme(
                self.seed,
                class,
                dir,
                day,
                base_temperature,
                humidity,
                self.airless,
            );
            if let Some(event) = extreme {
                weather = event.weather();
            }
            if matches!(
                weather,
                Weather::Rain | Weather::AcidRain | Weather::CryoBlizzard
            ) {
                use crate::universe::climate_v10::Precip;
                weather = match climate::precipitation(class, base_temperature, false) {
                    Precip::Rain => Weather::Rain,
                    Precip::Snow | Precip::Hail => Weather::CryoBlizzard,
                    Precip::Acid => Weather::AcidRain,
                    Precip::Methane => Weather::MethaneRain,
                };
            }
        }
        (weather, extreme)
    }

    /// The natural sky of a place at any time, whatever `/clima` holds.
    pub fn sky_at(&self, time_s: f64, position: [f64; 3], base_temperature: f64) -> (Weather, Option<crate::universe::climate_v10::Extreme>) {
        self.sky(time_s, position, base_temperature)
    }

    /// The weather that comes after this one, and in how many seconds.
    /// None while something holds the sky or the clock.
    pub fn next_weather(&self, position: [f64; 3], base_temperature: f64) -> Option<(Weather, f64)> {
        if self.weather_lock.is_some() || self.time_frozen {
            return None;
        }
        let next = ((self.time_s / 120.0).floor() + 1.0) * 120.0;
        Some((self.sky(next + 0.5, position, base_temperature).0, next - self.time_s))
    }

    /// Sky of one place shift by shift from the present one: when it starts,
    /// the weather and the extreme event. Empty while something holds it.
    pub fn forecast(&self, position: [f64; 3], shifts: u32, air_k: impl Fn(f64) -> f64) -> Vec<(f64, Weather, Option<crate::universe::climate_v10::Extreme>)> {
        if self.weather_lock.is_some() || self.time_frozen {
            return Vec::new();
        }
        let first = (self.time_s / 120.0).floor();
        (0..=shifts)
            .map(|k| {
                let start = (first + f64::from(k)) * 120.0;
                let (weather, extreme) = self.sky(start + 0.5, position, air_k(start + 0.5));
                (start, weather, extreme)
            })
            .collect()
    }

    pub fn tick(
        &mut self,
        dt: f64,
        position: [f64; 3],
        mass_ratio: f64,
        base_temperature: f64,
        exposed: bool,
    ) -> f64 {
        if !dt.is_finite() || dt <= 0.0 {
            return 0.0;
        }
        let dt = dt.min(0.05);
        if !self.time_frozen {
            self.time_s += dt;
        }
        self.daylight = self.daylight_at(position);
        self.shaded = self.light_at(position) < 0.85 && self.sun_elevation(position) > 0.0;
        (self.weather, self.extreme) = self.sky(self.time_s, position, base_temperature);
        if let Some(locked) = self.weather_lock {
            self.weather = locked;
        } else if self.ash && !self.airless {
            self.weather = Weather::AshFall;
        }
        let locked = twilight::locked(self.seed);
        if locked {
            [self.hazards[0], self.hazards[1]] = thermal_hazards(base_temperature);
        }
        self.temperature_k = base_temperature
            // No nights to cool down where the sun stands still.
            - if locked { 0.0 } else { (1.0 - self.daylight) * 35.0 }
            - match self.weather {
                Weather::CryoBlizzard => 20.0,
                Weather::VolatileSnow => 8.0,
                _ => 0.0,
            };
        if let Some(steady) = self.refuge_k {
            self.temperature_k = steady;
        }
        if !exposed {
            // Shielded hulls let the body clear accumulated dose, and the
            // ship's life support tops up the suit: ~50 s from empty.
            self.dose_msv = (self.dose_msv - dt * 5.0).max(0.0);
            self.oxygen = (self.oxygen + dt * 2.0).min(100.0);
            self.battery = (self.battery + dt * 2.0).min(100.0);
            return 0.0;
        }
        let suit = self.suit;
        self.oxygen = (self.oxygen
            - dt * 0.012 * (1.0 + mass_ratio.clamp(0.0, 1.0)) * suit.oxygen_use)
            .max(0.0);
        // Capped so even lava worlds leave minutes of suit margin.
        let heating = ((273.0 - self.temperature_k) / 60.0).max(0.0) * suit.cold_use
            + ((self.temperature_k - 330.0) / 60.0).clamp(0.0, 6.0) * suit.hot_use;
        self.battery = (self.battery - dt * (0.003 + heating * 0.02)).max(0.0);
        if suit.fusion {
            self.battery = (self.battery + dt * 0.08).min(100.0);
        }
        // Ion storms add a strong dose: ~25 min of exposure to the 300 mSv
        // harm threshold with a standard suit, less with shielding.
        let ion = if self.weather == Weather::IonStorm { 0.2 } else { 0.0 };
        self.dose_msv += dt
            * suit.radiation
            * (self.radiation_msv_s + ion + (0.1 + self.daylight * 0.9) / 3600.0);
        // P4: every hazard level above the suit's protection hurts a little
        // more (progressive, never a hard wall). Radiation gaps raise the
        // dose instead of hitting health directly.
        let gap = self.hazard_gap();
        let mut hazard_dps = 0.0;
        for (kind, excess) in gap.iter().enumerate() {
            let e = f64::from(*excess);
            if kind == crate::equipment::RADIATION {
                self.dose_msv += dt * e * 0.06;
            } else {
                hazard_dps += e * (0.06 + 0.03 * e);
            }
        }
        // Thermal and pressure gaps also strain the suit's power.
        let strain = f64::from(gap[crate::equipment::HEAT] + gap[crate::equipment::COLD] + gap[crate::equipment::PRESSURE]);
        self.battery = (self.battery - dt * strain * 0.02).max(0.0);
        let radiation_damage = ((self.dose_msv - 300.0) / 300.0).clamp(0.0, 2.0);
        let liquid = self.liquid_dps * (if suit.hot_use < 1.0 { 0.5 } else { 1.0 });
        let acid = radiation_damage
            + hazard_dps
            + liquid
            + if self.weather == Weather::AcidRain {
                0.15
            } else {
                0.0
            };
        dt * (acid
            + if self.oxygen == 0.0 { 4.0 } else { 0.0 }
            + if self.battery == 0.0 && heating > 0.0 {
                heating
            } else {
                0.0
            })
    }

    /// How far each hazard exceeds the worn suit's protection (0 = safe).
    pub fn hazard_gap(&self) -> [u8; 5] {
        std::array::from_fn(|i| self.hazards[i].saturating_sub(self.suit.protection[i]))
    }

    pub fn sky_rgb(&self) -> [f64; 3] {
        let day = match self.weather {
            Weather::Clear => [0.12, 0.24, 0.38],
            Weather::DustStorm => [0.36, 0.19, 0.07],
            Weather::AcidRain => [0.20, 0.23, 0.09],
            Weather::CryoBlizzard => [0.28, 0.34, 0.38],
            Weather::Rain => [0.17, 0.21, 0.26],
            Weather::Fog => [0.26, 0.29, 0.31],
            Weather::AshFall => [0.22, 0.18, 0.16],
            Weather::MethaneRain => [0.34, 0.22, 0.10],
            Weather::VolatileSnow => [0.30, 0.36, 0.42],
            Weather::ElectricStorm => [0.10, 0.11, 0.14],
            Weather::IonStorm => [0.10, 0.26, 0.16],
        };
        day.map(|c| 0.002 + c * self.daylight)
    }
}

/// Length of a day on planet `seed`, seconds.
pub fn day_period_of(seed: u64) -> f64 {
    900.0 + unit_float(mix64(seed)) * 1800.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sun_daylight_and_clock_remain_consistent() {
        let mut env = Environment::new(42);
        for phase in [0.0, 0.25, 0.5, 0.75] {
            env.set_day_fraction(phase, [1.0, 0.0, 0.0]);
            assert!((env.sun_direction().length() - 1.0).abs() < 1e-10);
            assert!((env.daylight - env.sun_direction().x.max(0.0)).abs() < 1e-10);
        }
        env.set_day_fraction(0.5, [1.0, 0.0, 0.0]);
        assert_eq!(env.daylight, 0.0);
        env.set_day_fraction(0.0, [1.0, 0.0, 0.0]);
        assert_eq!(env.daylight, 1.0);
    }
    /// Weathers seen over `epochs` 120 s windows for a v8 class.
    fn climate(class: Option<u8>, airless: bool, epochs: usize) -> HashMap<Weather, usize> {
        let mut env = Environment::new(77);
        env.climate_class = class;
        env.airless = airless;
        let mut seen = HashMap::new();
        for _ in 0..epochs {
            // One tick per 120 s epoch (dt is capped at 0.05 per call).
            env.time_s += 120.0;
            env.tick(0.01, [1.0, 0.0, 0.0], 0.0, 250.0, true);
            *seen.entry(env.weather).or_insert(0) += 1;
        }
        seen
    }
    use std::collections::HashMap;

    #[test]
    fn the_next_weather_is_the_one_that_comes() {
        let mut env = Environment::new(0xA37F << 48 | 77);
        env.living = true;
        let at = [6.0e6, 0.0, 0.0];
        let mut kinds = std::collections::HashSet::new();
        for _ in 0..200 {
            env.time_s += 70.0;
            let (next, wait) = env.next_weather(at, 290.0).unwrap();
            assert!(wait > 0.0 && wait <= 120.0);
            env.time_s += wait;
            env.tick(0.01, at, 0.0, 290.0, true);
            assert_eq!(env.weather, next);
            kinds.insert(next);
        }
        assert!(kinds.len() > 1);
        env.refuge_k = Some(302.0);
        env.tick(0.01, at, 0.0, 200.0, true);
        assert_eq!(env.temperature_k, 302.0);
        env.weather_lock = Some(Weather::Rain);
        assert!(env.next_weather(at, 290.0).is_none());
    }

    #[test]
    fn v8_family_climates_follow_their_worlds() {
        let storm = climate(Some(57), false, 400);
        assert!(storm[&Weather::ElectricStorm] > 300, "permanent storm world: {storm:?}");
        let titan = climate(Some(21), false, 400);
        assert!(titan.contains_key(&Weather::MethaneRain), "{titan:?}");
        let volcanic = climate(Some(9), false, 400);
        assert!(volcanic.contains_key(&Weather::AshFall), "{volcanic:?}");
        let frozen = climate(Some(7), false, 400);
        assert!(frozen.contains_key(&Weather::VolatileSnow), "{frozen:?}");
        let radiation = climate(Some(16), false, 400);
        assert!(radiation.contains_key(&Weather::IonStorm), "{radiation:?}");
        // No air, no weather, whatever the family.
        assert_eq!(climate(Some(57), true, 50).keys().collect::<Vec<_>>(), vec![&Weather::Clear]);
        // Legacy worlds never see v8 weathers.
        let legacy = climate(None, false, 400);
        assert!(legacy.keys().all(|w| matches!(w, Weather::Clear | Weather::CryoBlizzard)), "{legacy:?}");
    }

    #[test]
    fn ion_storms_raise_the_dose_faster() {
        // Same seed and clock: the radiation world (ion storms) and the storm
        // world (no ion storms) differ only in their weather table.
        let mut radiation = Environment::new(5);
        radiation.climate_class = Some(16);
        let mut calm = Environment::new(5);
        calm.climate_class = Some(57);
        let (mut a, mut b) = (0.0, 0.0);
        for _ in 0..40 {
            radiation.time_s += 120.0;
            calm.time_s += 120.0;
            radiation.tick(0.05, [1.0, 0.0, 0.0], 0.0, 280.0, true);
            calm.tick(0.05, [1.0, 0.0, 0.0], 0.0, 280.0, true);
            if radiation.weather == Weather::IonStorm {
                a = radiation.dose_msv;
                b = calm.dose_msv;
                break;
            }
        }
        assert!(a > b * 2.0, "ion storm dose {a} vs {b}");
    }

    #[test]
    fn deterministic_weather_and_mass_cost() {
        let mut a = Environment::new(42);
        let mut b = Environment::new(42);
        a.tick(0.05, [1.0, 0.0, 0.0], 0.0, 250.0, true);
        b.tick(0.05, [1.0, 0.0, 0.0], 1.0, 250.0, true);
        assert_eq!(a.weather, b.weather);
        assert!(b.oxygen < a.oxygen);
        assert!(a.battery < 100.0);
    }
    /// A temperate world with a biosphere gets water rain and fog, never a
    /// dust storm; a dead one never gets water rain.
    #[test]
    fn living_temperate_worlds_rain_instead_of_dust() {
        let mut seen = std::collections::HashSet::new();
        for living in [true, false] {
            let mut env = Environment::new(7);
            env.living = living;
            for step in 0..4000 {
                env.time_s = f64::from(step) * 120.0;
                env.tick(0.05, [1.0, 0.0, 0.0], 0.0, 290.0, true);
                assert!(!(living && env.weather == Weather::DustStorm));
                assert!(!(!living && matches!(env.weather, Weather::Rain | Weather::Fog)));
                seen.insert((living, env.weather));
            }
        }
        assert!(seen.contains(&(true, Weather::Rain)));
        assert!(seen.contains(&(true, Weather::Fog)));
        assert!(seen.contains(&(false, Weather::DustStorm)));
    }

    #[test]
    fn planet_hazards_follow_temperature_pressure_and_class() {
        use crate::universe::star_system::StarSystem;
        // The starter system has a world a bare suit survives on.
        let start = StarSystem::generate_version(424242, 8, true);
        assert!(
            start.planets.iter().any(|p| planet_hazards(p) == [0; 5]),
            "starter system must contain a safe world"
        );
        let (mut hot, mut airless, mut harsh) = (0, 0, 0);
        for seed in 0..300u64 {
            for p in StarSystem::generate_version(seed * 7919 + 3, 8, false).planets {
                let h = planet_hazards(&p);
                assert!(h.iter().all(|v| *v <= 5), "{h:?}");
                let air = p.atmosphere();
                if air.surface_pressure_pa / 101_325.0 < 0.01 {
                    airless += 1;
                    assert_eq!(h[crate::equipment::PRESSURE], 2, "vacuum needs a sealed suit");
                    assert!(h[crate::equipment::RADIATION] >= 2, "no air, no shielding");
                }
                if air.surface_temperature_k >= 900.0 {
                    hot += 1;
                    assert_eq!(h[crate::equipment::HEAT], 5);
                }
                harsh += usize::from(h.iter().any(|v| *v >= 4));
            }
        }
        assert!(airless > 0 && hot > 0 && harsh > 0, "airless {airless} hot {hot} harsh {harsh}");
    }

    #[test]
    fn uncovered_hazards_hurt_progressively_and_a_matching_mark_stops_it() {
        let damage = |hazard: u8, mark: u16| {
            let mut env = Environment::new(3);
            env.hazards = [hazard, 0, 0, 0, 0];
            let mut suit = [0; crate::equipment::SUIT_SLOTS];
            suit[1] = crate::equipment::MARK_BASE + mark;
            env.suit = crate::equipment::calculate(&suit);
            let hurt = env.tick(1.0, [1.0, 0.0, 0.0], 0.0, 290.0, true);
            (hurt, env.battery)
        };
        let (safe, safe_battery) = damage(3, 3);
        let (one, _) = damage(3, 2);
        let (three, low_battery) = damage(3, 0);
        // Same seed and weather: only the hazard gap differs.
        assert!(one > safe, "gap 1 must hurt: {one} vs {safe}");
        assert!(three - safe > 3.0 * (one - safe), "progressive, not linear");
        assert!(low_battery < safe_battery, "thermal gaps drain the battery");
        // Inside the ship nothing hurts, whatever the gap.
        let mut env = Environment::new(3);
        env.hazards = [5; 5];
        assert_eq!(env.tick(1.0, [1.0, 0.0, 0.0], 0.0, 290.0, false), 0.0);
    }

    #[test]
    fn shelter_preserves_resources_and_night_is_dark() {
        let mut env = Environment::new(1);
        env.tick(0.05, [-1.0, 0.0, 0.0], 1.0, 230.0, false);
        assert_eq!(env.oxygen, 100.0);
        assert_eq!(env.battery, 100.0);
        assert!(env.sky_rgb().iter().all(|c| *c < 0.01));
    }
}
