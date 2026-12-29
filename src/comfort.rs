//! Camp comforts: rest far from home without moving the return point, fish
//! and feed the soil (`game::angling`).
use crate::crafting::{exact, Family, Recipe};

/// Sleeping bag: sleeps outdoors until dawn; reusable; keeps the bed spawn.
pub const SLEEPING_BAG: u16 = 963;

/// Recall flare: from underground, two still seconds lift you to the surface above.
pub const RECALL_FLARE: u16 = 964;

pub const ROD: u16 = 973;
pub const FISH: u16 = 974;
pub const GRILLED_FISH: u16 = 975;
pub const FERTILIZER: u16 = 976;
/// Tuning fork: strikes a note that hollow basalt answers.
pub const FORK: u16 = 977;
/// Modules of Vesper's synthetic body (see `game::scouting`).
pub const MODULE_SCOUTING: u16 = 978;
pub const MODULE_ANALYSIS: u16 = 979;
pub const MODULE_UPKEEP: u16 = 980;
pub const MODULE_SOCIAL: u16 = 981;

/// Ends an outbreak of a strain that is understood (see `game::plague`).
pub const BIOFUNGICIDE: u16 = 982;

/// Brings up a column of the ground and its history (see `game::strata`).
pub const CORE_DRILL: u16 = 983;

/// Follows the smell of living things (see `game::atlas`).
pub const BIO_COMPASS: u16 = 984;

/// Keeps cuttings of wild plants alive on the way to the ship and back (see
/// `game::memorial`).
pub const CUTTING_CASE: u16 = 985;

/// Reads rock, plants, insects, tissue, liquids and air (see `game::fieldlab`).
pub const PORTABLE_LAB: u16 = 986;

/// Takes a liquid of another world home, and what is in it then (see
/// `game::brine`).
pub const FLASK: u16 = 987;
pub const FLASK_METHANE: u16 = 988;
pub const FLASK_NITROGEN: u16 = 989;
pub const FLASK_AMMONIA: u16 = 990;
pub const FLASK_ACID: u16 = 991;
pub const FLASK_SULFUR: u16 = 992;

/// The full flask of a liquid; none where another vessel is needed.
pub fn flask_of(liquid: u16) -> Option<u16> {
    Some(match liquid {
        271 => FLASK_METHANE,
        272 => FLASK_NITROGEN,
        274 => FLASK_ACID,
        276 => FLASK_SULFUR,
        277 => FLASK_AMMONIA,
        _ => return None,
    })
}

pub const GOODS: [(u16, &str, &str); 22] = [
    (SLEEPING_BAG, "Saco de dormir", "Sobrevivência"),
    (RECALL_FLARE, "Sinalizador de retorno", "Sobrevivência"),
    (ROD, "Vara de pesca", "Ferramentas"),
    (FISH, "Peixe cru", "Comida"),
    (GRILLED_FISH, "Peixe grelhado", "Comida"),
    (FERTILIZER, "Adubo", "Agricultura"),
    (FORK, "Diapasão", "Ferramentas"),
    (MODULE_SCOUTING, "Módulo de exploração da Vesper", "Companheira"),
    (MODULE_ANALYSIS, "Módulo de análise da Vesper", "Companheira"),
    (MODULE_UPKEEP, "Módulo de manutenção da Vesper", "Companheira"),
    (MODULE_SOCIAL, "Módulo social da Vesper", "Companheira"),
    (BIOFUNGICIDE, "Biofungicida", "Agricultura"),
    (CORE_DRILL, "Sonda de testemunhos", "Ferramentas"),
    (BIO_COMPASS, "Bússola biológica", "Ferramentas"),
    (CUTTING_CASE, "Estojo de mudas", "Ferramentas"),
    (PORTABLE_LAB, "Laboratório portátil", "Ferramentas"),
    (FLASK, "Frasco amostrador", "Ferramentas"),
    (FLASK_METHANE, "Frasco de metano", "Recursos"),
    (FLASK_NITROGEN, "Frasco de nitrogênio", "Recursos"),
    (FLASK_AMMONIA, "Frasco de amônia", "Recursos"),
    (FLASK_ACID, "Frasco de ácido", "Recursos"),
    (FLASK_SULFUR, "Frasco de enxofre", "Recursos"),
];

pub fn is_comfort(id: u16) -> bool {
    matches!(id, SLEEPING_BAG | RECALL_FLARE | ROD..=FLASK_SULFUR)
}

pub fn family(id: u16) -> Option<Family> {
    is_comfort(id).then_some(if matches!(id, RECALL_FLARE | FORK..=MODULE_SOCIAL | CORE_DRILL | BIO_COMPASS | PORTABLE_LAB..=FLASK_SULFUR) { Family::Metal } else { Family::Organic })
}

pub fn recipes() -> &'static [Recipe] {
    static RECIPES: std::sync::OnceLock<Vec<Recipe>> = std::sync::OnceLock::new();
    RECIPES.get_or_init(|| {
        let bag = vec![exact(crate::tools::WOOL, 3), exact(crate::items::HARVEST_BASE, 2)];
        let flare = vec![exact(crate::tools::COAL_LUMP, 1), exact(crate::tools::COPPER_LUMP, 1), exact(crate::voxel::block::PLANKS, 1)];
        let fork = vec![exact(crate::tools::COPPER_LUMP, 3), exact(crate::voxel::block::PLANKS, 1)];
        let rod = vec![exact(crate::voxel::block::PLANKS, 1), exact(crate::items::HARVEST_BASE, 3)];
        // One common frame, and what gives each module its sense.
        let module = |id, own: [(u16, u16); 2]| {
            let mut parts = vec![exact(crate::fabrication::CIRCUIT_BOARD, 1), exact(crate::fabrication::ALUMINIUM_SHELL, 1)];
            parts.extend(own.map(|(id, n)| exact(id, n)));
            Recipe { result: id, amount: 1, tier: 1, ingredients: Box::leak(parts.into_boxed_slice()) }
        };
        let cure = vec![exact(FERTILIZER, 1), exact(crate::items::HARVEST_BASE, 4), exact(crate::voxel::block::GLASS, 1)];
        let nose = vec![exact(crate::fabrication::COPPER_COIL, 1), exact(crate::items::HARVEST_BASE, 3), exact(crate::voxel::block::GLASS, 1)];
        let drill = vec![exact(crate::tools::IRON_INGOT, 3), exact(crate::items::HARVEST_BASE + 3, 1), exact(crate::voxel::block::GLASS, 1)];
        let case = vec![exact(crate::voxel::block::PLANKS, 2), exact(crate::items::HARVEST_BASE, 2), exact(crate::voxel::block::GLASS, 1)];
        let lab = vec![exact(crate::fabrication::SPECTRO_SENSOR, 1), exact(crate::fabrication::CIRCUIT_BOARD, 1), exact(crate::voxel::block::GLASS, 2), exact(crate::tools::IRON_INGOT, 1)];
        let flask = vec![exact(crate::voxel::block::GLASS, 2), exact(crate::tools::IRON_INGOT, 1)];
        let feed = vec![exact(FLASK_AMMONIA, 1), exact(crate::items::HARVEST_BASE, 1)];
        vec![
            Recipe { result: FLASK, amount: 3, tier: 1, ingredients: Box::leak(flask.into_boxed_slice()) },
            Recipe { result: FERTILIZER, amount: 4, tier: 1, ingredients: Box::leak(feed.into_boxed_slice()) },
            Recipe { result: crate::fabrication::SULFURIC_ACID, amount: 1, tier: 1, ingredients: Box::leak(vec![exact(FLASK_ACID, 1)].into_boxed_slice()) },
            Recipe { result: crate::fabrication::el::S, amount: 2, tier: 1, ingredients: Box::leak(vec![exact(FLASK_SULFUR, 1)].into_boxed_slice()) },
            Recipe { result: PORTABLE_LAB, amount: 1, tier: 1, ingredients: Box::leak(lab.into_boxed_slice()) },
            Recipe { result: CUTTING_CASE, amount: 1, tier: 1, ingredients: Box::leak(case.into_boxed_slice()) },
            Recipe { result: BIO_COMPASS, amount: 1, tier: 1, ingredients: Box::leak(nose.into_boxed_slice()) },
            Recipe { result: CORE_DRILL, amount: 1, tier: 1, ingredients: Box::leak(drill.into_boxed_slice()) },
            Recipe { result: BIOFUNGICIDE, amount: 2, tier: 1, ingredients: Box::leak(cure.into_boxed_slice()) },
            module(MODULE_SCOUTING, [(FORK, 1), (crate::fabrication::COPPER_COIL, 2)]),
            module(MODULE_ANALYSIS, [(crate::fabrication::SPECTRO_SENSOR, 1), (crate::voxel::block::GLASS, 1)]),
            module(MODULE_UPKEEP, [(crate::fabrication::ELECTRIC_MOTOR, 1), (crate::fabrication::COPPER_COIL, 1)]),
            module(MODULE_SOCIAL, [(crate::tools::WOOL, 3), (crate::tools::HONEY, 1)]),
            Recipe { result: FORK, amount: 1, tier: 1, ingredients: Box::leak(fork.into_boxed_slice()) },
            Recipe { result: ROD, amount: 1, tier: 1, ingredients: Box::leak(rod.into_boxed_slice()) },
            Recipe { result: SLEEPING_BAG, amount: 1, tier: 1, ingredients: Box::leak(bag.into_boxed_slice()) },
            Recipe { result: RECALL_FLARE, amount: 1, tier: 1, ingredients: Box::leak(flare.into_boxed_slice()) },
        ]
    })
}
