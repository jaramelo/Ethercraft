//! Classificação de filo a gênero usada pela fauna e pela flora.
//!
//! Regra da história do jogo: não existem alienígenas. Toda linhagem descende
//! de organismos da Terra levados na colonização, e as formas "anômalas" são
//! adaptações extremas dessas linhagens a estrelas e planetas diferentes.
use super::species::{BodyPlan, FloraForm};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taxon {
    pub phylum: &'static str,
    pub class: &'static str,
    pub order: &'static str,
    pub family: &'static str,
    pub genus: &'static str,
    /// Linhagem terrestre de origem.
    pub ancestor: &'static str,
    /// Vazio nas linhagens próximas às terrestres.
    pub adaptation: &'static str,
}

const fn t(
    phylum: &'static str,
    class: &'static str,
    order: &'static str,
    family: &'static str,
    genus: &'static str,
    ancestor: &'static str,
) -> Taxon {
    Taxon {
        phylum,
        class,
        order,
        family,
        genus,
        ancestor,
        adaptation: "",
    }
}

const fn x(
    phylum: &'static str,
    class: &'static str,
    order: &'static str,
    family: &'static str,
    genus: &'static str,
    ancestor: &'static str,
    adaptation: &'static str,
) -> Taxon {
    Taxon {
        phylum,
        class,
        order,
        family,
        genus,
        ancestor,
        adaptation,
    }
}

const CH: &str = "Chordata";
const AR: &str = "Arthropoda";
const TR: &str = "Tracheophyta";

const GRAZERS: &[Taxon] = &[
    t(CH, "Mammalia", "Artiodactyla", "Bovidae", "Bos", "bovinos"),
    t(CH, "Mammalia", "Artiodactyla", "Bovidae", "Capra", "cabras"),
    t(
        CH,
        "Mammalia",
        "Artiodactyla",
        "Cervidae",
        "Cervus",
        "cervos",
    ),
    t(
        CH,
        "Mammalia",
        "Perissodactyla",
        "Equidae",
        "Equus",
        "equinos",
    ),
    t(
        CH,
        "Mammalia",
        "Artiodactyla",
        "Camelidae",
        "Lama",
        "lhamas",
    ),
    t(CH, "Mammalia", "Artiodactyla", "Bovidae", "Ovis", "ovinos"),
    t(CH, "Mammalia", "Artiodactyla", "Suidae", "Sus", "javalis"),
];
const CRAWLERS: &[Taxon] = &[
    t(
        AR,
        "Arachnida",
        "Araneae",
        "Theraphosidae",
        "Grammostola",
        "caranguejeiras",
    ),
    t(
        "Mollusca",
        "Gastropoda",
        "Stylommatophora",
        "Helicidae",
        "Helix",
        "caracóis",
    ),
    t(
        "Annelida",
        "Clitellata",
        "Crassiclitellata",
        "Lumbricidae",
        "Lumbricus",
        "minhocas",
    ),
    t(
        AR,
        "Insecta",
        "Coleoptera",
        "Carabidae",
        "Carabus",
        "besouros",
    ),
    t(
        AR,
        "Malacostraca",
        "Isopoda",
        "Armadillidiidae",
        "Armadillidium",
        "tatuzinhos",
    ),
];
const GLIDERS: &[Taxon] = &[
    t(CH, "Aves", "Passeriformes", "Corvidae", "Corvus", "corvos"),
    t(
        CH,
        "Aves",
        "Accipitriformes",
        "Accipitridae",
        "Buteo",
        "gaviões",
    ),
    t(
        CH,
        "Mammalia",
        "Chiroptera",
        "Vespertilionidae",
        "Myotis",
        "morcegos",
    ),
    t(
        AR,
        "Insecta",
        "Odonata",
        "Libellulidae",
        "Libellula",
        "libélulas",
    ),
    t(CH, "Aves", "Strigiformes", "Strigidae", "Strix", "corujas"),
    t(CH, "Aves", "Anseriformes", "Anatidae", "Anas", "marrecos"),
    t(CH, "Aves", "Gruiformes", "Gruidae", "Grus", "grous"),
];
const HOPPERS: &[Taxon] = &[
    t(CH, "Mammalia", "Rodentia", "Muridae", "Mus", "camundongos"),
    t(
        CH,
        "Mammalia",
        "Lagomorpha",
        "Leporidae",
        "Oryctolagus",
        "coelhos",
    ),
    t(CH, "Amphibia", "Anura", "Ranidae", "Rana", "rãs"),
    t(
        CH,
        "Mammalia",
        "Rodentia",
        "Sciuridae",
        "Sciurus",
        "esquilos",
    ),
];
const NEO_GRAZERS: &[Taxon] = &[x(
    CH,
    "Tripoda",
    "Cursoria",
    "Titanopodidae",
    "Megacruralis",
    "bovinos",
    "membros hidráulicos para gravidade alta",
)];
const NEO_CRAWLERS: &[Taxon] = &[
    x(
        AR,
        "Hexapodida",
        "Fossoria",
        "Scutocarinidae",
        "Loricatus",
        "besouros",
        "carapaça escavadora mineralizada",
    ),
    x(
        "Annelida",
        "Pyrostrombinae",
        "Sulfobacteriales",
        "Ventosolenidae",
        "Pyrosolen",
        "poliquetas de fontes hidrotermais",
        "tubo vítreo com bactérias de enxofre",
    ),
];
const NEO_GLIDERS: &[Taxon] = &[
    x(
        CH,
        "Aerostridia",
        "Saccolaryngida",
        "Pneumatoplanidae",
        "Aerovesica",
        "gansos",
        "sacos aéreos flutuantes em ar denso",
    ),
    x(
        CH,
        "Batrachoptera",
        "Dipteroidiformes",
        "Pterosirenidae",
        "Pterosirena",
        "morcegos",
        "membrana dupla de voo ativo",
    ),
];
const NEO_HOPPERS: &[Taxon] = &[x(
    CH,
    "Tripoda",
    "Cursoria",
    "Velocipodidae",
    "Tribrachis",
    "lebres",
    "corrida tripodal com cauda de apoio",
)];

/// Marine lineages carried in the colony ships' sea-farm and reef seed banks.
const SWIMMERS: &[Taxon] = &[
    t(
        CH,
        "Actinopterygii",
        "Perciformes",
        "Pomacentridae",
        "Amphiprion",
        "peixes-palhaço",
    ),
    t(
        CH,
        "Actinopterygii",
        "Gadiformes",
        "Gadidae",
        "Gadus",
        "bacalhaus",
    ),
    t(
        CH,
        "Actinopterygii",
        "Tetraodontiformes",
        "Tetraodontidae",
        "Takifugu",
        "baiacus",
    ),
    t(
        "Mollusca",
        "Cephalopoda",
        "Octopoda",
        "Octopodidae",
        "Octopus",
        "polvos",
    ),
    t(
        "Mollusca",
        "Cephalopoda",
        "Sepiida",
        "Sepiidae",
        "Sepia",
        "chocos",
    ),
    t(
        AR,
        "Malacostraca",
        "Decapoda",
        "Portunidae",
        "Callinectes",
        "siris",
    ),
    t(
        "Cnidaria",
        "Scyphozoa",
        "Semaeostomeae",
        "Ulmaridae",
        "Aurelia",
        "águas-vivas",
    ),
    t(
        CH,
        "Chondrichthyes",
        "Myliobatiformes",
        "Dasyatidae",
        "Dasyatis",
        "raias",
    ),
    t(
        CH,
        "Reptilia",
        "Testudines",
        "Cheloniidae",
        "Chelonia",
        "tartarugas-marinhas",
    ),
    t(
        CH,
        "Chondrichthyes",
        "Carcharhiniformes",
        "Carcharhinidae",
        "Carcharhinus",
        "tubarões-de-recife",
    ),
];
/// Cold, dark deep-water derivatives of the same seed lineages.
const NEO_SWIMMERS: &[Taxon] = &[x(
    CH,
    "Actinopterygii",
    "Lophiiformes",
    "Abyssolophidae",
    "Abyssolophus",
    "tamboris",
    "isca bioluminescente para a escuridão dos fossos",
)];

/// Pelagic and abyssal megafauna ("Leviatãs Marinhos") seeded from Earth's
/// cetacean, elasmobranch and giant-cephalopod cryo-banks.
const LEVIATHANS: &[Taxon] = &[
    t(
        CH,
        "Mammalia",
        "Cetacea",
        "Balaenopteridae",
        "Balaenoptera",
        "baleias-rorquais",
    ),
    t(
        CH,
        "Mammalia",
        "Cetacea",
        "Physeteridae",
        "Physeter",
        "cachalotes-abissais",
    ),
    t(
        "Mollusca",
        "Cephalopoda",
        "Oegopsida",
        "Architeuthidae",
        "Architeuthis",
        "lulas-colossais",
    ),
    t(
        CH,
        "Chondrichthyes",
        "Orectolobiformes",
        "Rhincodontidae",
        "Rhincodon",
        "tubarões-baleia",
    ),
];
const NEO_LEVIATHANS: &[Taxon] = &[
    x(
        CH,
        "Mammalia",
        "Cetacea",
        "Livyatanidae",
        "Livyatan",
        "cachalotes",
        "osteodermas cranianos e ecolocalização de longo alcance",
    ),
    x(
        CH,
        "Mammalia",
        "Cetacea",
        "Biolumicetidae",
        "Abyssocetus",
        "rorquais",
        "fotóforos ventrais para fossas oceânicas sem luz solar",
    ),
];

const PREDATORS: &[Taxon] = &[
    t(CH, "Mammalia", "Carnivora", "Canidae", "Vulpes", "raposas"),
    t(CH, "Mammalia", "Carnivora", "Felidae", "Lynx", "linces"),
    t(
        CH,
        "Mammalia",
        "Carnivora",
        "Mustelidae",
        "Meles",
        "texugos",
    ),
    t(
        CH,
        "Reptilia",
        "Squamata",
        "Varanidae",
        "Varanus",
        "lagartos-monitores",
    ),
];
const NEO_PREDATORS: &[Taxon] = &[
    x(
        CH,
        "Mammalia",
        "Nyctocarnivora",
        "Echocynidae",
        "Nyctovulpes",
        "raposas",
        "pavilhão auditivo amplificado para caça crepuscular",
    ),
    x(
        CH,
        "Reptilia",
        "Squamata",
        "Cursoresauridae",
        "Velocivaranus",
        "lagartos-monitores",
        "postura semi-ereta endotérmica de campina",
    ),
];

const HERPTILES: &[Taxon] = &[
    t(
        CH,
        "Reptilia",
        "Testudines",
        "Testudinidae",
        "Testudo",
        "jabutis",
    ),
    t(
        CH,
        "Reptilia",
        "Testudines",
        "Testudinidae",
        "Chelonoidis",
        "tartarugas-terrestres",
    ),
    t(CH, "Reptilia", "Squamata", "Iguanidae", "Iguana", "iguanas"),
    t(
        CH,
        "Amphibia",
        "Urodela",
        "Salamandridae",
        "Salamandra",
        "salamandras",
    ),
];
const NEO_HERPTILES: &[Taxon] = &[
    x(
        CH,
        "Reptilia",
        "Lithotestudines",
        "Basaltochelyidae",
        "Lithotestudo",
        "jabutis",
        "placas dérmicas calcificadas ricas em silicatos",
    ),
    x(
        CH,
        "Amphibia",
        "Luminourodela",
        "Phototritonidae",
        "Luminosalamandra",
        "salamandras",
        "glândulas dorsais fotóforas simbióticas",
    ),
];

const CANOPY: &[Taxon] = &[
    t(
        TR,
        "Magnoliopsida",
        "Fagales",
        "Fagaceae",
        "Quercus",
        "carvalhos",
    ),
    t(
        TR,
        "Magnoliopsida",
        "Magnoliales",
        "Magnoliaceae",
        "Magnolia",
        "magnólias",
    ),
    t(
        TR,
        "Magnoliopsida",
        "Rosales",
        "Moraceae",
        "Ficus",
        "figueiras",
    ),
    t(
        TR,
        "Ginkgoopsida",
        "Ginkgoales",
        "Ginkgoaceae",
        "Ginkgo",
        "ginkgos",
    ),
];
const SPIRE: &[Taxon] = &[
    t(TR, "Pinopsida", "Pinales", "Pinaceae", "Pinus", "pinheiros"),
    t(TR, "Pinopsida", "Pinales", "Pinaceae", "Picea", "abetos"),
    t(
        TR,
        "Pinopsida",
        "Pinales",
        "Araucariaceae",
        "Araucaria",
        "araucárias",
    ),
];
const UMBRELLA: &[Taxon] = &[
    t(
        TR,
        "Magnoliopsida",
        "Fabales",
        "Fabaceae",
        "Acacia",
        "acácias",
    ),
    t(
        TR,
        "Polypodiopsida",
        "Cyatheales",
        "Cyatheaceae",
        "Cyathea",
        "samambaias arbóreas",
    ),
    t(
        TR,
        "Cycadopsida",
        "Cycadales",
        "Cycadaceae",
        "Cycas",
        "cicas",
    ),
];
const ROSETTE: &[Taxon] = &[
    t(
        TR,
        "Liliopsida",
        "Arecales",
        "Arecaceae",
        "Cocos",
        "palmeiras",
    ),
    t(
        TR,
        "Welwitschiopsida",
        "Welwitschiales",
        "Welwitschiaceae",
        "Welwitschia",
        "welwítschias",
    ),
    t(
        TR,
        "Liliopsida",
        "Asparagales",
        "Asparagaceae",
        "Yucca",
        "iúcas",
    ),
];
const NEO_CANOPY: &[Taxon] = &[x(
    TR,
    "Dendroplacoideae",
    "Heliometrales",
    "Umbraculataceae",
    "Umbracula",
    "magnólias",
    "folhas escuras que absorvem infravermelho de estrelas frias",
)];
const NEO_SPIRE: &[Taxon] = &[x(
    TR,
    "Dendroplacoideae",
    "Lithophyllales",
    "Saxiarboraceae",
    "Petradendron",
    "pinheiros",
    "tecido mineralizado contra radiação",
)];
const NEO_ROSETTE: &[Taxon] = &[x(
    TR,
    "Strombophyceae",
    "Turbinopsida",
    "Conothallaceae",
    "Stromboplax",
    "iúcas",
    "placas quitinosas em espiral contra vento",
)];

/// v10 fungal lineages: cap-and-stalk, bracket, morel, lattice and lichen.
const FUNGI: &[Taxon] = &[
    t("Basidiomycota", "Agaricomycetes", "Agaricales", "Amanitaceae", "Amanita", "basidiomicetes"),
    t("Basidiomycota", "Agaricomycetes", "Boletales", "Boletaceae", "Boletus", "basidiomicetes"),
    t("Basidiomycota", "Agaricomycetes", "Polyporales", "Polyporaceae", "Trametes", "políporos"),
    t("Ascomycota", "Pezizomycetes", "Pezizales", "Morchellaceae", "Morchella", "ascomicetes"),
    t("Basidiomycota", "Agaricomycetes", "Phallales", "Phallaceae", "Clathrus", "basidiomicetes"),
    t("Ascomycota", "Lecanoromycetes", "Lecanorales", "Cladoniaceae", "Cladonia", "liquens"),
];
const NEO_FUNGI: &[Taxon] = &[
    x("Basidiomycota", "Agaricomycetes", "Agaricales", "Mycenaceae", "Mycena", "basidiomicetes", "esporos luminescentes que atraem a fauna da diáspora"),
    x("Basidiomycota", "Agaricomycetes", "Russulales", "Hericiaceae", "Hericium", "políporos", "hifas pétreas que crescem em calcário"),
];
/// v10 floral lineages: roses, orchids, sunflowers, water lilies, proteas.
const BLOOMS: &[Taxon] = &[
    t(TR, "Magnoliopsida", "Rosales", "Rosaceae", "Rosa", "roseiras"),
    t(TR, "Magnoliopsida", "Asparagales", "Orchidaceae", "Orchis", "orquídeas"),
    t(TR, "Magnoliopsida", "Asterales", "Asteraceae", "Helianthus", "girassóis"),
    t(TR, "Magnoliopsida", "Nymphaeales", "Nymphaeaceae", "Nymphaea", "nenúfares"),
    t(TR, "Magnoliopsida", "Proteales", "Proteaceae", "Protea", "proteas"),
    t(TR, "Magnoliopsida", "Fabales", "Fabaceae", "Lupinus", "tremoceiros"),
];
const NEO_BLOOMS: &[Taxon] = &[
    x(TR, "Anthophyceae", "Petalares", "Coronanthaceae", "Coronaflora", "magnólias", "pétalas fotorrefletoras sob estrelas frias"),
    x(TR, "Anthophyceae", "Nectariales", "Mellithallaceae", "Mellithallus", "orquídeas", "néctar isotópico que acumula metais"),
];

const GRASSES: &[Taxon] = &[
    t(TR, "Liliopsida", "Poales", "Poaceae", "Poa", "capim-do-campo"),
    t(TR, "Liliopsida", "Poales", "Poaceae", "Festuca", "festuca"),
    t(TR, "Liliopsida", "Poales", "Poaceae", "Stipa", "capim-pluma"),
    t(TR, "Liliopsida", "Poales", "Poaceae", "Andropogon", "capim-andropogon"),
    t(TR, "Liliopsida", "Poales", "Poaceae", "Paspalum", "grama-batatais"),
    t(TR, "Liliopsida", "Poales", "Poaceae", "Cynodon", "grama-seda"),
    t(TR, "Liliopsida", "Poales", "Poaceae", "Phragmites", "caniço"),
    t(TR, "Liliopsida", "Poales", "Cyperaceae", "Carex", "carriço"),
    t(TR, "Liliopsida", "Poales", "Cyperaceae", "Cyperus", "tiririca"),
    t(TR, "Liliopsida", "Poales", "Juncaceae", "Juncus", "junco"),
    t(TR, "Liliopsida", "Poales", "Typhaceae", "Typha", "taboa"),
];
const NEO_GRASSES: &[Taxon] = &[
    x(TR, "Liliopsida", "Poales", "Poaceae", "Neostipa", "capim-pluma", "lâminas que armazenam luz da estrela"),
    x(TR, "Liliopsida", "Poales", "Cyperaceae", "Exocarex", "carriço", "raízes que extraem água do ar"),
];

const EPITHETS: [&str; 12] = [
    "aurea",
    "borealis",
    "colonialis",
    "exsul",
    "minor",
    "neoterra",
    "obscura",
    "persistens",
    "robusta",
    "sideralis",
    "umbrosa",
    "viridis",
];

/// Uma em cada seis linhagens divergiu a ponto de virar forma anômala.
const fn anomalous(id: u64) -> bool {
    (id >> 20) % 6 == 0
}

fn pick(pool: &'static [Taxon], id: u64) -> Taxon {
    pool[((id >> 40) % pool.len() as u64) as usize]
}

pub fn fauna(body: BodyPlan, id: u64) -> Taxon {
    let (near, neo) = match body {
        BodyPlan::Grazer => (GRAZERS, NEO_GRAZERS),
        BodyPlan::Crawler => (CRAWLERS, NEO_CRAWLERS),
        BodyPlan::Glider => (GLIDERS, NEO_GLIDERS),
        BodyPlan::Hopper => (HOPPERS, NEO_HOPPERS),
        BodyPlan::Predator => (PREDATORS, NEO_PREDATORS),
        BodyPlan::Herptile => (HERPTILES, NEO_HERPTILES),
        BodyPlan::Swimmer => (SWIMMERS, NEO_SWIMMERS),
    };
    pick(if anomalous(id) { neo } else { near }, id)
}

pub fn leviathan(id: u64) -> Taxon {
    pick(
        if anomalous(id) {
            NEO_LEVIATHANS
        } else {
            LEVIATHANS
        },
        id,
    )
}

pub fn flora(form: FloraForm, id: u64) -> Taxon {
    let (near, neo) = match form {
        FloraForm::Canopy => (CANOPY, NEO_CANOPY),
        FloraForm::Spire => (SPIRE, NEO_SPIRE),
        FloraForm::Umbrella => (UMBRELLA, UMBRELLA),
        FloraForm::Rosette => (ROSETTE, NEO_ROSETTE),
        FloraForm::Fungus => (FUNGI, NEO_FUNGI),
        FloraForm::Flower => (BLOOMS, NEO_BLOOMS),
    };
    pick(if anomalous(id) { neo } else { near }, id)
}

/// Grasses, sedges and rushes.
pub fn turf(id: u64) -> Taxon {
    pick(if anomalous(id) { NEO_GRASSES } else { GRASSES }, id)
}

/// Pronounceable name drawn from an id: about 290 thousand of them.
pub fn proper_name(id: u64) -> String {
    const START: [&str; 24] = [
        "Al", "Bra", "Cae", "Dor", "Ere", "Fal", "Gua", "Hel", "Iva", "Jur", "Lu", "Mar", "Nor", "Ori", "Pa", "Quel", "Ri", "Sal",
        "Ta", "Uru", "Ver", "Xa", "Yba", "Zan",
    ];
    const MIDDLE: [&str; 24] = [
        "ba", "ce", "di", "fo", "gu", "la", "le", "li", "ma", "me", "mi", "na", "ne", "no", "pe", "ra", "re", "ri", "ro", "sa", "ta", "ti",
        "va", "ze",
    ];
    const END: [&str; 20] = [
        "bis", "ca", "dor", "ga", "lis", "mar", "na", "nea", "nis", "ra", "ria", "ris", "ro", "sa", "sis", "tara", "tis", "tum", "va", "vera",
    ];
    let h = crate::core::seed::mix64(id ^ 0x4e4f_4d45);
    let part = |pool: &[&'static str], shift: u32| pool[((h >> shift) & 0xffff) as usize % pool.len()];
    format!("{}{}{}{}", part(&START, 0), part(&MIDDLE, 16), if h >> 63 == 0 { part(&MIDDLE, 32) } else { "" }, part(&END, 40))
}

pub fn binomial(taxon: &Taxon, id: u64) -> String {
    format!(
        "{} {}",
        taxon.genus,
        EPITHETS[((id >> 8) % EPITHETS.len() as u64) as usize]
    )
}

impl Taxon {
    /// Linha de ficha para o HUD.
    pub fn summary(&self) -> String {
        let base = format!(
            "{} > {} > {} > {} · descende de {}",
            self.phylum, self.class, self.order, self.family, self.ancestor
        );
        if self.adaptation.is_empty() {
            base
        } else {
            format!("{base} · {}", self.adaptation)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lineage_descends_from_earth_and_anomalies_exist() {
        let bodies = [
            BodyPlan::Grazer,
            BodyPlan::Crawler,
            BodyPlan::Glider,
            BodyPlan::Hopper,
            BodyPlan::Predator,
            BodyPlan::Herptile,
            BodyPlan::Swimmer,
        ];
        let mut anomalies = 0;
        for id in 0..2000_u64 {
            let id = id.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            for body in bodies {
                let taxon = fauna(body, id);
                assert!(!taxon.ancestor.is_empty());
                assert!(!binomial(&taxon, id).is_empty());
                anomalies += usize::from(!taxon.adaptation.is_empty());
            }
        }
        assert!(anomalies > 0 && anomalies < 14000 / 2);
    }
}
