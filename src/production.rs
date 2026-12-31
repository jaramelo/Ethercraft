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
    [tools::IRON_LUMP, tools::COPPER_LUMP, tools::TIN_LUMP, tools::GOLD_LUMP, tools::MEAT, tools::EGG, crate::comfort::FISH, tools::FRUIT]
        .into_iter()
        .find(|raw| crate::stations::smelt(*raw) == Some(id))
        .or_else(|| (1..1200).find(|raw| *raw != id && crate::items::definition(*raw).is_some() && crate::stations::smelt(*raw) == Some(id)))
}

/// The recipe the chain follows for `id`: one the station at hand makes, or
/// the one of the simplest station.
pub fn recipe_for(id: u16, tier: u8) -> Option<&'static Recipe> {
    all_recipes()
        .filter(|r| r.result == id && r.amount > 0 && r.ingredients.iter().all(|i| i.exact != id))
        .min_by_key(|r| (!station_allows(tier, r), r.tier, r.ingredients.len()))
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
        let rock = best_rocks(z, None).first().map(|r| name(r.0))?;
        return Some(format!("minere {}", rock.to_lowercase()));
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
    gathered(id).map(str::to_owned)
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
fn gathered(_id: u16) -> Option<&'static str> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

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
}
