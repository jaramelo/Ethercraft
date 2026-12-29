//! The 72 tree lineages of worldgen v14, described as data: twelve ways of
//! building a tree, six lineages of each. Ids are the table order: append
//! only, never reorder. Older universes never read this file.
use crate::core::math::SameHypot;
use crate::core::{math::Vec3d, seed::{mix64, unit_float}};
use glam::DVec3;
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Build {
    /// A ramp of leaves winding round the trunk.
    Helix,
    /// Bends over until its crown touches the ground again.
    Arch,
    /// A bowl open to the sky that gathers rain.
    Chalice,
    /// Woven strands around an empty middle.
    Lattice,
    /// Swollen trunk that stores water.
    Bottle,
    /// All fronds in one plane, edge to the wind.
    Fan,
    /// Bare arms that turn upwards.
    Candelabra,
    /// A ring of leaves on spokes.
    Halo,
    /// Forks again and again.
    Fork,
    /// A flat roof with curtains to the ground.
    Veil,
    /// Star-shaped cross-section, leaves on the ribs.
    Rib,
    /// Crown on tall stilts.
    Stilt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Water {
    Any,
    Dry,
    Damp,
}

pub struct Arbor {
    pub latin: &'static str,
    pub name: &'static str,
    pub build: Build,
    /// Metres at one g.
    pub height: (f64, f64),
    /// Crown reach as a fraction of the height.
    pub reach: f64,
    pub trunk_m: f64,
    /// How many arms, ribs, strands, turns or fronds.
    pub count: u8,
    /// Shape of the build, 0..1: see `Tree::new`.
    pub form: f64,
    /// Indices of `plant_genome::LEAF_COLORS` and `BARK_COLORS`.
    pub leaves: [u8; 2],
    pub bark: u8,
    /// Luminous pods among the leaves.
    pub glows: bool,
    /// Mean surface temperature it stands, kelvin.
    pub kelvin: (f64, f64),
    /// Strongest gravity it stands, g.
    pub gravity: f64,
    pub water: Water,
}

macro_rules! arbors {
    ($($latin:literal $name:literal $build:ident $lo:literal-$hi:literal m r $reach:literal t $trunk:literal n $n:literal f $f:literal leaf $a:literal/$b:literal bark $bark:literal glow $glow:literal $cold:literal-$hot:literal K g $g:literal $water:ident;)*) => {
        &[$(Arbor { latin: $latin, name: $name, build: Build::$build, height: ($lo, $hi), reach: $reach, trunk_m: $trunk, count: $n, form: $f, leaves: [$a, $b], bark: $bark, glows: $glow, kelvin: ($cold, $hot), gravity: $g, water: Water::$water }),*]
    };
}

pub static ARBORS: &[Arbor] = arbors! {
    "Spiralodendron scandens" "Escada-do-céu" Helix 14.0-22.0 m r 0.26 t 0.8 n 3 f 0.4 leaf 0/4 bark 0 glow false 240.0-330.0 K g 1.4 Any;
    "Spiralodendron pumilum" "Parafuso-anão" Helix 6.0-9.0 m r 0.50 t 0.7 n 2 f 0.2 leaf 5/3 bark 1 glow false 200.0-330.0 K g 2.6 Any;
    "Cochleaxylon aurea" "Caracol-dourado" Helix 9.0-14.0 m r 0.42 t 0.9 n 2 f 0.8 leaf 5/6 bark 4 glow false 260.0-360.0 K g 1.6 Dry;
    "Cochleaxylon noctis" "Farol-em-caracol" Helix 12.0-18.0 m r 0.30 t 0.8 n 4 f 0.6 leaf 14/18 bark 5 glow true 180.0-300.0 K g 1.4 Damp;
    "Turbinella glacialis" "Broca-de-gelo" Helix 10.0-16.0 m r 0.24 t 0.7 n 5 f 0.1 leaf 12/15 bark 2 glow false 120.0-262.0 K g 1.8 Any;
    "Turbinella ventosa" "Moinho-de-folhas" Helix 8.0-12.0 m r 0.62 t 0.9 n 1 f 0.5 leaf 3/0 bark 6 glow false 230.0-320.0 K g 1.5 Any;
    "Arcuaria porta" "Arco-portal" Arch 10.0-15.0 m r 0.75 t 1.0 n 5 f 0.3 leaf 0/3 bark 1 glow false 240.0-325.0 K g 1.3 Any;
    "Arcuaria lacrimosa" "Ponte-chorona" Arch 8.0-12.0 m r 0.85 t 0.9 n 6 f 0.9 leaf 4/13 bark 3 glow false 250.0-330.0 K g 1.3 Damp;
    "Reptatrix gemina" "Cobra-de-pau" Arch 5.0-8.0 m r 1.10 t 0.8 n 4 f 0.0 leaf 2/5 bark 7 glow false 260.0-380.0 K g 2.4 Dry;
    "Reptatrix lucida" "Arco-de-lanternas" Arch 9.0-13.0 m r 0.80 t 0.8 n 7 f 0.7 leaf 13/19 bark 5 glow true 190.0-310.0 K g 1.4 Damp;
    "Pontifex nivalis" "Costela-de-neve" Arch 7.0-11.0 m r 0.95 t 1.1 n 3 f 0.1 leaf 15/12 bark 2 glow false 110.0-260.0 K g 2.0 Any;
    "Pontifex rubra" "Arco-de-brasa" Arch 8.0-12.0 m r 0.70 t 1.0 n 5 f 0.4 leaf 10/7 bark 3 glow false 295.0-430.0 K g 1.7 Any;
    "Calixarbor pluvialis" "Cálice-da-chuva" Chalice 10.0-15.0 m r 0.50 t 0.9 n 5 f 0.5 leaf 0/4 bark 0 glow false 260.0-330.0 K g 1.4 Damp;
    "Calixarbor regia" "Taça-real" Chalice 16.0-22.0 m r 0.38 t 1.2 n 7 f 0.8 leaf 1/9 bark 4 glow false 230.0-320.0 K g 1.2 Any;
    "Scyphodendron humile" "Tigela-do-campo" Chalice 5.0-7.0 m r 0.85 t 0.8 n 4 f 0.2 leaf 3/5 bark 1 glow false 220.0-330.0 K g 2.8 Any;
    "Scyphodendron solare" "Prato-solar" Chalice 8.0-12.0 m r 0.65 t 0.8 n 6 f 0.0 leaf 7/2 bark 6 glow false 290.0-420.0 K g 1.8 Dry;
    "Craterella boreal" "Copo-de-geada" Chalice 7.0-11.0 m r 0.48 t 0.9 n 5 f 1.0 leaf 12/13 bark 2 glow false 120.0-265.0 K g 1.9 Any;
    "Craterella lampas" "Lamparina-viva" Chalice 8.0-12.0 m r 0.45 t 0.8 n 5 f 0.7 leaf 11/18 bark 5 glow true 190.0-310.0 K g 1.6 Damp;
    "Textrix cava" "Cesto-oco" Lattice 14.0-20.0 m r 0.36 t 0.7 n 4 f 0.4 leaf 0/3 bark 7 glow false 250.0-325.0 K g 1.3 Damp;
    "Textrix minor" "Balaio" Lattice 7.0-10.0 m r 0.50 t 0.6 n 3 f 0.7 leaf 5/0 bark 1 glow false 240.0-340.0 K g 2.2 Any;
    "Reticularia ferrea" "Grade-de-ferro" Lattice 12.0-17.0 m r 0.34 t 0.8 n 5 f 0.2 leaf 8/10 bark 3 glow false 280.0-430.0 K g 2.0 Any;
    "Reticularia pallida" "Renda-branca" Lattice 11.0-16.0 m r 0.40 t 0.6 n 5 f 0.6 leaf 15/9 bark 2 glow false 130.0-262.0 K g 1.6 Any;
    "Vimenaria turris" "Torre-de-vime" Lattice 18.0-25.0 m r 0.26 t 0.7 n 3 f 0.1 leaf 4/0 bark 6 glow false 220.0-310.0 K g 1.1 Any;
    "Vimenaria spectra" "Gaiola-fantasma" Lattice 10.0-15.0 m r 0.42 t 0.6 n 4 f 0.9 leaf 13/19 bark 5 glow true 180.0-300.0 K g 1.4 Damp;
    "Hydrocormus magnus" "Barriga-d'água" Bottle 12.0-17.0 m r 0.45 t 2.4 n 6 f 0.4 leaf 0/5 bark 4 glow false 285.0-370.0 K g 1.8 Any;
    "Hydrocormus obesus" "Pote-de-barro" Bottle 6.0-9.0 m r 0.60 t 2.2 n 5 f 0.1 leaf 3/2 bark 1 glow false 280.0-400.0 K g 3.0 Dry;
    "Ampullaria nivea" "Garrafa-de-neve" Bottle 8.0-12.0 m r 0.40 t 1.9 n 4 f 0.6 leaf 12/15 bark 2 glow false 120.0-262.0 K g 2.2 Any;
    "Ampullaria gigas" "Odre-gigante" Bottle 17.0-23.0 m r 0.32 t 3.0 n 7 f 0.8 leaf 4/0 bark 6 glow false 250.0-330.0 K g 1.4 Any;
    "Utricaria viridis" "Moringa-verde" Bottle 9.0-13.0 m r 0.50 t 1.7 n 8 f 1.0 leaf 0/3 bark 7 glow false 240.0-325.0 K g 1.7 Damp;
    "Utricaria fulgens" "Bojo-luminoso" Bottle 7.0-11.0 m r 0.45 t 1.8 n 5 f 0.5 leaf 14/18 bark 5 glow true 190.0-320.0 K g 2.0 Any;
    "Flabellaria ventus" "Leque-do-vento" Fan 9.0-13.0 m r 0.66 t 0.8 n 9 f 0.5 leaf 0/4 bark 1 glow false 270.0-340.0 K g 1.5 Any;
    "Flabellaria pavo" "Pavão-verde" Fan 7.0-10.0 m r 0.75 t 0.8 n 13 f 0.8 leaf 13/3 bark 6 glow false 260.0-330.0 K g 1.6 Damp;
    "Rhipidium sabulosum" "Leque-da-areia" Fan 6.0-9.0 m r 0.65 t 0.7 n 7 f 0.2 leaf 2/7 bark 4 glow false 290.0-420.0 K g 2.2 Dry;
    "Rhipidium crystallinum" "Leque-de-cristal" Fan 8.0-12.0 m r 0.55 t 0.8 n 7 f 0.6 leaf 15/12 bark 2 glow false 110.0-262.0 K g 1.8 Any;
    "Palmatella alta" "Mão-aberta" Fan 15.0-21.0 m r 0.38 t 0.9 n 5 f 0.4 leaf 4/0 bark 0 glow false 240.0-320.0 K g 1.2 Any;
    "Palmatella vespera" "Cauda-de-vésper" Fan 13.0-19.0 m r 0.44 t 0.8 n 11 f 1.0 leaf 1/19 bark 5 glow true 190.0-310.0 K g 1.5 Any;
    "Candelabrum aridum" "Castiçal-seco" Candelabra 8.0-13.0 m r 0.36 t 1.0 n 4 f 0.3 leaf 3/5 bark 6 glow false 290.0-430.0 K g 2.4 Dry;
    "Candelabrum septenum" "Sete-braços" Candelabra 11.0-16.0 m r 0.42 t 0.9 n 7 f 0.6 leaf 0/4 bark 0 glow false 260.0-350.0 K g 1.6 Any;
    "Tridentaria nuda" "Tridente" Candelabra 14.0-20.0 m r 0.28 t 1.1 n 3 f 0.5 leaf 8/2 bark 3 glow false 280.0-400.0 K g 1.5 Any;
    "Tridentaria algida" "Garfo-de-gelo" Candelabra 9.0-14.0 m r 0.34 t 0.9 n 5 f 0.8 leaf 12/15 bark 2 glow false 110.0-262.0 K g 2.0 Any;
    "Lychnis arborea" "Lustre-vivo" Candelabra 9.0-13.0 m r 0.48 t 0.8 n 8 f 0.4 leaf 11/18 bark 5 glow true 180.0-320.0 K g 1.7 Any;
    "Organaria sonora" "Órgão-de-tubos" Candelabra 12.0-17.0 m r 0.22 t 0.9 n 9 f 0.1 leaf 5/6 bark 4 glow false 240.0-330.0 K g 1.7 Any;
    "Coronaria annularis" "Coroa-anelar" Halo 10.0-15.0 m r 0.48 t 0.9 n 4 f 0.4 leaf 0/3 bark 1 glow false 245.0-325.0 K g 1.3 Any;
    "Coronaria duplex" "Anel-duplo" Halo 15.0-21.0 m r 0.34 t 1.0 n 5 f 1.0 leaf 4/9 bark 0 glow false 235.0-315.0 K g 1.1 Any;
    "Orbitalis minima" "Rosca-do-campo" Halo 5.0-8.0 m r 0.75 t 0.7 n 3 f 0.2 leaf 5/7 bark 6 glow false 250.0-350.0 K g 2.3 Any;
    "Orbitalis lunaris" "Halo-lunar" Halo 9.0-14.0 m r 0.52 t 0.8 n 4 f 0.6 leaf 12/18 bark 5 glow true 170.0-300.0 K g 1.4 Any;
    "Annulus pruinosus" "Anel-de-geada" Halo 8.0-12.0 m r 0.46 t 0.9 n 6 f 0.0 leaf 15/13 bark 2 glow false 110.0-262.0 K g 1.7 Any;
    "Annulus ignifer" "Roda-de-fogo" Halo 8.0-12.0 m r 0.55 t 1.0 n 6 f 0.8 leaf 10/8 bark 3 glow false 295.0-430.0 K g 1.6 Dry;
    "Dichotoma infinita" "Bifurcada" Fork 12.0-18.0 m r 0.42 t 1.0 n 2 f 0.5 leaf 0/4 bark 1 glow false 240.0-330.0 K g 1.5 Any;
    "Dichotoma corallina" "Coral-do-seco" Fork 8.0-12.0 m r 0.60 t 1.0 n 3 f 0.8 leaf 10/9 bark 3 glow false 285.0-420.0 K g 2.0 Any;
    "Fulguraria ramosa" "Raio-petrificado" Fork 15.0-22.0 m r 0.34 t 1.0 n 2 f 0.25 leaf 8/7 bark 5 glow false 230.0-360.0 K g 1.4 Any;
    "Fulguraria neuralis" "Neurônio" Fork 10.0-15.0 m r 0.50 t 0.8 n 3 f 0.3 leaf 13/19 bark 5 glow true 180.0-310.0 K g 1.5 Damp;
    "Cervicornis borealis" "Galhada" Fork 8.0-13.0 m r 0.50 t 0.9 n 2 f 0.9 leaf 15/12 bark 2 glow false 110.0-262.0 K g 2.0 Any;
    "Cervicornis pratensis" "Chifre-do-prado" Fork 6.0-9.0 m r 0.65 t 0.8 n 2 f 0.7 leaf 5/3 bark 6 glow false 230.0-325.0 K g 2.6 Any;
    "Velaria pendula" "Cortina-verde" Veil 11.0-16.0 m r 0.48 t 1.0 n 9 f 0.8 leaf 0/4 bark 7 glow false 255.0-325.0 K g 1.3 Damp;
    "Velaria tenda" "Tenda" Veil 6.0-9.0 m r 0.80 t 0.9 n 7 f 0.6 leaf 3/5 bark 1 glow false 240.0-340.0 K g 2.0 Any;
    "Umbraculum siccum" "Sombreiro" Veil 7.0-11.0 m r 0.75 t 0.9 n 6 f 0.1 leaf 2/5 bark 6 glow false 290.0-420.0 K g 2.0 Dry;
    "Umbraculum niveum" "Beiral-de-gelo" Veil 10.0-15.0 m r 0.42 t 1.0 n 11 f 0.5 leaf 15/12 bark 2 glow false 110.0-262.0 K g 1.8 Any;
    "Medusaria aerea" "Água-viva-de-pau" Veil 13.0-18.0 m r 0.40 t 0.8 n 12 f 1.0 leaf 9/18 bark 5 glow true 190.0-310.0 K g 1.3 Damp;
    "Medusaria purpurea" "Manto-roxo" Veil 9.0-14.0 m r 0.55 t 0.9 n 8 f 0.4 leaf 1/9 bark 4 glow false 220.0-315.0 K g 1.5 Any;
    "Stellaxis conica" "Estrela-pinheiro" Rib 15.0-23.0 m r 0.26 t 1.0 n 5 f 0.3 leaf 4/3 bark 0 glow false 200.0-300.0 K g 1.6 Any;
    "Stellaxis robusta" "Quina-larga" Rib 9.0-13.0 m r 0.42 t 1.3 n 4 f 0.6 leaf 0/5 bark 1 glow false 240.0-330.0 K g 2.6 Any;
    "Carambola sylvatica" "Caramboleira-brava" Rib 7.0-11.0 m r 0.46 t 1.1 n 5 f 0.9 leaf 5/6 bark 6 glow false 265.0-345.0 K g 2.0 Damp;
    "Carambola ignea" "Nadadeira-de-fogo" Rib 10.0-14.0 m r 0.34 t 1.1 n 3 f 0.5 leaf 10/7 bark 3 glow false 295.0-430.0 K g 1.9 Any;
    "Pinnaria gelida" "Flecha-de-gelo" Rib 14.0-21.0 m r 0.22 t 0.9 n 6 f 0.1 leaf 12/15 bark 2 glow false 100.0-262.0 K g 1.7 Any;
    "Pinnaria stellata" "Estrela-guia" Rib 11.0-16.0 m r 0.32 t 1.0 n 7 f 0.7 leaf 14/19 bark 5 glow true 170.0-310.0 K g 1.6 Any;
    "Grallator palustris" "Pernalta-do-brejo" Stilt 11.0-16.0 m r 0.40 t 0.7 n 5 f 0.5 leaf 0/3 bark 7 glow false 255.0-330.0 K g 1.3 Damp;
    "Grallator tripes" "Tripé" Stilt 14.0-20.0 m r 0.30 t 0.8 n 3 f 0.8 leaf 4/0 bark 0 glow false 235.0-320.0 K g 1.1 Any;
    "Araneaxylon ustum" "Aranha-tostada" Stilt 6.0-9.0 m r 0.70 t 0.7 n 8 f 0.2 leaf 7/2 bark 3 glow false 290.0-430.0 K g 2.0 Dry;
    "Araneaxylon hiemale" "Aranha-do-inverno" Stilt 8.0-12.0 m r 0.50 t 0.8 n 6 f 0.3 leaf 15/12 bark 2 glow false 110.0-262.0 K g 1.8 Any;
    "Ambulatrix lenta" "Caminhante" Stilt 9.0-13.0 m r 0.48 t 0.9 n 4 f 0.6 leaf 5/0 bark 1 glow false 240.0-330.0 K g 1.6 Any;
    "Ambulatrix lucerna" "Lampião-de-pernas" Stilt 10.0-14.0 m r 0.38 t 0.7 n 4 f 1.0 leaf 13/18 bark 5 glow true 180.0-310.0 K g 1.4 Damp;
};

/// What the place offers.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub kelvin: f64,
    pub gravity: f64,
    pub damp: bool,
    /// Surface pressure, atm, and radiation at the ground, mSv/h.
    pub atm: f64,
    pub dose: f64,
}

impl Arbor {
    fn lives(&self, at: Place) -> bool {
        (self.kelvin.0..=self.kelvin.1).contains(&at.kelvin) && at.gravity <= self.gravity && match self.water {
            Water::Any => true,
            Water::Dry => !at.damp,
            Water::Damp => at.damp,
        }
    }
}

pub fn lives(id: usize, at: Place) -> bool {
    let life = &super::arbor_life::LIVES[id];
    ARBORS[id].lives(at) && (life.atm.0..=life.atm.1).contains(&at.atm) && at.dose <= life.dose
}

/// The lineage growing at a place. Each planet has its own eight; `grove`
/// (0..1, smooth over ~150 m) turns them into stands instead of a jumble.
pub fn lineage(planet: u64, at: Place, grove: f64, tree: u64) -> Option<usize> {
    let mut here: Vec<usize> = (0..ARBORS.len()).filter(|i| lives(*i, at)).collect();
    here.sort_unstable_by_key(|i| mix64(planet ^ (*i as u64 + 1).wrapping_mul(0x4152_424F_5231)));
    here.truncate(8);
    let n = here.len();
    // One tree in six strays from its stand.
    let place = if tree % 6 == 0 { unit_float(mix64(tree)) } else { grove.clamp(0.0, 0.999) };
    here.get((place * n as f64) as usize).copied()
}

/// Which lineage a tree of planet `seed` belongs to, rooted at `root`; None
/// keeps the ordinary flora, which holds about half of the stands.
pub fn at(seed: u64, kelvin: f64, damp: bool, root: DVec3, tree: u64) -> Option<usize> {
    if !super::formation::v14(seed) {
        return None;
    }
    if let Some(made) = super::demiurge::plants(seed) {
        // The forests of a made planet hold the trees chosen for it.
        let grove = super::planet::value_noise(seed, 0x4152_4253, Vec3d::new(root.x, root.y, root.z), 1.0 / 150.0);
        let place = if tree % 6 == 0 { unit_float(mix64(tree)) } else { (0.5 + grove * 0.9).clamp(0.0, 0.999) };
        return made.get((place * made.len() as f64) as usize).map(|p| p.arbor.into());
    }
    let noise = |salt, size: f64| super::planet::value_noise(seed, salt, Vec3d::new(root.x, root.y, root.z), 1.0 / size);
    if noise(0x4152_4252, 260.0) < 0.0 {
        return None;
    }
    // Noise crowds its middle: stretched, every lineage gets its ground.
    lineage(seed, super::arbor_life::place(seed, kelvin, damp), 0.5 + noise(0x4152_4253, 150.0) * 0.9, tree)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Wood,
    Leaf,
    Pod,
    Vine,
}

/// One tree: `p` in `part` is metres east, up and north of its root.
pub struct Tree {
    build: Build,
    pub height: f64,
    pub reach: f64,
    trunk: f64,
    n: f64,
    form: f64,
    glows: bool,
    turn: (f64, f64),
    salt: u64,
    wood: Vec<(DVec3, DVec3, f64)>,
    /// Ellipsoids of leaves: centre, radius across, radius up.
    tufts: Vec<(DVec3, f64, f64)>,
}

fn around(k: f64, n: f64) -> DVec3 {
    let a = k / n * TAU;
    DVec3::new(a.cos(), 0.0, a.sin())
}

impl Tree {
    /// `scale` grows the whole tree (age, gravity). Never above 24 m high or
    /// about 13 m out: `vegetation::stamp` looks no farther for roots.
    pub fn new(a: &Arbor, scale: f64, salt: u64) -> Self {
        let g = |i: u64| unit_float(mix64(salt ^ i.wrapping_mul(0x9E37_79B9)));
        let height = ((a.height.0 + (a.height.1 - a.height.0) * g(1)) * scale).clamp(4.0, 24.0);
        let reach = (height * a.reach * (0.88 + g(2) * 0.24)).clamp(2.2, 9.0);
        let trunk = (a.trunk_m * scale.sqrt()).max(0.6);
        let (h, r, n, f) = (height, reach, f64::from(a.count), a.form);
        let up = DVec3::Y;
        let mut t = Self {
            build: a.build, height, reach, trunk, n, form: f, glows: a.glows,
            turn: (g(3) * TAU).sin_cos(), salt, wood: Vec::new(), tufts: Vec::new(),
        };
        match a.build {
            Build::Helix => t.wood.push((DVec3::ZERO, up * h, trunk)),
            Build::Arch => {
                // Two feet, the root halfway between them.
                let at = |s: f64| DVec3::new((s - 0.5) * 2.0 * r, h * (1.0 - (2.0 * s - 1.0).powi(2)), (s * PI).sin() * r * 0.15);
                for k in 0..12 {
                    let (s, e) = (f64::from(k) / 12.0, f64::from(k + 1) / 12.0);
                    t.wood.push((at(s), at(e), trunk * (1.0 - s * 0.3)));
                }
                for k in 0..a.count {
                    let s = 0.22 + 0.60 * (f64::from(k) + 0.5) / n;
                    t.tufts.push((at(s) + up * 0.6, 1.5 + r * 0.16, 1.3 + h * 0.06));
                }
            }
            Build::Chalice => {
                t.wood.push((DVec3::ZERO, up * h * 0.45, trunk));
                for k in 0..a.count {
                    let d = around(f64::from(k), n);
                    t.wood.push((up * h * 0.42, up * h * 0.62 + d * r * 0.55, 0.62));
                    t.wood.push((up * h * 0.62 + d * r * 0.55, up * h * 0.95 + d * r * 0.95, 0.62));
                }
            }
            Build::Lattice => t.tufts.push((up * h * 0.86, r, h * 0.14 + 1.0)),
            Build::Bottle => {
                for k in 0..a.count {
                    let end = up * h * (0.86 + 0.06 * f64::from(k % 3)) + around(f64::from(k) + f * 0.5, n) * r * 0.75;
                    t.wood.push((up * h * 0.72, end, 0.62));
                    t.tufts.push((end + up * 0.5, r * 0.36 + 0.6, 1.4 + f * 0.8));
                }
            }
            Build::Fan => {
                let hub = up * h * (0.30 + 0.15 * (1.0 - f));
                t.wood.push((DVec3::ZERO, hub, trunk));
                for k in 0..a.count {
                    // Even angles from almost level to almost level.
                    let q = 0.28 + (PI - 0.56) * f64::from(k) / (n - 1.0);
                    let end = hub + DVec3::new(q.cos() * r, q.sin() * (h - hub.y - 0.5), 0.0);
                    t.wood.push((hub, hub.lerp(end, 0.42), 0.62));
                    for far in [0.46, 0.66, 0.88] { t.tufts.push((hub.lerp(end, far), 1.1 + f * 0.4, 1.4)); }
                }
            }
            Build::Candelabra => {
                t.wood.push((DVec3::ZERO, up * h * 0.97, trunk));
                t.tufts.push((up * h * 0.97, 1.5, 1.4));
                for k in 0..a.count {
                    let d = around(f64::from(k), n) * r * if k % 2 == 0 { 1.0 } else { 0.72 };
                    let low = h * (0.22 + 0.34 * f * f64::from(k) / n);
                    let top = h * (0.62 + 0.28 * f64::from((k * 2) % a.count) / n);
                    t.wood.push((up * low, up * (low + 1.0) + d, 0.68));
                    t.wood.push((up * (low + 1.0) + d, up * top + d, 0.68));
                    t.tufts.push((up * top + d, 1.4, 1.3));
                }
            }
            Build::Halo => {
                t.wood.push((DVec3::ZERO, up * h * 0.80, trunk));
                for k in 0..a.count {
                    let d = around(f64::from(k), n) * r * 0.9;
                    t.wood.push((up * h * 0.66, up * h * 0.84 + d, 0.62));
                    if f > 0.7 { t.wood.push((up * h * 0.38, up * h * 0.50 + d * 0.72, 0.62)); }
                }
            }
            Build::Fork => {
                let mut tips = vec![(DVec3::ZERO, up, h * 0.36, trunk, 0_u32)];
                while let Some((from, dir, long, thick, level)) = tips.pop() {
                    let to = from + dir * long;
                    t.wood.push((from, to, thick.max(0.62)));
                    if level == 3 {
                        t.tufts.push((to, 0.9 + f * r * 0.24, 0.9 + f * 1.1));
                        continue;
                    }
                    // Fewer limbs near the tips, or it fills into a ball.
                    let limbs = if level == 0 { a.count.max(3) } else { 2 };
                    let side = dir.any_orthonormal_vector();
                    let across = dir.cross(side);
                    let spin = g(20 + t.wood.len() as u64) * TAU;
                    for k in 0..limbs {
                        let q = spin + f64::from(k) / f64::from(limbs) * TAU;
                        let open = 0.45 + r / h * 0.7;
                        let way = (dir + (side * q.cos() + across * q.sin()) * open + up * 0.18).normalize();
                        tips.push((to, way, long * 0.70, thick * 0.72, level + 1));
                    }
                }
            }
            Build::Veil => {
                t.wood.push((DVec3::ZERO, up * h * 0.94, trunk));
                for k in 0..a.count.min(7) {
                    t.wood.push((up * h * 0.78, up * h * 0.93 + around(f64::from(k), f64::from(a.count.min(7))) * r * 0.85, 0.62));
                }
            }
            Build::Rib => t.wood.push((DVec3::ZERO, up * h * 0.94, trunk * 0.8)),
            Build::Stilt => {
                let hub = up * h * (0.40 + 0.18 * f);
                for k in 0..a.count {
                    let d = around(f64::from(k), n);
                    let knee = hub * 0.62 + d * r * 0.78;
                    t.wood.push((d * r * 0.95, knee, 0.64));
                    t.wood.push((knee, hub, 0.68));
                }
                t.wood.push((hub, up * h * 0.86, trunk));
                t.tufts.push((up * (hub.y + (h - hub.y) * 0.62), r * (0.75 + 0.25 * f), (h - hub.y) * 0.42));
            }
        }
        // Arms may pass the nominal reach; the caller scans up to it.
        for (_, e, w) in &t.wood { t.reach = t.reach.max(e.x.same_hypot(e.z) + w); }
        for (c, w, _) in &t.tufts { t.reach = t.reach.max(c.x.same_hypot(c.z) + w); }
        t
    }

    pub fn part(&self, p: DVec3) -> Option<Part> {
        if p.y > self.height + 3.0 || p.x * p.x + p.z * p.z > self.reach * self.reach {
            return None;
        }
        let (sin, cos) = self.turn;
        let p = DVec3::new(p.x * cos - p.z * sin, p.y, p.x * sin + p.z * cos);
        let (h, r, n, f) = (self.height, self.reach, self.n, self.form);
        // Straight into the soil: no gap on uneven ground.
        let q = DVec3::new(p.x, p.y.max(0.0), p.z);
        for (from, to, thick) in &self.wood {
            let line = *to - *from;
            let s = ((q - *from).dot(line) / line.length_squared()).clamp(0.0, 1.0);
            // Half a block diagonal: a thinner limb would break into loose blocks.
            if q.distance_squared(*from + line * s) < (thick * (1.0 - s * 0.3)).max(0.71).powi(2) {
                return Some(Part::Wood);
            }
        }
        let cell = mix64(self.salt ^ ((p.x.round() as i64 as u64) << 40) ^ ((p.y.round() as i64 as u64) << 20) ^ (p.z.round() as i64 as u64 & 0xF_FFFF));
        let leaf = || Some(if self.glows && cell % 9 == 0 { Part::Pod } else { Part::Leaf });
        for (c, across, tall) in &self.tufts {
            let d = p - *c;
            let k = (d.x.powi(2) + d.z.powi(2)) / (across * across) + (d.y / tall).powi(2);
            // Ragged skin, closed core.
            if k < 0.62 || k < 1.0 && unit_float(cell) < 0.62 {
                return leaf();
            }
        }
        let flat = p.x.same_hypot(p.z);
        let angle = p.z.atan2(p.x);
        let up = p.y / h;
        match self.build {
            Build::Helix => {
                if !(0.16..1.0).contains(&up) || flat > r * (1.05 - (up - 0.16) * (0.75 - f * 0.5)) { return None; }
                // Height of the ramp above or below this point.
                let turns = n / h;
                let off = ((angle / TAU - p.y * turns + 0.5).rem_euclid(1.0) - 0.5) / turns;
                (off.abs() < 0.62 + f * 0.5).then(leaf).flatten()
            }
            Build::Chalice => {
                let s = (up - 0.45) / 0.55;
                if !(-0.02..1.0).contains(&s) { return None; }
                let wall = r * s.max(0.0).powf(0.45 + f * 0.6);
                ((flat - wall).abs() < 0.95 || s < 0.10 && flat < wall).then(leaf).flatten()
            }
            Build::Lattice => {
                if !(-0.05..0.84).contains(&up) { return None; }
                let ring = (r * (0.42 + 0.20 * f * (up * PI).sin())).max(1.7);
                if (flat - ring).abs() > 0.75 { return None; }
                let wind = p.y * (0.9 + f) / ring;
                let near = |a: f64| ((a * n / TAU + 0.5).rem_euclid(1.0) - 0.5).abs() * TAU / n * ring;
                (near(angle - wind) < 0.72 || near(angle + wind) < 0.72).then_some(Part::Wood)
            }
            Build::Bottle => {
                let s = p.y.max(0.0) / (h * 0.76);
                let belly = 0.62 + (self.trunk - 0.62) * (PI * (0.22 + 0.78 * s.powf(1.0 - f * 0.5)).min(1.0)).sin().max(0.0).powf(0.6);
                (s < 1.0 && flat < belly.max(0.62)).then_some(Part::Wood)
            }
            Build::Halo => {
                let ring = |level: f64, wide: f64| (flat - wide).same_hypot(p.y - h * level) < 1.35 + r * 0.06;
                (ring(0.86, r * 0.86) || f > 0.7 && ring(0.50, r * 0.62)).then(leaf).flatten()
            }
            Build::Veil => {
                let roof = h * (0.97 - 0.10 * (flat / r).powi(2));
                if flat < r && (p.y - roof).abs() < 0.9 { return leaf(); }
                let low = h * (0.72 - 0.62 * f);
                let strip = ((angle * n / TAU).rem_euclid(1.0) - 0.5).abs() < 0.26;
                ((flat - r * 0.92).abs() < 0.75 && strip && p.y > low && p.y < roof).then_some(Part::Vine)
            }
            Build::Rib => {
                let base = 0.10 + 0.18 * f;
                if !(base..1.0).contains(&up) { return None; }
                let edge = (angle * n * 0.5).cos().abs().powf(3.0 - f * 1.5);
                let slim = ((1.0 - up) / (1.0 - base)).powf(0.75);
                (flat < 0.9 + r * slim * (0.12 + 0.88 * edge)).then(leaf).flatten()
            }
            Build::Arch if f > 0.3 => {
                // Threads under the hanging tufts.
                let strand = (p.x.round() as i64 * 31 ^ p.z.round() as i64 * 17 ^ self.salt as i64) & 3 == 0;
                (strand && self.tufts.iter().any(|(c, across, tall)| {
                    let d = p - *c;
                    d.x.same_hypot(d.z) < across * 0.8 && d.y < 0.0 && d.y > -tall - f * h * 0.45
                })).then_some(Part::Vine)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    fn grow(a: &Arbor, salt: u64) -> HashMap<[i32; 3], Part> {
        let t = Tree::new(a, 1.0, salt);
        let r = t.reach.ceil() as i32 + 1;
        let mut out = HashMap::new();
        for y in 0..=t.height.ceil() as i32 + 2 { for x in -r - 2..=r + 2 { for z in -r - 2..=r + 2 {
            if let Some(part) = t.part(DVec3::new(f64::from(x), f64::from(y), f64::from(z))) {
                assert!(x.abs() <= r && z.abs() <= r, "{} leaves the scanned box", a.latin);
                out.insert([x, y, z], part);
            }
        }}}
        out
    }

    #[test]
    fn all_seventy_two_stand_on_wood_in_one_piece() {
        assert_eq!(ARBORS.len(), 72);
        assert_eq!(ARBORS.iter().map(|a| a.latin).collect::<HashSet<_>>().len(), 72);
        assert_eq!(ARBORS.iter().map(|a| a.name).collect::<HashSet<_>>().len(), 72);
        for a in ARBORS {
            for salt in [3, 77] {
                let cells = grow(a, salt);
                let count = |p| cells.values().filter(|c| **c == p).count();
                assert!(count(Part::Wood) >= 8 && count(Part::Leaf) >= 25, "{}: {} wood {} leaf", a.latin, count(Part::Wood), count(Part::Leaf));
                assert_eq!(a.glows, count(Part::Pod) > 0, "{}", a.latin);
                // Everything hangs together from the ground up.
                let mut stack: Vec<[i32; 3]> = cells.keys().filter(|c| c[1] == 0 && cells[*c] == Part::Wood).copied().collect();
                assert!(!stack.is_empty(), "{} floats", a.latin);
                let mut seen: HashSet<[i32; 3]> = stack.iter().copied().collect();
                while let Some(c) = stack.pop() {
                    for i in 0..27 {
                        let q = [c[0] + i % 3 - 1, c[1] + i / 3 % 3 - 1, c[2] + i / 9 - 1];
                        if cells.contains_key(&q) && seen.insert(q) { stack.push(q); }
                    }
                }
                let loose = cells.iter().filter(|(c, p)| !seen.contains(*c) && **p != Part::Vine).count();
                assert!(loose * 50 <= cells.len(), "{}: {loose} of {} cells float", a.latin, cells.len());
            }
        }
    }

    #[test]
    fn no_two_lineages_share_a_silhouette() {
        // Seen from the side, colours ignored.
        let side = |a: &Arbor| {
            let cells = grow(a, 5);
            cells.keys().map(|c| (c[0], c[1])).collect::<HashSet<_>>()
        };
        let all: Vec<_> = ARBORS.iter().map(side).collect();
        for i in 0..all.len() { for j in 0..i {
            let same = all[i].intersection(&all[j]).count() as f64 / all[i].union(&all[j]).count() as f64;
            assert!(same < 0.86, "{} looks like {}: {same:.2}", ARBORS[i].latin, ARBORS[j].latin);
        }}
    }

    #[test]
    fn climates_get_their_own_stands_and_planets_their_own_set() {
        for kelvin in [150.0, 210.0, 255.0, 285.0, 310.0, 360.0] { for damp in [false, true] {
            let at = Place { kelvin, gravity: 1.0, damp, atm: 1.0, dose: 0.1 };
            let found: HashSet<_> = (0..200).filter_map(|k| lineage(9, at, f64::from(k) / 200.0, 1)).collect();
            assert!(found.len() >= 5, "{kelvin} K damp {damp}: {found:?}");
            assert!(found.iter().all(|i| lives(*i, at)));
        }}
        let at = Place { kelvin: 285.0, gravity: 1.0, damp: true, atm: 1.0, dose: 0.1 };
        let set = |planet| (0..200).filter_map(|k| lineage(planet, at, f64::from(k) / 200.0, 1)).collect::<HashSet<_>>();
        assert_ne!(set(1), set(2));
        // Nothing here stands under crushing gravity.
        assert_eq!(lineage(1, Place { gravity: 9.0, ..at }, 0.5, 1), None);
        assert_eq!(lineage(1, Place { atm: 90.0, ..at }, 0.5, 1), None);
        assert_eq!(lineage(1, Place { dose: 9.0, ..at }, 0.5, 1), None);
        // Thin air and hard light thin the choice but leave some.
        let hard = Place { kelvin: 300.0, damp: false, atm: 0.2, dose: 1.7, ..at };
        assert!((0..200).any(|k| lineage(5, hard, f64::from(k) / 200.0, 1).is_some()));
    }
}
