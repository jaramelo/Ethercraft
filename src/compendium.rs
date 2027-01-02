//! The thousand items of the Compendium: where each comes from, what it costs
//! and what it does. Data only, compiled by `tools/compendium.py` from
//! `docs/compendio`; the effects run in `game::gear` and `game::base`.
use crate::{
    crafting::{exact, Recipe},
    tools::{Tool, ToolKind},
};
use std::sync::OnceLock;

/// Ids are saved: item N of the document is always `FIRST + N - 1`.
pub const FIRST: u16 = 2000;
pub const COUNT: u16 = 1000;
const TABLE: &str = include_str!("../assets/compendium.tsv");

pub const fn in_range(id: u16) -> bool {
    id >= FIRST && id < FIRST + COUNT
}

macro_rules! keys {
    ($($name:ident $key:literal $text:literal $scale:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum K { $($name),* }
        /// (name in the table, text with the value in place of `#`, scale).
        const KEYS: &[(&str, &str, f64)] = &[$(($key, $text, $scale)),*];
        pub const KEY_COUNT: usize = [$($key),*].len();
    };
}

// Scale 100 prints a share as a percentage; 60 prints a rate per minute.
keys! {
    Heat "heat" "# de proteção contra calor" 1.0;
    Cold "cold" "# de proteção contra frio" 1.0;
    Pressure "prs" "# de proteção contra pressão" 1.0;
    Radiation "rad" "# de proteção contra radiação" 1.0;
    Toxic "tox" "# de proteção contra corrosão" 1.0;
    Oxygen "o2" "consumo de O₂ -#%" 100.0;
    Dose "dose" "dose de radiação -#%" 100.0;
    Battery "bat" "bateria # por minuto" 60.0;
    Hunger "hun" "fome -#%" 100.0;
    Stamina "sta" "gasto de fôlego -#%" 100.0;
    Health "hp" "vida # por minuto" 60.0;
    Speed "spd" "velocidade #%" 100.0;
    Jump "jmp" "altura do pulo #%" 100.0;
    Fall "fall" "queda segura # m/s" 1.0;
    Cargo "car" "carga # kg" 1.0;
    Armor "arm" "dano recebido -#%" 100.0;
    Mining "mine" "mineração #%" 100.0;
    Damage "dmg" "dano causado #%" 100.0;
    Upkeep "wear" "desgaste das ferramentas -#%" 100.0;
    Swim "swim" "nado #%" 100.0;
    Climb "clb" "escala paredes" 0.0;
    Magnet "mag" "puxa itens do chão a # m" 1.0;
    Hush "hush" "ruído -#%" 100.0;
    Glide "glide" "plana (segure pular na queda)" 0.0;
    Sense "sense" "percebe movimento a mais # m" 1.0;
    Xp "xp" "experiência #%" 100.0;
    Loot "loot" "saque de inimigos #%" 100.0;
    YieldBio "yb" "material biológico #%" 100.0;
    YieldCrystal "yc" "cristais #%" 100.0;
    YieldWater "yh" "material aquático #%" 100.0;
    YieldIce "yi" "gelos #%" 100.0;
    YieldScrap "ym" "peças de sucata #%" 100.0;
    YieldPlant "yp" "colheita #%" 100.0;
    YieldOre "yo" "minérios #%" 100.0;
    YieldSample "ys" "sementes e amostras #%" 100.0;
    Bots "bots" "tempo de drones #%" 100.0;
    Trailer "rcar" "carga do veículo # kg" 1.0;
    Clean "clean" "remove contaminação" 0.0;
    // What a weapon does besides damage.
    Push "push" "empurra #" 1.0;
    Stun "stun" "atordoa # s" 1.0;
    Hold "hold" "prende # s" 1.0;
    Sleep "sleep" "adormece # s" 1.0;
    Blind "blind" "cega # s" 1.0;
    Lure "lure" "atrai # s" 1.0;
    Flee "flee" "afugenta # s" 1.0;
    Freeze "freeze" "congela" 0.0;
    Burn "burn" "queima" 0.0;
    Machine "mach" "efeito # em máquinas" 1.0;
    Area "area" "raio de # m" 1.0;
    Mark "mark" "marca o lugar na bússola" 0.0;
    Guard "guard" "serve de escudo" 0.0;
    Sea "sea" "funciona só dentro d'água" 0.0;
    // Ship parts.
    Thrust "thr" "empuxo da SSTO #%" 100.0;
    Call "call" "a SSTO chega #% mais rápido" 100.0;
    Landing "land" "freio automático perto do chão" 0.0;
    Jump2 "jump" "energia de cruzeiro -#%" 100.0;
    ShipEnergy "een" "energia da nave # por segundo" 1.0;
    Beam "beam" "bateria para enviar carga -#%" 100.0;
    ShipOxygen "so2" "perto da SSTO, O₂ # por segundo" 1.0;
    ShipBattery "sbat" "perto da SSTO, bateria # por segundo" 1.0;
    ShipShield "sarm" "perto da SSTO, # contra calor e frio" 1.0;
    ShipRadiation "srad" "perto da SSTO, # contra radiação" 1.0;
    Scan "scn" "alcance das leituras #×25%" 1.0;
    Signal "sig" "sinais marcados ao pousar: #" 1.0;
    Capacity "cap" "depósito # unidades" 1.0;
    ShipWater "wat" "água da nave # por segundo" 1.0;
    Infirmary "hpa" "a bordo, vida # por segundo" 1.0;
    Arms "arms" "# pedido ao mesmo tempo na linha" 1.0;
    Line "fast" "linha de produção #%" 100.0;
    Drift "ore" "# minério por minuto no depósito" 1.0;
    Galley "food" "# refeição por minuto no depósito" 1.0;
    Gun "sgun" "perto da SSTO, um canhão atira nos inimigos" 0.0;
    Save "save" "resgatado, você guarda a mochila inteira" 0.0;
    Align "algn" "o núcleo se realinha sozinho" 0.0;
    Rides "rides" "veículos gastam metade da bateria" 0.0;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats([f64; KEY_COUNT]);

impl Default for Stats {
    fn default() -> Self {
        Self([0.0; KEY_COUNT])
    }
}

impl Stats {
    pub fn get(&self, key: K) -> f64 {
        self.0[key as usize]
    }

    pub fn add(&mut self, other: &Self, times: f64) {
        self.0.iter_mut().zip(other.0).for_each(|(a, b)| *a += b * times);
    }

    fn parse(text: &str) -> Self {
        let mut stats = Self::default();
        for pair in text.split(',').filter(|p| !p.is_empty()) {
            let (name, value) = pair.split_once('=').unwrap_or_else(|| panic!("{pair}"));
            let i = KEYS.iter().position(|k| k.0 == name).unwrap_or_else(|| panic!("stat {name}"));
            stats.0[i] = num(value);
        }
        stats
    }

    pub fn text(&self) -> String {
        let said = KEYS.iter().zip(self.0).filter(|(_, v)| *v != 0.0).map(|((_, text, scale), v)| {
            let n = v * scale;
            let sign = if n > 0.0 && !text.contains("-#") && !text.contains(" a # ") && !text.contains("# s") && !text.contains("de # ") { "+" } else { "" };
            text.replace('#', &format!("{sign}{}", neat(n))).replace("--", "+")
        });
        said.collect::<Vec<_>>().join(", ")
    }
}

/// 2 → "2", 0.35 → "0,35".
fn neat(n: f64) -> String {
    let n = (n * 100.0).round() / 100.0;
    format!("{n}").replace('.', ",")
}

fn num(text: &str) -> f64 {
    text.parse().unwrap_or_else(|_| panic!("number {text}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Suit,
    Head,
    Layer,
    Hands,
    Feet,
    Back,
    Module,
}

pub const SLOTS: [(&str, &str, usize); 7] = [
    ("suit", "Traje", 1),
    ("head", "Cabeça", 1),
    ("layer", "Camada de roupa", 1),
    ("hands", "Mãos", 1),
    ("feet", "Pés", 1),
    ("back", "Costas", 1),
    ("mod", "Módulos", 4),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain {
    Land,
    Air,
    Sea,
    Deep,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sun {
    Sun,
    Wind,
    Sea,
    River,
    Hot,
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shot {
    Kill,
    Sleep,
    Stun,
    Push,
}

/// `(item, count)` pairs.
pub type Pack = Vec<(u16, u32)>;

/// What a used item does, once.
#[derive(Clone, Debug, PartialEq)]
pub enum Dose {
    Food(f64),
    Stamina(f64),
    Health(f64),
    Oxygen(f64),
    Battery(f64),
    Radiation(f64),
    Clean,
    Buff(Stats, f64),
    Guard(usize, u8, f64),
    Rush(f64, f64),
    Mend(f64),
    Give(Pack),
    Feed,
    Fertilize(f64),
    Home,
    ShipFix,
    Resupply,
}

/// What a placed device does for its base.
#[derive(Clone, Debug, PartialEq)]
pub enum Work {
    Load(f64),
    Power(f64, Sun),
    /// kW while burning, the fuel, and how long one unit lasts.
    Fuel(f64, u16, f64),
    Bank(f64),
    Boost(f64),
    Aura(f64, Stats),
    Turret { damage: f64, range: f64, every: f64, shot: Shot, ammo: Option<u16> },
    Trap { damage: f64, radius: f64, hold: f64, rearm: f64, machines: bool },
    Repel(f64),
    Alarm(f64),
    Lure(f64),
    Catch(f64),
    Farm(f64, f64),
    Pick(f64),
    Make(Pack, Pack, f64),
    /// Sea water in, this out.
    Sea(Pack, f64),
    Drill(u32, f64),
    Wall(f64),
    Light,
    Beacon,
    Anchor(f64),
    Store,
    Haul(f64),
    Collect(f64),
    Depot(f64),
    Lift(f64),
    Terminal(&'static str),
    Bench(u8),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Tool(Tool, Stats),
    Melee { damage: f64, reach: f64, delay: f64, hit: Stats },
    Gun { damage: f64, range: f64, delay: f64, cells: u16, ammo: Option<(u16, u32)>, quiet: bool, hit: Stats },
    Throw { damage: f64, range: f64, hit: Stats },
    Use(Dose),
    Carry(Stats),
    Wear(Slot, Stats),
    Scan { what: &'static str, range: f64, cost: f64 },
    Bot { task: &'static str, seconds: f64, cost: f64 },
    Ride { on: Terrain, pace: f64, drain: f64, stats: Stats },
    /// Aboard the SSTO or the Lázaro-09: mass, place and effect.
    Ship { ssto: bool, mass: f64, place: &'static str, stats: Stats },
    Device(Work),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// One in `odds` from this kind of ground or life.
    Nature(&'static str, u32),
    Craft,
    /// The game already had it, under this id.
    Existing(u16),
}

pub struct Item {
    pub code: &'static str,
    pub name: &'static str,
    pub origin: &'static str,
    pub purpose: &'static str,
    pub source: Source,
    pub effects: Vec<Effect>,
}

const CATEGORIES: [(&str, &str); 20] = [
    ("MIN", "Minerais"), ("LIG", "Ligas e materiais"), ("MEC", "Peças mecânicas"), ("ELE", "Eletrônica"), ("FER", "Ferramentas de campo"),
    ("EXP", "Exploração"), ("TRA", "Roupas e trajes"), ("VES", "Módulos de traje"), ("CON", "Consumíveis"), ("MED", "Medicina"),
    ("ARM", "Armas de campo"), ("DEF", "Defesa da base"), ("BIO", "Biologia"), ("AGR", "Cultivo"), ("MAC", "Máquinas"),
    ("ENE", "Energia"), ("PRO", "Propulsão"), ("NAV", "Peças de nave"), ("VEI", "Veículos e robôs"), ("BAS", "Colônia"),
];

impl Item {
    pub fn category(&self) -> &'static str {
        CATEGORIES.iter().find(|c| self.code.starts_with(c.0)).map_or("Outros", |c| c.1)
    }

    pub fn works(&self) -> impl Iterator<Item = &Work> {
        self.effects.iter().filter_map(|e| if let Effect::Device(w) = e { Some(w) } else { None })
    }

    pub fn is_device(&self) -> bool {
        self.works().next().is_some()
    }

    /// One thing of its own per slot: tools, weapons, worn pieces, vehicles.
    fn is_single(&self) -> bool {
        self.effects.iter().any(|e| matches!(e, Effect::Tool(..) | Effect::Melee { .. } | Effect::Gun { .. } | Effect::Wear(..) | Effect::Scan { .. } | Effect::Bot { .. } | Effect::Ride { .. } | Effect::Carry(_)))
    }
}

/// "540:2,541:1".
fn pack(text: &str) -> Pack {
    text.split(',')
        .map(|p| {
            let (id, n) = p.split_once(':').unwrap_or((p, "1"));
            (num(id) as u16, num(n) as u32)
        })
        .collect()
}

fn effect(text: &'static str) -> Option<Effect> {
    let mut w = text.split_whitespace();
    let mut verb = w.next()?;
    if matches!(verb, "use" | "dev") {
        verb = w.next()?;
    }
    let w: Vec<&'static str> = w.collect();
    let n = |i: usize| num(w.get(i).unwrap_or_else(|| panic!("{text}: word {i}")));
    // Named values after the numbers; `ammo=` and bare words are read apart.
    let named = |from: usize| {
        let all: Vec<&str> = w.iter().skip(from).filter(|t| t.contains('=')).flat_map(|t| t.split(',')).filter(|p| !p.starts_with("ammo=")).collect();
        Stats::parse(&all.join(","))
    };
    let ammo = || w.iter().flat_map(|t| t.split(',')).find_map(|p| p.strip_prefix("ammo=")).map(|p| pack(p)[0]);
    let word = |t: &str| w.contains(&t);
    Some(match verb {
        "tool" => {
            let kind = match w[0] {
                "pick" => ToolKind::Pick,
                "shovel" => ToolKind::Shovel,
                _ => ToolKind::Axe,
            };
            Effect::Tool(Tool { kind, level: n(1) as u8, speed: n(2), durability: n(3) as u16 }, named(4))
        }
        "melee" => Effect::Melee { damage: n(0), reach: n(1), delay: n(2), hit: named(4) },
        "gun" => {
            let mut hit = named(4);
            let quiet = std::mem::take(&mut hit.0[K::Hush as usize]) > 0.0;
            Effect::Gun { damage: n(0), range: n(1), delay: n(2), cells: n(3) as u16, ammo: ammo(), quiet, hit }
        }
        "throw" => {
            let mut hit = named(3);
            hit.0[K::Area as usize] = n(2);
            Effect::Throw { damage: n(0), range: n(1), hit }
        }
        "carry" => Effect::Carry(named(0)),
        "wear" => {
            let slot = SLOTS.iter().position(|s| s.0 == w[0]).unwrap_or_else(|| panic!("{text}"));
            let slot = [Slot::Suit, Slot::Head, Slot::Layer, Slot::Hands, Slot::Feet, Slot::Back, Slot::Module][slot];
            Effect::Wear(slot, named(1))
        }
        "scan" => Effect::Scan { what: w[0], range: n(1), cost: n(2) },
        "bot" => Effect::Bot { task: w[0], seconds: n(1), cost: n(2) },
        "ride" => {
            let on = match w[0] {
                "land" => Terrain::Land,
                "air" => Terrain::Air,
                "sea" => Terrain::Sea,
                "deep" => Terrain::Deep,
                _ => Terrain::Both,
            };
            let mut stats = named(4);
            stats.0[K::Cargo as usize] += n(2);
            Effect::Ride { on, pace: n(1), drain: n(3), stats }
        }
        "ship" => Effect::Ship { ssto: w[0] == "s", mass: n(1), place: w[2], stats: named(3) },
        "food" => Effect::Use(Dose::Food(n(0))),
        "sta" => Effect::Use(Dose::Stamina(n(0))),
        "hp" => Effect::Use(Dose::Health(n(0))),
        "o2" => Effect::Use(Dose::Oxygen(n(0))),
        "bat" => Effect::Use(Dose::Battery(n(0))),
        "dose" => Effect::Use(Dose::Radiation(n(0))),
        "clean" => Effect::Use(Dose::Clean),
        "buff" => Effect::Use(Dose::Buff(named(0), n(1))),
        "guard" => {
            let hazard = ["heat", "cold", "prs", "rad", "tox"].iter().position(|h| *h == w[0]).unwrap_or_else(|| panic!("{text}"));
            Effect::Use(Dose::Guard(hazard, n(1) as u8, n(2)))
        }
        "rush" => Effect::Use(Dose::Rush(n(0), n(1))),
        "mend" => Effect::Use(Dose::Mend(n(0))),
        "give" => Effect::Use(Dose::Give(pack(w[0]))),
        "feed" => Effect::Use(Dose::Feed),
        "fert" => Effect::Use(Dose::Fertilize(n(0))),
        "home" => Effect::Use(Dose::Home),
        "shipfix" => Effect::Use(Dose::ShipFix),
        "drop" => Effect::Use(Dose::Resupply),
        _ => Effect::Device(match verb {
            "load" => Work::Load(n(0)),
            "pow" => Work::Power(n(0), match w[1] {
                "sun" => Sun::Sun,
                "wind" => Sun::Wind,
                "sea" => Sun::Sea,
                "river" => Sun::River,
                "hot" => Sun::Hot,
                _ => Sun::Any,
            }),
            "fuel" => {
                let (id, secs) = pack(w[1])[0];
                Work::Fuel(n(0), id, f64::from(secs))
            }
            "bank" => Work::Bank(n(0)),
            "boost" => Work::Boost(n(0)),
            "aura" => Work::Aura(n(0), named(1)),
            "turret" => {
                let shot = if word("sleep") { Shot::Sleep } else if word("stun") { Shot::Stun } else if word("push") { Shot::Push } else { Shot::Kill };
                Work::Turret { damage: n(0), range: n(1), every: n(2), shot, ammo: ammo().map(|a| a.0) }
            }
            "trap" => Work::Trap { damage: n(0), radius: n(1), hold: n(2), rearm: n(3), machines: word("mach") },
            "repel" => Work::Repel(n(0)),
            "alarm" => Work::Alarm(n(0)),
            "lure" => Work::Lure(n(0)),
            "catch" => Work::Catch(n(0)),
            "farm" => Work::Farm(n(0), n(1)),
            "pick" => Work::Pick(n(0)),
            "make" => {
                let (from, to) = w[0].split_once('>').unwrap_or_else(|| panic!("{text}"));
                Work::Make(pack(from), pack(to), n(1))
            }
            "sea" => Work::Sea(pack(w[0]), n(1)),
            "drill" => Work::Drill(n(0) as u32, n(1)),
            "wall" => Work::Wall(n(0)),
            "light" => Work::Light,
            "beacon" => Work::Beacon,
            "anchor" => Work::Anchor(n(0)),
            "box" => Work::Store,
            "haul" => Work::Haul(n(0)),
            "collect" => Work::Collect(n(0)),
            "depot" => Work::Depot(n(0)),
            "lift" => Work::Lift(n(0)),
            "term" => Work::Terminal(w[0]),
            "bench" => Work::Bench(n(0) as u8),
            _ => panic!("effect {text}"),
        }),
    })
}

struct Catalog {
    items: Vec<Item>,
    recipes: Vec<Recipe>,
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let (mut items, mut recipes) = (Vec::new(), Vec::new());
        for (i, row) in TABLE.lines().enumerate() {
            let c: Vec<&'static str> = row.split('\t').collect();
            let source = match c[4].split_once(' ') {
                Some(("raw", rest)) => {
                    let (group, odds) = rest.split_once(' ').expect("group and odds");
                    Source::Nature(group, num(odds) as u32)
                }
                _ => c[4].strip_prefix('=').map_or(Source::Craft, |id| Source::Existing(num(id) as u16)),
            };
            if source == Source::Craft {
                let parts: Vec<_> = c[6].split(' ').map(|p| pack(p)[0]).map(|(id, n)| exact(id, n as u16)).collect();
                recipes.push(Recipe { result: FIRST + i as u16, amount: num(c[5]) as u16, tier: num(c[4]) as u8, ingredients: Box::leak(parts.into_boxed_slice()) });
            }
            let effects = c[7].split('|').filter_map(effect).collect();
            items.push(Item { code: c[0], name: c[1], origin: c[2], purpose: c[3], source, effects });
        }
        Catalog { items, recipes }
    })
}

/// Every line of the Compendium, items the game already had included.
pub fn entries() -> &'static [Item] {
    &catalog().items
}

pub fn recipes() -> &'static [Recipe] {
    &catalog().recipes
}

pub fn get(id: u16) -> Option<&'static Item> {
    if !in_range(id) {
        return None;
    }
    catalog().items.get(usize::from(id - FIRST)).filter(|i| !matches!(i.source, Source::Existing(_)))
}

pub fn ids() -> impl Iterator<Item = u16> {
    (FIRST..FIRST + COUNT).filter(|id| get(*id).is_some())
}

pub fn devices() -> impl Iterator<Item = u16> {
    ids().filter(|id| is_device(*id))
}

pub fn is_device(id: u16) -> bool {
    get(id).is_some_and(Item::is_device)
}

pub fn is_single(id: u16) -> bool {
    get(id).is_some_and(Item::is_single)
}

pub fn effects(id: u16) -> &'static [Effect] {
    get(id).map_or(&[], |i| &i.effects)
}

pub fn tool(id: u16) -> Option<Tool> {
    effects(id).iter().find_map(|e| match e {
        Effect::Tool(t, _) => Some(*t),
        Effect::Melee { hit, .. } => {
            let kind = if hit.get(K::Guard) > 0.0 { ToolKind::Shield } else { ToolKind::Sword };
            Some(Tool { kind, level: 2, speed: 1.0, durability: 900 })
        }
        Effect::Gun { .. } => Some(Tool { kind: ToolKind::Blaster, level: 2, speed: 1.0, durability: 1200 }),
        _ => None,
    })
}

/// Damage, reach and delay of a hand weapon.
pub fn melee(id: u16) -> Option<(f64, f64, f64, &'static Stats)> {
    effects(id).iter().find_map(|e| if let Effect::Melee { damage, reach, delay, hit } = e { Some((*damage, *reach, *delay, hit)) } else { None })
}

pub fn gun(id: u16) -> Option<&'static Effect> {
    effects(id).iter().find(|e| matches!(e, Effect::Gun { .. }))
}

pub fn emission(id: u16) -> u8 {
    if get(id).is_some_and(|i| i.works().any(|w| *w == Work::Light)) { 14 } else { 0 }
}

/// Station code of a placed bench of the Compendium; 0 for anything else.
pub fn bench(id: u16) -> u8 {
    get(id).and_then(|i| i.works().find_map(|w| if let Work::Bench(t) = w { Some(*t) } else { None })).unwrap_or(0)
}

/// Seconds to break a placed device by hand.
pub fn hardness(id: u16) -> f64 {
    get(id).and_then(|i| i.works().find_map(|w| if let Work::Wall(h) = w { Some(*h) } else { None })).unwrap_or(1.2)
}

pub fn weight(id: u16) -> f64 {
    let Some(item) = get(id) else { return 0.8 };
    match &item.code[..3] {
        _ if item.effects.iter().any(|e| matches!(e, Effect::Ride { .. })) => 12.0,
        "MIN" => 0.5,
        "LIG" | "ELE" | "BIO" | "CON" | "MED" => 0.2,
        "MEC" => 0.25,
        "PRO" | "NAV" | "MAC" | "ENE" => 2.5,
        _ => 1.0,
    }
}

/// What nature gives in `group` ("ign", "tree", "fish"...), with the odds.
pub fn natural(group: &str) -> impl Iterator<Item = (u16, u32)> + '_ {
    entries().iter().enumerate().filter_map(move |(i, item)| match item.source {
        Source::Nature(g, odds) if g == group => Some((FIRST + i as u16, odds)),
        _ => None,
    })
}

/// Which bonus helps with each natural group.
pub fn yield_key(group: &str) -> K {
    match group {
        "cry" => K::YieldCrystal,
        "ice" => K::YieldIce,
        "sea" | "weed" | "fish" | "shell" => K::YieldWater,
        "grass" | "soil" | "fossil" => K::YieldSample,
        "tree" | "flower" | "tuber" | "fungus" | "glow" => K::YieldPlant,
        "insect" | "bird" | "mammal" | "reptile" | "beast" | "worm" => K::YieldBio,
        _ => K::YieldOre,
    }
}

const GROUPS: [(&str, &str); 29] = [
    ("sed", "rochas sedimentares e areia"), ("ign", "granito, basalto e outras rochas ígneas"), ("meta", "gnaisse, xisto e mármore"),
    ("vein", "veios de minério"), ("deep", "rocha a mais de 25 m de profundidade"), ("rad", "rocha irradiada"), ("cry", "veios de cristal"),
    ("hot", "rocha de mundos vulcânicos"), ("met", "regolito de mundos metálicos"), ("dust", "regolito de mundos sem ar"), ("sea", "fundo do mar"),
    ("ice", "gelo"), ("soil", "solo vivo"), ("fossil", "rocha sedimentar a mais de 8 m de profundidade"), ("tree", "troncos e folhagem"),
    ("flower", "flores"), ("tuber", "arbustos e samambaias"), ("grass", "capim"), ("weed", "algas, juncos e corais"), ("fungus", "fungos"),
    ("glow", "plantas luminosas"), ("insect", "insetos"), ("bird", "aves"), ("mammal", "mamíferos"), ("reptile", "répteis e anfíbios"),
    ("beast", "animais grandes"), ("fish", "animais aquáticos"), ("shell", "crustáceos e conchas"), ("worm", "invertebrados de corpo mole"),
];

/// Where a raw item is found, in words.
pub fn found_in(id: u16) -> Option<String> {
    match get(id)?.source {
        Source::Nature(group, odds) => Some(format!("{}: 1 em {odds}", GROUPS.iter().find(|g| g.0 == group)?.1)),
        _ => None,
    }
}

pub fn item_name(id: u16) -> String {
    crate::items::definition(id).map_or_else(|| format!("#{id}"), |d| d.name)
}

pub fn pack_text(pack: &[(u16, u32)]) -> String {
    pack.iter().map(|(id, n)| format!("{n} {}", item_name(*id))).collect::<Vec<_>>().join(" + ")
}

fn dose_text(dose: &Dose) -> String {
    match dose {
        Dose::Food(n) => format!("+{} de alimento", neat(*n)),
        Dose::Stamina(n) => format!("{}{} de fôlego", if *n > 0.0 { "+" } else { "" }, neat(*n)),
        Dose::Health(n) => format!("+{} de vida", neat(*n)),
        Dose::Oxygen(n) => format!("+{}% de O₂", neat(*n)),
        Dose::Battery(n) => format!("{}{}% de bateria", if *n > 0.0 { "+" } else { "" }, neat(*n)),
        Dose::Radiation(n) => format!("-{} mSv de dose", neat(*n)),
        Dose::Clean => "corta o rebote, a dependência e a contaminação leve".into(),
        Dose::Buff(stats, s) => format!("{} por {} min", stats.text(), neat(s / 60.0)),
        Dose::Guard(h, n, s) => format!("+{n} contra {} por {} min", crate::equipment::HAZARDS[*h], neat(s / 60.0)),
        Dose::Rush(a, b) => format!("fôlego cheio e velocidade por {} s; depois, {} s de cansaço", neat(*a), neat(*b)),
        Dose::Mend(n) => format!("devolve {}% da durabilidade à ferramenta mais gasta", neat(n * 100.0)),
        Dose::Give(p) => format!("rende {}", pack_text(p)),
        Dose::Feed => "alimenta os animais domésticos em volta".into(),
        Dose::Fertilize(n) => format!("adianta em {} s as plantas a 4 m", neat(n * 90.0)),
        Dose::Home => "leva você até a SSTO pousada".into(),
        Dose::ShipFix => "realinha o núcleo da Lázaro-09 e completa a água".into(),
        Dose::Resupply => "traz do depósito o que falta na barra rápida".into(),
    }
}

fn work_text(work: &Work) -> String {
    match work {
        Work::Load(n) => format!("consome {} kW", neat(*n)),
        Work::Power(n, sun) => format!(
            "gera até {} kW {}",
            neat(*n),
            match sun {
                Sun::Sun => "de dia",
                Sun::Wind => "com vento",
                Sun::Sea => "junto do mar",
                Sun::River => "junto de água",
                Sun::Hot => "junto de lava ou água quente, ou em mundo vulcânico",
                Sun::Any => "sempre",
            }
        ),
        Work::Fuel(n, id, s) => format!("gera {} kW; cada {} dura {} s", neat(*n), item_name(*id), neat(*s)),
        Work::Bank(n) => format!("guarda {} kJ", neat(*n)),
        Work::Boost(n) => format!("toda a energia da base rende +{}%", neat(n * 100.0)),
        Work::Aura(r, stats) => format!("a {} m: {}", neat(*r), stats.text()),
        Work::Turret { damage, range, every, shot, ammo } => format!(
            "{} inimigos a {} m, {} de dano a cada {} s{}",
            match shot {
                Shot::Kill => "atira em",
                Shot::Sleep => "adormece",
                Shot::Stun => "atordoa",
                Shot::Push => "empurra",
            },
            neat(*range),
            neat(*damage),
            neat(*every),
            ammo.map_or(String::new(), |id| format!("; usa {}", item_name(id)))
        ),
        Work::Trap { damage, radius, hold, rearm, machines } => format!("armadilha de {} m: {} de dano, prende {} s, rearma em {} s{}", neat(*radius), neat(*damage), neat(*hold), neat(*rearm), if *machines { "; dobro em máquinas" } else { "" }),
        Work::Repel(r) => format!("afasta criaturas e inimigos a {} m", neat(*r)),
        Work::Alarm(r) => format!("avisa de inimigos a {} m, onde você estiver", neat(*r)),
        Work::Lure(r) => format!("atrai animais a {} m", neat(*r)),
        Work::Catch(r) => format!("recolhe amostras de animais a {} m, sem matar", neat(*r)),
        Work::Farm(r, n) => format!("plantas a {} m crescem +{}%", neat(*r), neat(n * 100.0)),
        Work::Pick(r) => format!("colhe sozinho as plantas maduras a {} m", neat(*r)),
        Work::Make(a, b, s) => format!("{} → {} em {} s", pack_text(a), pack_text(b), neat(*s)),
        Work::Sea(p, s) => format!("junto do mar: {} a cada {} s", pack_text(p), neat(*s)),
        Work::Drill(n, s) => format!("tira {n} minérios do chão a cada {} s", neat(*s)),
        Work::Wall(h) => format!("resistência {}", neat(*h)),
        Work::Light => "ilumina".into(),
        Work::Beacon => "aparece na bússola".into(),
        Work::Anchor(r) => format!("a {} m o vento não empurra e as perfuratrizes rendem +50%", neat(*r)),
        Work::Store => "+400 de estoque da base".into(),
        Work::Haul(n) => format!("máquinas da base +{}% mais rápidas", neat(*n)),
        Work::Collect(r) => format!("recolhe para o estoque os itens no chão a {} m", neat(*r)),
        Work::Depot(n) => format!("manda {} unidades do excedente por minuto ao depósito da nave", neat(*n)),
        Work::Lift(h) => format!("encostado nele, pular sobe e agachar desce até {} m", neat(*h)),
        Work::Terminal(kind) => match *kind {
            "stock" => "mexe no estoque da base de qualquer lugar do planeta",
            "fab" => "máquinas da base 25% mais rápidas",
            "power" => "consumo da base -10%",
            "colony" => "mostra o diário da base de qualquer lugar do planeta",
            "mission" => "pedidos da base, com recompensa",
            "study" => "estuda as amostras do estoque e rende experiência",
            _ => "troca excedentes do estoque por material raro",
        }
        .into(),
        Work::Bench(tier) => format!("bancada: {}", crate::crafting::tier_name(*tier)),
    }
}

const SCANS: [(&str, &str); 30] = [
    ("life", "conta a vida em volta"), ("terrain", "mede o relevo"), ("cavity", "procura vazios no subsolo"), ("weather", "prevê o tempo"),
    ("ore", "aponta o minério mais próximo"), ("world", "lê os elementos do planeta"), ("age", "data fósseis e ruínas"), ("iron", "aponta ferro e magnetita"),
    ("heat", "aponta a fonte de calor"), ("crystal", "aponta o cristal mais próximo"), ("home", "aponta a SSTO e as bases"), ("north", "aponta o norte"),
    ("ground", "lê as camadas do chão"), ("ice", "aponta gelo"), ("air", "mede o ar e o que falta ao traje"), ("study", "estuda as amostras da mochila"),
    ("track", "segue o animal mais próximo"), ("water", "aponta água"), ("tide", "mede corrente e profundidade"), ("sonar", "ouve o fundo do mar"),
    ("wreck", "procura instalações afundadas ou soterradas"), ("ruin", "marca a ruína mais próxima"), ("signal", "marca a instalação antiga mais próxima"), ("dose", "mede a radiação"),
    ("wonder", "marca a maravilha mais próxima"), ("pump", "tira sal e água de um líquido"), ("gas", "colhe o gás do ar"), ("dew", "condensa água do ar"),
    ("net", "prende um animal pequeno e colhe uma amostra"), ("hook", "puxa você até a parede na mira"),
];

fn effect_text(effect: &Effect) -> String {
    match effect {
        Effect::Tool(_, stats) => stats.text(),
        Effect::Melee { hit, .. } => hit.text(),
        Effect::Gun { damage, range, delay, cells, ammo, quiet, hit } => {
            let mut text = format!("Botão esquerdo atira, direito mira, R recarrega: {} de dano a {} m, a cada {} s", neat(*damage), neat(*range), neat(*delay));
            if *cells > 0 {
                text += &format!("; gasta {cells}% de bateria");
            }
            if let Some((id, n)) = ammo {
                text += &format!("; munição: {n} {}", item_name(*id));
            }
            if *quiet {
                text += "; silenciosa";
            }
            let more = hit.text();
            if more.is_empty() { text } else { format!("{text}; {more}") }
        }
        Effect::Throw { damage, range, hit } => format!("Botão direito arremessa a até {} m: {}{}", neat(*range), if *damage > 0.0 { format!("{} de dano, ", neat(*damage)) } else { String::new() }, hit.text()),
        Effect::Use(dose) => dose_text(dose),
        Effect::Carry(stats) => format!("Na mochila: {}", stats.text()),
        Effect::Wear(slot, stats) => format!("Botão direito veste ({}): {}", SLOTS[*slot as usize].1, stats.text()),
        Effect::Scan { what, range, cost } => {
            let reach = if *range > 2.0 { format!(" a {} m", neat(*range)) } else { String::new() };
            format!("Botão direito: {}{reach}; {cost}% de bateria", SCANS.iter().find(|s| s.0 == *what).map_or(*what, |s| s.1))
        }
        Effect::Bot { task, seconds, cost } => format!(
            "Botão direito solta por {} s ({cost}% de bateria): {}",
            neat(*seconds),
            match *task {
                "scout" => "vigia 150 m em volta e marca a ruína próxima",
                "map" => "mede o relevo e marca a maravilha próxima",
                "sample" => "traz amostras da vida e do solo",
                "rescue" => "cura você e traz a mochila perdida",
                "guard" => "atira nos inimigos próximos",
                "farm" => "faz as plantas em volta crescerem mais",
                "haul" => "leva a carga da mochila ao depósito da nave",
                "fix" => "conserta as ferramentas da mochila",
                "mine" => "traz minérios do chão",
                _ => "traz material do mar",
            }
        ),
        Effect::Ride { on, pace, drain, stats } => format!(
            "Botão direito monta ou desmonta ({}): +{}% de velocidade, {}% de bateria por minuto; {}",
            match on {
                Terrain::Land => "em terra",
                Terrain::Air => "no ar",
                Terrain::Sea => "sobre a água",
                Terrain::Deep => "debaixo d'água",
                Terrain::Both => "em terra e na água",
            },
            neat(pace * 100.0),
            neat(drain * 60.0),
            stats.text()
        ),
        Effect::Ship { ssto, mass, stats, .. } => format!("Peça da {} ({} t; instale na aba Nave): {}", if *ssto { "SSTO" } else { "Lázaro-09" }, neat(*mass), stats.text()),
        Effect::Device(work) => work_text(work),
    }
}

/// Everything the item does, from the numbers the game runs on.
pub fn describe(id: u16) -> Option<String> {
    let item = get(id)?;
    let mut lines = vec![format!("JC-{} · {}\nOrigem: {}", item.code, item.purpose, item.origin)];
    if let Some(place) = found_in(id) {
        lines.push(format!("Encontrado em {place}."));
    }
    let (device, other): (Vec<_>, Vec<_>) = item.effects.iter().partition(|e| matches!(e, Effect::Device(_)));
    let (used, other): (Vec<_>, Vec<_>) = other.into_iter().partition(|e| matches!(e, Effect::Use(_)));
    if !device.is_empty() {
        lines.push("Coloque no chão; faz parte da base a até 48 m.".into());
    }
    if !used.is_empty() {
        lines.push(format!("Uso (botão direito): {}.", used.iter().map(|e| effect_text(e)).collect::<Vec<_>>().join("; ")));
    }
    lines.extend(other.iter().chain(&device).map(|e| effect_text(e)).filter(|t| !t.is_empty()));
    Some(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thousand_items_each_with_a_source_and_a_purpose() {
        assert_eq!(entries().len(), 1000);
        let mut used = std::collections::HashSet::new();
        for r in recipes() {
            used.extend(r.ingredients.iter().map(|i| i.exact));
        }
        for item in entries() {
            for e in &item.effects {
                match e {
                    Effect::Device(Work::Make(a, ..)) => used.extend(a.iter().map(|p| p.0)),
                    Effect::Device(Work::Fuel(_, id, _)) => drop(used.insert(*id)),
                    Effect::Gun { ammo: Some((id, _)), .. } => drop(used.insert(*id)),
                    _ => {}
                }
            }
        }
        for (i, item) in entries().iter().enumerate() {
            let id = FIRST + i as u16;
            if let Source::Existing(old) = item.source {
                assert!(crate::items::definition(old).is_some(), "{} points at {old}", item.code);
                continue;
            }
            assert!(!item.effects.is_empty() || used.contains(&id), "{} {} does nothing", item.code, item.name);
            assert_eq!(crate::items::definition(id).map(|d| d.name).as_deref(), Some(item.name));
            assert!(describe(id).is_some_and(|t| !t.contains('#')), "{}", item.code);
            if let Source::Nature(group, _) = item.source {
                assert!(GROUPS.iter().any(|g| g.0 == group), "{group}");
            }
        }
    }

    #[test]
    fn every_recipe_can_be_reached_from_what_nature_and_the_old_game_give() {
        let mut have: std::collections::HashSet<u16> = ids().filter(|id| found_in(*id).is_some()).collect();
        let makes: Vec<(&Pack, &Pack)> = entries().iter().flat_map(|i| i.works()).filter_map(|w| if let Work::Make(a, b, _) = w { Some((a, b)) } else { None }).collect();
        loop {
            let before = have.len();
            let ok = |id: u16, have: &std::collections::HashSet<u16>| !in_range(id) || have.contains(&id);
            for r in recipes() {
                if r.ingredients.iter().all(|i| ok(i.exact, &have)) {
                    have.insert(r.result);
                }
            }
            for (a, b) in &makes {
                if a.iter().all(|p| ok(p.0, &have)) {
                    have.extend(b.iter().map(|p| p.0));
                }
            }
            if have.len() == before {
                break;
            }
        }
        let lost: Vec<_> = ids().filter(|id| !have.contains(id)).collect();
        assert!(lost.is_empty(), "{lost:?}");
        for r in recipes() {
            assert!(r.ingredients.iter().all(|i| crate::items::definition(i.exact).is_some()), "{}", r.result);
        }
    }

    #[test]
    fn every_reading_and_robot_has_its_text() {
        for item in entries() {
            for e in &item.effects {
                if let Effect::Scan { what, .. } = e {
                    assert!(SCANS.iter().any(|s| s.0 == *what), "{what}");
                }
            }
        }
    }
}
