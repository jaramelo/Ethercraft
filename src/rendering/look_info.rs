//! "What am I looking at": the aimed block's name, the right tool, whether the
//! held tool gets a drop and how long it takes. Pure text; the HUD draws it.
use crate::tools::{self, Tool, ToolKind};

#[derive(Clone, Debug, PartialEq)]
pub struct LookInfo {
    pub name: String,
    pub tool_line: String,
    /// False when the held tool breaks the block but yields nothing.
    pub yields: bool,
    pub drop_line: String,
}

fn tool_name(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::Pick => "picareta",
        ToolKind::Shovel => "pá",
        ToolKind::Axe => "machado",
        ToolKind::Sword => "espada",
        ToolKind::Blaster => "blaster",
        ToolKind::Shield => "escudo",
    }
}

pub fn item_name(id: u16) -> String {
    crate::items::definition(id).map_or_else(|| format!("Bloco #{id}"), |d| d.name)
}

pub fn describe(block: u16, held: Option<Tool>) -> LookInfo {
    let kind = tools::best_tool_for(block);
    let level = tools::required_level(block);
    let tool_line = match (level, kind) {
        (0, _) => format!("Ferramenta: {}", tool_name(kind)),
        (n, _) => format!("Ferramenta: {} nível {n}+", tool_name(kind)),
    };
    // O peso entra aqui: no bolso padrão a conta de carregar é o limite real.
    let tool_line = format!("{tool_line} · {:.1} kg", crate::inventory::block_weight(block));
    let seconds = tools::mining_seconds(block, held);
    let (yields, drop_line) = if block == crate::rendering::building_blocks::SUSPICIOUS {
        (false, "Use o pincel: quebrar destrói o achado".to_owned())
    } else {
        match tools::loot(block, held) {
            Some(id) if id == block => (true, format!("Quebra em {seconds:.1} s")),
            Some(id) => (true, format!("Rende {} · {seconds:.1} s", item_name(id))),
            None => (false, "Ferramenta atual não rende nada".to_owned()),
        }
    };
    LookInfo { name: item_name(block), tool_line, yields, drop_line }
}

/// Museum display case: the tally of donated pieces rides in the drop line,
/// with the last piece and (when the hand holds one) the piece being offered.
pub fn describe_museum(
    block: u16,
    held: Option<Tool>,
    have: usize,
    total: usize,
    last: Option<u16>,
    offering: Option<u16>,
) -> LookInfo {
    let mut info = describe(block, held);
    if block == crate::rendering::building_blocks::DISPLAY_CASE {
        let name = |id: u16| item_name(id);
        let mut line = format!("Museu da Lázaro-09: {have}/{total}");
        if let Some(id) = last {
            line.push_str(&format!(" · última: {}", name(id)));
        }
        if let Some(id) = offering {
            line.push_str(&format!(" · doar: {}", name(id)));
        }
        info.drop_line = line;
        info.yields = true;
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ore_needs_a_pick_and_names_its_drop() {
        let bare = describe(crate::voxel::block::COAL_ORE, None);
        assert!(!bare.yields);
        assert!(bare.tool_line.contains("picareta nível 1"));
        let pick = Tool { kind: ToolKind::Pick, level: 1, speed: 2.0, durability: 100 };
        let mined = describe(crate::voxel::block::COAL_ORE, Some(pick));
        assert!(mined.yields, "{mined:?}");
        assert!(mined.drop_line.starts_with("Rende "), "{mined:?}");
    }

    #[test]
    fn suspicious_earth_points_to_the_brush() {
        let info = describe(crate::rendering::building_blocks::SUSPICIOUS, None);
        assert!(!info.yields);
        assert!(info.drop_line.contains("pincel"));
    }

    #[test]
    fn museum_case_shows_the_tally_last_piece_and_offering() {
        let case = crate::rendering::building_blocks::DISPLAY_CASE;
        let info = describe_museum(
            case,
            None,
            2,
            22,
            Some(crate::archaeology::SHERD),
            Some(crate::archaeology::COIN),
        );
        assert!(info.yields, "{info:?}");
        assert!(info.drop_line.contains("2/22"), "{info:?}");
        assert!(info.drop_line.contains("última"), "{info:?}");
        assert!(info.drop_line.contains("doar"), "{info:?}");
        // Other blocks keep their ordinary description.
        let ore = crate::voxel::block::COAL_ORE;
        assert_eq!(
            describe_museum(ore, None, 2, 22, None, None),
            describe(ore, None)
        );
    }
}
