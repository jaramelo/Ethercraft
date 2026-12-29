//! Genoma procedural de plantas. A linhagem (ordem, família e gênero da
//! taxonomia) define os intervalos possíveis de cada parâmetro e a semente
//! da espécie escolhe os valores. Um pinheiro nunca tem copa de palmeira e
//! uma palmeira nunca tem agulhas.
use super::biome::Biome;
use super::taxonomy::Taxon;
use crate::core::seed::{mix64, unit_float};

/// Paletas de folha: as quatro primeiras repetem as antigas.
pub const LEAF_COLORS: [(&str, [f32; 3]); 20] = [
    ("verde", [0.19, 0.42, 0.24]),
    ("púrpura", [0.34, 0.16, 0.39]),
    ("ocre", [0.48, 0.37, 0.12]),
    ("verde-azulada", [0.13, 0.40, 0.38]),
    ("verde-escura", [0.09, 0.26, 0.13]),
    ("verde-limão", [0.42, 0.58, 0.16]),
    ("amarela", [0.72, 0.62, 0.12]),
    ("dourada", [0.66, 0.45, 0.10]),
    ("laranja", [0.70, 0.32, 0.08]),
    ("vermelha", [0.58, 0.12, 0.10]),
    ("carmim", [0.44, 0.06, 0.18]),
    ("magenta", [0.58, 0.16, 0.48]),
    ("azul", [0.14, 0.26, 0.62]),
    ("ciano", [0.12, 0.52, 0.60]),
    ("azul-escura", [0.08, 0.12, 0.34]),
    ("prateada", [0.62, 0.66, 0.64]),
    ("floração rosada", [0.86, 0.52, 0.64]),
    ("floração creme", [0.88, 0.85, 0.70]),
    ("bioluminescente ciano", [0.16, 0.90, 0.84]),
    ("bioluminescente âmbar", [0.94, 0.70, 0.22]),
];

/// Leaf colour under a given star. Photosynthetic pigment tunes to the light
/// that reaches the ground: under a red dwarf, near-black purples and deep
/// blues absorb every photon; under a blue-white star, cyan, blue and silver
/// leaves reflect the excess. Only green photosynthetic leaves adapt;
/// blossoms, autumn hues and bioluminescent canopies keep their colour.
/// `roll` picks the shade; pass a value stable per planet and species.
pub fn star_leaf(leaf: u8, star: super::star_system::StarKind, roll: u64) -> u8 {
    use super::star_system::StarKind;
    if !matches!(leaf, 0 | 3 | 4 | 5) {
        return leaf;
    }
    let family: &[u8] = match star {
        StarKind::YellowDwarf => return leaf,
        // púrpura, azul-escura, carmim, verde-escura, magenta
        StarKind::RedDwarf => &[1, 14, 10, 4, 11],
        // ciano, azul, prateada, verde-azulada
        StarKind::BlueWhite => &[13, 12, 15, 3],
    };
    family[(roll % family.len() as u64) as usize]
}

/// Neighbouring leaf colour, `step` places away in *colour* space.
///
/// `LEAF_COLORS` is a categorical list, not a hue wheel: index 0 is green and
/// index 1 is purple. Rotating the raw index therefore throws a jungle into
/// violet. This walks the palette ordered by RGB distance instead, so a
/// regional variant shifts a green canopy through the other greens and only
/// reaches a distant hue at the far end of the range.
pub fn nearby_leaf(leaf: u8, step: i8) -> u8 {
    use std::sync::OnceLock;
    static ORDER: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    let order = ORDER.get_or_init(|| {
        (0..LEAF_COLORS.len())
            .map(|i| {
                let base = LEAF_COLORS[i].1;
                let count = if i < 16 { 16 } else { LEAF_COLORS.len() };
                let mut rest: Vec<u8> = (0..count as u8).collect();
                rest.sort_by(|a, b| {
                    let d = |x: &u8| {
                        let c = LEAF_COLORS[usize::from(*x)].1;
                        (0..3).map(|k| (c[k] - base[k]).powi(2)).sum::<f32>()
                    };
                    d(a).total_cmp(&d(b))
                });
                rest
            })
            .collect()
    });
    let row = &order[usize::from(leaf) % LEAF_COLORS.len()];
    row[(step.unsigned_abs() as usize) % row.len()]
}

#[cfg(test)]
mod leaf_shift_tests {
    use super::*;

    #[test]
    fn starlight_recolours_only_green_leaves() {
        use crate::universe::star_system::StarKind;
        for roll in 0..20 {
            assert_eq!(star_leaf(0, StarKind::YellowDwarf, roll), 0);
            assert!([1, 14, 10, 4, 11].contains(&star_leaf(0, StarKind::RedDwarf, roll)));
            assert!([13, 12, 15, 3].contains(&star_leaf(5, StarKind::BlueWhite, roll)));
            // Blossoms and bioluminescent canopies keep their hue.
            assert_eq!(star_leaf(16, StarKind::RedDwarf, roll), 16);
            assert_eq!(star_leaf(18, StarKind::BlueWhite, roll), 18);
        }
    }

    /// A regional shift must stay inside the colour neighbourhood: a green
    /// canopy may drift to another green, never to purple. The raw index
    /// rotation this replaced turned equatorial jungles violet.
    #[test]
    fn a_leaf_shift_stays_in_its_colour_neighbourhood() {
        const PURPLE: u8 = 1;
        for leaf in 0..LEAF_COLORS.len() as u8 {
            let base = LEAF_COLORS[usize::from(leaf)].1;
            assert_eq!(nearby_leaf(leaf, 0), leaf, "passo 0 deve ser identidade");
            let mut last = 0.0_f32;
            for step in 0..4_i8 {
                let got = nearby_leaf(leaf, step);
                let c = LEAF_COLORS[usize::from(got)].1;
                let d = (0..3).map(|k| (c[k] - base[k]).powi(2)).sum::<f32>();
                assert!(d >= last - 1e-6, "vizinhos fora de ordem em {leaf}");
                last = d;
            }
        }
        // The two greens must never reach purple within the variant range.
        for green in [0_u8, 4] {
            for step in -3..=3_i8 {
                assert_ne!(
                    nearby_leaf(green, step),
                    PURPLE,
                    "verde {green} virou púrpura com passo {step}"
                );
            }
        }
    }
}

/// Diferença cromática ao quadrado, com o brilho em segundo plano.
///
/// Comparar RGB cru faz uma areia clara casar com folha prateada só porque as
/// duas são claras. O pigmento é a matiz: o alvo e a folha são centralizados
/// na própria luminância antes da comparação, e o brilho entra só como
/// desempate. É o que faz um deserto de areia escolher ocre, não prata.
fn pigment_gap(a: [f32; 3], b: [f32; 3]) -> f32 {
    let mean = |c: [f32; 3]| (c[0] + c[1] + c[2]) / 3.0;
    let (ma, mb) = (mean(a), mean(b));
    let chroma: f32 = (0..3).map(|k| ((a[k] - ma) - (b[k] - mb)).powi(2)).sum();
    chroma + 0.05 * (ma - mb).powi(2)
}

/// Índice de `LEAF_COLORS` mais próximo de uma cor de pigmento.
pub fn nearest_leaf(rgb: [f32; 3]) -> u8 {
    let mut best = 0_u8;
    let mut best_gap = f32::MAX;
    for (index, (_, colour)) in LEAF_COLORS.iter().take(16).enumerate() {
        let gap = pigment_gap(rgb, *colour);
        if gap < best_gap {
            best_gap = gap;
            best = index as u8;
        }
    }
    best
}

/// Pigmento fotossintético dominante de um bioma.
///
/// A cor autorada do bioma é a do tapete que cobre o chão; a copa usa o mesmo
/// pigmento porque as duas vivem sob a mesma estrela. O clima só inclina o
/// tom: frio puxa para o azul, seca puxa para o ocre e calor úmido aprofunda
/// o verde. Biomas sem matiz (gelo, metal, regolito) não têm pigmento
/// autorado, então o clima escolhe a banda inteira.
pub fn biome_leaf(biome: Biome) -> u8 {
    let def = biome.def();
    let temperature = def.temperature as f32;
    let humidity = def.humidity as f32;
    let base = biome.color_rgb();
    let max = base.iter().copied().fold(f32::MIN, f32::max);
    let min = base.iter().copied().fold(f32::MAX, f32::min);
    if max - min < 0.05 {
        return if temperature < 0.38 {
            3 // frio: verde-azulado
        } else if humidity < 0.34 {
            2 // quente e seco: ocre
        } else {
            0 // temperado e úmido: verde
        };
    }
    let cold = ((0.42 - temperature) * 2.4).clamp(0.0, 0.35);
    let dry = ((0.40 - humidity) * 2.2).clamp(0.0, 0.35);
    let hot_wet = ((temperature - 0.58) * 3.0).max(0.0) * ((humidity - 0.45) * 3.0).max(0.0);
    let mut tinted = base;
    tinted[0] = (tinted[0] + dry * 0.16 - cold * 0.06 - hot_wet * 0.05).clamp(0.0, 1.0);
    tinted[1] = (tinted[1] + dry * 0.08 - hot_wet * 0.06).clamp(0.0, 1.0);
    tinted[2] = (tinted[2] + cold * 0.20 - hot_wet * 0.05).clamp(0.0, 1.0);
    nearest_leaf(tinted)
}

/// Folha de uma linhagem sob o pigmento local.
///
/// A linhagem define o repertório — uma conífera não ganha folha de palmeira —
/// mas a biosfera local define o pigmento dominante. O sorteio é ponderado
/// pela distância cromática: a cor mais próxima domina, as vizinhas ainda
/// aparecem. Se o repertório inteiro está longe do pigmento local, a copa
/// converge para ele; é o que impede uma linhagem anômala de pintar de azul
/// uma selva verde.
pub fn local_leaf(leaves: &[u8], base: u8, roll: f64) -> u8 {
    /// Raio de convergência em distância RGB ao quadrado (~0,32 por canal).
    const RADIUS: f32 = 0.10;
    let target = LEAF_COLORS[usize::from(base)].1;
    let gap = |leaf: u8| {
        let c = LEAF_COLORS[usize::from(leaf)].1;
        (0..3).map(|k| (c[k] - target[k]).powi(2)).sum::<f32>()
    };
    let mut ranked: Vec<(f32, u8)> = leaves.iter().copied().map(|l| (gap(l), l)).collect();
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    if ranked[0].0 > RADIUS {
        return if roll < 0.72 {
            base
        } else {
            nearby_leaf(base, 1)
        };
    }
    let within: Vec<(f32, u8)> = ranked.into_iter().filter(|(d, _)| *d <= RADIUS).collect();
    let weights: Vec<f32> = within.iter().map(|(d, _)| 1.0 / (0.012 + d)).collect();
    let total: f32 = weights.iter().sum();
    let mut point = (roll as f32).clamp(0.0, 0.999_999) * total;
    for (weight, (_, leaf)) in weights.iter().zip(within.iter()) {
        point -= weight;
        if point <= 0.0 {
            return *leaf;
        }
    }
    within.last().map_or(base, |(_, leaf)| *leaf)
}

/// Paletas de casca: as quatro primeiras repetem as antigas.
pub const BARK_COLORS: [(&str, [f32; 3]); 8] = [
    ("marrom", [0.32, 0.23, 0.16]),
    ("cinza", [0.36, 0.32, 0.30]),
    ("vinho", [0.28, 0.16, 0.19]),
    ("verde-musgo", [0.20, 0.29, 0.27]),
    ("branca", [0.74, 0.72, 0.66]),
    ("negra", [0.10, 0.09, 0.09]),
    ("ruiva", [0.46, 0.22, 0.12]),
    ("cinza-azulada", [0.26, 0.30, 0.38]),
];

/// Cores de flor, como índices de `LEAF_COLORS`.
const FLOWER_COLORS: [u8; 5] = [6, 8, 9, 11, 15];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stature {
    Dwarf,
    Low,
    Tall,
    Giant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crown {
    Sphere,
    Cone,
    Umbrella,
    Tiers,
    Weeping,
    Palm,
    Column,
    Fungiform,
    Coral,
    /// Flat-topped dome (umbrella-thorn acacia, savanna trees).
    Domed,
    /// Tall oval (beech, eucalyptus, young magnolia).
    Oval,
    /// Spreading irregular crown with satellite lobes (live oak, fig).
    Irregular,
    /// Flame/spindle teardrop (young spruce, fastigiate poplar).
    Candela,
    /// Dichotomous forking stems ending in clusters (dragon tree).
    Dichotomous,
    /// Wetland dome on arching prop roots (mangrove, banyan figs).
    Mangrove,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlantGenome {
    pub stature: Stature,
    pub height_m: f64,
    pub trunks: u8,
    /// Curvatura: deslocamento do topo do tronco em fração da altura.
    pub lean: f64,
    pub trunk_radius_m: f64,
    pub crown: Crown,
    pub crown_m: f64,
    /// Altura, em fração do tronco, onde a copa começa.
    pub crown_base: f64,
    /// 0 = copa rala, 1 = fechada.
    pub density: f64,
    pub leaf: u8,
    pub bark: u8,
    pub needles: bool,
    /// Comprimento dos cipós em metros; 0 = sem cipós.
    pub vines_m: f64,
    /// Cor das flores, quando floresce.
    pub flowers: Option<u8>,
}

/// Faixas permitidas por linhagem.
struct Lineage {
    statures: &'static [Stature],
    crowns: Vec<Crown>,
    trunks: (u8, u8),
    lean: f64,
    needles: bool,
    vines: f64,
    flowers: f64,
    leaves: &'static [u8],
    barks: &'static [u8],
}

const GREENS: &[u8] = &[0, 3, 4, 5];
const ANY_LEAF: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const EXOTIC: &[u8] = &[1, 6, 9, 10, 11, 12, 13, 14, 15];

/// `rich` adds the v10 crown architectures; frozen universes pass `false`
/// and keep exactly the historical repertoire.
fn lineage(taxon: &Taxon, rich: bool) -> Lineage {
    use Crown::*;
    use Stature::*;
    let l = |statures, crowns: &[Crown], trunks, lean, needles, vines, flowers, leaves, barks| Lineage {
        statures,
        crowns: crowns.to_vec(),
        trunks,
        lean,
        needles,
        vines,
        flowers,
        leaves,
        barks,
    };
    let mut line = match taxon.genus {
        "Quercus" => l(
            &[Tall, Giant],
            &[Sphere, Umbrella, Domed, Irregular],
            (1, 2),
            0.15,
            false,
            0.3,
            0.0,
            GREENS,
            &[0, 1, 6],
        ),
        "Magnolia" => l(
            &[Low, Tall],
            &[Sphere, Weeping, Oval],
            (1, 3),
            0.12,
            false,
            0.2,
            0.8,
            ANY_LEAF,
            &[1, 4, 2],
        ),
        "Ficus" => l(
            &[Tall, Giant],
            &[Sphere, Umbrella, Weeping, Domed, Irregular, Mangrove],
            (1, 4),
            0.2,
            false,
            0.9,
            0.2,
            GREENS,
            &[1, 3, 7],
        ),
        "Ginkgo" => l(
            &[Tall],
            &[Column, Sphere, Oval],
            (1, 1),
            0.05,
            false,
            0.0,
            0.0,
            &[5, 6, 7],
            &[1, 0],
        ),
        "Pinus" | "Cedrus" | "Agathis" | "Podocarpus" => l(
            &[Tall, Giant],
            &[Cone, Umbrella, Candela],
            (1, 1),
            0.18,
            true,
            0.1,
            0.0,
            &[0, 3, 4],
            &[6, 0, 2],
        ),
        "Picea" | "Larix" | "Sequoia" | "Juniperus" | "Taxus" => l(
            &[Tall, Giant],
            &[Cone, Column, Candela],
            (1, 1),
            0.04,
            true,
            0.0,
            0.0,
            &[4, 3],
            &[0, 5, 1],
        ),
        "Araucaria" => l(
            &[Giant],
            &[Tiers, Candela],
            (1, 1),
            0.04,
            true,
            0.0,
            0.0,
            &[4, 0, 3],
            &[0, 1],
        ),
        "Acacia" => l(
            &[Low, Tall],
            &[Umbrella, Domed],
            (1, 3),
            0.25,
            false,
            0.0,
            0.5,
            &[0, 5, 2, 7],
            &[0, 6, 5],
        ),
        "Cyathea" => l(
            &[Low, Tall],
            &[Palm],
            (1, 1),
            0.1,
            false,
            0.3,
            0.0,
            &[0, 5, 3],
            &[5, 0, 3],
        ),
        "Cycas" => l(
            &[Dwarf, Low],
            &[Palm],
            (1, 3),
            0.1,
            false,
            0.0,
            0.3,
            &[4, 0, 2],
            &[1, 0],
        ),
        "Cocos" | "Euterpe" | "Mauritia" => l(
            &[Tall],
            &[Palm],
            (1, 2),
            0.45,
            false,
            0.0,
            0.1,
            &[0, 5, 7],
            &[1, 4, 0],
        ),
        "Welwitschia" => l(
            &[Dwarf],
            &[Sphere, Palm, Dichotomous],
            (1, 2),
            0.0,
            false,
            0.0,
            0.6,
            &[2, 4, 7],
            &[0, 6],
        ),
        "Yucca" => l(
            &[Dwarf, Low],
            &[Palm, Column],
            (1, 4),
            0.25,
            true,
            0.0,
            0.7,
            &[3, 5, 15],
            &[1, 4],
        ),
        // v10: reino Fungi e flores, gerados como árvores minúsculas.
        "Amanita" => l(&[Dwarf, Low], &[Fungiform, Domed], (1, 1), 0.05, false, 0.0, 0.0, &[6, 8, 9, 15], &[0, 3]),
        "Boletus" => l(&[Dwarf, Low], &[Fungiform, Sphere], (1, 1), 0.08, false, 0.0, 0.0, &[7, 2, 8], &[0, 1]),
        "Trametes" => l(&[Dwarf], &[Tiers, Umbrella], (1, 1), 0.0, false, 0.0, 0.0, &[3, 4], &[1, 2]),
        "Morchella" => l(&[Dwarf, Low], &[Column, Fungiform], (1, 1), 0.05, false, 0.0, 0.0, &[2, 6], &[0, 4]),
        "Clathrus" => l(&[Dwarf], &[Coral, Sphere], (1, 1), 0.1, false, 0.0, 0.6, &[9, 10, 8], &[0, 2]),
        "Cladonia" => l(&[Dwarf], &[Coral, Tiers], (1, 2), 0.1, false, 0.0, 0.0, &[3, 14], &[0, 1]),
        "Mycena" => l(&[Dwarf], &[Fungiform, Umbrella], (1, 1), 0.15, false, 0.0, 0.0, &[13, 19], &[0, 3]),
        "Hericium" => l(&[Low], &[Weeping, Column], (1, 1), 0.05, false, 0.2, 0.0, &[15, 14], &[0, 5]),
        "Rosa" => l(&[Dwarf, Low], &[Sphere, Domed], (1, 2), 0.1, false, 0.0, 0.9, &[8, 9, 11, 6], &[0, 2]),
        "Orchis" => l(&[Dwarf], &[Tiers, Umbrella], (1, 1), 0.08, false, 0.0, 0.95, &[11, 1, 6], &[0, 3]),
        "Helianthus" => l(&[Low], &[Sphere, Domed], (1, 1), 0.15, false, 0.0, 0.9, &[6, 8], &[1, 2]),
        "Nymphaea" => l(&[Dwarf], &[Umbrella, Sphere], (1, 2), 0.0, false, 0.0, 0.85, &[3, 13], &[0, 4]),
        "Protea" => l(&[Low], &[Domed, Sphere], (1, 2), 0.1, false, 0.0, 0.8, &[8, 10, 11], &[0, 2]),
        "Lupinus" => l(&[Low], &[Candela, Tiers], (1, 1), 0.12, false, 0.0, 0.9, &[6, 5, 7], &[0, 1]),
        "Coronaflora" => l(&[Dwarf, Low], &[Tiers, Coral], (1, 3), 0.1, false, 0.0, 0.9, EXOTIC, &[2, 5, 7]),
        "Mellithallus" => l(&[Low], &[Umbrella, Weeping], (1, 2), 0.2, false, 0.3, 0.8, EXOTIC, &[1, 6]),
        // Linhagens anômalas: formas extremas e cores fora do verde.
        "Umbracula" => l(
            &[Tall, Giant],
            &[Umbrella, Weeping, Tiers],
            (1, 4),
            0.3,
            false,
            0.8,
            0.4,
            EXOTIC,
            &[2, 5, 7],
        ),
        "Petradendron" => l(
            &[Low, Tall, Giant],
            &[Column, Cone, Candela, Dichotomous],
            (1, 2),
            0.1,
            true,
            0.0,
            0.0,
            &[15, 14, 12, 13],
            &[1, 5, 7],
        ),
        "Stromboplax" => l(
            &[Dwarf, Low, Tall],
            &[Tiers, Palm, Irregular],
            (1, 3),
            0.35,
            false,
            0.4,
            0.6,
            EXOTIC,
            &[2, 6, 3],
        ),
        _ => l(
            &[Low, Tall],
            &[Sphere, Cone, Umbrella, Domed, Oval, Irregular, Candela],
            (1, 2),
            0.15,
            false,
            0.2,
            0.2,
            ANY_LEAF,
            &[0, 1, 2, 3],
        ),
    };
    if !rich {
        // The v10 additions were appended to each list, so filtering them
        // restores the historical list exactly (same order, same length).
        line.crowns.retain(|c| {
            matches!(
                c,
                Sphere | Cone | Umbrella | Tiers | Weeping | Palm | Column | Fungiform | Coral
            )
        });
    }
    line
}

/// Genoma de uma árvore: igual para todos os indivíduos da espécie.
///
/// Sem bioma, a linhagem escolhe livremente dentro do próprio repertório.
/// `tree_in` é o caminho do mundo real; esta porta fica para testes e
/// ferramentas que comparam linhagens fora de um planeta.
#[allow(dead_code)]
pub fn tree(taxon: &Taxon, id: u64) -> PlantGenome {
    build(taxon, id, None, true)
}

/// Genoma de uma árvore no bioma: o pigmento local decide qual cor da
/// linhagem domina, sem trocar a forma nem a identidade da espécie.
pub fn tree_in(biome: Biome, taxon: &Taxon, id: u64) -> PlantGenome {
    build(taxon, id, Some(biome_leaf(biome)), true)
}

/// Version-aware entry used by the world: frozen universes (`rich = false`)
/// keep the historical crowns and therefore the same chunks.
pub fn tree_in_version(biome: Biome, taxon: &Taxon, id: u64, rich: bool) -> PlantGenome {
    build(taxon, id, Some(biome_leaf(biome)), rich)
}

fn build(taxon: &Taxon, id: u64, base_leaf: Option<u8>, rich: bool) -> PlantGenome {
    let g = |i: u64| {
        unit_float(mix64(
            id ^ i.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x504c_414e,
        ))
    };
    let pick =
        |options_len: usize, i: u64| ((g(i) * options_len as f64) as usize).min(options_len - 1);
    let line = lineage(taxon, rich);
    let stature = line.statures[pick(line.statures.len(), 1)];
    let height_m = match stature {
        Stature::Dwarf => 2.0 + g(2) * 2.0,
        Stature::Low => 4.5 + g(2) * 3.5,
        Stature::Tall => 9.0 + g(2) * 7.0,
        Stature::Giant => 17.0 + g(2) * 9.0,
    };
    let crown = line.crowns[pick(line.crowns.len(), 3)];
    let span = u64::from(line.trunks.1 - line.trunks.0) + 1;
    let trunks = line.trunks.0 + (g(4) * span as f64).min(span as f64 - 1.0) as u8;
    let crown_m = match crown {
        Crown::Column => 1.2 + g(5) * 1.2,
        Crown::Cone => 1.8 + g(5) * 1.8 + height_m * 0.08,
        Crown::Palm => 2.5 + g(5) * 2.5,
        Crown::Umbrella => 3.0 + g(5) * 3.5,
        Crown::Domed => 3.2 + g(5) * 3.2,
        Crown::Oval => 1.6 + g(5) * 1.8,
        Crown::Irregular => 2.6 + g(5) * 3.4,
        Crown::Candela => 1.4 + g(5) * 1.4 + height_m * 0.04,
        Crown::Dichotomous => 2.4 + g(5) * 2.2,
        Crown::Mangrove => 2.8 + g(5) * 2.8,
        _ => 2.2 + g(5) * 3.0 + height_m * 0.05,
    };
    PlantGenome {
        stature,
        height_m,
        trunks,
        lean: line.lean * g(6),
        trunk_radius_m: (0.35 + g(7) * 0.25) * (height_m / 10.0).clamp(0.6, 1.8)
            / f64::from(trunks).sqrt(),
        crown,
        crown_m,
        crown_base: match crown {
            Crown::Cone | Crown::Column | Crown::Candela => 0.2 + g(8) * 0.2,
            Crown::Tiers => 0.35 + g(8) * 0.2,
            _ => 0.55 + g(8) * 0.2,
        },
        density: 0.55 + g(9) * 0.45,
        leaf: base_leaf.map_or_else(
            || line.leaves[pick(line.leaves.len(), 10)],
            |base| local_leaf(line.leaves, base, g(10)),
        ),
        bark: line.barks[pick(line.barks.len(), 11)],
        needles: line.needles,
        vines_m: if g(12) < line.vines {
            2.0 + g(13) * 5.0
        } else {
            0.0
        },
        flowers: (g(14) < line.flowers).then(|| FLOWER_COLORS[pick(FLOWER_COLORS.len(), 15)]),
    }
}

impl PlantGenome {
    /// Ficha legível: "alta, 3 troncos, curvada, copa em guarda-chuva...".
    pub fn describe(&self) -> String {
        let mut parts = vec![
            match self.stature {
                Stature::Dwarf => "anã",
                Stature::Low => "baixa",
                Stature::Tall => "alta",
                Stature::Giant => "gigante",
            }
            .to_string(),
            if self.trunks == 1 {
                "1 tronco".to_string()
            } else {
                format!("{} troncos", self.trunks)
            },
        ];
        if self.lean > 0.12 {
            parts.push("curvada".into());
        }
        parts.push(
            match self.crown {
                Crown::Sphere => "copa redonda",
                Crown::Cone => "copa cônica",
                Crown::Umbrella => "copa em guarda-chuva",
                Crown::Tiers => "copa em andares",
                Crown::Weeping => "copa chorona",
                Crown::Palm => "folhas em leque",
                Crown::Column => "copa em coluna",
                Crown::Fungiform => "copa fungiforme",
                Crown::Coral => "copa coraliforme",
                Crown::Domed => "copa em domo",
                Crown::Oval => "copa oval",
                Crown::Irregular => "copa irregular",
                Crown::Candela => "copa em chama",
                Crown::Dichotomous => "copa dicotômica",
                Crown::Mangrove => "copa de mangue",
            }
            .into(),
        );
        parts.push(format!(
            "{} {}",
            if self.needles { "agulhas" } else { "folhas" },
            LEAF_COLORS[usize::from(self.leaf)].0
        ));
        parts.push(format!("casca {}", BARK_COLORS[usize::from(self.bark)].0));
        if self.vines_m > 0.0 {
            parts.push("cipós".into());
        }
        if let Some(flower) = self.flowers {
            parts.push(format!("flores {}", LEAF_COLORS[usize::from(flower)].0));
        }
        parts.push(format!("{:.0} m", self.height_m));
        parts.join(", ")
    }

    /// Centro do tronco `t` na altura `h`, no plano tangente (a, b).
    pub fn trunk_center(&self, t: u8, h: f64, salt: u64) -> (f64, f64) {
        let spread = if self.trunks > 1 {
            self.trunk_radius_m * 2.2
        } else {
            0.0
        };
        let angle = f64::from(t) / f64::from(self.trunks) * std::f64::consts::TAU
            + (salt & 255) as f64 * 0.0245;
        let lean_angle = angle
            + if self.trunks == 1 {
                (salt >> 8 & 255) as f64 * 0.0245
            } else {
                0.0
            };
        // Curvatura quadrática: o tronco sai reto e se inclina no alto.
        let bend = self.lean * self.height_m * (h / self.height_m).clamp(0.0, 1.0).powi(2);
        let outward = spread + bend;
        (lean_angle.cos() * outward, lean_angle.sin() * outward)
    }

    /// Altura do topo do tronco `t`; troncos secundários são mais baixos.
    pub fn trunk_height(&self, t: u8) -> f64 {
        self.height_m * (1.0 - f64::from(t) * 0.12)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::species::FloraForm;

    #[test]
    fn lineage_constrains_the_body_and_seed_varies_it() {
        let forms = [
            FloraForm::Canopy,
            FloraForm::Spire,
            FloraForm::Umbrella,
            FloraForm::Rosette,
        ];
        let mut crowns = std::collections::HashSet::new();
        let mut leaves = std::collections::HashSet::new();
        for i in 0..4000_u64 {
            let id = mix64(i);
            for form in forms {
                let taxon = crate::universe::taxonomy::flora(form, id);
                let genome = tree(&taxon, id);
                assert_eq!(genome, tree(&taxon, id));
                assert!((1..=4).contains(&genome.trunks));
                assert!(genome.height_m > 1.0 && genome.height_m < 30.0);
                if matches!(taxon.genus, "Pinus" | "Picea" | "Araucaria") {
                    assert!(genome.needles && genome.crown != Crown::Palm);
                }
                if taxon.genus == "Cocos" {
                    assert!(!genome.needles && genome.crown == Crown::Palm);
                }
                assert!(!genome.describe().is_empty());
                crowns.insert(genome.crown as u8);
                leaves.insert(genome.leaf);
            }
        }
        assert!(crowns.len() >= 7, "formas de copa variadas: {crowns:?}");
        assert!(
            leaves.len() >= 12,
            "cores de folha variadas: {}",
            leaves.len()
        );
    }

    #[test]
    fn every_new_crown_is_reachable_from_its_lineage() {
        use crate::universe::taxonomy::Taxon;
        let taxon = |genus: &'static str| Taxon {
            phylum: "",
            class: "",
            order: "",
            family: "",
            genus,
            ancestor: "",
            adaptation: "",
        };
        let cases: [(&str, Crown); 6] = [
            ("Quercus", Crown::Domed),
            ("Magnolia", Crown::Oval),
            ("Quercus", Crown::Irregular),
            ("Pinus", Crown::Candela),
            ("Welwitschia", Crown::Dichotomous),
            ("Ficus", Crown::Mangrove),
        ];
        for (genus, want) in cases {
            let found = (0..20_000_u64).any(|i| tree(&taxon(genus), mix64(i)).crown == want);
            assert!(found, "{genus} nunca gerou {want:?}");
        }
    }

    /// O pigmento do bioma vem do chão autorado, não da linhagem. Uma selva
    /// verde não pode ser pintada de azul só porque uma linhagem anômala
    /// passou por ali.
    #[test]
    fn a_green_world_does_not_grow_blue_canopies() {
        let selva = Biome::from_surface_id(161).expect("Selva Equatorial");
        assert_eq!(biome_leaf(selva), 0, "selva deveria ter pigmento verde");
        assert_eq!(
            nearest_leaf([0.82, 0.72, 0.50]),
            2,
            "areia deveria ser ocre"
        );
        let mut leaves = std::collections::BTreeMap::new();
        for seed in 0..120_u64 {
            for niche in 0..3 {
                let species = crate::universe::species::flora(mix64(seed), selva, niche);
                let genome = tree_in(selva, &species.taxon, species.id);
                *leaves.entry(genome.leaf).or_insert(0) += 1;
            }
        }
        for leaf in leaves.keys() {
            assert!(
                matches!(*leaf, 0 | 3 | 4 | 5),
                "folha {leaf} fora dos verdes na Selva Equatorial"
            );
        }
        let base = leaves.get(&0).copied().unwrap_or(0);
        let most = leaves.values().copied().max().unwrap_or(0);
        assert_eq!(
            base, most,
            "o pigmento local deveria ser a cor mais comum: {leaves:?}"
        );
    }

    /// O contrário também vale: um bioma autorado violeta mantém a copa
    /// violeta, mesmo com linhagens terrestres de folha verde.
    #[test]
    fn an_exotic_biome_keeps_its_exotic_hue() {
        let violeta = Biome::from_surface_id(141).expect("Bosque de Micélio Violeta");
        let base = biome_leaf(violeta);
        assert_eq!(base, 1, "violeta deveria manter o pigmento púrpura");
        for leaf in [0_u8, 3, 4, 5] {
            let local = local_leaf(&[leaf], base, 0.5);
            assert!(
                matches!(local, 1 | 10 | 11),
                "folha {leaf} virou {local} num bioma violeta"
            );
        }
    }

    /// A convergência é o último recurso: uma paleta anômala inteira fora do
    /// pigmento local adota a cor local, preservando a forma da copa.
    #[test]
    fn an_impossible_palette_converges_to_the_local_pigment() {
        let green = 0_u8;
        let exotic = [12_u8, 13, 14, 15];
        for roll in [0.0, 0.25, 0.5, 0.75, 0.99] {
            let leaf = local_leaf(&exotic, green, roll);
            assert!(
                matches!(leaf, 0 | 3 | 4 | 5),
                "paleta anômala não convergiu: {leaf}"
            );
        }
    }
}
