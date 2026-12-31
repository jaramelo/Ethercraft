//! What to know before going down to a world: its dangers against the suit
//! that is worn, what is worth bringing back and what to take along. Pure:
//! reads the planet and the backpack, changes nothing.
use crate::{equipment, fabrication, inventory::Inventory, tools, universe::planet::Planet};

pub struct Danger {
    pub name: &'static str,
    pub level: u8,
    /// Of what is worn now.
    pub cover: u8,
}

impl Danger {
    pub fn covered(&self) -> bool {
        self.cover >= self.level
    }
}

pub struct Item {
    pub what: String,
    pub why: &'static str,
    pub have: bool,
}

pub struct Sheet {
    pub dangers: Vec<Danger>,
    /// Elements that the rock here holds more of than an ordinary world's:
    /// (name, times richer, the best rock).
    pub rich: Vec<(String, f64, String)>,
    pub pack: Vec<Item>,
    pub reasons: Vec<&'static str>,
}

/// Elements that recipes ask for and that common rock is poor in.
const SOUGHT: [u8; 18] = [3, 5, 22, 23, 24, 27, 28, 29, 41, 42, 47, 50, 60, 74, 78, 79, 90, 92];
/// Rocks found in nearly every world.
const COMMON: [u16; 4] = [1, crate::universe::geology::GRANITE, crate::universe::geology::SANDSTONE, crate::universe::geology::PERIDOTITE];

/// The richest ground for `z` among common rock and the lands that make this
/// class of world what it is: (block, share).
fn best(z: u8, seed: u64) -> Option<(u16, f64)> {
    let item = fabrication::element_item(z)?;
    let own = crate::universe::planet_class::class_of(seed).biomes;
    COMMON.iter().chain(own).filter_map(|b| Some((*b, fabrication::share(*b, item, seed)?))).max_by(|a, b| a.1.total_cmp(&b.1))
}

/// Middle of what ordinary worlds hold, so that "rich" has a meaning.
fn ordinary(z: u8) -> f64 {
    static USUAL: std::sync::OnceLock<Vec<f64>> = std::sync::OnceLock::new();
    let usual = USUAL.get_or_init(|| {
        SOUGHT
            .iter()
            .map(|z| {
                let mut all: Vec<f64> = (0..61).map(|k| best(*z, crate::core::seed::mix64(0xA378 ^ k)).map_or(0.0, |r| r.1)).collect();
                all.sort_by(f64::total_cmp);
                all[all.len() / 2]
            })
            .collect()
    });
    SOUGHT.iter().position(|s| *s == z).map_or(0.0, |i| usual[i])
}

pub fn dangers(planet: &Planet, suit: &[u16; equipment::SUIT_SLOTS]) -> Vec<Danger> {
    let cover = equipment::protection(suit);
    let mut out: Vec<Danger> = crate::simulation::environment::planet_hazards(planet)
        .into_iter()
        .enumerate()
        .filter(|(_, level)| *level > 0)
        .map(|(i, level)| Danger { name: equipment::HAZARDS[i], level, cover: cover[i] })
        .collect();
    // What the suit does not hold comes first, then the worst.
    out.sort_by_key(|d| (d.covered(), std::cmp::Reverse(d.level)));
    out
}

pub fn rich(seed: u64) -> Vec<(String, f64, String)> {
    // The panel asks every frame about the same world.
    thread_local!(static LAST: std::cell::RefCell<Option<(u64, Vec<(String, f64, String)>)>> = const { std::cell::RefCell::new(None) });
    LAST.with_borrow_mut(|last| match last {
        Some((of, found)) if *of == seed => found.clone(),
        _ => last.insert((seed, find_rich(seed))).1.clone(),
    })
}

fn find_rich(seed: u64) -> Vec<(String, f64, String)> {
    let mut out: Vec<(String, f64, String)> = SOUGHT
        .iter()
        .filter_map(|z| {
            let ((rock, share), usual) = (best(*z, seed)?, ordinary(*z));
            let times = share / usual.max(1e-9);
            (times >= 1.25 && share >= 0.004).then(|| {
                let of = crate::items::definition(rock).map_or_else(String::new, |d| d.name.to_lowercase());
                (fabrication::element_name(fabrication::element_item(*z).unwrap_or(0)).unwrap_or_default(), times, of)
            })
        })
        .collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out.truncate(4);
    out
}

pub fn sheet(planet: &Planet, inv: &Inventory, visited: bool, ruin_read: bool) -> Sheet {
    let dangers = dangers(planet, &inv.suit);
    let count = |id: u16| inv.slots.iter().filter(|s| s.id == id).map(|s| u32::from(s.count)).sum::<u32>();
    let mut pack = Vec::new();
    let mut take = |what: &str, why, have| pack.push(Item { what: what.into(), why, have });
    let worst = dangers.iter().map(|d| d.level).max().unwrap_or(0);
    if let Some(open) = dangers.iter().find(|d| !d.covered()) {
        let mark = open.level.min(5);
        take(&format!("Traje Mark {}", ["0", "I", "II", "III", "IV", "V"][usize::from(mark)]), "o atual não segura tudo; sem ele, desça só por pouco tempo", false);
    }
    let food: u32 = inv.slots.iter().filter(|s| s.count > 0 && tools::nutrition(s.id).is_some()).map(|s| u32::from(s.count)).sum();
    take("Comida para o dia", if crate::universe::ecology::biosphere(planet.seed) { "há vida, mas nem tudo se come" } else { "nada cresce ali" }, food >= 4);
    take("Picareta", "sem ela não se tira rocha", inv.slots.iter().any(|s| s.count > 0 && tools::tool(s.id).is_some_and(|t| t.kind == tools::ToolKind::Pick)));
    if worst >= 2 {
        take("Blocos para um abrigo", "portas e paredes seguram o ar e o clima", inv.slots.iter().filter(|s| s.id > 0 && s.id < 300).map(|s| u32::from(s.count)).sum::<u32>() >= 40);
    }
    take("Lâmpadas", "noite e cavernas", count(crate::voxel::block::LAMP_ID) >= 4);
    let mut reasons = Vec::new();
    if planet.landable() && !ruin_read {
        reasons.push("sinal de ruínas ainda sem resposta");
    }
    if crate::universe::ecology::biosphere(planet.seed) {
        reasons.push("biosfera para catalogar");
    }
    if crate::universe::formation::is_flesh_world(planet.seed) {
        reasons.push("mundo de carne: tecido e osso que não existem noutro lugar");
    }
    if crate::universe::planet_class::class_of(planet.seed).biomes.contains(&fabrication::ELECTRUM_RIDGE) {
        reasons.push("cristas de electrum: o caminho curto da Refinaria para irídio, ósmio e ródio");
    }
    if !visited {
        reasons.push("mundo ainda não pisado");
    }
    Sheet { dangers, rich: rich(planet.seed), pack, reasons }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worlds() -> impl Iterator<Item = Planet> {
        (0..60u64).map(|s| Planet::generate(crate::core::seed::mix64(s), 0))
    }

    /// The table of `docs/audits/classes_e_recursos.md`: worlds as players meet them.
    #[test]
    #[ignore = "report, not a check"]
    fn class_table() {
        use crate::universe::{ecology, planet_class, star_system::StarSystem};
        let mut classes: std::collections::BTreeMap<u8, Vec<Planet>> = Default::default();
        for s in 0..700u64 {
            for p in StarSystem::generate_version(crate::core::seed::mix64(s ^ 0xC1A5), 21, s % 3 == 0).planets {
                classes.entry(p.class().id).or_default().push(p);
            }
        }
        for (id, worlds) in &classes {
            let n = worlds.len();
            let hazards: Vec<[u8; 5]> = worlds.iter().map(crate::simulation::environment::planet_hazards).collect();
            let named: Vec<String> = (0..5)
                .filter_map(|k| {
                    let (lo, hi) = (hazards.iter().map(|h| h[k]).min()?, hazards.iter().map(|h| h[k]).max()?);
                    (hi > 0).then(|| if lo == hi { format!("{} {hi}", equipment::HAZARDS[k]) } else { format!("{} {lo} a {hi}", equipment::HAZARDS[k]) })
                })
                .collect();
            let mut goods: std::collections::BTreeMap<String, usize> = Default::default();
            for p in worlds.iter().take(40) {
                for (e, ..) in rich(p.seed) {
                    *goods.entry(e).or_default() += 1;
                }
            }
            let mut goods: Vec<_> = goods.into_iter().filter(|g| g.1 * 3 >= n.min(40)).collect();
            goods.sort_by_key(|g| std::cmp::Reverse(g.1));
            let sea = planet_class::sea_of(*id).map_or("", |(liquid, _)| crate::universe::liquid::get(liquid).map_or("", |l| l.name));
            println!(
                "| {id} | {} | {n} | {} | {} | {sea} | {:.0}% |",
                worlds[0].class().name,
                if named.is_empty() { "nenhum".into() } else { named.join(", ") },
                if goods.is_empty() { "o comum".into() } else { goods.iter().map(|g| g.0.clone()).collect::<Vec<_>>().join(", ") },
                100.0 * worlds.iter().filter(|p| ecology::biosphere(p.seed)).count() as f64 / n as f64,
            );
        }
        println!("{} classes in play", classes.len());
    }

    #[test]
    fn worlds_differ_in_what_they_offer() {
        let (mut some, mut kinds) = (0, std::collections::HashSet::new());
        for p in worlds() {
            let r = rich(p.seed);
            assert_eq!(r, rich(p.seed), "the same world says the same");
            some += usize::from(!r.is_empty());
            kinds.extend(r.into_iter().map(|x| x.0));
        }
        println!("{some} of 60 worlds rich in something: {kinds:?}");
        assert!(some > 20 && some < 60 && kinds.len() >= 5, "{some}: {kinds:?}");
    }

    #[test]
    fn the_worst_uncovered_danger_comes_first_and_the_suit_changes_it() {
        let p = worlds().find(|p| crate::simulation::environment::planet_hazards(p).iter().any(|h| *h >= 3)).expect("a harsh world");
        let bare = dangers(&p, &Default::default());
        assert!(!bare[0].covered() && bare.windows(2).all(|w| (w[0].covered(), 9 - w[0].level) <= (w[1].covered(), 9 - w[1].level)));
        let mut suit = [0; equipment::SUIT_SLOTS];
        suit[1] = equipment::MARK_BASE + 5;
        assert!(dangers(&p, &suit).iter().all(Danger::covered));
        let mut inv = Inventory { slots: [Default::default(); 117], ..Inventory::default() };
        assert!(sheet(&p, &inv, false, false).pack.iter().any(|i| i.what.starts_with("Traje") && !i.have));
        inv.suit = suit;
        assert!(!sheet(&p, &inv, false, false).pack.iter().any(|i| i.what.starts_with("Traje")));
    }
}
