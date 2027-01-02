//! How things are made, end to end: from what lies on the ground to a finished
//! item. One place answers "what do I still need, on which machine, and where
//! does it come from", for the crafting panel and for the audit of the
//! recipes. It reads the same recipe, furnace, mining and geochemistry tables
//! the game itself uses.
use crate::{
    crafting::{all_recipes, station_allows, Ingredient, Recipe},
    fabrication,
    inventory::Inventory,
    tools,
};

/// How one line of a chain is covered.
#[derive(Clone, Debug, PartialEq)]
pub enum Via {
    /// Already in the backpack.
    Stock,
    /// Made at a station; false when it is not the one in use.
    Craft(u8, bool),
    /// Furnace, from this item.
    Smelt(u16),
    Gather(String),
    /// Nothing known makes or yields it.
    Unknown,
}

/// One line of the chain, indented under what asks for it.
#[derive(Clone, Debug)]
pub struct Step {
    pub depth: u8,
    /// The item, or 0 when any of a kind will do.
    pub id: u16,
    pub label: String,
    pub want: u32,
    pub have: u32,
    pub via: Via,
}

const MAX_DEPTH: u8 = 7;
const MAX_STEPS: usize = 48;

fn name(id: u16) -> String {
    crate::items::definition(id).map_or_else(|| format!("#{id}"), |d| d.name)
}

/// Raw items that the furnace turns into `id`.
fn smelted_from(id: u16) -> Option<u16> {
    static RAW: std::sync::OnceLock<std::collections::HashMap<u16, u16>> = std::sync::OnceLock::new();
    RAW.get_or_init(|| {
        let mut raw = std::collections::HashMap::new();
        let plain = [tools::IRON_LUMP, tools::COPPER_LUMP, tools::TIN_LUMP, tools::GOLD_LUMP, tools::MEAT, tools::EGG, crate::comfort::FISH, tools::FRUIT];
        for from in plain.into_iter().chain((1..1200).filter(|i| crate::items::definition(*i).is_some())) {
            if let Some(to) = crate::stations::smelt(from).filter(|to| *to != from) {
                raw.entry(to).or_insert(from);
            }
        }
        raw
    })
    .get(&id)
    .copied()
}

/// The recipe the chain follows for `id`: one the station at hand makes, or
/// the one of the simplest station.
pub fn recipe_for(id: u16, tier: u8) -> Option<&'static Recipe> {
    all_recipes()
        .filter(|r| r.result == id && r.amount > 0 && r.ingredients.iter().all(|i| i.exact != id))
        // A short way that asks for the blood of a giant is not the simple one.
        .min_by_key(|r| (r.ingredients.iter().any(|i| i.exact == crate::arsenal::BLOOD), !station_allows(tier, r), r.tier, r.ingredients.len()))
}

struct Chain<'a> {
    stock: Vec<(u16, u32)>,
    tier: u8,
    source: &'a dyn Fn(u16) -> Option<String>,
    steps: Vec<Step>,
    path: Vec<u16>,
}

impl Chain<'_> {
    fn take(&mut self, want: u32, accepts: impl Fn(u16) -> bool) -> u32 {
        let mut left = want;
        for (id, n) in &mut self.stock {
            if left > 0 && accepts(*id) {
                let used = left.min(*n);
                *n -= used;
                left -= used;
            }
        }
        want - left
    }

    fn need(&mut self, ingredient: &Ingredient, batches: u32, depth: u8) {
        let want = u32::from(ingredient.count) * batches;
        if ingredient.exact != 0 {
            self.item(ingredient.exact, want, depth);
            return;
        }
        let made = self.path.last().copied().unwrap_or(0);
        let have = self.take(want, |id| id != made && ingredient.accepts(id));
        let via = if have >= want { Via::Stock } else { Via::Gather(kind_hint(ingredient)) };
        let label = ingredient.describe().split_once("× ").map_or_else(String::new, |t| t.1.to_owned());
        self.steps.push(Step { depth, id: 0, label, want, have, via });
    }

    fn item(&mut self, id: u16, want: u32, depth: u8) {
        if self.steps.len() >= MAX_STEPS {
            return;
        }
        let have = self.take(want, |s| crate::cuisine::base_produce(s) == id);
        let missing = want - have;
        let at = self.steps.len();
        self.steps.push(Step { depth, id, label: name(id), want, have, via: Via::Stock });
        if missing == 0 {
            return;
        }
        if depth < MAX_DEPTH && !self.path.contains(&id) {
            if let Some(raw) = smelted_from(id).filter(|raw| (self.source)(*raw).is_some()) {
                self.steps[at].via = Via::Smelt(raw);
                self.path.push(id);
                self.item(raw, missing, depth + 1);
                self.path.pop();
                return;
            }
            // What the ground gives is gathered, not made out of rarer things.
            let ground = (self.source)(id);
            if let Some(recipe) = recipe_for(id, self.tier).filter(|_| ground.is_none()) {
                self.steps[at].via = Via::Craft(recipe.tier, station_allows(self.tier, recipe));
                self.path.push(id);
                for ingredient in recipe.ingredients {
                    self.need(ingredient, missing.div_ceil(u32::from(recipe.amount)), depth + 1);
                }
                self.path.pop();
                return;
            }
        }
        self.steps[at].via = (self.source)(id).map_or(Via::Unknown, Via::Gather);
    }
}

/// Everything that `amount` of `id` still asks for, nested. The first line is
/// the item itself, always as if none were at hand.
pub fn chain(id: u16, amount: u16, inventory: &Inventory, tier: u8, source: &dyn Fn(u16) -> Option<String>) -> Vec<Step> {
    let mut c = Chain {
        stock: inventory.slots.iter().filter(|s| s.count > 0 && s.id != id).map(|s| (s.id, u32::from(s.count))).collect(),
        tier,
        source,
        steps: Vec::new(),
        path: Vec::new(),
    };
    c.item(id, u32::from(amount), 0);
    c.steps
}

/// Where a kind of material is found, for ingredients that take any of it.
fn kind_hint(i: &Ingredient) -> String {
    use crate::crafting::Family as F;
    if i.terrain {
        return "minere o chão com a picareta".into();
    }
    match i.family {
        F::Rock => "minere rocha",
        F::Metal => "minere blocos metálicos ou funda minério",
        F::Ice => "polos, luas geladas e montanhas frias",
        F::Carbon => "carvão, resíduos e mundos de hidrocarbonetos",
        F::Radioactive => "rocha uranífera e mundos irradiados",
        F::Sediment => "areia, argila e rocha sedimentar",
        _ => "plantas e animais",
    }
    .into()
}

/// Where an item comes from without being made, on any planet. `None`: it has
/// to be made (or nothing yields it).
pub fn source(id: u16) -> Option<String> {
    use crate::voxel::block as b;
    if let Some(z) = fabrication::element_of(id) {
        static ROCKS: std::sync::OnceLock<Vec<Option<u16>>> = std::sync::OnceLock::new();
        let rocks = ROCKS.get_or_init(|| fabrication::ELEMENTS.iter().map(|z| best_rocks(*z, None).first().map(|r| r.0)).collect());
        let rock = rocks[fabrication::ELEMENTS.iter().position(|e| *e == z)?]?;
        return Some(format!("minere {}", name(rock).to_lowercase()));
    }
    let ore = |ore: u16| {
        let level = tools::required_level(ore);
        Some(format!("minere {}{}", name(ore).to_lowercase(), if level > 0 { format!(" (picareta nível {level})") } else { String::new() }))
    };
    match id {
        tools::COAL_LUMP => return ore(b::COAL_ORE),
        tools::COPPER_LUMP => return ore(b::COPPER_ORE),
        tools::TIN_LUMP => return ore(b::TIN_ORE),
        tools::GOLD_LUMP => return ore(b::GOLD_ORE),
        tools::IRON_LUMP => return ore(20),
        tools::CRYSTAL => return ore(b::CRYSTAL_ORE),
        _ => {}
    }
    gathered(id).map(str::to_owned).or_else(|| crate::compendium::found_in(id))
}

/// The block to look for when `id` comes out of the ground.
pub fn rock_of(id: u16, planet: u64) -> Option<u16> {
    use crate::voxel::block as b;
    if let Some(z) = fabrication::element_of(id) {
        return best_rocks(z, Some(planet)).first().map(|r| r.0);
    }
    match id {
        tools::COAL_LUMP => Some(b::COAL_ORE),
        tools::COPPER_LUMP => Some(b::COPPER_ORE),
        tools::TIN_LUMP => Some(b::TIN_ORE),
        tools::GOLD_LUMP => Some(b::GOLD_ORE),
        tools::IRON_LUMP => Some(20),
        tools::CRYSTAL => Some(b::CRYSTAL_ORE),
        _ => crate::rendering::rock_blocks::all_ids().any(|r| r == id).then_some(id),
    }
}

/// Rocks that yield an element, the richest first: (block, share of what is
/// drawn). With a planet, its own chemistry; without, an ordinary one's.
pub fn best_rocks(z: u8, planet: Option<u64>) -> Vec<(u16, f64)> {
    let Some(item) = fabrication::element_item(z) else { return Vec::new() };
    let mut hosts = Vec::new();
    let mut out: Vec<(u16, f64)> = (1..300)
        .filter(|b| crate::items::definition(*b).is_some())
        .filter_map(|block| {
            let host = fabrication::host_of(block)?;
            let ore = fabrication::is_ore(block);
            // One rock per host is enough; ores speak for themselves.
            if !ore && hosts.contains(&host) {
                return None;
            }
            let share = fabrication::share(block, item, planet.unwrap_or(0xA378_0100_0000_0042))?;
            if !ore {
                hosts.push(host);
            }
            Some((block, share))
        })
        .filter(|r| r.1 > 0.004)
        .collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out.truncate(3);
    out
}

/// "granito 6% · basalto 2%" for the planet under the player's feet.
pub fn element_hint(z: u8, planet: u64) -> String {
    let rocks = best_rocks(z, Some(planet));
    if rocks.is_empty() {
        return "quase ausente neste planeta".into();
    }
    rocks.iter().map(|(b, s)| format!("{} {:.0}%", name(*b).to_lowercase(), (s * 100.0).max(1.0))).collect::<Vec<_>>().join(" · ")
}

/// What is picked up, cut, hunted or found rather than made.
fn gathered(id: u16) -> Option<&'static str> {
    use crate::universe::geology as g;
    Some(match id {
        g::PERIDOTITE => "manto: cave fundo, ou montanhas de crosta oceânica",
        g::GRANITE | g::GNEISS | g::RHYOLITE | g::ANDESITE | g::SCHIST | g::BLUESCHIST | g::MARBLE => "montanhas e subsolo de continentes",
        g::SANDSTONE | g::SHALE | g::LIMESTONE => "camadas de rocha em planícies e bacias",
        g::HALITE | g::GYPSUM => "bacias secas e antigos mares",
        crate::fabrication::ELECTRUM_RIDGE => "cristas de electrum em mundos metálicos",
        292 => "crateras e fumarolas vulcânicas",
        294..=299 | 293 => "jazidas de mundos especiais",
        130..=133 => "árvores e solo da mata",
        400 => "plantas da superfície (F)",
        401 => "plantas resinosas (F)",
        402 => "cogumelos e plantas que brilham (F)",
        403 => "cristais soltos no chão (F)",
        404 => "sucata solta no chão (F)",
        405 => "gelo solto no chão (F)",
        406 => "pedras soltas no chão (F)",
        407 => "cristais em mundos irradiados (F)",
        550 | 551 => "plantas e cogumelos do lugar (F)",
        590..=595 => "plante e colha a semente",
        tools::MILK => "ordenhe um animal domesticado",
        tools::WOOL => "tosquie um animal domesticado",
        tools::EGG => "crie animais que põem ovos",
        tools::MEAT => "cace",
        tools::HONEY | tools::WAX => "colmeias",
        tools::O2_CANISTER => "eletrolisador, com frasco de água e bateria",
        crate::arsenal::BLOOD => "fira um colosso e passe pelo sangue",
        crate::comfort::FISH => "pesque",
        tools::WATER => "encha um frasco na água, ou derreta gelo na fornalha",
        804 => "mundos de carne e ossadas",
        crate::biomatter::CHITIN | crate::biomatter::RESIN | crate::biomatter::CORE => "criaturas exóticas",
        987..=992 => "encha um frasco no mar desse líquido",
        1179 | 1180 => "mata atingida pela chuva que petrifica",
        1181 => "montanhas magnéticas",
        817..=829 => "fontes termais, crostas e areias de mundos próprios",
        831 => "formações cristalinas que colônias deixam no chão",
        1182..=1184 => "tronco da dona-da-mata",
        1345..=1358 => "troncos de árvores nativas",
        _ if crate::rendering::rock_blocks::all_ids().any(|r| r == id) => "veios e geodos no subsolo",
        _ if (30..=268).contains(&id) && crate::universe::biome::Biome::from_surface_id(id).is_some() => "solo de um bioma próprio",
        _ if crate::orchard::fruit_of(id).is_some() => "pomares",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Every recipe can be followed down to things that the world gives.
    #[test]
    fn every_recipe_reaches_the_ground() {
        let empty = Inventory { slots: [Default::default(); 117], ..Inventory::default() };
        let mut broken = Vec::new();
        for r in all_recipes() {
            for i in r.ingredients.iter().filter(|i| i.exact != 0) {
                for step in chain(i.exact, i.count, &empty, 0, &source) {
                    if step.via == Via::Unknown {
                        broken.push(format!("{} < {} ({})", name(r.result), step.label, step.id));
                    }
                }
            }
        }
        broken.sort();
        broken.dedup();
        assert!(broken.is_empty(), "{} without origin:\n{}", broken.len(), broken.join("\n"));
    }

    /// No bench is a dead end, and no element asks for hundreds of blocks.
    #[test]
    fn every_bench_makes_something_and_no_element_is_a_slog() {
        for (_, code, name, _) in fabrication::BENCHES {
            assert!(all_recipes().any(|r| r.tier == code), "{name} makes nothing");
        }
        for r in all_recipes() {
            for i in r.ingredients {
                let Some(z) = fabrication::element_of(i.exact) else { continue };
                let blocks = best_rocks(z, None).first().map_or(f64::MAX, |b| 1.0 / (b.1 * 2.5));
                let refined = all_recipes().any(|r| r.result == i.exact && r.ingredients.iter().map(|i| i.count).sum::<u16>() <= 30);
                assert!(blocks < 100.0 || refined, "{}: {blocks:.0} blocks each", name(i.exact));
            }
        }
    }

    #[test]
    fn the_blood_of_a_giant_is_never_the_simple_way() {
        let steps = chain(fabrication::POWER_CORE, 1, &Inventory { slots: [Default::default(); 117], ..Inventory::default() }, 0, &source);
        assert!(steps.len() > 1 && steps.iter().all(|s| s.id != crate::arsenal::BLOOD), "{steps:#?}");
    }

    #[test]
    fn the_chain_uses_what_is_at_hand_and_says_what_is_missing() {
        use crate::voxel::block::FORGE;
        let mut bag = Inventory { slots: [Default::default(); 117], ..Inventory::default() };
        let none = chain(FORGE, 1, &bag, 1, &source);
        assert_eq!((none[0].id, none[0].want, none[0].have), (FORGE, 1, 0));
        assert!(matches!(none[0].via, Via::Craft(2, false)), "{:?}", none[0]);
        let iron = |steps: &[Step]| steps.iter().filter(|s| s.id == tools::IRON_INGOT).map(|s| s.want - s.have).sum::<u32>();
        assert_eq!(iron(&none), 10, "two frames of two bars and six more: {none:#?}");
        assert!(none.iter().any(|s| matches!(&s.via, Via::Smelt(raw) if *raw == tools::IRON_LUMP)));
        for _ in 0..7 {
            bag.add_block(tools::IRON_INGOT);
        }
        assert_eq!(iron(&chain(FORGE, 1, &bag, 1, &source)), 3);
        // Nothing is counted twice, and the tree ends.
        let long = chain(fabrication::MASTER_FABRICATOR, 1, &bag, 1, &source);
        assert!(long.len() <= MAX_STEPS && long.iter().all(|s| s.have <= s.want));
    }

    #[test]
    #[ignore = "prints the leaves of the recipe graph"]
    fn leaves_of_the_graph() {
        let made: BTreeSet<u16> = all_recipes().map(|r| r.result).collect();
        let used: BTreeSet<u16> = all_recipes().flat_map(|r| r.ingredients.iter().map(|i| i.exact)).filter(|e| *e != 0).collect();
        println!("## used, never made");
        for id in used.iter().filter(|i| !made.contains(i) && smelted_from(**i).is_none() && source(**i).is_none()) {
            println!("{id}\t{}", name(*id));
        }
        println!("## in the catalog, no recipe uses, none makes");
        for d in crate::items::catalog() {
            let accepted = all_recipes().any(|r| r.ingredients.iter().any(|i| i.accepts(d.id)));
            if !accepted && !made.contains(&d.id) && smelted_from(d.id).is_none() {
                println!("{}\t{}\t{:?}", d.id, d.name, d.category);
            }
        }
        println!("## made, used by nothing");
        for id in &made {
            if !all_recipes().any(|r| r.ingredients.iter().any(|i| i.accepts(*id))) && crate::crafting::category(*id) == 6 {
                println!("{id}\t{}", name(*id));
            }
        }
    }

    #[test]
    #[ignore = "prints the richest share of every element over many real planets"]
    fn richest_shares() {
        let planets: Vec<_> = (0..80u64)
            .flat_map(|s| crate::universe::star_system::StarSystem::generate_version(crate::core::seed::mix64(s ^ 0xE7), 21, s == 0).planets)
            .filter(|p| p.landable())
            .collect();
        for z in fabrication::ELEMENTS {
            let item = fabrication::element_item(z).unwrap();
            let mut best: Vec<(f64, u16, u64)> = Vec::new();
            for p in &planets {
                let top = (1..300).filter(|b| fabrication::host_of(*b).is_some()).filter_map(|b| Some((fabrication::share(b, item, p.seed)?, b, p.seed))).max_by(|a, b| a.0.total_cmp(&b.0));
                best.extend(top);
            }
            best.sort_by(|a, b| b.0.total_cmp(&a.0));
            let want: u32 = all_recipes().flat_map(|r| r.ingredients).filter(|i| i.exact == item).map(|i| u32::from(i.count)).sum();
            let median = best.get(best.len() / 2).map_or(0.0, |b| b.0);
            println!("{}\twant {want}\tbest {:.3}% in {}\tmedian {:.3}%\tplanets {}", name(item), best.first().map_or(0.0, |b| b.0 * 100.0), best.first().map_or(String::new(), |b| name(b.1)), median * 100.0, best.len());
        }
    }
}
