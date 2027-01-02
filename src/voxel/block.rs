/// Placeable light source and its texture layer (after the eight liquids).
pub const LAMP_ID: u16 = 269;
pub const LAMP_LAYER: u32 = 263;
pub const COAL_ORE: u16 = 6;
pub const COPPER_ORE: u16 = 7;
pub const TIN_ORE: u16 = 8;
pub const GOLD_ORE: u16 = 9;
pub const CRYSTAL_ORE: u16 = 11;
pub const FURNACE: u16 = 13;
pub const CHEST: u16 = 14;
pub const CROP: u16 = 15;
/// `orientation` of a CROP cell that holds a tree sapling (crop species use 1..).
pub const SAPLING_ORIENTATION: u8 = 255;
pub const SWITCH: u16 = 16;
pub const WIRE: u16 = 17;
pub const SIGNAL_LAMP: u16 = 19;
pub const FUNNEL: u16 = 29;
/// Building blocks. Shaped ones keep their facing in `orientation` bits 2..3
/// (0 = +x, 1 = +y, 2 = -x, 3 = -y in chunk-local axes); a door's open flag
/// is bit 0 of `state_data`.
pub const GLASS: u16 = 134;
pub const PLANKS: u16 = 135;
pub const FENCE: u16 = 136;
pub const STAIRS: u16 = 137;
pub const DOOR: u16 = 138;
pub const WORKBENCH: u16 = 139;
pub const FORGE: u16 = 800;
pub const BED: u16 = 801;
pub const BIOLUM_LAMP: u16 = 802;
/// Myogenic collagen-muscle matrix grown by rogue Chimera bio-terraformers.
pub const FLESH_TISSUE: u16 = 803;
/// Calcified hydroxyapatite ribs and osteogenic arches on Chimera worlds.
pub const OSSIFIED_BONE: u16 = 804;
/// Jewel-toned liturgical stained glass found in diaspora cathedrals.
pub const STAINED_GLASS: u16 = 805;
/// Burnished bronze-gold liturgical & sanctuary relief block.
pub const SACRED_BRONZE: u16 = 806;
/// Wooden codex shelf holding readable diaspora & pre-diluvian books.
pub const BOOKSHELF: u16 = 807;
/// Bioluminescent golden resin heartwood inside bio-engineered Colossal Trees.
pub const HEARTWOOD_AMBER: u16 = 808;

/// One axis-aligned box inside a cell, in cell units (0..1, z is up).
pub type CellBox = ([f64; 3], [f64; 3]);

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Voxel {
    pub id: u16,
    pub orientation: u8,
    pub state_data: u8,
}

#[allow(dead_code)] // consts ICE, SILICA and TOXIC_MUD are used via id only.
impl Voxel {
    pub const AIR: Self = Self {
        id: 0,
        orientation: 0,
        state_data: 0,
    };
    pub const BASALT: Self = Self {
        id: 1,
        orientation: 0,
        state_data: 0,
    };
    pub const TITANIUM_PLATE: Self = Self {
        id: 2,
        orientation: 0,
        state_data: 255,
    };
    pub const STEEL: Self = Self {
        id: 3,
        orientation: 0,
        state_data: 255,
    };
    pub const REGOLITH: Self = Self {
        id: 5,
        orientation: 0,
        state_data: 0,
    };
    pub const ICE: Self = Self {
        id: 10,
        orientation: 0,
        state_data: 0,
    };
    pub const SILICA: Self = Self {
        id: 12,
        orientation: 0,
        state_data: 0,
    };
    pub const TOXIC_MUD: Self = Self {
        id: 18,
        orientation: 0,
        state_data: 0,
    };
    pub const IRON_ORE: Self = Self {
        id: 20,
        orientation: 0,
        state_data: 0,
    };
    pub const TAR_SLUDGE: Self = Self {
        id: 21,
        orientation: 0,
        state_data: 0,
    };
    pub const FERRIC_REGOLITH: Self = Self {
        id: 22,
        orientation: 0,
        state_data: 0,
    };
    pub const CRYO_ICE: Self = Self {
        id: 23,
        orientation: 0,
        state_data: 0,
    };
    pub const VOLCANIC_ROCK: Self = Self {
        id: 24,
        orientation: 0,
        state_data: 0,
    };
    pub const SCORCHED_BASALT: Self = Self {
        id: 25,
        orientation: 0,
        state_data: 0,
    };
    pub const COMPACTED_SEDIMENT: Self = Self {
        id: 26,
        orientation: 0,
        state_data: 0,
    };
    pub const RADIATED_GRIT: Self = Self {
        id: 27,
        orientation: 0,
        state_data: 0,
    };
    pub const MYCELIAL_TURF: Self = Self {
        id: 28,
        orientation: 0,
        state_data: 0,
    };

    /// Altura em quartos de bloco: os 2 bits baixos de `orientation`
    /// guardam 1..=3 para lajes; 0 é o cubo inteiro.
    pub const fn quarters(self) -> u8 {
        match self.orientation & 3 {
            0 => 4,
            q => q,
        }
    }

    pub const fn with_quarters(self, quarters: u8) -> Self {
        Self {
            orientation: (self.orientation & !3) | if quarters >= 4 { 0 } else { quarters },
            ..self
        }
    }

    /// Leaves, vines and liturgical stained glass: full cubes with holes, so
    /// the faces behind them must still be drawn.
    pub const fn is_see_through(self) -> bool {
        use crate::rendering::building_blocks::{GLASS_FIRST, GRATE};
        matches!(self.id, 131 | 132 | GLASS | STAINED_GLASS)
            || (self.id >= GLASS_FIRST && self.id < GLASS_FIRST + 16)
            || self.id == GRATE
            || (self.id >= crate::rendering::building_blocks::BANNER_FIRST
                && self.id < crate::rendering::building_blocks::BANNER_FIRST + 16)
    }

    /// Stairs, fences, doors and expedition bunks, and any block placed as
    /// stairs or a wall: drawn from boxes, never greedy-meshed.
    pub const fn is_shaped(self) -> bool {
        matches!(self.id, FENCE | STAIRS | DOOR | BED) || self.shape() != 0
    }

    /// Building shape of an ordinary block: 0 cube or slab, 1 stairs,
    /// 2 wall. Stored in orientation bits 4-5 (crops use the low bits).
    pub const fn shape(self) -> u8 {
        if matches!(self.id, CROP | FENCE | STAIRS | DOOR | BED) {
            0
        } else {
            (self.orientation >> 4) & 3
        }
    }

    pub const fn with_shape(self, shape: u8) -> Self {
        Self {
            orientation: (self.orientation & !0x30) | ((shape & 3) << 4),
            ..self
        }
    }

    pub const fn facing(self) -> u8 {
        (self.orientation >> 2) & 3
    }

    pub const fn with_facing(self, facing: u8) -> Self {
        Self {
            orientation: (self.orientation & !12) | ((facing & 3) << 2),
            ..self
        }
    }

    /// Open doors let the player through.
    pub const fn blocks_movement(self) -> bool {
        self.is_solid() && !(self.id == DOOR && self.state_data & 1 == 1)
    }

    /// Occupied point inside the actual model, shared by aiming/collision.
    pub fn contains(self, point: [f64; 3], connects: impl Fn(i32, i32) -> bool) -> bool {
        self.is_solid()
            && self
                .boxes(connects)
                .iter()
                .any(|(lo, hi)| (0..3).all(|i| point[i] >= lo[i] && point[i] < hi[i]))
    }

    /// Geometry of a shaped block. `connects(dx, dy)` tells a fence whether
    /// the horizontal neighbour accepts a rail.
    pub fn boxes(self, connects: impl Fn(i32, i32) -> bool) -> Vec<CellBox> {
        // Direction vector of a facing in the horizontal (x, y) plane.
        let dir = |f: u8| [(1, 0), (0, 1), (-1, 0), (0, -1)][usize::from(f & 3)];
        match self.id {
            STAIRS => {
                let (dx, dy) = dir(self.facing());
                // Lower half plus the raised half on the facing side.
                let mut lo = [0.0, 0.0, 0.5];
                let mut hi = [1.0, 1.0, 1.0];
                match (dx, dy) {
                    (1, _) => lo[0] = 0.5,
                    (-1, _) => hi[0] = 0.5,
                    (_, 1) => lo[1] = 0.5,
                    _ => hi[1] = 0.5,
                }
                vec![([0.0, 0.0, 0.0], [1.0, 1.0, 0.5]), (lo, hi)]
            }
            FENCE => {
                let mut out = vec![([0.375, 0.375, 0.0], [0.625, 0.625, 1.0])];
                for f in 0..4 {
                    let (dx, dy) = dir(f);
                    if !connects(dx, dy) {
                        continue;
                    }
                    for (z0, z1) in [(0.35, 0.5), (0.72, 0.87)] {
                        let span = |d: i32| match d {
                            1 => (0.625, 1.0),
                            -1 => (0.0, 0.375),
                            _ => (0.4375, 0.5625),
                        };
                        let (x0, x1) = span(dx);
                        let (y0, y1) = span(dy);
                        out.push(([x0, y0, z0], [x1, y1, z1]));
                    }
                }
                out
            }
            DOOR => {
                // Closed: a thin leaf on the facing edge. Open: swung 90°.
                let f = if self.state_data & 1 == 1 {
                    (self.facing() + 1) & 3
                } else {
                    self.facing()
                };
                let t = 0.1875;
                let (dx, dy) = dir(f);
                let (lo, hi) = match (dx, dy) {
                    (1, _) => ([1.0 - t, 0.0], [1.0, 1.0]),
                    (-1, _) => ([0.0, 0.0], [t, 1.0]),
                    (_, 1) => ([0.0, 1.0 - t], [1.0, 1.0]),
                    _ => ([0.0, 0.0], [1.0, t]),
                };
                vec![([lo[0], lo[1], 0.0], [hi[0], hi[1], 1.0])]
            }
            BED => {
                // Low bunk mattress (0..0.44) plus a raised headboard along the facing edge.
                let (dx, dy) = dir(self.facing());
                let t = 0.22;
                let (lo, hi) = match (dx, dy) {
                    (1, _) => ([1.0 - t, 0.0, 0.44], [1.0, 1.0, 0.72]),
                    (-1, _) => ([0.0, 0.0, 0.44], [t, 1.0, 0.72]),
                    (_, 1) => ([0.0, 1.0 - t, 0.44], [1.0, 1.0, 0.72]),
                    _ => ([0.0, 0.0, 0.44], [1.0, t, 0.72]),
                };
                vec![([0.0, 0.0, 0.0], [1.0, 1.0, 0.44]), (lo, hi)]
            }
            _ if self.shape() == 1 => {
                // Stairs in any material: lower half plus the raised half.
                let (dx, dy) = dir(self.facing());
                let mut lo = [0.0, 0.0, 0.5];
                let mut hi = [1.0, 1.0, 1.0];
                match (dx, dy) {
                    (1, _) => lo[0] = 0.5,
                    (-1, _) => hi[0] = 0.5,
                    (_, 1) => lo[1] = 0.5,
                    _ => hi[1] = 0.5,
                }
                vec![([0.0, 0.0, 0.0], [1.0, 1.0, 0.5]), (lo, hi)]
            }
            _ if self.shape() == 2 => {
                // Wall in any material: a post and thick low arms toward
                // neighbours that accept them.
                let mut out = vec![([0.25, 0.25, 0.0], [0.75, 0.75, 1.0])];
                for f in 0..4 {
                    let (dx, dy) = dir(f);
                    if !connects(dx, dy) {
                        continue;
                    }
                    let span = |d: i32| match d {
                        1 => (0.75, 1.0),
                        -1 => (0.0, 0.25),
                        _ => (0.3125, 0.6875),
                    };
                    let (x0, x1) = span(dx);
                    let (y0, y1) = span(dy);
                    out.push(([x0, y0, 0.0], [x1, y1, 0.8125]));
                }
                out
            }
            _ => vec![([0.0; 3], [1.0, 1.0, f64::from(self.quarters()) / 4.0])],
        }
    }

    /// Whether a fence or wall next to this voxel reaches out to it.
    pub const fn accepts_rail(self) -> bool {
        self.id == FENCE || self.shape() == 2 || self.is_cube()
    }

    /// Sólido que ocupa a célula inteira.
    pub const fn is_cube(self) -> bool {
        self.is_solid() && self.quarters() == 4 && !self.is_shaped() && self.id != CROP
    }

    pub const fn is_solid(self) -> bool {
        self.id != 0 && !self.is_liquid()
    }

    /// Block light produced by this voxel, 0..=15.
    pub fn emission(self) -> u8 {
        match self.id {
            id if crate::compendium::in_range(id) => crate::compendium::emission(id),
            LAMP_ID => 14,
            id if id >= crate::rendering::building_blocks::LAMP_FIRST
                && id < crate::rendering::building_blocks::LAMP_FIRST + 16 => 14,
            BIOLUM_LAMP => 15,
            crate::rendering::building_blocks::SHIP_HEART => 15,
            crate::rendering::building_blocks::LANTERN_CAP => 9,
            HEARTWOOD_AMBER => 13,
            SIGNAL_LAMP if self.state_data & 1 == 1 => 14,
            273 => 15,
            276 => 11,
            // v8 exclusive resources: luminous fluorite, radioactive impact glass.
            296 => 9,
            298 => 7,
            _ => 0,
        }
    }

    /// Colour of that light, linear, brightest channel near 1.
    pub fn glow_rgb(self) -> [f32; 3] {
        use crate::rendering::building_blocks::{DYES, LAMP_FIRST};
        match self.id {
            id if id >= LAMP_FIRST && id < LAMP_FIRST + 16 => {
                let dye = DYES[usize::from(id - LAMP_FIRST)].1;
                let top = f32::from(*dye.iter().max().unwrap_or(&1));
                dye.map(|c| (f32::from(c) / top).powf(2.2))
            }
            BIOLUM_LAMP => [0.18, 1.0, 0.78],
            crate::rendering::building_blocks::SHIP_HEART => [0.80, 1.0, 0.55],
            crate::rendering::building_blocks::LANTERN_CAP => [0.20, 0.92, 1.0],
            HEARTWOOD_AMBER => [1.0, 0.58, 0.18],
            273 => [1.0, 0.40, 0.10],
            276 => [1.0, 0.74, 0.20],
            296 => [0.58, 0.42, 1.0],
            298 => [0.50, 1.0, 0.24],
            _ => [1.0, 0.80, 0.59],
        }
    }

    pub const fn is_ore(self) -> bool {
        matches!(
            self.id,
            COAL_ORE | COPPER_ORE | TIN_ORE | GOLD_ORE | CRYSTAL_ORE | 20
        )
    }

    pub const fn is_liquid(self) -> bool {
        self.id >= 270 && self.id <= 277
    }

    /// Full physical constant set for this material id, used by mining speed,
    /// future melting/support systems and the hull-corrosion simulation.
    pub fn properties(self) -> MaterialProperties {
        MaterialProperties::for_material(self.id)
    }
}

/// Immutable per-material constants. Biome surface ids (30..=130) derive their
/// numbers from the biome's structural class plus its catalog entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialProperties {
    pub name: &'static str,
    pub density_kg_m3: f32,
    pub hardness_mohs: f32,
    pub melting_point_k: f32,
    pub structural_load: u8,
    pub corrosive_resistance: f32,
}

impl MaterialProperties {
    pub const fn vacuum() -> Self {
        Self {
            name: "Vácuo/Poeira",
            density_kg_m3: 0.0,
            hardness_mohs: 0.0,
            melting_point_k: 0.0,
            structural_load: 0,
            corrosive_resistance: 0.0,
        }
    }

    pub fn for_material(material_id: u16) -> Self {
        match material_id {
            0 => Self::vacuum(),
            1 => Self {
                name: "Basalto",
                density_kg_m3: 2_900.0,
                hardness_mohs: 6.0,
                melting_point_k: 1_473.0,
                structural_load: 220,
                corrosive_resistance: 0.55,
            },
            2 => Self {
                name: "Chapa de Titânio",
                density_kg_m3: 4_506.0,
                hardness_mohs: 6.5,
                melting_point_k: 1_941.0,
                structural_load: 250,
                corrosive_resistance: 0.95,
            },
            3 => Self {
                name: "Aço Inoxidável",
                density_kg_m3: 7_850.0,
                hardness_mohs: 5.5,
                melting_point_k: 1_811.0,
                structural_load: 245,
                corrosive_resistance: 0.75,
            },
            5 => Self {
                name: "Regolito",
                density_kg_m3: 1_600.0,
                hardness_mohs: 3.0,
                melting_point_k: 1_600.0,
                structural_load: 180,
                corrosive_resistance: 0.40,
            },
            10 => Self {
                name: "Gelo",
                density_kg_m3: 917.0,
                hardness_mohs: 1.5,
                melting_point_k: 273.0,
                structural_load: 90,
                corrosive_resistance: 0.85,
            },
            12 => Self {
                name: "Sílica/Quartzo",
                density_kg_m3: 2_650.0,
                hardness_mohs: 7.0,
                melting_point_k: 1_983.0,
                structural_load: 200,
                corrosive_resistance: 0.90,
            },
            18 => Self {
                name: "Lodo Tóxico",
                density_kg_m3: 1_350.0,
                hardness_mohs: 0.8,
                melting_point_k: 400.0,
                structural_load: 40,
                corrosive_resistance: 0.20,
            },
            20 => Self {
                name: "Minério de Ferro",
                density_kg_m3: 5_170.0,
                hardness_mohs: 6.0,
                melting_point_k: 1_473.0,
                structural_load: 230,
                corrosive_resistance: 0.50,
            },
            21 => Self {
                name: "Tar Criogênico",
                density_kg_m3: 1_050.0,
                hardness_mohs: 0.9,
                melting_point_k: 190.0,
                structural_load: 55,
                corrosive_resistance: 0.65,
            },
            22 => Self {
                name: "Regolito Férrico",
                density_kg_m3: 2_700.0,
                hardness_mohs: 3.5,
                melting_point_k: 1_000.0,
                structural_load: 150,
                corrosive_resistance: 0.35,
            },
            23 => Self {
                name: "Gelo Criogênico",
                density_kg_m3: 950.0,
                hardness_mohs: 1.4,
                melting_point_k: 180.0,
                structural_load: 80,
                corrosive_resistance: 0.90,
            },
            24 => Self {
                name: "Rocha Vulcânica",
                density_kg_m3: 2_650.0,
                hardness_mohs: 5.0,
                melting_point_k: 1_200.0,
                structural_load: 200,
                corrosive_resistance: 0.55,
            },
            25 => Self {
                name: "Basalto Estufado",
                density_kg_m3: 2_300.0,
                hardness_mohs: 5.5,
                melting_point_k: 1_300.0,
                structural_load: 210,
                corrosive_resistance: 0.45,
            },
            26 => Self {
                name: "Sedimento Compactado",
                density_kg_m3: 1_950.0,
                hardness_mohs: 2.6,
                melting_point_k: 900.0,
                structural_load: 130,
                corrosive_resistance: 0.30,
            },
            27 => Self {
                name: "Casca Irradiada",
                density_kg_m3: 3_400.0,
                hardness_mohs: 4.2,
                melting_point_k: 1_100.0,
                structural_load: 175,
                corrosive_resistance: 0.50,
            },
            28 => Self {
                name: "Micélio Compacto",
                density_kg_m3: 1_250.0,
                hardness_mohs: 0.7,
                melting_point_k: 320.0,
                structural_load: 45,
                corrosive_resistance: 0.60,
            },
            FLESH_TISSUE => Self {
                name: "Tecido Miogênico Quimera",
                density_kg_m3: 1_080.0,
                hardness_mohs: 0.6,
                melting_point_k: 340.0,
                structural_load: 50,
                corrosive_resistance: 0.55,
            },
            OSSIFIED_BONE => Self {
                name: "Matriz Óssea Calcificada",
                density_kg_m3: 1_950.0,
                hardness_mohs: 3.4,
                melting_point_k: 1_150.0,
                structural_load: 165,
                corrosive_resistance: 0.70,
            },
            STAINED_GLASS => Self {
                name: "Vitral Litúrgico",
                density_kg_m3: 2_500.0,
                hardness_mohs: 1.5,
                melting_point_k: 1_200.0,
                structural_load: 60,
                corrosive_resistance: 0.85,
            },
            SACRED_BRONZE => Self {
                name: "Bronze Litúrgico",
                density_kg_m3: 8_400.0,
                hardness_mohs: 3.8,
                melting_point_k: 1_250.0,
                structural_load: 210,
                corrosive_resistance: 0.88,
            },
            BOOKSHELF => Self {
                name: "Estante de Códices",
                density_kg_m3: 750.0,
                hardness_mohs: 1.4,
                melting_point_k: 520.0,
                structural_load: 70,
                corrosive_resistance: 0.40,
            },
            HEARTWOOD_AMBER => Self {
                name: "Âmbar de Seiva Colossal",
                density_kg_m3: 1_120.0,
                hardness_mohs: 2.2,
                melting_point_k: 580.0,
                structural_load: 95,
                corrosive_resistance: 0.75,
            },
            id if crate::universe::biome::Biome::from_surface_id(id).is_some() => {
                let biome =
                    crate::universe::biome::Biome::from_surface_id(id).expect("catalog id present");
                let class = biome.class();
                Self {
                    name: biome.name(),
                    density_kg_m3: class.density_kg_m3(),
                    hardness_mohs: class.hardness_mohs(),
                    melting_point_k: class.melting_point_k(),
                    structural_load: class.structural_load(),
                    corrosive_resistance: class.corrosive_resistance(),
                }
            }
            _ => Self {
                name: "Impureza Sedimentar",
                density_kg_m3: 2_000.0,
                hardness_mohs: 2.0,
                melting_point_k: 1_100.0,
                structural_load: 120,
                corrosive_resistance: 0.30,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slabs_are_quarter_blocks() {
        for q in 1..=4 {
            let slab = Voxel::BASALT.with_quarters(q);
            assert_eq!(slab.quarters(), q);
            assert!(slab.is_solid());
            assert_eq!(slab.is_cube(), q == 4);
        }
        assert_eq!(Voxel::BASALT.with_quarters(4), Voxel::BASALT);
    }

    #[test]
    fn building_shapes_face_rotate_and_doors_open() {
        let stair = |f| {
            Voxel {
                id: STAIRS,
                orientation: 0,
                state_data: 0,
            }
            .with_facing(f)
        };
        for f in 0..4 {
            let s = stair(f);
            assert_eq!(s.facing(), f);
            assert!(s.is_solid() && s.is_shaped() && !s.is_cube());
            let b = s.boxes(|_, _| false);
            assert_eq!(b.len(), 2);
            let volume: f64 = b
                .iter()
                .map(|(lo, hi)| (0..3).map(|i| hi[i] - lo[i]).product::<f64>())
                .sum();
            assert!((volume - 0.75).abs() < 1e-9);
        }
        let fence = Voxel {
            id: FENCE,
            orientation: 0,
            state_data: 0,
        };
        assert_eq!(fence.boxes(|_, _| false).len(), 1);
        assert_eq!(fence.boxes(|_, _| true).len(), 9);
        let door = Voxel {
            id: DOOR,
            orientation: 0,
            state_data: 0,
        };
        let open = Voxel {
            state_data: 1,
            ..door
        };
        assert!(door.blocks_movement() && !open.blocks_movement());
        assert_ne!(door.boxes(|_, _| false), open.boxes(|_, _| false));
        let glass = Voxel {
            id: GLASS,
            orientation: 0,
            state_data: 0,
        };
        assert!(glass.is_cube() && glass.is_see_through());
        let bed = Voxel {
            id: BED,
            orientation: 0,
            state_data: 0,
        }
        .with_facing(2);
        assert!(bed.is_shaped() && !bed.is_cube() && bed.facing() == 2);
        assert_eq!(bed.boxes(|_, _| false).len(), 2);
        let biolum = Voxel {
            id: BIOLUM_LAMP,
            orientation: 0,
            state_data: 0,
        };
        assert_eq!(biolum.emission(), 15);
    }

    #[test]
    fn packed_size() {
        assert_eq!(std::mem::size_of::<Voxel>(), 4);
        assert!(!Voxel::AIR.is_solid());
        assert!(Voxel::TITANIUM_PLATE.is_solid());
    }

    #[test]
    fn material_properties_cover_rock_metal_and_biome_ids() {
        let basalt = Voxel::BASALT.properties();
        assert_eq!(basalt.name, "Basalto");
        assert!(basalt.melting_point_k > 1_000.0);

        let titanium = Voxel::TITANIUM_PLATE.properties();
        assert!(titanium.corrosive_resistance >= Voxel::STEEL.properties().corrosive_resistance);
        assert!(titanium.structural_load >= basalt.structural_load);

        let ice = Voxel::ICE.properties();
        assert!(ice.melting_point_k < 300.0 && ice.hardness_mohs < 2.0);

        // Catalog biome ids behave like real materials, not fallbacks.
        let luminescent = Voxel {
            id: 58,
            orientation: 0,
            state_data: 0,
        }
        .properties();
        assert_eq!(luminescent.name, "Lagos Subglaciais Luminescentes");
        assert!(luminescent.hardness_mohs < 2.0 && luminescent.melting_point_k < 300.0);
    }
}
