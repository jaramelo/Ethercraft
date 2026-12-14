//! Seed worlds (worldgen v9): most living planets were stocked by the
//! Diáspora with a single founder lineage plus soil and pollinator
//! invertebrates. Pre-war "engineered adaptive radiation" packages sped up
//! speciation, so in the few thousand years since the colonies were seeded
//! the founder filled every niche: grazers, gliders, hunters, swimmers.
//! One living world in four stayed a mixed "Arca da Diáspora".
//!
//! Original invented genera; the premise (one founder radiating into every
//! niche) is a speculative-evolution genre convention, not any one work.
use super::{species::BodyPlan, taxonomy::Taxon};
use crate::core::seed::mix64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Founder {
    Rodents,
    Songbirds,
    Turtles,
    Cattle,
    Felines,
    Primates,
}

impl Founder {
    pub const ALL: [Self; 6] = [
        Self::Rodents,
        Self::Songbirds,
        Self::Turtles,
        Self::Cattle,
        Self::Felines,
        Self::Primates,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Rodents => "roedores (ratos e hamsters de laboratório)",
            Self::Songbirds => "aves canoras (canários de viveiro)",
            Self::Turtles => "quelônios (tartarugas de água doce)",
            Self::Cattle => "bovinos (gado leiteiro)",
            Self::Felines => "felinos (gatos domésticos)",
            Self::Primates => "primatas (bugios de reserva)",
        }
    }

    /// Why the Diáspora chose this founder, for the dossier.
    pub fn story(self) -> &'static str {
        match self {
            Self::Rodents => "Biomassa rápida e ciclos curtos: os roedores eram o padrão dos lotes de terraformação baratos.",
            Self::Songbirds => "Canários acompanhavam as colônias como sentinelas de ar; soltos, herdaram o planeta inteiro.",
            Self::Turtles => "Metabolismo lento e resistência à fome: ideais para mundos de colheita incerta.",
            Self::Cattle => "Uma fazenda orbital abandonada: só o rebanho e seus insetos desceram.",
            Self::Felines => "Gatos de bordo trazidos contra pragas; sem predadores, viraram a fauna de um mundo.",
            Self::Primates => "Uma reserva de bugios em domo pressurizado que se rompeu após a Guerra no Céu.",
        }
    }

    /// The derived lineage that fills `body` on this world. Crawlers stay
    /// the invertebrate companions (`None`: use the ordinary pool).
    pub fn taxon(self, body: BodyPlan) -> Option<Taxon> {
        use BodyPlan as B;
        let table: &[(BodyPlan, Taxon)] = match self {
            Self::Rodents => &ROD,
            Self::Songbirds => &BIRD,
            Self::Turtles => &TURTLE,
            Self::Cattle => &COW,
            Self::Felines => &CAT,
            Self::Primates => &PRIMATE,
        };
        if body == B::Crawler {
            return None;
        }
        table.iter().find(|(b, _)| *b == body).map(|(_, t)| *t)
    }
}

/// The founder of a planet, or `None` for non-v9 worlds, lifeless worlds and
/// the mixed "Arca da Diáspora" quarter.
pub fn founder(planet: u64) -> Option<Founder> {
    if !super::formation::v9(planet) || !super::ecology::biosphere(planet) {
        return None;
    }
    let h = mix64(planet ^ 0x5345_4544_574f_524c);
    if h % 4 == 0 {
        return None;
    }
    Some(Founder::ALL[((h >> 8) % Founder::ALL.len() as u64) as usize])
}

const fn s(
    class: &'static str,
    order: &'static str,
    family: &'static str,
    genus: &'static str,
    ancestor: &'static str,
    adaptation: &'static str,
) -> Taxon {
    Taxon {
        phylum: "Chordata",
        class,
        order,
        family,
        genus,
        ancestor,
        adaptation,
    }
}

const MA: &str = "Mammalia";
const ROD: [(BodyPlan, Taxon); 6] = [
    (BodyPlan::Grazer, s(MA, "Megarodentia", "Bovimyidae", "Bovimys", "ratos-semente", "roedor pastador do porte de um cervo")),
    (BodyPlan::Glider, s(MA, "Volantirodentia", "Velomyidae", "Velomys", "ratos-semente", "membranas entre os membros; plana entre copas")),
    (BodyPlan::Hopper, s(MA, "Rodentia", "Saltomyidae", "Saltomys", "hamsters-semente", "pernas traseiras longas; salta como lebre")),
    (BodyPlan::Predator, s(MA, "Carnirodentia", "Lycomyidae", "Lycomys", "ratos-semente", "incisivos em lâmina; caça em matilha")),
    (BodyPlan::Herptile, s(MA, "Cataphractorodentia", "Armomyidae", "Armomys", "hamsters-semente", "pelos fundidos em placas córneas")),
    (BodyPlan::Swimmer, s(MA, "Natantirodentia", "Natomyidae", "Natomys", "ratos-semente", "cauda achatada em nadadeira; caça peixes")),
];
const AV: &str = "Aves";
const BIRD: [(BodyPlan, Taxon); 6] = [
    (BodyPlan::Grazer, s(AV, "Cursoriformes", "Megaserinidae", "Megaserinus", "canários-semente", "perdeu o voo; pasta em bandos, 2 m de altura")),
    (BodyPlan::Glider, s(AV, "Passeriformes", "Aeroserinidae", "Aeroserinus", "canários-semente", "asas longas; plana em correntes térmicas")),
    (BodyPlan::Hopper, s(AV, "Passeriformes", "Saltiserinidae", "Saltiserinus", "canários-semente", "salta entre galhos e rochas")),
    (BodyPlan::Predator, s(AV, "Raptoserinida", "Raptoserinidae", "Raptoserinus", "canários-semente", "bico em gancho; caçador de emboscada")),
    (BodyPlan::Herptile, s(AV, "Passeriformes", "Scutoserinidae", "Scutoserinus", "canários-semente", "penas rígidas em escudo")),
    (BodyPlan::Swimmer, s(AV, "Mergiserinida", "Mergiserinidae", "Mergiserinus", "canários-semente", "asas viraram remos; mergulha fundo")),
];
const RE: &str = "Reptilia";
const TURTLE: [(BodyPlan, Taxon); 6] = [
    (BodyPlan::Grazer, s(RE, "Testudines", "Pratochelyidae", "Pratochelys", "tartarugas-semente", "casco alto; pasta em campos abertos")),
    (BodyPlan::Glider, s(RE, "Pterochelonia", "Pterochelyidae", "Pterochelys", "tartarugas-semente", "casco leve e abas de pele; plana de penhascos")),
    (BodyPlan::Hopper, s(RE, "Cursochelonia", "Dromochelyidae", "Dromochelys", "tartarugas-semente", "perdeu o casco; corredor veloz")),
    (BodyPlan::Predator, s(RE, "Raptochelonia", "Lycochelyidae", "Lycochelys", "tartarugas-semente", "bico serrilhado; predador de emboscada")),
    (BodyPlan::Herptile, s(RE, "Testudines", "Petrochelyidae", "Petrochelys", "tartarugas-semente", "casco espesso como rocha")),
    (BodyPlan::Swimmer, s(RE, "Testudines", "Natochelyidae", "Natochelys", "tartarugas-semente", "nadadeiras longas; mar aberto")),
];
const COW: [(BodyPlan, Taxon); 6] = [
    (BodyPlan::Grazer, s(MA, "Artiodactyla", "Megabovidae", "Gigantobos", "gado-semente", "gigante de 4 m que pasta copas baixas")),
    // Cattle do not glide: the pollinating insects that came with them do.
    (BodyPlan::Glider, Taxon { phylum: "Arthropoda", class: "Insecta", order: "Odonata", family: "Libellulidae", genus: "Libellula", ancestor: "libélulas companheiras", adaptation: "" }),
    (BodyPlan::Hopper, s(MA, "Artiodactyla", "Saltibovidae", "Saltibos", "gado-semente", "cabra de penhasco, pernas finas")),
    (BodyPlan::Predator, s(MA, "Carnartiodactyla", "Lycobovidae", "Lycobos", "gado-semente", "chifres em gancho; carnívoro oportunista")),
    (BodyPlan::Herptile, s(MA, "Cataphractartiodactyla", "Armobovidae", "Armobos", "gado-semente", "couraça de queratina")),
    (BodyPlan::Swimmer, s(MA, "Artiodactyla", "Hippobovidae", "Potamobos", "gado-semente", "vive nos rios; só olhos e narinas à tona")),
];
const CAT: [(BodyPlan, Taxon); 6] = [
    (BodyPlan::Grazer, s(MA, "Herbifelida", "Pratofelidae", "Pratofelis", "gatos-semente", "dentes viraram moinhos; pasta")),
    (BodyPlan::Glider, s(MA, "Volantifelida", "Volofelidae", "Volofelis", "gatos-semente", "membranas de planar entre as patas")),
    (BodyPlan::Hopper, s(MA, "Carnivora", "Saltofelidae", "Saltofelis", "gatos-semente", "salta 6 m entre rochas")),
    (BodyPlan::Predator, s(MA, "Carnivora", "Tyrannofelidae", "Tyrannofelis", "gatos-semente", "superpredador do porte de um tigre")),
    (BodyPlan::Herptile, s(MA, "Cataphractofelida", "Armofelidae", "Armofelis", "gatos-semente", "pele espessa em escamas córneas")),
    (BodyPlan::Swimmer, s(MA, "Natantifelida", "Lutrofelidae", "Lutrofelis", "gatos-semente", "corpo de lontra; pesca em rios")),
];
const PRIMATE: [(BodyPlan, Taxon); 6] = [
    (BodyPlan::Grazer, s(MA, "Primates", "Megalouattidae", "Pratalouatta", "bugios-semente", "desceu das árvores; pasta em bandos")),
    (BodyPlan::Glider, s(MA, "Volantiprimates", "Pteralouattidae", "Pteralouatta", "bugios-semente", "patágio entre braços e pernas")),
    (BodyPlan::Hopper, s(MA, "Primates", "Saltalouattidae", "Saltalouatta", "bugios-semente", "braquiador e saltador de rochedos")),
    (BodyPlan::Predator, s(MA, "Raptoprimates", "Lycalouattidae", "Lycalouatta", "bugios-semente", "caninos longos; caça cooperativa")),
    (BodyPlan::Herptile, s(MA, "Cataphractoprimates", "Armalouattidae", "Armalouatta", "bugios-semente", "calosidades em placas dorsais")),
    (BodyPlan::Swimmer, s(MA, "Natantiprimates", "Natalouattidae", "Natalouatta", "bugios-semente", "mãos palmadas; mergulha por moluscos")),
];

/// Orders introduced by seed worlds, mapped to the body they should grow.
/// `animal_genome` consults this before its generic order table.
pub fn anatomy_hint(order: &str) -> Option<super::animal_genome::Anatomy> {
    use super::animal_genome::Anatomy as A;
    Some(match order {
        "Carnirodentia" | "Carnartiodactyla" | "Raptoprimates" => A::Carnivore,
        "Megarodentia" | "Herbifelida" => A::Hoofed,
        "Volantirodentia" | "Volantifelida" | "Volantiprimates" => A::Winged,
        "Cataphractorodentia" | "Cataphractartiodactyla" | "Cataphractofelida" | "Cataphractoprimates" => A::Shelled,
        "Natantirodentia" | "Mergiserinida" | "Natantifelida" | "Natantiprimates" => A::Fish,
        "Pterochelonia" | "Cursochelonia" | "Raptochelonia" => A::Reptile,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_founder_fills_each_niche_and_stays_terrestrial() {
        let bodies = [
            BodyPlan::Grazer,
            BodyPlan::Glider,
            BodyPlan::Hopper,
            BodyPlan::Predator,
            BodyPlan::Herptile,
            BodyPlan::Swimmer,
        ];
        for founder in Founder::ALL {
            assert!(founder.taxon(BodyPlan::Crawler).is_none(), "crawlers are companions");
            let mut genera = std::collections::HashSet::new();
            for body in bodies {
                let t = founder.taxon(body).unwrap_or_else(|| panic!("{founder:?} lacks {body:?}"));
                assert!(!t.ancestor.is_empty(), "every lineage names its Earth ancestor");
                assert!(genera.insert(t.genus), "{founder:?} repeats {}", t.genus);
            }
        }
    }

    #[test]
    fn founders_only_on_living_v9_worlds_with_a_mixed_quarter() {
        let v8 = 0xA378_0300_0000_1234_u64;
        assert_eq!(founder(v8), None, "v8 worlds keep their mixed fauna");
        let living: Vec<u64> = (0..4000u64)
            .map(|i| 0xA379_0000_0000_0000 | (3_u64 << 40) | (295_u64 << 28) | i)
            .filter(|s| super::super::ecology::biosphere(*s))
            .collect();
        assert!(living.len() > 100);
        let mixed = living.iter().filter(|s| founder(**s).is_none()).count();
        let share = mixed as f64 / living.len() as f64;
        assert!((0.15..0.35).contains(&share), "arca share {share}");
        for f in Founder::ALL {
            assert!(living.iter().any(|s| founder(*s) == Some(f)), "{f:?} never chosen");
        }
    }

    #[test]
    fn seed_orders_grow_the_body_of_their_niche() {
        use super::super::animal_genome::Anatomy as A;
        assert_eq!(anatomy_hint("Carnirodentia"), Some(A::Carnivore));
        assert_eq!(anatomy_hint("Mergiserinida"), Some(A::Fish));
        assert_eq!(anatomy_hint("Rodentia"), None);
    }
}
