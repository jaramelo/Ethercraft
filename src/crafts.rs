//! Artisan crafts: substances with an effect and a price (a crash after,
//! and a light dependency with regular use), toys, playable instruments and
//! the artefacts of each Diaspora clade. Made at the artisan bench.
use crate::{
    crafting::{any_of, exact, Family, Recipe},
    game::Game,
    simulation::villagers::Clade,
    tools,
};

pub const TEA: u16 = 934;
pub const COFFEE: u16 = 935;
pub const MEAD: u16 = 936;
pub const CHEW_LEAF: u16 = 937;
pub const SPORE_LIQUOR: u16 = 938;
pub const PIPE: u16 = 939;
pub const TOP: u16 = 940;
pub const DOLL: u16 = 941;
pub const BALL: u16 = 942;
pub const PUZZLE: u16 = 943;
pub const FLUTE: u16 = 944;
pub const DRUM: u16 = 945;
pub const LYRE: u16 = 946;
pub const AMULET: u16 = 947;
pub const MASK: u16 = 948;
pub const CLOCK: u16 = 949;
pub const CRYSTAL_WING: u16 = 950;
pub const TOTEM: u16 = 951;
/// Regional dishes, one per clade (Kobold, Goblin, Gnome, Fairy, Therian).
pub const FORGE_STEW: u16 = 952;
pub const CELLAR_BROTH: u16 = 953;
pub const HONEY_BREAD: u16 = 954;
pub const BERRY_TART: u16 = 955;
pub const SMOKED_MEAT: u16 = 956;

/// (id, name, category) for the item table.
pub const GOODS: [(u16, &str, &str); 23] = [
    (TEA, "Chá de ervas", "Comida"),
    (COFFEE, "Café de bagas tostadas", "Comida"),
    (MEAD, "Hidromel", "Comida"),
    (CHEW_LEAF, "Folha mascável", "Substâncias"),
    (SPORE_LIQUOR, "Licor de esporos", "Substâncias"),
    (PIPE, "Fumo de ervas", "Substâncias"),
    (TOP, "Pião", "Brinquedos"),
    (DOLL, "Boneca de pano", "Brinquedos"),
    (BALL, "Bola de couro", "Brinquedos"),
    (PUZZLE, "Cubo quebra-cabeça", "Brinquedos"),
    (FLUTE, "Flauta de osso", "Instrumentos"),
    (DRUM, "Tambor de couro", "Instrumentos"),
    (LYRE, "Lira de cobre", "Instrumentos"),
    (AMULET, "Amuleto de escamas (kobold)", "Artefatos"),
    (MASK, "Máscara de sucata (goblin)", "Artefatos"),
    (CLOCK, "Relógio de engrenagens (gnomo)", "Artefatos"),
    (CRYSTAL_WING, "Asa de cristal (fada)", "Artefatos"),
    (TOTEM, "Totem de presas (teriantropo)", "Artefatos"),
    (FORGE_STEW, "Ensopado de forja (kobold)", "Comida"),
    (CELLAR_BROTH, "Caldo de porão (goblin)", "Comida"),
    (HONEY_BREAD, "Pão de mel (gnomo)", "Comida"),
    (BERRY_TART, "Torta silvestre (fada)", "Comida"),
    (SMOKED_MEAT, "Carne defumada (teriantropo)", "Comida"),
];

pub fn is_craft(id: u16) -> bool {
    (TEA..=SMOKED_MEAT).contains(&id)
}

pub fn family(id: u16) -> Option<Family> {
    is_craft(id).then_some(match id {
        AMULET | MASK | CLOCK => Family::Alloy,
        _ => Family::Organic,
    })
}

/// Food value of the drinkable ones.
pub fn nutrition(id: u16) -> Option<f64> {
    match id {
        TEA => Some(8.0),
        COFFEE => Some(6.0),
        MEAD => Some(12.0),
        FORGE_STEW => Some(60.0),
        CELLAR_BROTH => Some(45.0),
        HONEY_BREAD => Some(50.0),
        BERRY_TART => Some(45.0),
        SMOKED_MEAT => Some(70.0),
        _ => None,
    }
}

/// The clade that values an artefact or a substance most.
pub fn favourite_of(id: u16) -> Option<Clade> {
    Some(match id {
        AMULET | COFFEE | FORGE_STEW => Clade::Kobold,
        MASK | MEAD | CELLAR_BROTH => Clade::Goblin,
        CLOCK | TEA | HONEY_BREAD => Clade::Gnome,
        CRYSTAL_WING | SPORE_LIQUOR | BERRY_TART => Clade::Fairy,
        TOTEM | CHEW_LEAF | SMOKED_MEAT => Clade::Therian,
        _ => return None,
    })
}

/// Everything made at the artisan bench (station `ARTISAN`).
pub fn recipes() -> &'static [Recipe] {
    static RECIPES: std::sync::OnceLock<Vec<Recipe>> = std::sync::OnceLock::new();
    RECIPES.get_or_init(|| {
        let tier = crate::fabrication::station::ARTISAN;
        let fiber = crate::items::HARVEST_BASE;
        let spores = crate::items::HARVEST_BASE + 2;
        let planks = crate::voxel::block::PLANKS;
        let bone = crate::voxel::block::OSSIFIED_BONE;
        let list: Vec<(u16, u16, Vec<crate::crafting::Ingredient>)> = vec![
            (TEA, 2, vec![any_of(Family::Organic, 2), exact(tools::WATER, 1)]),
            (COFFEE, 2, vec![exact(tools::FRUIT, 2), exact(tools::WATER, 1)]),
            (MEAD, 2, vec![exact(tools::HONEY, 2), exact(tools::WATER, 1)]),
            (CHEW_LEAF, 2, vec![exact(fiber, 3)]),
            (SPORE_LIQUOR, 1, vec![exact(spores, 2), exact(tools::WATER, 1)]),
            (PIPE, 3, vec![any_of(Family::Organic, 2), any_of(Family::Carbon, 1)]),
            (TOP, 1, vec![exact(planks, 1)]),
            (DOLL, 1, vec![any_of(Family::Organic, 2), exact(tools::WOOL, 1)]),
            (BALL, 1, vec![any_of(Family::Organic, 3)]),
            (PUZZLE, 1, vec![any_of(Family::Rock, 2), any_of(Family::Organic, 1)]),
            (FLUTE, 1, vec![exact(bone, 1)]),
            (DRUM, 1, vec![exact(planks, 3), any_of(Family::Organic, 2)]),
            (LYRE, 1, vec![exact(tools::COPPER_INGOT, 2), exact(planks, 1), any_of(Family::Organic, 1)]),
            (AMULET, 1, vec![any_of(Family::Rock, 2), exact(tools::GOLD_INGOT, 1)]),
            (MASK, 1, vec![exact(tools::IRON_INGOT, 2), any_of(Family::Metal, 2)]),
            (CLOCK, 1, vec![exact(tools::COPPER_INGOT, 2), exact(tools::BRONZE_INGOT, 1)]),
            (CRYSTAL_WING, 1, vec![exact(tools::CRYSTAL, 1), exact(crate::voxel::block::GLASS, 2)]),
            (TOTEM, 1, vec![exact(bone, 2), exact(planks, 2)]),
        ];
        // Regional cooking needs no bench: anyone can cook a clade's dish.
        let kitchen: Vec<(u16, u16, Vec<crate::crafting::Ingredient>)> = vec![
            (FORGE_STEW, 1, vec![exact(tools::COOKED_MEAT, 1), exact(tools::MUSHROOM, 1), exact(tools::WATER, 1)]),
            (CELLAR_BROTH, 1, vec![exact(tools::MUSHROOM, 2), exact(tools::MILK, 1)]),
            (HONEY_BREAD, 2, vec![exact(crate::cuisine::BREAD, 1), exact(tools::HONEY, 1)]),
            (BERRY_TART, 1, vec![exact(crate::cuisine::PRODUCE_FIRST + 2, 1), exact(crate::cuisine::PRODUCE_FIRST + 3, 1), exact(tools::HONEY, 1)]),
            (SMOKED_MEAT, 1, vec![exact(tools::COOKED_MEAT, 2), any_of(Family::Carbon, 1)]),
        ];
        list.into_iter()
            .map(|(result, amount, parts)| (result, amount, tier, parts))
            .chain(kitchen.into_iter().map(|(result, amount, parts)| (result, amount, 1, parts)))
            .map(|(result, amount, tier, parts)| Recipe { result, amount, tier, ingredients: Box::leak(parts.into_boxed_slice()) })
            .collect()
    })
}

/// A substance: (effect slot or None for calm, effect seconds, calm seconds,
/// crash seconds afterwards, craving added).
fn substance(id: u16) -> Option<(Option<usize>, f64, f64, f64, f64)> {
    Some(match id {
        TEA => (None, 0.0, 180.0, 0.0, 0.0),
        COFFEE => (Some(0), 120.0, 0.0, 90.0, 1.0),
        MEAD => (None, 0.0, 120.0, 150.0, 1.0),
        CHEW_LEAF => (Some(1), 120.0, 0.0, 90.0, 1.5),
        SPORE_LIQUOR => (Some(2), 150.0, 0.0, 120.0, 1.0),
        PIPE => (None, 0.0, 240.0, 0.0, 1.0),
        _ => return None,
    })
}

/// Using a craft from the hand. Returns true when it was handled.
pub fn use_item(game: &mut Game, id: u16) -> bool {
    if let Some((slot, seconds, calm, crash, craving)) = substance(id) {
        if !game.inventory.consume_selected() {
            return false;
        }
        if let Some(slot) = slot {
            game.progress.effects[slot] = game.progress.effects[slot].max(seconds);
        }
        game.progress.calm = game.progress.calm.max(calm);
        game.progress.crash_queue += crash;
        game.progress.craving += craving;
        if let Some(food) = nutrition(id) {
            game.hunger = (game.hunger + food).min(100.0);
        }
        if id == MEAD {
            game.health = (game.health + 15.0).min(100.0);
        }
        if id == PIPE {
            game.environment.oxygen = (game.environment.oxygen - 8.0).max(0.0);
        }
        game.sounds.push(crate::audio::Sfx::Eat);
        let line = match id {
            TEA => "Chá. Quente, sem pressa. Acho que é a primeira coisa calma que a gente faz desde que acordou.",
            COFFEE => "Isso vai te deixar mais rápido um tempo. Depois cobra, tá? Sempre cobra.",
            MEAD => "Hidromel... cheira a flor. Vai com calma, que amanhã a cabeça reclama.",
            CHEW_LEAF => "Essa folha deixa a mão firme pra minerar. Mas eu não gosto de como você fica depois.",
            SPORE_LIQUOR => "Licor de esporos. Os clados usam contra veneno. O gosto, pelo cheiro, deve ser horrível.",
            _ => "Fumar dentro do traje gasta oxigênio, sabia? Mas tudo bem, eu não sou sua mãe. Acho.",
        };
        game.vesper.announce("substance", crate::vesper::Mood::Info, line);
        if game.progress.craving >= 3.0 {
            game.vesper.announce(
                "craving",
                crate::vesper::Mood::Warn,
                "Você está usando isso toda hora. Quando passa o efeito você fica cansado e inquieto... talvez dar um tempo?",
            );
        }
        return true;
    }
    match id {
        TOP | DOLL | BALL | PUZZLE => {
            let bit = 1 << (id - TOP);
            if game.progress.toys & bit == 0 {
                game.progress.toys |= bit;
                game.progress.xp += 5;
            }
            let line = match id {
                TOP => "Ele gira mais do que eu esperava. É bobo, mas eu gostei.",
                DOLL => "Uma bonequinha... Será que alguém fazia isso na Terra pros filhos? Provavelmente.",
                BALL => "Joga pra mim! Ah, não, eu não pego nada, sou uma morcega. Joga mesmo assim.",
                _ => "Você vai resolver isso antes ou depois de achar a Terra? Pergunto por curiosidade.",
            };
            game.vesper.announce("toy", crate::vesper::Mood::Info, line);
            game.sounds.push(crate::audio::Sfx::Click);
            true
        }
        FLUTE | DRUM | LYRE => {
            // Each use plays the next note of a short pentatonic tune.
            const TUNE: [u8; 12] = [0, 2, 4, 7, 9, 7, 4, 2, 4, 7, 12, 9];
            let instrument = (id - FLUTE) as u8;
            let note = TUNE[game.progress.melody as usize % TUNE.len()];
            game.progress.melody = game.progress.melody.wrapping_add(1);
            game.sounds.push(crate::audio::Sfx::Note(instrument, note));
            if game.progress.melody == 1 {
                game.vesper.announce("music", crate::vesper::Mood::Info, "Música! Toca de novo, cada vez sai a próxima nota.");
            }
            true
        }
        _ => false,
    }
}

/// The regional dish of a clade.
pub fn regional_dish(clade: Clade) -> u16 {
    match clade {
        Clade::Kobold => FORGE_STEW,
        Clade::Goblin => CELLAR_BROTH,
        Clade::Gnome => HONEY_BREAD,
        Clade::Fairy => BERRY_TART,
        Clade::Therian => SMOKED_MEAT,
    }
}

/// Extra items a villager gives for a craft of their own culture.
pub fn trade_bonus(clade: Clade, offered: u16) -> u16 {
    match favourite_of(offered) {
        Some(c) if c == clade => 2,
        _ if is_craft(offered) => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_craft_is_an_item_with_a_recipe() {
        for (id, _, _) in GOODS {
            assert!(is_craft(id));
            assert!(crate::items::definition(id).is_some(), "{id}");
            assert!(recipes().iter().any(|r| r.result == id), "{id}");
        }
    }

    #[test]
    fn each_clade_has_its_own_dish_and_favours_it() {
        let clades = [Clade::Kobold, Clade::Goblin, Clade::Gnome, Clade::Fairy, Clade::Therian];
        let dishes: std::collections::HashSet<u16> = clades.iter().map(|c| regional_dish(*c)).collect();
        assert_eq!(dishes.len(), 5);
        for c in clades {
            let dish = regional_dish(c);
            assert!(nutrition(dish).unwrap() > 0.0);
            assert_eq!(trade_bonus(c, dish), 2);
            let recipe = recipes().iter().find(|r| r.result == dish).unwrap();
            assert_eq!(recipe.tier, 1);
        }
        assert_eq!(trade_bonus(Clade::Gnome, FORGE_STEW), 1);
        assert_eq!(trade_bonus(Clade::Gnome, crate::tools::IRON_INGOT), 0);
    }
}
