//! Archaeology: suspicious earth in the ruin floors is cleared with a brush,
//! a few strokes at a time, and yields a find. Finds, relics, codices and the
//! clade artefacts can be donated to a display case: the museum of the
//! Lázaro-09.
use crate::crafting::{any_of, exact, Family, Recipe};

pub const BRUSH: u16 = 957;
pub const SHERD: u16 = 958;
pub const COIN: u16 = 959;
pub const FIGURINE: u16 = 960;
pub const FOSSIL: u16 = 961;
pub const SEAL: u16 = 962;

/// Brush strokes needed to clear one suspicious block.
pub const STROKES: u8 = 4;

/// (id, name, category) for the item table.
pub const GOODS: [(u16, &str, &str); 6] = [
    (BRUSH, "Pincel de arqueólogo", "Ferramentas"),
    (SHERD, "Caco de cerâmica pintada", "Achados"),
    (COIN, "Moeda da Diáspora", "Achados"),
    (FIGURINE, "Estatueta de pedra", "Achados"),
    (FOSSIL, "Fóssil de concha terrestre", "Achados"),
    (SEAL, "Selo cilíndrico", "Achados"),
];

pub fn is_archaeology(id: u16) -> bool {
    (BRUSH..=SEAL).contains(&id)
}

pub fn family(id: u16) -> Option<Family> {
    is_archaeology(id).then_some(match id {
        BRUSH => Family::Organic,
        COIN => Family::Alloy,
        _ => Family::Rock,
    })
}

pub fn recipes() -> &'static [Recipe] {
    static RECIPES: std::sync::OnceLock<Vec<Recipe>> = std::sync::OnceLock::new();
    RECIPES.get_or_init(|| {
        let parts = vec![exact(crate::voxel::block::PLANKS, 1), any_of(Family::Organic, 2)];
        vec![Recipe { result: BRUSH, amount: 1, tier: 1, ingredients: Box::leak(parts.into_boxed_slice()) }]
    })
}

/// What a cleared suspicious block gives, from a spatial hash.
pub fn find(hash: u64) -> u16 {
    match hash % 20 {
        0..=7 => SHERD,
        8..=11 => COIN,
        12..=14 => FIGURINE,
        15..=16 => FOSSIL,
        17..=18 => SEAL,
        _ => crate::codices::relic_for_hash(hash >> 8),
    }
}

/// Every piece the museum can show: finds, relics, codices, clade artefacts.
pub fn museum_pieces() -> Vec<u16> {
    let mut out: Vec<u16> = (SHERD..=SEAL).collect();
    out.extend([
        crate::codices::RELIC_TUBAL_BLADE,
        crate::codices::RELIC_GOPHER_TABLET,
        crate::codices::RELIC_ENOCH_ASTROLABE,
        crate::codices::RELIC_MANNA_AMPHORA,
    ]);
    out.extend(crate::codices::CODICES.iter().map(|c| c.id));
    out.extend(crate::crafts::AMULET..=crate::crafts::TOTEM);
    out
}

pub fn is_museum_piece(id: u16) -> bool {
    museum_pieces().contains(&id)
}

/// Display-case code of a donated piece: its 1-based catalog position, 0 for
/// anything not in the museum. Codes ride in a voxel's `state_data`, so the
/// case itself remembers what it shows.
pub fn piece_code(id: u16) -> u8 {
    museum_pieces()
        .iter()
        .position(|p| *p == id)
        .map_or(0, |i| (i + 1) as u8)
}

/// The piece a display-case code stands for; `None` for an empty case.
pub fn piece_at(code: u8) -> Option<u16> {
    code
        .checked_sub(1)
        .and_then(|i| museum_pieces().get(usize::from(i)).copied())
}

/// What Vesper says about a find.
pub fn find_line(id: u16) -> &'static str {
    match id {
        SHERD => "Um caco pintado. Alguém fez esse pote à mão, e alguém comeu nele. Gente de verdade morou aqui.",
        COIN => "Uma moeda! Tem um rosto gasto e uma nave. Era dinheiro de quem saiu da Terra.",
        FIGURINE => "Uma estatueta... parece um bichinho. Será que era brinquedo ou era sagrado? Talvez os dois.",
        FOSSIL => "Concha fossilizada. Isso é bicho da Terra, trazido nas arcas. Até os mares vieram junto.",
        SEAL => "Um selo cilíndrico: rola no barro e deixa um desenho. Assinatura de alguém que morreu faz séculos.",
        _ => "Uma relíquia inteira embaixo da terra! Cuidado com isso, é coisa de antes do Dilúvio.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_are_items_and_museum_pieces() {
        for (id, _, _) in GOODS {
            assert!(crate::items::definition(id).is_some(), "{id}");
        }
        let mut seen = std::collections::HashSet::new();
        for h in 0..400_u64 {
            let id = find(h * 0x9E37_79B9);
            assert!(is_museum_piece(id), "{id}");
            seen.insert(id);
        }
        assert!(seen.len() >= 6, "the find table is varied");
        assert!(!is_museum_piece(BRUSH));
        let pieces = museum_pieces();
        let unique: std::collections::HashSet<_> = pieces.iter().collect();
        assert_eq!(unique.len(), pieces.len());
        assert!(recipes().iter().any(|r| r.result == BRUSH));
    }

    #[test]
    fn display_codes_round_trip_and_fit_a_voxel_byte() {
        let pieces = museum_pieces();
        assert!(pieces.len() < usize::from(u8::MAX));
        let codes: std::collections::HashSet<u8> = pieces.iter().map(|id| piece_code(*id)).collect();
        assert_eq!(codes.len(), pieces.len(), "codes are unique");
        assert!(!codes.contains(&0));
        for &id in &pieces {
            assert_eq!(piece_at(piece_code(id)), Some(id));
        }
        assert_eq!(piece_code(BRUSH), 0);
        assert_eq!(piece_at(0), None);
        assert!(pieces.len() as u32 <= crate::rendering::building_blocks::DISPLAY_VARIANTS);
    }
}
