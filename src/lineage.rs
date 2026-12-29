//! Heredity of the animals: eight genes in pairs, one copy from each parent,
//! with small mutations. Wild ones are born with genes worked out from their
//! id, so nothing is stored for them; a herd carries its own, and what the
//! player chooses to breed adds up over the generations.
use crate::{
    core::seed::{mix64, unit_float},
    universe::species::FaunaSpecies,
};
use serde::{Deserialize, Serialize};

pub const GENES: usize = 8;
/// Years between two generations of a herd left on its own.
pub const GENERATION_YEARS: f64 = 4.0;
/// Rounds simulated for one absence; what lasts longer changes no more.
const MAX_ROUNDS: u64 = 80;
/// Share of the parents that walk in from the wild when nobody chooses.
const WILD_MATES: f64 = 0.12;
/// A gene this strong, this many generations from the wild, makes a breed.
const BREED_AT: f64 = 0.5;
const BREED_GENERATION: u16 = 4;
/// Share of the wild carrying one copy of the glowing coat.
const GLOW_CARRIERS: f64 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Gene {
    Size,
    Speed,
    Yield,
    Vigor,
    Temper,
    Hue,
    Shade,
    /// Glowing coat, seen only with two copies.
    Glow,
}

impl Gene {
    pub const ALL: [Self; GENES] = [Self::Size, Self::Speed, Self::Yield, Self::Vigor, Self::Temper, Self::Hue, Self::Shade, Self::Glow];
    /// The ones that change what the animal does.
    pub const USEFUL: [Self; 5] = [Self::Size, Self::Speed, Self::Yield, Self::Vigor, Self::Temper];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Size => "Porte",
            Self::Speed => "Passo",
            Self::Yield => "Produção",
            Self::Vigor => "Vigor",
            Self::Temper => "Bravura",
            Self::Hue => "Matiz",
            Self::Shade => "Tom",
            Self::Glow => "Brilho",
        }
    }

    /// The word for a strong gene, on either side.
    const fn word(self, high: bool) -> Option<&'static str> {
        Some(match (self, high) {
            (Self::Size, true) => "porte grande",
            (Self::Size, false) => "porte pequeno",
            (Self::Speed, true) => "passo rápido",
            (Self::Speed, false) => "passo lento",
            (Self::Yield, true) => "produção alta",
            (Self::Yield, false) => "produção baixa",
            (Self::Vigor, true) => "muito vigor",
            (Self::Vigor, false) => "pouco vigor",
            (Self::Temper, true) => "bravura",
            (Self::Temper, false) => "mansidão",
            _ => return None,
        })
    }

    /// Name of the breed fixed around this gene; nobody names a breed for
    /// being slow, weak or poor.
    pub const fn breed(self, high: bool) -> Option<&'static str> {
        Some(match (self, high) {
            (Self::Size, true) => "Gigante",
            (Self::Size, false) => "Miniatura",
            (Self::Speed, true) => "Ligeira",
            (Self::Yield, true) => "Farta",
            (Self::Vigor, true) => "Rústica",
            (Self::Temper, true) => "Sentinela",
            (Self::Temper, false) => "Mansa",
            _ => return None,
        })
    }
}

/// One copy of a gene, and the wild animal it came down from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Allele {
    value: i8,
    origin: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Genome([[Allele; 2]; GENES]);

/// Dice of one birth.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = mix64(self.0.wrapping_add(0x9e37_79b9_7f4a_7c15));
        unit_float(self.0)
    }
    /// −1 to 1, mostly near 0.
    fn bell(&mut self) -> f64 {
        self.roll() + self.roll() + self.roll() - 1.5
    }
}

impl Genome {
    /// Genes of the wild animal `id`.
    pub fn wild(id: u64) -> Self {
        let mut dice = Dice(id ^ 0x4c49_4e48_4147_4553);
        let origin = (mix64(id) >> 48) as u16;
        Self(std::array::from_fn(|g| {
            [0_u16, 1].map(|copy| {
                let value = if Gene::ALL[g] == Gene::Glow { i8::from(dice.roll() < GLOW_CARRIERS / 2.0) } else { (dice.bell() * 45.0) as i8 };
                // The two copies of a wild animal are unrelated.
                Allele { value, origin: origin ^ copy }
            })
        }))
    }

    /// A young of two parents: one copy of each gene from each, now and then
    /// changed on the way.
    pub fn child(a: &Self, b: &Self, seed: u64) -> Self {
        let mut dice = Dice(seed);
        Self(std::array::from_fn(|g| {
            [a, b].map(|parent| {
                let mut copy = parent.0[g][usize::from(dice.roll() < 0.5)];
                let (drift, jump) = (dice.bell() * 6.0, dice.roll());
                if Gene::ALL[g] != Gene::Glow {
                    let leap = if jump < 0.02 { dice.bell() * 60.0 } else { 0.0 };
                    copy.value = (f64::from(copy.value) + drift + leap).round().clamp(-100.0, 100.0) as i8;
                }
                copy
            })
        }))
    }

    /// Strength of a gene, −1 to 1.
    pub fn of(&self, gene: Gene) -> f64 {
        let [a, b] = self.0[gene as usize];
        (f64::from(a.value) + f64::from(b.value)) / 200.0
    }

    pub fn glows(&self) -> bool {
        self.0[Gene::Glow as usize].iter().all(|a| a.value > 0)
    }

    pub fn carries_glow(&self) -> bool {
        !self.glows() && self.0[Gene::Glow as usize].iter().any(|a| a.value > 0)
    }

    /// Share of the genes whose two copies come from one ancestor.
    pub fn inbreeding(&self) -> f64 {
        self.0.iter().filter(|[a, b]| a.origin == b.origin).count() as f64 / GENES as f64
    }

    /// Inbreeding to expect in the young of two animals.
    pub fn kinship(a: &Self, b: &Self) -> f64 {
        let shared: usize = a.0.iter().zip(&b.0).map(|(x, y)| x.iter().map(|i| y.iter().filter(|j| i.origin == j.origin).count()).sum::<usize>()).sum();
        shared as f64 / (4 * GENES) as f64
    }

    /// Vigour left after what close kinship takes.
    fn health(&self) -> f64 {
        self.of(Gene::Vigor) - 1.2 * self.inbreeding()
    }

    /// Factor on the wait for milk, eggs, wool…
    pub fn product_wait(&self) -> f64 {
        (1.0 - 0.5 * self.of(Gene::Yield) + 0.3 * self.inbreeding()).clamp(0.5, 1.8)
    }

    /// Units per harvest.
    pub fn product_count(&self) -> u16 {
        if self.of(Gene::Yield) >= 0.6 { 2 } else { 1 }
    }

    /// Factor on the rest between two litters.
    pub fn breeding_wait(&self) -> f64 {
        (1.0 - 0.5 * self.health()).clamp(0.5, 2.5)
    }

    pub fn growth_rate(&self) -> f64 {
        (1.0 + 0.5 * self.health()).clamp(0.4, 1.5)
    }

    /// Factor on the bite of a guardian.
    pub fn bite(&self) -> f64 {
        1.0 + 0.4 * self.of(Gene::Temper) + 0.3 * self.of(Gene::Size)
    }

    /// Factor on how far food calls it: tame ones come from farther.
    pub fn lure(&self) -> f64 {
        1.0 - 0.6 * self.of(Gene::Temper)
    }

    /// Body, gait and coat of `kind` with these genes.
    pub fn dress(&self, kind: &FaunaSpecies) -> FaunaSpecies {
        let mut s = kind.clone();
        s.size_m *= 1.0 + 0.35 * self.of(Gene::Size);
        s.speed_m_s *= 1.0 + 0.3 * self.of(Gene::Speed);
        let (hue, shade) = (self.of(Gene::Hue) as f32, self.of(Gene::Shade) as f32);
        let coat = |c: [f32; 3]| {
            // Turns the colour about grey, then lightens or darkens it.
            let (sin, cos) = (hue * 1.2).sin_cos();
            let (k, r) = ((1.0 - cos) / 3.0, sin / 3.0_f32.sqrt());
            std::array::from_fn(|i| {
                let v = c[i] * (cos + k) + c[(i + 1) % 3] * (k - r) + c[(i + 2) % 3] * (k + r);
                (v * (1.0 + 0.55 * shade)).clamp(0.02, 0.98)
            })
        };
        (s.color, s.accent) = (coat(s.color), coat(s.accent));
        s.bioluminescent |= self.glows();
        s
    }

    /// The strong genes in words, strongest first.
    pub fn words(&self) -> Vec<&'static str> {
        let mut strong: Vec<(f64, &'static str)> = Gene::USEFUL
            .iter()
            .map(|g| (self.of(*g), *g))
            .filter(|(x, _)| x.abs() >= 0.25)
            .filter_map(|(x, g)| Some((x.abs(), g.word(x > 0.0)?)))
            .collect();
        strong.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut words: Vec<&str> = strong.into_iter().map(|w| w.1).collect();
        if self.glows() {
            words.push("pelagem que brilha");
        }
        words
    }

    /// The breed an animal of this generation belongs to: its strongest gene.
    pub fn breed(&self, generation: u16) -> Option<(Gene, bool)> {
        let best = Gene::USEFUL.into_iter().map(|g| (g, self.of(g))).filter(|(g, x)| x.abs() >= BREED_AT && g.breed(*x > 0.0).is_some()).max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
        (generation >= BREED_GENERATION).then_some((best.0, best.1 > 0.0))
    }

    /// How well it does with nobody to feed and choose it.
    fn fitness(&self) -> f64 {
        let extreme = |g| self.of(g) * self.of(g);
        (1.0 + 0.8 * self.health() - 0.9 * self.of(Gene::Yield).max(0.0) - 0.7 * extreme(Gene::Size) - 0.4 * extreme(Gene::Temper) - 0.5 * extreme(Gene::Shade)).max(0.05)
    }
}

/// What a herd animal keeps besides its body.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub genome: Genome,
    /// 0 for one caught in the wild.
    pub generation: u16,
}

impl Line {
    pub fn wild(id: u64) -> Self {
        Self { genome: Genome::wild(id), generation: 0 }
    }

    pub fn child(a: &Self, b: &Self, seed: u64) -> Self {
        Self { genome: Genome::child(&a.genome, &b.genome, seed), generation: a.generation.max(b.generation).saturating_add(1) }
    }
}

/// A breed the player made, in `ecomemory::Memory`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Breed {
    pub planet: u64,
    pub species: u64,
    pub gene: Gene,
    pub high: bool,
    pub year: f64,
}

/// `generations` of a herd that breeds as it likes: as many animals as
/// before, each round born of the fittest and of the odd wild mate.
pub fn left_alone(herd: &[Line], generations: u64, seed: u64) -> Vec<Line> {
    let mut now = herd.to_vec();
    if now.len() < 2 {
        return now;
    }
    let mut dice = Dice(seed);
    for round in 0..generations.min(MAX_ROUNDS) {
        let weights: Vec<f64> = now.iter().map(|l| l.genome.fitness()).collect();
        let total: f64 = weights.iter().sum();
        let mut pick = |other: Option<usize>| loop {
            let mut at = dice.roll() * total;
            let i = weights.iter().position(|w| { at -= w; at <= 0.0 }).unwrap_or(now.len() - 1);
            if Some(i) != other {
                break (i, dice.roll(), dice.0);
            }
        };
        now = (0..now.len())
            .map(|_| {
                let (mother, _, _) = pick(None);
                let (father, stray, salt) = pick(Some(mother));
                let mate = if stray < WILD_MATES { Line::wild(salt) } else { now[father] };
                Line::child(&now[mother], &mate, salt ^ round)
            })
            .collect();
    }
    let first = herd.iter().map(|l| l.generation).max().unwrap_or(0);
    let last = first.saturating_add(generations.min(u64::from(u16::MAX)) as u16);
    now.iter_mut().for_each(|l| l.generation = last);
    now
}

/// The kind an animal belongs to, without its own size and coat.
pub fn kind_of(planet: u64, species: &FaunaSpecies) -> FaunaSpecies {
    let biome = crate::universe::biome::Biome::from_surface_id(species.biome_id);
    if let (Some(biome), Some(niche)) = (biome, crate::universe::demiurge::niche_of(planet, species.id)) {
        return crate::universe::species::fauna(planet, biome, niche);
    }
    biome
        .and_then(|b| (0..crate::universe::wildlife::land_niches(planet)).map(|n| crate::universe::species::fauna(planet, b, n)).find(|s| s.id == species.id))
        .unwrap_or_else(|| species.clone())
}

/// What the player calls an animal.
pub fn name(id: u64) -> &'static str {
    const NAMES: [&str; 48] = [
        "Alecrim", "Amora", "Anis", "Avelã", "Brasa", "Brisa", "Cacau", "Caju", "Canela", "Cedro", "Cometa", "Coral",
        "Cravo", "Cristal", "Damasco", "Estrela", "Faísca", "Farol", "Feijão", "Flecha", "Gengibre", "Girassol", "Granito", "Jabuti",
        "Jasmim", "Lince", "Lua", "Malte", "Marfim", "Mel", "Musgo", "Neblina", "Nuvem", "Opala", "Orvalho", "Pimenta",
        "Pinhão", "Quartzo", "Raio", "Sagu", "Sálvia", "Sereno", "Tâmara", "Tomilho", "Trovão", "Trufa", "Vento", "Zinco",
    ];
    NAMES[(mix64(id ^ 0x4e4f_4d45) % NAMES.len() as u64) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mean(herd: &[Line], gene: Gene) -> f64 {
        herd.iter().map(|l| l.genome.of(gene)).sum::<f64>() / herd.len() as f64
    }

    fn founders(n: u64) -> Vec<Line> {
        (0..n).map(|i| Line::wild(mix64(i))).collect()
    }

    /// Keeps the best `keep` of each round by one gene, `size` at a time.
    fn select(herd: &[Line], gene: Gene, rounds: u64, size: usize, keep: usize) -> Vec<Line> {
        let mut now = herd.to_vec();
        for round in 0..rounds {
            now.sort_by(|a, b| b.genome.of(gene).total_cmp(&a.genome.of(gene)));
            now.truncate(keep);
            now = (0..size).map(|i| Line::child(&now[i % keep], &now[(i / keep + i + 1) % keep], mix64(round << 16 | i as u64))).collect();
        }
        now
    }

    #[test]
    fn wild_animals_differ_and_repeat() {
        let all = founders(4000);
        assert_eq!(all[7], founders(8)[7]);
        for g in Gene::USEFUL {
            let m = mean(&all, g);
            let spread = (all.iter().map(|l| (l.genome.of(g) - m).powi(2)).sum::<f64>() / 4000.0).sqrt();
            assert!(m.abs() < 0.02 && (0.1..0.25).contains(&spread), "{g:?} {m} {spread}");
        }
        assert!(all.iter().all(|l| l.genome.inbreeding() == 0.0 && l.genome.breed(l.generation).is_none()));
        let glowing = all.iter().filter(|l| l.genome.glows()).count();
        assert!((1..60).contains(&glowing), "{glowing}");
    }

    #[test]
    fn brothers_are_no_copies_and_stay_near_their_parents() {
        let p = founders(2);
        let litter: Vec<Line> = (0..300).map(|i| Line::child(&p[0], &p[1], mix64(i))).collect();
        assert!(litter.iter().enumerate().all(|(i, a)| litter[..i].iter().all(|b| a.genome != b.genome)));
        for g in Gene::USEFUL {
            assert!((mean(&litter, g) - mean(&p, g)).abs() < 0.05, "{g:?}");
        }
        assert!(litter.iter().all(|l| l.generation == 1 && l.genome.inbreeding() == 0.0));
        let kin = Genome::kinship(&litter[0].genome, &litter[1].genome);
        assert!((0.0..=0.5).contains(&kin));
        let average = litter.windows(2).map(|w| Genome::kinship(&w[0].genome, &w[1].genome)).sum::<f64>() / 299.0;
        assert!((average - 0.25).abs() < 0.03, "siblings share a quarter: {average}");
    }

    #[test]
    fn choosing_makes_a_breed_in_a_few_generations() {
        let wild = founders(12);
        let bred = select(&wild, Gene::Yield, 10, 12, 4);
        let (before, after) = (mean(&wild, Gene::Yield), mean(&bred, Gene::Yield));
        assert!(after > before + 0.4, "{before} {after}");
        assert_eq!(bred.iter().filter_map(|l| l.genome.breed(l.generation)).next(), Some((Gene::Yield, true)));
        assert!(bred[0].genome.product_wait() < 0.95 * wild[0].genome.product_wait());
        // Few parents cost kinship, and kinship costs young.
        let close = select(&wild, Gene::Yield, 10, 12, 2);
        let kin = |h: &[Line]| h.iter().map(|l| l.genome.inbreeding()).sum::<f64>() / h.len() as f64;
        assert!(kin(&close) > kin(&bred) && kin(&bred) > 0.05, "{} {}", kin(&close), kin(&bred));
        let mut twin = wild[0].genome;
        twin.0.iter_mut().for_each(|p| p[1].origin = p[0].origin);
        assert!(twin.breeding_wait() > wild[0].genome.breeding_wait() && twin.growth_rate() < wild[0].genome.growth_rate());
    }

    #[test]
    fn a_glowing_coat_skips_generations() {
        let carrier = |id: u64| {
            let mut l = Line::wild(id);
            (l.genome.0[7][0].value, l.genome.0[7][1].value) = (1, 0);
            l
        };
        let (a, b) = (carrier(1), carrier(2));
        assert!(!a.genome.glows() && a.genome.carries_glow());
        let shining = (0..1000).filter(|i| Line::child(&a, &b, mix64(*i)).genome.glows()).count();
        assert!((200..300).contains(&shining), "one in four: {shining}");
    }

    #[test]
    fn a_breed_left_alone_goes_back_to_the_wild() {
        let bred = select(&founders(12), Gene::Yield, 12, 12, 4);
        let near = left_alone(&bred, 2, 5);
        let far = left_alone(&bred, 60, 5);
        assert_eq!((near.len(), far.len()), (12, 12));
        assert_eq!(far[0].generation, bred[0].generation + 60);
        assert_eq!(far, left_alone(&bred, 60, 5), "the same years give the same herd");
        assert!(mean(&far, Gene::Yield) < mean(&bred, Gene::Yield) - 0.25, "{} {}", mean(&far, Gene::Yield), mean(&bred, Gene::Yield));
        assert!(mean(&near, Gene::Yield) > mean(&far, Gene::Yield));
        assert_eq!(left_alone(&bred[..1], 60, 5), bred[..1], "one alone leaves no young");
    }

    #[test]
    fn genes_show_on_the_body() {
        let kind = crate::universe::species::fauna(5, crate::universe::biome::Biome::from_surface_id(161).unwrap(), 1);
        let mut g = Genome::wild(3);
        let set = |g: &mut Genome, gene: Gene, v: i8| g.0[gene as usize].iter_mut().for_each(|a| a.value = v);
        set(&mut g, Gene::Size, 100);
        set(&mut g, Gene::Shade, -100);
        let big = g.dress(&kind);
        assert!((big.size_m / kind.size_m - 1.35).abs() < 1e-9);
        assert!(big.color.iter().sum::<f32>() < kind.color.iter().sum::<f32>());
        set(&mut g, Gene::Glow, 1);
        assert!(g.dress(&kind).bioluminescent && g.words().contains(&"porte grande"));
        assert_eq!(kind_of(5, &big).size_m, kind.size_m);
    }
}
