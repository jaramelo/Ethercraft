//! Original cuboid creature models. Every genus gets five complete structural
//! variants; higher taxonomy selects legal anatomy and inherited proportions.
use super::{
    animal_genome::{Anatomy, Genome},
    taxonomy::Taxon,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub center: [f32; 3],
    pub size: [f32; 3],
    /// 0 coat, 1 accent, 2 horn/hoof, 3 eye (pupil), 4 eye white,
    /// 5 pale belly.
    pub material: u8,
    pub limb: bool,
}

pub fn build(taxon: &Taxon, genome: &Genome, variant: u8, phase: f32) -> Vec<Part> {
    if let Some(beast) = super::wildlife::find(taxon.genus) {
        let mut parts = super::wildlife::build(&beast.shape, genome, variant, phase);
        inherit(&mut parts, genome);
        return parts;
    }
    let v = usize::from(variant % 5);
    let mut parts = Vec::new();
    let mut add = |center, size, material, limb| {
        parts.push(Part {
            center,
            size,
            material,
            limb,
        })
    };
    // These affect individual modules, not a global resize: five distinct
    // silhouettes with different shoulders, skulls, limbs and appendages.
    let torso = [
        [0.72, 0.60, 1.25],
        [0.85, 0.75, 1.05],
        [0.57, 0.48, 1.48],
        [0.65, 0.48, 0.92],
        [0.80, 0.56, 1.36],
    ][v];
    let leg_height = [0.60, 0.48, 0.82, 0.46, 0.65][v];
    let head = [
        [0.40, 0.42, 0.52],
        [0.52, 0.52, 0.45],
        [0.32, 0.38, 0.65],
        [0.42, 0.34, 0.40],
        [0.46, 0.40, 0.58],
    ][v];
    let neck = [0.15, 0.10, 0.42, 0.20, 0.28][v];
    match genome.anatomy {
        Anatomy::Hoofed | Anatomy::Quadruped => {
            let y = leg_height + torso[1] * 0.45;
            add([0.0, y, 0.0], torso, 0, false);
            add(
                [0.0, y + neck, torso[2] * 0.43],
                [head[0] * 0.65, neck + 0.25, 0.28],
                0,
                false,
            );
            let hy = y + neck + 0.18;
            let hz = torso[2] * 0.5 + head[2] * 0.25;
            add([0.0, hy, hz], head, 0, false);
            // Separate chest/haunch masses, jaw and nose make the silhouette
            // readable without replacing inherited genus-specific modules.
            add(
                [0.0, y + 0.04, torso[2] * 0.28],
                [torso[0] * 1.06, torso[1] * 0.85, torso[2] * 0.30],
                0,
                false,
            );
            add(
                [0.0, y - 0.02, -torso[2] * 0.30],
                [torso[0] * 1.03, torso[1] * 0.88, torso[2] * 0.32],
                0,
                false,
            );
            add(
                [0.0, hy - head[1] * 0.31, hz + head[2] * 0.23],
                [head[0] * 0.72, head[1] * 0.23, head[2] * 0.70],
                1,
                false,
            );
            add(
                [0.0, hy - 0.07, hz + head[2] * 0.48 + 0.105],
                [head[0] * 0.48, head[1] * 0.19, 0.04],
                2,
                false,
            );
            add(
                [0.0, hy - 0.10, hz + head[2] * 0.48],
                [head[0] * 0.83, head[1] * 0.45, 0.20],
                1,
                false,
            );
            // Anatomical legs, including tripodal derived lineages.
            for leg in 0..genome.legs {
                let side = if leg % 2 == 0 { -1.0 } else { 1.0 };
                let z = if leg < 2 {
                    torso[2] * 0.32
                } else {
                    -torso[2] * 0.32
                };
                let x = if genome.legs == 3 && leg == 2 {
                    0.0
                } else {
                    side * torso[0] * 0.34
                };
                let gait = (phase
                    + if leg == 0 || leg == 3 {
                        0.0
                    } else {
                        std::f32::consts::PI
                    })
                .sin()
                    * 0.09;
                add(
                    [x, leg_height * 0.76, z],
                    [0.16, leg_height * 0.48, 0.18],
                    0,
                    true,
                );
                add(
                    [x, leg_height * 0.51, z + gait * 0.35],
                    [0.145, leg_height * 0.17, 0.17],
                    1,
                    true,
                );
                add(
                    [x, leg_height * 0.28, z + gait],
                    [0.105, leg_height * 0.43, 0.12],
                    0,
                    true,
                );
                if genome.anatomy == Anatomy::Hoofed {
                    add([x, 0.055, z + gait], [0.18, 0.11, 0.21], 2, true);
                } else {
                    add([x, 0.065, z + 0.07 + gait], [0.15, 0.13, 0.27], 1, true);
                }
            }
            for side in [-1.0, 1.0] {
                let ear = if taxon.genus == "Oryctolagus" {
                    0.40
                } else {
                    0.12 + v as f32 * 0.025
                };
                if taxon.class != "Amphibia" {
                    add(
                        [
                            side * head[0] * 0.53,
                            hy + head[1] * 0.45 + ear * 0.4,
                            hz - 0.06,
                        ],
                        [0.10, ear, 0.16],
                        1,
                        false,
                    );
                }
                add(
                    [side * head[0] * 0.48, hy + 0.06, hz + head[2] * 0.32],
                    [0.055, 0.065, 0.06],
                    3,
                    false,
                );
                if genome.horns {
                    // Five horn constructions: upright, spreading, swept,
                    // short, branched. Cervids always receive antler tines.
                    let height = [0.32, 0.22, 0.42, 0.16, 0.38][v];
                    let spread = [0.14, 0.32, 0.18, 0.16, 0.26][v];
                    add(
                        [side * spread, hy + head[1] * 0.5 + height * 0.5, hz - 0.10],
                        [0.07, height, 0.08],
                        2,
                        false,
                    );
                    if taxon.family == "Cervidae" || v == 4 {
                        for tine in 0..3 {
                            add(
                                [
                                    side * (spread + 0.08),
                                    hy + head[1] * 0.5 + height * (0.3 + tine as f32 * 0.22),
                                    hz - 0.08,
                                ],
                                [0.20, 0.055, 0.06],
                                2,
                                false,
                            );
                        }
                    }
                }
            }
            // Genus-specific modules: bovine shoulders, caprine beard,
            // equine mane, camelid neck, rodent incisors and tail.
            match taxon.genus {
                "Bos" => add(
                    [0.0, y + torso[1] * 0.42, 0.20],
                    [torso[0] * 0.85, 0.20, 0.50],
                    1,
                    false,
                ),
                "Ovis" => add(
                    [0.0, y + 0.04, 0.02],
                    [torso[0] * 1.14, torso[1] * 1.08, torso[2] * 0.92],
                    1,
                    false,
                ),
                "Sus" => {
                    for side in [-1.0, 1.0] {
                        add(
                            [side * head[0] * 0.34, hy - 0.14, hz + head[2] * 0.54],
                            [0.05, 0.13, 0.08],
                            2,
                            false,
                        );
                    }
                }
                "Capra" => add([0.0, hy - 0.32, hz + 0.10], [0.16, 0.28, 0.16], 1, false),
                "Equus" => add([0.0, hy + 0.05, hz - 0.30], [0.09, 0.45, 0.24], 1, false),
                "Lama" => add([0.0, hy - 0.10, hz - 0.18], [0.25, 0.50, 0.22], 1, false),
                "Mus" | "Sciurus" => add(
                    [0.0, hy - 0.07, hz + head[2] * 0.55],
                    [0.08, 0.10, 0.05],
                    2,
                    false,
                ),
                _ => {}
            }
            let tail = if taxon.genus == "Sciurus" {
                [0.30, 0.38, 0.70]
            } else {
                [0.08, 0.10, 0.35 + v as f32 * 0.07]
            };
            add(
                [0.0, y - 0.12, -torso[2] * 0.5 - tail[2] * 0.35],
                tail,
                1,
                false,
            );
            if v == 1 {
                add(
                    [0.0, y - 0.16, -0.1],
                    [torso[0] * 1.03, 0.20, 0.50],
                    1,
                    false,
                );
            }
        }
        Anatomy::Carnivore => {
            // Agile mammalian predator (fox, lynx, badger): deep chest, lean
            // waist, pointed muzzle, upright ears and bushy tail.
            let body = [
                [0.48, 0.44, 1.18],
                [0.58, 0.46, 1.05],
                [0.42, 0.40, 1.32],
                [0.52, 0.38, 0.96],
                [0.50, 0.48, 1.24],
            ][v];
            let leg_h = [0.54, 0.42, 0.66, 0.40, 0.58][v];
            let y = leg_h + body[1] * 0.42;
            // Ribcage + lean waist + muscular haunch
            add(
                [0.0, y + 0.03, body[2] * 0.18],
                [body[0], body[1], body[2] * 0.55],
                0,
                false,
            );
            add(
                [0.0, y - 0.01, -body[2] * 0.24],
                [body[0] * 0.88, body[1] * 0.86, body[2] * 0.48],
                0,
                false,
            );
            // Light chest bib
            add(
                [0.0, y - body[1] * 0.20, body[2] * 0.38],
                [body[0] * 0.72, body[1] * 0.52, 0.20],
                1,
                false,
            );
            let hy = y + 0.24 + [0.04, 0.0, 0.10, 0.02, 0.06][v];
            let hz = body[2] * 0.50 + 0.14;
            let skull = [
                [0.36, 0.32, 0.38],
                [0.42, 0.34, 0.34],
                [0.32, 0.30, 0.42],
                [0.38, 0.28, 0.36],
                [0.36, 0.36, 0.40],
            ][v];
            add(
                [0.0, (y + hy) * 0.5, hz - 0.14],
                [skull[0] * 0.65, 0.26, 0.24],
                0,
                false,
            );
            add([0.0, hy, hz], skull, 0, false);
            // Tapered snout + dark nose pad + cheek ruff
            let snout_l = if taxon.genus == "Lynx" {
                0.18
            } else {
                0.28 + v as f32 * 0.02
            };
            add(
                [0.0, hy - 0.06, hz + skull[2] * 0.5 + snout_l * 0.4],
                [skull[0] * 0.54, skull[1] * 0.46, snout_l],
                0,
                false,
            );
            add(
                [0.0, hy - 0.11, hz + skull[2] * 0.5 + snout_l * 0.35],
                [skull[0] * 0.48, skull[1] * 0.24, snout_l * 0.9],
                1,
                false,
            );
            add(
                [0.0, hy - 0.03, hz + skull[2] * 0.5 + snout_l * 0.88],
                [0.09, 0.07, 0.06],
                2,
                false,
            );
            for side in [-1.0, 1.0] {
                let ear_h = if taxon.genus == "Nyctovulpes" {
                    0.30
                } else {
                    0.18 + (v % 3) as f32 * 0.03
                };
                add(
                    [
                        side * skull[0] * 0.36,
                        hy + skull[1] * 0.5 + ear_h * 0.45,
                        hz - 0.04,
                    ],
                    [0.09, ear_h, 0.08],
                    0,
                    false,
                );
                if taxon.genus == "Lynx" {
                    add(
                        [
                            side * skull[0] * 0.36,
                            hy + skull[1] * 0.5 + ear_h + 0.04,
                            hz - 0.04,
                        ],
                        [0.035, 0.09, 0.035],
                        2,
                        false,
                    );
                }
                add(
                    [side * skull[0] * 0.44, hy - 0.04, hz + 0.02],
                    [0.08, 0.14, 0.18],
                    1,
                    false,
                );
                add(
                    [side * skull[0] * 0.38, hy + 0.04, hz + skull[2] * 0.42],
                    [0.055, 0.06, 0.05],
                    3,
                    false,
                );
            }
            for leg in 0..4 {
                let side = if leg % 2 == 0 { -1.0 } else { 1.0 };
                let z = if leg < 2 {
                    body[2] * 0.32
                } else {
                    -body[2] * 0.30
                };
                let x = side * body[0] * 0.35;
                let gait = (phase
                    + if leg == 0 || leg == 3 {
                        0.0
                    } else {
                        std::f32::consts::PI
                    })
                .sin()
                    * 0.11;
                add([x, leg_h * 0.72, z], [0.13, leg_h * 0.52, 0.16], 0, true);
                add(
                    [x, leg_h * 0.30, z + gait],
                    [0.095, leg_h * 0.48, 0.11],
                    1,
                    true,
                );
                add([x, 0.055, z + 0.05 + gait], [0.12, 0.10, 0.18], 2, true);
            }
            // Bushy multi-segment tail (short bobtail on Lynx)
            let tail_l = if taxon.genus == "Lynx" {
                0.24
            } else {
                0.58 + v as f32 * 0.06
            };
            let sway = (phase * 0.8).sin() * 0.05;
            add(
                [sway * 0.5, y - 0.04, -body[2] * 0.5 - tail_l * 0.35],
                [0.18, 0.18, tail_l * 0.65],
                0,
                false,
            );
            add(
                [sway, y - 0.08, -body[2] * 0.5 - tail_l * 0.82],
                [0.15, 0.15, tail_l * 0.42],
                1,
                false,
            );
        }
        Anatomy::Shelled => {
            // Land tortoises & sea turtles (`Chelonia`): domed scute shell,
            // marginal rim, plastron belly, 4 sturdy legs or flippers.
            let shell = [
                [0.86, 0.44, 1.02],
                [0.96, 0.32, 1.10],
                [0.78, 0.54, 0.94],
                [1.04, 0.38, 1.18],
                [0.88, 0.48, 1.08],
            ][v];
            let marine = taxon.genus == "Chelonia";
            let clearance = if marine { 0.22 } else { 0.26 };
            let y = clearance + shell[1] * 0.45;
            // Plastron + marginal rim + domed carapace + central scutes
            add(
                [0.0, clearance + 0.04, 0.0],
                [shell[0] * 0.92, 0.10, shell[2] * 0.92],
                1,
                false,
            );
            add(
                [0.0, clearance + 0.12, 0.0],
                [shell[0] * 1.04, 0.11, shell[2] * 1.04],
                0,
                false,
            );
            add([0.0, y, 0.0], shell, 0, false);
            for scute in -1..=1 {
                add(
                    [0.0, y + shell[1] * 0.46, scute as f32 * shell[2] * 0.26],
                    [shell[0] * 0.56, 0.10, shell[2] * 0.22],
                    1,
                    false,
                );
            }
            // Neck, beaked head & eyes
            let hz = shell[2] * 0.52 + 0.18;
            let hy = clearance + 0.18;
            add(
                [0.0, hy - 0.02, shell[2] * 0.48],
                [0.18, 0.16, 0.24],
                1,
                false,
            );
            add([0.0, hy + 0.03, hz], [0.24, 0.22, 0.28], 0, false);
            add([0.0, hy - 0.02, hz + 0.15], [0.18, 0.10, 0.08], 2, false);
            for side in [-1.0, 1.0] {
                add(
                    [side * 0.11, hy + 0.06, hz + 0.08],
                    [0.045, 0.05, 0.05],
                    3,
                    false,
                );
            }
            for leg in 0..4 {
                let side = if leg % 2 == 0 { -1.0 } else { 1.0 };
                let z = if leg < 2 {
                    shell[2] * 0.34
                } else {
                    -shell[2] * 0.34
                };
                let stroke = (phase
                    + if leg == 0 || leg == 3 {
                        0.0
                    } else {
                        std::f32::consts::PI
                    })
                .sin();
                if marine {
                    let span = if leg < 2 { 0.52 } else { 0.30 };
                    add(
                        [
                            side * (shell[0] * 0.5 + span * 0.42),
                            clearance + 0.06 + stroke * 0.06,
                            z,
                        ],
                        [span, 0.06, 0.22],
                        0,
                        true,
                    );
                } else {
                    add(
                        [side * shell[0] * 0.44, clearance * 0.52, z + stroke * 0.06],
                        [0.18, clearance, 0.20],
                        0,
                        true,
                    );
                    add(
                        [side * shell[0] * 0.46, 0.04, z + 0.05 + stroke * 0.06],
                        [0.19, 0.08, 0.22],
                        2,
                        true,
                    );
                }
            }
            add(
                [0.0, clearance + 0.06, -shell[2] * 0.56],
                [0.10, 0.09, 0.18],
                0,
                false,
            );
        }
        Anatomy::Reptile => {
            // Sprawling lizard / monitor / iguana / salamander with S-wave tail.
            let body = [
                [0.44, 0.26, 1.05],
                [0.52, 0.30, 0.92],
                [0.36, 0.22, 1.22],
                [0.48, 0.24, 0.86],
                [0.42, 0.28, 1.14],
            ][v];
            let y = 0.24;
            let sway = phase.sin() * 0.04;
            add([sway * 0.4, y, 0.0], body, 0, false);
            add(
                [sway * 0.4, y - body[1] * 0.38, 0.0],
                [body[0] * 0.86, 0.08, body[2] * 0.90],
                1,
                false,
            );
            let hz = body[2] * 0.52 + 0.18;
            add(
                [0.0, y + 0.03, hz],
                [body[0] * 0.78, body[1] * 0.88, 0.36],
                0,
                false,
            );
            add(
                [0.0, y - 0.03, hz + 0.16],
                [body[0] * 0.62, 0.09, 0.22],
                1,
                false,
            );
            // Dorsal crest on Iguana/Varanus or external gills on Salamandra
            if matches!(taxon.genus, "Salamandra" | "Luminosalamandra") {
                for side in [-1.0, 1.0] {
                    for frond in 0..2 {
                        add(
                            [
                                side * (body[0] * 0.48 + 0.06),
                                y + 0.06 + frond as f32 * 0.05,
                                hz - 0.10,
                            ],
                            [0.12, 0.04, 0.05],
                            1,
                            false,
                        );
                    }
                }
            } else {
                for spine in 0..(3 + v % 3) {
                    let z = -body[2] * 0.32 + spine as f32 * 0.22;
                    add([0.0, y + body[1] * 0.55, z], [0.04, 0.10, 0.09], 1, false);
                }
            }
            for side in [-1.0, 1.0] {
                add(
                    [side * body[0] * 0.36, y + 0.08, hz + 0.08],
                    [0.055, 0.06, 0.06],
                    3,
                    false,
                );
            }
            for leg in 0..4 {
                let side = if leg % 2 == 0 { -1.0 } else { 1.0 };
                let z = if leg < 2 {
                    body[2] * 0.32
                } else {
                    -body[2] * 0.32
                };
                let gait = (phase
                    + if leg == 0 || leg == 3 {
                        0.0
                    } else {
                        std::f32::consts::PI
                    })
                .sin()
                    * 0.08;
                add(
                    [side * (body[0] * 0.5 + 0.10), y - 0.02, z + gait * 0.5],
                    [0.22, 0.09, 0.12],
                    0,
                    true,
                );
                add(
                    [side * (body[0] * 0.5 + 0.19), 0.09, z + gait],
                    [0.10, 0.18, 0.12],
                    1,
                    true,
                );
            }
            for seg in 0..4 {
                let f = seg as f32;
                let w = (phase * 1.4 - f * 0.65).sin() * (0.04 + f * 0.025);
                let len = 0.22 + (v % 3) as f32 * 0.03;
                add(
                    [
                        w,
                        y - 0.02 - f * 0.015,
                        -body[2] * 0.5 - (f + 0.5) * len * 0.88,
                    ],
                    [
                        (body[0] * 0.62 - f * 0.06).max(0.07),
                        (body[1] * 0.68 - f * 0.04).max(0.06),
                        len,
                    ],
                    if seg % 2 == 0 { 0 } else { 1 },
                    true,
                );
            }
        }
        Anatomy::Arthropod => {
            // Five arthropod builds: flat broad, segmented, long, domed
            // (high carapace), and armoured. Each owns a carapace height and
            // head; variants 0 and 3 share a segment count but not a shape.
            let segments = [2, 3, 4, 2, 5][v];
            let carapace = [0.33, 0.30, 0.26, 0.48, 0.36][v];
            let head = [
                [0.32, 0.26, 0.30],
                [0.30, 0.24, 0.26],
                [0.26, 0.22, 0.38],
                [0.40, 0.34, 0.24],
                [0.36, 0.30, 0.32],
            ][v];
            for i in 0..segments {
                add(
                    [
                        0.0,
                        0.14 + carapace * 0.5,
                        -0.45 + i as f32 * 0.90 / (segments - 1) as f32,
                    ],
                    [
                        0.55 - i as f32 * 0.035,
                        carapace,
                        0.95 / segments as f32 + 0.08,
                    ],
                    if i % 2 == 0 { 0 } else { 1 },
                    false,
                );
            }
            add([0.0, 0.32, 0.50 + head[2] * 0.5], head, 1, false);
            // Mouthparts: chelicerae on arachnids, mandibles elsewhere; their
            // length is part of the variant.
            let jaw = [0.10, 0.14, 0.18, 0.08, 0.22][v];
            for side in [-1.0, 1.0] {
                add(
                    [side * 0.08, 0.24, 0.52 + head[2] + jaw * 0.5],
                    [0.05, 0.06, jaw],
                    2,
                    false,
                );
            }
            for leg in 0..genome.legs {
                let side = if leg % 2 == 0 { -1.0 } else { 1.0 };
                let z = -0.40
                    + (leg / 2) as f32 * 0.80 / ((genome.legs / 2).saturating_sub(1)).max(1) as f32;
                let gait = (phase + leg as f32).sin() * 0.06;
                add([side * 0.40, 0.20, z + gait], [0.36, 0.08, 0.09], 1, true);
                add([side * 0.57, 0.10, z + gait], [0.07, 0.23, 0.08], 2, true);
            }
            for side in [-1.0, 1.0] {
                add([side * 0.12, 0.38, 0.81], [0.06, 0.06, 0.05], 3, false);
                if taxon.order == "Odonata" {
                    for pair in [-0.15, 0.20] {
                        add(
                            [side * 0.60, 0.40 + phase.sin() * 0.08, pair],
                            [0.95, 0.035, 0.20],
                            1,
                            true,
                        );
                    }
                }
                if taxon.class != "Arachnida" {
                    add(
                        [side * 0.17, 0.47, 0.80],
                        [0.035, 0.28 + v as f32 * 0.03, 0.04],
                        1,
                        false,
                    );
                }
            }
        }
        Anatomy::Snail | Anatomy::Worm | Anatomy::Tentacled => {
            let segments = [7, 9, 11, 6, 13][v];
            if genome.anatomy == Anatomy::Worm {
                for i in 0..segments {
                    let wave = (phase + i as f32 * 0.5).sin() * 0.06;
                    add(
                        [wave, 0.08, i as f32 * 0.10 - segments as f32 * 0.05],
                        [0.18, 0.15, 0.13],
                        (i % 2) as u8,
                        true,
                    );
                }
            } else if genome.anatomy == Anatomy::Snail {
                // Foot length and shell coil differ per variant: flat discus,
                // conic, tall turret, broad globe, long spire.
                let foot = [1.00, 0.90, 1.15, 0.80, 1.25][v];
                add([0.0, 0.10, 0.0], [0.44, 0.18, foot], 0, false);
                let tiers = [2, 3, 4, 2, 5][v];
                let rise = [0.10, 0.12, 0.15, 0.20, 0.13][v];
                for i in 0..tiers {
                    let width = [0.78, 0.65, 0.58, 0.72, 0.60][v] - i as f32 * 0.09;
                    add(
                        [0.0, 0.25 + i as f32 * rise, -0.15 - i as f32 * 0.025],
                        [width, 0.18, width],
                        1,
                        false,
                    );
                }
                for side in [-1.0, 1.0] {
                    add([side * 0.13, 0.30, 0.45], [0.035, 0.32, 0.04], 0, false);
                    add([side * 0.13, 0.47, 0.45], [0.06; 3], 3, false);
                }
            } else {
                add(
                    [0.0, 0.34, 0.0],
                    [
                        [0.55, 0.62, 0.65],
                        [0.65, 0.40, 0.75],
                        [0.40, 0.80, 0.55],
                        [0.58, 0.50, 0.50],
                        [0.45, 0.55, 0.90],
                    ][v],
                    0,
                    false,
                );
                for arm in 0..8 {
                    let angle = arm as f32 * std::f32::consts::TAU / 8.0;
                    for i in 1..=4 + v {
                        let r = i as f32 * 0.12;
                        let wave = (phase + arm as f32 + i as f32 * 0.4).sin() * 0.04;
                        add(
                            [angle.cos() * r, 0.08 + wave, angle.sin() * r],
                            [0.13, 0.10, 0.13],
                            1,
                            true,
                        );
                    }
                }
            }
        }
        Anatomy::Fish if taxon.order == "Myliobatiformes" => {
            // Ray: flat disc that undulates, whip tail. Five disc builds.
            let span = [1.2, 1.5, 1.0, 1.8, 1.35][v];
            let chord = [0.9, 0.8, 1.0, 0.7, 1.1][v];
            for i in 0..5 {
                let x = (i as f32 - 2.0) / 2.0 * span * 0.5;
                let wave = (phase + i as f32 * 0.9).sin() * 0.07 * (i as f32 - 2.0).abs();
                let c = chord * (1.0 - (i as f32 - 2.0).abs() * 0.22);
                add(
                    [x, 0.25 + wave, 0.0],
                    [span * 0.22, 0.09, c],
                    if i == 2 { 0 } else { 1 },
                    i != 2,
                );
            }
            let tail = [0.9, 1.2, 0.7, 1.4, 1.0][v];
            add(
                [0.0, 0.25, -chord * 0.5 - tail * 0.5],
                [0.05, 0.05, tail],
                1,
                true,
            );
            for side in [-1.0, 1.0] {
                add(
                    [side * 0.10, 0.31, chord * 0.32],
                    [0.05, 0.05, 0.05],
                    3,
                    false,
                );
            }
        }
        Anatomy::Fish => {
            // Five hulls: fusiform cruiser, deep compressed reef fish, round
            // puffer, slender eel-like, and a broad-headed ambusher.
            let body = [
                [0.30, 0.38, 1.00],
                [0.20, 0.70, 0.70],
                [0.55, 0.52, 0.60],
                [0.16, 0.20, 1.35],
                [0.42, 0.40, 0.85],
            ][v];
            let y = 0.4;
            let sway = (phase * 2.0).sin() * 0.06;
            add([0.0, y, 0.0], body, 0, false);
            add(
                [0.0, y, body[2] * 0.42],
                [body[0] * 0.85, body[1] * 0.80, body[2] * 0.25],
                1,
                false,
            );
            // Tail fin, swinging with the swim stroke.
            let fin = [0.30, 0.45, 0.22, 0.20, 0.32][v];
            add(
                [sway, y, -body[2] * 0.5 - fin * 0.4],
                [0.05, fin * 1.4, fin],
                1,
                true,
            );
            // Dorsal and pectoral fins; sharks carry a tall triangular dorsal fin.
            let dorsal_h = if taxon.genus == "Carcharhinus" {
                fin * 1.25
            } else {
                fin * 0.6
            };
            add(
                [0.0, y + body[1] * 0.5 + dorsal_h * 0.42, -0.05],
                [0.04, dorsal_h, body[2] * 0.36],
                1,
                false,
            );
            for side in [-1.0, 1.0] {
                add(
                    [side * (body[0] * 0.5 + 0.08), y - 0.05, body[2] * 0.15],
                    [0.16, 0.04, 0.14],
                    1,
                    true,
                );
                add(
                    [side * body[0] * 0.48, y + body[1] * 0.15, body[2] * 0.40],
                    [0.05, 0.06, 0.06],
                    3,
                    false,
                );
            }
            // Puffer spines; anglerfish lure from its deep-water adaptation.
            if taxon.genus == "Takifugu" || v == 2 {
                for k in 0..6 {
                    let a = k as f32 * std::f32::consts::TAU / 6.0;
                    add(
                        [a.cos() * body[0] * 0.55, y + a.sin() * body[1] * 0.55, 0.0],
                        [0.04, 0.04, 0.10],
                        2,
                        false,
                    );
                }
            }
            if taxon.order == "Lophiiformes" {
                add(
                    [0.0, y + body[1] * 0.55 + 0.15, body[2] * 0.45],
                    [0.03, 0.30, 0.03],
                    1,
                    false,
                );
                add(
                    [0.0, y + body[1] * 0.55 + 0.32, body[2] * 0.55],
                    [0.08, 0.08, 0.08],
                    3,
                    false,
                );
            }
        }
        Anatomy::Jelly => {
            // Bell plus trailing tentacles; the bell pulses.
            let bell = [
                [0.70, 0.40, 0.70],
                [0.55, 0.55, 0.55],
                [0.90, 0.28, 0.90],
                [0.45, 0.65, 0.45],
                [0.80, 0.35, 0.80],
            ][v];
            let pulse = 1.0 + (phase * 1.5).sin() * 0.06;
            let y = 1.0;
            add(
                [0.0, y, 0.0],
                [bell[0] * pulse, bell[1], bell[2] * pulse],
                0,
                false,
            );
            add(
                [0.0, y - bell[1] * 0.45, 0.0],
                [bell[0] * 0.6, 0.08, bell[2] * 0.6],
                1,
                false,
            );
            let count = [6, 8, 10, 4, 12][v];
            let reach = [0.6, 0.8, 0.45, 1.0, 0.7][v];
            for k in 0..count {
                let a = k as f32 * std::f32::consts::TAU / count as f32;
                let r = bell[0] * 0.35;
                for s in 0..4 {
                    let wave = (phase + k as f32 + s as f32 * 0.7).sin() * 0.05;
                    add(
                        [
                            a.cos() * r + wave,
                            y - bell[1] * 0.5 - (s as f32 + 0.5) * reach / 4.0,
                            a.sin() * r,
                        ],
                        [0.03, reach / 4.0, 0.03],
                        1,
                        true,
                    );
                }
            }
        }
        Anatomy::Winged => {
            add([0.0, 0.60, 0.0], torso.map(|x| x * 0.55), 0, false);
            add([0.0, 0.82, 0.48], head.map(|x| x * 0.6), 0, false);
            let span = [0.85, 1.10, 1.35, 0.75, 1.20][v];
            for side in [-1.0, 1.0] {
                for feather in 0..3 + v {
                    let z = -0.30 + feather as f32 * 0.09;
                    add(
                        [side * span * 0.55, 0.63 + (phase.sin() * 0.12), z],
                        [span, 0.06, 0.11],
                        1,
                        true,
                    );
                }
                add([side * 0.09, 0.86, 0.58], [0.05; 3], 3, false);
            }
            add([0.0, 0.77, 0.66], [0.10, 0.10, 0.20], 2, false);
            for side in [-1.0, 1.0] {
                let step = (phase
                    + if side < 0.0 {
                        0.0
                    } else {
                        std::f32::consts::PI
                    })
                .sin()
                    * 0.05;
                add([side * 0.13, 0.28, step], [0.065, 0.38, 0.07], 2, true);
                for toe in -1..=1 {
                    add(
                        [side * 0.13 + toe as f32 * 0.04, 0.075, 0.07 + step],
                        [0.03, 0.04, 0.19],
                        2,
                        true,
                    );
                }
            }
            add(
                [0.0, 0.55, -0.55],
                [0.20, 0.07, 0.45 + v as f32 * 0.05],
                1,
                false,
            );
        }
    }
    inherit(&mut parts, genome);
    parts
}

/// Three inherited ranks refine separate structures; family/genera retain
/// their own geometry instead of collapsing into a single global resize.
fn inherit(parts: &mut Vec<Part>, genome: &Genome) {
    for part in parts.iter_mut() {
        let modifier = if part.limb {
            genome.models[2]
        } else if part.material == 1 {
            genome.models[3]
        } else {
            genome.models[1]
        };
        let factor = 0.92 + f32::from(modifier) * 0.04;
        for axis in 0..3 {
            part.center[axis] *= genome.proportions[axis];
            part.size[axis] *= genome.proportions[axis] * factor;
        }
    }
    detail(parts);
}

/// Shared finishing touches for every body plan: eyes get a white with a
/// dark pupil looking forward, and the trunk a paler belly, the two cues
/// that make blocky creatures read as alive (both cuboid-only).
fn detail(parts: &mut Vec<Part>) {
    let mut extra = Vec::new();
    for part in parts.iter_mut().filter(|p| p.material == 3) {
        extra.push(Part {
            center: part.center,
            size: [part.size[0], part.size[1] * 1.25, part.size[2] * 1.5],
            material: 4,
            limb: false,
        });
        // The pupil pokes out of the white, on its front half.
        let s = part.size;
        part.size = [s[0] * 1.12, s[1] * 0.78, s[2] * 0.70];
        part.center[2] += s[2] * 0.42;
    }
    let trunk = parts
        .iter()
        .filter(|p| !p.limb && p.material == 0)
        .max_by(|a, b| {
            let v = |p: &Part| p.size[0] * p.size[1] * p.size[2];
            v(a).total_cmp(&v(b))
        })
        .cloned();
    if let Some(t) = trunk {
        if t.size[2] > t.size[1] * 0.9 {
            extra.push(Part {
                // Slightly wider and lower than the trunk: a pale strip
                // shows along the lower flanks and under the body.
                center: [t.center[0], t.center[1] - t.size[1] * 0.42, t.center[2]],
                size: [t.size[0] * 1.03, t.size[1] * 0.22, t.size[2] * 0.70],
                material: 5,
                limb: false,
            });
        }
    }
    parts.extend(extra);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_generated_genus_has_five_distinct_finite_complete_models() {
        use crate::universe::{species::BodyPlan, taxonomy};
        let mut genera = std::collections::BTreeMap::new();
        for seed in 0..500 {
            for body in [
                BodyPlan::Grazer,
                BodyPlan::Crawler,
                BodyPlan::Glider,
                BodyPlan::Hopper,
                BodyPlan::Predator,
                BodyPlan::Herptile,
                BodyPlan::Swimmer,
            ] {
                let t = taxonomy::fauna(body, crate::core::seed::mix64(seed));
                genera.insert(t.genus, t);
            }
        }
        assert!(genera.len() >= 10);
        for t in genera.values() {
            let genome = crate::universe::animal_genome::compose(t, 77);
            let models: Vec<_> = (0..5).map(|v| build(t, &genome, v, 0.0)).collect();
            for (i, model) in models.iter().enumerate() {
                assert!(!model.is_empty(), "{} missing model {i}", t.genus);
                for phase in [0.7, 2.4, 4.8] {
                    let animated = build(t, &genome, i as u8, phase);
                    assert_eq!(animated.len(), model.len(), "animation changed topology");
                    assert!(animated
                        .iter()
                        .all(|p| p.center.iter().all(|x| x.is_finite())
                            && p.size.iter().all(|x| x.is_finite() && *x > 0.0)));
                }
                for part in model {
                    assert!(part.center.iter().all(|n| n.is_finite()));
                    assert!(part.size.iter().all(|n| n.is_finite() && *n > 0.0));
                }
                for other in models.iter().skip(i + 1) {
                    assert_ne!(model, other, "{} duplicates a structural model", t.genus);
                }
                if genome.anatomy == Anatomy::Hoofed {
                    assert!(
                        model.iter().filter(|p| p.limb && p.material == 2).count()
                            >= usize::from(genome.legs)
                    );
                }
                if matches!(genome.anatomy, Anatomy::Snail | Anatomy::Worm) {
                    assert!(
                        model.iter().all(|p| !(p.limb && p.material == 2)),
                        "mollusc/worm with hooves"
                    );
                }
            }
        }
    }
}
