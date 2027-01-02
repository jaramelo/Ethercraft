//! How each tool and weapon is held: the family that gives it a shape and a
//! motion, and for the guns their magazine, kick, sights and what they throw.
use crate::tools::{tool, ToolKind, BLASTER};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Make {
    Item,
    Pick,
    Axe,
    Shovel,
    Mattock,
    Drill,
    Saw,
    Cutter,
    Sword,
    Knife,
    Spear,
    Maul,
    Baton,
    Shield,
    Pistol,
    Revolver,
    Rifle,
    Carbine,
    Sniper,
    Shotgun,
    Bow,
    Crossbow,
    Launcher,
    Flamer,
    Ray,
    RayRifle,
    Cannon,
    Bomb,
}

/// What a shot does to the blocks it reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Nothing,
    Ignite,
    Douse,
    Bore,
}

#[derive(Clone, Copy, Debug)]
pub struct Gun {
    pub shots: u16,
    pub reload: f64,
    /// 0..=1: how hard it jumps in the hands.
    pub kick: f64,
    pub zoom: f64,
    /// Speed (m/s) and share of the gravity; `None` for what hits at once.
    pub flies: Option<(f64, f64)>,
    pub does: Does,
}

fn code(id: u16) -> &'static str {
    crate::compendium::get(id).map_or("", |i| i.code)
}

type Row = (&'static str, Make, u16, f64, f64, f64, Option<(f64, f64)>, Does);
const fn row(code: &'static str, make: Make, shots: u16, reload: f64, kick: f64, zoom: f64, flies: Option<(f64, f64)>, does: Does) -> Row {
    (code, make, shots, reload, kick, zoom, flies, does)
}

const GUNS: [Row; 29] = {
    use {Does::*, Make::*};
    [
        row("ARM-004", Bow, 1, 0.5, 0.15, 1.2, Some((55.0, 1.0)), Nothing),
        row("ARM-005", Crossbow, 1, 1.5, 0.3, 1.4, Some((65.0, 1.0)), Nothing),
        row("ARM-006", Pistol, 12, 1.2, 0.35, 1.2, None, Nothing),
        row("ARM-007", Revolver, 6, 1.8, 0.6, 1.2, None, Nothing),
        row("ARM-008", Rifle, 5, 2.0, 0.7, 1.8, None, Nothing),
        row("ARM-009", Carbine, 30, 1.8, 0.16, 1.4, None, Nothing),
        row("ARM-010", Sniper, 5, 2.4, 1.0, 5.0, None, Nothing),
        row("ARM-011", Shotgun, 6, 2.2, 0.9, 1.15, None, Nothing),
        row("ARM-012", Launcher, 4, 1.6, 0.2, 1.4, Some((45.0, 0.6)), Nothing),
        row("ARM-013", Ray, 8, 1.4, 0.2, 1.15, None, Nothing),
        row("ARM-015", Flamer, 60, 2.5, 0.05, 1.1, None, Ignite),
        row("ARM-016", Flamer, 40, 2.5, 0.05, 1.1, None, Douse),
        row("ARM-017", RayRifle, 5, 2.0, 0.3, 1.3, None, Nothing),
        row("ARM-018", Launcher, 5, 2.0, 0.4, 1.2, None, Nothing),
        row("ARM-019", Ray, 10, 1.6, 0.3, 1.2, Some((60.0, 0.0)), Nothing),
        row("ARM-020", RayRifle, 12, 2.0, 0.35, 1.6, Some((85.0, 0.0)), Nothing),
        row("ARM-021", RayRifle, 3, 2.4, 1.0, 2.2, None, Nothing),
        row("ARM-022", Crossbow, 6, 1.6, 0.3, 1.5, Some((90.0, 0.6)), Nothing),
        row("ARM-023", Cannon, 3, 3.0, 1.0, 1.1, None, Bore),
        row("ARM-024", Launcher, 1, 1.6, 0.4, 1.15, Some((28.0, 1.0)), Nothing),
        row("ARM-025", Launcher, 6, 2.0, 0.3, 1.1, Some((26.0, 1.0)), Douse),
        row("ARM-036", Launcher, 1, 1.5, 0.6, 1.3, Some((45.0, 1.0)), Nothing),
        row("ARM-042", Pistol, 1, 1.2, 0.5, 1.15, Some((40.0, 0.4)), Nothing),
        row("ARM-043", Launcher, 1, 1.5, 0.4, 1.2, Some((40.0, 0.6)), Nothing),
        row("ARM-044", Sniper, 3, 2.0, 0.3, 3.0, Some((110.0, 0.3)), Nothing),
        row("ARM-045", Launcher, 1, 1.4, 0.4, 1.15, Some((50.0, 0.4)), Nothing),
        row("ARM-046", Flamer, 4, 2.0, 0.3, 1.1, Some((22.0, 1.0)), Douse),
        row("ARM-047", Launcher, 4, 1.8, 0.3, 1.1, Some((30.0, 1.0)), Nothing),
        row("ARM-050", Launcher, 1, 1.6, 0.4, 1.15, Some((24.0, 0.3)), Nothing),
    ]
};

fn known(id: u16) -> (Make, Option<Gun>) {
    if id == BLASTER {
        return (Make::Ray, Some(Gun { shots: 12, reload: 1.4, kick: 0.3, zoom: 1.25, flies: None, does: Does::Nothing }));
    }
    if id == crate::arsenal::LAUNCHER {
        return (Make::Launcher, Some(Gun { shots: 4, reload: 2.4, kick: 0.9, zoom: 1.6, flies: Some((46.0, 0.04)), does: Does::Nothing }));
    }
    let code = code(id);
    if let Some((_, make, shots, reload, kick, zoom, flies, does)) = GUNS.iter().find(|g| g.0 == code).copied() {
        return (make, Some(Gun { shots, reload, kick, zoom, flies, does }));
    }
    let make = match code {
        "FER-004" | "FER-014" => Make::Mattock,
        "FER-005" | "FER-006" | "FER-007" | "FER-008" => Make::Drill,
        "FER-011" | "FER-012" => Make::Cutter,
        "FER-013" | "FER-024" => Make::Saw,
        "FER-029" => Make::Launcher,
        "FER-027" | "ARM-003" => Make::Spear,
        "ARM-001" => Make::Knife,
        "ARM-014" => Make::Baton,
        "ARM-038" => Make::Maul,
        _ if thrown(id).is_some() => Make::Bomb,
        _ if crate::arsenal::charge_of(id).is_some() || crate::arsenal::gas_of(id).is_some() => Make::Bomb,
        _ if crate::tools::is_spear(id) => Make::Spear,
        _ => match tool(id).map(|t| t.kind) {
            Some(ToolKind::Pick) => Make::Pick,
            Some(ToolKind::Axe) => Make::Axe,
            Some(ToolKind::Shovel) => Make::Shovel,
            Some(ToolKind::Sword) => Make::Sword,
            Some(ToolKind::Shield) => Make::Shield,
            Some(ToolKind::Blaster) => Make::Ray,
            None => Make::Item,
        },
    };
    (make, None)
}

fn cached(id: u16) -> (Make, Option<Gun>) {
    thread_local!(static KNOWN: std::cell::RefCell<HashMap<u16, (Make, Option<Gun>)>> = Default::default());
    KNOWN.with(|k| *k.borrow_mut().entry(id).or_insert_with(|| known(id)))
}

pub fn make(id: u16) -> Make {
    cached(id).0
}

pub fn gun(id: u16) -> Option<Gun> {
    cached(id).1
}

/// Damage and effects of something thrown by hand.
pub fn thrown(id: u16) -> Option<(f64, f64, &'static crate::compendium::Stats)> {
    use crate::compendium::Effect;
    crate::compendium::effects(id).iter().find_map(|e| if let Effect::Throw { damage, range, hit } = e { Some((*damage, *range, hit)) } else { None })
}

/// Held with both hands.
pub fn both_hands(make: Make) -> bool {
    use Make::*;
    matches!(make, Rifle | Carbine | Sniper | Shotgun | Crossbow | Launcher | Flamer | RayRifle | Cannon | Drill | Saw | Mattock | Maul | Bow)
}

/// Blocks taken with the one in the sights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bite {
    /// A straight hole this deep.
    Hole(i32),
    /// The 3×3 face.
    Face,
    /// 3×3, two deep, whatever the rock.
    Breach,
    Tree,
}

pub fn bite(id: u16) -> Option<Bite> {
    Some(match code(id) {
        "FER-005" => Bite::Hole(2),
        "FER-006" | "FER-007" => Bite::Hole(3),
        "FER-008" => Bite::Hole(4),
        "FER-004" | "FER-014" => Bite::Face,
        "FER-013" | "FER-024" => Bite::Tree,
        "ARM-023" => Bite::Breach,
        _ => return None,
    })
}

/// The thermal drill goes through ice in a third of the time.
pub fn melts(id: u16, block: u16) -> bool {
    code(id) == "FER-007" && crate::crafting::family_of(block) == Some(crate::crafting::Family::Ice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gun_has_its_row_and_every_row_its_gun() {
        let guns: Vec<u16> = crate::compendium::ids().filter(|id| crate::compendium::gun(*id).is_some()).collect();
        assert_eq!(guns.len(), GUNS.len());
        for id in guns {
            let g = gun(id).unwrap_or_else(|| panic!("{} has no row", code(id)));
            assert!(g.shots > 0 && g.reload > 0.0 && g.zoom >= 1.0);
        }
        assert_eq!((make(500), make(514), make(576)), (Make::Pick, Make::Spear, Make::Sword));
        assert_eq!(make(1), Make::Item);
    }
}
