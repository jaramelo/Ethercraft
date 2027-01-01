//! Building blocks in the spirit of Minecraft's: worked stone (polished,
//! bricks, tiles) of every rock, concrete, textile, ceramic, stained glass
//! and lamps in sixteen colours, stained planks, metal blocks, clay bricks
//! and rubble. Every one is an ordinary voxel, so it also takes the slab,
//! stairs and wall shapes (`Voxel::with_shape`).
//!
//! Ids 1000.. in a fixed order; textures are 16×16 pixel art per style.
use super::blocks_registry::MaterialDef;
use crate::core::seed::mix64;

pub const FIRST_ID: u16 = 1000;
/// Fixed ranges used by `const fn` checks in `voxel::block` (see test).
pub const GLASS_FIRST: u16 = 1084;
pub const LAMP_FIRST: u16 = 1100;
pub const GRATE: u16 = 1129;
/// Farm blocks (see `game::farming`).
pub const HIVE: u16 = 1133;
pub const MUSHROOM_BED: u16 = 1134;
pub const HYDRO_TRAY: u16 = 1135;
/// Artisan bench, six paintings, sixteen banners.
pub const ARTISAN_BENCH: u16 = 1136;
pub const PAINTING_FIRST: u16 = 1137;
pub const BANNER_FIRST: u16 = 1143;
/// Archaeology: suspicious earth (ruin floors) and the museum display case.
pub const SUSPICIOUS: u16 = 1159;
pub const DISPLAY_CASE: u16 = 1160;
/// Organic scraps in, fertiliser out; `state_data` is the fill (0..=7).
pub const COMPOSTER: u16 = 1161;
/// Planks of the twelve heartwoods (`orchard::WOODS`).
pub const OWN_PLANKS_FIRST: u16 = 1162;
/// Instruments left on the ground (see `game::sensors`).
pub const SEISMOGRAPH: u16 = 1174;
pub const WEATHER_STATION: u16 = 1175;
/// Mends soil, woods and wildlife around it (see `restoration`).
pub const RESTORATION: u16 = 1176;
/// Marks land where nobody hunts or digs (see `reserve`).
pub const RESERVE_MARK: u16 = 1177;
/// Tells of the people who lived in one layer of a hill (see `universe::tell`).
pub const PLAQUE: u16 = 1178;
/// What the rain of `universe::petrify` makes of a tree.
pub const PETRIFIED_WOOD: u16 = 1179;
pub const PETRIFIED_LEAVES: u16 = 1180;
/// The rock of `universe::lodestone`.
pub const MAGNETITE: u16 = 1181;
/// The parasite of `universe::strangler`.
pub const PARASITE_LEAVES: u16 = 1182;
pub const HOLLOW_TRUNK: u16 = 1183;
pub const MOTHER_ROOT: u16 = 1184;
/// The fallen arks of `universe::hulk`: what feeds their forest, the fungus
/// of the holds, and hull plate that moss took.
pub const SHIP_HEART: u16 = 1185;
pub const LANTERN_CAP: u16 = 1186;
pub const MOSSY_PLATE: u16 = 1187;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Polished,
    Bricks,
    Tiles,
    Concrete,
    Textile,
    Ceramic,
    Glass,
    Lamp,
    Planks,
    Metal,
    Grate,
    Rubble,
    Hive,
    MushroomBed,
    Hydroponic,
    Artisan,
    Painting,
    Banner,
    Suspicious,
    DisplayCase,
    Composter,
    Seismograph,
    WeatherStation,
    Restoration,
    ReserveMark,
    Plaque,
    StoneWood,
    StoneLeaves,
    Magnetite,
    ParasiteLeaves,
    HollowTrunk,
    MotherRoot,
    ShipHeart,
    LanternCap,
    MossyPlate,
}

/// The sixteen dyes, with the mineral that serves as each pigment.
pub const DYES: [(&str, [u8; 3], u16); 16] = [
    ("branco", [236, 236, 232], 287),
    ("cinza-claro", [160, 160, 156], 286),
    ("cinza", [92, 94, 98], 283),
    ("preto", [30, 30, 34], 843),
    ("marrom", [112, 72, 44], 827),
    ("vermelho", [170, 46, 40], 846),
    ("laranja", [224, 112, 30], 829),
    ("amarelo", [236, 196, 48], 292),
    ("lima", [124, 192, 44], 828),
    ("verde", [66, 110, 40], 835),
    ("ciano", [36, 140, 150], 836),
    ("azul-claro", [96, 170, 222], 845),
    ("azul", [46, 62, 160], 834),
    ("roxo", [116, 50, 166], 832),
    ("magenta", [180, 60, 170], 296),
    ("rosa", [232, 140, 170], 837),
];

/// Rocks that can be cut: (block id, name).
pub const STONES: [(u16, &str); 12] = [
    (1, "basalto"),
    (278, "granito"),
    (279, "gnaisse"),
    (280, "xisto"),
    (281, "xisto azul"),
    (282, "arenito"),
    (283, "folhelho"),
    (284, "calcário"),
    (285, "mármore"),
    (288, "riolito"),
    (289, "andesito"),
    (842, "travertino"),
];

/// Wood stains for planks: (name, colour, dye index).
const WOODS: [(&str, [u8; 3], usize); 8] = [
    ("claras", [214, 184, 132], 0),
    ("cor de mel", [196, 140, 64], 7),
    ("castanhas", [128, 84, 50], 4),
    ("escuras", [70, 46, 30], 3),
    ("avermelhadas", [150, 62, 44], 5),
    ("acinzentadas", [130, 124, 116], 2),
    ("esverdeadas", [92, 112, 70], 9),
    ("azuladas", [70, 92, 128], 12),
];

#[derive(Clone, Debug)]
pub struct Def {
    pub id: u16,
    pub name: String,
    pub color: [f32; 3],
    pub style: Style,
    pub category: &'static str,
}

fn rgb(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| f32::from(v) / 255.0)
}

pub fn defs() -> &'static [Def] {
    static DEFS: std::sync::OnceLock<Vec<Def>> = std::sync::OnceLock::new();
    DEFS.get_or_init(|| {
        let mut out = Vec::new();
        let mut push = |name: String, color: [f32; 3], style: Style, category: &'static str| {
            let id = FIRST_ID + out.len() as u16;
            out.push(Def { id, name, color, style, category });
        };
        for (id, name) in STONES {
            let c = super::scene::voxel_color(id);
            push(format!("{} polido", capital(name)), c, Style::Polished, "Construção · Pedra");
            push(format!("Tijolos de {name}"), c.map(|v| v * 0.92), Style::Bricks, "Construção · Pedra");
            push(format!("Ladrilho de {name}"), c.map(|v| v * 0.96), Style::Tiles, "Construção · Pedra");
        }
        for (name, c, _) in DYES {
            push(format!("Concreto {name}"), rgb(c), Style::Concrete, "Construção · Concreto");
        }
        for (name, c, _) in DYES {
            push(format!("Tecido {name}"), rgb(c), Style::Textile, "Construção · Tecido");
        }
        for (name, c, _) in DYES {
            push(format!("Cerâmica {}", feminine(name)), rgb(c).map(|v| v * 0.85 + 0.08), Style::Ceramic, "Construção · Cerâmica");
        }
        for (name, c, _) in DYES {
            push(format!("Vidro {name}"), rgb(c), Style::Glass, "Construção · Vidro");
        }
        for (name, c, _) in DYES {
            push(format!("Lâmpada {}", feminine(name)), rgb(c), Style::Lamp, "Luz");
        }
        for (name, c, _) in WOODS {
            push(format!("Tábuas {name}"), rgb(c), Style::Planks, "Construção · Madeira");
        }
        for (name, c) in [
            ("Bloco de aço", [150, 156, 162]),
            ("Bloco de cobre", [196, 112, 70]),
            ("Bloco de cobre oxidado", [84, 168, 140]),
            ("Bloco de ouro", [236, 194, 60]),
            ("Bloco de bronze", [176, 130, 70]),
        ] {
            push(name.into(), rgb(c), Style::Metal, "Construção · Metal");
        }
        push("Grade de aço".into(), rgb([120, 126, 132]), Style::Grate, "Construção · Metal");
        push("Tijolos de argila".into(), rgb([164, 84, 62]), Style::Bricks, "Construção · Pedra");
        push("Tijolos musgosos".into(), rgb([120, 120, 96]), Style::Bricks, "Construção · Pedra");
        push("Pedregulho".into(), rgb([122, 122, 120]), Style::Rubble, "Construção · Pedra");
        push("Colmeia".into(), rgb([196, 150, 82]), Style::Hive, "Agricultura");
        push("Canteiro de cogumelos".into(), rgb([82, 60, 46]), Style::MushroomBed, "Agricultura");
        push("Bandeja hidropônica".into(), rgb([220, 226, 228]), Style::Hydroponic, "Agricultura");
        push("Bancada de artesão".into(), rgb([168, 120, 72]), Style::Artisan, "Estações");
        for name in PAINTINGS {
            push(format!("Quadro: {name}"), rgb([120, 90, 60]), Style::Painting, "Construção · Arte");
        }
        for (name, c, _) in DYES {
            push(format!("Estandarte {name}"), rgb(c), Style::Banner, "Construção · Arte");
        }
        push("Terra suspeita".into(), rgb([150, 124, 92]), Style::Suspicious, "Arqueologia");
        push("Vitrine de museu".into(), rgb([176, 214, 222]), Style::DisplayCase, "Arqueologia");
        push("Composteira".into(), rgb([124, 86, 50]), Style::Composter, "Agricultura");
        for wood in &crate::orchard::WOODS {
            push(format!("Tábuas de {}", wood.name), rgb(wood.color), Style::Planks, "Construção · Madeira");
        }
        push("Sismógrafo".into(), rgb([224, 206, 170]), Style::Seismograph, "Ciência");
        push("Estação ambiental".into(), rgb([206, 220, 226]), Style::WeatherStation, "Ciência");
        push("Estação de restauração".into(), rgb([150, 190, 120]), Style::Restoration, "Ciência");
        push("Marco de reserva".into(), rgb([196, 160, 96]), Style::ReserveMark, "Ciência");
        push("Placa de época".into(), rgb([150, 118, 70]), Style::Plaque, "Arqueologia");
        push("Madeira petrificada".into(), rgb([128, 112, 102]), Style::StoneWood, "Rochas");
        push("Folhas petrificadas".into(), rgb([214, 204, 182]), Style::StoneLeaves, "Rochas");
        push("Magnetita".into(), rgb([70, 72, 88]), Style::Magnetite, "Rochas");
        push("Folhas de dona-da-mata".into(), rgb([198, 62, 78]), Style::ParasiteLeaves, "Agricultura");
        push("Tronco oco".into(), rgb([146, 122, 98]), Style::HollowTrunk, "Construção · Madeira");
        push("Raiz-mãe".into(), rgb([236, 116, 74]), Style::MotherRoot, "Agricultura");
        push("Núcleo de cultivo".into(), rgb([150, 226, 132]), Style::ShipHeart, "Ciência");
        push("Cogumelo-lanterna".into(), rgb([92, 206, 196]), Style::LanternCap, "Agricultura");
        push("Chapa com musgo".into(), rgb([176, 184, 178]), Style::MossyPlate, "Construção · Metal");
        out
    })
}

/// Dye name after a feminine noun: "Cerâmica branca".
fn feminine(dye: &str) -> String {
    match dye {
        "branco" | "preto" | "vermelho" | "amarelo" | "roxo" | "cinza-claro" | "azul-claro" => format!("{}a", &dye[..dye.len() - 1]),
        _ => dye.into(),
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

pub fn last_id() -> u16 {
    FIRST_ID + defs().len() as u16 - 1
}

fn def(id: u16) -> Option<&'static Def> {
    defs().get(usize::from(id.checked_sub(FIRST_ID)?))
}

/// Id of a named block family member (for recipes and tests).
pub fn id_of(name: &str) -> Option<u16> {
    defs().iter().find(|d| d.name == name).map(|d| d.id)
}

pub fn name(id: u16) -> Option<&'static str> {
    def(id).map(|d| d.name.as_str())
}

pub fn category(id: u16) -> Option<&'static str> {
    def(id).map(|d| d.category)
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn style(id: u16) -> Option<Style> {
    def(id).map(|d| d.style)
}

pub fn all_ids() -> impl Iterator<Item = u16> {
    FIRST_ID..=last_id()
}

pub fn color(id: u16) -> Option<[f32; 3]> {
    def(id).map(|d| d.color)
}

/// True for the whole id range, known before the table is built (const use).
pub const fn in_range(id: u16) -> bool {
    id >= FIRST_ID && id < FIRST_ID + 200
}

/// Crafting family, so worked stone still counts as stone.
pub fn family(id: u16) -> Option<crate::crafting::Family> {
    use crate::crafting::Family as F;
    Some(match def(id)?.style {
        Style::Polished | Style::Bricks | Style::Tiles | Style::Rubble => F::Rock,
        Style::Concrete | Style::Ceramic | Style::Glass => F::Sediment,
        Style::Textile | Style::Planks => F::Organic,
        Style::Metal | Style::Grate | Style::Seismograph | Style::WeatherStation | Style::Restoration => F::Metal,
        Style::Lamp => F::Carbon,
        Style::Suspicious | Style::DisplayCase | Style::Plaque => F::Sediment,
        Style::StoneWood | Style::StoneLeaves | Style::Magnetite => F::Rock,
        Style::ReserveMark | Style::ParasiteLeaves | Style::HollowTrunk | Style::MotherRoot | Style::LanternCap => F::Organic,
        Style::ShipHeart | Style::MossyPlate => F::Metal,
        Style::Composter | Style::Hive | Style::MushroomBed | Style::Hydroponic | Style::Artisan | Style::Painting | Style::Banner => F::Organic,
    })
}

pub fn first_layer() -> u32 {
    super::blocks_textures::turf_side_last() + 1
}

/// One display-case variant per museum piece (empty case excluded); the
/// archaeology test keeps the catalog in step with this count.
pub const DISPLAY_VARIANTS: u32 = 22;

pub fn last_layer() -> u32 {
    first_layer() + defs().len() as u32 - 1 + DISPLAY_VARIANTS
}

/// Layer of the display case holding piece `code` (0 = empty).
pub fn case_layer(code: u8) -> u32 {
    match u32::from(code).min(DISPLAY_VARIANTS) {
        0 => first_layer() + u32::from(DISPLAY_CASE - FIRST_ID),
        piece => first_layer() + defs().len() as u32 - 1 + piece,
    }
}

pub fn material(id: u16) -> Option<MaterialDef> {
    let d = def(id)?;
    let (hardness, roughness, metallic, emission) = match d.style {
        Style::Polished => (5.0, 0.30, 0.0, 0.0),
        Style::Bricks | Style::Tiles | Style::Rubble => (5.0, 0.80, 0.0, 0.0),
        Style::Concrete => (4.0, 0.85, 0.0, 0.0),
        Style::Textile => (0.8, 1.0, 0.0, 0.0),
        Style::Ceramic => (4.5, 0.55, 0.0, 0.0),
        Style::Glass => (5.5, 0.10, 0.0, 0.0),
        Style::Lamp => (1.5, 0.40, 0.0, 1.0),
        Style::Planks => (2.0, 0.75, 0.0, 0.0),
        Style::Metal => (5.0, 0.35, 0.9, 0.0),
        Style::Grate => (5.0, 0.40, 0.9, 0.0),
        Style::Composter | Style::Hive | Style::MushroomBed => (1.5, 0.85, 0.0, 0.0),
        Style::Hydroponic => (2.0, 0.40, 0.0, 0.0),
        Style::Seismograph | Style::WeatherStation | Style::Restoration => (2.5, 0.45, 0.2, 0.0),
        Style::Artisan | Style::ReserveMark => (2.0, 0.75, 0.0, 0.0),
        Style::Painting | Style::Banner => (0.8, 0.90, 0.0, 0.0),
        Style::Suspicious => (1.0, 0.95, 0.0, 0.0),
        Style::DisplayCase => (3.0, 0.15, 0.0, 0.0),
        Style::Plaque => (6.0, 0.35, 0.6, 0.0),
        Style::StoneWood => (4.0, 0.45, 0.0, 0.0),
        Style::StoneLeaves => (1.2, 0.8, 0.0, 0.0),
        Style::Magnetite => (5.0, 0.32, 0.75, 0.0),
        Style::ParasiteLeaves => (0.3, 0.9, 0.0, 0.0),
        Style::HollowTrunk => (1.2, 0.85, 0.0, 0.0),
        Style::MotherRoot => (6.0, 0.5, 0.0, 0.7),
        Style::ShipHeart => (6.0, 0.3, 0.4, 1.0),
        Style::LanternCap => (0.3, 0.7, 0.0, 0.8),
        Style::MossyPlate => (4.0, 0.7, 0.3, 0.0),
    };
    let hardness = id.checked_sub(OWN_PLANKS_FIRST).and_then(|k| crate::orchard::WOODS.get(usize::from(k))).map_or(hardness, |w| w.hardness);
    Some(MaterialDef {
        id,
        name: d.name.clone(),
        category: d.category.to_owned(),
        hardness,
        melting_point: 1_200.0,
        roughness,
        metallic,
        emission,
        corrosive_resistance: 0.6,
        texture_index: first_layer() + u32::from(id - FIRST_ID),
    })
}

/// 16×16 logical pixels (4×4 texels each), seamless; alpha 0 = hole.
pub fn art(layer: u32) -> Option<Vec<u8>> {
    let index = layer.checked_sub(first_layer())? as usize;
    // Layers past the block catalog are display-case variants, one per piece.
    let variant = index
        .checked_sub(defs().len())
        .filter(|k| (*k as u32) < DISPLAY_VARIANTS)
        .map(|k| k as u8 + 1);
    let d = if variant.is_some() {
        def(DISPLAY_CASE)?
    } else {
        defs().get(index)?
    };
    let size = super::blocks_textures::TEX_SIZE as usize;
    let mut pixels = vec![255_u8; size * size * 4];
    let h = |x: i32, y: i32, salt: u64| {
        let v = mix64(0x4255_494c ^ salt ^ ((x.rem_euclid(16) as u64) << 8) ^ ((y.rem_euclid(16) as u64) << 20) ^ (index as u64) << 40);
        (v & 0xFFFF) as f32 / 65_536.0
    };
    let base = d.color;
    let piece = variant.map(|code| {
        let id = crate::archaeology::piece_at(code).unwrap_or(0);
        let v = mix64(0x5049_4543 ^ u64::from(id));
        [
            0.30 + (v & 0xff) as f32 / 255.0 * 0.65,
            0.30 + ((v >> 8) & 0xff) as f32 / 255.0 * 0.65,
            0.30 + ((v >> 16) & 0xff) as f32 / 255.0 * 0.65,
        ]
    });
    for y in 0..16_i32 {
        for x in 0..16_i32 {
            let (shade, alpha) = pixel(d, x, y, &h);
            let mut color = if d.style == Style::Painting {
                painting_pixel(usize::from(d.id - PAINTING_FIRST), x, y, &h)
            } else {
                base.map(|c| c * shade)
            };
            // Moss is green on any metal.
            if d.style == Style::MossyPlate && shade < 0.68 {
                color = [0.30 * shade * 1.5, 0.48 * shade * 1.5, 0.20 * shade * 1.5];
            }
            if let Some(tint) = piece {
                if let Some(c) = artifact_pixel(tint, x, y) {
                    color = c;
                }
            }
            let rgb = color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
            for dy in 0..4 {
                for dx in 0..4 {
                    let i = ((y as usize * 4 + dy) * size + x as usize * 4 + dx) * 4;
                    pixels[i..i + 3].copy_from_slice(&rgb);
                    pixels[i + 3] = alpha;
                }
            }
        }
    }
    Some(pixels)
}

/// The artifact shown inside a variant display case: a round-bodied vase on
/// the pedestal, tinted uniquely for each donated piece.
fn artifact_pixel(tint: [f32; 3], x: i32, y: i32) -> Option<[f32; 3]> {
    let (dx, dy) = ((x - 7) as f32, (y - 8) as f32);
    let body = (4..=11).contains(&y) && dx.abs() * 0.85 + dy.abs() * 0.55 < 2.7;
    let neck = (x - 7).abs() <= 1 && (4..=6).contains(&y);
    let lip = y == 4 && (x - 7).abs() <= 2;
    (body || neck || lip).then(|| {
        let shine = 0.75 + 0.35 * ((x + y).rem_euclid(3)) as f32 / 2.0;
        tint.map(|c| (c * shine).min(1.0))
    })
}

const PAINTINGS: [&str; 6] = ["a Terra", "a nave Lázaro-09", "Vesper", "céu estrelado", "montanhas", "abstrato"];

/// Full-colour pixel of painting `k`, with a wooden frame.
fn painting_pixel(k: usize, x: i32, y: i32, h: &dyn Fn(i32, i32, u64) -> f32) -> [f32; 3] {
    if x == 0 || y == 0 || x == 15 || y == 15 {
        return [0.42, 0.28, 0.16];
    }
    let (fx, fy) = (x as f32, y as f32);
    let d = |cx: f32, cy: f32| ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
    let star = h(x, y, 21) < 0.06;
    match k {
        0 => {
            // The Earth on black: oceans, continents, clouds.
            if d(7.5, 7.5) <= 5.6 {
                let land = h(x / 2, y / 2, 22) < 0.42;
                let cloud = h(x, y / 2, 23) < 0.12;
                if cloud { [0.92, 0.94, 0.96] } else if land { [0.30, 0.55, 0.25] } else { [0.12, 0.32, 0.70] }
            } else if star { [0.9, 0.9, 0.85] } else { [0.03, 0.03, 0.08] }
        }
        1 => {
            // The ship over a night sky, engines glowing.
            let body = fy >= 7.0 && fy <= 9.0 && fx >= 3.0 && fx <= 12.0;
            let wing = (fy - 8.0).abs() <= (12.0 - fx) * 0.5 && fx >= 6.0 && fx <= 12.0 && (fy - 8.0).abs() <= 3.0;
            let engine = fx <= 3.0 && fx >= 2.0 && (7.0..=9.0).contains(&fy);
            if engine { [1.0, 0.55, 0.15] } else if body || wing { [0.72, 0.74, 0.78] } else if star { [0.9, 0.9, 1.0] } else { [0.05, 0.07, 0.16 + fy * 0.01] }
        }
        2 => {
            // Vesper's portrait: ears, head, cyan eyes, blush.
            let ear = (fy < 6.0 && fy > 1.5) && ((fx - 4.5).abs() < (6.0 - fy) * 0.6 || (fx - 10.5).abs() < (6.0 - fy) * 0.6);
            if (x == 5 || x == 10) && y == 8 { [0.30, 0.80, 0.95] } else if (x == 4 || x == 11) && y == 10 { [0.95, 0.55, 0.62] } else if d(7.5, 8.5) <= 4.8 || ear { [0.30, 0.22, 0.38] } else { [0.62, 0.48, 0.70] }
        }
        3 => {
            // Starry sky with a pink nebula.
            let neb = ((fx - 9.0) * 0.4).sin() + ((fy - 6.0) * 0.5).cos() > 1.2;
            if star { [1.0, 1.0, 0.9] } else if neb { [0.55, 0.25, 0.50] } else { [0.06 + fy * 0.012, 0.05, 0.18 + fy * 0.02] }
        }
        4 => {
            // Layered mountains, snow caps, a green valley.
            let ridge1 = 6.0 + ((fx * 0.9).sin() * 2.0);
            let ridge2 = 9.0 + ((fx * 0.6 + 1.0).sin() * 1.5);
            if fy >= 12.0 { [0.30, 0.50, 0.25] } else if fy >= ridge2 { [0.28, 0.32, 0.45] } else if fy >= ridge1 { if fy < ridge1 + 1.0 { [0.92, 0.94, 0.96] } else { [0.45, 0.48, 0.58] } } else { [0.55, 0.72, 0.90] }
        }
        _ => {
            // Abstract: coloured rectangles and black lines.
            let line = x == 5 || x == 11 || y == 4 || y == 10;
            if line { [0.06, 0.06, 0.06] } else if x < 5 && y < 4 { [0.80, 0.15, 0.12] } else if x > 11 && y > 10 { [0.15, 0.25, 0.70] } else if x > 5 && x < 11 && y > 10 { [0.92, 0.80, 0.15] } else { [0.92, 0.92, 0.88] }
        }
    }
}

/// Brightness multiplier and alpha of one logical pixel.
fn pixel(d: &Def, x: i32, y: i32, h: &dyn Fn(i32, i32, u64) -> f32) -> (f32, u8) {
    let n = h(x, y, 1);
    let mottle = 0.94 + h(x / 2, y / 2, 2) * 0.10;
    match d.style {
        Style::Polished => {
            // Smooth slab with a bevelled rim and faint veins.
            let rim = if x == 0 || y == 0 { 1.12 } else if x == 15 || y == 15 { 0.80 } else { 1.0 };
            let vein = if (x + y * 2 + (h(x, 0, 3) * 3.0) as i32).rem_euclid(11) == 0 && h(x, y, 4) < 0.6 { 0.90 } else { 1.0 };
            (rim * vein * (0.98 + n * 0.05), 255)
        }
        Style::Bricks => {
            // Running bond: 8×4 bricks, light mortar, chipped edges.
            let row = y.div_euclid(4);
            let offset = if row % 2 == 0 { 0 } else { 4 };
            let mortar = y.rem_euclid(4) == 3 || (x + offset).rem_euclid(8) == 7;
            let mossy = d.name.contains("musgo") && h(x / 2, y / 2, 5) < 0.35;
            if mortar {
                (if mossy { 0.80 } else { 1.18 }, 255)
            } else {
                let brick = h((x + offset).div_euclid(8), row, 6);
                let edge = y.rem_euclid(4) == 0 || (x + offset).rem_euclid(8) == 0;
                let tint = 0.86 + brick * 0.22;
                let moss = if mossy { 0.70 } else { 1.0 };
                (tint * moss * if edge { 1.08 } else { 1.0 } * (0.97 + n * 0.06), 255)
            }
        }
        Style::Tiles => {
            // Four 8×8 tiles with grooves and a carved diamond each.
            let (lx, ly) = (x.rem_euclid(8), y.rem_euclid(8));
            let groove = lx == 7 || ly == 7;
            let diamond = ((lx - 3).abs() + (ly - 3).abs()) == 2;
            let shade = if groove { 0.72 } else if diamond { 0.86 } else if lx == 0 || ly == 0 { 1.10 } else { 1.0 };
            (shade * (0.98 + n * 0.04), 255)
        }
        Style::Concrete => (0.90 + n * 0.17, 255),
        Style::Textile => {
            // Knit: rows of small "v" stitches.
            let stitch = ((x.rem_euclid(4) as f32 - 1.5).abs() as i32) == y.rem_euclid(3);
            (if stitch { 1.10 } else { 0.90 } * (0.97 + n * 0.06), 255)
        }
        Style::Ceramic => {
            let glaze = if h(x / 3, y / 3, 7) < 0.15 { 1.12 } else { 1.0 };
            (glaze * mottle, 255)
        }
        Style::Glass => {
            // Clear pane with a tinted frame and two streaks of colour.
            let frame = x == 0 || y == 0 || x == 15 || y == 15;
            let streak = (x - y).rem_euclid(16) == 3 || (x - y).rem_euclid(16) == 4 || (x + y).rem_euclid(16) == 12;
            if frame {
                (0.85, 255)
            } else if streak && x > 1 && y > 1 && x < 14 && y < 14 {
                (1.15, 255)
            } else {
                (1.0, 0)
            }
        }
        Style::Lamp => {
            // Dark metal cage around a bright coloured core.
            let cage = x <= 1 || y <= 1 || x >= 14 || y >= 14 || x == 8 || y == 8;
            if cage {
                (0.28, 255)
            } else {
                let glow = 1.30 - (((x - 8) as f32).hypot((y - 8) as f32) / 10.0);
                (glow.max(0.95), 255)
            }
        }
        Style::Planks => {
            // Four boards per block, grain lines and offset board ends.
            let board = y.div_euclid(4);
            let seam = y.rem_euclid(4) == 3;
            let end = (x + board * 5).rem_euclid(16) == 0;
            let grain = if h(x / 3, y, 8) < 0.25 { 0.90 } else { 1.0 };
            let tone = 0.92 + h(0, board, 9) * 0.14;
            (if seam || end { 0.70 } else { tone * grain }, 255)
        }
        Style::Metal => {
            // Brushed plate, bevelled border and four rivets.
            let border = if x == 0 || y == 0 { 1.15 } else if x == 15 || y == 15 { 0.78 } else { 1.0 };
            let rivet = matches!((x, y), (2, 2) | (13, 2) | (2, 13) | (13, 13));
            let brushed = 0.95 + h(0, y, 10) * 0.10;
            (if rivet { 1.30 } else { border * brushed }, 255)
        }
        Style::Grate => {
            let bar = x.rem_euclid(4) == 0 || y.rem_euclid(4) == 0;
            if bar { (1.0 + n * 0.1, 255) } else { (1.0, 0) }
        }
        Style::Hive => {
            // Wooden slats, a dark entrance and honey dripping from the seams.
            let slat = y.rem_euclid(4) == 3;
            let entrance = (6..=9).contains(&x) && (12..=13).contains(&y);
            let drip = slat && h(x, y / 4, 12) < 0.25 || (y.rem_euclid(4) == 0 && h(x, y / 4 - 1, 12) < 0.12);
            if entrance {
                (0.25, 255)
            } else if drip {
                (1.30, 255)
            } else {
                (if slat { 0.72 } else { 0.95 + n * 0.08 }, 255)
            }
        }
        Style::Composter => {
            // Slatted bin: dark gaps show the scraps inside.
            let post = x <= 1 || x >= 14;
            let gap = !post && y.rem_euclid(5) == 4;
            (if gap { 0.30 + h(x, y, 17) * 0.35 } else if post { 0.78 } else { 1.05 + n * 0.12 }, 255)
        }
        Style::Seismograph => {
            // A drum of pale paper with the line of the last tremor.
            let paper = (2..=13).contains(&x) && (3..=11).contains(&y);
            let pen = |x: i32| 7 + [0, 0, 1, -1, 0, 3, -3, 2, -1, 0, 0, 0][(x - 2).clamp(0, 11) as usize];
            let (from, to) = (pen(x - 1), pen(x));
            let line = (from.min(to)..=from.max(to)).contains(&y);
            let shade = if paper && line { 0.18 } else if paper { 1.05 } else if y >= 13 { 0.28 } else { 0.42 + n * 0.06 };
            (shade, 255)
        }
        Style::Restoration => {
            // A pale sprout in a dark window, over a slotted tray of soil.
            let window = (2..=13).contains(&x) && (1..=10).contains(&y);
            let stem = (7..=8).contains(&x) && (4..=10).contains(&y);
            let leaf = |cx: i32, cy: i32| (x - cx).pow(2) + 2 * (y - cy).pow(2) <= 6;
            let sprout = stem || leaf(5, 4) || leaf(10, 3);
            let slot = y >= 12 && x.rem_euclid(4) == 1;
            (if window && sprout { 1.25 } else if window { 0.24 } else if slot { 0.35 } else { 0.72 + n * 0.06 }, 255)
        }
        Style::StoneWood => {
            // The grain of the trunk, with veins of pale quartz across it.
            let grain = h(x, y / 5, 41);
            let vein = (x + y * 2 + (h(x / 3, y / 3, 42) * 4.0) as i32).rem_euclid(13) == 0;
            (if vein { 1.45 } else { 0.70 + grain * 0.42 + n * 0.08 }, 255)
        }
        Style::ParasiteLeaves => {
            // Narrow leaves in tufts, with small pale flowers.
            let (a, b) = ((x + y).rem_euclid(5), (x - y).rem_euclid(5));
            let flower = h(x / 2, y / 2, 61) > 0.92;
            (if flower { 1.55 } else if a == 0 || b == 0 { 0.62 } else { 0.86 + n * 0.3 }, 255)
        }
        Style::HollowTrunk => {
            // Dry fibres with holes where the parasite went in.
            let grain = h(x, y / 6, 62);
            let hole = (x - 5).pow(2) + (y - 6).pow(2) <= 4 || (x - 11).pow(2) + (y - 11).pow(2) <= 3;
            (if hole { 0.22 } else { 0.68 + grain * 0.4 + n * 0.08 }, 255)
        }
        Style::MotherRoot => {
            // Thick veins that shine around a dark middle.
            let r = (x - 8).pow(2) + (y - 8).pow(2);
            let vein = (x - 8).abs() == (y - 8).abs() || x == 8 || y == 8;
            (if r <= 5 { 0.35 } else if vein { 1.5 } else { 0.72 + n * 0.2 }, 255)
        }
        Style::ShipHeart => {
            // A lit chamber with a sprout, in a riveted frame.
            let frame = x <= 1 || y <= 1 || x >= 14 || y >= 14;
            let stem = (7..=8).contains(&x) && y >= 6 && y <= 12;
            let leaf = (y - 5).abs() + (x - 5).abs() <= 2 || (y - 7).abs() + (x - 11).abs() <= 2;
            (if frame { 0.34 + n * 0.08 } else if stem || leaf { 0.55 } else { 1.12 + n * 0.12 }, 255)
        }
        Style::LanternCap => {
            // Round caps close together, each with a pale rim.
            let (a, b) = ((x + y / 5 * 3).rem_euclid(6) - 3, y.rem_euclid(5) - 2);
            let r = a * a + b * b;
            (if r <= 1 { 1.25 } else if r <= 4 { 1.0 } else if r <= 6 { 1.4 } else { 0.42 + n * 0.1 }, 255)
        }
        Style::MossyPlate => {
            // Riveted plate; the moss comes from the joints.
            let joint = x % 8 == 0 || y % 8 == 0;
            let moss = h(x / 2, y / 2, 71) > if joint { 0.35 } else { 0.62 };
            (if moss { 0.50 + n * 0.16 } else if joint { 0.70 } else { 0.98 + n * 0.06 }, 255)
        }
        Style::Magnetite => {
            // Plates of dark crystal with bright edges, like the octahedra it
            // grows in.
            let facet = h((x + y) / 5, (x - y).div_euclid(5), 51);
            let edge = (x + y).rem_euclid(5) == 0 || (x - y).rem_euclid(5) == 0;
            let glint = edge && h(x, y, 52) > 0.72;
            (if glint { 1.75 } else if edge { 0.62 } else { 0.74 + facet * 0.5 + n * 0.06 }, 255)
        }
        Style::StoneLeaves => {
            // Prints of leaves in lime: a pale rim around each, dark gaps.
            let (a, b) = ((x + y / 4 * 2) % 5, y % 4);
            let gap = a == 0 && b == 0 || h(x, y, 43) < 0.04;
            (if gap { 0.78 } else if a == 2 { 0.88 } else { 0.94 + n * 0.14 }, 255)
        }
        Style::Plaque => {
            // Worn bronze: a rim, a sign on top and four lines of writing.
            let rim = x == 0 || x == 15 || y == 0 || y == 15;
            let sign = (3..=5).contains(&y) && (6..=9).contains(&x) && (y == 4 || x == 7 || x == 8);
            let text = y >= 7 && y <= 13 && y % 2 == 1 && (2..=13).contains(&x) && (x * 7 + y * 5) % 11 != 0;
            (if rim { 0.55 } else if sign { 1.45 } else if text { 0.40 } else { 0.92 + n * 0.12 }, 255)
        }
        Style::ReserveMark => {
            // A pale paw burnt into a framed board.
            let frame = x <= 1 || x >= 14 || y <= 1 || y >= 14;
            let round = |cx: i32, cy: i32, r: i32| (x - cx).pow(2) + (y - cy).pow(2) <= r;
            let paw = round(8, 10, 7) || round(4, 7, 2) || round(7, 4, 2) || round(10, 4, 2) || round(12, 7, 2);
            (if frame { 0.42 } else if paw { 1.3 } else { 0.66 + n * 0.08 - if y % 5 == 0 { 0.1 } else { 0.0 } }, 255)
        }
        Style::WeatherStation => {
            // Louvred white box, a dark dial and a thin red mark.
            let (dx, dy) = (x - 8, y - 5);
            let dial = dx * dx + dy * dy <= 10;
            let hand = dial && dx == dy && dx >= 0;
            let louvre = y >= 10 && y.rem_euclid(2) == 0;
            (if hand { 1.2 } else if dial { 0.35 } else if louvre { 0.60 } else { 1.0 + n * 0.05 }, 255)
        }
        Style::MushroomBed => {
            // Dark substrate with little red and pale caps.
            let cap = h(x / 3, y / 3, 13);
            let local = (x.rem_euclid(3), y.rem_euclid(3));
            if cap < 0.30 && local != (2, 2) && local.1 < 2 {
                (if cap < 0.15 { 2.6 } else { 3.2 }, 255)
            } else {
                (0.80 + n * 0.25, 255)
            }
        }
        Style::Hydroponic => {
            // White tray frame, blue water, rows of green sprouts.
            let frame = x <= 1 || y <= 1 || x >= 14 || y >= 14;
            let sprout = x.rem_euclid(4) == 2 && y.rem_euclid(4) == 2;
            if frame {
                (1.0, 255)
            } else if sprout {
                (0.55, 255)
            } else {
                (0.62, 255)
            }
        }
        Style::Artisan => {
            // Work top: planks with a hammer and a chisel laid on them.
            let seam = y.rem_euclid(4) == 3;
            let hammer = (3..=10).contains(&x) && y == 6 || (9..=11).contains(&x) && (5..=7).contains(&y);
            let chisel = x == 12 && (8..=13).contains(&y);
            (if hammer || chisel { 0.35 } else if seam { 0.72 } else { 0.92 + n * 0.12 }, 255)
        }
        Style::Painting => (1.0, 255),
        Style::Suspicious => {
            // Loose earth with grit and a few dark fragments poking out.
            let shard = h(x / 2, y / 2, 31) < 0.07;
            let grit = h(x, y, 32) < 0.18;
            (if shard { 0.45 } else if grit { 1.18 } else { 0.86 + n * 0.16 }, 255)
        }
        Style::DisplayCase => {
            // Dark wooden frame, a pedestal, glass with a diagonal glint.
            let frame = x <= 1 || x >= 14 || y <= 1;
            let pedestal = y >= 12;
            let glint = (x - y).rem_euclid(9) == 0 && !frame && !pedestal;
            (if frame { 0.40 } else if pedestal { 0.55 } else if glint { 1.20 } else { 0.95 }, 255)
        }
        Style::Banner => {
            // Rod on top, cloth with a swallowtail, an emblem in the middle.
            let rod = y <= 1;
            let cloth = (2..=13).contains(&x) && y >= 2 && !(y >= 14 && (6..=9).contains(&x));
            let emblem = (x - 8).abs() + (y - 8).abs() <= 3 && (x - 8).abs() + (y - 8).abs() >= 2;
            if rod {
                (0.0, 255)
            } else if !cloth {
                (1.0, 0)
            } else if emblem {
                let bright = d.color.iter().sum::<f32>() > 1.6;
                (if bright { 0.55 } else { 1.7 }, 255)
            } else {
                (0.95 + h(x, y / 2, 14) * 0.08, 255)
            }
        }
        Style::Rubble => {
            // Packed cobbles of different tones with dark gaps.
            let cx = |x: i32, y: i32| ((x + 2 * (y / 5)) / 5, y / 4);
            let (a, b) = cx(x, y);
            let gap = cx(x + 1, y) != (a, b) || cx(x, y + 1) != (a, b);
            (if gap { 0.62 } else { 0.84 + h(a, b, 11) * 0.30 }, 255)
        }
    }
}

/// Crafting recipes: cut stone in steps, dye with mineral pigments, cast
/// metal blocks, fire clay. All at the backpack bench (tier 1).
pub fn recipes() -> &'static [crate::crafting::Recipe] {
    use crate::crafting::{any_of, exact, Family, Recipe};
    static RECIPES: std::sync::OnceLock<Vec<Recipe>> = std::sync::OnceLock::new();
    RECIPES.get_or_init(|| {
        let mut out = Vec::new();
        let mut add = |result: u16, amount: u16, parts: Vec<crate::crafting::Ingredient>| {
            out.push(Recipe { result, amount, tier: 1, ingredients: Box::leak(parts.into_boxed_slice()) });
        };
        for (k, (stone, _)) in STONES.iter().enumerate() {
            let polished = FIRST_ID + (k * 3) as u16;
            add(polished, 4, vec![exact(*stone, 4)]);
            add(polished + 1, 4, vec![exact(polished, 4)]);
            add(polished + 2, 4, vec![exact(polished + 1, 4)]);
        }
        let first = |style: Style| defs().iter().find(|d| d.style == style).map_or(0, |d| d.id);
        for (k, (_, _, dye)) in DYES.iter().enumerate() {
            let k = k as u16;
            add(first(Style::Concrete) + k, 8, vec![any_of(Family::Sediment, 4), any_of(Family::Rock, 4), exact(*dye, 1)]);
            add(first(Style::Textile) + k, 4, vec![any_of(Family::Organic, 4), exact(*dye, 1)]);
            add(first(Style::Ceramic) + k, 8, vec![any_of(Family::Sediment, 8), exact(*dye, 1)]);
            add(first(Style::Glass) + k, 8, vec![exact(crate::voxel::block::GLASS, 8), exact(*dye, 1)]);
            add(first(Style::Lamp) + k, 1, vec![exact(crate::voxel::block::LAMP_ID, 1), exact(*dye, 1)]);
        }
        for (k, (_, _, dye)) in WOODS.iter().enumerate() {
            add(first(Style::Planks) + k as u16, 4, vec![exact(crate::voxel::block::PLANKS, 4), exact(DYES[*dye].2, 1)]);
        }
        for k in 0..crate::orchard::WOODS.len() as u16 {
            add(OWN_PLANKS_FIRST + k, 4, vec![exact(crate::orchard::HEARTWOOD_FIRST + k, 1)]);
        }
        // The pigment minerals that no formation holds, and the ones that only
        // one family of worlds has, are ground and fired from common finds.
        {
            use super::spring_blocks as m;
            use crate::{tools as t, universe::geology as g};
            for (pigment, parts) in [
                (m::MALACHITE, vec![exact(t::COPPER_LUMP, 1), any_of(Family::Rock, 2)]),
                (m::CHRYSOCOLLA, vec![exact(t::COPPER_LUMP, 1), any_of(Family::Sediment, 2)]),
                (m::LAPIS, vec![exact(t::COPPER_LUMP, 1), exact(t::CRYSTAL, 1), any_of(Family::Sediment, 2)]),
                (m::CELESTINE, vec![exact(t::CRYSTAL, 1), exact(t::TIN_LUMP, 1), any_of(Family::Sediment, 2)]),
                (m::AMETHYST, vec![exact(t::CRYSTAL, 1), exact(t::IRON_LUMP, 1), any_of(Family::Rock, 2)]),
                (m::ROSE_QUARTZ, vec![exact(t::CRYSTAL, 1), any_of(Family::Rock, 2)]),
                (m::JASPER, vec![exact(t::IRON_LUMP, 1), any_of(Family::Rock, 2)]),
                (m::BLACK_TOURMALINE, vec![exact(t::COAL_LUMP, 1), any_of(Family::Rock, 2)]),
                (m::OCHRE, vec![exact(t::IRON_LUMP, 1), any_of(Family::Sediment, 2)]),
                (m::DARK_SAND, vec![exact(t::COAL_LUMP, 1), any_of(Family::Sediment, 2)]),
                (m::AUTUNITE, vec![exact(g::SULFUR, 1), exact(t::COPPER_LUMP, 1), any_of(Family::Sediment, 2)]),
            ] {
                add(pigment, 2, parts);
            }
        }
        let metal = first(Style::Metal);
        use crate::tools as t;
        add(metal, 1, vec![exact(t::IRON_INGOT, 4)]);
        add(metal + 1, 1, vec![exact(t::COPPER_INGOT, 4)]);
        add(metal + 2, 1, vec![exact(metal + 1, 1), exact(t::WATER, 1)]);
        add(metal + 3, 1, vec![exact(t::GOLD_INGOT, 4)]);
        add(metal + 4, 1, vec![exact(t::BRONZE_INGOT, 4)]);
        add(first(Style::Grate), 4, vec![exact(t::IRON_INGOT, 2)]);
        let clay = id_of("Tijolos de argila").unwrap_or(0);
        add(clay, 4, vec![any_of(Family::Sediment, 4)]);
        add(clay + 1, 4, vec![exact(clay, 4), exact(133, 1)]);
        add(clay + 2, 4, vec![any_of(Family::Rock, 4)]);
        // Artisan bench in the backpack; art at the bench itself.
        add(ARTISAN_BENCH, 1, vec![exact(crate::voxel::block::PLANKS, 6), any_of(Family::Metal, 2)]);
        let mut art = Vec::new();
        let artisan = crate::fabrication::station::ARTISAN;
        for (k, _) in PAINTINGS.iter().enumerate() {
            let parts: Vec<crate::crafting::Ingredient> = vec![exact(crate::voxel::block::PLANKS, 2), any_of(Family::Organic, 2), exact(DYES[(k * 5 + 3) % 16].2, 1)];
            art.push(Recipe { result: PAINTING_FIRST + k as u16, amount: 1, tier: artisan, ingredients: Box::leak(parts.into_boxed_slice()) });
        }
        let textile = first(Style::Textile);
        for k in 0..16_u16 {
            let parts: Vec<crate::crafting::Ingredient> = vec![exact(textile + k, 2), exact(crate::voxel::block::PLANKS, 1)];
            art.push(Recipe { result: BANNER_FIRST + k, amount: 1, tier: artisan, ingredients: Box::leak(parts.into_boxed_slice()) });
        }
        add(DISPLAY_CASE, 1, vec![exact(crate::voxel::block::GLASS, 4), exact(crate::voxel::block::PLANKS, 2)]);
        let hive = id_of("Colmeia").unwrap_or(0);
        add(hive, 1, vec![exact(crate::voxel::block::PLANKS, 6), any_of(Family::Organic, 2)]);
        add(hive + 1, 1, vec![exact(28, 4), exact(crate::tools::MUSHROOM, 1)]);
        add(SEISMOGRAPH, 1, vec![exact(crate::tools::IRON_INGOT, 2), exact(crate::tools::COPPER_INGOT, 2), exact(crate::voxel::block::PLANKS, 2)]);
        add(WEATHER_STATION, 1, vec![exact(crate::tools::IRON_INGOT, 1), exact(crate::voxel::block::GLASS, 2), exact(crate::tools::COPPER_INGOT, 1)]);
        add(RESTORATION, 1, vec![exact(crate::tools::IRON_INGOT, 2), exact(crate::tools::COPPER_INGOT, 1), exact(crate::voxel::block::GLASS, 2), exact(crate::voxel::block::PLANKS, 2)]);
        add(super::spring_blocks::TRAVERTINE, 1, vec![exact(PETRIFIED_LEAVES, 4)]);
        add(crate::tools::IRON_LUMP, 1, vec![exact(MAGNETITE, 2)]);
        add(crate::voxel::block::PLANKS, 1, vec![exact(HOLLOW_TRUNK, 1)]);
        add(RESERVE_MARK, 1, vec![exact(crate::voxel::block::PLANKS, 4), exact(crate::tools::IRON_INGOT, 1)]);
        add(COMPOSTER, 1, vec![exact(crate::voxel::block::PLANKS, 5)]);
        add(hive + 2, 1, vec![exact(crate::tools::IRON_INGOT, 1), exact(crate::voxel::block::GLASS, 2), exact(crate::tools::WATER, 1)]);
        out.extend(art);
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::block::Voxel;

    #[test]
    fn every_texture_layer_fits_the_gpu_material_table() {
        // `Materials` in voxel_textured.wgsl holds 2048 layers.
        let count = crate::rendering::blocks_registry::DynamicBlockRegistry::load_default().layer_count();
        assert!(count <= 2048, "{count} layers");
    }

    #[test]
    fn fixed_ranges_match_the_table() {
        for k in 0..16 {
            assert_eq!(style(GLASS_FIRST + k), Some(Style::Glass));
            assert_eq!(style(LAMP_FIRST + k), Some(Style::Lamp));
        }
        assert_eq!(style(GRATE), Some(Style::Grate));
        assert_eq!(style(HIVE), Some(Style::Hive));
        assert_eq!(style(MUSHROOM_BED), Some(Style::MushroomBed));
        assert_eq!(style(HYDRO_TRAY), Some(Style::Hydroponic));
        assert_eq!(style(ARTISAN_BENCH), Some(Style::Artisan));
        assert_eq!(style(PAINTING_FIRST + 5), Some(Style::Painting));
        assert_eq!(style(BANNER_FIRST + 15), Some(Style::Banner));
        assert_eq!(style(SUSPICIOUS), Some(Style::Suspicious));
        assert_eq!(style(DISPLAY_CASE), Some(Style::DisplayCase));
        assert_eq!(style(COMPOSTER), Some(Style::Composter));
        assert_eq!(style(SEISMOGRAPH), Some(Style::Seismograph));
        assert_eq!(style(WEATHER_STATION), Some(Style::WeatherStation));
        assert_eq!(style(RESTORATION), Some(Style::Restoration));
        assert_eq!(style(RESERVE_MARK), Some(Style::ReserveMark));
        assert_eq!(style(PLAQUE), Some(Style::Plaque));
        assert_eq!((style(PETRIFIED_WOOD), style(PETRIFIED_LEAVES)), (Some(Style::StoneWood), Some(Style::StoneLeaves)));
        assert_eq!(style(MAGNETITE), Some(Style::Magnetite));
        assert_eq!([PARASITE_LEAVES, HOLLOW_TRUNK, MOTHER_ROOT].map(style), [Some(Style::ParasiteLeaves), Some(Style::HollowTrunk), Some(Style::MotherRoot)]);
        assert_eq!([SHIP_HEART, LANTERN_CAP, MOSSY_PLATE].map(style), [Some(Style::ShipHeart), Some(Style::LanternCap), Some(Style::MossyPlate)]);
        assert_eq!((id_of("Tábuas de espiralheira"), id_of("Tábuas de palafita")), (Some(OWN_PLANKS_FIRST), Some(SEISMOGRAPH - 1)));
        assert!(last_id() < FIRST_ID + 200, "fits the reserved range");
    }

    #[test]
    fn every_block_is_a_placeable_textured_item_with_a_recipe() {
        for id in all_ids() {
            let item = crate::items::definition(id).expect("named");
            assert!(!item.name.is_empty());
            assert!(crate::items::is_placeable(id), "{}", item.name);
            let pixels = art(material(id).unwrap().texture_index).expect("texture");
            assert_eq!(pixels.len(), (super::super::blocks_textures::TEX_SIZE * super::super::blocks_textures::TEX_SIZE * 4) as usize);
            // Suspicious earth and old plaques are only found, never made.
            assert!(matches!(id, SUSPICIOUS | PLAQUE | PETRIFIED_WOOD | PETRIFIED_LEAVES | MAGNETITE | PARASITE_LEAVES | HOLLOW_TRUNK | MOTHER_ROOT | SHIP_HEART | LANTERN_CAP | MOSSY_PLATE) || recipes().iter().any(|r| r.result == id), "{} has a recipe", item.name);
        }
        for r in recipes() {
            for i in r.ingredients {
                if i.exact != 0 {
                    assert!(crate::items::definition(i.exact).is_some(), "ingredient {}", i.exact);
                }
            }
        }
    }

    #[test]
    fn stone_cuts_in_steps_and_dyes_colour_concrete() {
        let polished = id_of("Calcário polido").expect("limestone polished");
        let mut inv = crate::inventory::Inventory::default();
        inv.slots = [crate::inventory::Stack::default(); crate::inventory::SLOT_COUNT];
        inv.capacity_kg = 1000.0;
        for _ in 0..4 {
            inv.add_block(284);
        }
        let cut = recipes().iter().find(|r| r.result == polished).unwrap();
        assert_eq!(crate::crafting::craft_many(&mut inv, cut, 1, 1), 1);
        assert!(inv.slots.iter().any(|s| s.id == polished && s.count == 4));
        let blue = id_of("Concreto azul").unwrap();
        let r = recipes().iter().find(|r| r.result == blue).unwrap();
        assert!(r.ingredients.iter().any(|i| i.exact == 834), "lapis is the blue pigment");
    }

    #[test]
    fn any_block_becomes_stairs_or_a_wall_and_lamps_glow() {
        let stairs = Voxel { id: id_of("Tijolos de granito").unwrap(), orientation: 0, state_data: 0 }.with_shape(1);
        assert!(stairs.is_shaped() && !stairs.is_cube());
        assert_eq!(stairs.boxes(|_, _| false).len(), 2);
        let wall = stairs.with_shape(2);
        assert_eq!(wall.boxes(|_, _| true).len(), 5, "post and four arms");
        assert!(wall.accepts_rail());
        assert_eq!(Voxel { id: LAMP_FIRST + 3, orientation: 0, state_data: 0 }.emission(), 14);
        assert!(Voxel { id: GLASS_FIRST, orientation: 0, state_data: 0 }.is_see_through());
        let crop = Voxel { id: crate::voxel::block::CROP, orientation: 0x30, state_data: 0 };
        assert_eq!(crop.shape(), 0, "crops keep their own bits");
    }

    #[test]
    fn display_case_variants_show_distinct_pieces() {
        let empty = art(case_layer(0)).expect("empty case");
        let mut seen = std::collections::HashSet::new();
        for code in 1..=DISPLAY_VARIANTS as u8 {
            let pixels = art(case_layer(code)).unwrap_or_else(|| panic!("variant {code}"));
            assert_ne!(pixels, empty, "variant {code} looks empty");
            assert!(seen.insert(pixels), "variant {code} repeats another");
        }
        assert!(art(last_layer() + 1).is_none(), "no layer past the variants");
        assert_eq!(last_layer(), case_layer(DISPLAY_VARIANTS as u8));
    }

    /// Contact sheet of every building block texture: AETHER_BLOCK_SHEET=path.
    #[test]
    #[ignore = "dev tool: writes a PNG of the building block textures"]
    fn write_building_sheet() {
        let out = std::env::var("AETHER_BLOCK_SHEET").unwrap_or_else(|_| "building_sheet.png".into());
        let tex = super::super::blocks_textures::TEX_SIZE as usize;
        let cols = 16;
        let n = defs().len();
        let rows = n.div_ceil(cols);
        let (w, h) = (cols * (tex + 4), rows * (tex + 4));
        let mut img = vec![[16_u8, 18, 22]; w * h];
        for (k, d) in defs().iter().enumerate() {
            let px = art(material(d.id).unwrap().texture_index).unwrap();
            let (ox, oy) = ((k % cols) * (tex + 4) + 2, (k / cols) * (tex + 4) + 2);
            for y in 0..tex {
                for x in 0..tex {
                    let i = (y * tex + x) * 4;
                    let a = px[i + 3];
                    img[(oy + y) * w + ox + x] = if a == 0 { [40, 44, 52] } else { [px[i], px[i + 1], px[i + 2]] };
                }
            }
        }
        let file = std::fs::File::create(&out).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().unwrap();
        wr.write_image_data(&img.iter().flat_map(|p| p.iter().copied()).collect::<Vec<_>>()).unwrap();
    }
}
