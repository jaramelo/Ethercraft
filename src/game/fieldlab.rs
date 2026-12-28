//! The portable laboratory in play: what is under the crosshair becomes a
//! reading, and what is understood of a world pays back in the work done there
//! (see `fieldlab`).
use super::*;
use crate::{
    comfort::PORTABLE_LAB,
    ecomemory::YEAR_S,
    fabrication,
    fieldlab::{self, describe, Dossier, Figures, Look, Matter, News, MAX_DOSSIERS},
    simulation::flutter::Insect,
    universe::{
        arbor::ARBORS,
        arbor_life, cover_species, exobio as life, food_plants, geochemistry, liquid,
        planet::Planet,
        props::{Prop, PropKind},
        succession::{Stage, Upset},
        taxonomy,
        vegetation::{BARK, FOLIAGE},
    },
    vesper::Mood,
    voxel::{block::Voxel, interaction},
};

const REACH_M: f64 = 5.0;
/// Seconds the case works on one sample.
const WORK_S: f64 = 2.5;
const BATTERY: f64 = 2.0;
const LOOK_S: f64 = 0.2;
const CARD_S: f64 = 14.0;
const NEW_XP: u32 = 10;
const CHANGED_XP: u32 = 40;
const DONE_XP: u32 = 150;
/// Suit oxygen on a world whose air was read.
const AIR_USE: f64 = 0.85;
/// How much farther than it is the player seems to a kind that was studied.
pub const KNOWN_EASE: f64 = 1.5;
const HIVE_GAIN: f64 = 1.25;
/// Ids of trees and of exotic life, apart from the generated species.
const TREE: u64 = 0x5452_4545 << 32;
const PHYLUM: u64 = 0x5048_594c << 32;
const KIND: u64 = 0x4b49_4e44 << 32;

const fn tagged(id: u64, tag: u64) -> bool {
    id >> 32 == tag >> 32
}

/// What the crosshair is on.
#[derive(Clone, Debug, PartialEq)]
pub struct Subject {
    pub matter: Matter,
    pub id: u64,
    pub name: String,
    at: DVec3,
    source: Source,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Source {
    Block(u16),
    Plant(u64),
    Animal(u64),
    Other,
}

/// What this world already told, looked up while working on it.
#[derive(Default)]
pub struct Known {
    of: Option<(u64, usize)>,
    air: bool,
    insects: bool,
    rocks: Vec<u16>,
    plants: Vec<u64>,
    animals: Vec<u64>,
    liquids: Vec<u16>,
}

/// The last result, shown for a while.
pub struct Card {
    pub matter: Matter,
    pub title: String,
    pub lines: Vec<String>,
    pub left: f64,
}

#[derive(Default)]
pub struct Lab {
    look: f64,
    pub subject: Option<Subject>,
    asked: bool,
    job: Option<(Subject, Figures, f64)>,
    pub card: Option<Card>,
    known: Known,
    /// Plants sampled in this session, and the disease each had: one plant is
    /// one sample of it.
    cut: std::collections::HashSet<(u64, u64)>,
}

/// The kind a plant counts as, and its name. None for stones and crystals.
fn plant_kind(planet: u64, p: &Prop) -> Option<(u64, String)> {
    if let Some(s) = p.species {
        return Some((s.id, cover_species::name(s.id, p.kind)));
    }
    if let Some(slot) = food_plants::seed_slot(p.yields) {
        return Some((KIND | 0x100 | u64::from(slot), food_plants::species(planet, slot).name(planet)));
    }
    let name = match p.kind {
        PropKind::Shrub => "Arbusto",
        PropKind::Reeds => "Junco",
        PropKind::Fungus => "Fungo",
        PropKind::Grass => "Capim",
        PropKind::Fern => "Samambaia",
        PropKind::Flower => "Flor silvestre",
        PropKind::Coral => "Coral",
        PropKind::Kelp => "Alga gigante",
        PropKind::Seagrass => "Capim-marinho",
        PropKind::Crystal | PropKind::Spire | PropKind::Boulder | PropKind::IceShard | PropKind::Vent => return None,
    };
    Some((KIND | p.kind as u64, format!("{name} {}", taxonomy::proper_name(planet ^ p.kind as u64).to_lowercase())))
}

fn insect_name(i: &Insect) -> String {
    format!("{} {}", if i.dragonfly { "Libélula" } else { "Borboleta" }, taxonomy::proper_name(i.lineage).to_lowercase())
}

/// What a reading pays from then on, in the player's words.
pub fn gain(matter: Matter, id: u64) -> &'static str {
    match matter {
        Matter::Rock => "Neste mundo, essa família de rocha passa a soltar mais elementos (1 em cada 3 blocos).",
        Matter::Plant if tagged(id, TREE) => "Neste mundo, essa árvore passa a dar o dobro de frutos quando está carregada.",
        Matter::Plant => "Neste mundo, essa planta passa a render mais (1 em cada 3 colheitas).",
        Matter::Insect => "As suas colmeias neste mundo enchem 25% mais rápido.",
        Matter::Tissue if tagged(id, PHYLUM) => "Neste mundo, os seus golpes nessa espécie causam 20% mais dano.",
        Matter::Tissue => "Neste mundo, essa espécie só percebe você bem mais de perto.",
        Matter::Water => "Neste mundo, a eletrólise gasta metade da bateria.",
        Matter::Air => "Neste mundo, o traje gasta 15% menos oxigênio.",
    }
}

impl Known {
    fn read(planet: u64, all: &[Dossier]) -> Self {
        let mut k = Self { of: Some((planet, all.iter().map(|d| d.samples.len() + 1).sum())), ..Self::default() };
        for s in all.iter().filter(|d| d.planet == planet).flat_map(|d| &d.samples) {
            match s.matter {
                Matter::Rock => k.rocks.push(s.id as u16),
                Matter::Plant => k.plants.push(s.id),
                Matter::Insect => k.insects = true,
                Matter::Tissue => k.animals.push(s.id),
                Matter::Water => k.liquids.push(s.id as u16),
                Matter::Air => k.air = true,
            }
        }
        k
    }
}

impl Game {
    fn holds_lab(&self) -> bool {
        self.inventory.slots[self.inventory.selected].id == PORTABLE_LAB && self.inventory.slots[self.inventory.selected].count > 0
    }

    pub(super) fn use_portable_lab(&mut self) -> bool {
        if self.mode != Mode::Foot {
            self.chat.print("O laboratório portátil lê amostras em terra firme.");
            return false;
        }
        if self.lab.job.is_some() {
            return false;
        }
        if !self.inventory.creative && self.environment.battery < BATTERY {
            self.vesper.announce("lab_battery", Mood::Warn, "O laboratório portátil precisa de mais bateria do traje do que resta.");
            return false;
        }
        // Aimed on the next tick, when the ground is at hand.
        self.lab.asked = true;
        true
    }

    /// The nearest thing along the view; the air when nothing is there.
    fn lab_subject(&self, chunks: &ChunkStreamer) -> Result<Subject, &'static str> {
        let (eye, forward, planet) = (self.eye_position(), self.forward_direction(), self.planet.seed);
        let hit = interaction::raycast(eye, forward, chunks, REACH_M);
        let wall = hit.as_ref().map_or(REACH_M, |h| (h.cell.center(chunks.grid) - eye).dot(forward).clamp(0.0, REACH_M));
        let mut best: Option<(f64, Subject)> = None;
        let mut offer = |t: f64, matter, id, name: String, at, source| {
            if best.as_ref().is_none_or(|b| t < b.0) {
                best = Some((t, Subject { matter, id, name, at, source }));
            }
        };
        for i in &self.flutter.insects {
            // Small and restless: a net needs less aim than a scalpel. They
            // leave before 2.6 m.
            if let Some(t) = ray_hit(eye, forward, i.at, 0.5, REACH_M.min(wall)) {
                offer(t - 0.5, Matter::Insect, i.lineage, insect_name(i), i.at, Source::Other);
            }
        }
        for a in self.biosphere.animals.iter().filter(|a| a.active && !a.motion.dead()) {
            let size = a.spawn.species.size_m;
            if let Some(t) = ray_hit(eye, forward, a.position + a.position.normalize() * 0.6, (size * 0.5).clamp(0.85, 2.0), REACH_M.min(wall + 0.5)) {
                offer(t, Matter::Tissue, a.spawn.species.id, a.spawn.species.name.clone(), a.position, Source::Animal(a.spawn.id));
            }
        }
        if let Some((i, t)) = self.exo.aimed(eye, forward, REACH_M.min(wall)) {
            let c = &self.exo.creatures[i];
            offer(t, Matter::Tissue, PHYLUM | u64::from(c.id), life::get(c.id).name.into(), c.center(), Source::Other);
        }
        for p in self.nearby_props.iter().filter(|p| !self.spent(p.id)) {
            let size = f64::from(p.scale).clamp(0.5, 3.0);
            let Some(t) = ray_hit(eye, forward, p.position + p.position.normalize() * size * 0.6, 0.25 + size * 0.35, REACH_M.min(wall + 0.5)) else { continue };
            if let Some((id, name)) = plant_kind(planet, p) {
                offer(t, Matter::Plant, id, name, p.position, Source::Plant(p.id));
            }
        }
        // Rays pass through liquids.
        let wet = (0..=(wall / 0.2) as usize).map(|k| k as f64 * 0.2).find_map(|t| {
            let v = chunks.voxel_at(eye + forward * t, &self.generator, self.planet.radius_m);
            v.is_liquid().then_some((t, v.id))
        });
        if let Some((t, l)) = wet.and_then(|(t, id)| Some((t, liquid::get(id)?))) {
            offer(t, Matter::Water, u64::from(l.id), l.name.into(), eye + forward * t, Source::Block(l.id));
        }
        if let Some((_, s)) = best {
            return Ok(s);
        }
        let Some(hit) = hit else {
            let name = if self.planet.atmosphere().surface_pressure_pa < 1.0 { "Vácuo" } else { "Atmosfera" };
            return Ok(Subject { matter: Matter::Air, id: 0, name: name.into(), at: self.astronaut, source: Source::Other });
        };
        let (id, at) = (hit.block.id, hit.cell.center(chunks.grid));
        if matches!(id, BARK | FOLIAGE) {
            let k = arbor_life::owner(&self.generator, self.planet.radius_m, at, hit.block).ok_or("Esta árvore não tem linhagem própria deste mundo.")?;
            return Ok(Subject { matter: Matter::Plant, id: TREE | k as u64, name: ARBORS[k].name.into(), at, source: Source::Other });
        }
        if fabrication::host_of(id).is_none() {
            return Err("Isto não é rocha, planta, bicho nem líquido.");
        }
        Ok(Subject { matter: Matter::Rock, id: u64::from(id), name: strata::block_name(id), at, source: Source::Block(id) })
    }

    fn lab_figures(&self, s: &Subject) -> Figures {
        let (planet, radius, up) = (self.planet.seed, self.planet.radius_m, s.at.normalize());
        // Weather and hour left out: the next reading may be decades away.
        let warm = (food_plants::temperature(planet, radius, s.at) - 273.15) as f32;
        let sick = f32::from(self.strain_at(s.at).is_some());
        let scar = self.scar_at(s.at);
        let stage = match scar.map(|s| s.1) {
            Some(Stage::Bare) => 0.0,
            Some(Stage::Pioneer) => 1.0,
            Some(Stage::Thicket) => 2.0,
            _ => 3.0,
        };
        let ash = matches!(scar, Some((s, Stage::Bare | Stage::Pioneer)) if s.upset == Upset::Fire);
        let depth = (self.generator.surface_radius(to_core(up), radius) - s.at.length()).max(0.0);
        let around = |reach: f64, wanted: &dyn Fn(&Prop) -> bool| self.nearby_props.iter().filter(|p| p.position.distance(s.at) < reach && !self.spent(p.id) && wanted(p)).count() as f32;
        let bed = |block: u16, p: DVec3, depth: f64| {
            let host = fabrication::host_of(block)?;
            geochemistry::assay_host(host, depth, &geochemistry::Geophysics::of_planet(planet), planet, to_core(p))
        };
        match s.matter {
            Matter::Rock => {
                let Source::Block(id) = s.source else { return [0.0; 4] };
                bed(id, s.at, depth).map_or([0.0; 4], |a| {
                    // Oxygen leads in almost every rock and tells nothing.
                    let top = a.yields.iter().find(|y| y.0 != 8).copied().unwrap_or_default();
                    [f32::from(top.0), (top.1 * 100.0) as f32, depth as f32, a.hardness_mohs as f32]
                })
            }
            Matter::Plant => [warm, around(15.0, &|p| plant_kind(planet, p).is_some_and(|k| k.0 == s.id)), sick, stage],
            Matter::Insect => [warm, around(25.0, &|p| p.kind == PropKind::Flower), sick, stage],
            Matter::Tissue => {
                let life = self.read_place(s.at);
                let left = life.as_ref().and_then(|r| {
                    let niche = r.web.animals.iter().position(|a| a.id == s.id)?;
                    self.biosphere.thinned.get(&crate::ecomemory::place(self.generator.biome_at(to_core(s.at)).surface_id(), s.at))?.get(niche).copied()
                });
                let kinds = life.as_ref().map_or(0, |r| r.numbers.iter().filter(|n| **n > 0.0).count());
                let size = match s.source {
                    Source::Animal(id) => self.biosphere.animals.iter().find(|a| a.spawn.id == id).map_or(0.0, |a| a.spawn.species.size_m),
                    _ => self.exo.creatures.iter().min_by(|a, b| a.center().distance(s.at).total_cmp(&b.center().distance(s.at))).map_or(0.0, |c| c.size),
                };
                [warm, (left.unwrap_or(1.0) * 100.0) as f32, kinds as f32, size as f32]
            }
            Matter::Water => {
                // The first ground under it.
                let soluble = (1..64)
                    .map(|k| s.at - up * f64::from(k))
                    .find_map(|p| {
                        let v: Voxel = self.generator.sample_voxel(to_core(p), radius);
                        (v.is_solid()).then_some((v.id, p))
                    })
                    .and_then(|(id, p)| bed(id, p, 0.0))
                    .map_or(0.0, |a| [11, 12, 16, 17, 19, 20].iter().map(|z| a.fraction_of(*z)).sum::<f64>());
                [warm, (soluble * 100.0) as f32, sick, f32::from(ash)]
            }
            Matter::Air => {
                let air = Planet::air_at(planet, s.at);
                let share = (-(s.at.length() - radius).max(0.0) / air.scale_height_m.max(1.0)).exp();
                [warm, (air.surface_pressure_pa * share / 1000.0) as f32, (air.oxygen_fraction * 100.0) as f32, if sick > 0.0 { 1.0 } else if ash { 2.0 } else { 0.0 }]
            }
        }
    }

    pub(super) fn tick_lab(&mut self, dt: f64, chunks: &ChunkStreamer) {
        let stamp = Some((self.planet.seed, self.progress.memory.dossiers.iter().map(|d| d.samples.len() + 1).sum()));
        if self.lab.known.of != stamp {
            self.lab.known = Known::read(self.planet.seed, &self.progress.memory.dossiers);
            self.biosphere.studied = self.lab.known.animals.clone();
        }
        if let Some(card) = &mut self.lab.card {
            card.left -= dt;
            if card.left <= 0.0 {
                self.lab.card = None;
            }
        }
        if self.mode != Mode::Foot || !self.holds_lab() {
            self.lab.subject = None;
            self.lab.asked = false;
            if self.lab.job.take().is_some() {
                self.chat.print("Amostra perdida: o laboratório foi guardado antes de terminar.");
            }
            return;
        }
        if let Some((_, _, left)) = &mut self.lab.job {
            *left -= dt;
            if *left <= 0.0 {
                if let Some((subject, figures, _)) = self.lab.job.take() {
                    self.file_sample(subject, figures);
                }
            }
            return;
        }
        self.lab.look -= dt;
        let asked = std::mem::take(&mut self.lab.asked);
        if self.lab.look > 0.0 && !asked {
            return;
        }
        self.lab.look = LOOK_S;
        let found = self.lab_subject(chunks);
        if let (true, Err(why)) = (asked, &found) {
            self.chat.print(*why);
            self.sounds.push(crate::audio::Sfx::Cancel);
        }
        self.lab.subject = found.ok();
        let Some(subject) = self.lab.subject.clone().filter(|_| asked) else { return };
        let figures = self.lab_figures(&subject);
        self.environment.battery = (self.environment.battery - if self.inventory.creative { 0.0 } else { BATTERY }).max(0.0);
        self.arm_active = 1.0;
        self.sounds.push(crate::audio::Sfx::Click);
        if let Source::Animal(id) = subject.source {
            // A needle prick: it moves off, and lives.
            if let Some(a) = self.biosphere.animals.iter_mut().find(|a| a.spawn.id == id) {
                a.motion.alert = a.motion.alert.max(4.0);
            }
        }
        self.lab.job = Some((subject, figures, WORK_S));
    }

    /// The dossier a place belongs to, the closest one.
    pub fn dossier_at(&self, at: DVec3) -> Option<&Dossier> {
        self.progress.memory.dossiers.iter().filter(|d| d.covers(self.planet.seed, at)).min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
    }

    pub fn dossiers(&self) -> Vec<&Dossier> {
        self.progress.memory.dossiers.iter().filter(|d| d.planet == self.planet.seed).collect()
    }

    fn file_sample(&mut self, s: Subject, figures: Figures) {
        let year = self.world_year();
        let planet = self.planet.seed;
        let mine = self.dossier_at(s.at).map(|d| d.number);
        let number = match mine {
            Some(n) => n,
            None if self.progress.memory.dossiers.len() >= MAX_DOSSIERS => {
                self.chat.print(format!("Já existem {MAX_DOSSIERS} dossiês. Apague um na página EXPEDIÇÃO."));
                self.sounds.push(crate::audio::Sfx::Cancel);
                return;
            }
            None => {
                let all = &mut self.progress.memory.dossiers;
                let number = (1..=u16::MAX).find(|n| !all.iter().any(|d| d.number == *n)).unwrap_or(1);
                let name = format!("Dossiê {number} · {}", self.generator.biome_at(to_core(s.at)).name());
                all.push(Dossier { planet, number, name, at: s.at, living: self.environment.living, samples: Vec::new(), done: false });
                number
            }
        };
        let known_kind = self.lab_knows(&s);
        let Some(d) = self.progress.memory.dossiers.iter_mut().find(|d| d.number == number) else { return };
        let news = d.add(s.matter, s.id, &s.name, Look { year, figures });
        let completed = !d.done && d.missing().is_empty();
        d.done |= completed;
        let name = d.name.clone();
        let missing: Vec<&str> = d.missing().iter().map(|m| m.label()).collect();
        let mut lines = vec![describe(s.matter, &figures)];
        lines.extend(self.lab_detail(&s));
        match &news {
            News::New => {
                self.progress.xp += NEW_XP;
                if !known_kind {
                    lines.push(gain(s.matter, s.id).into());
                }
            }
            News::Again => lines.push("Já anotado nesta visita. Volte daqui a alguns anos para comparar.".into()),
            News::Later(years, None) => lines.push(format!("Igual ao que era há {years:.0} anos.")),
            News::Later(years, Some(diff)) => {
                self.progress.xp += CHANGED_XP;
                lines.push(format!("Em {years:.0} anos: {diff}. +{CHANGED_XP} XP"));
                self.chronicle(format!("{name}: {} mudou em {years:.0} anos: {diff}.", s.name));
            }
            News::Full => lines.push("Este dossiê não tem mais páginas livres.".into()),
        }
        if completed {
            self.progress.xp += DONE_XP;
            lines.push(format!("{name} completo. +{DONE_XP} XP"));
            self.chronicle(format!("{name} completo."));
            self.vesper.announce("lab_done", Mood::Info, format!("{name} está completo. Se a gente voltar daqui a décadas, é só repetir as amostras para saber o que mudou."));
        } else if !missing.is_empty() {
            lines.push(format!("Falta: {}.", missing.join(", ").to_lowercase()));
        }
        self.sounds.push(crate::audio::Sfx::Confirm);
        let title = format!("{} · {}", s.matter.label(), s.name);
        self.chat.print(format!("{title}: {}", lines[0]));
        self.lab.card = Some(Card { matter: s.matter, title, lines, left: CARD_S });
        // A leaf is a sample of what ails it, or of the crop it belongs to.
        if let Source::Plant(id) = s.source {
            let strain = self.strain_at(s.at).map_or(0, |x| x.id);
            if let Some(&p) = self.nearby_props.iter().find(|p| p.id == id).filter(|_| self.lab.cut.insert((id, strain))) {
                self.touch_plant(&p);
                self.study_feral(&p);
            }
        }
    }

    fn lab_knows(&self, s: &Subject) -> bool {
        let k = &self.lab.known;
        match s.matter {
            Matter::Rock => self.lab_rock(s.id as u16),
            Matter::Plant => k.plants.contains(&s.id),
            Matter::Insect => k.insects,
            Matter::Tissue => k.animals.contains(&s.id),
            Matter::Water => k.liquids.contains(&(s.id as u16)),
            Matter::Air => k.air,
        }
    }

    /// What else is worth saying about a sample, all of it from the world itself.
    fn lab_detail(&self, s: &Subject) -> Option<String> {
        match s.matter {
            Matter::Rock => fabrication::composition_hint(s.id as u16, self.planet.seed),
            Matter::Plant if !tagged(s.id, TREE) => self.strain_at(s.at).map(|x| format!("Doença: {}.", x.name())),
            Matter::Tissue if tagged(s.id, PHYLUM) => Some(life::get(s.id as u16).advice().to_string()).filter(|t| !t.is_empty()),
            Matter::Tissue => {
                let a = self.biosphere.animals.iter().find(|a| a.spawn.species.id == s.id)?;
                let h = a.spawn.species.habitat;
                Some(format!("{} ({}) · vive entre {:.0} e {:.0} °C", a.spawn.species.taxon.family, a.spawn.species.taxon.ancestor, h.min_temperature_k - 273.15, h.max_temperature_k - 273.15))
            }
            Matter::Water => {
                let l = liquid::get(s.id as u16)?;
                let n = liquid::nature(l.id);
                let harm = if l.dps > 0.0 { format!("Perigoso: tira {:.0} de vida por segundo sem proteção.", l.dps) } else { "Não machuca quem entra.".into() };
                Some(format!("{:.0} kg/m³, {}. {harm}", n.density_kg_m3, n.describe()))
            }
            Matter::Air => Some(planet_rules::air_verdict(&self.planet).into()),
            _ => None,
        }
    }

    pub fn lab_hint(&self) -> Option<String> {
        if !self.holds_lab() || self.mode != Mode::Foot {
            return None;
        }
        if let Some((s, _, left)) = &self.lab.job {
            return Some(format!("Analisando {} · {:.0}%", s.name, (1.0 - left / WORK_S).clamp(0.0, 1.0) * 100.0));
        }
        Some(match &self.lab.subject {
            Some(s) => {
                let year = self.world_year();
                let old = self.dossier_at(s.at).and_then(|d| d.samples.iter().find(|x| x.matter == s.matter && x.id == s.id)).map(|x| year - x.last.year);
                let state = match old {
                    None => "sem leitura neste lugar".to_string(),
                    Some(y) if y < fieldlab::APART_YEARS => "já lido".into(),
                    Some(y) => format!("lido há {y:.0} anos, dá para comparar"),
                };
                format!("Laboratório · {}: {} ({state}) · botão direito analisa", s.matter.label(), s.name)
            }
            None => "Laboratório portátil · mire uma rocha, planta, bicho, líquido ou o céu aberto".into(),
        })
    }

    pub(super) fn lab_news(&self, left: f64) -> Vec<String> {
        let (then, now) = (left / YEAR_S, self.world_year());
        let me = self.astronaut;
        let old = self.dossiers().into_iter().filter(|d| !d.samples.is_empty() && d.latest() <= then + 0.5 && now - d.latest() >= fieldlab::APART_YEARS).min_by(|a, b| a.at.distance(me).total_cmp(&b.at.distance(me)));
        old.map(|d| format!("{} tem leituras de {:.0} anos atrás. Repita as amostras para ver o que mudou.", d.name, now - d.latest())).into_iter().collect()
    }

    pub fn forget_dossier(&mut self, number: u16) {
        self.progress.memory.dossiers.retain(|d| d.number != number);
        self.sounds.push(crate::audio::Sfx::Cancel);
    }

    // —— What the readings pay ——

    pub(super) fn lab_air(&self) -> f64 {
        if self.lab.known.air { AIR_USE } else { 1.0 }
    }

    /// Same family as a rock that was read here.
    pub(super) fn lab_rock(&self, block: u16) -> bool {
        !self.lab.known.rocks.is_empty() && fabrication::host_of(block).is_some_and(|h| self.lab.known.rocks.iter().any(|r| fabrication::host_of(*r) == Some(h)))
    }

    pub(super) fn lab_plant(&self, p: &Prop) -> bool {
        !self.lab.known.plants.is_empty() && plant_kind(self.planet.seed, p).is_some_and(|(id, _)| self.lab.known.plants.contains(&id))
    }

    pub(super) fn lab_tree(&self, lineage: usize) -> bool {
        self.lab.known.plants.contains(&(TREE | lineage as u64))
    }

    pub(super) fn lab_hives(&self) -> f64 {
        if self.lab.known.insects { HIVE_GAIN } else { 1.0 }
    }

    pub(super) fn lab_water(&self) -> bool {
        self.lab.known.liquids.contains(&liquid::LIQUID_BASE)
    }

    pub(super) fn lab_phylum(&self, id: u16) -> bool {
        self.lab.known.animals.contains(&(PHYLUM | u64::from(id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::plague::tests::{meadow, settle},
        inventory::Stack,
        voxel::{chunk::ChunkData, storage::DeltaStore},
    };
    use std::sync::Arc;

    fn chunks_around(g: &Game) -> ChunkStreamer {
        let radius = g.planet.radius_m;
        let mut s = ChunkStreamer::with_store(g.planet.seed, radius, Some(Arc::new(DeltaStore::in_memory())));
        let (east, up, north) = g.basis();
        for (a, b, c) in (-1..=1).flat_map(|a| (-1..=1).flat_map(move |b| (-1..=1).map(move |c| (a, b, c)))) {
            let pos = s.grid.chunk(g.astronaut + (east * f64::from(a) + north * f64::from(b) + up * f64::from(c)) * 20.0);
            s.chunks.entry(pos).or_insert_with(|| Arc::new(ChunkData::generate(pos, &g.generator, radius)));
        }
        s
    }

    fn ready() -> (Game, ChunkStreamer) {
        let mut g = meadow();
        g.inventory.selected = 0;
        g.inventory.slots[0] = Stack { id: PORTABLE_LAB, count: 1, wear: 0 };
        g.nearby_props.retain(|p| p.position.distance(g.astronaut) < 60.0);
        let s = chunks_around(&g);
        (g, s)
    }

    fn look_at(g: &mut Game, at: DVec3) {
        let (east, up, north) = g.basis();
        let to = (at - g.eye_position()).normalize();
        (g.yaw, g.pitch) = (to.dot(east).atan2(to.dot(north)), to.dot(up).asin());
    }

    /// Right click, and the seconds the case needs.
    fn sample(g: &mut Game, s: &ChunkStreamer) -> Option<Card> {
        g.lab.card = None;
        assert!(g.try_eat());
        for _ in 0..40 {
            g.tick_lab(0.1, s);
        }
        g.lab.card.take()
    }

    fn a_plant(g: &mut Game, s: &ChunkStreamer) -> Prop {
        let plants: Vec<Prop> = g.nearby_props.iter().filter(|p| p.species.is_some()).copied().collect();
        for p in plants {
            // Alone in front of the eyes.
            let up = p.position.normalize();
            g.astronaut = (p.position + g.basis().0 * 1.6).normalize() * (p.position.length() + 1.0);
            look_at(g, p.position + up * f64::from(p.scale).clamp(0.5, 3.0) * 0.6);
            if g.lab_subject(s).is_ok_and(|x| x.source == Source::Plant(p.id)) {
                return p;
            }
        }
        panic!("no plant in sight");
    }

    #[test]
    fn the_sky_the_ground_and_a_leaf_fill_a_dossier_and_pay_back() {
        let (mut g, s) = ready();
        assert_eq!(g.lab_air(), 1.0);
        g.pitch = 1.5;
        let xp = g.progress.xp;
        let card = sample(&mut g, &s).expect("the air");
        assert!(card.matter == Matter::Air && card.lines[0].contains("kPa") && g.progress.xp == xp + NEW_XP, "{:?}", card.lines);
        g.tick_lab(0.1, &s);
        assert_eq!(g.lab_air(), AIR_USE);
        let p = a_plant(&mut g, &s);
        let before: u32 = (0..3000).map(|i| g.bloom_yield(&Prop { id: i, ..p })).sum();
        let card = sample(&mut g, &s).expect("a leaf");
        assert_eq!(card.matter, Matter::Plant);
        g.tick_lab(0.1, &s);
        let after: u32 = (0..3000).map(|i| g.bloom_yield(&Prop { id: i, ..p })).sum();
        assert!(before == 3000 && (3900..4100).contains(&after), "{before} {after}");
        // The plant is still there, and one visit is one reading.
        assert!(!g.spent(p.id));
        let xp = g.progress.xp;
        assert!(sample(&mut g, &s).unwrap().lines.iter().any(|l| l.contains("Já anotado")) && g.progress.xp == xp);
        let d = g.dossiers();
        assert_eq!((d.len(), d[0].samples.len(), d[0].done), (1, 2, false));
        // Another world learns nothing from this one.
        g.planet.seed ^= 1 << 20;
        g.tick_lab(0.1, &s);
        assert!(g.lab_air() == 1.0 && !g.lab_plant(&p) && g.dossiers().is_empty());
    }

    #[test]
    fn a_rock_is_read_as_the_generator_made_it() {
        let (mut g, s) = ready();
        g.nearby_props.clear();
        g.pitch = -1.5;
        let subject = g.lab_subject(&s).expect("ground");
        let Source::Block(id) = subject.source else { panic!() };
        assert_eq!(subject.matter, Matter::Rock);
        let f = g.lab_figures(&subject);
        let depth = f64::from(f[2]);
        let assay = geochemistry::assay_host(fabrication::host_of(id).unwrap(), depth, &geochemistry::Geophysics::of_planet(g.planet.seed), g.planet.seed, to_core(subject.at)).unwrap();
        let main = *assay.yields.iter().find(|y| y.0 != 8).unwrap();
        assert_eq!(f[0], f32::from(main.0));
        assert!((f64::from(f[1]) / 100.0 - main.1).abs() < 1e-3 && f[1] > 5.0);
        assert!(!g.lab_rock(id));
        sample(&mut g, &s).unwrap();
        g.tick_lab(0.1, &s);
        assert!(g.lab_rock(id) && !g.lab_rock(0));
    }

    #[test]
    fn decades_later_the_same_leaf_tells_of_the_disease() {
        let (mut g, s) = ready();
        let p = a_plant(&mut g, &s);
        sample(&mut g, &s).unwrap();
        let clock = g.world_clock();
        g.progress.years += 30.0;
        assert!(g.lab_news(clock).iter().any(|l| l.contains("30 anos")), "{:?}", g.lab_news(clock));
        assert!(g.lab_hint().is_some());
        // Nothing happened: it says so, and pays nothing.
        let xp = g.progress.xp;
        let card = sample(&mut g, &s).unwrap();
        assert!(card.lines.iter().any(|l| l.contains("Igual ao que era há 30 anos")) && g.progress.xp == xp, "{:?}", card.lines);
        g.progress.years += 30.0;
        g.force_outbreak(0.0);
        assert!(g.strain_at(p.position).is_some());
        let card = sample(&mut g, &s).unwrap();
        assert!(card.lines.iter().any(|l| l.contains("Em 30 anos") && l.contains("adoeceu")), "{:?}", card.lines);
        assert!(g.progress.memory.chronicle.iter().any(|e| e.text.contains("adoeceu")));
        // The sick leaf was a sample of the disease too.
        let strain = g.strain_at(p.position).unwrap();
        assert_eq!(g.progress.memory.plague.read(strain.id), 1);
    }

    #[test]
    fn a_pricked_animal_lives_and_its_kind_lets_you_closer() {
        let (mut g, mut s) = ready();
        let found = (0..40).any(|i| {
            settle(&mut g, DVec3::new(1.0, 0.01 * f64::from(i), 0.05));
            s = chunks_around(&g);
            for _ in 0..40 {
                g.biosphere.tick(0.1, g.astronaut, g.environment.time_s, 1.0, &g.generator, g.planet.radius_m, 9.8, &s);
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            g.nearby_props.clear();
            g.pitch = 0.0;
            let open = g.lab_subject(&s).is_ok_and(|x| x.matter == Matter::Air || x.matter == Matter::Tissue);
            open && g.biosphere.animals.iter().any(|a| a.active)
        });
        assert!(found, "no animals anywhere");
        let i = g.biosphere.animals.iter().position(|a| a.active).unwrap();
        let (id, species) = (g.biosphere.animals[i].spawn.id, g.biosphere.animals[i].spawn.species.id);
        let up = g.astronaut.normalize();
        g.pitch = 0.0;
        let ahead = g.forward_direction();
        g.biosphere.animals[i].position = g.eye_position() + ahead * 2.0 - up * 0.6;
        let card = sample(&mut g, &s).expect("tissue");
        assert!(card.matter == Matter::Tissue && card.lines[0].contains("100% do natural"), "{:?}", card.lines);
        let a = g.biosphere.animals.iter().find(|a| a.spawn.id == id).unwrap();
        assert!(!a.motion.dead() && a.motion.alert >= 4.0);
        g.tick_lab(0.1, &s);
        assert_eq!(g.biosphere.studied, [species]);
    }

    #[test]
    fn a_full_dossier_is_told_once_and_old_saves_open() {
        let (mut g, _) = ready();
        let at = g.astronaut;
        let xp = g.progress.xp;
        for m in Matter::ALL {
            g.file_sample(Subject { matter: m, id: 270, name: "x".into(), at, source: Source::Other }, [1.0; 4]);
        }
        assert_eq!(g.progress.xp, xp + 6 * NEW_XP + DONE_XP);
        assert!(g.dossiers()[0].done && g.lab.card.as_ref().unwrap().lines.iter().any(|l| l.contains("completo")));
        let s = chunks_around(&g);
        g.tick_lab(0.1, &s);
        assert!(g.lab_water() && g.lab_hives() > 1.0);
        let text = ron::to_string(&g.progress.memory).unwrap();
        let back: crate::ecomemory::Memory = ron::from_str(&text).unwrap();
        assert_eq!(back.dossiers, g.progress.memory.dossiers);
        let old: crate::ecomemory::Memory = ron::from_str("()").unwrap();
        assert!(old.dossiers.is_empty());
        g.forget_dossier(1);
        g.tick_lab(0.1, &s);
        assert!(!g.lab_water() && g.lab_air() == 1.0);
        // Full shelves refuse, and say so.
        for n in 0..MAX_DOSSIERS as u16 {
            g.progress.memory.dossiers.push(Dossier { planet: 1, number: n + 1, name: "x".into(), at, living: true, samples: Vec::new(), done: false });
        }
        g.file_sample(Subject { matter: Matter::Air, id: 0, name: "x".into(), at, source: Source::Other }, [1.0; 4]);
        assert!(g.progress.memory.dossiers.len() == MAX_DOSSIERS && g.dossiers().is_empty());
    }
}
