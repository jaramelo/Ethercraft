//! Exobiology: the 216 phyla of the three compendia (fauna, general exotics,
//! apex), the arthropods of worldgen v13, the life of air, abyss and ice of v14
//! (docs/FILOS_V13.md, FILOS_V14.md) and the rule that decides which of them can live at a place.
//! Lore: engineered by the Chimera Protocol, not aliens (see `anomalies`).
use super::exobio_table::PHYLA;
use crate::core::seed::mix64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LifeScaleTier {
    MicroColony,
    Standard,
    ApexCreature,
    TitanMegastructure,
}

/// Body plan: which voxels the sculptor fills and which limbs move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Plan {
    Walker(u8),
    Serpent,
    Flyer,
    Dragon,
    Jelly,
    Swarm,
    Radial(u8),
    Ball,
    Rings,
    Helix,
    Jaw,
    Vine,
    Pitcher,
    Flower,
    Cactus,
    Monolith,
    Hill,
    Mushroom,
    Shelf,
    Patch,
    Tubes,
    Crystals,
    Fan,
    Veil,
    Blob,
    Motes,
    Ghost,
    Golem,
    Bird,
    Fish,
    Squid,
    Shrimp,
    /// Pteropods: a soft foot and two flapping lobes.
    Slug,
    /// Spiders that ride the wind on silk.
    Weaver,
    Rotifer,
    /// Leaves in a wheel, close to the ground.
    Rosette,
    /// Forked arms from one foot.
    Coral,
    /// Dishes one over the other.
    Plates,
    /// Two valves ajar.
    Clam,
    /// Threads over the ground, with knots.
    Web,
    /// A nest of earth with spires.
    Mound,
    /// Built from real voxels by worldgen v12 (`megaslots`), never a mesh.
    Tree,
}

/// Where a phylum lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Home {
    Any,
    Plain,
    Desert,
    Forest,
    Mountain,
    Volcano,
    Cold,
    Cryo,
    Cave,
    Sea,
    Deep,
    /// Water of a cold place, under the ice or beside it.
    Polar,
    Shore,
    Storm,
    Night,
    Radiation,
    Ruin,
    Sky,
    Bright,
    Salt,
    Metal,
    Anomaly,
}

impl Home {
    /// Where to look for another one.
    pub const fn label(self) -> &'static str {
        match self {
            Home::Any => "qualquer lugar",
            Home::Plain => "campo aberto",
            Home::Desert => "deserto",
            Home::Forest => "mata",
            Home::Mountain => "montanha",
            Home::Volcano => "terra vulcânica",
            Home::Cold => "terra fria",
            Home::Cryo => "gelo profundo",
            Home::Cave => "caverna",
            Home::Sea => "mar",
            Home::Deep => "mar profundo",
            Home::Polar => "água gelada",
            Home::Shore => "praia",
            Home::Storm => "tempestade",
            Home::Night => "noite",
            Home::Radiation => "terra radioativa",
            Home::Ruin => "ruína",
            Home::Sky => "céu",
            Home::Bright => "sol forte",
            Home::Salt => "salina",
            Home::Metal => "terra metálica",
            Home::Anomaly => "anomalia",
        }
    }
}

/// What a phylum does to the world around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    Drift,
    Graze,
    Flee,
    Guard,
    Stalk,
    Ambush,
    Snap,
    Pull,
    Shock,
    Recharge,
    Breath(Element),
    Blink,
    Levitate,
    Stasis,
    Magnet,
    Burst,
    Cushion,
    Slick,
    Water,
    Glow,
    Pulse,
    Corrode,
    RevealRuin,
    RevealOre,
    Mimic,
    Titan,
    Worm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Element {
    Fire,
    Frost,
    Acid,
    Bolt,
    Light,
    Steam,
    Gamma,
}

impl Element {
    /// Suit protection that answers it (index into `equipment::HAZARDS`).
    pub const fn hazard(self) -> usize {
        match self {
            Self::Fire | Self::Light | Self::Steam => crate::equipment::HEAT,
            Self::Frost => crate::equipment::COLD,
            Self::Acid => crate::equipment::TOXIC,
            Self::Bolt | Self::Gamma => crate::equipment::RADIATION,
        }
    }
    pub const fn color(self) -> [f32; 3] {
        match self {
            Self::Fire => [1.0, 0.48, 0.12],
            Self::Frost => [0.62, 0.90, 1.0],
            Self::Acid => [0.66, 0.95, 0.20],
            Self::Bolt => [0.66, 0.62, 1.0],
            Self::Light => [1.0, 0.95, 0.62],
            Self::Steam => [0.88, 0.92, 0.94],
            Self::Gamma => [0.30, 0.95, 0.75],
        }
    }
}

/// What one phylum of the compendia does besides its [`Act`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quirk {
    /// Travels in leaps: take-off speed and how much faster it goes in the air.
    Hop(f64, f64),
    /// Runs through rock.
    Phase,
    /// Jumps this many metres ahead every so many seconds, leaving a trail.
    Dash(f64, f64),
    /// Turns up behind whoever looks away.
    Vanish,
    /// Hangs from the roof until it drops on somebody.
    Hang,
    /// Blind: hunts by the ground's tremor, up to this far.
    Hears(f64),
    /// Hardly ever moves.
    Still,
    /// Strikes only who comes close or hurts it.
    Shy,
    /// Always faces north.
    North,
    /// Heals the beings around it.
    Mend,
    /// Plants saplings.
    Sow,
    /// Breathes oxygen into the suit.
    Air,
    /// Stops radiation and clears the dose.
    Shield,
    /// Keeps the cold away.
    Warm,
    /// Hides everything around it.
    Fog,
    /// Blows on it charge the suit.
    Charged,
    /// Badly hurt, it seals itself in a pupa once and mends inside.
    Pupate,
    /// Armoured in front: strike from behind.
    Plated,
    /// Short bursts of speed between long glides.
    Glides,
    /// Lies still through the night.
    Sleeps,
}

/// Body features the sculptor adds (bits of [`Phylum::look`]).
pub mod look {
    pub const SHELL: u32 = 1;
    pub const HORN: u32 = 2;
    pub const CRYSTAL: u32 = 4;
    pub const GARDEN: u32 = 8;
    pub const FUNGI: u32 = 16;
    pub const TUSK: u32 = 32;
    pub const EARS: u32 = 64;
    pub const SPINE: u32 = 128;
    pub const WING: u32 = 256;
    pub const TAIL: u32 = 512;
    pub const LONG: u32 = 1024;
    pub const GLOW: u32 = 2048;
    pub const ICE: u32 = 4096;
    pub const METAL: u32 = 8192;
    pub const ROCK: u32 = 16384;
    pub const FUR: u32 = 32768;
    pub const ANTENNAE: u32 = 1 << 16;
    /// Mandibles and digging forelegs.
    pub const JAWS: u32 = 1 << 17;
    /// Folded raptorial arms, or pincers from eight legs up.
    pub const CLAWS: u32 = 1 << 18;
    pub const STING: u32 = 1 << 19;
    /// Body in rings: thorax and abdomen, or a long chain.
    pub const RINGS: u32 = 1 << 20;
    pub const PLUMP: u32 = 1 << 21;
    /// Workers and soldiers of one species.
    pub const CASTES: u32 = 1 << 22;
    pub const SWIFT: u32 = 1 << 23;
    /// A light on a rod, held before the mouth.
    pub const LURE: u32 = 1 << 24;
    /// A bladder of light gas on the back.
    pub const SAC: u32 = 1 << 25;
    /// Rows of raised sails.
    pub const SAILS: u32 = 1 << 26;
    /// Long threads trailing behind.
    pub const STREAMERS: u32 = 1 << 27;
    /// A wide open comb of a mouth.
    pub const BALEEN: u32 = 1 << 28;
    /// Of worldgen v14: the features above and the old ones fit any body; on a
    /// serpent WING is a row of paddles and TAIL a fin.
    pub const FITTED: u32 = 1 << 29;
    /// Any of these marks an arthropod: thin legs, spread like a fan.
    pub const JOINTED: u32 = ANTENNAE | JAWS | CLAWS | STING | RINGS | PLUMP | CASTES | SWIFT;
}

#[derive(Clone, Copy, Debug)]
pub struct Phylum {
    pub latin: &'static str,
    pub name: &'static str,
    pub plan: Plan,
    /// Largest dimension of an adult, metres.
    pub size: f32,
    pub look: u32,
    pub rgb: [u8; 3],
    pub home: Home,
    pub act: Act,
    /// Atomic numbers of its yield, richest first.
    pub yields: [u8; 3],
}

/// Books of the catalogue: first phylum and title.
pub const BOOKS: [(Id, &str); 23] = [
    (0, "Fauna"), (72, "Exóticos"), (144, "Ápices e colossos"), (216, "Artrópodes"), (254, "Vida planadora"), (292, "Abismos"), (328, "Criobiosferas"),
    (364, "Copa-mundos"), (408, "Recifes"), (454, "Redes miceliais"), (494, "Mundo subterrâneo"), (534, "Desertos vítreos"), (576, "Salmouras"),
    (602, "Eletrobiomas"), (634, "Noctibiomas"), (672, "Parasitas"), (704, "Holobiontes"), (742, "Superorganismos"), (782, "Metamorfoses"),
    (820, "Mimetismo"), (862, "Migrantes"), (892, "Jardins móveis"), (922, "Legado Quimera"),
];
const APEX: usize = 2;

/// Index into the catalogue. Saves store it: append, never reorder.
pub type Id = u16;
pub const COUNT: usize = 972;
/// Phyla of the three compendia, the only ones before worldgen v13.
pub const COMPENDIA: usize = 216;
/// Phyla known up to worldgen v13.
pub const WITH_ARTHROPODS: usize = 254;

/// How many phyla exist in the universe of `seed`.
pub fn known(seed: u64) -> usize {
    if super::formation::v14(seed) { COUNT } else if super::formation::v13(seed) { WITH_ARTHROPODS } else { COMPENDIA }
}

pub fn get(id: Id) -> &'static Phylum {
    &PHYLA[usize::from(id) % COUNT]
}
pub fn find(latin: &str) -> Id {
    PHYLA.iter().position(|p| p.latin == latin).expect("phylum in the catalogue") as Id
}
/// Index into [`BOOKS`].
pub fn book(id: Id) -> usize {
    BOOKS.partition_point(|b| b.0 <= id) - 1
}
pub fn is_apex(id: Id) -> bool {
    book(id) == APEX
}
/// Number printed in its compendium, 1..=72.
pub const fn number(id: Id) -> u16 {
    id % 72 + 1
}

impl Phylum {
    pub fn tier(&self) -> LifeScaleTier {
        match self.size {
            s if s >= 180.0 => LifeScaleTier::TitanMegastructure,
            s if s >= 15.0 => LifeScaleTier::ApexCreature,
            s if s >= 0.8 => LifeScaleTier::Standard,
            _ => LifeScaleTier::MicroColony,
        }
    }
    pub const fn has(&self, bit: u32) -> bool {
        self.look & bit != 0
    }
    /// Colonies and plants: they never leave their spot.
    pub const fn rooted(&self) -> bool {
        matches!(
            self.plan,
            Plan::Jaw | Plan::Vine | Plan::Pitcher | Plan::Flower | Plan::Cactus | Plan::Mushroom | Plan::Shelf
                | Plan::Patch | Plan::Tubes | Plan::Crystals | Plan::Fan | Plan::Veil | Plan::Tree
                | Plan::Rosette | Plan::Coral | Plan::Plates | Plan::Web | Plan::Mound
        ) || matches!(self.plan, Plan::Clam) && !matches!(self.act, Act::Flee) || matches!(self.act, Act::Snap | Act::Cushion | Act::Slick)
    }
    /// Holds its own depth between the bottom and the surface.
    pub const fn swims(&self) -> bool {
        matches!(self.home, Home::Sea | Home::Deep | Home::Polar)
            && (matches!(self.plan, Plan::Fish | Plan::Squid | Plan::Shrimp | Plan::Rotifer | Plan::Slug) || matches!(self.plan, Plan::Jelly) && self.has(look::FITTED))
    }
    pub const fn flies(&self) -> bool {
        matches!(self.plan, Plan::Flyer | Plan::Dragon | Plan::Swarm | Plan::Motes | Plan::Helix | Plan::Rings | Plan::Bird | Plan::Weaver)
            || matches!((self.plan, self.home), (Plan::Jelly, Home::Sky | Home::Storm | Home::Anomaly) | (Plan::Serpent, Home::Sky))
            || matches!(self.plan, Plan::Slug) && !self.swims()
    }
    /// Thin legs spread like a fan.
    pub const fn jointed(&self) -> bool {
        if self.has(look::FITTED) { self.has(look::RINGS | look::ANTENNAE) || matches!(self.plan, Plan::Walker(8..)) } else { self.has(look::JOINTED) }
    }
    pub fn quirk(&self) -> Option<Quirk> {
        Some(match self.latin {
            "Tripodia" => Quirk::Hop(8.0, 2.5),
            "Spherozoa" => Quirk::Hop(7.0, 2.0),
            "Glaciohopper" => Quirk::Hop(15.0, 6.0),
            "Phase-Stag" | "Plasmorpha" => Quirk::Phase,
            "Portal-Manta" => Quirk::Dash(50.0, 14.0),
            "Tachyon-Moth" => Quirk::Dash(14.0, 2.5),
            "Null-Mimic" => Quirk::Vanish,
            "Stalactozoo" => Quirk::Hang,
            "Tremoridae" => Quirk::Hears(50.0),
            "Peltierbeast" | "Tungstenback" => Quirk::Still,
            "Thermoventricle" | "Voltstrider" | "Crownedusa" => Quirk::Shy,
            "Magnetoradia" => Quirk::North,
            "Cleanermite" => Quirk::Mend,
            "Sporecarrier" => Quirk::Sow,
            "Stromatolita" => Quirk::Air,
            "Melanocrusta" | "Radioshield" => Quirk::Shield,
            "Cushionmoss" => Quirk::Warm,
            "Sporecloud" => Quirk::Fog,
            "Fulminar" => Quirk::Charged,
            l if l.ends_with("diapauseota") => Quirk::Pupate,
            l if l.ends_with("cutiota") => Quirk::Plated,
            l if l.ends_with("intermitota") => Quirk::Glides,
            l if l.ends_with("seasonota") && !self.rooted() => Quirk::Sleeps,
            _ => return None,
        })
    }
    /// Glowing flyers of the dark gather at lamps.
    pub const fn seeks_light(&self) -> bool {
        self.flies() && matches!(self.act, Act::Glow)
    }
    /// Walkers of night and caves keep out of lamplight.
    pub const fn shuns_light(&self) -> bool {
        matches!(self.home, Home::Night | Home::Cave) && !self.rooted() && !matches!(self.act, Act::Glow)
    }
    pub const fn hostile(&self) -> bool {
        matches!(self.act, Act::Stalk | Act::Ambush | Act::Snap | Act::Pull | Act::Shock | Act::Breath(_) | Act::Blink | Act::Worm)
    }
    /// One line for the scanner: what to do with it.
    pub fn advice(&self) -> &'static str {
        match self.quirk() {
            Some(Quirk::Phase) if self.act == Act::Flee => return "Atravessa pedra ao fugir",
            Some(Quirk::Dash(..)) => return "Salta adiante e deixa rastro de luz",
            Some(Quirk::Hang) => return "Cai do teto: olhe para cima",
            Some(Quirk::Hears(_)) => return "Cego: agachado, não ouve você",
            Some(Quirk::Shy) => return "Só reage de perto ou ferido",
            Some(Quirk::North) => return "Aponta sempre para o norte",
            Some(Quirk::Mend) => return "Cura os seres em volta",
            Some(Quirk::Sow) => return "Planta mudas onde passa",
            Some(Quirk::Air) => return "Solta oxigênio: fique perto",
            Some(Quirk::Shield) => return "Barra a radiação: fique perto",
            Some(Quirk::Warm) => return "Abrigo contra o frio",
            Some(Quirk::Fog) => return "Névoa viva: esconde o caminho",
            Some(Quirk::Charged) => return "Golpes nele carregam a bateria",
            Some(Quirk::Pupate) if self.hostile() => return "Caça: ferido, fecha-se em pupa e se cura",
            Some(Quirk::Pupate) => return "Ferido, fecha-se em pupa e se cura",
            Some(Quirk::Plated) if self.hostile() => return "Caça: couraça na frente, acerte por trás",
            Some(Quirk::Plated) => return "Couraça na frente: acerte por trás",
            Some(Quirk::Glides) if !self.hostile() => return "Dispara e plana: espere o planeio para chegar perto",
            Some(Quirk::Sleeps) if !self.hostile() => return "Dorme à noite: é a hora de chegar perto",
            _ => {}
        }
        match self.act {
            Act::Drift => "Observar",
            Act::Graze => "Manada: aproxime devagar",
            Act::Flee => "Arisco: agache para chegar perto",
            Act::Guard => "Só ataca se for ferido",
            Act::Stalk => "Caça: lute ou recue",
            Act::Ambush => "Emboscada: mantenha distância",
            Act::Snap => "Não pise no centro",
            Act::Pull => "Laço: corte ou corra",
            Act::Shock => "Drena bateria",
            Act::Recharge => "Toque: carrega bateria e queima",
            Act::Breath(_) => "Sopro: saia da frente do brilho",
            Act::Blink => "Salta no espaço: siga o som",
            Act::Levitate => "Gravidade fraca: tiro e arremesso vão mais longe",
            Act::Stasis => "Tempo lento: enfraquece tiros",
            Act::Magnet => "Puxa o traje e atrai tiros",
            Act::Burst => "Estoura ao pisar",
            Act::Cushion => "Amortece quedas",
            Act::Slick => "Piso escorregadio",
            Act::Water => "Rende água",
            Act::Glow => "Ilumina o entorno",
            Act::Pulse => "Reage aos passos",
            Act::Corrode => "Corrói: traje selado",
            Act::RevealRuin => "Aponta ruínas próximas",
            Act::RevealOre => "Marca um depósito mineral",
            Act::Mimic => "Só se move sem ser visto",
            Act::Titan => "Pode ser escalado: ande contra ele",
            Act::Worm => "Atraído por corrida e escavação",
        }
    }
    pub const fn risk(&self) -> &'static str {
        match self.act {
            Act::Worm | Act::Breath(_) => "extremo",
            Act::Titan => "alto",
            _ if self.hostile() => "alto",
            Act::Guard | Act::Recharge | Act::Corrode | Act::Burst | Act::Magnet => "médio",
            _ => "baixo",
        }
    }
}

/// Everything the viability filter reads about a place.
#[derive(Clone, Copy, Debug)]
pub struct ExobiologySpawnContext {
    pub gravity_g: f32,
    pub temp_k: f32,
    pub pressure_atm: f32,
    pub radiation_msv_h: f32,
    pub war_ruin_density: f32,
    pub seismic_activity: f32,
    /// The planet has a biosphere: water-and-carbon life can exist.
    pub living: bool,
    /// Phyla of this universe (`known`).
    pub known: usize,
    pub place: Place,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Place {
    pub underground: bool,
    /// Metres of liquid over the ground.
    pub depth: f32,
    /// Metres above the planet's reference radius.
    pub height: f32,
    pub night: bool,
    pub storm: bool,
    pub lush: bool,
    pub shore: bool,
    pub anomaly: bool,
    pub bright_star: bool,
}

pub const DOMAINS: [[&str; 4]; 2] = [
    ["Carbo-Hydra", "Silico-Solvens", "Cryo-Ammonia", "Metallo-Ferrea"],
    ["Hyper-Carbono", "Litho-Tectonica", "Plasma-Magnetica", "Quantum-Metrica"],
];

const fn metal(z: u8) -> bool {
    matches!(z, 22..=30 | 40..=47 | 60 | 74..=83 | 90 | 92)
}

/// Biochemical domain, or `None` when this chemistry cannot hold together at
/// that temperature. Apex phyla get theirs from the superphylum.
pub fn domain(id: Id, ctx: &ExobiologySpawnContext) -> Option<u8> {
    let p = get(id);
    if is_apex(id) {
        return Some(match (number(id) - 1) / 8 {
            0 | 2 | 6 | 7 => 0,
            1 | 3 => 1,
            4 => 2,
            5 => 3,
            _ if matches!(p.latin, "Prism-Angel" | "Fractal-Leviathan" | "Genesis-Chimera") => 3,
            _ => 1,
        })
        .filter(|d| match d {
            // Flesh of carbon burns or freezes solid; rock, plasma and phase do not.
            0 if p.tier() != LifeScaleTier::TitanMegastructure => {
                (90.0..700.0).contains(&ctx.temp_k) && (ctx.living || !p.rooted())
            }
            _ => true,
        });
    }
    if metal(p.yields[0]) {
        return (ctx.temp_k < 1200.0).then_some(3);
    }
    match ctx.temp_k {
        t if t < 235.0 => Some(2),
        t if t < 350.0 => ctx.living.then_some(0),
        t if t < 720.0 => Some(1),
        _ => None,
    }
}

const KINGDOMS: [&str; 8] = [
    "Fitófago", "Predador", "Litófago", "Radiófago", "Termófago", "Eletrófago", "Decompositor", "Simbionte",
];
/// Metabolic kingdom from what it eats and does.
pub fn kingdom(id: Id) -> &'static str {
    let p = get(id);
    KINGDOMS[match (p.home, p.act) {
        (Home::Radiation, _) => 3,
        (Home::Storm, _) | (_, Act::Shock | Act::Recharge) => 5,
        (Home::Volcano, _) => 4,
        _ if p.hostile() => 1,
        (Home::Ruin, _) => 6,
        (Home::Cave | Home::Metal | Home::Salt | Home::Mountain, _) => 2,
        (_, Act::Graze | Act::Flee) => 0,
        _ => 7,
    }]
}

/// How well a phylum's home matches a place: 0 = impossible.
fn fits(home: Home, c: &ExobiologySpawnContext) -> f32 {
    let p = &c.place;
    let wet = p.depth > 1.5;
    if matches!(home, Home::Sea | Home::Deep | Home::Polar) != wet || p.underground != matches!(home, Home::Cave) {
        // Anything mineral or luminous may also be found in a cave.
        let shared = p.underground && !wet && matches!(home, Home::Metal | Home::Anomaly | Home::Radiation | Home::Any);
        if !shared {
            return 0.0;
        }
    }
    let when = |yes: bool, w: f32| if yes { w } else { 0.0 };
    match home {
        Home::Any => 0.5,
        Home::Plain => when(p.height < 220.0, 1.0),
        Home::Desert => when(!p.lush && c.temp_k > 275.0, 1.4),
        Home::Forest => when(p.lush, 1.4),
        Home::Mountain => when(p.height > 90.0 || c.gravity_g > 1.4, 1.6),
        Home::Volcano => when(c.temp_k > 360.0 || c.seismic_activity > 0.6, 2.0),
        Home::Cold => when(c.temp_k < 268.0, 2.0),
        Home::Cryo => when(c.temp_k < 180.0, 2.4),
        Home::Cave | Home::Sea => 1.0,
        Home::Deep => when(p.depth > 25.0, 1.3),
        Home::Polar => when(c.temp_k < 278.0, 2.0),
        Home::Shore => when(p.shore, 2.5),
        Home::Storm => when(p.storm, 4.0),
        Home::Night => when(p.night, 2.0),
        Home::Radiation => when(c.radiation_msv_h > 0.5, 3.0),
        Home::Ruin => when(c.war_ruin_density > 0.0, c.war_ruin_density * 3.0),
        Home::Sky => when(c.pressure_atm > 0.05, 0.8),
        Home::Bright => when(p.bright_star && !p.night, 2.0),
        Home::Salt => when(c.temp_k > 290.0 && !p.lush, 0.8),
        Home::Metal => when(c.seismic_activity > 0.3 || p.underground, 0.7),
        Home::Anomaly => when(p.anomaly, 5.0),
    }
}

/// Spawn weight of a phylum here; 0 = it cannot be born.
pub fn viability(id: Id, c: &ExobiologySpawnContext) -> f32 {
    if usize::from(id) >= c.known {
        return 0.0;
    }
    let p = get(id);
    if p.plan == Plan::Tree || p.tier() == LifeScaleTier::TitanMegastructure || p.act == Act::Worm {
        return 0.0; // owned by `megaslots`
    }
    if domain(id, c).is_none() || p.flies() && c.pressure_atm < 0.05 && !matches!(p.plan, Plan::Rings | Plan::Helix) {
        return 0.0;
    }
    // Rare by nature, as the compendia ask.
    let rare = match p.latin {
        "Chimerazoa" | "Chimeramyca" | "Fractalmite" | "Prism-Angel" => 0.08,
        _ if p.tier() == LifeScaleTier::ApexCreature => 0.45,
        _ => 1.0,
    };
    fits(p.home, c) * rare
}

/// Draws one phylum among those `keep` accepts that can live here.
pub fn draw(hash: u64, c: &ExobiologySpawnContext, keep: impl Fn(&Phylum) -> bool) -> Option<Id> {
    let weights: Vec<(Id, f32)> = (0..COUNT as Id)
        .filter(|id| keep(get(*id)))
        .map(|id| (id, viability(id, c)))
        .filter(|(_, w)| *w > 0.0)
        .collect();
    let total: f32 = weights.iter().map(|(_, w)| w).sum();
    let mut roll = super::v10::unit(hash, 0x4558_4f42) as f32 * total;
    for (id, w) in &weights {
        roll -= w;
        if roll <= 0.0 {
            return Some(*id);
        }
    }
    weights.last().map(|(id, _)| *id)
}

/// The profile of one individual (contract of the Exobiology update).
#[derive(Clone, Copy, Debug)]
pub struct ExobiologyEntityProfile {
    pub scale_tier: LifeScaleTier,
    pub domain_id: u8,
    pub kingdom: &'static str,
    pub phylum_id: Id,
    pub can_phase_teleport: bool,
    pub emits_dynamic_light: bool,
    pub terrain_deformation_radius: f32,
}

pub fn profile(id: Id, domain_id: u8) -> ExobiologyEntityProfile {
    let p = get(id);
    ExobiologyEntityProfile {
        scale_tier: p.tier(),
        domain_id,
        kingdom: kingdom(id),
        phylum_id: id,
        can_phase_teleport: matches!(p.act, Act::Blink | Act::Mimic),
        emits_dynamic_light: p.has(look::GLOW),
        terrain_deformation_radius: match p.act {
            Act::Worm => (p.size * 0.022).clamp(2.0, 5.0),
            Act::Titan => (p.size * 0.008).clamp(1.5, 5.0),
            _ => 0.0,
        },
    }
}

/// Individual size around the adult of its phylum: 70 % to 125 %. Three in
/// four of a caste-forming phylum are workers, half that size.
pub fn grown(id: Id, hash: u64) -> f64 {
    let caste = if get(id).has(look::CASTES) && mix64(hash ^ 0x4341_5354) % 4 != 0 { 0.5 } else { 1.0 };
    caste * f64::from(get(id).size) * (0.70 + super::v10::unit(mix64(hash), 0x5349_5a45) * 0.55)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(temp_k: f32, living: bool) -> ExobiologySpawnContext {
        ExobiologySpawnContext {
            gravity_g: 1.0,
            temp_k,
            pressure_atm: 1.0,
            radiation_msv_h: 0.0,
            war_ruin_density: 0.3,
            seismic_activity: 0.2,
            living,
            known: COUNT,
            place: Place { lush: living, ..Default::default() },
        }
    }

    #[test]
    fn the_catalogue_is_whole_and_unique() {
        assert_eq!(PHYLA.len(), COUNT);
        let mut names = std::collections::HashSet::new();
        for (i, p) in PHYLA.iter().enumerate() {
            assert!(names.insert(p.latin), "{} twice", p.latin);
            assert!(p.size > 0.0 && !p.name.is_empty());
            let pays = p.yields.iter().any(|z| crate::fabrication::element_item(*z).is_some());
            assert!(pays, "{} yields nothing the game knows", p.latin);
            assert!(number(i as Id) <= 72);
        }
        assert_eq!(get(find("Hexapodia")).yields[0], 20);
        assert!(is_apex(find("Genesis-Chimera")) && !is_apex(find("Hexapodia")));
        assert!(BOOKS.windows(2).all(|w| w[0].0 < w[1].0) && usize::from(BOOKS[22].0) < COUNT);
    }

    #[test]
    fn every_quirk_names_a_phylum_that_can_show_it() {
        use Quirk::*;
        let with: Vec<_> = PHYLA[..COMPENDIA].iter().filter_map(|p| p.quirk().map(|q| (p, q))).collect();
        assert_eq!(with.len(), 24, "a name in `quirk` is misspelt");
        for (p, q) in with {
            let walks = matches!(q, Hop(..) | Phase | Dash(..) | Vanish | Hang | Hears(_) | Still | Shy | North | Sow);
            assert!(!walks || !p.rooted(), "{} cannot do that rooted", p.latin);
        }
    }

    #[test]
    fn older_universes_never_meet_the_arthropods() {
        let (new, old) = (at(290.0, true), ExobiologySpawnContext { known: COMPENDIA, ..at(290.0, true) });
        let met = |c: &ExobiologySpawnContext| (0..600u64).filter(|h| usize::from(draw(mix64(*h), c, |_| true).unwrap()) >= COMPENDIA).count();
        assert_eq!(met(&old), 0);
        assert!(met(&new) > 20, "{}", met(&new));
        assert_eq!((known(0xA37C << 48), known(0xA37D << 48), known(0xA37E << 48)), (216, 254, COUNT));
        let v13 = ExobiologySpawnContext { known: WITH_ARTHROPODS, ..at(290.0, true) };
        assert!((0..600u64).all(|h| draw(mix64(h), &v13, |_| true).unwrap() < 254), "v13 keeps its own fauna");
        for p in &PHYLA[COMPENDIA..WITH_ARTHROPODS] {
            assert!(matches!(p.quirk(), Some(Quirk::Pupate | Quirk::Plated)), "{}", p.latin);
        }
    }

    #[test]
    fn chemistry_must_match_the_climate() {
        let (warm, frozen, dead) = (at(290.0, true), at(100.0, false), at(290.0, false));
        let grazer = find("Columnopoda");
        assert_eq!(domain(grazer, &warm), Some(0));
        assert_eq!(domain(grazer, &frozen), Some(2));
        assert_eq!(domain(grazer, &dead), None, "carbon life on a dead world");
        for h in 0..400u64 {
            let id = draw(mix64(h), &frozen, |_| true).unwrap();
            assert!(!matches!(get(id).home, Home::Forest | Home::Sea | Home::Cave | Home::Volcano), "{}", get(id).latin);
        }
    }

    #[test]
    fn every_small_phylum_is_reachable_somewhere() {
        let mut seen = std::collections::HashSet::new();
        for temp in [100.0, 200.0, 290.0, 330.0, 500.0] {
            for bits in 0..1024u32 {
                let on = |b: u32| bits >> b & 1 == 1;
                let c = ExobiologySpawnContext {
                    radiation_msv_h: if on(0) { 2.0 } else { 0.0 },
                    seismic_activity: if on(1) { 0.8 } else { 0.1 },
                    gravity_g: if on(2) { 1.6 } else { 0.6 },
                    place: Place {
                        underground: on(3),
                        depth: if on(4) { 40.0 } else { 0.0 },
                        height: 20.0,
                        night: on(5),
                        storm: on(6),
                        lush: on(7),
                        shore: on(8),
                        anomaly: on(9),
                        bright_star: true,
                    },
                    ..at(temp, true)
                };
                seen.extend((0..COUNT as Id).filter(|id| viability(*id, &c) > 0.0));
            }
        }
        for id in 0..COUNT as Id {
            let p = get(id);
            let slot = p.plan == Plan::Tree || p.tier() == LifeScaleTier::TitanMegastructure || p.act == Act::Worm;
            assert_eq!(seen.contains(&id), !slot, "{}", p.latin);
        }
    }
}
