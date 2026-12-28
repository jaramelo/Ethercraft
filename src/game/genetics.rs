//! Genetic archaeology in play: strands brushed out of the ruins, frozen banks
//! copied at the cores, founders born aboard and the refuges they start.
use super::*;
use crate::{
    ecomemory::YEAR_S,
    genetics::{self, Genome, Lost, Record, Refuge, MAX_REFUGES, NAMED},
    universe::exobio as life,
    vesper::Mood,
    vivarium::CAPSULES,
};
use std::sync::Arc;

/// Share of the suitable sites that a full refuge takes for itself.
const SETTLED: f64 = 0.6;
/// The founders' families are kept in sight from this far.
const CRADLE_SEEN_M: f64 = 90.0;

/// One species of a frozen bank: who, and the characters still legible.
pub struct Frozen {
    pub lost: Lost,
    pub legible: u32,
}

impl Game {
    /// What lives and lived on this planet; worked out once per planet.
    pub fn genetic_record(&mut self) -> Arc<Record> {
        match &self.genes {
            Some(r) if r.planet == self.planet.seed => r.clone(),
            _ => {
                let record = Arc::new(Record::of(&self.planet, self.environment.living, self.generator.sea().is_some()));
                self.genes = Some(record.clone());
                record
            }
        }
    }

    /// A find may still carry a strand of something that is gone.
    pub(super) fn read_strand(&mut self, at: DVec3, hash: u64) {
        let record = self.genetic_record();
        let Some((lost, read)) = record.strand(at, hash) else { return };
        let (before, now) = self.progress.memory.genetics.read(self.planet.seed, lost.id, read);
        if now == before {
            self.chat.print("Fragmento genético: só repete o que já foi lido.");
            return;
        }
        self.progress.xp += 5 * (now - before);
        self.tell_genome(lost, before, now);
    }

    fn tell_genome(&mut self, lost: Lost, before: u32, now: u32) {
        let name = life::get(lost.id).name;
        let who = if now >= NAMED { name } else { "espécie desconhecida" };
        self.chat.print(format!("Fragmento genético de {who}: {now} de {} caracteres lidos.", genetics::LOCI));
        if before < NAMED && now >= NAMED {
            self.vesper.announce("gene_named", Mood::Info, format!("Consegui montar o suficiente para dar nome: {name}. Pelos registros, {}.", lost.cause.label()));
            self.chronicle(format!("Espécie perdida identificada: {name}. Ela {}.", lost.cause.label()));
        } else if before == 0 {
            self.vesper.announce("gene_first", Mood::Info, "Tem DNA antigo nisso, e não é de nada que viva aqui hoje. Com mais pedaços dá para saber quem era.");
        }
    }

    /// The frozen bank of the installation at hand; empty when it has none.
    pub fn gene_bank(&mut self) -> Vec<Frozen> {
        let (Some(state), record) = (self.works_state(), self.genetic_record()) else { return Vec::new() };
        record.bank(state.site).into_iter().map(|lost| Frozen { lost, legible: genetics::thawed(state.site, lost.id, state.dark) }).collect()
    }

    pub fn bank_copied(&self) -> bool {
        self.works.as_ref().is_some_and(|w| self.progress.memory.genetics.banks.contains(&(self.planet.seed, w.site.key)))
    }

    /// Copies the bank of a claimed core, as much as the cold preserved.
    pub fn copy_bank(&mut self) -> bool {
        let bank = self.gene_bank();
        let Some(near) = self.works.as_ref().filter(|w| w.claimed(self)) else { return false };
        let key = (self.planet.seed, near.site.key);
        if bank.is_empty() || self.bank_copied() {
            return false;
        }
        self.progress.memory.genetics.banks.push(key);
        for f in bank {
            let (before, now) = self.progress.memory.genetics.read(key.0, f.lost.id, f.legible);
            if now > before {
                self.progress.xp += 5 * (now - before);
                self.tell_genome(f.lost, before, now);
            }
        }
        self.sounds.push(crate::audio::Sfx::Confirm);
        true
    }

    /// The relative aboard that can lend this genome the most.
    pub fn donor(&self, g: &Genome) -> Option<life::Id> {
        let dome = &self.ship_systems.dome;
        let colonies = dome.sectors.iter().flat_map(|s| &s.colonies).map(|c| c.id);
        g.best_kin(dome.samples.iter().map(|s| s.id).chain(colonies))
    }

    /// Grows founders of a lost species into a capsule, aboard.
    pub fn rebuild_species(&mut self, i: usize) -> bool {
        let Some(g) = self.progress.memory.genetics.genomes.get(i).copied() else { return false };
        let kin = self.donor(&g);
        let dome = &self.ship_systems.dome;
        if self.mode != Mode::Mothership || !dome.installed || dome.samples.len() >= CAPSULES || !self.ship_systems.powered() || !g.viable(kin) {
            return false;
        }
        if !self.inventory.creative && !ship::take_materials(&mut self.inventory, &[(crate::biomatter::RESIN, genetics::MEDIUM)]) {
            return false;
        }
        let batch = self.progress.memory.genetics.batches;
        self.progress.memory.genetics.batches += 1;
        self.ship_systems.dome.samples.push(g.founders(kin, batch));
        self.sounds.push(crate::audio::Sfx::Confirm);
        let name = life::get(g.id).name;
        if batch == 0 {
            self.progress.xp += 100;
        }
        self.vesper.announce("gene_reborn", Mood::Info, format!("{name}: uma espécie que ninguém via há séculos voltou a respirar. Está na cápsula, em observação. Agora precisa de um lugar no mundo."));
        self.chronicle(format!("O laboratório da Lázaro-09 trouxe de volta: {name}."));
        true
    }

    /// Would this species live where the astronaut stands, at any hour?
    pub fn refuge_fit(&self, id: life::Id) -> Result<f32, &'static str> {
        if self.party.me != crate::net::proto::HOST {
            return Err("só quem hospeda o mundo pode soltar espécies nele");
        }
        if !crate::universe::formation::v10(self.planet.seed) {
            return Err("universos anteriores à versão 10 não têm essas espécies soltas");
        }
        let feet = self.feet();
        let floor = self.generator.surface_radius(to_core(feet), self.planet.radius_m);
        let here = self.exo_context(feet, feet.length() < floor - 6.0);
        let at = |night| {
            let mut c = here;
            c.place.night = night;
            c.place.storm = false;
            genetics::suits(id, &c)
        };
        let day = at(false);
        if day.is_ok() { day } else { at(true).or(day) }
    }

    /// Frees sample `i` here: the start of a population.
    pub fn found_refuge(&mut self, i: usize) -> bool {
        let Some(sample) = self.ship_systems.dome.samples.get(i).copied().filter(|s| s.healthy() == Some(true)) else { return false };
        if self.mode != Mode::Foot || self.progress.memory.genetics.refuges.len() >= MAX_REFUGES {
            return false;
        }
        let Ok(fit) = self.refuge_fit(sample.id) else { return false };
        let (at, clock, name) = (self.feet(), self.world_clock(), life::get(sample.id).name);
        self.ship_systems.dome.samples.remove(i);
        self.progress.memory.genetics.refuges.push(Refuge::founded(self.planet.seed, sample.id, at, clock, fit));
        let (forward, _, up) = self.directions();
        let ahead = (forward - up * forward.dot(up)).normalize_or_zero();
        for turn in [-0.7_f64, 0.0, 0.7] {
            let way = ahead * turn.cos() + up.cross(ahead) * turn.sin();
            self.exo.place_one(sample.id, at + way * (3.0 + f64::from(life::get(sample.id).size) * 1.5));
        }
        self.progress.xp += 40;
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.vesper.announce("refuge", Mood::Info, format!("Refúgio fundado: {name}. São poucos ainda. Em algumas décadas a gente descobre se este lugar serviu."));
        self.chronicle(format!("Um refúgio de {name} foi fundado."));
        true
    }

    /// Refuges of this planet that reach a point, the fullest first.
    pub fn refuges_at(&self, at: DVec3) -> Vec<(Refuge, f64)> {
        let clock = self.world_clock();
        let mut all: Vec<(Refuge, f64)> = self.progress.memory.genetics.refuges.iter().filter(|r| r.planet == self.planet.seed && r.holds(at, clock)).map(|r| (*r, r.share(clock))).collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        all
    }

    /// Who of the refuges lives at a site, if any of them does.
    pub(super) fn refuge_resident(&self, hash: u64, rooted: bool, at: DVec3, context: &life::ExobiologySpawnContext) -> Option<Option<life::Id>> {
        self.refuges_at(at).into_iter().find_map(|(r, share)| {
            let roll = crate::core::seed::unit_float(crate::core::seed::mix64(hash ^ mix_refuge(&r)));
            // The first families keep to the place where they were freed.
            let cradle = DVec3::from(r.at).distance(at) < 70.0;
            let taken = life::get(r.id).rooted() == rooted && roll < if cradle { share.max(0.5) } else { share } * SETTLED && genetics::suits(r.id, context).is_ok();
            taken.then_some(Some(r.id))
        })
    }

    /// Around the place where a population was freed there is always somebody,
    /// more of them as it grows; called now and then.
    pub(super) fn tend_refuge(&mut self) {
        if self.mode != Mode::Foot || std::env::var_os("AETHER_VISUAL_CLEAR").is_some() {
            return;
        }
        let Some((r, share)) = self.refuges_at(self.astronaut).into_iter().find(|(r, _)| DVec3::from(r.at).distance(self.astronaut) < CRADLE_SEEN_M) else { return };
        let cradle = DVec3::from(r.at);
        let family = self.exo.creatures.iter().filter(|c| c.id == r.id && c.position.distance(cradle) < CRADLE_SEEN_M).count();
        let radius = self.planet.radius_m;
        let open = (cradle.length() - self.generator.surface_radius(to_core(cradle), radius)).abs() < 4.0;
        if family >= 2 + (6.0 * share) as usize || self.party.keeper(cradle) != self.party.me || genetics::suits(r.id, &self.exo_context(cradle, !open && cradle.length() < self.generator.surface_radius(to_core(cradle), radius))).is_err() {
            return;
        }
        let up = cradle.normalize();
        let side = up.any_orthonormal_vector();
        // Golden-angle steps keep the group loose; below ground only the spot itself is known to be free.
        let turn = (family as f64 + f64::from(self.exo.creatures.len() as u32)) * 2.399;
        let d = (cradle + (side * turn.cos() + up.cross(side) * turn.sin()) * (8.0 + 5.0 * family as f64)).normalize();
        let at = if open { d * self.generator.surface_radius(to_core(d), radius) } else { cradle };
        if at.distance(self.astronaut) > 9.0 {
            let s = self.senses();
            self.exo.place_resident(r.id, at, &s, !open);
        }
    }

    pub(super) fn record_refuge_kill(&mut self, dead: &crate::simulation::exobio::Creature) {
        let (planet, clock) = (self.planet.seed, self.world_clock());
        let refuges = &mut self.progress.memory.genetics.refuges;
        let Some(i) = refuges.iter().position(|r| r.planet == planet && r.id == dead.id && r.holds(dead.position, clock)) else { return };
        if !refuges[i].bleed(clock) {
            refuges.remove(i);
            let name = life::get(dead.id).name;
            self.vesper.announce("refuge_lost", Mood::Warn, format!("Era um dos últimos. O refúgio de {name} não se recupera mais."));
            self.chronicle(format!("O refúgio de {name} foi caçado até o fim."));
        }
    }

    pub(super) fn refuge_news(&self, left: f64) -> Vec<String> {
        let clock = self.world_clock();
        let ours = self.progress.memory.genetics.refuges.iter().filter(|r| r.planet == self.planet.seed && (clock - r.clock) / YEAR_S >= 1.0);
        ours.filter(|r| r.share(clock) - r.share(left) > 0.02)
            .map(|r| format!("{}: a população que você soltou já ocupa {:.1} km em volta do refúgio.", life::get(r.id).name, r.reach_m(clock) / 1000.0))
            .collect()
    }

    /// `/dna`: most of every lost genome of this planet (creative).
    pub fn read_all_strands(&mut self) -> String {
        let record = self.genetic_record();
        for l in &record.lost {
            self.progress.memory.genetics.read(self.planet.seed, l.id, 0x3f_ffff);
        }
        let names: Vec<&str> = record.lost.iter().map(|l| life::get(l.id).name).collect();
        format!("Espécies perdidas deste mundo: {}.", names.join(", "))
    }
}

fn mix_refuge(r: &Refuge) -> u64 {
    crate::core::seed::mix64(r.at[0].to_bits() ^ u64::from(r.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{genetics::LOCI, voxel::{block::Voxel, interaction::Cell}, vivarium};

    fn worlds() -> impl Iterator<Item = Game> {
        (0..12_u64)
            .flat_map(|s| crate::universe::star_system::StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x4745), 14, true).planets)
            .filter(|p| p.landable())
            .map(|p| {
                let mut g = Game::new(p, 5);
                g.mode = Mode::Foot;
                g.inventory.set_creative(false);
                let up = g.astronaut.normalize();
                g.astronaut = up * (g.generator.surface_radius(to_core(up), g.planet.radius_m) + crate::core::player::PLAYER_TORSO_HEIGHT_M);
                g
            })
    }

    fn brush(g: &mut Game, x: u8, z: u8) {
        g.inventory.slots[g.inventory.selected] = crate::inventory::Stack { id: crate::archaeology::BRUSH, count: 1, wear: 0 };
        let chunk = crate::voxel::chunk::ChunkPos { x: 5, y: 5, z: 5 };
        let dirt = Voxel { id: crate::rendering::building_blocks::SUSPICIOUS, orientation: 0, state_data: crate::archaeology::STROKES - 1 };
        assert_eq!(g.brush_suspicious(Cell { chunk, xyz: [x, 1, z] }, dirt), Some(Voxel::AIR));
    }

    #[test]
    fn digging_reads_a_species_that_no_longer_lives_there() {
        let mut g = worlds().next().unwrap();
        for i in 0..40 {
            brush(&mut g, i % 8, i / 8);
        }
        assert_eq!(g.progress.finds, 40, "the finds are still handed over");
        let genomes = g.progress.memory.genetics.genomes.clone();
        assert!((1..=2).contains(&genomes.len()));
        let record = g.genetic_record();
        assert!(genomes.iter().all(|x| !record.alive.contains(&x.id)));
        assert!(genomes.iter().any(|x| x.known() >= genetics::NEEDED), "{genomes:?}");
        assert!(g.progress.memory.chronicle.iter().any(|e| e.text.starts_with("Espécie perdida")));
        // The same earth holds the same strand.
        for i in 0..40 {
            brush(&mut g, i % 8, i / 8);
        }
        assert_eq!(g.progress.memory.genetics.genomes, genomes);
    }

    #[test]
    fn a_lost_species_is_rebuilt_aboard_and_settles_another_world() {
        let mut freed = 0;
        for mut g in worlds() {
            g.read_all_strands();
            let genomes = g.progress.memory.genetics.genomes.clone();
            assert!(!g.rebuild_species(0), "only aboard");
            for x in &genomes {
                assert!(g.refuge_fit(x.id).is_err(), "it cannot return to the world that lost it");
            }
            g.mode = Mode::Mothership;
            assert!(!g.rebuild_species(0), "no biosphere yet");
            g.ship_systems.dome.installed = true;
            assert!(!g.rebuild_species(0), "no culture medium");
            for _ in 0..genetics::MEDIUM {
                assert!(g.inventory.add_block(crate::biomatter::RESIN));
            }
            assert!(g.rebuild_species(0), "{:?}", genomes[0]);
            assert_eq!(g.ship_systems.dome.samples[0].healthy(), None);
            g.tick_dome(vivarium::CYCLE_S * genetics::GESTATION * 1.01);
            assert!(g.ship_systems.dome.samples[0].healthy().is_some());
            g.ship_systems.dome.samples[0].sick = false;
            let sample = g.ship_systems.dome.samples[0];
            // The first world that suits it at the landing site.
            let Some(mut home) = worlds().find(|w| w.refuge_fit(sample.id).is_ok()) else { continue };
            home.ship_systems.dome.samples.push(sample);
            assert!(home.found_refuge(0) && home.ship_systems.dome.samples.is_empty());
            assert_eq!(home.exo.creatures.iter().filter(|c| c.id == sample.id).count(), 3);
            settles(home, sample.id);
            freed += 1;
            if freed == 4 {
                return;
            }
        }
        panic!("only {freed} species found a home");
    }

    /// Years make the refuge grow; a hunt ends it; a save keeps it.
    fn settles(mut g: Game, id: life::Id) {
        let share = |g: &Game| g.refuges_at(g.feet()).first().map(|r| r.1);
        let rooted = life::get(id).rooted();
        let count = |g: &Game| {
            let at = g.feet() * 1.0;
            let mut c = g.exo_context(at, false);
            c.place.night = life::viability(id, &c) <= 0.0;
            let aside = at + at.any_orthonormal_vector() * 100.0;
            (0..400).filter(|h| g.refuge_resident(crate::core::seed::mix64(*h), rooted, aside, &c) == Some(Some(id))).count()
        };
        let (few, then, left) = (count(&g), share(&g).unwrap(), g.world_clock());
        assert!(g.refuge_news(left).is_empty());
        g.progress.years += 40.0;
        assert!(share(&g).unwrap() > 0.9 && then < 0.06);
        assert!(count(&g) > 150 && few < 40, "{few} -> {}", count(&g));
        assert!(g.refuge_news(left).join("").contains("km"));
        let text = ron::to_string(&g.progress).unwrap();
        assert_eq!(ron::from_str::<crate::progression::Progress>(&text).unwrap().memory.genetics, g.progress.memory.genetics);
        g.exo.clear();
        g.exo.planet = g.planet.seed;
        let aside = g.astronaut.any_orthonormal_vector() * 25.0;
        g.astronaut += aside;
        (0..40).for_each(|_| g.tend_refuge());
        g.astronaut -= aside;
        let family = g.exo.creatures.iter().filter(|c| c.id == id).count();
        assert!(family <= 8, "{family}");
        homes(&g, id, family);
        let mut dead = crate::simulation::exobio::figure(id, 32, g.astronaut, g.astronaut.any_orthonormal_vector(), 1.0);
        dead.position = g.feet();
        for _ in 0..200 {
            g.record_refuge_kill(&dead);
        }
        assert_eq!(share(&g), None, "hunted to the last");
    }

    /// A family is there whenever this hour suits the species.
    fn homes(g: &Game, id: life::Id, family: usize) {
        let r = g.progress.memory.genetics.refuges[0];
        let awake = genetics::suits(id, &g.exo_context(DVec3::from(r.at), false)).is_ok();
        assert_eq!(family > 4, awake, "{} {family}", life::get(id).name);
    }

    #[test]
    fn a_bank_is_copied_once_and_fades_in_the_dark() {
        let mut seen = 0;
        for mut g in worlds() {
            let radius = g.planet.radius_m;
            if radius < 1000.0 || !g.visit_core().starts_with("Teleportado") {
                continue;
            }
            g.find_installation();
            g.inventory.set_creative(true);
            if g.gene_bank().is_empty() {
                assert!(!g.copy_bank());
                continue;
            }
            seen += 1;
            assert!(!g.copy_bank(), "the old network keeps it");
            g.claim_core();
            g.feed_core();
            let legible = |g: &mut Game| g.gene_bank().iter().map(|f| f.legible.count_ones()).sum::<u32>();
            let fresh = legible(&mut g);
            g.progress.years += 20.0;
            assert_eq!(legible(&mut g), fresh, "the core keeps it cold");
            g.progress.years += 1200.0;
            assert!(legible(&mut g) < fresh.max(1), "{fresh}");
            g.progress.years -= 1200.0;
            assert!(g.copy_bank() && !g.copy_bank());
            let read: u32 = g.progress.memory.genetics.genomes.iter().map(Genome::known).sum();
            assert_eq!(read, fresh);
            assert!(read <= 2 * LOCI);
            if seen == 3 {
                return;
            }
        }
        panic!("only {seen} banks");
    }
}
