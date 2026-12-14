//! Geoquímica procedural: que elementos um bloco realmente contém.
//!
//! Capítulo 2 do compêndio da diáspora. A composição não é uma tabela fixa de
//! "minério → item": é a partição de Goldschmidt avaliada sobre a física do
//! planeta (temperatura, pressão, hidrosfera, campo magnético, metalicidade e
//! devastação de guerra) e sobre a profundidade da amostra. O mesmo granito
//! rende lítio num mundo seco e frio e quase nada num mundo lavado por água.
//!
//! Limite conhecido e deliberado: a tabela cobre os elementos que a cadeia de
//! materiais do jogo usa, não os 118. Os valores de temperatura de condensação
//! e abundância cósmica são aproximações de ordem de grandeza para jogabilidade
//! (padrão Lodders/Asplund), não um banco de dados cosmoquímico.
use crate::core::math::Vec3d;
use crate::core::seed::mix64;

/// Classificação de Goldschmidt, mais a camada antropogênica pós-Ruptura.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goldschmidt {
    /// Afinidade por silicatos: fica na crosta.
    Lithophile,
    /// Afinidade por ferro metálico: afunda para o núcleo.
    Siderophile,
    /// Afinidade por enxofre: viaja em sulfetos hidrotermais.
    Chalcophile,
    /// Volátil: atmosfera, oceanos, gelos e regolito irradiado.
    Atmophile,
    /// Ligas e cerâmicas de 2.000 anos atrás, não geologia.
    PostWarAnthropogenic,
}

/// Como o elemento precisa ser contido depois de extraído.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Containment {
    SolidBulk,
    PressurizedGas,
    AcidResistantPtfe,
    CryogenicDewar,
    LiquidMetalLoop,
    PenningTrap,
}

#[derive(Clone, Copy, Debug)]
pub struct Element {
    pub z: u8,
    pub symbol: &'static str,
    pub name: &'static str,
    /// Temperatura de condensação a 50%, em kelvin: governa onde o elemento
    /// entrou na rocha quando o planeta se formou.
    pub condensation_k: f64,
    /// Abundância cósmica em escala logarítmica com H = 12.
    pub abundance_log: f64,
    pub goldschmidt: Goldschmidt,
    pub containment: Containment,
}

const fn e(
    z: u8,
    symbol: &'static str,
    name: &'static str,
    condensation_k: f64,
    abundance_log: f64,
    goldschmidt: Goldschmidt,
    containment: Containment,
) -> Element {
    Element {
        z,
        symbol,
        name,
        condensation_k,
        abundance_log,
        goldschmidt,
        containment,
    }
}

use Containment::{
    AcidResistantPtfe as PTFE, CryogenicDewar as DEWAR, LiquidMetalLoop as LOOP,
    PenningTrap as TRAP, PressurizedGas as GAS, SolidBulk as BULK,
};
use Goldschmidt::{
    Atmophile as ATM, Chalcophile as CHA, Lithophile as LIT, PostWarAnthropogenic as WAR,
    Siderophile as SID,
};

/// Elementos modelados pela cadeia de materiais. Ordenados por número atômico.
pub static ELEMENTS: &[Element] = &[
    e(1, "H", "Hidrogênio", 182.0, 12.00, ATM, GAS),
    e(2, "He", "Hélio", 4.0, 10.93, ATM, DEWAR),
    e(3, "Li", "Lítio", 1142.0, 1.05, LIT, BULK),
    e(4, "Be", "Berílio", 1452.0, 1.38, LIT, BULK),
    e(5, "B", "Boro", 908.0, 2.70, LIT, BULK),
    e(6, "C", "Carbono", 40.0, 8.43, ATM, BULK),
    e(7, "N", "Nitrogênio", 123.0, 7.83, ATM, GAS),
    // O oxigênio é volátil livre, mas na crosta ele está preso como óxido:
    // Goldschmidt o agrupa com os litófilos, e é assim que ele entra na rocha.
    e(8, "O", "Oxigênio", 180.0, 8.69, LIT, GAS),
    e(9, "F", "Flúor", 734.0, 4.40, LIT, PTFE),
    // Sódio líquido é refrigerante de reator: circuito de metal líquido.
    e(11, "Na", "Sódio", 958.0, 6.24, LIT, LOOP),
    e(12, "Mg", "Magnésio", 1336.0, 7.60, LIT, BULK),
    e(13, "Al", "Alumínio", 1653.0, 6.45, LIT, BULK),
    e(14, "Si", "Silício", 1310.0, 7.51, LIT, BULK),
    e(15, "P", "Fósforo", 1229.0, 5.41, SID, BULK),
    e(16, "S", "Enxofre", 664.0, 7.12, CHA, BULK),
    e(17, "Cl", "Cloro", 948.0, 5.50, ATM, PTFE),
    e(18, "Ar", "Argônio", 47.0, 6.40, ATM, DEWAR),
    e(19, "K", "Potássio", 1006.0, 5.03, LIT, BULK),
    e(20, "Ca", "Cálcio", 1517.0, 6.34, LIT, BULK),
    e(21, "Sc", "Escândio", 1659.0, 3.15, LIT, BULK),
    e(22, "Ti", "Titânio", 1582.0, 4.95, LIT, BULK),
    e(23, "V", "Vanádio", 1429.0, 3.93, LIT, BULK),
    e(24, "Cr", "Cromo", 1296.0, 5.64, SID, BULK),
    e(25, "Mn", "Manganês", 1158.0, 5.43, LIT, BULK),
    e(26, "Fe", "Ferro", 1334.0, 7.47, SID, BULK),
    e(27, "Co", "Cobalto", 1352.0, 4.93, SID, BULK),
    e(28, "Ni", "Níquel", 1353.0, 6.22, SID, BULK),
    e(29, "Cu", "Cobre", 1037.0, 4.19, CHA, BULK),
    e(30, "Zn", "Zinco", 726.0, 4.56, CHA, BULK),
    e(31, "Ga", "Gálio", 968.0, 3.04, LIT, BULK),
    e(32, "Ge", "Germânio", 883.0, 3.65, SID, BULK),
    e(33, "As", "Arsênio", 1065.0, 2.30, CHA, BULK),
    e(34, "Se", "Selênio", 697.0, 3.34, CHA, BULK),
    e(35, "Br", "Bromo", 546.0, 2.54, ATM, PTFE),
    e(36, "Kr", "Criptônio", 52.0, 3.25, ATM, DEWAR),
    e(37, "Rb", "Rubídio", 800.0, 2.52, LIT, BULK),
    e(38, "Sr", "Estrôncio", 1464.0, 2.87, LIT, BULK),
    e(40, "Zr", "Zircônio", 1741.0, 2.58, LIT, BULK),
    e(41, "Nb", "Nióbio", 1559.0, 1.46, LIT, BULK),
    e(42, "Mo", "Molibdênio", 1590.0, 1.88, SID, BULK),
    e(44, "Ru", "Rutênio", 1551.0, 1.75, SID, BULK),
    e(45, "Rh", "Ródio", 1392.0, 1.06, SID, BULK),
    e(46, "Pd", "Paládio", 1324.0, 1.65, SID, BULK),
    e(47, "Ag", "Prata", 996.0, 0.94, CHA, BULK),
    e(48, "Cd", "Cádmio", 652.0, 1.71, CHA, BULK),
    e(49, "In", "Índio", 536.0, 0.80, CHA, BULK),
    e(50, "Sn", "Estanho", 704.0, 2.10, CHA, BULK),
    e(51, "Sb", "Antimônio", 979.0, 1.00, CHA, BULK),
    e(52, "Te", "Telúrio", 709.0, 2.18, CHA, BULK),
    e(53, "I", "Iodo", 535.0, 1.55, ATM, PTFE),
    e(54, "Xe", "Xenônio", 68.0, 2.24, ATM, DEWAR),
    e(55, "Cs", "Césio", 799.0, 1.08, LIT, BULK),
    e(56, "Ba", "Bário", 1455.0, 2.18, LIT, BULK),
    e(57, "La", "Lantânio", 1578.0, 1.10, LIT, BULK),
    e(58, "Ce", "Cério", 1478.0, 1.58, LIT, BULK),
    e(60, "Nd", "Neodímio", 1602.0, 1.42, LIT, BULK),
    e(72, "Hf", "Háfnio", 1684.0, 0.71, LIT, BULK),
    e(73, "Ta", "Tântalo", 1573.0, -0.12, LIT, BULK),
    e(74, "W", "Tungstênio", 1789.0, 0.65, SID, BULK),
    e(76, "Os", "Ósmio", 1812.0, 1.40, SID, BULK),
    e(77, "Ir", "Irídio", 1603.0, 1.35, SID, BULK),
    e(78, "Pt", "Platina", 1408.0, 1.62, SID, BULK),
    e(79, "Au", "Ouro", 1060.0, 0.91, SID, BULK),
    e(80, "Hg", "Mercúrio", 252.0, 1.17, CHA, PTFE),
    e(82, "Pb", "Chumbo", 727.0, 1.75, CHA, BULK),
    e(83, "Bi", "Bismuto", 746.0, 0.65, CHA, BULK),
    e(88, "Ra", "Rádio", 1500.0, -1.50, LIT, BULK),
    e(90, "Th", "Tório", 1659.0, 0.06, LIT, BULK),
    e(92, "U", "Urânio", 1610.0, -0.54, LIT, BULK),
    e(94, "Pu", "Plutônio", 1600.0, -3.00, WAR, BULK),
    // Camada antropogênica: ligas e isótopos que só existem porque a
    // humanidade os fabricou antes da Ruptura.
    e(114, "Fl", "Fleróvio", 0.0, -9.00, WAR, TRAP),
    e(115, "Mc", "Moscóvio", 0.0, -9.00, WAR, TRAP),
];

pub fn element(z: u8) -> Option<&'static Element> {
    ELEMENTS.iter().find(|entry| entry.z == z)
}

/// Famílias de rocha hospedeira da tabela mestra do compêndio. Cada bloco do
/// mundo pertence a exatamente uma; a família decide quais elementos podem
/// estar presentes, e a física do planeta decide quanto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    /// Granito e pegmatito: Li, Be, Ta das caudas graníticas.
    Granitic,
    /// Basalto e ilmenita: Fe, Ti, e oxigênio preso na própria rocha.
    Basaltic,
    /// Peridotito e kimberlito: Cr, Ni, platinoides, diamante.
    Ultramafic,
    /// Calcário e fluorita: Ca, F — a porta do HF e do PTFE.
    Carbonate,
    /// Arenito e monazita: Zr, Hf, terras raras de placer.
    Sandstone,
    /// Bauxita e laterita: Al, Ga, Ge dos trópicos lixiviados.
    Laterite,
    /// Evaporito: Na, K, B, Li das salinas.
    Evaporite,
    /// Sulfeto hidrotermal: Cu, Zn, Pb, Ag, In, Te.
    HydrothermalSulfide,
    /// Escória e wolframita: W, Mo — os refratários.
    Refractory,
    /// Gelo glacial e clatratos: H, D, O, C, N.
    GlacialIce,
    /// Regolito irradiado no vácuo: hélio-3 do vento solar.
    IrradiatedRegolith,
    /// Condrito e meteorito: Fe-Ni e platinoides nativos.
    Chondrite,
    /// Xisto e uraninita: C, H, U, V.
    Uraniferous,
    /// Blindagem pré-Ruptura: ligas aeroespaciais recicláveis.
    PreRuptureArmor,
}

impl Host {
    pub fn label(self) -> &'static str {
        match self {
            Self::Granitic => "granito e pegmatito",
            Self::Basaltic => "basalto e ilmenita",
            Self::Ultramafic => "peridotito e kimberlito",
            Self::Carbonate => "calcário e fluorita",
            Self::Sandstone => "arenito e monazita",
            Self::Laterite => "bauxita e laterita",
            Self::Evaporite => "evaporito e salina",
            Self::HydrothermalSulfide => "sulfeto hidrotermal",
            Self::Refractory => "escória e wolframita",
            Self::GlacialIce => "gelo glacial e clatratos",
            Self::IrradiatedRegolith => "regolito irradiado",
            Self::Chondrite => "condrito e meteorito",
            Self::Uraniferous => "xisto e uraninita",
            Self::PreRuptureArmor => "blindagem pré-Ruptura",
        }
    }

    /// Dureza Mohs representativa: governa o custo de quebrar o bloco.
    pub fn hardness_mohs(self) -> f64 {
        match self {
            Self::GlacialIce => 1.5,
            Self::Evaporite => 2.2,
            Self::Carbonate => 3.0,
            Self::IrradiatedRegolith | Self::Laterite => 3.4,
            Self::Sandstone | Self::Uraniferous => 4.0,
            Self::HydrothermalSulfide => 4.2,
            Self::PreRuptureArmor => 5.5,
            Self::Basaltic | Self::Refractory => 6.0,
            Self::Granitic => 6.5,
            Self::Ultramafic | Self::Chondrite => 7.0,
        }
    }

    /// Composição de referência da família: a fração mássica de cada elemento
    /// na assembleia mineral típica, a 1× metalicidade solar.
    ///
    /// O peso é a estequiometria, não a abundância cósmica. A razão O/Si de
    /// uma nebulosa é 15:1; a de um granito é 1,4:1. Se a nebulosa mandasse
    /// na rocha, todo silicato seria oxigênio e todo xisto seria hidrogênio.
    /// A nebulosa entra depois, modulando a disponibilidade dos traços e a
    /// perda de voláteis — nunca a fórmula do mineral.
    pub fn affinity(self) -> &'static [(u8, f64)] {
        match self {
            // Quartzo e feldspato.
            Self::Granitic => &[
                (8, 0.46),
                (14, 0.33),
                (13, 0.08),
                // Feldspato alcalino: o granito carrega sódio e potássio na
                // própria rede, e é deles que a água os arranca.
                (11, 0.030),
                (19, 0.030),
                (20, 0.020),
                (26, 0.020),
                (22, 0.005),
                // Pegmatito: a cauda granítica que paga a mineração.
                (3, 0.0010),
                (4, 0.0002),
                (37, 0.0003),
                (55, 0.00005),
                (73, 0.00005),
                (41, 0.00005),
                (90, 0.0001),
                (92, 0.00005),
            ],
            // Basalto toleítico: plagioclásio, piroxênio e ilmenita.
            Self::Basaltic => &[
                (8, 0.44),
                (14, 0.22),
                (13, 0.08),
                (26, 0.08),
                (12, 0.05),
                (20, 0.07),
                (11, 0.02),
                (19, 0.01),
                (22, 0.01),
                (25, 0.0015),
                (15, 0.001),
                (24, 0.0002),
                (23, 0.0002),
                (28, 0.0001),
            ],
            // Peridotito: olivina e serpentina, com cromo e níquel.
            Self::Ultramafic => &[
                (8, 0.45),
                (14, 0.21),
                (12, 0.22),
                (26, 0.06),
                (24, 0.002),
                (28, 0.001),
                (27, 0.0001),
                (25, 0.001),
                (15, 0.0001),
                (78, 0.00002),
                (46, 0.00001),
            ],
            // Calcita: CaCO3 é 48% O, 40% Ca, 12% C em massa.
            Self::Carbonate => &[
                (8, 0.48),
                (20, 0.40),
                (6, 0.12),
                (12, 0.01),
                (26, 0.005),
                (38, 0.0002),
                (56, 0.0001),
                (9, 0.0005),
                (16, 0.0002),
            ],
            // Quartzo arenoso com feldspato residual.
            Self::Sandstone => &[
                (8, 0.53),
                (14, 0.46),
                (13, 0.005),
                (26, 0.003),
                (22, 0.0005),
                (19, 0.0005),
                (40, 0.0001),
                (72, 0.00001),
                (60, 0.00002),
                (58, 0.00002),
                (57, 0.00002),
                (90, 0.00002),
            ],
            // Bauxita: o alumínio que a chuva concentrou ao lavar o resto.
            Self::Laterite => &[
                (8, 0.45),
                (13, 0.25),
                (26, 0.15),
                (14, 0.08),
                (22, 0.02),
                (31, 0.00005),
                (32, 0.00001),
                (21, 0.00002),
            ],
            // Halita e silvita: NaCl domina, com sulfato de cálcio e borato.
            // O argilito intercalado é o ganga que a chuva não dissolve.
            Self::Evaporite => &[
                (17, 0.50),
                (11, 0.35),
                (19, 0.05),
                (12, 0.03),
                (20, 0.03),
                (16, 0.02),
                (8, 0.04),
                (14, 0.03),
                (13, 0.01),
                (26, 0.005),
                (22, 0.001),
                (5, 0.0001),
                (3, 0.00005),
                (35, 0.00005),
                (53, 0.00001),
            ],
            // Calcopirita, pirita, esfalerita e galena.
            Self::HydrothermalSulfide => &[
                (16, 0.35),
                (26, 0.30),
                (29, 0.15),
                (30, 0.10),
                (82, 0.05),
                (47, 0.0005),
                (79, 0.00001),
                (80, 0.00002),
                (48, 0.0001),
                (33, 0.0005),
                (51, 0.00005),
                (52, 0.00001),
                (49, 0.00001),
                (34, 0.00005),
            ],
            // Escória refratária: tungstênio e molibdênio presos em silicato.
            Self::Refractory => &[
                (8, 0.30),
                (14, 0.20),
                (26, 0.20),
                (74, 0.10),
                (13, 0.08),
                (22, 0.04),
                (42, 0.03),
                (33, 0.005),
                (16, 0.005),
                (83, 0.001),
            ],
            // Gelo: H2O é 11% H e 89% O em massa.
            Self::GlacialIce => &[
                (1, 0.11),
                (8, 0.89),
                (6, 0.002),
                (7, 0.0005),
                (18, 0.00005),
                (2, 0.000001),
            ],
            // Regolito lunar: silicato moído mais o que o vento solar plantou.
            Self::IrradiatedRegolith => &[
                (8, 0.45),
                (14, 0.20),
                (26, 0.12),
                (13, 0.08),
                (12, 0.06),
                (22, 0.05),
                (11, 0.005),
                (19, 0.001),
                (2, 0.0001),
                (1, 0.00005),
            ],
            // Ferro-níquel meteórico.
            Self::Chondrite => &[
                (26, 0.85),
                (28, 0.10),
                (27, 0.005),
                (16, 0.01),
                (77, 0.00002),
                (76, 0.00002),
                (78, 0.00002),
                (44, 0.00001),
                (45, 0.000005),
                (15, 0.001),
            ],
            // Xisto betuminoso com uraninita: silicato, querogênio e UO2.
            Self::Uraniferous => &[
                (8, 0.40),
                (14, 0.25),
                (13, 0.08),
                (26, 0.05),
                (19, 0.03),
                (6, 0.05),
                (1, 0.01),
                (92, 0.005),
                (23, 0.0005),
                (42, 0.0002),
                (88, 0.000001),
            ],
            // Liga aeroespacial: a receita da fundição, não a nebulosa.
            Self::PreRuptureArmor => &[
                (22, 0.60),
                (13, 0.20),
                (41, 0.05),
                (50, 0.03),
                (74, 0.02),
                (72, 0.02),
                (94, 0.001),
            ],
        }
    }

    /// Família do bloco. Os ids são as categorias sistêmicas que o motor já
    /// usa: nenhum bloco novo entra por causa da química.
    pub fn of_block(block: u16) -> Option<Self> {
        use super::geology::{
            ANDESITE, ANORTHOSITE, BLUESCHIST, GNEISS, GRANITE, GYPSUM, HALITE, LIMESTONE, MARBLE,
            PERIDOTITE, RHYOLITE, SANDSTONE, SCHIST, SHALE, SULFUR,
        };
        Some(match block {
            GRANITE | GNEISS | RHYOLITE | 12 => Self::Granitic,
            1 | 24 | ANDESITE | ANORTHOSITE => Self::Basaltic,
            PERIDOTITE | BLUESCHIST => Self::Ultramafic,
            LIMESTONE | MARBLE => Self::Carbonate,
            SANDSTONE => Self::Sandstone,
            HALITE | GYPSUM => Self::Evaporite,
            SULFUR => Self::HydrothermalSulfide,
            SCHIST | SHALE => Self::Uraniferous,
            23 | 10 => Self::GlacialIce,
            26 => Self::Laterite,
            // Regolito de corpo sem atmosfera: é nele que o vento solar
            // implanta hidrogênio e hélio-3 ao longo de bilhões de anos.
            5 => Self::IrradiatedRegolith,
            // Basalto estufado e escória: a fração refratária, onde
            // tungstênio e molibdênio sobrevivem ao calor.
            25 => Self::Refractory,
            // Minério de ferro maciço: ferro-níquel com traços de
            // platinoides, a mesma química de um condrito metálico.
            20 => Self::Chondrite,
            // Casco e blindagem de antes da Ruptura: liga, não geologia.
            2 | 3 => Self::PreRuptureArmor,
            _ => return None,
        })
    }
}

/// Física do planeta que entra na equação de partição.
#[derive(Clone, Copy, Debug)]
pub struct Geophysics {
    pub surface_temp_k: f64,
    pub pressure_atm: f64,
    /// Fração da superfície coberta por líquido, 0..1: governa a lixiviação.
    pub hydrosphere: f64,
    /// Campo magnético em gauss: blinda o regolito do vento solar.
    pub magnetic_gauss: f64,
    /// Metalicidade da estrela em dex: quanto metal havia na nebulosa.
    pub metallicity_dex: f64,
    /// Quanto deste mundo virou campo de batalha, 0..1.
    pub war_devastation: f64,
}

impl Geophysics {
    /// Deriva a física do planeta a partir do que o motor já gera, sem
    /// inventar estado novo: tudo sai do seed, da classe e da atmosfera.
    pub fn of_planet(seed: u64) -> Self {
        let air = super::planet::Planet::atmosphere_from_seed(seed);
        let class = super::planet_class::class_of(seed).id;
        let roll = |salt: u64| {
            let h = mix64(seed ^ salt);
            (h >> 11) as f64 / (1_u64 << 53) as f64
        };
        // Mundos com oceano estável têm hidrosfera de verdade; os demais só
        // guardam água em gelo ou nada.
        let hydrosphere = if super::planet_class::sea_of(class).is_some() {
            0.35 + roll(0x4859_4452) * 0.5
        } else {
            roll(0x4859_4453) * 0.12
        };
        Self {
            surface_temp_k: air.surface_temperature_k,
            pressure_atm: air.surface_pressure_pa / 101_325.0,
            hydrosphere,
            // Corpos sem atmosfera quase nunca têm dínamo ativo.
            magnetic_gauss: if air.surface_pressure_pa < 1_000.0 {
                roll(0x4d41_4731) * 0.05
            } else {
                0.1 + roll(0x4d41_4732) * 0.8
            },
            metallicity_dex: -0.65 + roll(0x4d45_5441) * 1.05,
            war_devastation: roll(0x57_4152_5a4f).powi(3),
        }
    }

    /// Geoterma simples: a crosta esquenta com a profundidade.
    pub fn temperature_at(&self, depth_m: f64) -> f64 {
        self.surface_temp_k + depth_m * 0.025
    }
}

/// O que o espectrômetro lê de um bloco.
#[derive(Clone, Debug, PartialEq)]
pub struct Assay {
    pub host: Host,
    /// Elementos em fração mássica normalizada, do mais abundante ao menos.
    /// Como a composição de referência já é a massa do mineral, a fração é
    /// diretamente o rendimento: 0,2 de ferro = 200 kg por tonelada.
    pub yields: Vec<(u8, f64)>,
    /// Energia para processar uma tonelada do material.
    pub energy_kj_per_kg: f64,
    pub hardness_mohs: f64,
    /// 0..1: o quanto o espectrômetro "canta" ao ver raridade aqui.
    pub rarity_ping: f64,
    /// Este bloco guarda uma caixa-preta da Guerra da Ruptura.
    pub blackbox: bool,
}

impl Assay {
    /// Fração mássica de um elemento, 0 se ausente.
    pub fn fraction_of(&self, z: u8) -> f64 {
        self.yields
            .iter()
            .find(|(e, _)| *e == z)
            .map_or(0.0, |(_, w)| *w)
    }
}

/// Largura da janela de condensação, em kelvin. Larga o bastante para que a
/// maioria dos elementos sobreviva à formação de um planeta típico, estreita
/// o bastante para que mundos quentes percam voláteis de verdade.
const SIGMA_T: f64 = 520.0;

/// Elementos cuja fração é a estequiometria do mineral dominante.
///
/// Para eles a nebulosa não decide a proporção: o oxigênio de um granito é o
/// oxigênio do SiO2, e o cálcio de um calcário é o cálcio do CaCO3. Só os
/// traços e os voláteis livres é que sentem a composição do disco.
fn is_mineral_former(host: Host, z: u8) -> bool {
    match host {
        Host::Granitic => matches!(z, 8 | 14 | 13 | 11 | 19 | 20 | 26 | 22),
        Host::Basaltic => matches!(z, 8 | 14 | 13 | 26 | 12 | 20 | 11 | 19 | 22),
        Host::Ultramafic => matches!(z, 8 | 14 | 12 | 26),
        Host::Carbonate => matches!(z, 8 | 20 | 6),
        Host::Sandstone => matches!(z, 8 | 14 | 13 | 19),
        Host::Laterite => matches!(z, 8 | 13 | 26 | 14),
        Host::Evaporite => matches!(z, 11 | 17 | 19 | 12 | 20 | 16),
        Host::HydrothermalSulfide => matches!(z, 16 | 26 | 29 | 30 | 82),
        Host::Refractory => matches!(z, 8 | 14 | 74 | 42 | 26 | 13 | 22),
        Host::GlacialIce => matches!(z, 1 | 8 | 6 | 7),
        Host::IrradiatedRegolith => matches!(z, 8 | 14 | 26 | 22),
        Host::Chondrite => matches!(z, 26..=28),
        Host::Uraniferous => matches!(z, 8 | 14 | 13 | 26 | 19 | 6 | 92),
        Host::PreRuptureArmor => matches!(z, 22 | 13 | 41 | 50 | 74 | 72 | 94),
    }
}

/// Avalia a equação de partição geoquímica neste ponto.
///
/// `W = G_affinity · M_metal · exp(-(T(d) - T_cond)² / 2σ²) · Φ_hydro · Ψ_solar`
///
/// `G_affinity` é a composição de referência da família (a estequiometria do
/// mineral). `M_metal` é a metalicidade da estrela, que modula os traços mas
/// nunca a fórmula: um granito de uma estrela pobre em metais tem menos lítio,
/// não menos oxigênio.
pub fn assay(block: u16, depth_m: f64, geo: &Geophysics, seed: u64, p: Vec3d) -> Option<Assay> {
    assay_host(Host::of_block(block)?, depth_m, geo, seed, p)
}

/// A mesma partição, entrando pela família. Nem toda família tem bloco
/// próprio no mundo ainda — o regolito irradiado é lido pelo espectrômetro
/// da superfície de luas sem atmosfera.
pub fn assay_host(
    host: Host,
    depth_m: f64,
    geo: &Geophysics,
    seed: u64,
    p: Vec3d,
) -> Option<Assay> {
    let t = geo.temperature_at(depth_m);
    // Uma liga pré-Ruptura foi fabricada, não condensada de uma nebulosa:
    // a sua composição é a mesma em qualquer mundo onde o casco caiu.
    let manufactured = host == Host::PreRuptureArmor;
    let mut yields: Vec<(u8, f64)> = Vec::with_capacity(host.affinity().len());
    for &(z, affinity) in host.affinity() {
        let Some(element) = element(z) else { continue };
        // M_metal: a nebulosa de uma estrela pobre em metais entrega menos de
        // tudo que não seja H e He. Como a tabela de afinidade já é a
        // composição a 1× solar, este é o único lugar onde a metalicidade
        // entra — e ela não mexe na estequiometria dos minerais.
        let cosmic = if z <= 2 || manufactured {
            1.0
        } else {
            10.0_f64.powf(geo.metallicity_dex * 0.5)
        };
        // Janela de condensação: um volátil livre não entra na rocha de um
        // mundo quente. Um elemento preso na rede do mineral não tem escolha:
        // o carbono do calcário continua lá a 1.400 K.
        let delta = t - element.condensation_k;
        let bound = is_mineral_former(host, z);
        let window = if manufactured || bound || element.condensation_k <= 0.0 || delta <= 0.0 {
            1.0
        } else {
            (-(delta * delta) / (2.0 * SIGMA_T * SIGMA_T)).exp()
        };
        // Φ_hydro: água líquida lixivia os solúveis e concentra os insolúveis.
        // Um volátil já preso no mineral (o H do gelo, o C do carbonato) não
        // é lixiviado: ele é o mineral. O cloro da halita é a exceção: ele é
        // um sal solúvel, e é justamente o que a salina concentra.
        let volatile_in_mineral = bound
            && element.goldschmidt == Goldschmidt::Atmophile
            && matches!(host, Host::GlacialIce | Host::Carbonate | Host::Uraniferous);
        let hydro = if manufactured || volatile_in_mineral {
            1.0
        } else if host == Host::Evaporite
            && matches!(z, 11 | 12 | 16 | 17 | 19 | 20 | 5 | 9 | 35 | 53)
        {
            // A salina é o destino final do que a chuva lavou de todo o resto.
            1.0 + geo.hydrosphere * 1.6
        } else {
            match element.goldschmidt {
                Goldschmidt::Atmophile => 1.0 + geo.hydrosphere * 0.8,
                Goldschmidt::Lithophile if matches!(z, 5 | 9 | 11 | 19 | 35 | 53) => {
                    1.0 - geo.hydrosphere * 0.55
                }
                Goldschmidt::Chalcophile => 1.0 + geo.hydrosphere * 0.35,
                _ => 1.0,
            }
        };
        // Ψ_solar: sem campo magnético e sem atmosfera, o vento solar implanta
        // voláteis leves direto no regolito. É de onde vem o hélio-3.
        let solar = if host == Host::IrradiatedRegolith && matches!(z, 1 | 2) {
            let shield = (geo.magnetic_gauss * 8.0 + geo.pressure_atm * 4.0).min(1.0);
            0.15 + (1.0 - shield) * 2.2
        } else {
            1.0
        };
        let w = cosmic * affinity * window * hydro * solar;
        if w > 0.0 {
            yields.push((z, w));
        }
    }
    if yields.is_empty() {
        return None;
    }
    let total: f64 = yields.iter().map(|(_, w)| *w).sum();
    for entry in &mut yields {
        entry.1 /= total;
    }
    yields.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    // Raridade: o espectrômetro canta ao ver um elemento raro no cosmos em
    // concentração detectável. Um ppm já acende a luz; 0,1% satura.
    let rarity_ping = yields
        .iter()
        .map(|(z, w)| {
            let scarcity = element(*z).map_or(0.0, |e| (6.0 - e.abundance_log).max(0.0) / 10.0);
            let presence = (w / 1.0e-6).min(1.0).sqrt();
            presence * scarcity
        })
        .sum::<f64>()
        .clamp(0.0, 1.0);
    let hardness = host.hardness_mohs();
    // Caixas-pretas só existem onde houve batalha, e perto da superfície:
    // 2.000 anos de sedimentação não enterram um casco a 200 m.
    let blackbox = geo.war_devastation > 0.35 && depth_m < 24.0 && {
        let cell = [p.x, p.y, p.z].map(|v| (v / 180.0).floor() as i64);
        let h = crate::core::seed::spatial_seed(seed, 0x424c_4b42, cell[0], cell[1], cell[2]);
        (h % 1000) as f64 / 1000.0
    } < geo.war_devastation * 0.06;
    Some(Assay {
        host,
        yields,
        // Quebrar rocha dura e reduzir óxido refratário custa mais energia.
        energy_kj_per_kg: 40.0 + hardness * 95.0,
        hardness_mohs: hardness,
        rarity_ping,
        blackbox,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::geology::{GRANITE, HALITE, LIMESTONE, PERIDOTITE, SANDSTONE};

    fn earthlike() -> Geophysics {
        Geophysics {
            surface_temp_k: 288.0,
            pressure_atm: 1.0,
            hydrosphere: 0.7,
            magnetic_gauss: 0.5,
            metallicity_dex: 0.0,
            war_devastation: 0.0,
        }
    }

    const ORIGIN: Vec3d = Vec3d {
        x: 1.0e6,
        y: 2.0e6,
        z: 3.0e6,
    };

    #[test]
    fn the_element_table_is_sorted_unique_and_physical() {
        let mut last = 0;
        for element in ELEMENTS {
            assert!(element.z > last, "Z fora de ordem em {}", element.symbol);
            last = element.z;
            assert!(!element.symbol.is_empty() && !element.name.is_empty());
            assert!(element.condensation_k >= 0.0);
            assert!(element.abundance_log <= 12.0);
        }
        // O hidrogênio é a referência da escala de abundância.
        assert_eq!(element(1).expect("H").abundance_log, 12.0);
        assert_eq!(
            element(26).expect("Fe").goldschmidt,
            Goldschmidt::Siderophile
        );
        assert_eq!(
            element(16).expect("S").goldschmidt,
            Goldschmidt::Chalcophile
        );
    }

    /// Toda afinidade aponta para um elemento que existe na tabela, senão a
    /// família perde silenciosamente parte da sua química.
    #[test]
    fn every_host_affinity_resolves_to_a_known_element() {
        for host in [
            Host::Granitic,
            Host::Basaltic,
            Host::Ultramafic,
            Host::Carbonate,
            Host::Sandstone,
            Host::Laterite,
            Host::Evaporite,
            Host::HydrothermalSulfide,
            Host::Refractory,
            Host::GlacialIce,
            Host::IrradiatedRegolith,
            Host::Chondrite,
            Host::Uraniferous,
            Host::PreRuptureArmor,
        ] {
            let affinity = host.affinity();
            assert!(!affinity.is_empty(), "{:?} sem química", host);
            for &(z, w) in affinity {
                assert!(element(z).is_some(), "{:?}: Z={z} fora da tabela", host);
                assert!(w > 0.0 && w <= 1.0, "{:?}: peso {w} fora de 0..1", host);
            }
        }
    }

    /// A partição devolve frações mássicas normalizadas e ordenadas.
    #[test]
    fn an_assay_is_a_normalised_ranked_composition() {
        let geo = earthlike();
        for block in [GRANITE, PERIDOTITE, LIMESTONE, SANDSTONE, HALITE] {
            let assay = assay(block, 12.0, &geo, 4242, ORIGIN).expect("bloco com química");
            let total: f64 = assay.yields.iter().map(|(_, w)| *w).sum();
            assert!((total - 1.0).abs() < 1e-9, "{block}: soma {total}");
            for pair in assay.yields.windows(2) {
                assert!(pair[0].1 >= pair[1].1, "{block}: fora de ordem");
            }
            assert!(assay.hardness_mohs > 0.0 && assay.energy_kj_per_kg > 0.0);
            assert!((0.0..=1.0).contains(&assay.rarity_ping));
        }
    }

    /// A química é da família, não do bloco: o granito entrega lítio e o
    /// peridotito entrega cromo, e nenhum dos dois entrega o do outro.
    #[test]
    fn each_host_keeps_its_own_chemistry() {
        let geo = earthlike();
        let granite = assay(GRANITE, 20.0, &geo, 4242, ORIGIN).expect("granito");
        let peridotite = assay(PERIDOTITE, 20.0, &geo, 4242, ORIGIN).expect("peridotito");
        assert!(granite.fraction_of(3) > 0.0, "granito sem lítio");
        assert_eq!(peridotite.fraction_of(3), 0.0, "peridotito com lítio");
        assert!(peridotite.fraction_of(24) > 0.0, "peridotito sem cromo");
        assert_eq!(granite.fraction_of(24), 0.0, "granito com cromo");
    }

    /// A composição de referência é a estequiometria do mineral, não a
    /// abundância da nebulosa. Sem isto, todo silicato vira 95% oxigênio.
    #[test]
    fn reference_compositions_match_their_minerals() {
        let geo = earthlike();
        let granite = assay(GRANITE, 20.0, &geo, 4242, ORIGIN).expect("granito");
        assert!(
            (0.40..0.55).contains(&granite.fraction_of(8)),
            "granito com {:.0}% de oxigênio",
            granite.fraction_of(8) * 100.0
        );
        assert!(
            (0.28..0.40).contains(&granite.fraction_of(14)),
            "granito com {:.0}% de silício",
            granite.fraction_of(14) * 100.0
        );
        // Calcita: 40% Ca, 12% C, 48% O em massa.
        let limestone = assay(LIMESTONE, 20.0, &geo, 4242, ORIGIN).expect("calcário");
        let ca_c = limestone.fraction_of(20) / limestone.fraction_of(6);
        assert!(
            (ca_c - 40.0 / 12.0).abs() < 0.6,
            "Ca/C {ca_c:.2} fora da calcita"
        );
        // Halita: o cloro é majoritário sobre o sódio.
        let halite = assay(HALITE, 8.0, &geo, 4242, ORIGIN).expect("halita");
        assert!(
            halite.fraction_of(17) > halite.fraction_of(11),
            "salina sem cloro dominante"
        );
        // Gelo: H2O é 11% hidrogênio.
        let ice = assay_host(Host::GlacialIce, 1.0, &geo, 4242, ORIGIN).expect("gelo");
        assert!(
            (ice.fraction_of(1) - 0.11).abs() < 0.03,
            "gelo com {:.0}% de hidrogênio",
            ice.fraction_of(1) * 100.0
        );
    }

    /// Φ_hydro: um mundo lavado por água perde os sais da rocha comum e os
    /// concentra na salina. Esse é o efeito que torna a evaporita valiosa.
    #[test]
    fn water_leaches_salts_out_of_rock_and_into_the_evaporite() {
        let dry = Geophysics {
            hydrosphere: 0.0,
            ..earthlike()
        };
        let wet = Geophysics {
            hydrosphere: 0.9,
            ..earthlike()
        };
        let sodium = |geo: &Geophysics, block: u16| {
            assay(block, 8.0, geo, 4242, ORIGIN)
                .expect("bloco")
                .fraction_of(11)
        };
        assert!(
            sodium(&wet, GRANITE) < sodium(&dry, GRANITE),
            "a água deveria lixiviar sódio do granito"
        );
        assert!(
            sodium(&wet, HALITE) > sodium(&dry, HALITE),
            "a salina deveria concentrar sódio num mundo úmido"
        );
    }

    /// A janela de condensação: um mundo escaldante não retém voláteis.
    ///
    /// O enxofre de um sulfeto está preso na rede (FeS, CuFeS2) e não
    /// evapora; quem foge é o volátil livre, como o mercúrio.
    #[test]
    fn a_scorching_world_loses_its_volatiles() {
        let temperate = earthlike();
        let scorching = Geophysics {
            surface_temp_k: 1_400.0,
            ..earthlike()
        };
        let mercury = |geo: &Geophysics| {
            assay(crate::universe::geology::SULFUR, 5.0, geo, 4242, ORIGIN)
                .expect("sulfeto")
                .fraction_of(80)
        };
        assert!(
            mercury(&scorching) < mercury(&temperate) * 0.5,
            "mercúrio deveria evaporar de um mundo a 1400 K"
        );
    }

    /// Ψ_solar: hélio-3 só se acumula onde não há campo nem atmosfera.
    #[test]
    fn helium_three_needs_a_bare_irradiated_surface() {
        let bare = Geophysics {
            magnetic_gauss: 0.0,
            pressure_atm: 0.0,
            ..earthlike()
        };
        let shielded = Geophysics {
            magnetic_gauss: 0.5,
            pressure_atm: 1.0,
            ..earthlike()
        };
        // O regolito não tem bloco próprio ainda: entra pela família.
        let helium = |geo: &Geophysics| {
            assay_host(Host::IrradiatedRegolith, 0.5, geo, 4242, ORIGIN)
                .expect("regolito")
                .fraction_of(2)
        };
        assert!(
            helium(&bare) > helium(&shielded) * 2.0,
            "o vento solar deveria implantar muito mais hélio numa lua nua"
        );
    }

    /// Caixas-pretas só aparecem em mundos que foram campo de batalha, e
    /// perto da superfície.
    #[test]
    fn blackboxes_only_exist_in_shallow_war_torn_ground() {
        let peaceful = Geophysics {
            war_devastation: 0.0,
            ..earthlike()
        };
        let battlefield = Geophysics {
            war_devastation: 1.0,
            ..earthlike()
        };
        let count = |geo: &Geophysics, depth: f64| {
            (0..4_000)
                .filter(|i| {
                    let p = Vec3d::new(f64::from(*i) * 190.0, 2.0e6, 3.0e6);
                    assay(GRANITE, depth, geo, 4242, p).is_some_and(|a| a.blackbox)
                })
                .count()
        };
        assert_eq!(count(&peaceful, 4.0), 0, "mundo em paz não tem destroços");
        assert!(
            count(&battlefield, 4.0) > 0,
            "campo de batalha sem destroços"
        );
        assert_eq!(
            count(&battlefield, 120.0),
            0,
            "destroços de 2.000 anos não estão a 120 m"
        );
    }

    /// Toda família tem pelo menos um bloco real que a produz: uma família
    /// sem bloco é química que o jogador nunca encontra.
    #[test]
    fn every_host_family_is_reachable_from_a_real_block() {
        use std::collections::BTreeSet;
        let mut found = BTreeSet::new();
        for block in 0..=400_u16 {
            if let Some(host) = Host::of_block(block) {
                found.insert(format!("{host:?}"));
            }
        }
        for host in [
            Host::Granitic,
            Host::Basaltic,
            Host::Ultramafic,
            Host::Carbonate,
            Host::Sandstone,
            Host::Laterite,
            Host::Evaporite,
            Host::HydrothermalSulfide,
            Host::Refractory,
            Host::GlacialIce,
            Host::IrradiatedRegolith,
            Host::Chondrite,
            Host::Uraniferous,
            Host::PreRuptureArmor,
        ] {
            assert!(
                found.contains(&format!("{host:?}")),
                "{host:?} não é produzida por nenhum bloco"
            );
        }
    }

    /// O casco pré-Ruptura não é geologia: ele não obedece à janela de
    /// condensação, porque foi fabricado, não condensado de uma nebulosa.
    #[test]
    fn salvaged_hull_keeps_its_alloy_on_any_world() {
        let cold = Geophysics {
            surface_temp_k: 60.0,
            ..earthlike()
        };
        let scorching = Geophysics {
            surface_temp_k: 1_500.0,
            ..earthlike()
        };
        let titanium = |geo: &Geophysics| {
            assay(2, 1.0, geo, 4242, ORIGIN)
                .expect("chapa de titânio")
                .fraction_of(22)
        };
        assert!(titanium(&cold) > 0.0);
        assert!(
            (titanium(&cold) - titanium(&scorching)).abs() < 1e-9,
            "a liga não deveria variar com a temperatura do planeta"
        );
    }

    #[test]
    #[ignore = "diagnostic probe"]
    fn probe_real_planet_chemistry() {
        let nav = crate::navigation::MothershipNavigationController::new(4242);
        for planet in nav.planets().iter().take(4) {
            let geo = Geophysics::of_planet(planet.seed);
            let g = crate::universe::planet::PlanetGenerator::new(planet.seed);
            eprintln!(
                "\n== planeta {} · classe {} · {:.0} K · {:.2} atm · hidro {:.2} · guerra {:.2}",
                planet.seed,
                crate::universe::planet_class::class_of(planet.seed).id,
                geo.surface_temp_k,
                geo.pressure_atm,
                geo.hydrosphere,
                geo.war_devastation
            );
            let mut seen = std::collections::BTreeMap::<String, usize>::new();
            for i in 0..240 {
                let y = 1.0 - 2.0 * (f64::from(i) + 0.5) / 240.0;
                let r = (1.0 - y * y).sqrt();
                let a = f64::from(i) * 2.399_963;
                let d = Vec3d::new(r * a.cos(), y, r * a.sin());
                let column = g.column(d, planet.radius_m);
                for depth in [6.0, 40.0] {
                    let rr = column.ground() - depth;
                    let p = Vec3d::new(d.x * rr, d.y * rr, d.z * rr);
                    let rock = g.voxel_in_column(p, planet.radius_m, &column).id;
                    if let Some(a) = assay(rock, depth, &geo, planet.seed, p) {
                        let top: Vec<String> = a
                            .yields
                            .iter()
                            .take(4)
                            .filter_map(|(z, w)| {
                                element(*z).map(|e| format!("{}{:.0}%", e.symbol, w * 100.0))
                            })
                            .collect();
                        *seen
                            .entry(format!("{:?} [{}]", a.host, top.join(" ")))
                            .or_insert(0) += 1;
                    }
                }
            }
            for (what, n) in &seen {
                eprintln!("  x{n:<4} {what}");
            }
        }
    }

    /// A física do planeta sai do motor, não de estado novo, e é estável.
    #[test]
    fn planet_geophysics_is_deterministic_and_bounded() {
        let nav = crate::navigation::MothershipNavigationController::new(4242);
        for planet in nav.planets().iter().take(8) {
            let a = Geophysics::of_planet(planet.seed);
            let b = Geophysics::of_planet(planet.seed);
            assert_eq!(a.hydrosphere, b.hydrosphere);
            assert!((0.0..=1.0).contains(&a.hydrosphere));
            assert!((0.0..=1.0).contains(&a.war_devastation));
            assert!(a.magnetic_gauss >= 0.0 && a.surface_temp_k > 0.0);
            assert!(a.temperature_at(100.0) > a.temperature_at(0.0));
        }
    }
}
