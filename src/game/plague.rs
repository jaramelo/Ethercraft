//! Plant diseases in play: spores on the boots, outbreaks that the player
//! starts far away, and the samples and brew that end them.
use super::*;
use crate::{
    comfort::BIOFUNGICIDE,
    ecomemory::YEAR_S,
    plague::{self, Outbreak, Spores, Strain, SAMPLES, WIDEST_M},
    universe::{food_plants, props::{Prop, PropKind, SOLID_PROP}, species, succession::{Scar, Stage, Upset}},
    vesper::Mood,
};
use std::sync::Arc;

const ROUND_S: f64 = 1.0;
/// Seconds of walking among sick plants until spores stick.
const STICK_S: f64 = 12.0;
/// Seconds that spores live on a suit.
const LIVE_S: f64 = 2400.0;
/// In water they are gone in this many seconds.
const WASH_S: f64 = 4.0;
/// Farther than this from where they came from, spores start something new.
const FAR_M: f64 = 1500.0;
/// Chance to infect per second of walking, and per plant picked.
const SHED_STEP: f64 = 0.008;
const SHED_PICK: f64 = 0.08;
/// Fewer plants around than this and nothing takes hold.
const MEADOW: usize = 90;
/// Battery to clean the suit in the airlock.
pub const CLEAN_BATTERY: f64 = 15.0;
/// What crops under a front keep of their growth.
const BLIGHTED: f64 = 0.4;

#[derive(Default)]
pub struct Watch {
    round: f64,
    contact: f64,
    rolls: u64,
    walked: Option<DVec3>,
    pub scars: Arc<[Scar]>,
    /// Changes with `scars`.
    pub stamp: usize,
    told: std::collections::HashSet<u64>,
}

fn leafy(p: &Prop) -> bool {
    p.cutout != SOLID_PROP && matches!(p.kind, PropKind::Grass | PropKind::Fern | PropKind::Reeds | PropKind::Flower | PropKind::Shrub)
}

impl Game {
    /// Outbreaks of this planet, the closest first.
    pub fn outbreaks(&self) -> Vec<Outbreak> {
        let mut all: Vec<Outbreak> = self.progress.memory.plague.outbreaks.iter().filter(|o| o.planet == self.planet.seed).copied().collect();
        all.sort_by(|a, b| a.at.distance(self.astronaut).total_cmp(&b.at.distance(self.astronaut)));
        all
    }

    /// The outbreak whose ground this is, sick or already healing.
    pub fn outbreak_at(&self, at: DVec3) -> Option<Outbreak> {
        let year = self.world_year();
        self.outbreaks().into_iter().find(|o| o.ended.is_none() && o.scar().since_at(at, year).is_some_and(|y| y < 40.0))
    }

    /// The strain shedding spores at a place.
    pub fn strain_at(&self, at: DVec3) -> Option<Strain> {
        let (planet, year) = (self.planet.seed, self.world_year());
        if !self.environment.living || !crate::universe::formation::v14(planet) {
            return None;
        }
        let (scar, stage) = self.scar_at(at)?;
        match scar.upset {
            Upset::Blight if scar.since(year) < plague::SHEDS_YEARS => {
                let k = food_plants::temperature(planet, self.planet.radius_m, scar.center);
                Some(Strain::wild(planet, scar.hash, k))
            }
            Upset::Rust | Upset::Wilt | Upset::Rot if stage == Stage::Bare => self.outbreaks().into_iter().find(|o| o.key() == scar.hash && o.ended.is_none()).map(|o| o.strain),
            _ => None,
        }
    }

    pub(super) fn refresh_plague(&mut self) {
        let scars = if self.environment.living { plague::scars(&self.progress.memory.plague.outbreaks, self.planet.seed) } else { Vec::new() };
        if scars[..] != self.plague.scars[..] {
            self.plague.scars = scars.into();
            self.plague.stamp += 1;
        }
        self.biosphere.sick = self.unwell();
    }

    /// Land that a disease or an escaped crop holds.
    pub fn unwell(&self) -> Arc<[Scar]> {
        if self.feral.scars.is_empty() {
            return self.plague.scars.clone();
        }
        self.plague.scars.iter().chain(self.feral.scars.iter()).copied().collect()
    }

    pub(super) fn tick_plague(&mut self, dt: f64) {
        let book = &mut self.progress.memory.plague;
        if let Some(s) = &mut book.spores {
            // They sleep in the cold of the ship and die in water.
            let pace = if self.mode != Mode::Foot { 0.0 } else if self.swimming { 1.0 / WASH_S } else { 1.0 / LIVE_S };
            s.load -= dt * pace;
            if s.load <= 0.0 {
                book.spores = None;
                if self.swimming {
                    self.vesper.announce("spores", Mood::Info, "A água levou os esporos. Suas botas estão limpas.");
                }
            }
        }
        self.plague.round += dt;
        if self.plague.round < ROUND_S {
            return;
        }
        let past = std::mem::take(&mut self.plague.round);
        self.refresh_plague();
        let here = self.astronaut;
        let moved = self.plague.walked.replace(here).is_some_and(|p| (0.5..40.0).contains(&p.distance(here)));
        if self.mode != Mode::Foot || self.swimming || !self.environment.living {
            self.plague.contact = 0.0;
            return;
        }
        match self.strain_at(here) {
            Some(strain) => {
                self.point_out(strain);
                if moved {
                    self.plague.contact += past;
                }
                if self.plague.contact >= STICK_S {
                    self.plague.contact = 0.0;
                    self.pick_up(strain);
                }
            }
            None => {
                self.plague.contact = 0.0;
                if moved {
                    self.shed(SHED_STEP * past);
                }
            }
        }
    }

    fn point_out(&mut self, strain: Strain) {
        if self.plague.told.insert(strain.id) {
            let known = self.progress.memory.plague.understood(strain.id);
            let hint = if known { "Já sabemos tratar esta." } else { "Colha umas plantas daqui para eu estudar, e lave as botas antes de ir longe." };
            self.vesper.announce("plague", Mood::Warn, format!("Há uma praga ativa aqui: {}. Ela mata {}. {hint}", strain.name(), strain.victims()));
        }
    }

    fn pick_up(&mut self, strain: Strain) {
        let (planet, at) = (self.planet.seed, self.astronaut);
        let book = &mut self.progress.memory.plague;
        if book.immune.contains(&strain.id) {
            return;
        }
        let fresh = book.spores.is_none_or(|s| s.strain.id != strain.id);
        book.spores = Some(Spores { strain, planet, at, load: 1.0 });
        if fresh {
            self.vesper.announce("spores", Mood::Warn, format!("Suas botas estão cheias de esporos de {}. Entre na água ou limpe o traje na nave. Se andar longe assim, você leva a praga junto.", strain.name()));
        }
    }

    /// Carried spores may take hold where the player walks or picks.
    fn shed(&mut self, chance: f64) {
        let Some(s) = self.progress.memory.plague.spores else { return };
        let (planet, at, year) = (self.planet.seed, self.astronaut, self.world_year());
        if !crate::universe::formation::v14(planet) || s.planet == planet && s.at.distance(at) < FAR_M {
            return;
        }
        self.plague.rolls += 1;
        let roll = crate::core::seed::unit_float(crate::core::seed::mix64(self.environment.time_s.to_bits() ^ self.plague.rolls.rotate_left(32)));
        if roll >= chance * s.load || self.nearby_props.iter().filter(|p| leafy(p)).count() < MEADOW {
            return;
        }
        let biome = self.generator.biome_at(to_core(at));
        let fits = species::inhabited(planet, biome) && s.strain.takes_at(food_plants::temperature(planet, self.planet.radius_m, at));
        // Land that somebody looks after resists.
        let kept = crate::restoration::head_start(&self.restoration.care, at) > 0.0;
        let ground = at.normalize() * self.generator.surface_radius(to_core(at), self.planet.radius_m);
        if fits && !kept && at.distance(ground) < 12.0 && self.progress.memory.plague.start(planet, s.strain, ground, year) {
            self.plague.told.insert(s.strain.id);
            self.refresh_plague();
            self.vesper.announce("outbreak", Mood::Alert, format!("As plantas aqui estão murchando. {} pegou, e veio nas suas botas. Em alguns anos ela toma tudo em volta, se ninguém tratar.", s.strain.name()));
            self.chronicle(format!("{} chegou a uma terra nova nas botas do explorador.", s.strain.name()));
        }
    }

    /// Every plant picked can be a sample, or leave spores behind.
    pub(super) fn touch_plant(&mut self, prop: &Prop) {
        if !leafy(prop) {
            return;
        }
        let Some(strain) = self.strain_at(prop.position) else {
            self.shed(SHED_PICK);
            return;
        };
        let book = &mut self.progress.memory.plague;
        let known = book.understood(strain.id);
        if book.sample(strain.id) {
            self.progress.xp += 60;
            self.sounds.push(crate::audio::Sfx::Confirm);
            self.vesper.announce("plague_known", Mood::Info, format!("Entendi {}. Um biofungicida serve: 1 adubo, 4 fibras vegetais e 1 vidro na bancada. Use no chão doente.", strain.name()));
            self.chronicle(format!("{} foi estudada e já tem tratamento.", strain.name()));
        } else if !known {
            let n = book.read(strain.id);
            self.chat.print(format!("Amostra de {}: {n} de {SAMPLES}.", strain.name()));
        }
    }

    /// Right click with the brew. None: something else is in hand.
    pub fn use_biofungicide(&mut self) -> Option<bool> {
        let held = self.inventory.slots[self.inventory.selected];
        if held.count == 0 || held.id != BIOFUNGICIDE {
            return None;
        }
        let year = self.world_year();
        let Some(o) = self.outbreak_at(self.astronaut) else {
            let wild = self.strain_at(self.astronaut).is_some();
            self.chat.print(if wild { "Esta praga nasceu aqui e já vai passar sozinha. O remédio é para as que se espalham." } else { "Não há praga se espalhando neste chão." });
            return Some(false);
        };
        let name = o.strain.name();
        if !self.progress.memory.plague.understood(o.strain.id) {
            let n = self.progress.memory.plague.read(o.strain.id);
            self.chat.print(format!("Ainda não conhecemos {name}: colha plantas na borda doente ({n} de {SAMPLES} amostras)."));
            return Some(false);
        }
        self.inventory.consume_selected();
        self.sounds.push(crate::audio::Sfx::Plant);
        let need = o.cure(year);
        let Some(note) = self.progress.memory.plague.outbreaks.iter_mut().find(|n| n.key() == o.key()) else { return Some(false) };
        note.doses = note.doses.saturating_add(1);
        if note.doses < need {
            let left = need - note.doses;
            self.chat.print(format!("{name}: faltam {left} dose(s). Quanto maior a praga, mais doses ela pede."));
            return Some(true);
        }
        note.ended = Some(year);
        let book = &mut self.progress.memory.plague;
        if !book.immune.contains(&o.strain.id) {
            book.immune.push(o.strain.id);
        }
        book.spores = book.spores.filter(|s| s.strain.id != o.strain.id);
        self.progress.xp += 150;
        self.refresh_plague();
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.vesper.announce("plague_end", Mood::Info, format!("{name} parou de avançar. O que já secou volta com o tempo, mais rápido do que voltaria sozinho. E o seu traje não carrega mais esporos dela."));
        self.chronicle(format!("{name} foi contida a {:.0} m de onde começou.", o.front(year)));
        Some(true)
    }

    /// The airlock of a ship cleans the suit.
    pub fn clean_suit(&mut self) -> &'static str {
        if self.mode == Mode::Foot {
            return "A limpeza fica na câmara de ar da nave.";
        }
        if self.environment.battery < CLEAN_BATTERY {
            return "Bateria insuficiente para a limpeza.";
        }
        if self.progress.memory.plague.spores.take().is_none() {
            return "O traje já está limpo.";
        }
        self.environment.battery -= CLEAN_BATTERY;
        "Traje limpo: nenhum esporo desce com você."
    }

    /// What a front leaves to the crops of a place in the open.
    pub(super) fn blight(&self, at: DVec3) -> f64 {
        let year = self.world_year();
        let sick = self.plague.scars.iter().any(|s| s.since_at(at, year).is_some_and(|y| y < 2.0)) && crate::restoration::head_start(&self.restoration.care, at) == 0.0;
        if sick { BLIGHTED } else { 1.0 }
    }

    /// When a front reaches a place: years from now.
    pub(super) fn front_due(&self, o: &Outbreak, at: DVec3) -> Option<f64> {
        let (year, scar) = (self.world_year(), o.scar());
        if o.ended.is_some() || scar.since_at(at, year).is_some() {
            return None;
        }
        let past = scar.since_at(at, year + 200.0)?;
        Some(200.0 - past)
    }

    /// What the diseases did since `left`.
    pub(super) fn plague_news(&mut self, left: f64) -> Vec<String> {
        self.refresh_plague();
        let (then, now) = (left / YEAR_S, self.world_year());
        let mut news: Vec<String> = self.outbreaks().iter().filter_map(|o| {
            let (was, is, name) = (o.front(then), o.front(now), o.strain.name());
            match o.ended {
                None if is > was + 1.0 && is >= WIDEST_M => Some(format!("{name} avançou até {is:.0} m de onde começou e perdeu a força.")),
                None if is > was + 1.0 => Some(format!("{name} já chega a {is:.0} m de onde começou, e ainda avança.")),
                Some(e) if then - e < 40.0 && now - e >= 20.0 => Some(format!("A terra que {name} tinha secado está verde de novo.")),
                _ => None,
            }
        }).collect();
        news.truncate(3);
        news
    }

    /// `/praga`: an outbreak that has been here for some years.
    pub fn force_outbreak(&mut self, years: f64) -> String {
        let (planet, radius, year) = (self.planet.seed, self.planet.radius_m, self.world_year());
        if !self.environment.living || !crate::universe::formation::v14(planet) {
            return "Só em mundos vivos de universos v14 ou mais novos.".into();
        }
        let up = self.astronaut.normalize();
        let at = up * self.generator.surface_radius(to_core(up), radius);
        let strain = Strain::wild(planet, at.x.to_bits() ^ year.to_bits(), food_plants::temperature(planet, radius, at));
        if !self.progress.memory.plague.start(planet, strain, at, year - years) {
            return "Já há uma praga a menos de 3 km daqui.".into();
        }
        self.refresh_plague();
        let when = if years < 1.0 { "acabou de chegar".into() } else { format!("chegou aqui há {years:.0} ano(s)") };
        format!("{} {when}: mata {} e avança {:.0} m por ano.", strain.name(), strain.victims(), strain.pace())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::inventory::Stack;

    /// On living ground of a modern world, with a meadow in sight.
    pub fn meadow() -> Game {
        for planet in (0..60_u64).flat_map(|s| crate::universe::star_system::StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x504c), 17, true).planets) {
            if !planet.landable() || !crate::universe::ecology::biosphere(planet.seed) {
                continue;
            }
            let mut g = Game::new(planet, 17);
            g.mode = Mode::Foot;
            g.inventory.set_creative(false);
            for i in 0..12 {
                settle(&mut g, DVec3::new(1.0, 0.02 * f64::from(i), 0.05));
                if g.nearby_props.iter().filter(|p| leafy(p)).count() > 150 && g.scar_at(g.astronaut).is_none() {
                    return g;
                }
            }
        }
        panic!("no meadow");
    }

    pub fn settle(g: &mut Game, dir: DVec3) {
        let up = dir.normalize();
        g.astronaut = up * (g.generator.surface_radius(to_core(up), g.planet.radius_m) + 1.0);
        g.nearby_props = crate::universe::ground_cover::discover(g.planet.seed, g.planet.radius_m, g.astronaut);
    }

    fn walk(g: &mut Game, seconds: usize) {
        let side = crate::universe::v10::frame(g.astronaut.normalize()).0;
        for i in 0..seconds {
            g.astronaut += side * if i % 2 == 0 { 2.0 } else { -2.0 };
            g.environment.time_s += 1.0;
            g.tick_plague(1.0);
        }
    }

    #[test]
    fn boots_carry_a_disease_to_new_land_unless_they_are_washed() {
        let mut g = meadow();
        assert!(g.force_outbreak(0.0).contains("mata"));
        let home = g.astronaut;
        let strain = g.strain_at(home).expect("sick from the first day");
        walk(&mut g, 14);
        assert_eq!(g.progress.memory.plague.spores.map(|s| s.strain), Some(strain));
        walk(&mut g, 60);
        assert_eq!(g.progress.memory.plague.outbreaks.len(), 1, "nothing new so close");
        // Washed: walking far does nothing.
        g.swimming = true;
        walk(&mut g, 5);
        g.swimming = false;
        assert!(g.progress.memory.plague.spores.is_none());
        g.progress.memory.plague.spores = Some(Spores { strain, planet: g.planet.seed ^ 1, at: home, load: 1.0 });
        // The same meadow stands for land far away from the source.
        g.progress.memory.plague.outbreaks.clear();
        g.refresh_plague();
        walk(&mut g, 1500);
        let found = g.outbreaks();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].strain, strain);
        assert!(g.progress.memory.chronicle.iter().any(|e| e.text.contains(&strain.name())));
        // Too hot for it there: nothing happens.
        g.progress.memory.plague = Default::default();
        g.progress.memory.plague.spores = Some(Spores { strain: Strain { k: strain.k + 60.0, ..strain }, planet: 1, at: home, load: 1.0 });
        g.refresh_plague();
        walk(&mut g, 1500);
        assert!(g.outbreaks().is_empty());
        // The ship keeps them alive until the suit is cleaned.
        g.progress.memory.plague.spores = Some(Spores { strain, planet: 1, at: home, load: 0.5 });
        g.mode = Mode::Ship;
        g.environment.battery = 50.0;
        walk(&mut g, 3000);
        assert!(g.progress.memory.plague.spores.is_some());
        assert!(g.clean_suit().starts_with("Traje limpo") && g.environment.battery < 36.0);
    }

    #[test]
    fn samples_lead_to_a_cure_that_stops_the_front() {
        let mut g = meadow();
        g.force_outbreak(10.0);
        let (o, year) = (g.outbreaks()[0], g.world_year());
        let hold = |g: &mut Game, n: u32| {
            g.inventory.selected = 0;
            g.inventory.slots[0] = Stack { id: BIOFUNGICIDE, count: n as _, wear: 0 };
        };
        hold(&mut g, 9);
        assert_eq!(g.use_biofungicide(), Some(false), "not understood yet");
        // The front is where samples are.
        let side = crate::universe::v10::frame(o.at.normalize()).0;
        let edge = (0..900).map(|i| (o.at + side * f64::from(i)).normalize() * o.at.length()).filter(|p| g.strain_at(*p) == Some(o.strain)).last().expect("no front");
        assert!(g.strain_at(o.at).is_none(), "the middle is past it");
        let mut plant = *g.nearby_props.iter().find(|p| leafy(p)).unwrap();
        plant.position = edge;
        for _ in 0..SAMPLES {
            g.touch_plant(&plant);
        }
        assert!(g.progress.memory.plague.understood(o.strain.id));
        assert!(g.blight(edge) < 1.0 && g.blight(o.at) == 1.0);
        let beyond = (o.at + side * (o.front(year) + 300.0)).normalize() * o.at.length();
        let due = g.front_due(&o, beyond).expect("it is coming");
        assert!((1.0..30.0).contains(&due), "{due}");
        let used = o.cure(year);
        for i in 1..=used {
            assert_eq!(g.use_biofungicide(), Some(true));
            assert_eq!(g.outbreaks()[0].ended.is_some(), i == used);
        }
        assert!(g.front_due(&g.outbreaks()[0], beyond).is_none());
        g.pick_up(o.strain);
        assert!(g.progress.memory.plague.spores.is_none(), "the suit is treated");
        let left = g.world_clock();
        g.progress.years += 30.0;
        assert!(g.scar_at(beyond).is_none_or(|s| s.0.hash != o.key()));
        assert!(g.plague_news(left).join(" ").contains("verde de novo"));
    }

    #[test]
    fn an_outbreak_left_alone_is_found_larger_and_emptier() {
        let mut g = meadow();
        g.force_outbreak(0.0);
        let (o, left) = (g.outbreaks()[0], g.world_clock());
        assert!(g.plague_news(left).is_empty());
        let (east, north) = crate::universe::v10::frame(o.at.normalize());
        g.progress.years += 8.0;
        let front = o.front(g.world_year());
        assert!(front > 200.0 && g.plague_news(left).join(" ").contains("ainda avança"));
        let count = |all: &[Prop]| all.iter().filter(|p| leafy(p) && o.strain.upset().takes(p.kind)).count();
        // The part of the front that crosses a meadow.
        let (sick, props) = (0..24)
            .filter_map(|k| {
                let turn = east * (f64::from(k) * 0.26).cos() + north * (f64::from(k) * 0.26).sin();
                let p = (0..900).map(|i| (o.at + turn * f64::from(i)).normalize()).find(|p| g.strain_at(*p * o.at.length()).is_some())?;
                let p = p * g.generator.surface_radius(to_core(p), g.planet.radius_m);
                Some((p, crate::universe::ground_cover::discover(g.planet.seed, g.planet.radius_m, p)))
            })
            .max_by_key(|(_, props)| count(props))
            .expect("no front");
        let mut left_over = props.clone();
        crate::universe::succession::grow_back(&mut left_over, &g.plague.scars, &[], g.world_year());
        assert!(count(&left_over) * 4 < count(&props) * 3, "{} of {}", count(&left_over), count(&props));
        // A place that restoration looks after does not feel it.
        g.restoration.care = vec![crate::restoration::Care { a: sick, b: sick, reach: 50.0, years: 40.0, full: 0.0 }].into();
        assert!(g.scar_at(sick).is_none() && g.blight(sick) == 1.0);
    }
}
