//! Navegação estelar da Nave Mãe.
//!
//! A Nave Mãe fica "apontada" para um setor estelar (3 coordenadas de grade
//! de galáxia). Os sistemas nunca são gerados antecipadamente: a enumeração
//! de vizinhos é puramente determinística (ocupação 1 em 8 por célula) e o
//! sistema só é materializado quando o jogador o escolhe no painel.
//!
//! O painel é tratado como máquina de estados tab-selecionável (Sistema /
//! Galáxia), dirigido pelo teclado; a ação de confirmação acontece via
//! [`MothershipNavigationController::confirm_panel_action`]. O mundo físico
//! (chunks, voxel) fica por conta do orquestrador (`window::run`).
use crate::universe::{
    demiurge::{self, Works},
    galaxy::{Galaxy, GalaxyCell},
    planet::Planet,
    star_system::StarSystem,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NavTab {
    #[default]
    System,
    Galaxy,
}

impl NavTab {
    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "SISTEMA",
            Self::Galaxy => "GALÁXIA",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigationError {
    /// O índice não existe neste sistema (divergência de seleção e lista).
    UnknownPlanet,
    /// Não há célula vizinha no índice selecionado.
    UnknownNeighbor,
}

impl std::fmt::Display for NavigationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownPlanet => write!(f, "planeta não encontrado neste sistema"),
            Self::UnknownNeighbor => write!(f, "vizinho estelar inexistente para o índice"),
        }
    }
}

impl std::error::Error for NavigationError {}

/// Nave Mãe: controla o setor atual, gera sob demanda o `StarSystem` ativo,
/// a seleção atual do painel e a órbita planetária.
pub struct MothershipNavigationController {
    galaxy_seed: u64,
    sector: GalaxyCell,
    active_system: StarSystem,
    /// Índice do planeta em órbita, se a Nave Mãe estiver amarrada.
    orbit: Option<usize>,
    panel_open: bool,
    tab: NavTab,
    selected: usize,
    /// Planets and species the player made here.
    works: Works,
}

impl MothershipNavigationController {
    pub fn new(galaxy_seed: u64) -> Self {
        let sector = GalaxyCell::ORIGIN;
        let galaxy = Galaxy::new(galaxy_seed);
        // The origin cell is explicitly populated (see `Galaxy::system_at`).
        let active_system = galaxy
            .system_at(sector)
            .expect("origin system is always present");
        Self {
            galaxy_seed,
            sector,
            active_system,
            orbit: None,
            panel_open: false,
            tab: NavTab::default(),
            selected: 0,
            works: Works::default(),
        }
    }

    /// Worldgen version of the universe being played.
    pub fn generation_version(&self) -> u8 {
        self.active_system.generation_version
    }

    /// Rebuild the controller at a previously saved sector, re-generating the
    /// system from the deterministic galaxy seed and reattaching a saved
    /// orbit. Used by the persistence layer when resuming a session.
    pub fn new_restored(
        galaxy_seed: u64,
        sector: GalaxyCell,
        active_system: StarSystem,
        orbit: Option<usize>,
    ) -> Self {
        Self {
            galaxy_seed,
            sector,
            active_system,
            orbit,
            panel_open: false,
            tab: NavTab::default(),
            selected: 0,
            works: Works::default(),
        }
    }

    pub fn works(&self) -> &Works {
        &self.works
    }
    /// The works of this universe from now on, here and for the workers.
    pub fn set_works(&mut self, works: Works) {
        demiurge::install(self.galaxy_seed, &works);
        self.works = works;
        let galaxy = Galaxy::with_version(self.galaxy_seed, self.active_system.generation_version);
        // Made planets come after the others, so no index moves.
        if let Some(system) = galaxy.system_at(self.sector).filter(|s| s.system_seed == self.active_system.system_seed) {
            self.active_system = system;
        }
    }
    pub fn has_system(&self, cell: GalaxyCell) -> bool {
        Galaxy::with_version(self.galaxy_seed, self.active_system.generation_version).system_at(cell).is_some()
    }
    /// Systems up to `reach` cells from `center`, nearest first.
    pub fn systems_around(&self, center: GalaxyCell, reach: i64) -> Vec<(GalaxyCell, StarSystem)> {
        let galaxy = Galaxy::with_version(self.galaxy_seed, self.active_system.generation_version);
        let far = |c: &GalaxyCell| [c.x - center.x, c.y - center.y, c.z - center.z].iter().map(|d| d * d).sum::<i64>();
        let span = -reach..=reach;
        let mut out: Vec<_> = span
            .clone()
            .flat_map(|x| span.clone().map(move |y| (x, y)))
            .flat_map(|(x, y)| span.clone().map(move |z| GalaxyCell { x: center.x + x, y: center.y + y, z: center.z + z }))
            .filter_map(|cell| Some((cell, galaxy.system_at(cell)?)))
            .collect();
        out.sort_by_key(|(cell, _)| (far(cell), cell.x, cell.y, cell.z));
        out
    }

    pub fn sector(&self) -> GalaxyCell {
        self.sector
    }
    pub fn galaxy_seed(&self) -> u64 {
        self.galaxy_seed
    }

    pub fn active_system(&self) -> &StarSystem {
        &self.active_system
    }

    /// Renderer-facing data: planets of the active system with stable ids.
    pub fn planets(&self) -> &[Planet] {
        &self.active_system.planets
    }

    /// "Planeta 3" or "Lua II de Planeta 3" for the active system's body.
    pub fn body_label(&self, index: usize) -> String {
        body_label(self.planets(), index)
    }

    /// Name of the active star, stable per seed.
    pub fn system_name(&self) -> String {
        system_name(self.active_system.system_seed)
    }

    /// 3×3×3 neighborhood sector cells where a system exists (sorted,
    /// deterministic, excluding the sector itself).
    pub fn galaxy_neighbors(&self) -> Vec<GalaxyCell> {
        self.neighbor_systems().into_iter().map(|(cell, _)| cell).collect()
    }

    /// The neighbouring systems themselves, for the star map.
    pub fn neighbor_systems(&self) -> Vec<(GalaxyCell, StarSystem)> {
        let galaxy = Galaxy::with_version(self.galaxy_seed, self.active_system.generation_version);
        let mut out = Vec::new();
        for dx in -1_i64..=1 {
            for dy in -1_i64..=1 {
                for dz in -1_i64..=1 {
                    if dx == 0 && dy == 0 && dz == 0 {
                        continue;
                    }
                    let cell = GalaxyCell {
                        x: self.sector.x + dx,
                        y: self.sector.y + dy,
                        z: self.sector.z + dz,
                    };
                    if let Some(system) = galaxy.system_at(cell) {
                        out.push((cell, system));
                    }
                }
            }
        }
        out
    }

    pub fn orbit(&self) -> Option<usize> {
        self.orbit
    }

    pub fn panel_open(&self) -> bool {
        self.panel_open
    }

    pub fn tab(&self) -> NavTab {
        self.tab
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn toggle_panel(&mut self) {
        self.panel_open = !self.panel_open;
    }

    pub fn toggle_tab(&mut self) {
        self.tab = match self.tab {
            NavTab::System => NavTab::Galaxy,
            NavTab::Galaxy => NavTab::System,
        };
        self.selected = 0;
    }

    /// Set the selection directly (mouse/touch widgets); clamped to the
    /// selectable range of the active tab.
    pub fn set_selected(&mut self, index: usize) {
        let count = self.selection_count();
        self.selected = index.min(count.saturating_sub(1));
    }

    /// Number of selectable entries for the active tab.
    pub fn selection_count(&self) -> usize {
        match self.tab {
            NavTab::System => self.active_system.planets.len(),
            NavTab::Galaxy => self.galaxy_neighbors().len(),
        }
    }

    /// Scroll the panel selection by `steps` (wraps around both ends).
    pub fn cycle_selection(&mut self, steps: i32) {
        let count = self.selection_count();
        if count == 0 {
            self.selected = 0;
            return;
        }
        let n = count as i64;
        let next = (self.selected as i64 + steps as i64).rem_euclid(n);
        self.selected = next as usize;
    }

    /// Resolve the selected entry of the GALAXY tab to a neighbor cell.
    pub fn selected_neighbor(&self) -> Option<GalaxyCell> {
        self.galaxy_neighbors().into_iter().nth(self.selected)
    }

    /// Warp the Nave Mãe to another star system. The previously active
    /// system is dropped from memory and the target one is generated on
    /// demand from the deterministic galaxy seed. Orbit is always cleared.
    pub fn jump_to_new_stellar_system(&mut self, target_sector: GalaxyCell) {
        let galaxy = Galaxy::with_version(self.galaxy_seed, self.active_system.generation_version);
        // Cells with a system are guaranteed to exist for listed neighbors;
        // fall back to re-deriving the origin rather than panicking.
        let system = galaxy.system_at(target_sector).unwrap_or_else(|| {
            galaxy
                .system_at(GalaxyCell::ORIGIN)
                .expect("origin system is always present")
        });
        self.sector = target_sector;
        self.active_system = system;
        self.orbit = None;
        self.selected = 0;
    }

    /// Put the Nave Mãe in orbit around a planet of the *current* system.
    pub fn enter_planet_orbit(&mut self, planet_index: usize) -> Result<(), NavigationError> {
        if planet_index < self.active_system.planets.len() {
            self.orbit = Some(planet_index);
            Ok(())
        } else {
            Err(NavigationError::UnknownPlanet)
        }
    }

    /// Leave orbit back to the system's free space.
    pub fn exit_orbit(&mut self) {
        self.orbit = None;
    }

    /// Confirm action for the currently selected panel entry. Returns a
    /// human-readable summary of what happened for the HUD/log; when a jump
    /// was performed the caller must re-seed the world.
    pub fn confirm_panel_action(&mut self) -> Result<PanelAction, NavigationError> {
        match self.tab {
            NavTab::System => {
                let index = self.selected;
                if self.orbit == Some(index) {
                    self.exit_orbit();
                    Ok(PanelAction::ExitedOrbit { planet: index })
                } else {
                    self.enter_planet_orbit(index)?;
                    Ok(PanelAction::EnteredOrbit { planet: index })
                }
            }
            NavTab::Galaxy => {
                let cell = self
                    .selected_neighbor()
                    .ok_or(NavigationError::UnknownNeighbor)?;
                Ok(PanelAction::JumpedToSystem { sector: cell })
            }
        }
    }

    /// Multiline dump of the panel, for the console/CLI and for wiring into
    /// a future egui renderer.
    pub fn panel_text(&self) -> String {
        let mut out = String::new();
        let sector = self.sector();
        let system = self.active_system();
        out.push_str(&format!(
            "== PAINEL NAV :: {} ==\nSector [{}, {}, {}]  Sistema {} ({:?})\n",
            self.tab.label(),
            sector.x,
            sector.y,
            sector.z,
            self.system_name(),
            system.star_kind,
        ));
        match self.tab {
            NavTab::System => {
                out.push_str("Planetas (Enter alterna órbita):\n");
                for index in display_order(&system.planets) {
                    let planet = &system.planets[index];
                    let marker = if self.selected == index { ">" } else { " " };
                    let orbit = if self.orbit == Some(index) {
                        " [EM ÓRBITA]"
                    } else {
                        ""
                    };
                    let indent = if planet.moon_of.is_some() { "    " } else { "" };
                    out.push_str(&format!(
                        " {marker} {indent}[{index}] {} · R {:.0} km  seed 0x{:016X}{}\n",
                        body_label(&system.planets, index),
                        planet.radius_m / 1_000.0,
                        planet.seed,
                        orbit
                    ));
                }
            }
            NavTab::Galaxy => {
                out.push_str("Sistemas vizinhos (Enter salta):\n");
                for (index, cell) in self.galaxy_neighbors().into_iter().enumerate() {
                    let marker = if self.selected == index { ">" } else { " " };
                    out.push_str(&format!(
                        " {marker} [{index}] Sector [{}, {}, {}]\n",
                        cell.x, cell.y, cell.z
                    ));
                }
            }
        }
        out
    }
}

/// Catalogue name of the system grown from `system_seed`.
pub fn system_name(system_seed: u64) -> String {
    format!(
        "AETHER-{:04X}-{:02}",
        (system_seed & 0xFFFF) as u16,
        (system_seed >> 32) as u8
    )
}

/// Display name of body `index` in a system: "Planeta 3", or for v8 moons
/// "Lua II de Planeta 3" (roman ordinal among that parent's moons).
pub fn body_label(planets: &[Planet], index: usize) -> String {
    if let Some(name) = planets.get(index).and_then(|p| demiurge::name_of(p.seed)) {
        return name;
    }
    let Some(parent) = planets.get(index).and_then(|p| p.moon_of) else {
        return format!("Planeta {index}");
    };
    let ordinal = planets[..index]
        .iter()
        .filter(|p| p.moon_of == Some(parent))
        .count();
    const ROMAN: [&str; 6] = ["I", "II", "III", "IV", "V", "VI"];
    format!("Lua {} de Planeta {parent}", ROMAN[ordinal.min(5)])
}

/// Display order for system lists: each planet followed by its moons.
pub fn display_order(planets: &[Planet]) -> Vec<usize> {
    let mut order = Vec::with_capacity(planets.len());
    for (index, planet) in planets.iter().enumerate() {
        if planet.moon_of.is_none() {
            order.push(index);
            order.extend(
                planets
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| m.moon_of == Some(index))
                    .map(|(i, _)| i),
            );
        }
    }
    order
}

/// O que aconteceu na confirmação do painel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    LandSsto,
    LaunchToOrbit,
    EnteredOrbit {
        planet: usize,
    },
    ExitedOrbit {
        planet: usize,
    },
    /// A Nave Mãe saltou para outro sistema; o chamador deve re-semear o mundo.
    JumpedToSystem {
        sector: GalaxyCell,
    },
}

impl std::fmt::Display for PanelAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::LandSsto => write!(f, "descida SSTO assistida"),
            Self::LaunchToOrbit => write!(f, "subida assistida para a nave-mae"),
            Self::EnteredOrbit { planet } => write!(f, "órbita estabelecida no planeta {planet}"),
            Self::ExitedOrbit { planet } => write!(f, "órbita no planeta {planet} liberada"),
            Self::JumpedToSystem { sector } => write!(
                f,
                "salto concluído para o setor [{}, {}, {}]",
                sector.x, sector.y, sector.z
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_system_is_present_and_deterministic() {
        let a = MothershipNavigationController::new(0xAE7E_2026);
        let b = MothershipNavigationController::new(0xAE7E_2026);
        assert_eq!(a.sector(), GalaxyCell::ORIGIN);
        assert_eq!(a.planets().len(), b.planets().len());
        assert_eq!(a.active_system(), b.active_system());
        assert!(!a.planets().is_empty());
    }

    #[test]
    fn enter_orbit_rejects_unknown_planet() {
        let mut nav = MothershipNavigationController::new(0xAE7E_2026);
        assert!(nav.enter_planet_orbit(nav.planets().len()).is_err());
        assert_eq!(nav.orbit(), None);
        assert_eq!(nav.enter_planet_orbit(0), Ok(()));
        assert_eq!(nav.orbit(), Some(0));
    }

    #[test]
    fn jump_regenerates_system_and_clears_orbit() {
        let seed = 0xAE7E_2026;
        let mut nav = MothershipNavigationController::new(seed);
        nav.enter_planet_orbit(0).unwrap();
        // Find the first neighbor with a system and jump there.
        let neighbors = nav.galaxy_neighbors();
        if neighbors.is_empty() {
            return; // Nothing to jump to under this seed; logic still covered above.
        }
        let target = neighbors[0];
        nav.jump_to_new_stellar_system(target);
        assert_eq!(nav.sector(), target);
        assert_eq!(nav.orbit(), None);
        assert_eq!(nav.selected(), 0);
        let galaxy = Galaxy::new(seed);
        assert_eq!(nav.active_system(), &galaxy.system_at(target).unwrap());
    }

    #[test]
    fn panel_open_toggle_and_selection_wraps() {
        let mut nav = MothershipNavigationController::new(0xAE7E_2026);
        assert!(!nav.panel_open());
        nav.toggle_panel();
        assert!(nav.panel_open());
        let count = nav.selection_count();
        assert!(count >= 1);
        nav.cycle_selection(10);
        assert_eq!(nav.selected(), (10 % count as i32) as usize);
        nav.cycle_selection(-1);
        assert_eq!(
            nav.selected(),
            (10 % count as i32 - 1 + count as i32) as usize % count
        );
        nav.toggle_tab();
        assert_eq!(nav.tab(), NavTab::Galaxy);
        assert_eq!(nav.selected(), 0);
    }

    #[test]
    fn confirm_enters_and_exits_orbit() {
        let mut nav = MothershipNavigationController::new(0xAE7E_2026);
        nav.panel_open = true;
        assert_eq!(nav.tab(), NavTab::System);
        assert_eq!(
            nav.confirm_panel_action(),
            Ok(PanelAction::EnteredOrbit { planet: 0 })
        );
        assert_eq!(nav.orbit(), Some(0));
        assert_eq!(
            nav.confirm_panel_action(),
            Ok(PanelAction::ExitedOrbit { planet: 0 })
        );
        assert_eq!(nav.orbit(), None);
    }

    #[test]
    fn galaxy_neighbors_is_deterministic_and_sorted() {
        let nav = MothershipNavigationController::new(0xAE7E_2026);
        let a = nav.galaxy_neighbors();
        let b = nav.galaxy_neighbors();
        assert_eq!(a, b);
        // Enumeration order is the fixed 3x3x3 loop order: never includes the own cell.
        assert!(a.iter().all(|cell| *cell != GalaxyCell::ORIGIN));
    }
}
