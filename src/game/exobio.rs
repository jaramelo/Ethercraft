//! Exobiology in play: what the phyla do to the astronaut, the scanner,
//! climbing and riding titans, their marks on the ground and their yields.
use super::*;
use crate::{
    biomatter,
    simulation::{
        exobio::{Edit, Senses, State, Voice, HOLLOW, OPEN},
        titans::{Contact, Titan, Worm, WormEvent, WormState, TERRITORY_M},
    },
    universe::{
        exobio::{self as life, Act, Element, ExobiologySpawnContext, Home, Id, Place, Plan, Quirk},
        exobio_body::{GLOWS, HARD},
        megaslots::{self, Use},
    },
    voxel::block::Voxel,
};

/// Titans are simulated and drawn from here.
const TITAN_REACH_M: f64 = 5_500.0;
const CLIMB_M_S: f64 = 8.0;

/// The one that hunts ships.
const HUNTER: u64 = 0x4a45_5457_0000;

/// The scanner's four lines.
#[derive(Clone, Debug)]
pub struct Reading {
    pub profile: life::ExobiologyEntityProfile,
    pub title: String,
    pub domain: String,
    pub resource: String,
    pub action: String,
    pub danger: bool,
}

fn clips(voice: Voice) -> &'static [crate::audio::mix::Clip] {
    use crate::audio::mix::Clip::File as F;
    match voice {
        Voice::Growl => &[F("creatures/truffler_calm1.ogg"), F("creatures/pig_angry1.ogg"), F("monsters/mobs_dirtmonster.ogg")],
        Voice::Shriek => &[F("monsters/mobs_spider.ogg"), F("creatures/asp_angry1.ogg")],
        Voice::Crackle => &[F("ambience/lightning_1.ogg"), F("monsters/mobs_mesemonster.ogg")],
        Voice::Dissonance => &[F("monsters/mobs_oerkki.ogg"), F("creatures/wendigo_angry2.ogg")],
        Voice::Snap => &[F("combat/sword_out.ogg"), F("blocks/default_dig_choppy.1.ogg")],
        Voice::Roar => &[F("creatures/ogre_angry1.ogg"), F("monsters/mobs_dungeonmaster.ogg")],
        Voice::Chime => &[F("creatures/fungome_calm1.ogg"), F("blocks/default_ice_dig.1.ogg")],
    }
}
const THUD: &[crate::audio::mix::Clip] = &[crate::audio::mix::Clip::File("ambience/thunder.ogg")];

impl Game {
    pub(crate) fn feet(&self) -> DVec3 {
        let torso = if self.crouched { crate::core::player::PLAYER_CROUCH_TORSO_HEIGHT_M } else { crate::core::player::PLAYER_TORSO_HEIGHT_M };
        self.astronaut - self.astronaut.normalize_or_zero() * torso
    }

    /// Local chemistry and scenery for the viability filter.
    pub fn exo_context(&self, at: DVec3, underground: bool) -> ExobiologySpawnContext {
        use crate::universe::{anomalies, biome::BiomeClass, ecology, ruins, star_system::StarKind, tectonics};
        let (seed, radius) = (self.planet.seed, self.planet.radius_m);
        let air = self.planet.atmosphere();
        let up = at.normalize();
        let floor = self.generator.macro_surface_radius(to_core(up), radius) - radius;
        let sea = self.generator.sea().map(|(_, level)| level);
        let class = self.generator.biome_at(to_core(at)).class();
        let zone = anomalies::zone_at(seed, radius, at);
        let day = self.environment.time_s / self.environment.day_period_s().max(1.0);
        let ruin = ruins::nearest(&self.generator, radius, at, 1).map_or(f64::MAX, |p| p.distance(at));
        let weather = self.environment.weather;
        use crate::simulation::environment::Weather as W;
        ExobiologySpawnContext {
            gravity_g: self.gravity_ratio() as f32,
            temp_k: crate::universe::climate_v10::ambient_k(seed, air.surface_temperature_k, at, radius, day) as f32,
            pressure_atm: (air.surface_pressure_pa / 101_325.0) as f32,
            radiation_msv_h: if class == BiomeClass::RadiationWorld || zone.is_some_and(|z| z.hazard == anomalies::Hazard::Radiation) { 2.0 } else { 0.0 },
            war_ruin_density: match ruin { d if d < 140.0 => 1.0, d if d < 450.0 => 0.35, _ => 0.0 },
            seismic_activity: if tectonics::eruption(seed, at, radius, day).is_some() { 1.0 } else if air.surface_temperature_k > 420.0 { 0.7 } else { 0.35 },
            living: self.environment.living,
            known: crate::universe::exobio::known(seed),
            place: Place {
                underground,
                depth: sea.map_or(0.0, |s| (s - floor).max(0.0)) as f32,
                height: floor as f32,
                night: self.environment.daylight < 0.15,
                storm: matches!(weather, W::DustStorm | W::ElectricStorm | W::IonStorm | W::CryoBlizzard) || self.environment.extreme.is_some(),
                lush: self.environment.living && ecology::sample(seed, to_core(at)).forest > 0.35,
                shore: sea.is_some_and(|s| (floor - s).abs() < 5.0),
                anomaly: zone.is_some() || anomalies::anomaly(seed).is_some(),
                bright_star: crate::universe::planet_context::get(seed).is_some_and(|c| c.star != StarKind::RedDwarf),
            },
        }
    }

    pub(crate) fn senses(&self) -> Senses {
        use crate::simulation::environment::Weather as W;
        let up = self.astronaut.normalize_or_zero();
        let pace = (self.foot_velocity - up * self.foot_velocity.dot(up)).length();
        let vibration = if self.mode != Mode::Foot || self.creative_flying || self.exo.riding.is_some() {
            0.0
        } else if self.arm_active > 0.5 {
            5.0
        } else if self.crouched || pace < 0.4 || !self.grounded {
            0.0
        } else if pace > 5.0 {
            3.0
        } else {
            1.0
        };
        let vibration = vibration * self.gear_cut(crate::compendium::K::Hush);
        Senses {
            player: self.feet(),
            eye: self.eye_position(),
            look: self.forward_direction(),
            vibration,
            noise: if self.shot_rings > 0.0 && self.mode == Mode::Foot { 90.0 } else { vibration * crate::simulation::exobio::CARRY_M },
            crouched: self.crouched,
            charge: self.environment.battery / 100.0,
            peaceful: self.mode != Mode::Foot || self.inventory.creative && !self.creative_mobs,
            night: self.environment.daylight < 0.15,
            storm: matches!(self.environment.weather, W::ElectricStorm | W::IonStorm | W::DustStorm | W::CryoBlizzard),
            wind: self.air.felt(),
            rod: None,
            gravity: self.player_gravity(),
        }
    }

    pub(super) fn tick_exobiology(&mut self, dt: f64, stream: &ChunkStreamer) {
        if self.mode == Mode::Mothership || !crate::universe::formation::v10(self.planet.seed) {
            self.exo.clear();
            return;
        }
        if self.exo.planet != self.planet.seed {
            self.exo.clear();
            self.exo.planet = self.planet.seed;
        }
        let mut s = self.senses();
        self.tick_titans(dt, &s);
        self.tick_auras(dt, &s);
        if self.mode != Mode::Foot {
            self.chase_ship(dt);
            return;
        }
        let radius = self.planet.radius_m;
        let time = self.environment.time_s;
        let mut exo = std::mem::take(&mut self.exo);
        let surface = self.generator.surface_radius(to_core(s.player), radius);
        let underground = s.player.length() < surface - 6.0;
        let loaded = |p: DVec3| stream.chunks.contains_key(&stream.grid.chunk(p));
        let solid = |p: DVec3| stream.voxel_at(p, &self.generator, radius).is_solid();
        if exo.creatures.iter().any(|c| c.state == State::Alert && c.position.distance(s.player) < 30.0) {
            let up = s.player.normalize();
            let (east, north) = crate::universe::v10::frame(up);
            s.rod = (0..9 * 9 * 6).map(|i| s.player + east * f64::from(i % 9 - 4) + north * f64::from(i / 9 % 9 - 4) + up * (f64::from(i / 81) - 0.5)).find(|p| {
                let id = stream.voxel_at(*p, &self.generator, radius).id;
                [Voxel::TITANIUM_PLATE.id, Voxel::STEEL.id, crate::voxel::block::WIRE].contains(&id)
            });
        }
        // QA scenery captures must not be walked over.
        if std::env::var_os("AETHER_VISUAL_CLEAR").is_none() {
            // Deep down it is always the same hour, whatever the sky does.
            let sheltered = underground && crate::universe::formation::v14(self.planet.seed);
            let hour = Senses { night: s.night && !sheltered, storm: s.storm && !sheltered, wind: if underground { DVec3::ZERO } else { s.wind }, ..s };
            exo.populate(dt, self.planet.seed, radius, &hour, underground, if sheltered { &HOLLOW } else { &OPEN }, |d| {
                let level = s.player.length() + 2.0;
                let from = if sheltered {
                    // The gallery rarely runs level: look a little up and down.
                    [0.0, -5.0, 5.0, -10.0, 10.0].into_iter().map(|h| level + h).find(|r| loaded(d * *r) && !solid(d * *r) && !solid(d * (*r - 1.0)))?
                } else if underground {
                    level
                } else {
                    self.generator.surface_radius(to_core(d), radius) + 2.0
                };
                if !loaded(d * (from - 2.5)) || underground && solid(d * from) {
                    return None;
                }
                let at = d * stream.ground_below(d, from, &self.generator, radius);
                let context = self.exo_context(at, underground);
                (!solid(at + d * 0.6)).then_some((at, context))
            }, |hash, rooted, at, context| self.nest_resident(hash, rooted, at).or_else(|| self.refuge_resident(hash, rooted, at, context)).or_else(|| self.cave_resident(hash, rooted, at, context)));
        }
        exo.see_lamps(dt, s.player, |p| {
            // Beyond loaded ground the generator would be asked cell by cell.
            let (east, north) = crate::universe::v10::frame(p.normalize());
            let ready = [east, -east, north, -north].iter().all(|d| loaded(p + *d * 13.0));
            ready.then(|| super::angling::lamp_over(stream, &self.generator, radius, p)).flatten()
        });
        let sea = self.generator.sea().map(|(_, level)| radius + level);
        let out = exo.tick(
            dt,
            time,
            &s,
            |p| loaded(p).then(|| stream.ground_below(p.normalize(), p.length(), &self.generator, radius)),
            |p| {
                if let Some(level) = sea.filter(|level| p.length() < *level) {
                    return Some(level);
                }
                // Rivers and lakes above sea level.
                let d = p.normalize();
                let wet = |h: f64| stream.voxel_at(p + d * h, &self.generator, radius).is_liquid();
                wet(0.3).then(|| p.length() + (1..12).map(f64::from).find(|h| !wet(h + 0.3)).unwrap_or(12.0))
            },
        );
        for c in exo.creatures.iter_mut().filter(|c| c.phylum().act == Act::Mimic && c.position.distance(s.player) < 60.0) {
            let under = stream.voxel_at(c.position - c.position.normalize() * 0.3, &self.generator, radius);
            c.tint = under.is_solid().then(|| crate::rendering::scene::voxel_color(under.id));
        }
        self.exo = exo;
        self.exo.slick = out.slick;
        self.exo.cushion = out.bounce;
        (self.exo.warm, self.exo.fog) = (out.warm, out.fog);
        let env = &mut self.environment;
        env.oxygen = (env.oxygen + out.oxygen).min(100.0);
        env.dose_msv = (env.dose_msv - out.shield).max(0.0);
        self.foot_velocity += out.push;
        self.camera_kick = (self.camera_kick + out.shake).min(1.0);
        for (voice, at, range) in out.voices {
            self.hear(clips(voice), if voice == Voice::Roar { 1.0 } else { 0.6 }, at, range);
        }
        for burst in out.bursts {
            self.burst(burst.0, burst.1);
        }
        if !self.inventory.creative {
            self.environment.battery = (self.environment.battery + out.battery).clamp(0.0, 100.0);
        }
        if out.blow > 0.0 {
            self.suffer(out.blow, None);
        }
        for (element, dose) in out.hazards {
            self.suffer(dose, Some(element.hazard()));
        }
        self.tick_signals(stream);
        self.scan(dt);
    }

    pub(super) fn tick_flocks(&mut self, dt: f64) {
        self.shot_rings = (self.shot_rings - dt).max(0.0);
        if self.mode != Mode::Foot {
            self.flocks = Default::default();
            return;
        }
        let s = self.senses();
        let radius = self.planet.radius_m;
        let sea = self.generator.sea().map_or(0.0, |(_, level)| radius + level);
        let sky = crate::simulation::flocks::Sky {
            player: s.player,
            seed: self.planet.seed,
            open: self.environment.living && !s.night && !s.storm && self.planet.atmosphere().surface_pressure_pa > 20_000.0,
            noises: std::iter::once((s.player, s.noise)).chain(self.exo.prey.iter().map(|p| (p.at, p.vibration * crate::simulation::exobio::CARRY_M))).chain(self.sensors.shakes().then_some((s.player, 250.0))).collect(),
            pole: self.magnetism.lode.as_ref().map(|l| l.base).filter(|b| b.distance(s.player) < 220.0).or_else(|| self.ark_roost()),
            wind: self.air.wind,
            low: self.air.falling(),
        };
        self.flocks.tick(dt, &sky, |p| self.generator.surface_radius(to_core(p), radius).max(sea));
    }

    pub(super) fn tick_flutter(&mut self, dt: f64, stream: &ChunkStreamer) {
        if self.mode != Mode::Foot {
            self.flutter = Default::default();
            return;
        }
        let s = self.senses();
        let (generator, radius) = (&self.generator, self.planet.radius_m);
        let open = self.environment.living && !s.night && !s.storm && self.planet.atmosphere().surface_pressure_pa > 20_000.0 && !self.air.strong();
        self.flutter.tick(dt, s.player, self.planet.seed, open, |p| {
            let up = p.normalize();
            let bed = stream.ground_below(up, p.length() + 2.0, generator, radius);
            // The air chunk may be absent; the ground must be there.
            if !stream.chunks.contains_key(&stream.grid.chunk(up * (bed - 0.2))) {
                return None;
            }
            let mut r = bed;
            while r < bed + 30.0 && stream.voxel_at(up * (r + 0.3), generator, radius).is_liquid() {
                r += 0.5;
            }
            Some((r, r > bed))
        });
    }

    fn hear(&mut self, clips: &'static [crate::audio::mix::Clip], volume: f32, at: DVec3, range: f64) {
        if let Some(sound) = self.sound_at(clips, volume, at, range) {
            self.sounds.push(sound);
        }
    }
    fn burst(&mut self, at: DVec3, color: [f32; 3]) {
        if self.feedback_bursts.len() < 30 {
            self.feedback_bursts.push((at, color));
        }
    }

    /// One wound: blows meet the guard and armor, elements the suit's filters.
    pub(super) fn suffer(&mut self, raw: f64, hazard: Option<usize>) {
        if self.inventory.creative || self.mode != Mode::Foot {
            return;
        }
        let shield = match hazard {
            Some(h) => 1.0 - 0.17 * f64::from(self.environment.suit.protection[h]),
            None => self.guard_damage_factor() * self.armor_factor(),
        };
        self.note_wound(hazard.map_or(Wound::Blow, Wound::Hazard), raw * shield.max(0.1));
        self.health = (self.health - raw * shield.max(0.1) * self.progress.damage_factor() * self.difficulty.factor()).max(0.0);
        if hazard.is_none() {
            self.camera_kick = (self.camera_kick + 0.7).min(1.0);
            self.hitstop = self.hitstop.max(0.05);
        }
    }

    // —— Giants ——

    fn tick_titans(&mut self, dt: f64, s: &Senses) {
        let radius = self.planet.radius_m;
        let time = self.environment.time_s;
        let here = self.position();
        self.exo.slots_clock -= dt;
        if self.exo.slots_clock <= 0.0 {
            self.exo.slots_clock = 4.0;
            let slots = megaslots::near(&self.generator, radius, here, TITAN_REACH_M);
            self.exo.titans.retain(|t| slots.iter().any(|s| s.hash == t.slot.hash));
            self.exo.worms.retain(|w| slots.iter().any(|s| s.hash == w.slot.hash));
            self.exo.riding = None;
            self.exo.trees = slots.iter().filter(|s| s.kind == Use::Tree && s.center.distance(here) < 700.0).cloned().collect();
            for slot in slots {
                let known = self.exo.titans.iter().any(|t| t.slot.hash == slot.hash) || self.exo.worms.iter().any(|w| w.slot.hash == slot.hash);
                match slot.kind {
                    _ if known => {}
                    Use::Nest if self.exo.worms.len() < 2 => self.exo.worms.push(Worm::new(slot)),
                    Use::Basin | Use::Sky | Use::Sea if self.exo.titans.len() < 3 => self.exo.titans.push(Titan::new(slot)),
                    _ => {}
                }
            }
        }
        let feet = self.feet();
        let keel = self.ship - self.ship.normalize_or_zero() * 1.3;
        let generator = &self.generator;
        let mut stomps = Vec::new();
        self.exo.riding = None;
        let mut shaded = false;
        let sun = self.environment.sun_direction();
        for (i, titan) in self.exo.titans.iter_mut().enumerate() {
            // Contact is judged on the pose the astronaut last touched.
            let on = |p: DVec3| match titan.contact(p, DVec3::ZERO) {
                Contact::Deck(r) => (r - p.length()).abs() < 0.35,
                Contact::Rise(_) => true,
                _ => false,
            };
            let standing = self.mode == Mode::Foot && !self.creative_flying && (on(feet) || self.exo.gripping && titan.contact(feet, titan.pose.base - feet) != Contact::Free);
            let parked = self.ship_velocity.length() < 3.0 && on(keel);
            stomps.extend(titan.advance(time, radius, |d| generator.macro_surface_radius(to_core(d), radius)));
            if standing {
                self.exo.riding = Some(i);
                self.astronaut = titan.carry(self.astronaut);
            }
            if parked {
                self.ship = titan.carry(self.ship);
            }
            shaded |= titan.shades(self.astronaut, sun);
        }
        self.exo.gripping = false;
        let ease = 1.0 - (-dt as f32 * 1.6).exp();
        self.exo.shade += (f32::from(u8::from(shaded)) - self.exo.shade) * ease;
        for stomp in stomps {
            let d = stomp.at.distance(here);
            let felt = (1.0 - d / (stomp.size * 1.6 + 120.0)).max(0.0);
            if felt > 0.0 && self.mode == Mode::Foot {
                self.camera_kick = (self.camera_kick + felt * felt * (stomp.size / 500.0).min(1.2)).min(1.0);
                self.hear(THUD, 0.9, stomp.at, stomp.size * 1.6 + 120.0);
            }
            if stomp.freezes && d < 140.0 {
                self.exo.edits.push(Edit::Freeze { at: stomp.at, radius: stomp.radius });
            }
            if d < 140.0 {
                let (east, north) = crate::universe::v10::frame(stomp.at.normalize());
                for i in 0..10 {
                    let a = f64::from(i) * 0.628;
                    self.burst(stomp.at + (east * a.cos() + north * a.sin()) * stomp.radius + stomp.at.normalize() * 0.6, [0.62, 0.56, 0.48]);
                }
                self.exo.edits.push(Edit::Print { at: stomp.at, radius: stomp.dent });
            }
            if self.exo.riding.is_none() && !s.peaceful && feet.distance(stomp.at) < stomp.radius {
                self.suffer(45.0, None);
                self.foot_velocity += (feet - stomp.at).normalize_or_zero() * 14.0;
            }
        }
        self.tick_worms(dt, s, feet);
        // Company: say it once per giant, long before it matters.
        let news = self.exo.titans.iter().map(|t| (t.slot.hash, t.id, t.pose.base)).chain(self.exo.worms.iter().map(|w| (w.slot.hash, w.id, w.slot.center)));
        let close = news.filter(|(h, id, at)| at.distance(here) < if life::get(*id).act == Act::Worm { TERRITORY_M } else { 2_600.0 } && !self.exo.told.contains(h)).min_by(|a, b| a.2.distance(here).total_cmp(&b.2.distance(here)));
        if let Some((hash, id, _)) = close.filter(|_| self.mode == Mode::Foot) {
            self.exo.told.insert(hash);
            let p = life::get(id);
            let text = if p.act == Act::Worm {
                format!("Território de {} ({}). Ele ouve corrida e escavação: ande agachado ou contorne.", p.name, p.latin)
            } else {
                format!("Leitura sísmica: {} ({}) por perto. A rota de migração está na bússola.", p.name, p.latin)
            };
            self.vesper.announce("exo_giant", crate::vesper::Mood::Warn, text);
        }
    }

    /// What giants do to everything around them, each in its own way.
    pub(super) fn tick_auras(&mut self, dt: f64, s: &Senses) {
        use crate::simulation::environment::Weather as W;
        if self.mode != Mode::Foot {
            return;
        }
        self.exo.aura_clock -= dt;
        let beat = self.exo.aura_clock <= 0.0;
        if beat {
            self.exo.aura_clock = 4.0;
        }
        let radius = self.planet.radius_m;
        let feet = self.feet();
        let giants = self.exo.titans.iter().map(|t| (t.id, t.pose.base, t.size));
        let trees = self.exo.trees.iter().map(|t| (t.phylum, t.center.normalize() * (radius + t.floor), f64::from(life::get(t.phylum).size)));
        let near: Vec<_> = giants.chain(trees).filter(|(_, at, size)| at.distance(feet) < size * 1.2 + 200.0).collect();
        let up = feet.normalize_or_zero();
        let (east, north) = crate::universe::v10::frame(up);
        // The same spot for everybody who stands here now.
        let now = self.planet.seed ^ (self.environment.time_s / 4.0) as u64;
        let roll = |n: u64| crate::universe::v10::unit(now, n);
        let spot = (east * (roll(1) - 0.5) + north * (roll(2) - 0.5)) * 50.0;
        for (id, at, size) in near {
            let d = at.distance(feet);
            match life::get(id).latin {
                "Solar-Goliath" if d < size * 0.9 && self.environment.daylight > 0.25 && self.exo.shade < 0.5 => self.suffer(1.8 * dt, Some(Element::Light.hazard())),
                "Glacier-Behemoth" if d < size * 0.8 => self.suffer(1.4 * dt, Some(Element::Frost.hazard())),
                "Canyon-Maw" | "Trench-Kraken" if d < size * 0.8 && d > size * 0.1 && self.exo.riding.is_none() && !s.peaceful => {
                    let to = at - feet;
                    self.foot_velocity += (to - up * to.dot(up)).normalize_or_zero() * 6.0 * dt;
                }
                "Obelisk-Walker" if beat => {
                    self.hear(THUD, 0.7, at, size * 2.0);
                    self.camera_kick = self.camera_kick.max(0.25 * (1.0 - d / (size * 1.2 + 200.0)));
                }
                "Pando-Brain" | "Solaris-Mat" if beat && s.vibration > 0.5 => {
                    self.hear(clips(Voice::Chime), 0.9, feet + spot, 80.0);
                    for i in 0..6 {
                        self.burst(feet + spot + up * f64::from(i), [0.70, 0.55, 1.0]);
                    }
                }
                "Aero-Spire" if beat && d < 220.0 && matches!(self.environment.weather, W::ElectricStorm | W::IonStorm | W::DustStorm | W::CryoBlizzard) => {
                    let hit = feet + spot;
                    self.hear(clips(Voice::Crackle), 1.0, hit, 200.0);
                    for i in 0..12 {
                        self.burst(hit + up * f64::from(i) * 2.0, Element::Bolt.color());
                    }
                    if spot.length() < 5.0 {
                        self.suffer(22.0, Some(Element::Bolt.hazard()));
                    }
                }
                // One in five beats: what falls stays on the ground.
                "Cloud-Piercer" if beat && d < 150.0 && roll(3) < 0.2 && self.party.leads() => {
                    self.drops.spawn(Voxel::ICE.id, 1, feet + spot + up * 25.0, DVec3::ZERO);
                }
                _ => {}
            }
        }
    }

    /// A supersonic wyvern now and then takes a low, fast ship for prey.
    fn chase_ship(&mut self, dt: f64) {
        let ship = self.ship;
        let speed = self.ship_velocity.length();
        let found = self.exo.creatures.iter().position(|c| c.key == HUNTER);
        let sky = self.mode == Mode::Ship && (60.0..6_000.0).contains(&self.altitude());
        let Some(i) = found else {
            let stretch = 1 + (self.environment.time_s / 120.0) as u64;
            let calm = self.inventory.creative && !self.creative_mobs;
            if !sky || calm || speed < 60.0 || self.exo.hunted == stretch || self.planet.atmosphere().surface_pressure_pa < 20_000.0 {
                return;
            }
            self.exo.hunted = stretch;
            if crate::universe::v10::unit(self.planet.seed ^ stretch, 0x4a57) < 0.3 {
                self.exo.place_one(life::find("Jet-Wyvern"), ship - self.ship_velocity / speed * 160.0);
                if let Some(c) = self.exo.creatures.last_mut() {
                    (c.key, c.velocity) = (HUNTER, self.ship_velocity);
                }
                self.vesper.announce("exo_hunter", crate::vesper::Mood::Warn, "Wyvern-Supersônico atrás da nave! Mude de rumo quando ele brilhar, ou suba.");
            }
            return;
        };
        let c = &mut self.exo.creatures[i];
        let burns = c.pursue(dt, ship, self.ship_velocity);
        let (maw, aim, flame) = (c.center(), c.aim(), c.state == State::Strike);
        if !sky || c.spent(ship) {
            self.exo.creatures.remove(i);
            return;
        }
        if flame {
            self.burst(maw + aim * ((self.environment.time_s * 9.0).fract() * 70.0), Element::Fire.color());
        }
        if burns {
            // The hull holds; the blast throws it about.
            self.ship_velocity += (aim * 14.0 - self.ship_velocity * 0.25) * dt;
            self.camera_kick = self.camera_kick.max(0.5);
        }
    }

    fn tick_worms(&mut self, dt: f64, s: &Senses, feet: DVec3) {
        let mut worms = std::mem::take(&mut self.exo.worms);
        for w in &mut worms {
            let quiet = s.peaceful && !std::env::var_os("AETHER_WORM").is_some();
            match w.tick(dt, feet, if quiet { 0.0 } else { s.vibration }) {
                WormEvent::Rumble(at) => {
                    if self.party.on {
                        self.party.deeds.push((crate::net::proto::ALL, crate::net::proto::Deed::Worm { slot: w.slot.hash, at }));
                    }
                    self.hear(THUD, 1.0, at, 400.0);
                    self.vesper.announce("exo_worm", crate::vesper::Mood::Warn, "O chão está cedendo. Saia daqui agora!");
                }
                WormEvent::Broke(at) => {
                    self.camera_kick = 1.0;
                    self.hear(clips(Voice::Roar), 1.0, at, 500.0);
                    self.exo.edits.push(Edit::Crater { at, radius: f64::from(life::profile(w.id, 0).terrain_deformation_radius), key: w.slot.hash, ores: ores(w.id) });
                    if feet.distance(at) < w.girth() * 1.5 {
                        self.suffer(38.0, None);
                        self.foot_velocity += (feet - at).normalize_or(self.right_direction()) * 13.0;
                        self.vertical_speed = 9.0;
                        self.grounded = false;
                    }
                }
                WormEvent::None => {}
            }
            match w.state {
                WormState::Rumble { at, left } => {
                    let near = (1.0 - feet.distance(at) / 160.0).max(0.0);
                    self.camera_kick = self.camera_kick.max(near * 0.35);
                    let a = left * 23.0;
                    let (east, north) = crate::universe::v10::frame(at.normalize());
                    self.burst(at + (east * a.cos() + north * a.sin()) * w.girth() + at.normalize() * 0.4, [0.66, 0.58, 0.46]);
                }
                WormState::Breach { t, .. } if t > 0.8 && w.touches(self.astronaut, 0.4) && self.exo.worm_hit <= 0.0 => {
                    self.exo.worm_hit = 1.5;
                    self.suffer(26.0, None);
                    self.vertical_speed = 7.0;
                    self.grounded = false;
                }
                _ => {}
            }
        }
        self.exo.worm_hit -= dt;
        self.exo.worms = worms;
    }

    /// Movement hook: the titan side of the ground. Returns the direction to
    /// stand on, the floor radius, and the climbing speed while holding on.
    pub(super) fn meet_titans(&mut self, up: DVec3, next: DVec3, ground: f64, standing: f64, ahead: DVec3, dt: f64) -> (DVec3, f64, Option<f64>) {
        let feet = next * (self.astronaut.length() - standing);
        for titan in &self.exo.titans {
            match titan.contact(feet, ahead) {
                Contact::Free => {}
                Contact::Deck(r) => return (next, ground.max(r), None),
                Contact::Rise(lean) => {
                    self.exo.gripping = true;
                    let next = (up * self.astronaut.length() + lean * CLIMB_M_S * dt).normalize();
                    return (next, ground, Some(CLIMB_M_S));
                }
                Contact::Around(out) => {
                    self.exo.gripping = true;
                    return ((self.astronaut + out * CLIMB_M_S * dt).normalize(), ground, Some(0.0));
                }
            }
        }
        if !self.colossi.is_empty() {
            use crate::simulation::colossus::Touch;
            match self.meet_colossi(feet, ahead) {
                Touch::Free => {}
                Touch::Floor(r) => return (next, ground.max(r), None),
                Touch::Wall => {
                    self.exo.gripping = true;
                    return (up, ground, Some(CLIMB_M_S));
                }
                Touch::Inside(out) => return ((self.astronaut + out * 6.0 * dt).normalize(), ground, None),
            }
        }
        (next, ground, None)
    }

    /// Ship hook: lowest radius the hull may take over a titan.
    pub(super) fn titan_floor(&self, keel: DVec3) -> Option<f64> {
        self.exo.titans.iter().find_map(|t| match t.contact(keel, DVec3::ZERO) {
            Contact::Deck(r) => Some(r),
            Contact::Rise(_) => Some(keel.length() + 1.0),
            _ => None,
        })
    }

    // —— Blows and yields ——

    /// A blow that met no enemy: exotic life, then worms and titans.
    pub(super) fn strike_life(&mut self, reach: f64, damage: f64) -> bool {
        let (eye, forward) = (self.eye_position(), self.forward_direction());
        if let Some((i, _)) = self.exo.aimed(eye, forward, reach) {
            self.wound_life(i, damage);
            return true;
        }
        if let Some(i) = self.exo.worms.iter().position(|w| w.touches(eye + forward * reach.min(3.5), 0.6)) {
            let w = &mut self.exo.worms[i];
            if w.yield_left > 0 {
                w.yield_left -= 1;
                let (id, left) = (w.id, w.yield_left);
                self.chip(id, HARD, eye + forward * 2.0, left);
            }
            return true;
        }
        let hit = self.exo.titans.iter().enumerate().find_map(|(i, t)| t.struck(eye, forward, reach + 1.0).map(|(p, slot)| (i, p, slot)));
        let Some((i, at, slot)) = hit else { return false };
        let t = &mut self.exo.titans[i];
        if t.yield_left > 0 {
            t.yield_left -= 1;
            let (id, left) = (t.id, t.yield_left);
            self.chip(id, slot, at, left);
        } else {
            self.sounds.push(crate::audio::Sfx::Hit);
        }
        true
    }

    pub(super) fn wound_life(&mut self, i: usize, damage: f64) {
        if self.creature_spared(i) {
            return self.hunt_refused(self.exo.creatures[i].center());
        }
        let eye = self.eye_position();
        let at = self.exo.creatures[i].center();
        let up = at.normalize();
        let push = (at - eye - up * (at - eye).dot(up)).normalize_or_zero() * 6.0;
        self.sounds.push(crate::audio::Sfx::Hit);
        self.hitstop = 0.045;
        self.camera_kick = (self.camera_kick + 0.5).min(1.0);
        self.burst(at, [0.86, 0.52, 0.34]);
        // Whoever read its tissue knows where it hurts.
        let damage = damage * if self.lab_phylum(self.exo.creatures[i].id) { 1.2 } else { 1.0 };
        let c = &mut self.exo.creatures[i];
        if c.phylum().quirk() == Some(Quirk::Charged) {
            self.environment.battery = (self.environment.battery + 8.0).min(100.0);
        }
        if let Some(track) = c.remote {
            c.flash = 0.18;
            let mob = crate::net::proto::MobId::Creature(c.key);
            self.party.deeds.push((track.owner, crate::net::proto::Deed::Hit { mob, damage, push, stun: 0.0 }));
        } else if let Some(dead) = self.exo.hurt(i, damage, push) {
            self.progress.xp += self.fell_creature(&dead);
        }
    }

    /// Loot of a slain creature; returns the experience.
    pub(crate) fn fell_creature(&mut self, dead: &crate::simulation::exobio::Creature) -> u32 {
        self.record_cave_kill(dead);
        self.record_nest_kill(dead);
        self.record_refuge_kill(dead);
        let p = dead.phylum();
        let at = dead.center();
        let up = at.normalize();
        self.pay(p.yields, 1 + (dead.size.sqrt() * 0.6) as u32, at, dead.key);
        if p.has(life::look::SHELL | life::look::METAL) {
            self.drops.spawn(biomatter::CHITIN, 1 + (dead.size / 6.0) as u32, at, up * 2.0);
        } else if p.rooted() || matches!(p.plan, Plan::Blob | Plan::Jelly) {
            self.drops.spawn(biomatter::RESIN, 1, at, up * 2.0);
        }
        if p.tier() == life::LifeScaleTier::ApexCreature || p.home == Home::Anomaly || life::profile(dead.id, 0).can_phase_teleport {
            self.drops.spawn(biomatter::CORE, 1, at, up * 2.4);
        }
        (4.0 + dead.size * 1.5).min(60.0) as u32
    }

    /// One blow on a giant: every third pays; organs (lit veins) pay a core.
    fn chip(&mut self, id: Id, slot: u8, at: DVec3, left: u32) {
        self.sounds.push(crate::audio::Sfx::Hit);
        self.camera_kick = (self.camera_kick + 0.3).min(1.0);
        self.burst(at, if slot == GLOWS { [1.0, 0.82, 0.40] } else { [0.70, 0.64, 0.56] });
        if left % 3 != 0 {
            return;
        }
        let p = life::get(id);
        self.pay(p.yields, 2, at, u64::from(left));
        let special = match slot {
            // The lagoon it carries.
            _ if p.latin == "Cradle-Titan" => crate::tools::WATER,
            GLOWS => biomatter::CORE,
            HARD => biomatter::CHITIN,
            _ if left % 2 == 0 => biomatter::CHITIN,
            _ => biomatter::RESIN,
        };
        self.drops.spawn(special, 1, at - self.forward_direction() * 0.6, at.normalize() * 2.0);
        self.progress.xp += 6;
    }

    fn pay(&mut self, yields: [u8; 3], amount: u32, at: DVec3, roll: u64) {
        let known: Vec<u16> = yields.iter().filter_map(|z| crate::fabrication::element_item(*z)).collect();
        for (i, id) in known.iter().enumerate() {
            // The first listed element is the staple; the others come and go.
            if i == 0 || (crate::core::seed::mix64(roll) >> i) & 1 == 0 {
                self.drops.spawn(*id, amount, at, at.normalize() * 2.0);
            }
        }
    }

    // —— Scanner ——

    pub fn scan_range(&self) -> f64 {
        if self.inventory.carries(biomatter::SCAN_MODULE) { 160.0 } else { 40.0 }
    }

    fn scan(&mut self, dt: f64) {
        self.exo.scan_clock -= dt;
        if self.exo.scan_clock > 0.0 {
            return;
        }
        self.exo.scan_clock = 0.2;
        let (eye, forward, range) = (self.eye_position(), self.forward_direction(), self.scan_range());
        let found = self.exo.aimed(eye, forward, range).map(|(i, _)| self.exo.creatures[i].id);
        // A titan fills the sky: it is read from as far as it is drawn.
        let found = found.or_else(|| {
            self.exo.titans.iter().find(|t| (1..80).any(|i| t.solid(eye + forward * (t.size * 0.035 * f64::from(i))))).map(|t| t.id)
        });
        let Some(id) = found else {
            self.exo.reading = None;
            return;
        };
        if self.exo.reading.as_ref().is_some_and(|r| r.profile.phylum_id == id) {
            self.exo.scan_hold += 1;
        } else {
            self.exo.scan_hold = 0;
            let context = self.exo_context(self.astronaut, false);
            self.exo.reading = Some(read(id, &context));
        }
        if self.exo.scan_hold == 4 && !self.progress.phyla.contains(&id) {
            self.progress.phyla.push(id);
            let p = life::get(id);
            let xp = match life::profile(id, 0).scale_tier { life::LifeScaleTier::TitanMegastructure => 80, life::LifeScaleTier::ApexCreature => 30, _ => 15 };
            self.progress.xp += xp;
            self.sounds.push(crate::audio::Sfx::Confirm);
            self.chat.print(format!("Filo catalogado: {} ({}) · {} de {} · +{xp} XP", p.name, p.latin, self.progress.phyla.len(), life::known(self.planet.seed)));
        }
    }

    /// Living instruments: coming close to them marks a ruin or a vein.
    fn tick_signals(&mut self, stream: &ChunkStreamer) {
        let feet = self.feet();
        let Some((key, act, name)) = self
            .exo
            .creatures
            .iter()
            .find(|c| matches!(c.phylum().act, Act::RevealRuin | Act::RevealOre) && c.position.distance(feet) < c.size * 0.5 + 3.0 && !self.exo.signaled.contains(&c.key))
            .map(|c| (c.key, c.phylum().act, c.phylum().name))
        else {
            return;
        };
        self.exo.signaled.insert(key);
        let found = if act == Act::RevealRuin {
            crate::universe::ruins::nearest(&self.generator, self.planet.radius_m, feet, 2).map(|p| (p, "sinal de ruína"))
        } else {
            super::ore_detector::nearest_ore(stream, feet, 40.0, |v| v.is_ore()).map(|(p, _)| (p, "veio mineral"))
        };
        if let Some((at, what)) = found {
            self.mark_waypoint(at);
            self.sounds.push(crate::audio::Sfx::Confirm);
            self.chat.print(format!("{name}: {what} a {:.0} m, marcado na bússola.", at.distance(feet)));
        }
    }

    /// Short warnings, only while they matter: (text, danger).
    pub fn exo_warnings(&self) -> Vec<(&'static str, bool)> {
        let mut out = Vec::new();
        let here = self.astronaut;
        if self.trial_left().is_some() {
            out.push(("PROVAÇÃO", true));
        }
        out.extend(self.deep_warning());
        if self.chill > 2.0 {
            out.push(("FRIO: MAIS LENTO", true));
        }
        if let Some(line) = &self.line {
            out.push(if line.bite > 0.0 { ("FISGOU: PUXE!", true) } else { ("LINHA NA ÁGUA", false) });
        }
        if self.exo.worms.iter().any(|w| w.state != WormState::Quiet) {
            out.push(("SISMO: VERME", true));
        } else if self.exo.worms.iter().any(|w| w.noise > 2.0) {
            out.push(("VIBRAÇÃO", true));
        } else if self.exo.titans.iter().any(|t| !t.pose.legs.is_empty() && t.pose.base.distance(here) < t.size * 1.2 + 80.0) {
            out.push(("SISMO", false));
        }
        if self.exo.fog {
            out.push(("NÉVOA VIVA", false));
        }
        if self.exo.creatures.iter().any(|c| c.phylum().home == Home::Radiation && c.position.distance(here) < 20.0) {
            out.push(("RADIAÇÃO", true));
        }
        if self.exo.gravity_factor() < 0.85 || self.exo.pace_factor() < 0.85 {
            out.push(("ANOMALIA", false));
        }
        out
    }

    // —— Marks on the land ——

    /// Applies footprints, craters and creeping colonies. Only cells that
    /// still are what the planet generated change, and never beside a build.
    pub(super) fn tick_exo_ground(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        let mut changed = 0;
        for edit in std::mem::take(&mut self.exo.edits) {
            let cells = match edit {
                Edit::Print { at, radius } => self.dent(chunks, at, radius, 1.0, None, ores(0)),
                Edit::Freeze { at, radius } => self.freeze(chunks, at, radius),
                Edit::Crater { at, radius, key, ores } => self.dent(chunks, at, radius, radius * 0.7, Some(key), ores),
            };
            changed += chunks.edit_many(&cells).unwrap_or(0);
        }
        self.exo.coat_clock -= dt;
        if self.exo.coat_clock <= 0.0 {
            self.exo.coat_clock = 5.0;
            changed += self.creep(chunks) + self.sow(chunks);
        }
        changed
    }

    pub(super) fn natural(&self, chunks: &ChunkStreamer, p: DVec3) -> Option<Voxel> {
        let radius = self.planet.radius_m;
        let v = chunks.voxel_at(p, &self.generator, radius);
        // The generator fills cells from their centre, so compare there.
        let (pos, [x, y, z]) = chunks.grid.cell(p);
        // Moss takes the place of the ground in the woods: wild, unless it is
        // among the changes that somebody made.
        if v.id == crate::simulation::block_ticks::MOSS {
            let index = crate::voxel::chunk::ChunkData::index(x.into(), y.into(), z.into()) as u16;
            let wild = chunks.store.as_ref().is_some_and(|store| store.known(self.planet.seed, pos).is_ok_and(|edits| !edits.contains_key(&index)));
            return (chunks.store.is_none() || wild).then_some(v);
        }
        let mid = chunks.grid.chunk_point(pos, f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5);
        let made = |q: DVec3| self.generator.sample_voxel(to_core(q), radius);
        // Relief slabs copy the block under them.
        let slab = v.quarters() < 4 && (v.id == made(mid).id || v.id == made(mid - mid.normalize()).id);
        (slab || v == made(mid)).then_some(v)
    }

    /// The hole of a blow; empty where somebody built.
    pub(super) fn dent(&self, chunks: &ChunkStreamer, at: DVec3, radius: f64, depth: f64, cache: Option<u64>, ores: [u16; 3]) -> Vec<(crate::voxel::chunk::ChunkPos, [u8; 3], Voxel)> {
        let up = at.normalize();
        let (east, north) = crate::universe::v10::frame(up);
        let grid = chunks.grid;
        let mut cells = std::collections::HashMap::new();
        let reach = radius.ceil() as i32 + 1;
        for x in -reach..=reach {
            for y in -reach..=reach {
                let r = f64::from(x).hypot(f64::from(y));
                let side = at + east * f64::from(x) + north * f64::from(y);
                let d = side.normalize();
                let floor = chunks.ground_below(d, at.length() + 4.0, &self.generator, self.planet.radius_m);
                let Some(top) = self.natural(chunks, d * (floor - 0.1)) else {
                    return Vec::new(); // someone built here
                };
                if r > radius || !top.is_solid() || chunks.voxel_at(d * (floor + 0.5), &self.generator, self.planet.radius_m) != Voxel::AIR {
                    continue;
                }
                let deep = depth * (1.0 - (r / radius).powi(2)).max(0.0).sqrt();
                let layers = deep.round().max(if r < radius * 0.8 { 1.0 } else { 0.0 }) as i32;
                for k in 0..=layers {
                    let p = d * (floor - 0.1 - f64::from(k));
                    let Some(v) = self.natural(chunks, p) else { return Vec::new() };
                    let (pos, xyz) = grid.cell(p);
                    let h = crate::core::seed::spatial_seed(self.planet.seed, 0x5052_494e, i64::from(xyz[0]) | (pos.x as i64) << 8, i64::from(xyz[1]) | (pos.y as i64) << 8, i64::from(xyz[2]) | (pos.z as i64) << 8);
                    let new = if k < layers {
                        Voxel::AIR
                    } else if h % 24 == 0 {
                        // The blow opens the rock: a few veins show.
                        Voxel { id: ores[(h >> 8) as usize % 3], orientation: 0, state_data: 0 }
                    } else if crate::simulation::turf::is_grass(v.id) {
                        Voxel { id: crate::simulation::turf::soil_of(v.id), orientation: 0, state_data: 0 }
                    } else {
                        continue;
                    };
                    cells.insert((pos, xyz), new);
                }
                // A worm's first crater brings an old bunker's chest up.
                if let (Some(key), 0, 0) = (cache, x, y) {
                    if crate::core::seed::mix64(key) % 2 == 0 {
                        let (pos, xyz) = grid.cell(d * (floor - 0.1 - f64::from(layers - 1)));
                        cells.insert((pos, xyz), Voxel { id: crate::voxel::block::CHEST, orientation: 0, state_data: crate::universe::ruins::RELIC_CHEST });
                    }
                }
            }
        }
        cells.into_iter().map(|((pos, xyz), v)| (pos, xyz, v)).collect()
    }

    /// The sea round a glacial foot turns to ice.
    fn freeze(&self, chunks: &ChunkStreamer, at: DVec3, radius: f64) -> Vec<(crate::voxel::chunk::ChunkPos, [u8; 3], Voxel)> {
        let Some(level) = self.generator.sea().map(|(_, level)| self.planet.radius_m + level) else { return Vec::new() };
        let (east, north) = crate::universe::v10::frame(at.normalize());
        let reach = radius.min(9.0).ceil() as i32;
        let cells: std::collections::HashSet<_> = (-reach..=reach)
            .flat_map(|x| (-reach..=reach).map(move |y| (x, y)))
            .filter(|(x, y)| x * x + y * y <= reach * reach)
            .map(|(x, y)| (at + east * f64::from(x) + north * f64::from(y)).normalize() * (level - 0.5))
            .filter(|p| chunks.chunks.contains_key(&chunks.grid.chunk(*p)) && chunks.voxel_at(*p, &self.generator, self.planet.radius_m).id == 270)
            .map(|p| chunks.grid.cell(p))
            .collect();
        cells.into_iter().map(|(pos, xyz)| (pos, xyz, Voxel::ICE)).collect()
    }

    /// A gardener leaves up to two saplings on wild grass.
    fn sow(&mut self, chunks: &mut ChunkStreamer) -> usize {
        use crate::voxel::block::{CROP, SAPLING_ORIENTATION};
        let turn = (self.environment.time_s / 5.0) as u64;
        let pick = self.exo.creatures.iter().find(|c| {
            c.phylum().quirk() == Some(Quirk::Sow) && self.exo.coated.get(&c.key).copied().unwrap_or(0) < 2 && c.position.distance(self.astronaut) < 60.0 && crate::core::seed::mix64(c.key ^ turn) % 6 == 0
        });
        let Some((key, at)) = pick.map(|c| (c.key, c.position)) else { return 0 };
        let up = at.normalize();
        let floor = chunks.ground_below(up, at.length() + 1.0, &self.generator, self.planet.radius_m);
        let grass = self.natural(chunks, up * (floor - 0.1)).is_some_and(|v| crate::simulation::turf::is_grass(v.id));
        let clear = (0..7).all(|h| chunks.voxel_at(up * (floor + 0.5 + f64::from(h)), &self.generator, self.planet.radius_m) == Voxel::AIR);
        if !grass || !clear {
            return 0;
        }
        *self.exo.coated.entry(key).or_insert(0) += 1;
        let (pos, xyz) = chunks.grid.cell(up * (floor + 0.5));
        let slot = crate::universe::arbor_life::standing(&self.generator, self.planet.radius_m, at).map_or(0, |k| k as u8 + 1);
        let planted = chunks.edit_many(&[(pos, xyz, Voxel { id: CROP, orientation: SAPLING_ORIENTATION, state_data: slot })]).unwrap_or(0);
        if planted > 0 {
            self.crops.insert((self.planet.seed, pos, xyz), 0.0);
        }
        planted
    }

    /// Symbiosis: a colony slowly coats a few natural blocks around it.
    fn creep(&mut self, chunks: &mut ChunkStreamer) -> usize {
        use crate::{rendering::spring_blocks as s, universe::geology as g, voxel::block as b};
        let pick = self.exo.creatures.iter().find_map(|c| {
            let p = c.phylum();
            let done = self.exo.coated.get(&c.key).copied().unwrap_or(0);
            let spreads = matches!(p.plan, Plan::Patch | Plan::Crystals | Plan::Jaw | Plan::Vine) && c.position.distance(self.astronaut) < 40.0;
            let coat = match (p.plan, p.home) {
                (Plan::Jaw | Plan::Vine, _) => b::FLESH_TISSUE,
                (_, Home::Salt) => g::HALITE,
                (_, Home::Volcano) => g::SULFUR,
                (_, Home::Radiation) => s::AUTUNITE,
                (_, Home::Metal | Home::Ruin) => s::IRON_OXIDE,
                (Plan::Crystals, _) => s::SELENITE,
                (_, Home::Cold | Home::Cryo) => s::MAT_GREEN,
                _ => s::MAT_ORANGE,
            };
            (spreads && done < 6).then_some((c.key, c.position, c.size, done, coat))
        });
        let Some((key, at, size, done, id)) = pick else { return 0 };
        self.exo.coated.insert(key, done + 1);
        let (east, north) = crate::universe::v10::frame(at.normalize());
        let a = f64::from(done) * 1.047 + (key % 7) as f64;
        let d = (at + (east * a.cos() + north * a.sin()) * (size * 0.4 + 0.8)).normalize();
        let floor = chunks.ground_below(d, at.length() + 2.0, &self.generator, self.planet.radius_m);
        let p = d * (floor - 0.1);
        if !self.natural(chunks, p).is_some_and(|v| v.is_solid()) {
            return 0;
        }
        let (pos, xyz) = chunks.grid.cell(p);
        chunks.edit_many(&[(pos, xyz, Voxel { id, orientation: 0, state_data: 0 })]).unwrap_or(0)
    }

    // —— Commands ——

    /// `/filo`: catalogue, nearest giant, or a specimen in front (creative).
    pub fn phylum_command(&mut self, rest: &str) -> String {
        match rest {
            "" => {
                let near: Vec<String> = self.exo.creatures.iter().map(|c| c.phylum().name.to_owned()).collect::<std::collections::BTreeSet<_>>().into_iter().take(8).collect();
                format!("Catálogo: {} de {} filos. Por perto: {}.", self.progress.phyla.len(), life::known(self.planet.seed), if near.is_empty() { "nada".into() } else { near.join(", ") })
            }
            "gigante" => {
                let slots = megaslots::near(&self.generator, self.planet.radius_m, self.astronaut, 14_000.0);
                match slots.first() {
                    None => "Nenhum gigante a menos de 14 km.".into(),
                    Some(s) => {
                        let p = life::get(s.phylum);
                        self.mark_waypoint(s.center.normalize() * (self.planet.radius_m + s.floor));
                        format!("{} ({}) a {:.1} km, marcado na bússola.", p.name, p.latin, s.center.distance(self.astronaut) / 1000.0)
                    }
                }
            }
            // Several names stand in a row, side by side.
            list if list.contains(',') => {
                let names: Vec<&str> = list.split(',').map(str::trim).collect();
                let (yaw, n) = (self.yaw, names.len() as f64);
                let mut said = Vec::new();
                for (i, name) in names.iter().enumerate() {
                    self.yaw = yaw + (i as f64 - (n - 1.0) * 0.5) * 0.42;
                    said.push(self.phylum_command(name));
                }
                self.yaw = yaw;
                said.join(" ")
            }
            _ if !self.inventory.creative => "Criar espécimes só no criativo. Use: /filo | /filo gigante".into(),
            query => {
                let want = query.to_lowercase();
                let hit = (0..life::COUNT as Id).find(|id| {
                    let p = life::get(*id);
                    p.latin.to_lowercase().contains(&want) || p.name.to_lowercase().contains(&want)
                });
                let Some(id) = hit else { return format!("Filo desconhecido: {query}") };
                let p = life::get(id);
                let (forward, _, up) = self.directions();
                let ahead = (forward - up * forward.dot(up)).normalize_or_zero();
                let gap = if p.act == Act::Worm { 60.0 } else { f64::from(p.size) }  * if p.size > 100.0 { 1.6 } else { 1.1 } + 2.5;
                let at = self.feet() + ahead * gap;
                let d = at.normalize();
                if p.tier() == life::LifeScaleTier::TitanMegastructure && p.plan != Plan::Tree && p.act != Act::Worm {
                    let floor = self.generator.macro_surface_radius(to_core(d), self.planet.radius_m) - self.planet.radius_m;
                    let kind = if p.flies() || p.home == Home::Sky { Use::Sky } else { Use::Basin };
                    let hash = crate::core::seed::mix64(at.x.to_bits());
                    self.exo.titans.insert(0, Titan::new(megaslots::Slot { hash, center: d * self.planet.radius_m, phylum: id, kind, floor }));
                    // Kept until the next slot survey would drop it.
                    self.exo.slots_clock = 600.0;
                } else if p.act == Act::Worm {
                    let floor = self.generator.macro_surface_radius(to_core(d), self.planet.radius_m) - self.planet.radius_m;
                    let mut worm = Worm::new(megaslots::Slot { hash: crate::core::seed::mix64(at.x.to_bits()), center: d * self.planet.radius_m, phylum: id, kind: Use::Nest, floor });
                    worm.call(d * (self.planet.radius_m + floor));
                    self.exo.worms.push(worm);
                    self.exo.slots_clock = 600.0;
                } else if p.plan == Plan::Tree {
                    return "Árvores-mundo só nascem com o mundo (worldgen v12): use /tp gigante.".into();
                } else {
                    self.exo.place_one(id, d * self.generator.surface_radius(to_core(d), self.planet.radius_m));
                }
                format!("{} ({}) criado.", p.name, p.latin)
            }
        }
    }

    /// `/tp gigante [nome]`: beside the nearest giant, at a distance that shows it whole.
    pub fn visit_giant(&mut self, name: &str) -> String {
        let want = name.to_lowercase();
        let slots = megaslots::near(&self.generator, self.planet.radius_m, self.astronaut, if want.is_empty() { 14_000.0 } else { 60_000.0 });
        let Some(s) = slots.iter().find(|s| {
            let p = life::get(s.phylum);
            want.is_empty() || p.latin.to_lowercase().contains(&want) || p.name.to_lowercase().contains(&want)
        }) else {
            return "Nenhum gigante assim por perto.".into();
        };
        let p = life::get(s.phylum);
        let (east, _) = crate::universe::v10::frame(s.center.normalize());
        let back = if p.act == Act::Worm { 120.0 } else { (f64::from(p.size) * 1.1).min(1_200.0) };
        let d = (s.center + east * back).normalize();
        let floor = self.generator.surface_radius(to_core(d), self.planet.radius_m).max(self.planet.radius_m + s.floor);
        self.astronaut = d * (floor + 3.0);
        self.creative_flying = true;
        self.exo.slots_clock = 0.0;
        let look = s.center - self.astronaut;
        let (e, up, n) = self.basis();
        self.yaw = (look - up * look.dot(up)).dot(e).atan2(look.dot(n));
        let place = match s.kind {
            Use::Basin => "na bacia",
            Use::Tree => "de raízes no chão",
            Use::Nest => "sob o ninho",
            Use::Sky => "no céu",
            Use::Sea => "no mar",
        };
        format!("{} ({}), {place}.", p.name, p.latin)
    }

    /// `/tp costas`: onto the back of the nearest giant.
    pub fn visit_back(&mut self) -> String {
        let here = self.astronaut;
        let near = self.exo.titans.iter().min_by(|a, b| a.pose.base.distance(here).total_cmp(&b.pose.base.distance(here)));
        let Some((at, name)) = near.and_then(|t| Some((t.back()?, life::get(t.id).name))) else {
            return "Nenhum gigante por perto. Use /tp gigante antes.".into();
        };
        self.astronaut = at + at.normalize() * 2.0;
        self.foot_velocity = DVec3::ZERO;
        self.vertical_speed = 0.0;
        self.creative_flying = false;
        format!("Nas costas de {name}.")
    }

    /// `/tp tunel`: inside the nearest worm tunnel (v12 worlds).
    pub fn visit_tunnel(&mut self) -> String {
        let radius = self.planet.radius_m;
        let nest = megaslots::near(&self.generator, radius, self.astronaut, 60_000.0).into_iter().find(|s| s.kind == Use::Nest);
        let Some(nest) = nest.filter(|_| crate::universe::formation::v12(self.planet.seed)) else {
            return "Nenhum túnel de verme por perto (só em universos v12).".into();
        };
        self.astronaut = megaslots::tunnel_axis(&self.generator, radius, &nest);
        self.creative_flying = true;
        "Dentro do túnel do verme.".into()
    }
}

/// What a worm brings up; a footprint shows the common veins.
fn ores(id: Id) -> [u16; 3] {
    use crate::{rendering::spring_blocks::BLUE_ICE, universe::geology::SULFUR, voxel::block::{COPPER_ORE, CRYSTAL_ORE, TIN_ORE}};
    match life::get(id).latin {
        "Magma-Wyrm" => [SULFUR, Voxel::BASALT.id, SULFUR],
        "Cryo-Serpent" => [BLUE_ICE, Voxel::ICE.id, BLUE_ICE],
        "Bore-Leviathan" => [Voxel::IRON_ORE.id, CRYSTAL_ORE, COPPER_ORE],
        _ => [COPPER_ORE, CRYSTAL_ORE, TIN_ORE],
    }
}

fn read(id: Id, context: &ExobiologySpawnContext) -> Reading {
    let p = life::get(id);
    let profile = life::profile(id, life::domain(id, context).unwrap_or(0));
    let family = life::DOMAINS[usize::from(life::is_apex(id))][usize::from(profile.domain_id)];
    let goods: Vec<String> = p.yields.iter().filter_map(|z| crate::fabrication::element_item(*z)).filter_map(crate::items::definition).map(|d| d.name).take(2).collect();
    Reading {
        profile,
        title: format!("{} · {}", p.name, p.latin),
        domain: format!("{family} · {} · risco {}", profile.kingdom, p.risk()),
        resource: format!("Rende {}", goods.join(", ")),
        action: format!("{}{}", p.advice(), if p.shuns_light() { " · foge de lâmpada" } else if p.seeks_light() { " · segue lâmpada" } else { "" }),
        danger: p.hostile() || p.act == Act::Titan,
    }
}
