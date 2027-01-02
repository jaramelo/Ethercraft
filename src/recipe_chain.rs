//! From "I want this" down to the ground: the tree of what is missing for an
//! item, where each part is made and where its raw material comes from.
use crate::{
    agent::planner::{smelt_inputs, Stock, Want},
    crafting::{all_recipes, Recipe},
    fabrication, tools,
};
use std::{collections::HashMap, sync::Mutex};

/// Recipes nest at most this deep; the longest real chain is shorter.
const DEPTH: usize = 12;

#[derive(Clone, Debug)]
pub enum How {
    Craft(&'static Recipe),
    Smelt,
    Gather(String),
}

#[derive(Clone, Debug)]
pub struct Node {
    /// 0 when any item of a family will do.
    pub id: u16,
    pub name: String,
    pub need: u32,
    pub have: u32,
    /// Batches still to make.
    pub batches: u32,
    pub how: How,
    pub parts: Vec<Node>,
}

impl Node {
    pub fn done(&self) -> bool {
        self.have >= self.need
    }

    /// The first thing to do: the deepest missing part with all it needs.
    pub fn next(&self) -> Option<&Node> {
        if self.done() {
            return None;
        }
        self.parts.iter().find_map(Node::next).or(Some(self))
    }

    /// Raw materials still to collect, summed.
    pub fn raw(&self, out: &mut Vec<(String, u32)>) {
        if self.done() {
            return;
        }
        if let How::Gather(_) = self.how {
            match out.iter_mut().find(|(name, _)| *name == self.name) {
                Some(entry) => entry.1 += self.need - self.have,
                None => out.push((self.name.clone(), self.need - self.have)),
            }
        }
        self.parts.iter().for_each(|p| p.raw(out));
    }

    /// What is left to do, to compare two ways of making the same thing.
    fn cost(&self) -> f64 {
        if self.done() {
            return 0.0;
        }
        match self.how {
            How::Gather(_) => f64::from(self.need - self.have),
            _ => 0.5 + self.parts.iter().map(Node::cost).sum::<f64>(),
        }
    }

    /// One line for the HUD.
    pub fn order(&self) -> String {
        let short = self.need.saturating_sub(self.have);
        match &self.how {
            How::Craft(r) => format!("fabrique {short}× {} · {}", self.name, fabrication::station_name(r.tier)),
            How::Smelt => format!("funda {short}× {} na fornalha", self.name),
            How::Gather(from) => format!("consiga {short}× {} · {from}", self.name),
        }
    }
}

/// Where a thing comes from when nobody makes it. `None`: it must be made.
fn source(id: u16, planet: u64) -> Option<String> {
    use crate::voxel::block;
    Some(match id {
        tools::COAL_LUMP => "minério de carvão".into(),
        tools::COPPER_LUMP => "minério de cobre".into(),
        tools::TIN_LUMP => "minério de estanho".into(),
        tools::IRON_LUMP => "minério de ferro".into(),
        tools::GOLD_LUMP => "minério de ouro, com picareta melhor".into(),
        tools::CRYSTAL => "veio de cristal, com picareta melhor".into(),
        tools::WOOL => "animais domesticados".into(),
        tools::HONEY | tools::WAX => "colmeias".into(),
        130 => "corte árvores".into(),
        400..=407 => "colete na superfície (F)".into(),
        crate::expedition_kit::CONTROLLER => "baús de ruínas".into(),
        block::CROP => "plantas alimentares".into(),
        _ if fabrication::element_of(id).is_some() => match richest(id, planet) {
            Some((name, share)) => format!("minere {name} ({:.0}% do que solta aqui)", share * 100.0),
            None => "raro neste planeta: procure outro mundo".into(),
        },
        _ => return crate::compendium::found_in(id),
    })
}

type Table = HashMap<u16, (String, f64)>;

/// The natural block that gives most of an element on this planet.
fn richest(element: u16, planet: u64) -> Option<(String, f64)> {
    static TABLE: Mutex<Option<(u64, Table)>> = Mutex::new(None);
    let mut slot = TABLE.lock().unwrap_or_else(|e| e.into_inner());
    if slot.as_ref().map_or(true, |(p, _)| *p != planet) {
        let mut table = Table::new();
        for block in (6..30).chain(278..300) {
            let Some(def) = crate::items::definition(block) else { continue };
            for (id, share) in fabrication::shares(block, planet) {
                if table.get(&id).map_or(true, |best| share > best.1) {
                    table.insert(id, (def.name.clone(), share));
                }
            }
        }
        *slot = Some((planet, table));
    }
    // Under one in two hundred, sending somebody there is a cruel joke.
    slot.as_ref()?.1.get(&element).filter(|(_, share)| *share > 0.005).cloned()
}

/// Everything needed to hold `count` of `target`, spending from `stock`.
pub fn chain(target: u16, count: u32, stock: &mut Stock, planet: u64) -> Node {
    item(target, count, stock, planet, &mut Vec::new())
}

fn item(target: u16, need: u32, stock: &mut Stock, planet: u64, path: &mut Vec<u16>) -> Node {
    let name = Want::Item(target).label();
    let have = stock.take(&Want::Item(target), need);
    let node = |how, batches, parts| Node { id: target, name: name.clone(), need, have, batches, how, parts };
    let natural = source(target, planet);
    if have == need || path.len() >= DEPTH || path.contains(&target) {
        return node(How::Gather(natural.unwrap_or_else(|| "achado, coleta ou troca".into())), 0, Vec::new());
    }
    let short = need - have;
    path.push(target);
    let mut best: Option<(f64, Node, Stock)> = natural.map(|from| {
        // Digging it up beats making it out of something rarer.
        (f64::from(short) * 0.5, node(How::Gather(from), 0, Vec::new()), stock.clone())
    });
    let mut offer = |found: Node, left: Stock| {
        let cost = found.cost();
        if best.as_ref().map_or(true, |b| cost < b.0) {
            best = Some((cost, found, left));
        }
    };
    for recipe in all_recipes().filter(|r| r.result == target && r.amount > 0) {
        let times = short.div_ceil(u32::from(recipe.amount));
        let mut left = stock.clone();
        let mut looped = false;
        let parts: Vec<Node> = recipe
            .ingredients
            .iter()
            .map(|i| {
                let n = u32::from(i.count) * times;
                if i.exact != 0 {
                    looped |= path.contains(&i.exact);
                    return item(i.exact, n, &mut left, planet, path);
                }
                let want = Want::Kind(*i);
                let have = left.take(&want, n);
                let name = if i.terrain { "pedra ou terra".into() } else { format!("{} (qualquer)", i.family.label()) };
                Node { id: 0, name, need: n, have, batches: 0, how: How::Gather("minere ou colete".into()), parts: Vec::new() }
            })
            .collect();
        // Made of itself: only worth it with the other piece at hand.
        if looped && parts.iter().any(|p| !p.done()) {
            continue;
        }
        offer(node(How::Craft(recipe), times, parts), left);
    }
    let inputs = smelted_from(target);
    if let Some(&input) = inputs.iter().find(|i| stock.count(&Want::Item(**i)) > 0).or(inputs.first()) {
        if !path.contains(&input) {
            let mut left = stock.clone();
            let parts = vec![item(input, short, &mut left, planet, path)];
            offer(node(How::Smelt, short, parts), left);
        }
    }
    path.pop();
    match best {
        Some((_, found, left)) => {
            *stock = left;
            found
        }
        None => node(How::Gather("achado, coleta ou troca".into()), 0, Vec::new()),
    }
}

/// `smelt_inputs` walks every id, so its answers are kept.
fn smelted_from(target: u16) -> Vec<u16> {
    static KNOWN: Mutex<Option<HashMap<u16, Vec<u16>>>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    known
        .get_or_insert_with(HashMap::new)
        .entry(target)
        .or_insert_with(|| if target == tools::WATER { vec![crate::items::HARVEST_BASE + 5] } else { smelt_inputs(target) })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::block;

    const PLANET: u64 = 0xA378_0100_0000_0042;

    fn stock(items: &[(u16, u32)]) -> Stock {
        let mut s = Stock::default();
        items.iter().for_each(|(id, n)| s.add(*id, *n));
        s
    }

    #[test]
    fn the_chain_goes_from_the_bench_to_the_tree() {
        let bench = chain(block::WORKBENCH, 1, &mut stock(&[]), PLANET);
        let first = bench.next().unwrap();
        assert!(matches!(first.how, How::Gather(_)) && first.id == 130, "{first:?}");
        // With the logs at hand, planks come next; with the planks, stone.
        assert_eq!(chain(block::WORKBENCH, 1, &mut stock(&[(130, 4)]), PLANET).next().unwrap().id, block::PLANKS);
        assert_eq!(chain(block::WORKBENCH, 1, &mut stock(&[(block::PLANKS, 4)]), PLANET).next().unwrap().id, 0);
        let ready = chain(block::WORKBENCH, 1, &mut stock(&[(block::PLANKS, 4), (1, 2)]), PLANET);
        assert_eq!(ready.next().unwrap().id, block::WORKBENCH);
        assert!(chain(block::WORKBENCH, 1, &mut stock(&[(block::WORKBENCH, 1)]), PLANET).next().is_none());
    }

    #[test]
    fn parts_are_not_counted_twice_and_ore_is_smelted() {
        // Two ingots in hand, six asked by the forge: four more are missing.
        let forge = chain(block::FORGE, 1, &mut stock(&[(fabrication::BENCH_FRAME, 2), (tools::IRON_INGOT, 2), (1, 4)]), PLANET);
        let mut raw = Vec::new();
        forge.raw(&mut raw);
        assert_eq!(raw, vec![(Want::Item(tools::IRON_LUMP).label(), 4)]);
        let water = chain(tools::WATER, 1, &mut stock(&[]), PLANET);
        assert!(matches!(water.how, How::Smelt) && !water.parts.is_empty());
    }

    #[test]
    fn every_recipe_has_a_chain_that_ends_and_answers_quickly() {
        let started = std::time::Instant::now();
        let results: std::collections::BTreeSet<u16> = all_recipes().map(|r| r.result).collect();
        for id in results {
            let mut left = chain(id, 1, &mut stock(&[]), PLANET);
            assert!(left.next().is_some_and(|n| !n.order().is_empty()), "{id}");
            left.have = left.need;
            assert!(left.next().is_none());
        }
        assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
    }
}
