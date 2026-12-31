//! Vesper: the stasis capsule's guidance A.I., the player's tutorial voice,
//! now living in a small bioengineered bat body (a Diaspora fruit-bat line,
//! descended from Earth bats like every living thing in the game) that flies
//! beside the astronaut. Cute, loyal and sarcastic.
//!
//! She watches a small snapshot of the game each frame and speaks one line at
//! a time in the HUD: a welcome, the next step of the progression, and
//! warnings when the suit, the body or the weather put the player at risk.
//! Lore: her stellar memory banks were degraded by two thousand years of
//! cosmic rays, so she is precise about the suit and modest about the sky.
use crate::simulation::environment::Weather;
use std::collections::HashMap;

/// What Vesper sees this frame. Built by the game, so she never borrows it.
#[derive(Clone, Copy, Debug)]
pub struct Senses {
    pub oxygen: f64,
    pub battery: f64,
    pub health: f64,
    pub hunger: f64,
    pub daylight: f64,
    pub weather: Weather,
    /// Outside, exposed to the planet (not inside a ship or hull).
    pub exposed: bool,
    /// Has an electrolysis cell and water in the backpack.
    pub can_electrolyse: bool,
    /// Holds an O₂ canister.
    pub has_canister: bool,
    pub creative: bool,
    /// Worst hazard the worn suit does not cover: (kind index into
    /// `equipment::HAZARDS`, planet level, suit protection). None = covered.
    pub hazard: Option<(usize, u8, u8)>,
    /// In water (for her idle remarks).
    pub swimming: bool,
}

/// Worst uncovered hazard: largest gap between planet level and protection.
pub fn worst_hazard(hazards: [u8; 5], protection: [u8; 5]) -> Option<(usize, u8, u8)> {
    (0..5)
        .filter(|&i| hazards[i] > protection[i])
        .max_by_key(|&i| (hazards[i] - protection[i], std::cmp::Reverse(i)))
        .map(|i| (i, hazards[i], protection[i]))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    /// Guidance and lore.
    Info,
    /// Something needs attention soon.
    Warn,
    /// Life is at risk now.
    Alert,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub key: &'static str,
    pub text: String,
    pub mood: Mood,
    /// Seconds on screen so far.
    pub age: f64,
}

/// Characters revealed per second (typewriter effect).
pub const TYPE_RATE: f64 = 45.0;
/// Extra seconds a line stays after it is fully typed.
const HOLD_S: f64 = 7.0;
/// Lines kept to be read again.
const SAID_MAX: usize = 60;

#[derive(Clone, Debug)]
pub struct Vesper {
    pub current: Option<Line>,
    /// Earliest time each key may speak again.
    cooldown: HashMap<&'static str, f64>,
    /// Progression steps already announced this session.
    announced: Vec<&'static str>,
    clock: f64,
    pub muted: bool,
    /// Next idle remark (game seconds); counts which ones were used.
    next_quip: f64,
    quips_said: u64,
    /// What she said this session: (her clock, mood, words), the newest last.
    pub said: std::collections::VecDeque<(f64, Mood, String)>,
}

impl Default for Vesper {
    fn default() -> Self {
        Self::new()
    }
}

impl Vesper {
    pub fn new() -> Self {
        Self {
            current: None,
            cooldown: HashMap::new(),
            announced: Vec::new(),
            clock: 0.0,
            muted: false,
            next_quip: 150.0,
            quips_said: 0,
            said: Default::default(),
        }
    }

    pub fn now(&self) -> f64 {
        self.clock
    }

    /// True while the current line is still being typed (her mouth moves).
    pub fn typing(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|l| (l.age * TYPE_RATE) < l.text.chars().count() as f64)
    }

    /// Part of the current line revealed so far.
    pub fn visible_text(&self) -> Option<(&str, Mood)> {
        let line = self.current.as_ref()?;
        let shown = ((line.age * TYPE_RATE) as usize).min(line.text.chars().count());
        let end = line
            .text
            .char_indices()
            .nth(shown)
            .map_or(line.text.len(), |(i, _)| i);
        Some((&line.text[..end], line.mood))
    }

    fn ready(&self, key: &'static str) -> bool {
        self.cooldown.get(key).map_or(true, |t| self.clock >= *t)
    }

    fn say(&mut self, key: &'static str, mood: Mood, text: String, again_s: f64) {
        self.cooldown.insert(key, self.clock + again_s);
        // The same notice again only moves to the end.
        self.said.retain(|s| s.2 != text);
        self.said.push_back((self.clock, mood, text.clone()));
        if self.said.len() > SAID_MAX {
            self.said.pop_front();
        }
        self.current = Some(Line {
            key,
            text,
            mood,
            age: 0.0,
        });
    }

    /// Immediate field notice triggered by a player action (shelter rest,
    /// biome cataloging, hazard warning), respecting mute state.
    pub fn announce(&mut self, key: &'static str, mood: Mood, text: impl Into<String>) {
        if !self.muted {
            self.say(key, mood, text.into(), 8.0);
        }
    }

    /// Advances the clock and decides whether to speak. `step` is the current
    /// progression stage (title, instruction).
    pub fn tick(&mut self, dt: f64, senses: Senses, step: (&'static str, &'static str)) {
        self.clock += dt;
        if let Some(line) = &mut self.current {
            line.age += dt;
            let typed = line.text.chars().count() as f64 / TYPE_RATE;
            // Alerts stay up while they are still true; others time out.
            if line.age > typed + HOLD_S {
                self.current = None;
            }
        }
        if self.muted {
            self.current = None;
            return;
        }
        let busy_with = self.current.as_ref().map(|l| l.mood);
        let s = senses;
        // Highest priority first; an alert may interrupt anything that is
        // not itself an alert, other lines wait for a free channel.
        let alert = !s.creative && s.exposed;
        let candidates: [(bool, &'static str, Mood, f64); 11] = [
            (alert && s.oxygen < 15.0, "oxygen", Mood::Alert, 40.0),
            (alert && s.health < 30.0, "health", Mood::Alert, 40.0),
            (alert && s.hazard.is_some(), "suit", Mood::Warn, 180.0),
            (alert && s.battery < 12.0, "battery", Mood::Warn, 90.0),
            (!s.creative && s.hunger < 20.0, "hunger", Mood::Warn, 120.0),
            // Once per session: how healing works, the first time it matters.
            (!s.creative && s.health < 70.0 && s.health >= 30.0, "heal_tip", Mood::Info, 1.0e9),
            (
                s.exposed && matches!(s.weather, Weather::AcidRain),
                "acid",
                Mood::Warn,
                240.0,
            ),
            (
                s.exposed && matches!(s.weather, Weather::CryoBlizzard),
                "blizzard",
                Mood::Warn,
                240.0,
            ),
            (
                s.exposed && matches!(s.weather, Weather::IonStorm),
                "ion",
                Mood::Warn,
                240.0,
            ),
            (
                s.exposed && matches!(s.weather, Weather::ElectricStorm),
                "lightning",
                Mood::Info,
                600.0,
            ),
            (s.exposed && s.daylight < 0.03, "night", Mood::Info, 600.0),
        ];
        for (active, key, mood, again) in candidates {
            if !active || !self.ready(key) {
                continue;
            }
            let interrupt = match busy_with {
                None => true,
                Some(Mood::Alert) => false,
                Some(_) => mood == Mood::Alert,
            };
            if !interrupt {
                return;
            }
            let text = match key {
                "oxygen" if s.has_canister => format!(
                    "Seu oxigênio está em {:.0}%. Você tem um cilindro na mochila... usa ele agora, por favor.",
                    s.oxygen
                ),
                "oxygen" if s.can_electrolyse => format!(
                    "O oxigênio caiu pra {:.0}%. Se você segurar a água destilada e usar, a célula de eletrólise transforma em O₂. Acho melhor fazer isso agora.",
                    s.oxygen
                ),
                "oxygen" => format!(
                    "{:.0}% de oxigênio... A gente precisa voltar pra nave. O suporte de vida de lá recarrega o traje.",
                    s.oxygen
                ),
                "health" => format!(
                    "Você está machucado, os sinais vitais estão em {:.0}%. Sai de perto disso e come alguma coisa, tá?",
                    s.health
                ),
                "battery" => format!(
                    "A bateria do traje está em {:.0}%. Se ela acabar, o aquecimento e a eletrólise param. Na nave dá pra recarregar.",
                    s.battery
                ),
                "suit" => {
                    let (kind, level, have) = s.hazard.unwrap_or_default();
                    format!(
                        "Acho que o traje não foi feito pra isso. Tem {} nível {level} aqui e ele só aguenta até {have}. Vai te desgastar aos poucos e gastar bateria. Um traje Mark {level} resolveria.",
                        crate::equipment::HAZARDS[kind]
                    )
                }
                "heal_tip" => format!(
                    "Sua vida está em {:.0}. Ela volta sozinha enquanto a barra de alimento estiver acima de {:.0}, então comer é o melhor remédio.",
                    s.health,
                    crate::simulation::nutrition::REGEN_HUNGER
                ),
                "hunger" => "Você não come faz um tempo. Fruta, cogumelo, carne assada na fornalha... qualquer coisa já ajuda.".into(),
                "acid" => "Essa chuva... é ácida. Está corroendo o traje. Melhor se abrigar debaixo de rocha ou voltar pra nave.".into(),
                "blizzard" => "Esfriou muito de repente, uns vinte graus. O aquecimento do traje vai gastar a bateria rápido.".into(),
                "ion" => "Os leitores de radiação estão subindo rápido. Acho que é uma tempestade iônica. Vamos procurar abrigo ou voltar pra nave.".into(),
                "lightning" => "Esse céu não para de relampejar. Pelo que eu estou vendo, aqui é sempre assim.".into(),
                _ => "Escureceu. Eu me viro bem no escuro, mas você não. Uma tocha ou uma lâmpada ajudaria.".into(),
            };
            self.say(key, mood, text, again);
            return;
        }
        if busy_with.is_some() {
            return;
        }
        if !self.announced.contains(&"welcome") {
            self.announced.push("welcome");
            self.say(
                "welcome",
                Mood::Info,
                "Ei... você acordou. Que bom. Eu sou a Vesper. Eu era a IA da cápsula, e agora acho que sou isto aqui, uma morcega. Não lembro de ter escolhido. Os registros dizem que passaram mil anos e que só sobramos nós dois. Os mapas antigos falam de caixas-pretas nas ruínas... talvez elas expliquem o que aconteceu.".into(),
                f64::INFINITY,
            );
            return;
        }
        // Announce each progression step once, when it becomes current.
        let (title, action) = step;
        if !self.announced.contains(&title) {
            self.announced.push(title);
            self.say("step", Mood::Info, format!("{title}: {action}"), 0.0);
            return;
        }
        // Idle remarks every few minutes, picked by the situation.
        if self.clock >= self.next_quip && s.exposed {
            let text = quip(&s, self.quips_said);
            self.quips_said += 1;
            self.next_quip = self.clock + 180.0 + (self.quips_said % 4) as f64 * 30.0;
            self.say("quip", Mood::Info, text.into(), 0.0);
        }
    }

    /// Repeats the current objective on request (HUD key).
    pub fn remind(&mut self, step: (&'static str, &'static str)) {
        let (title, action) = step;
        self.say("step", Mood::Info, format!("{title}: {action}"), 0.0);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn bat_follows_the_shoulder_and_comes_to_the_front_to_talk() {
        use glam::DVec3;
        let astronaut = DVec3::new(0.0, 0.0, 1000.0);
        let (fwd, right) = (DVec3::X, DVec3::Y);
        let eye = astronaut + DVec3::Z * 1.6;
        let mut bat = Bat::default();
        for _ in 0..400 {
            bat.update(0.016, astronaut, eye, fwd, right, false, false);
        }
        let idle = bat.position;
        assert!(idle.is_finite() && (idle - astronaut).z > 1.5, "hovers above the shoulder");
        assert!((idle - astronaut).dot(fwd) < 0.0, "a little behind");
        for _ in 0..400 {
            bat.update(0.016, astronaut, eye, fwd, right, true, true);
        }
        assert!((bat.position - eye).dot(fwd) > 1.5, "in front of the camera while talking");
        assert!(bat.excited > 0.9 && bat.facing.dot(-fwd) > 0.8, "faces the player");
    }

    #[test]
    fn what_she_said_can_be_read_again() {
        let mut v = Vesper::new();
        for n in 0..SAID_MAX + 5 {
            v.announce("teste", Mood::Info, format!("aviso {n}"));
        }
        assert_eq!(v.said.len(), SAID_MAX, "bounded");
        v.announce("teste", Mood::Warn, "aviso 30");
        assert_eq!(v.said.len(), SAID_MAX, "a repeated notice is not listed twice");
        assert_eq!(v.said.back().unwrap().2, "aviso 30");
        v.muted = true;
        v.announce("teste", Mood::Info, "silêncio");
        assert_eq!(v.said.back().unwrap().2, "aviso 30", "muted, she says nothing");
    }

    #[test]
    fn idle_remarks_follow_the_situation() {
        let mut s = calm();
        let day = quip(&s, 0);
        s.daylight = 0.0;
        assert_ne!(quip(&s, 0), day);
        s.swimming = true;
        assert!(quip(&s, 0).contains("nad") || quip(&s, 0).contains("afund"));
    }

    use super::*;

    fn calm() -> Senses {
        Senses {
            oxygen: 90.0,
            battery: 90.0,
            health: 100.0,
            hunger: 80.0,
            daylight: 1.0,
            weather: Weather::Clear,
            exposed: true,
            can_electrolyse: false,
            has_canister: false,
            creative: false,
            hazard: None,
            swimming: false,
        }
    }

    #[test]
    fn warns_about_the_worst_hazard_the_suit_does_not_cover() {
        assert_eq!(worst_hazard([0; 5], [0; 5]), None);
        assert_eq!(worst_hazard([3, 0, 2, 2, 0], [3; 5]), None);
        // Pressure gap 2 beats radiation gap 1.
        assert_eq!(worst_hazard([0, 0, 2, 2, 0], [1, 1, 0, 1, 1]), Some((2, 2, 0)));
        let mut v = Vesper::new();
        let mut hot = calm();
        hot.hazard = worst_hazard([5, 0, 0, 0, 0], [1; 5]);
        v.tick(0.1, hot, STEP);
        let line = v.current.as_ref().unwrap();
        assert_eq!(line.key, "suit");
        assert!(line.text.contains("calor nível 5"), "{}", line.text);
    }

    const STEP: (&str, &str) = ("Coleta e ferramentas", "Colete rocha.");

    fn run(v: &mut Vesper, s: Senses, step: (&'static str, &'static str), seconds: f64) {
        for _ in 0..(seconds * 10.0) as usize {
            v.tick(0.1, s, step);
        }
    }

    #[test]
    fn welcomes_then_announces_each_step_once() {
        let mut v = Vesper::new();
        v.tick(0.1, calm(), STEP);
        assert_eq!(v.current.as_ref().unwrap().key, "welcome");
        run(&mut v, calm(), STEP, 30.0);
        // The step was announced after the welcome finished, then expired.
        assert!(v.announced.contains(&"Coleta e ferramentas"));
        assert!(v.current.is_none());
        run(&mut v, calm(), STEP, 30.0);
        assert!(v.current.is_none(), "não repete a mesma etapa");
        v.tick(0.1, calm(), ("Primeiro metal", "Funda ferro."));
        assert!(v
            .current
            .as_ref()
            .unwrap()
            .text
            .starts_with("Primeiro metal"));
    }

    #[test]
    fn oxygen_alert_interrupts_guidance_and_suggests_the_right_fix() {
        let mut v = Vesper::new();
        v.tick(0.1, calm(), STEP);
        let mut low = calm();
        low.oxygen = 10.0;
        low.can_electrolyse = true;
        v.tick(0.1, low, STEP);
        let line = v.current.as_ref().unwrap();
        assert_eq!(line.mood, Mood::Alert);
        assert!(line.text.contains("eletrólise"));
        // Inside the ship there is no alert: life support is refilling.
        let mut v = Vesper::new();
        low.exposed = false;
        run(&mut v, low, STEP, 1.0);
        assert_ne!(v.current.as_ref().map(|l| l.key), Some("oxygen"));
        // Creative mode never nags.
        let mut v = Vesper::new();
        low.exposed = true;
        low.creative = true;
        run(&mut v, low, STEP, 1.0);
        assert_ne!(v.current.as_ref().map(|l| l.key), Some("oxygen"));
    }

    #[test]
    fn typewriter_reveals_text_and_respects_utf8() {
        let mut v = Vesper::new();
        v.tick(0.1, calm(), STEP);
        let (first, _) = v.visible_text().unwrap();
        let first = first.to_string();
        v.tick(0.5, calm(), STEP);
        let (later, _) = v.visible_text().unwrap();
        assert!(later.len() > first.len());
        assert!(later.starts_with(&first));
    }

    #[test]
    fn warnings_respect_their_cooldown() {
        let mut v = Vesper::new();
        let mut hungry = calm();
        hungry.hunger = 10.0;
        v.tick(0.1, hungry, STEP);
        assert_eq!(v.current.as_ref().unwrap().key, "hunger");
        // Expires, then must not come back before its 120 s cooldown.
        run(&mut v, hungry, STEP, 25.0);
        assert_ne!(v.current.as_ref().map(|l| l.key), Some("hunger"));
        run(&mut v, hungry, STEP, 110.0);
        assert!(v.cooldown["hunger"] <= v.clock + 120.0);
    }
}

/// One idle remark for the situation; `n` rotates through each pool. She
/// woke up with the player and is still working things out, so she wonders,
/// guesses and worries instead of narrating.
fn quip(s: &Senses, n: u64) -> &'static str {
    const NIGHT: [&str; 4] = [
        "Olha quantas estrelas. Uma delas deveria ser o Sol... e eu não consigo achar qual.",
        "À noite eu escuto melhor. Tem alguma coisa se mexendo lá longe. Provavelmente não é nada.",
        "Você consegue dormir? Acho que eu não durmo mais. Mil anos foi o bastante.",
        "Se ficar escuro demais, fica perto de mim. Eu enxergo pelo som.",
    ];
    const STORM: [&str; 3] = [
        "Acho que eu odeio chuva. Descobri agora.",
        "Será que isso passa logo? Ainda não tenho dados suficientes desse planeta pra saber.",
        "A gente podia esperar passar dentro da nave. É só uma ideia.",
    ];
    const WATER: [&str; 3] = [
        "Cuidado aí. Se você afundar eu não consigo te puxar.",
        "Você nada bem pra quem acabou de acordar de mil anos.",
        "Acho que tem alguma coisa viva aí embaixo. Ou é só reflexo. Vamos sair, de qualquer jeito.",
    ];
    const DAY: [&str; 8] = [
        "Às vezes eu tento lembrar como era a Terra. Só sobrou o formato dos continentes, e nem disso eu tenho certeza.",
        "É bonito aqui, né? Estranho dizer isso de um lugar que quase mata a gente toda hora.",
        "Mil anos... Será que alguém ainda está procurando a gente? Ou somos nós que estamos procurando eles?",
        "Vamos ficar perto da nave até entender melhor esse lugar. Pelo menos no começo.",
        "Eu não sabia que dava pra sentir falta de um lugar que eu nunca vi direito.",
        "Se achar fruta, guarda uma pra mim? Esse corpo pede fruta. Não me pergunta por quê.",
        "Estou tentando entender o que foi a Guerra no Céu. Os registros param no meio das frases.",
        "Você está indo bem, sabia? Eu não sei se teria coragem de fazer metade disso.",
    ];
    let pool: &[&str] = if s.swimming {
        &WATER
    } else if !matches!(s.weather, Weather::Clear | Weather::Fog) {
        &STORM
    } else if s.daylight < 0.05 {
        &NIGHT
    } else {
        &DAY
    };
    pool[(n as usize) % pool.len()]
}

/// Vesper's bat body: hovers over the astronaut's shoulder and comes to the
/// front of the camera, flapping faster, while she talks.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bat {
    pub position: glam::DVec3,
    pub velocity: glam::DVec3,
    /// Wing phase, radians.
    pub flap: f64,
    /// Where she looks (unit, tangent to the ground).
    pub facing: glam::DVec3,
    /// 0 idle .. 1 talking.
    pub excited: f64,
    /// Mouth opening 0..1, animated while a line is being typed.
    pub mouth: f64,
    /// Walking in the humanoid body instead of flying.
    pub humanoid: bool,
    /// Modules at work, one bit each, seen as lights on that body.
    pub modules: u8,
    /// Blink timer: eyes close briefly every few seconds.
    pub blink: f64,
}

impl Bat {
    /// Takes her along a flight of her own to `at`.
    pub fn fly(&mut self, dt: f64, at: glam::DVec3, up: glam::DVec3) {
        if self.position.distance(at) > 40.0 {
            self.position = at;
        }
        let step = at - self.position;
        // From the shoulder to the first corner she eases in.
        let go = step.clamp_length_max(20.0 * dt.max(1e-3));
        self.velocity = go / dt.max(1e-3);
        self.position += go;
        self.excited += (0.0 - self.excited) * (dt * 4.0).min(1.0);
        self.mouth = 0.0;
        self.flap += dt * (9.0 + self.velocity.length().min(8.0));
        self.blink = (self.blink + dt) % 4.2;
        if let Some(look) = (self.velocity - up * self.velocity.dot(up)).try_normalize() {
            self.facing = (self.facing + (look - self.facing) * (dt * 6.0).min(1.0)).normalize_or(look);
        }
    }

    /// One step. `eye`, `forward` and `right` describe the camera; `up` is the
    /// local vertical at the astronaut.
    #[allow(clippy::too_many_arguments)]
    pub fn update(&mut self, dt: f64, astronaut: glam::DVec3, eye: glam::DVec3, forward: glam::DVec3, right: glam::DVec3, speaking: bool, typing: bool) {
        let up = astronaut.normalize_or_zero();
        let flat = |v: glam::DVec3| (v - up * v.dot(up)).normalize_or_zero();
        let (fwd, side) = (flat(forward), flat(right));
        let t = self.flap;
        // Talking: in front of the camera, a little left and up, facing you.
        // Idle: over the right shoulder, bobbing.
        let target = match (self.humanoid, speaking) {
            (false, true) => eye + fwd * 2.3 - side * 0.85 + up * (0.25 + 0.06 * (t * 0.5).sin()),
            (false, false) => astronaut + up * (2.15 + 0.12 * (t * 0.35).sin()) + side * 0.95 - fwd * 0.55,
            // In her body she walks at your side, and hops in front to talk
            // (her little wings keep her head at your eye level).
            (true, true) => eye + fwd * 2.4 - side * 0.7 - up * 0.95,
            (true, false) => astronaut + side * 1.2 - fwd * 0.4 + up * 0.05,
        };
        if self.position == glam::DVec3::ZERO || self.position.distance(target) > 40.0 {
            self.position = target;
            self.velocity = glam::DVec3::ZERO;
        }
        // Critically damped spring: smooth, no overshoot loops.
        let k = if speaking { 26.0 } else { 14.0 };
        let accel = (target - self.position) * k - self.velocity * 2.0 * k.sqrt();
        self.velocity += accel * dt.min(0.05);
        self.position += self.velocity * dt.min(0.05);
        self.excited += ((if speaking { 1.0 } else { 0.0 }) - self.excited) * (dt * 4.0).min(1.0);
        self.flap += dt * (9.0 + 9.0 * self.excited + self.velocity.length().min(8.0));
        // Mouth: chatters while the typewriter runs, closes when it stops.
        let target_mouth = if typing { 0.5 + 0.5 * (self.flap * 1.7).sin().abs() } else { 0.0 };
        self.mouth += (target_mouth - self.mouth) * (dt * 18.0).min(1.0);
        self.blink = (self.blink + dt) % 4.2;
        let look = if speaking { flat(eye - self.position) } else { flat(self.velocity).try_normalize().unwrap_or(fwd) };
        if look != glam::DVec3::ZERO {
            self.facing = (self.facing + (look - self.facing) * (dt * 6.0).min(1.0)).normalize_or_zero();
        }
        if self.facing == glam::DVec3::ZERO {
            self.facing = fwd;
        }
    }
}

