//! Building lineages: a planet's settlers share an order (materials, roof,
//! rhythm), each site is a variant of it. Everything is a gene of two seeds,
//! so sites never repeat while one world still reads as one culture.
use super::{geology as g, v10::unit};
use crate::{core::seed::mix64, voxel::block};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roof {
    Flat,
    Gable,
    Stepped,
    Dome,
    Battlement,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub culture: u64,
    pub id: u64,
    pub stone: u16,
    pub accent: u16,
    pub trim: u16,
    pub roof: Roof,
    /// Blocks between windows; 0 = blind walls.
    pub windows: i32,
    pub sill: i32,
    pub glazed: bool,
    pub pillars: i32,
    pub band: bool,
    pub decay: i32,
}

const STONES: [u16; 13] = [
    g::GRANITE, g::GNEISS, g::SCHIST, g::BLUESCHIST, g::SANDSTONE, g::SHALE, g::LIMESTONE,
    g::MARBLE, g::RHYOLITE, g::ANDESITE, g::ANORTHOSITE, g::PERIDOTITE, 1,
];
const ACCENTS: [u16; 4] = [block::SACRED_BRONZE, block::STAINED_GLASS, block::HEARTWOOD_AMBER, block::OSSIFIED_BONE];
const ORDERS: [&str; 8] = ["Colonial", "Monástica", "Industrial", "Agrária", "Cívica", "Funerária", "Astronômica", "Militar"];

fn pick<T: Copy>(pool: &[T], roll: f64) -> T {
    pool[((roll * pool.len() as f64) as usize).min(pool.len() - 1)]
}

/// Tallest thing a roof adds above its walls.
pub const ROOF_MAX: i32 = 8;

pub fn style(seed: u64, site: u64) -> Style {
    let culture = mix64(seed ^ 0x4152_4348);
    let id = mix64(culture ^ site);
    // Most genes follow the culture; some sites break from it.
    let gene = |k: u64, loyal: f64| if unit(id, k ^ 0x100) < loyal { unit(culture, k) } else { unit(id, k) };
    let stone = pick(&STONES, gene(1, 0.6));
    let trim = pick(&STONES, gene(2, 0.4));
    Style {
        culture,
        id,
        stone,
        accent: pick(&ACCENTS, gene(3, 0.7)),
        trim: if trim == stone { pick(&STONES, (gene(2, 0.4) + 0.37).fract()) } else { trim },
        roof: pick(&[Roof::Flat, Roof::Gable, Roof::Stepped, Roof::Dome, Roof::Battlement], gene(4, 0.75)),
        windows: pick(&[0, 2, 3, 4, 5], gene(5, 0.6)),
        sill: 2 + (gene(6, 0.6) * 2.0) as i32,
        glazed: gene(7, 0.7) < 0.5,
        pillars: pick(&[0, 3, 4, 5], gene(8, 0.6)),
        band: gene(9, 0.6) < 0.6,
        decay: (gene(10, 0.3) * 24.0) as i32 - 12,
    }
}

impl Style {
    pub fn name(&self) -> String {
        let order = ORDERS[(self.culture % ORDERS.len() as u64) as usize];
        let family = match self.roof {
            Roof::Flat => "terraço",
            Roof::Gable => "duas águas",
            Roof::Stepped => "pirâmide em degraus",
            Roof::Dome => "cúpula",
            Roof::Battlement => "ameias",
        };
        format!("ordem {order} {}, {family}", super::taxonomy::proper_name(self.id))
    }

    /// Whether the roof fills the cell `up` blocks above the ceiling.
    pub fn roof_at(&self, x: i32, z: i32, w: i32, d: i32, up: i32) -> bool {
        let (ex, ez) = (x.min(w - 1 - x), z.min(d - 1 - z));
        match self.roof {
            Roof::Flat => false,
            Roof::Battlement => up == 1 && ex.min(ez) == 0 && (x + z) % 2 == 0,
            Roof::Stepped => up <= ROOF_MAX && ex.min(ez) == up,
            Roof::Gable => {
                let (slope, end) = if w <= d { (ex, ez) } else { (ez, ex) };
                up <= ROOF_MAX && (slope == up || slope > up && end == 0)
            }
            Roof::Dome => {
                let r = f64::from(w.min(d).min(ROOF_MAX * 2)) * 0.5;
                let (cx, cz) = (f64::from(x) + 0.5 - f64::from(w) * 0.5, f64::from(z) + 0.5 - f64::from(d) * 0.5);
                let at = (cx * cx + cz * cz + f64::from(up * up)).sqrt();
                (r - 1.2..r).contains(&at)
            }
        }
    }

    /// Window opening at `along` blocks of a wall `len` long.
    pub fn window_at(&self, along: i32, len: i32, height: i32, wall: i32) -> bool {
        self.windows > 0 && (1..len - 1).contains(&along) && along % self.windows == 1
            && (self.sill..=self.sill + 1).contains(&height) && height < wall - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites_vary_but_a_planet_keeps_its_culture() {
        let of = |seed: u64| -> Vec<Style> { (0..400).map(|s| style(seed, mix64(s))).collect() };
        let sites = of(7);
        let mut looks = std::collections::HashSet::new();
        for s in &sites {
            assert_ne!(s.stone, s.trim);
            looks.insert((s.stone, s.accent, s.trim, s.roof as u8, s.windows, s.sill, s.pillars, s.band, s.decay));
        }
        assert!(looks.len() > 300, "only {} looks", looks.len());
        let home = style(7, 0).culture;
        assert!(sites.iter().all(|s| s.culture == home) && of(8)[0].culture != home);
        // The commonest roof belongs to the culture.
        let most = [Roof::Flat, Roof::Gable, Roof::Stepped, Roof::Dome, Roof::Battlement]
            .map(|r| sites.iter().filter(|s| s.roof == r).count()).into_iter().max().unwrap();
        assert!(most > 250);
    }
}
