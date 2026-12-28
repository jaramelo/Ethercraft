//! The herd over the generations: births told by name, breeds recognised,
//! animals set free and what the years did while the player was away.
use super::*;
use crate::{
    lineage::{self, Breed, Gene, Genome},
    simulation::livestock::{Succession, Tame},
    vesper::Mood,
};

const MAX_BREEDS: usize = 256;
/// Farthest two animals may stand to breed; the same as in `livestock`.
const PAIR_M: f64 = 6.0;

fn ordinal(generation: u16) -> String {
    if generation == 0 { "da natureza".into() } else { format!("{generation}ª geração") }
}

/// "Lua · 3ª geração · porte grande, produção alta".
pub fn card(t: &Tame) -> String {
    let words = t.line.genome.words();
    let mut text = format!("{} · {}", lineage::name(t.animal.spawn.id), ordinal(t.line.generation));
    if !words.is_empty() {
        text += &format!(" · {}", words.join(", "));
    }
    text
}

fn mean(herd: &[Genome], gene: Gene) -> f64 {
    herd.iter().map(|g| g.of(gene)).sum::<f64>() / herd.len().max(1) as f64
}

impl Game {
    /// Who the tame animal within reach is.
    pub fn herd_label(&self) -> Option<String> {
        Some(card(&self.livestock[self.near_animals().0?]))
    }

    /// Tells what to expect when a second animal is fed beside the first.
    pub(super) fn tell_pair(&mut self, i: usize) {
        let me = &self.livestock[i];
        let (id, at, kind) = (me.animal.spawn.id, me.animal.position, me.animal.spawn.species.id);
        let mate = self.livestock.iter().find(|t| {
            t.fed && t.planet == me.planet && t.animal.spawn.id != id && t.animal.spawn.species.id == kind && t.growth >= 0.95 && t.animal.position.distance(at) < PAIR_M
        });
        let text = mate.map_or_else(
            || format!("{} comeu e procura par: alimente outro adulto da mesma espécie a até 6 m.", lineage::name(id)),
            |m| {
                let kin = 100.0 * Genome::kinship(&me.line.genome, &m.line.genome);
                let risk = if kin >= 25.0 { " Parentes próximos geram crias mais fracas." } else { "" };
                format!("{} e {}: a cria deve ter {kin:.0}% de consanguinidade.{risk}", lineage::name(id), lineage::name(m.animal.spawn.id))
            },
        );
        self.chat.print(text);
    }

    /// Presents the last `births` young of the herd.
    pub(super) fn welcome_young(&mut self, births: usize) {
        let first = self.livestock.len().saturating_sub(births);
        let cards: Vec<String> = self.livestock[first..].iter().map(card).collect();
        for card in cards {
            self.chat.print(format!("Nasceu {card}."));
        }
        self.name_breeds();
    }

    /// A strong trait held by an animal some generations from the wild is a
    /// new breed, told once for each kind.
    pub(super) fn name_breeds(&mut self) {
        let (planet, year) = (self.planet.seed, self.world_year());
        let found: Vec<(u64, String, Gene, bool, u16)> = self
            .livestock
            .iter()
            .filter(|t| t.planet == planet)
            .filter_map(|t| {
                let (gene, high) = t.line.genome.breed(t.line.generation)?;
                Some((t.animal.spawn.species.id, t.animal.spawn.species.name.clone(), gene, high, t.line.generation))
            })
            .collect();
        for (species, kind, gene, high, generation) in found {
            let known = &mut self.progress.memory.breeds;
            if known.len() >= MAX_BREEDS || known.iter().any(|b| b.planet == planet && b.species == species && b.gene == gene && b.high == high) {
                continue;
            }
            known.push(Breed { planet, species, gene, high, year });
            let breed = gene.breed(high).unwrap_or_default();
            self.progress.xp += 60;
            self.sounds.push(crate::audio::Sfx::Confirm);
            self.vesper.announce("breed", Mood::Info, format!("Suas escolhas fixaram uma raça nova: {kind} {breed}, na {generation}ª geração. Nenhum bicho solto é assim."));
            self.chronicle(format!("Raça {breed} de {kind} fixada na {generation}ª geração."));
        }
    }

    /// Living members of a breed on this planet.
    pub fn breed_count(&self, b: &Breed) -> usize {
        self.livestock
            .iter()
            .filter(|t| t.planet == b.planet && t.animal.spawn.species.id == b.species && t.line.genome.breed(t.line.generation) == Some((b.gene, b.high)))
            .count()
    }

    /// Lets one animal go: the herd has a limit, and choosing is also
    /// deciding who does not stay.
    pub fn release_tame(&mut self, id: u64) {
        let planet = self.planet.seed;
        let Some(i) = self.livestock.iter().position(|t| t.planet == planet && t.animal.spawn.id == id) else { return };
        let t = self.livestock.remove(i);
        self.feedback_bursts.push((t.animal.position + t.animal.position.normalize_or_zero() * 0.6, [0.75, 0.85, 0.70]));
        self.chat.print(format!("{} seguiu de volta para a natureza.", lineage::name(id)));
    }

    /// What `years` away did to the herd here.
    pub(super) fn herd_news(&mut self, years: f64) -> Vec<String> {
        let (planet, clock) = (self.planet.seed, self.world_clock());
        let told = crate::simulation::livestock::generations_while_away(&mut self.livestock, planet, years, clock);
        if !told.is_empty() {
            self.name_breeds();
        }
        told.iter().map(Self::tell_succession).collect()
    }

    fn tell_succession(s: &Succession) -> String {
        let shift = |g: Gene| mean(&s.after, g) - mean(&s.before, g);
        let far = |rise: bool| {
            let sign = if rise { 1.0 } else { -1.0 };
            Gene::USEFUL.into_iter().map(|g| (g, shift(g) * sign)).filter(|x| x.1 >= 0.12).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0.label().to_lowercase())
        };
        let change = match (far(true), far(false)) {
            (Some(up), Some(down)) => format!("têm mais {up} e menos {down}"),
            (Some(up), None) => format!("têm mais {up}"),
            (None, Some(down)) => format!("têm menos {down}"),
            (None, None) => "se parecem com os que você deixou".into(),
        };
        let time = if s.generations == 1 { "Uma geração se passou".into() } else { format!("{} gerações se passaram", s.generations) };
        format!("{time} no seu rebanho de {}: quem está aqui descende dos que você criou, e agora {change}.", s.species)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{simulation::biosphere::{Animal, Spawn}, tools, universe::{biome::Biome, species}};

    fn herd(n: u64) -> Game {
        let mut g = Game::new(Planet::generate(72, 0), 17);
        g.mode = Mode::Foot;
        let kind = (0..5).map(|n| species::fauna(g.planet.seed, Biome::from_surface_id(161).unwrap(), n)).find(|s| s.diet == species::Diet::Herbivore).unwrap();
        for id in 1..=n {
            let spawn = Spawn { id, home: g.astronaut, species: kind.clone(), phase: 0.0, water: None }.dressed();
            let mut t = Tame::new(g.planet.seed, Animal { position: g.astronaut, heading: 0.0, active: true, motion: Default::default(), spawn });
            t.growth = 1.0;
            g.livestock.push(t);
        }
        g
    }

    #[test]
    fn a_caught_animal_keeps_the_body_it_had_in_the_wild() {
        let mut g = herd(1);
        let animal = g.livestock.pop().unwrap().animal;
        let was = animal.spawn.species.clone();
        g.biosphere.animals = vec![animal];
        g.inventory.slots[g.inventory.selected] = crate::inventory::Stack { id: tools::FRUIT, count: 3, wear: 0 };
        assert!(g.interact_animal());
        let t = &g.livestock[0];
        assert_eq!((t.animal.spawn.species.size_m, t.animal.spawn.species.color), (was.size_m, was.color));
        // The save gives the same animal back, old ones without genes too.
        let mut saved = crate::mothership_store::SavedTame::of(t).unwrap();
        for line in [saved.line, None] {
            saved.line = line;
            let back = saved.back().unwrap();
            assert_eq!((back.line, back.animal.spawn.species.size_m, back.animal.spawn.species.color), (t.line, was.size_m, was.color));
        }
        assert!(g.herd_label().unwrap().contains("da natureza"));
    }

    #[test]
    fn a_rich_line_gives_twice_and_a_breed_is_told_once() {
        let mut g = herd(12);
        // Always the best four for yield, as a farmer would.
        for round in 0..14_u64 {
            g.livestock.sort_by(|a, b| b.line.genome.of(Gene::Yield).total_cmp(&a.line.genome.of(Gene::Yield)));
            let best: Vec<_> = g.livestock[..4].iter().map(|t| t.line).collect();
            for (i, t) in g.livestock.iter_mut().enumerate() {
                let line = lineage::Line::child(&best[i % 4], &best[(i / 4 + i + 1) % 4], crate::core::seed::mix64(round << 8 | i as u64));
                *t = t.clone().with_line(line);
            }
        }
        g.name_breeds();
        g.name_breeds();
        let farta: Vec<_> = g.progress.memory.breeds.iter().filter(|b| b.gene == Gene::Yield).cloned().collect();
        assert_eq!(farta.len(), 1);
        assert!(g.breed_count(&farta[0]) > 0);
        assert!(g.progress.memory.chronicle.iter().any(|e| e.text.contains("Raça Farta")));
        g.livestock.sort_by(|a, b| b.line.genome.of(Gene::Yield).total_cmp(&a.line.genome.of(Gene::Yield)));
        g.livestock.truncate(1);
        assert_eq!(g.livestock[0].line.genome.product_count(), 2);
        g.inventory = crate::inventory::Inventory::default();
        g.inventory.slots.iter_mut().for_each(|s| *s = Default::default());
        assert!(g.interact_animal());
        let product = crate::simulation::livestock::product_of(&g.livestock[0].animal.spawn.species).unwrap().0;
        assert_eq!(g.inventory.slots.iter().filter(|s| s.id == product).map(|s| s.count).sum::<u16>(), 2);
        assert!(g.livestock[0].product_in < crate::simulation::livestock::PRODUCT_COOLDOWN_S * 0.9);
        let text = ron::to_string(&g.progress).unwrap();
        assert_eq!(ron::from_str::<crate::progression::Progress>(&text).unwrap().memory.breeds, g.progress.memory.breeds);
    }

    #[test]
    fn decades_away_bring_other_generations_and_news() {
        let mut g = herd(6);
        let ids: Vec<u64> = g.livestock.iter().map(|t| t.animal.spawn.id).collect();
        g.leave_planet();
        g.progress.years += 60.0;
        let born = g.livestock.len();
        g.arrive_on_surface();
        assert!(g.livestock.len() > born, "young were born too");
        assert!(g.livestock.iter().all(|t| !ids.contains(&t.animal.spawn.id) && t.line.generation >= 15));
        let id = g.livestock[0].animal.spawn.id;
        let left = g.livestock.len();
        g.release_tame(id);
        assert_eq!(g.livestock.len(), left - 1);
        // A short trip leaves everybody as they were.
        let ids: Vec<u64> = g.livestock.iter().map(|t| t.animal.spawn.id).collect();
        assert!(g.herd_news(2.0).is_empty());
        assert_eq!(ids, g.livestock.iter().map(|t| t.animal.spawn.id).collect::<Vec<_>>());
        assert!(g.herd_news(40.0)[0].contains("10 gerações"));
    }
}
