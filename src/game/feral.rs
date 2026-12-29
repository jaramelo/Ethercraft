//! Escaped crops in play: the fields around the player, the samples that tell
//! what each was made for, and the installations that can hold them back (see
//! `universe::feral`).
use super::*;
use crate::{
    automata::{Order, Works},
    universe::{
        ecology as habitats,
        feral::{Crop, Design, Field, WIDEST_M},
        food_plants, installations,
        props::{Prop, PropKind},
        succession::Scar,
        v10::{frame, unit},
    },
    vesper::Mood,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const ROUND_S: f64 = 1.0;
/// Moving this far looks the installations up again.
const STEP_M: f64 = 250.0;
const REACH_M: f64 = WIDEST_M + STEP_M + 200.0;
/// Plants to pick before the crop is understood.
pub const SAMPLES: u8 = 5;
/// Afterwards, part of the plants that give what they were made for.
const GIVES: f64 = 0.15;
const KNOWN_XP: u32 = 60;
const CONTAINED_XP: u32 = 150;
pub const MAX_STUDIES: usize = 256;
/// Fewer plants around than this and there is nothing to notice.
const MEADOW: usize = 90;

/// What the player knows and did about one crop.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Study {
    pub planet: u64,
    pub site: u64,
    pub samples: u8,
    pub contained: bool,
}

impl Study {
    pub fn valid(&self) -> bool {
        self.samples <= SAMPLES
    }
}

#[derive(Default)]
pub struct Escapes {
    round: f64,
    /// Planet and place the list below was made for.
    seen: Option<(u64, DVec3)>,
    /// Crops of the installations around, and where each core stands.
    sites: Vec<(Crop, DVec3)>,
    pub fields: Arc<[Field]>,
    pub scars: Arc<[Scar]>,
    /// Changes with `fields`.
    pub stamp: usize,
}

/// A crop as the panels show it.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub crop: Crop,
    pub at: DVec3,
    pub works: Works,
    pub claimed: bool,
    pub reach: f64,
    pub samples: u8,
}

impl Game {
    /// An installation in a moment of the world clock.
    fn works_at(&self, site: u64, clock: f64) -> Works {
        let planet = self.planet.seed;
        let known = self.progress.memory.works.iter().find(|w| w.planet == planet && w.site == site).copied();
        known.unwrap_or_else(|| Works::wild(planet, site)).at(clock)
    }

    fn crops_within(&self, at: DVec3, reach: f64) -> Vec<(Crop, DVec3)> {
        let planet = self.planet.seed;
        if !self.environment.living || !crate::universe::formation::v14(planet) {
            return Vec::new();
        }
        let mut all: Vec<(Crop, DVec3)> = installations::within(&self.generator, self.planet.radius_m, at, reach).into_iter().filter_map(|f| Some((Crop::of(planet, f.key)?, f.at))).collect();
        all.sort_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)));
        all
    }

    fn study(&self, site: u64) -> Option<&Study> {
        self.progress.memory.feral.iter().find(|s| s.planet == self.planet.seed && s.site == site)
    }

    fn study_mut(&mut self, site: u64) -> &mut Study {
        let planet = self.planet.seed;
        let list = &mut self.progress.memory.feral;
        let i = list.iter().position(|s| s.planet == planet && s.site == site).unwrap_or_else(|| {
            if list.len() >= MAX_STUDIES {
                list.remove(0);
            }
            list.push(Study { planet, site, samples: 0, contained: false });
            list.len() - 1
        });
        &mut list[i]
    }

    fn sight(&self, crop: Crop, at: DVec3) -> Sight {
        let works = self.works_at(crop.site, self.world_clock());
        Sight {
            crop,
            at,
            works,
            claimed: self.progress.memory.works.iter().any(|w| w.planet == self.planet.seed && w.site == crop.site),
            reach: crop.reach(&works),
            samples: self.study(crop.site).map_or(0, |s| s.samples),
        }
    }

    /// The escaped crops around the player, the closest first.
    pub fn escaped(&self) -> Vec<Sight> {
        self.feral.sites.iter().map(|(c, at)| self.sight(*c, *at)).filter(|s| s.reach > 0.0).collect()
    }

    /// The crop of the installation at hand, kept in or not.
    pub fn core_crop(&self) -> Option<Sight> {
        let site = &self.works.as_ref()?.site;
        self.environment.living.then(|| Crop::of(self.planet.seed, site.key)).flatten().map(|c| self.sight(c, site.core))
    }

    pub fn field_at(&self, at: DVec3) -> Option<Field> {
        self.feral.fields.iter().find(|f| f.scar.covers(at)).copied().filter(|_| crate::restoration::head_start(&self.restoration.care, at) < 40.0)
    }

    pub(super) fn refresh_fields(&mut self) {
        let clock = self.world_clock();
        let fields: Vec<Field> = self.feral.sites.iter().filter_map(|(c, at)| c.field(*at, &self.works_at(c.site, clock))).collect();
        if fields[..] != self.feral.fields[..] {
            self.feral.scars = fields.iter().map(|f| f.scar).collect();
            self.feral.fields = fields.into();
            self.feral.stamp += 1;
        }
    }

    pub(super) fn tick_feral(&mut self, dt: f64) {
        self.feral.round += dt;
        if self.feral.round < ROUND_S {
            return;
        }
        self.feral.round = 0.0;
        let (planet, me) = (self.planet.seed, self.astronaut);
        if self.feral.seen.is_none_or(|(p, at)| p != planet || at.distance(me) > STEP_M) {
            self.feral.seen = Some((planet, me));
            self.feral.sites = self.crops_within(me, REACH_M);
        }
        self.refresh_fields();
        self.praise_containment();
        if self.mode != Mode::Foot || self.creative_flying || self.vesper.current.is_some() {
            return;
        }
        let Some(f) = self.field_at(me) else { return };
        let plants = self.nearby_props.iter().filter(|p| p.kind != PropKind::Boulder).count();
        if plants < MEADOW || !self.seen_changes.insert(f.scar.hash) {
            return;
        }
        let s = self.sight(f.crop, me);
        let text = if s.samples >= SAMPLES {
            format!("De novo {}, o {} que escapou. Já toma uns {:.0} m em volta da instalação.", f.crop.name(), f.crop.design.label(), s.reach)
        } else {
            format!("Estas plantas são todas iguais, e nenhuma é daqui. Alguém as projetou, e elas fugiram quando a energia da instalação acabou. Colha {SAMPLES} para eu entender.")
        };
        self.vesper.announce("feral", Mood::Info, text);
    }

    /// Once for each crop that the drones finished off.
    fn praise_containment(&mut self) {
        let done = self.feral.sites.iter().map(|(c, at)| self.sight(*c, *at)).find(|s| s.claimed && s.works.order == Order::Contain && s.works.dark > 0.0 && s.reach <= 0.0 && !self.study(s.crop.site).is_some_and(|k| k.contained));
        let Some(s) = done else { return };
        self.study_mut(s.crop.site).contained = true;
        self.progress.xp += CONTAINED_XP;
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.vesper.announce("feral_end", Mood::Info, format!("Os drones arrancaram o último pé de {}. As plantas daqui já voltaram. Enquanto houver energia, ele não foge outra vez.", s.crop.name()));
        self.chronicle(format!("{}, um cultivo fugido, foi contido pelos drones.", s.crop.name()));
    }

    /// Every plant picked can be a sample or, later, give what it was made for.
    pub(super) fn feral_harvest(&mut self, prop: &Prop) {
        let Some(crop) = self.feral.fields.iter().find(|f| f.owns(prop)).map(|f| f.crop) else { return };
        let study = self.study_mut(crop.site);
        if study.samples >= SAMPLES {
            if unit(prop.id, 12) < GIVES {
                let gift = self.gift(crop.design, prop);
                self.inventory.add_block(gift);
            }
            return;
        }
        study.samples += 1;
        let n = study.samples;
        if n < SAMPLES {
            self.chat.print(format!("Amostra de {}: {n} de {SAMPLES}.", crop.name()));
            return;
        }
        let d = crop.design;
        self.progress.xp += KNOWN_XP;
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.vesper.announce("feral_known", Mood::Info, format!("{}: {}. {}. Colher agora também rende {}. Só os drones da instalação conseguem acabar com ela.", crop.name(), d.label(), d.story(), d.gift()));
        self.chronicle(format!("{} foi estudada: {} de um laboratório antigo.", crop.name(), d.label()));
    }

    /// A leaf in the laboratory counts like a plant picked, but gives nothing.
    pub(super) fn study_feral(&mut self, prop: &Prop) {
        let site = self.feral.fields.iter().find(|f| f.owns(prop)).map(|f| f.crop.site);
        if site.is_some_and(|s| self.study(s).is_none_or(|k| k.samples < SAMPLES)) {
            self.feral_harvest(prop);
        }
    }

    fn gift(&self, design: Design, prop: &Prop) -> u16 {
        match design {
            Design::Metal => if prop.id >> 5 & 1 == 0 { crate::tools::COPPER_LUMP } else { crate::tools::IRON_LUMP },
            Design::Lamp => crate::items::HARVEST_BASE + 2,
            Design::Grain => {
                let (planet, radius, at) = (self.planet.seed, self.planet.radius_m, prop.position);
                let c = habitats::community(&self.generator, radius, at);
                let k = food_plants::temperature(planet, radius, at);
                let first = (prop.id % u64::from(food_plants::COUNT)) as u8;
                let slot = (0..food_plants::COUNT).map(|i| (first + i) % food_plants::COUNT).find(|i| food_plants::species(planet, *i).suits(c.kind, k, c.moisture));
                slot.map_or(crate::items::HARVEST_BASE, food_plants::seed_id)
            }
        }
    }

    /// A place of a field where enough grows for it to show.
    fn grown_spot(&self, at: DVec3, reach: f64) -> Option<DVec3> {
        let (east, north) = frame(at.normalize());
        (0..8).map(|k| {
            let turn = f64::from(k) * std::f64::consts::FRAC_PI_4;
            at + (east * turn.cos() + north * turn.sin()) * reach * 0.45
        }).find(|p| self.verdant(*p))
    }

    /// What the crops around the landing did since `left`.
    pub(super) fn feral_news(&self, left: f64) -> Vec<String> {
        let clock = self.world_clock();
        let mut news = Vec::new();
        for (crop, at) in self.crops_within(self.astronaut, REACH_M) {
            let (was, is) = (crop.reach(&self.works_at(crop.site, left)), crop.reach(&self.works_at(crop.site, clock)));
            if (is - was).abs() < 5.0 || self.grown_spot(at, was.max(is)).is_none() {
                continue;
            }
            let name = if self.study(crop.site).is_some_and(|s| s.samples >= SAMPLES) { crop.name() } else { "um cultivo de laboratório".into() };
            news.push(if was <= 0.0 {
                format!("Uma instalação perto daqui ficou sem energia, e {name} escapou: já toma {is:.0} m em volta.")
            } else if is <= 0.0 {
                format!("Os drones acabaram com {name} perto daqui, e as plantas do lugar voltaram.")
            } else if is > was {
                format!("Perto daqui, {name} avançou de {was:.0} para {is:.0} m em volta da instalação.")
            } else {
                format!("Os drones fizeram {name} recuar de {was:.0} para {is:.0} m em volta da instalação.")
            });
        }
        news.truncate(2);
        news
    }

    /// `/tp cultivo`: into the closest field that shows.
    pub fn visit_field(&mut self) -> String {
        let (radius, clock) = (self.planet.radius_m, self.world_clock());
        for (crop, at) in self.crops_within(self.astronaut, 5000.0) {
            let reach = crop.reach(&self.works_at(crop.site, clock));
            let Some(spot) = (reach > 60.0).then(|| self.grown_spot(at, reach)).flatten() else { continue };
            let up = spot.normalize();
            self.astronaut = up * (self.generator.surface_radius(to_core(up), radius) + 2.0);
            self.foot_velocity = DVec3::ZERO;
            self.feral.seen = None;
            return format!("Cultivo fugido: {}, {}, a até {reach:.0} m da instalação.", crop.name(), crop.design.label());
        }
        "Nenhum cultivo fugido a menos de 5 km (só em mundos vivos de universos v14 ou mais novos).".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{core::seed::mix64, ecomemory::YEAR_S, universe::{feral, formation::V18, ground_cover, star_system::StarSystem, succession}};

    /// A player on foot inside a field of a new world.
    fn in_a_field() -> Game {
        for planet in (0..120_u64).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4645), V18, true).planets).filter(|p| p.landable()) {
            let mut g = Game::new(planet, 17);
            g.mode = Mode::Foot;
            g.inventory.set_creative(false);
            g.environment.living = habitats::biosphere(g.planet.seed);
            if g.environment.living && g.visit_field().starts_with("Cultivo fugido: ") {
                g.creative_flying = false;
                g.tick_feral(ROUND_S);
                look(&mut g);
                return g;
            }
        }
        panic!("no field");
    }

    /// The plants around, as the renderer hands them over.
    fn look(g: &mut Game) {
        let mut props = ground_cover::discover(g.planet.seed, g.planet.radius_m, g.astronaut);
        succession::grow_back(&mut props, &g.unwell(), &g.restoration.care, g.world_year());
        feral::overrun(&mut props, &g.feral.fields, &g.restoration.care);
        g.nearby_props = props;
    }

    fn crop_plants(g: &Game, f: &Field) -> Vec<Prop> {
        g.nearby_props.iter().filter(|p| f.owns(p)).copied().collect()
    }

    /// Takes the installation and gives it an order.
    fn command(g: &mut Game, site: u64, order: Order, charge: f64) {
        let clock = g.world_clock();
        let works = Works { order, charge, ..g.works_at(site, clock) };
        g.progress.memory.works.retain(|w| w.site != site);
        g.progress.memory.works.push(works);
    }

    #[test]
    fn five_samples_tell_what_a_crop_is_and_then_it_gives() {
        let mut g = in_a_field();
        let f = g.field_at(g.astronaut).expect("inside");
        g.vesper.current = None;
        g.seen_changes.clear();
        g.tick_feral(ROUND_S);
        assert!(g.vesper.current.as_ref().is_some_and(|l| l.text.contains("projetou")));
        let plants = crop_plants(&g, &f);
        assert!(plants.len() > 60, "{}", plants.len());
        let other = *g.nearby_props.iter().find(|p| !f.owns(p)).unwrap();
        g.feral_harvest(&other);
        assert!(g.progress.memory.feral.is_empty());
        let xp = g.progress.xp;
        for p in &plants[..usize::from(SAMPLES)] {
            g.feral_harvest(p);
        }
        assert_eq!((g.escaped()[0].samples, g.progress.xp - xp), (SAMPLES, KNOWN_XP));
        assert!(g.progress.memory.chronicle.iter().any(|e| e.text.contains(f.crop.design.label())));
        let held = |g: &Game| g.inventory.slots.iter().map(|s| u32::from(s.count)).sum::<u32>();
        let before = held(&g);
        // Not more than the bag holds.
        let some = &plants[..plants.len().min(200)];
        some.iter().for_each(|p| g.feral_harvest(p));
        let given = f64::from(held(&g) - before) / some.len() as f64;
        assert!((0.02..0.35).contains(&given), "{given}");
        let m = &g.progress.memory;
        assert_eq!(ron::from_str::<crate::ecomemory::Memory>(&ron::to_string(m).unwrap()).unwrap(), *m);
    }

    #[test]
    fn a_field_empties_the_land_of_animals_and_restored_land_keeps_them() {
        let mut g = in_a_field();
        let at = g.astronaut;
        let r = g.read_place(at).expect("living");
        let sum = |n: &[f64]| n.iter().sum::<f64>();
        let held = sum(&r.numbers);
        assert_eq!(r.stage, crate::universe::succession::Stage::Mature, "it is not growing back");
        let f = g.field_at(at).unwrap();
        g.feral.scars = Arc::new([]);
        let wild = sum(&g.read_place(at).unwrap().numbers);
        assert!((held - wild).abs() > wild * 0.05, "{held} {wild}");
        g.refresh_fields();
        g.restoration.care = vec![crate::restoration::Care { a: at, b: at, reach: 120.0, years: 40.0, full: 0.0 }].into();
        look(&mut g);
        assert!(crop_plants(&g, &f).is_empty() && g.field_at(at).is_none());
    }

    #[test]
    fn drones_with_power_and_the_order_give_the_land_back() {
        let mut g = in_a_field();
        let f = g.field_at(g.astronaut).unwrap();
        let (site, left) = (f.crop.site, g.world_clock());
        let before = g.escaped()[0].reach;
        command(&mut g, site, Order::Contain, 60.0);
        let need = g.works_at(site, left).containment_years();
        g.progress.years += need * 0.5;
        g.tick_feral(ROUND_S);
        let half = g.escaped()[0].reach;
        assert!(half < before && g.feral_news(left).join(" ").contains("recuar"), "{before} {half}");
        assert!(!g.progress.memory.feral.iter().any(|s| s.contained));
        g.progress.years += need * 0.5 + 1.0;
        let xp = g.progress.xp;
        (0..3).for_each(|_| g.tick_feral(ROUND_S));
        assert!(g.escaped().is_empty() && g.field_at(g.astronaut).is_none());
        assert_eq!(g.progress.xp - xp, CONTAINED_XP, "once");
        assert!(g.feral_news(left).join(" ").contains("acabaram"));
        look(&mut g);
        assert!(crop_plants(&g, &f).is_empty());
        // The energy ends, and it gets away again.
        let left = g.world_clock();
        g.progress.years += 110.0;
        assert!(g.feral_news(left).join(" ").contains("escapou"));
    }

    #[test]
    #[ignore = "measures the lookup of installations"]
    fn cost_of_looking_around() {
        let g = in_a_field();
        let start = std::time::Instant::now();
        for i in 0..40 {
            let at = (g.astronaut + DVec3::new(0.0, f64::from(i) * 250.0, 0.0)).normalize() * g.planet.radius_m;
            std::hint::black_box(g.crops_within(at, REACH_M));
        }
        println!("lookup {:?}", start.elapsed() / 40);
        let start = std::time::Instant::now();
        let mut props = g.nearby_props.clone();
        (0..100).for_each(|_| feral::overrun(&mut props, &g.feral.fields, &[]));
        println!("overrun {:?} for {}", start.elapsed() / 100, props.len());
        println!("{} {}", g.world_clock() / YEAR_S, g.escaped().len());
    }
}
