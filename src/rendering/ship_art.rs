//! Arte da nave-mãe que não é bloco: mobiliário interno e estrutura externa.
//! Não tem colisão e ocupa só o que a planta da nave deixa livre.
use crate::vivarium::{Climate, SECTORS};
use super::scene::Mesh;
use crate::core::seed::mix64;
use crate::memorial::{bed_at, case_at, Leaf, BEDS, CASES};
use crate::universe::cover_species::Genes;
use crate::voxel::ship_grid::ShipGrid;
use glam::Vec3;

const SCREEN: [f32; 3] = [0.25, 0.85, 0.95];
const AMBER: [f32; 3] = [1.0, 0.68, 0.22];
const GRAPHITE: [f32; 3] = [0.13, 0.15, 0.18];
const WHITE: [f32; 3] = [0.78, 0.82, 0.86];
const STEEL: [f32; 3] = [0.40, 0.44, 0.50];
const HEAT: [f32; 3] = [0.20, 0.07, 0.05];

struct Art<'a> {
    mesh: &'a mut Mesh,
    place: &'a dyn Fn(Vec3) -> Vec3,
}

impl Art<'_> {
    fn boxy(&mut self, center: [f32; 3], size: [f32; 3], color: [f32; 3]) {
        let place = self.place;
        // 8 mm smaller than drawn so furniture faces never sit exactly on a
        // floor/wall plane (the remaining source of interior flicker).
        self.mesh.block(
            Vec3::from_array(center),
            Vec3::from_array(size) - Vec3::splat(0.008),
            color,
            place,
        );
    }

    fn sphere(&mut self, center: Vec3, radius: f32, color: [f32; 3]) {
        const LAT: usize = 8;
        const LON: usize = 14;
        let point = |i: usize, j: usize| {
            let a = i as f32 / LAT as f32 * std::f32::consts::PI;
            let b = j as f32 / LON as f32 * std::f32::consts::TAU;
            center + Vec3::new(a.sin() * b.cos(), a.cos(), a.sin() * b.sin()) * radius
        };
        for i in 0..LAT {
            for j in 0..LON {
                let light = 0.55 + 0.45 * (1.0 - i as f32 / LAT as f32);
                let band = if j % 7 == 0 { 0.7 } else { 1.0 };
                self.mesh.quad(
                    [
                        point(i, j),
                        point(i + 1, j),
                        point(i + 1, j + 1),
                        point(i, j + 1),
                    ]
                    .map(self.place),
                    color.map(|c| c * light * band),
                );
            }
        }
    }

    /// Anel no plano XY, centrado no eixo da nave.
    fn ring(&mut self, z: f32, radius: f32, width: f32, color: [f32; 3]) {
        const SEGMENTS: usize = 28;
        for i in 0..SEGMENTS {
            let a = i as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            self.boxy(
                [a.cos() * radius, a.sin() * radius, z],
                [width * 2.4, width * 2.4, width],
                color,
            );
        }
    }

    /// Dish facing +z, centred anywhere.
    fn disc_at(&mut self, center: [f32; 3], radius: f32, color: [f32; 3]) {
        const SEGMENTS: usize = 16;
        let c = Vec3::from_array(center);
        for i in 0..SEGMENTS {
            let a0 = i as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            let rim = |a: f32| c + Vec3::new(a.cos() * radius, a.sin() * radius, 0.0);
            let hub = |a: f32| {
                c + Vec3::new(
                    a.cos() * radius * 0.15,
                    a.sin() * radius * 0.15,
                    -radius * 0.3,
                )
            };
            self.mesh.quad(
                [hub(a0), rim(a0), rim(a1), hub(a1)].map(self.place),
                color.map(|v| v * if i % 2 == 0 { 1.0 } else { 0.85 }),
            );
        }
    }

    fn disc(&mut self, z: f32, radius: f32, color: [f32; 3]) {
        const SEGMENTS: usize = 32;
        let at = |i: usize, r: f32| {
            let a = i as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            Vec3::new(a.cos() * r, a.sin() * r, z)
        };
        for i in 0..SEGMENTS {
            let shade = if i % 2 == 0 { 1.0 } else { 0.86 };
            self.mesh.quad(
                [
                    at(i, radius * 0.2),
                    at(i, radius),
                    at(i + 1, radius),
                    at(i + 1, radius * 0.2),
                ]
                .map(self.place),
                color.map(|c| c * shade),
            );
        }
    }
}

/// Transparent hull cells: a bow panorama strip and bridge side windows,
/// split by solid mullions. They still collide; only rendering skips them.
pub fn is_window(grid: &ShipGrid, [x, y, z]: [i64; 3]) -> bool {
    let [hx, hy, hz] = grid.half_sizes;
    if hz < 12 || hy < 3 {
        return false;
    }
    // Bridge observation floor: the orbited planet lies straight below.
    if y == -hy {
        return x.abs() <= 7
            && (hz - 10..=hz - 2).contains(&z)
            && x.rem_euclid(4) != 0
            && z.rem_euclid(4) != 0;
    }
    if !(-hy + 2..=hy - 2).contains(&y) {
        return false;
    }
    let bow = z == hz && x.abs() <= hx - 5 && x.rem_euclid(5) != 0;
    let side = x.abs() == hx && (hz - 10..=hz - 3).contains(&z) && z.rem_euclid(4) != 0;
    bow || side
}

/// A planta nova tem casco além do comprimento do casco antigo.
pub fn has_new_layout(grid: &ShipGrid) -> bool {
    [
        [0, grid.half_sizes[1], 20],
        [1, grid.half_sizes[1], 21],
        [0, -grid.half_sizes[1], 21],
    ]
    .iter()
    .any(|cell| grid.is_solid(*cell))
}

fn interior(art: &mut Art, floor: f32) {
    // Ponte: duas fileiras de consoles viradas para a janela de proa.
    for row in [24.0_f32, 21.5] {
        for x in [-9.0_f32, -4.5, 4.5, 9.0] {
            art.boxy([x, floor + 0.5, row], [3.6, 1.0, 1.0], GRAPHITE);
            art.boxy([x, floor + 1.25, row + 0.42], [3.2, 0.7, 0.08], SCREEN);
            // Separate monitor panels and readable instrument bars instead
            // of one featureless cyan slab.
            for panel in 0..3 {
                let px = x - 1.0 + panel as f32;
                art.boxy(
                    [px, floor + 1.25, row + 0.475],
                    [0.87, 0.55, 0.025],
                    GRAPHITE,
                );
                for line in 0..3 {
                    art.boxy(
                        [px - 0.08, floor + 1.08 + line as f32 * 0.13, row + 0.494],
                        [0.45 + line as f32 * 0.10, 0.035, 0.012],
                        if panel == 2 { AMBER } else { SCREEN },
                    );
                }
            }
            art.boxy([x - 0.9, floor + 1.03, row], [0.5, 0.06, 0.5], AMBER);
        }
    }
    // Painel de comando central e cadeira do comandante.
    art.boxy([0.0, floor + 0.6, 26.0], [9.0, 1.2, 1.4], GRAPHITE);
    art.boxy([0.0, floor + 1.7, 26.6], [8.4, 1.0, 0.08], SCREEN);
    for screen in 0..5 {
        let x = -3.2 + screen as f32 * 1.6;
        art.boxy([x, floor + 1.70, 26.66], [1.45, 0.84, 0.025], GRAPHITE);
        for line in 0..4 {
            art.boxy(
                [x - 0.10, floor + 1.40 + line as f32 * 0.16, 26.68],
                [0.65 + line as f32 * 0.12, 0.04, 0.012],
                SCREEN,
            );
        }
    }
    for x in [-3.0_f32, -1.0, 1.0, 3.0] {
        art.boxy([x, floor + 1.24, 25.7], [1.2, 0.06, 0.5], AMBER);
    }
    art.boxy([0.0, floor + 0.4, 23.2], [1.2, 0.8, 1.2], STEEL);
    art.boxy([0.0, floor + 1.3, 22.7], [1.2, 1.6, 0.2], STEEL);
    // The bow and bridge side windows are real openings (see `is_window`):
    // no painted starfield any more, the actual sky and planet show through.
    // Câmara criogênica: dez cápsulas, cinco de cada lado.
    for side in [-1.0_f32, 1.0] {
        for i in 0..5 {
            let z = 4.5 + i as f32 * 2.7;
            let x = -10.5 + side * 4.0;
            art.boxy([x, floor + 0.35, z], [3.0, 0.7, 1.5], STEEL);
            art.boxy([x, floor + 0.95, z], [2.7, 0.55, 1.2], [0.42, 0.76, 0.92]);
            art.boxy([x + side * 1.55, floor + 1.1, z], [0.12, 0.5, 0.8], SCREEN);
        }
    }
    art.boxy([-10.5, floor + 5.6, 10.0], [1.0, 0.4, 13.0], STEEL);
    // Faixas de chão que delimitam as áreas livres para oficinas.
    for (x, z, sx, sz) in [
        (10.5_f32, 10.0_f32, 12.0_f32, 13.0_f32),
        (-10.5, -14.0, 12.0, 22.0),
        (10.5, -14.0, 12.0, 22.0),
    ] {
        for (cx, cz, wx, wz) in [
            (x, z - sz * 0.5, sx, 0.14),
            (x, z + sz * 0.5, sx, 0.14),
            (x - sx * 0.5, z, 0.14, sz),
            (x + sx * 0.5, z, 0.14, sz),
        ] {
            art.boxy([cx, floor + 0.02, cz], [wx, 0.02, wz], AMBER);
        }
    }
    // Sinalização de piso do corredor central.
    for i in 0..18 {
        art.boxy(
            [0.0, floor + 0.02, -26.0 + i as f32 * 3.0],
            [0.3, 0.02, 1.4],
            SCREEN,
        );
    }
    // Workshop: visual work surfaces and tool racks against the outer wall,
    // never in the central passage or across a door (x = +/-3).
    for z in [-22.0_f32, -16.0, -10.0] {
        art.boxy([15.7, floor + 0.85, z], [2.2, 0.16, 3.4], STEEL);
        for dz in [-1.35, 1.35] {
            art.boxy([15.7, floor + 0.40, z + dz], [1.9, 0.8, 0.12], GRAPHITE);
        }
        art.boxy([16.85, floor + 1.8, z], [0.10, 1.3, 3.4], GRAPHITE);
        for tool in 0..5 {
            art.boxy(
                [16.74, floor + 1.8, z - 1.2 + tool as f32 * 0.6],
                [0.12, 0.55, 0.08],
                STEEL,
            );
            art.boxy(
                [16.68, floor + 2.05, z - 1.2 + tool as f32 * 0.6],
                [0.10, 0.12, 0.28],
                AMBER,
            );
        }
    }
    // Storage racks: different cargo sizes and restrained hazard markings.
    for z in [-23.0_f32, -17.0, -11.0, -5.0] {
        for shelf in 0..3 {
            let y = floor + 0.2 + shelf as f32 * 1.25;
            art.boxy([-15.8, y, z], [2.3, 0.10, 3.6], STEEL);
            for bin in 0..2 {
                let bz = z - 0.85 + bin as f32 * 1.7;
                art.boxy([-15.8, y + 0.48, bz], [1.9, 0.85, 1.4], GRAPHITE);
                art.boxy(
                    [-14.83, y + 0.52, bz],
                    [0.03, 0.15, 0.65],
                    if shelf == 0 { AMBER } else { WHITE },
                );
            }
        }
    }
    // Life-support cabinet: filters, pressure bottles and diagnostic screen.
    // Visual only; suit refill still comes from the existing ship system.
    art.boxy([15.8, floor + 1.45, 11.0], [2.2, 2.9, 4.2], GRAPHITE);
    for bottle in 0..4 {
        let z = 9.6 + bottle as f32 * 0.9;
        art.boxy([14.55, floor + 1.25, z], [0.35, 1.9, 0.55], WHITE);
        art.boxy([14.53, floor + 2.23, z], [0.25, 0.16, 0.25], STEEL);
        art.boxy([14.34, floor + 1.55, z], [0.035, 0.25, 0.48], SCREEN);
    }
    // Ceiling cable trays and room lighting housings, safely above headroom.
    for x in [-2.0_f32, 2.0] {
        art.boxy([x, floor + 6.7, -2.0], [0.24, 0.20, 43.0], GRAPHITE);
        for z in [-23.0_f32, -15.0, -7.0, 1.0, 9.0, 17.0] {
            art.boxy([x, floor + 6.55, z], [0.45, 0.12, 1.8], WHITE);
        }
    }
}

/// The machines one uses up close (`game::cabin::MACHINES`).
fn machines(art: &mut Art, floor: f32) {
    // Reactor at the end of the corridor.
    for (y, wide) in [(0.3_f32, 3.0_f32), (3.6, 3.0), (1.0, 2.2), (2.9, 2.2)] {
        art.boxy([0.0, floor + y, -28.6], [wide, 0.5, wide * 0.7], STEEL);
    }
    art.boxy([0.0, floor + 1.95, -28.6], [1.1, 1.6, 1.1], SCREEN);
    for x in [-1.25_f32, 1.25] {
        art.boxy([x, floor + 1.95, -28.6], [0.25, 3.0, 0.5], AMBER);
    }
    // Water gauge on the life-support cabinet, and the bench of the workshop.
    art.boxy([14.3, floor + 1.1, 11.0], [0.5, 1.1, 1.0], STEEL);
    art.boxy([14.04, floor + 1.35, 11.0], [0.04, 0.4, 0.7], [0.25, 0.55, 1.0]);
    art.boxy([14.9, floor + 1.15, -16.0], [0.6, 0.45, 0.9], GRAPHITE);
    art.boxy([14.58, floor + 1.25, -16.0], [0.04, 0.24, 0.6], AMBER);
    // Sensor table by the bridge.
    art.boxy([5.8, floor + 0.5, 19.6], [1.6, 1.0, 0.7], GRAPHITE);
    art.boxy([5.8, floor + 1.03, 19.6], [1.4, 0.05, 0.55], [0.30, 0.95, 0.55]);
    // Hatch of the bay in the starboard wall.
    art.boxy([17.7, floor + 1.5, 3.0], [0.5, 3.0, 2.6], STEEL);
    art.boxy([17.42, floor + 1.4, 3.0], [0.10, 2.6, 2.0], GRAPHITE);
    art.boxy([17.35, floor + 2.9, 3.0], [0.10, 0.16, 2.0], AMBER);
}

/// The open bay that holds the SSTO outside the hatch.
fn hangar(art: &mut Art, hull_x: f32) {
    let (near, far) = (hull_x + 1.0, hull_x + 12.5);
    let middle = (near + far) * 0.5;
    for y in [-3.6_f32, 6.4] {
        art.boxy([middle, y, 3.0], [far - near, 0.5, 19.0], GRAPHITE);
    }
    art.boxy([far, 1.4, 3.0], [0.5, 10.4, 0.8], STEEL);
    for z in [-6.2_f32, 12.2] {
        for x in [near + 0.4, far] {
            art.boxy([x, 1.4, z], [0.7, 10.4, 0.7], STEEL);
        }
        art.boxy([middle, 6.0, z], [far - near, 0.3, 0.3], AMBER);
    }
    for i in 0..7 {
        for x in [near + 1.2, far - 1.2] {
            art.boxy([x, -3.3, -5.0 + i as f32 * 2.6], [0.35, 0.10, 0.9], SCREEN);
        }
    }
    art.boxy([near + 1.4, 0.6, 3.0], [2.8, 2.2, 2.4], STEEL);
}

fn exterior(art: &mut Art, hull_z: f32) {
    let front = hull_z + 1.0;
    // Tanques esféricos em duas fileiras, à frente do casco.
    for i in 0..4 {
        let z = front + 17.0 + i as f32 * 26.0;
        art.boxy([0.0, 0.0, z], [4.0, 4.0, 28.0], STEEL);
        for (x, y) in [(-15.0_f32, 0.0_f32), (15.0, 0.0), (0.0, 15.0), (0.0, -15.0)] {
            art.sphere(Vec3::new(x, y, z), 13.0, WHITE);
        }
    }
    // Treliça longa até o anel e o escudo de proa.
    let truss = front + 112.0;
    art.boxy([0.0, 0.0, truss + 60.0], [1.6, 1.6, 120.0], STEEL);
    for i in 0..12 {
        art.boxy(
            [0.0, 0.0, truss + 6.0 + i as f32 * 10.0],
            [3.2, 3.2, 0.5],
            GRAPHITE,
        );
    }
    art.ring(truss + 62.0, 22.0, 3.0, WHITE);
    for a in [0.0_f32, 1.047, 2.094] {
        let (s, c) = a.sin_cos();
        art.boxy(
            [0.0, 0.0, truss + 62.0],
            [c.abs() * 44.0 + 1.0, s.abs() * 44.0 + 1.0, 1.0],
            STEEL,
        );
    }
    art.disc(truss + 122.0, 34.0, [0.74, 0.76, 0.78]);
    art.boxy([0.0, 0.0, truss + 121.0], [8.0, 8.0, 3.0], GRAPHITE);
    // Radiadores escuros e motor brilhando na popa.
    let rear = -hull_z - 1.0;
    art.boxy([0.0, 0.0, rear - 42.0], [20.0, 16.0, 84.0], GRAPHITE);
    for i in 0..14 {
        let z = rear - 4.0 - i as f32 * 6.0;
        for side in [-1.0_f32, 1.0] {
            art.boxy([side * 26.0, 0.0, z], [12.0, 26.0, 4.6], HEAT);
        }
    }
    hard_scifi_detail(art, front, truss, rear);
    let nozzle = rear - 88.0;
    art.boxy([0.0, 0.0, nozzle], [14.0, 14.0, 10.0], STEEL);
    for i in 0..6 {
        let t = i as f32 / 5.0;
        let size = 13.0 - t * 8.0;
        art.boxy(
            [0.0, 0.0, nozzle - 7.0 - i as f32 * 4.0],
            [size, size, 3.6],
            [1.0, 0.42 + (1.0 - t) * 0.3, 0.12],
        );
    }
}

/// Functional-looking structure: open truss lattice, tank straps and plumbing,
/// segmented radiator panels with coolant manifolds, RCS quads, comms dishes,
/// cargo/crew modules and a docking collar. No warp rings, no weapons.
fn hard_scifi_detail(art: &mut Art, front: f32, truss: f32, rear: f32) {
    const PIPE: [f32; 3] = [0.62, 0.52, 0.30];
    const PANEL: [f32; 3] = [0.10, 0.14, 0.26];
    // Square lattice truss around the spine: four longerons + diagonals.
    for (x, y) in [(-2.4_f32, -2.4_f32), (2.4, -2.4), (-2.4, 2.4), (2.4, 2.4)] {
        art.boxy([x, y, truss + 60.0], [0.35, 0.35, 120.0], STEEL);
    }
    for i in 0..24 {
        let z = truss + 2.5 + i as f32 * 5.0;
        let s = if i % 2 == 0 { 1.0 } else { -1.0 };
        art.boxy([0.0, 2.4, z], [4.8, 0.25, 0.25], GRAPHITE);
        art.boxy([0.0, -2.4, z], [4.8, 0.25, 0.25], GRAPHITE);
        art.boxy([2.4 * s, 0.0, z], [0.25, 4.8, 0.25], GRAPHITE);
    }
    // Rotating habitat ring on the forward spine: four spokes, rim modules and
    // a navigation light at each quadrant. Reads as crew volume, not a warp ring.
    let habitat_z = truss + 18.0;
    art.ring(habitat_z, 34.0, 2.2, WHITE);
    art.ring(habitat_z, 30.0, 0.9, STEEL);
    for (i, (s, c)) in [(1.0_f32, 0.0_f32), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)]
        .into_iter()
        .enumerate()
    {
        art.boxy(
            [c * 16.0, s * 16.0, habitat_z],
            if c.abs() > 0.5 {
                [32.0, 0.7, 1.1]
            } else {
                [0.7, 32.0, 1.1]
            },
            STEEL,
        );
        art.boxy(
            [c * 35.0, s * 35.0, habitat_z],
            [7.0, 4.0, 5.0],
            if i % 2 == 0 { WHITE } else { GRAPHITE },
        );
        let light = if i % 2 == 0 { AMBER } else { [0.35, 0.85, 1.0] };
        art.boxy([c * 38.8, s * 38.8, habitat_z], [0.8, 0.8, 0.8], light);
    }
    // Tank straps, feed lines and a manifold per tank cluster.
    for i in 0..4 {
        let z = front + 17.0 + i as f32 * 26.0;
        for (x, y) in [(-15.0_f32, 0.0_f32), (15.0, 0.0), (0.0, 15.0), (0.0, -15.0)] {
            for dz in [-6.0, 6.0] {
                let horizontal = y == 0.0;
                art.boxy(
                    [x, y, z + dz],
                    if horizontal {
                        [0.6, 26.6, 0.8]
                    } else {
                        [26.6, 0.6, 0.8]
                    },
                    GRAPHITE,
                );
            }
            art.boxy(
                [x * 0.5, y * 0.5, z],
                [x.abs() * 0.9 + 0.5, y.abs() * 0.9 + 0.5, 0.5],
                PIPE,
            );
        }
        art.boxy([0.0, 0.0, z], [5.5, 5.5, 3.0], STEEL);
    }
    // Long feed lines from tanks to the engine block.
    for (x, y) in [(-3.2_f32, 0.0_f32), (3.2, 0.0), (0.0, 3.2), (0.0, -3.2)] {
        let length = front + 110.0 - rear;
        art.boxy(
            [x, y, (front + 110.0 + rear) * 0.5],
            [0.45, 0.45, length],
            PIPE,
        );
    }
    // Segmented radiators: thin panels with coolant manifolds and gaps.
    for side in [-1.0_f32, 1.0] {
        art.boxy([side * 20.5, 0.0, rear - 42.0], [1.0, 1.2, 82.0], PIPE);
        art.boxy([side * 31.5, 0.0, rear - 42.0], [0.8, 0.8, 82.0], PIPE);
        for i in 0..14 {
            let z = rear - 4.0 - i as f32 * 6.0;
            for row in [-9.0_f32, 0.0, 9.0] {
                art.boxy([side * 26.0, row, z], [11.0, 0.35, 0.25], STEEL);
            }
        }
        // Solar arrays on outriggers ahead of the radiators.
        art.boxy([side * 14.0, 9.5, rear + 6.0], [18.0, 0.6, 0.6], STEEL);
        for k in 0..4 {
            let x = side * (24.0 + k as f32 * 9.0);
            art.boxy([x, 9.5, rear + 6.0], [8.4, 0.12, 16.0], PANEL);
            art.boxy([x, 9.6, rear + 6.0], [8.6, 0.06, 0.25], STEEL);
        }
    }
    // RCS quads at both ends of the spine.
    for z in [front + 6.0, rear - 6.0] {
        for (x, y) in [(-11.5_f32, 0.0_f32), (11.5, 0.0), (0.0, 8.5), (0.0, -8.5)] {
            art.boxy([x, y, z], [1.4, 1.4, 1.4], GRAPHITE);
            art.boxy([x * 1.08, y * 1.08, z + 0.9], [0.5, 0.5, 0.6], STEEL);
            art.boxy([x * 1.08, y * 1.08, z - 0.9], [0.5, 0.5, 0.6], STEEL);
        }
    }
    // Comms: high-gain dish on a mast and a whip antenna array.
    art.boxy([0.0, 11.0, front + 2.0], [0.5, 10.0, 0.5], STEEL);
    art.disc_at([0.0, 16.0, front + 2.0], 4.0, WHITE);
    for i in 0..3 {
        art.boxy(
            [-6.0 + i as f32 * 6.0, 8.0, -front + 8.0],
            [0.15, 6.0, 0.15],
            STEEL,
        );
    }
    // Crew/cargo modules and a docking collar at the bow end of the hull.
    for (x, y) in [(0.0_f32, 10.0_f32), (0.0, -10.0)] {
        art.boxy([x, y, front + 4.0], [7.0, 5.0, 9.0], WHITE);
        art.boxy([x, y * 1.26, front + 4.0], [5.0, 0.4, 7.0], PANEL);
    }
    art.boxy([0.0, 0.0, front + 0.5], [8.0, 8.0, 1.2], GRAPHITE);
    art.boxy([0.0, 0.0, front + 1.3], [5.0, 5.0, 0.4], AMBER);
    // Thermal-protection and engine bay shroud ribs.
    for i in 0..6 {
        art.boxy(
            [0.0, 0.0, rear - 6.0 - i as f32 * 14.0],
            [21.5, 17.5, 1.0],
            STEEL,
        );
    }
}

/// What the expeditions brought home; changes the interior when it changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trophies {
    pub worlds: Vec<u64>,
    pub archives: usize,
    pub refit: u32,
    pub greenhouse: bool,
    pub infirmary: bool,
    /// Climates behind the glass, and whether the lamps are lit.
    pub dome: Option<([Climate; SECTORS], bool)>,
    /// Plants of the memorial garden, by bed.
    pub garden: Vec<Option<Plant>>,
    /// Pieces in each museum case, and the rocks of the newest cores.
    pub cases: [usize; CASES],
    pub cores: Vec<Vec<(u16, u16)>>,
    /// Lamps of the aft rooms.
    pub lit: bool,
}

/// A plant of the garden as it looks now, in steps: each one rebuilds the hull.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plant {
    species: u64,
    leaf: Leaf,
    genes: Genes,
    /// Eighths of its full size, and of its health.
    grown: u8,
    vigor: u8,
}

const CORES_SHOWN: usize = 4;

/// Centre of a biosphere sector on the deck, ship metres.
pub fn sector_at(i: usize) -> [f32; 2] {
    [5.2, [3.6, 6.9, 13.6][i]]
}
/// Height of the ground laid inside a sector.
pub const SECTOR_GROUND: f32 = 0.72;

impl Trophies {
    pub fn of(game: &crate::game::Game) -> Self {
        Self {
            worlds: game.explored_worlds(),
            archives: game.progress.archives.len(),
            refit: game.ship_systems.refit,
            greenhouse: game.ship_systems.greenhouse,
            infirmary: game.ship_systems.infirmary,
            dome: {
                let dome = &game.ship_systems.dome;
                dome.installed.then(|| (std::array::from_fn(|i| dome.sectors[i].climate), game.ship_systems.powered()))
            },
            garden: game.ship_systems.garden.beds.iter().map(|b| b.as_ref().map(|b| Plant {
                species: b.plant.species,
                leaf: b.plant.leaf,
                genes: b.plant.genes(),
                grown: (b.grown() * 8.0) as u8,
                vigor: (b.vigor * 8.0).ceil() as u8,
            })).collect(),
            cases: {
                let m = &game.progress.memory;
                let crops = m.feral.iter().filter(|s| s.samples >= crate::game::feral::SAMPLES).count();
                [m.cores.len(), game.progress.museum.len(), m.genetics.genomes.len(), m.breeds.len(), crops, m.time.voyages.len()]
            },
            cores: game.progress.memory.cores.iter().rev().take(CORES_SHOWN).map(|c| c.rocks.clone()).collect(),
            lit: game.ship_systems.powered(),
        }
    }
}

fn trophies(art: &mut Art, floor: f32, t: &Trophies) {
    // One hanging globe per world, both sides of the corridor, above heads.
    for (i, seed) in t.worlds.iter().take(28).enumerate() {
        let class = crate::universe::planet_class::class_of(*seed).id;
        let c = super::nav_map::class_color(class);
        let color = [c.r(), c.g(), c.b()].map(|v| f32::from(v) / 255.0);
        let at = Vec3::new(if i % 2 == 0 { -1.2 } else { 1.2 }, floor + 5.0, 15.0 - (i / 2) as f32 * 3.0);
        art.sphere(at, 0.42, color);
        art.boxy([at.x, floor + 6.1, at.z], [0.04, 1.4, 0.04], STEEL);
        art.boxy([at.x, floor + 5.0, at.z], [1.1, 0.03, 0.03], AMBER);
    }
    // Fifteen lamps over the commander's screen, one per archive.
    for i in 0..15 {
        let color = if i < t.archives { AMBER } else { GRAPHITE };
        art.boxy([-3.9 + i as f32 * 0.56, floor + 2.36, 26.6], [0.34, 0.16, 0.10], color);
    }
    // One bay per ship module above the cargo racks: empty frames show what
    // is still dead, so the repair can be read from the corridor.
    for i in 0..crate::ship_modules::SSTO_FIRST {
        let (z, y) = (-24.0 + f32::from(i) * 3.0, floor + 5.0);
        let on = t.refit & (1 << i) != 0;
        for dz in [-1.15, 1.15] {
            art.boxy([-16.6, y, z + dz], [0.9, 1.5, 0.10], GRAPHITE);
        }
        art.boxy([-16.6, y - 0.72, z], [0.9, 0.08, 2.4], GRAPHITE);
        if on {
            art.boxy([-16.75, y, z], [0.6, 1.1, 2.0], if i % 2 == 0 { STEEL } else { WHITE });
            art.boxy([-16.42, y + 0.15, z - 0.35], [0.05, 0.5, 0.9], if t.lit { SCREEN } else { GRAPHITE });
            for k in 0..=i % 4 {
                art.boxy([-16.42, y + 0.32 - f32::from(k) * 0.2, z + 0.55], [0.05, 0.1, 0.3], if t.lit { AMBER } else { GRAPHITE });
            }
        }
    }
    if t.greenhouse {
        art.boxy([15.4, floor + 0.4, 5.6], [2.2, 0.8, 3.4], STEEL);
        art.boxy([15.4, floor + 0.84, 5.6], [2.0, 0.08, 3.2], [0.24, 0.16, 0.10]);
        for i in 0..10 {
            let (x, z) = (14.8 + (i % 2) as f32 * 1.2, 4.3 + (i / 2) as f32 * 0.65);
            let tall = 0.5 + (i * 7 % 5) as f32 * 0.12;
            art.boxy([x, floor + 0.88 + tall * 0.5, z], [0.10, tall, 0.10], [0.20, 0.50, 0.18]);
            art.boxy([x, floor + 0.88 + tall, z], [0.46, 0.22, 0.46], [0.28, 0.68, 0.24]);
        }
        art.boxy([15.4, floor + 3.0, 5.6], [1.6, 0.10, 3.0], [1.0, 0.72, 0.86]);
    }
    if let Some((climates, lit)) = t.dome {
        for (i, climate) in climates.into_iter().enumerate() {
            let [x, z] = sector_at(i);
            art.boxy([x, floor + 0.32, z], [2.0, 0.64, 2.8], STEEL);
            art.boxy([x, floor + 0.68, z], [1.86, 0.08, 2.66], climate.soil());
            // Only the frame: the glass itself is what one does not see.
            for (dx, dz) in [(-0.96, -1.36), (0.96, -1.36), (-0.96, 1.36), (0.96, 1.36)] {
                art.boxy([x + dx, floor + 1.7, z + dz], [0.07, 2.0, 0.07], GRAPHITE);
            }
            art.boxy([x, floor + 2.74, z], [2.0, 0.12, 2.8], STEEL);
            art.boxy([x, floor + 2.66, z], [0.5, 0.05, 2.2], if lit { climate.rgb() } else { GRAPHITE });
            art.boxy([x + 1.01, floor + 0.42, z], [0.03, 0.2, 0.7], if lit { SCREEN } else { GRAPHITE });
        }
    }
    garden(art, floor, t);
    museum(art, floor, t);
    if t.infirmary {
        art.boxy([15.4, floor + 0.45, 15.0], [1.5, 0.5, 2.6], STEEL);
        art.boxy([15.4, floor + 0.78, 15.0], [1.4, 0.18, 2.5], WHITE);
        art.boxy([15.4, floor + 0.92, 16.0], [1.1, 0.16, 0.5], [0.62, 0.80, 0.90]);
        art.boxy([16.6, floor + 1.9, 15.0], [0.10, 0.9, 1.4], SCREEN);
        art.boxy([16.54, floor + 1.9, 15.0], [0.03, 0.5, 0.16], [0.9, 0.25, 0.22]);
        art.boxy([16.54, floor + 1.9, 15.0], [0.03, 0.16, 0.5], [0.9, 0.25, 0.22]);
    }
}

/// Shoots around the first plant of a bed: offsets and size.
const TUFTS: [[f32; 3]; 6] = [[-0.42, 0.45, 0.85], [0.40, -0.48, 0.9], [0.44, 0.42, 0.75], [-0.40, -0.44, 0.8], [0.05, 0.62, 0.7], [-0.05, -0.64, 0.75]];

/// A strip that leans from `foot` to `tip`, thinner towards the end.
fn blade(art: &mut Art, foot: Vec3, tip: Vec3, width: f32, color: [f32; 3]) {
    let side = Vec3::new(-(tip.z - foot.z), 0.0, tip.x - foot.x).normalize_or(Vec3::X) * width * 0.5;
    let middle = foot.lerp(tip, 0.55) + Vec3::Y * foot.distance(tip) * 0.14;
    let place = art.place;
    art.mesh.quad([foot - side * 0.7, foot + side * 0.7, middle + side, middle - side].map(place), color.map(|c| c * 0.72));
    art.mesh.triangle([middle - side, middle + side, tip].map(place), color);
}

/// The species as it is in the wild: its height, colour, arch and shape.
fn plant(art: &mut Art, at: Vec3, p: &Plant, share: f32, tuft: u64) {
    let spin = |k: u64| mix64(p.species ^ k ^ tuft << 32) as f32 / u64::MAX as f32;
    let health = f32::from(p.vigor) / 8.0;
    let size = (0.22 + 0.78 * f32::from(p.grown) / 8.0) * share;
    let g = &p.genes;
    let green = [f32::from(g.tint >> 11) / 31.0, f32::from(g.tint >> 5 & 63) / 63.0, f32::from(g.tint & 31) / 31.0];
    const DRY: [f32; 3] = [0.34, 0.25, 0.14];
    let shine = 1.0 + 0.5 * g.glow * health;
    let leaf: [f32; 3] = std::array::from_fn(|i| ((green[i] * health + DRY[i] * (1.0 - health)) * shine).min(1.0));
    // Dying plants bow.
    let tall = g.height_m * size * (0.55 + 0.45 * health);
    let lean = (0.12 + g.arch + 0.5 * (1.0 - health)) * tall;
    let (count, width) = match p.leaf {
        Leaf::Grass => (22, 0.035),
        Leaf::Reeds => (14, 0.05),
        Leaf::Fern => (9, 0.09),
        Leaf::Flower => (7, 0.03),
    };
    for k in 0..count {
        let turn = (k as f32 + spin(k) * 0.8) * 2.4;
        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
        let foot = at + out * (0.08 + 0.26 * spin(k + 40)) * g.width_m;
        let own = 0.7 + 0.3 * spin(k + 80);
        let reach = if p.leaf == Leaf::Fern { lean + 0.45 * tall } else { lean };
        let tip = foot + out * reach * own + Vec3::Y * tall * own;
        blade(art, foot, tip, width * (0.6 + 0.4 * size), leaf);
        match p.leaf {
            // Leaflets on both sides of each frond.
            Leaf::Fern => for step in 1..6 {
                let t = step as f32 / 6.0;
                let spine = foot.lerp(tip, t) + Vec3::Y * tall * 0.14 * (1.0 - (2.0 * t - 1.0).powi(2));
                let side = Vec3::new(-out.z, 0.0, out.x) * tall * 0.24 * (1.0 - t * 0.7);
                for s in [side, -side] {
                    blade(art, spine, spine + s + out * 0.03, width * 0.7, leaf.map(|c| c * (0.85 + 0.15 * t)));
                }
            },
            Leaf::Flower if p.grown >= 5 => {
                let hue = mix64(p.species) as f32 / u64::MAX as f32;
                let petal: [f32; 3] = std::array::from_fn(|i| {
                    let bright = 0.62 + 0.38 * (std::f32::consts::TAU * (hue + i as f32 / 3.0)).cos();
                    bright * health + DRY[i] * (1.0 - health)
                });
                for q in 0..6 {
                    let a = q as f32 / 6.0 * std::f32::consts::TAU;
                    blade(art, tip, tip + Vec3::new(a.cos() * 0.09, 0.03, a.sin() * 0.09), 0.06, petal);
                }
                art.boxy([tip.x, tip.y + 0.01, tip.z], [0.045, 0.04, 0.045], [0.95, 0.78, 0.25]);
            }
            _ => {}
        }
    }
}

/// Twelve beds, each with a lamp and a plate; empty ones wait.
fn garden(art: &mut Art, floor: f32, t: &Trophies) {
    for i in 0..BEDS {
        let [x, z] = bed_at(i);
        let plant_here = t.garden.get(i).and_then(Option::as_ref);
        art.boxy([x, floor + 0.24, z], [1.7, 0.48, 1.9], STEEL);
        art.boxy([x, floor + 0.50, z], [1.5, 0.06, 1.7], [0.21, 0.14, 0.09]);
        // The plate faces the aisle between the two rows.
        let aisle = if i % 2 == 0 { -1.0 } else { 1.0 };
        let brass = if plant_here.is_some() { [0.80, 0.62, 0.28] } else { GRAPHITE };
        art.boxy([x + aisle * 0.88, floor + 0.36, z], [0.05, 0.20, 0.8], brass);
        if plant_here.is_some() {
            for line in 0..3 {
                art.boxy([x + aisle * 0.91, floor + 0.42 - line as f32 * 0.06, z], [0.012, 0.018, 0.62 - line as f32 * 0.14], GRAPHITE);
            }
        }
        art.boxy([x, floor + 3.0, z], [0.36, 0.10, 1.5], GRAPHITE);
        art.boxy([x, floor + 4.9, z], [0.05, 3.7, 0.05], GRAPHITE);
        art.boxy([x, floor + 2.94, z], [0.28, 0.03, 1.4], if t.lit && plant_here.is_some() { [1.0, 0.86, 0.92] } else { GRAPHITE });
        if let Some(p) = plant_here {
            // The cutting takes the middle; its shoots fill the bed as it grows.
            let tufts = 1 + usize::from(p.grown) * TUFTS.len() / 8;
            for (k, [dx, dz, size]) in std::iter::once([0.0, 0.0, 1.0]).chain(TUFTS).take(tufts).enumerate() {
                plant(art, Vec3::new(x + dx, floor + 0.53, z + dz), p, size, k as u64);
            }
        }
    }
}

/// Six glass cases; what is inside is counted from the real records.
fn museum(art: &mut Art, floor: f32, t: &Trophies) {
    for (i, &count) in t.cases.iter().enumerate() {
        let [x, z] = case_at(i);
        art.boxy([x, floor + 0.45, z], [1.5, 0.9, 1.5], GRAPHITE);
        art.boxy([x, floor + 0.92, z], [1.6, 0.05, 1.6], STEEL);
        for (dx, dz) in [(-0.76, -0.76), (0.76, -0.76), (-0.76, 0.76), (0.76, 0.76)] {
            art.boxy([x + dx, floor + 1.70, z + dz], [0.04, 1.5, 0.04], STEEL);
        }
        art.boxy([x, floor + 2.48, z], [1.6, 0.07, 1.6], STEEL);
        art.boxy([x, floor + 2.43, z], [1.1, 0.03, 1.1], if t.lit && count > 0 { [0.92, 0.95, 1.0] } else { GRAPHITE });
        for side in [-1.0_f32, 1.0] {
            art.boxy([x, floor + 0.72, z + side * 0.77], [0.9, 0.16, 0.03], if count > 0 { [0.80, 0.62, 0.28] } else { STEEL });
        }
        let base = floor + 0.95;
        if i == 0 {
            for (k, rocks) in t.cores.iter().enumerate() {
                let metres: u32 = rocks.iter().map(|r| u32::from(r.1)).sum();
                let mut top = base + 1.3;
                for (id, m) in rocks {
                    let tall = 1.3 * f32::from(*m) / metres.max(1) as f32;
                    if *id != 0 {
                        art.boxy([x - 0.48 + k as f32 * 0.32, top - tall * 0.5, z], [0.20, tall, 0.20], super::scene::voxel_color(*id));
                    }
                    top -= tall;
                }
            }
            continue;
        }
        for k in 0..count.min(9) {
            let (px, pz) = (x - 0.46 + (k % 3) as f32 * 0.46, z - 0.46 + (k / 3) as f32 * 0.46);
            piece(art, i, k, Vec3::new(px, base, pz));
        }
    }
}

fn piece(art: &mut Art, case: usize, k: usize, at: Vec3) {
    let tone = 0.8 + 0.2 * (k * 7 % 5) as f32 / 4.0;
    let mut part = |d: [f32; 3], size: [f32; 3], c: [f32; 3]| art.boxy([at.x + d[0], at.y + d[1], at.z + d[2]], size, c.map(|v| v * tone));
    match case {
        // Clay: a pot on a stand.
        1 => {
            part([0.0, 0.05, 0.0], [0.26, 0.10, 0.26], STEEL);
            part([0.0, 0.22, 0.0], [0.20, 0.24, 0.20], [0.70, 0.42, 0.26]);
            part([0.0, 0.38, 0.0], [0.12, 0.08, 0.12], [0.58, 0.32, 0.20]);
        }
        // The two strands of a genome.
        2 => for step in 0..9 {
            let (y, a) = (0.06 + step as f32 * 0.075, step as f32 * 0.7);
            for s in [-1.0_f32, 1.0] {
                part([a.cos() * 0.09 * s, y, a.sin() * 0.09 * s], [0.05, 0.05, 0.05], if s > 0.0 { SCREEN } else { AMBER });
            }
        },
        // A small animal in metal.
        3 => {
            part([0.0, 0.18, 0.0], [0.26, 0.13, 0.12], [0.80, 0.62, 0.28]);
            part([0.17, 0.28, 0.0], [0.10, 0.10, 0.09], [0.80, 0.62, 0.28]);
            for (dx, dz) in [(-0.10, -0.04), (0.10, -0.04), (-0.10, 0.04), (0.10, 0.04)] {
                part([dx, 0.06, dz], [0.03, 0.12, 0.03], [0.80, 0.62, 0.28]);
            }
        }
        // A sealed jar with a stalk of the crop.
        4 => {
            part([0.0, 0.04, 0.0], [0.24, 0.08, 0.24], STEEL);
            part([0.0, 0.24, 0.0], [0.03, 0.34, 0.03], [0.70, 0.30, 0.62]);
            part([0.0, 0.42, 0.0], [0.10, 0.12, 0.10], [0.86, 0.45, 0.80]);
            part([0.0, 0.54, 0.0], [0.24, 0.05, 0.24], STEEL);
        }
        // One star on a rod for each trip.
        _ => {
            part([0.0, 0.03, 0.0], [0.16, 0.06, 0.16], STEEL);
            part([0.0, 0.25, 0.0], [0.02, 0.40, 0.02], STEEL);
            part([0.0, 0.50, 0.0], [0.13, 0.13, 0.13], [1.0, 0.86, 0.52]);
        }
    }
}

pub fn build(mesh: &mut Mesh, grid: &ShipGrid, t: &Trophies, place: &dyn Fn(Vec3) -> Vec3) {
    if !has_new_layout(grid) {
        return;
    }
    let floor = (-grid.half_sizes[1] + 1) as f32;
    let hull_z = grid.half_sizes[2] as f32;
    let mut art = Art { mesh, place };
    interior(&mut art, floor);
    machines(&mut art, floor);
    hangar(&mut art, grid.half_sizes[0] as f32);
    trophies(&mut art, floor, t);
    exterior(&mut art, hull_z);
}

/// Modelo completo em miniatura para a vista orbital, junto ao globo.
pub fn orbital_model(mesh: &mut Mesh, hull_half: [i64; 3], place: &dyn Fn(Vec3) -> Vec3) {
    let mut art = Art { mesh, place };
    let [x, y, z] = hull_half.map(|v| v as f32 * 2.0 + 1.0);
    art.boxy([0.0, 0.0, 0.0], [x, y, z], WHITE);
    exterior(&mut art, hull_half[2] as f32);
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;

    #[test]
    fn hull_has_bow_side_and_floor_windows_with_mullions() {
        let grid = ShipGrid::docked_hull(DVec3::ZERO, (DVec3::X, DVec3::Y, DVec3::Z));
        let [hx, hy, hz] = grid.half_sizes;
        let count = |f: &dyn Fn(&[i64; 3]) -> bool| {
            grid.cells
                .keys()
                .filter(|c| f(c) && is_window(&grid, **c))
                .count()
        };
        assert!(count(&|c| c[1] == -hy) > 20, "floor");
        assert!(count(&|c| c[2] == hz) > 20, "bow");
        assert!(count(&|c| c[0].abs() == hx) > 10, "sides");
        // Mullions stay solid and visible.
        assert!(!is_window(&grid, [0, -hy, hz - 4]));
        assert!(!is_window(&grid, [5, 0, hz]));
    }
}
