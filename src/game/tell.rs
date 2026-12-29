//! Hills made of cities in play: plaques that tell how each one lived and
//! ended, what the whole story starts far away, and the people who come for it
//! while the player is between the stars.
use super::*;
use crate::{
    ecomemory::YEAR_S,
    rendering::building_blocks::PLAQUE,
    universe::tell::{self, Part, Tell},
    vesper::Mood,
    voxel::{block::Voxel, cubesphere::Grid, interaction::Cell},
};
use serde::{Deserialize, Serialize};

const NEAR_M: f64 = 130.0;
const SEEN_M: f64 = 42.0;
const TOLD_M: f64 = 1500.0;
const ROUND_S: f64 = 1.0;
/// Years from the whole story sent out to each stage of the post.
pub const ARRIVES: [f64; 2] = [25.0, 60.0];
const PLAQUE_XP: u32 = 30;
const STORY_XP: u32 = 150;
pub const MAX_ANNALS: usize = 256;

/// What is known of one hill, in `ecomemory::Memory`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Annal {
    pub planet: u64,
    pub hash: u64,
    pub at: DVec3,
    /// Plaques read, one bit for each layer, the youngest first.
    pub read: u8,
    pub layers: u8,
    /// World year in which the whole story was sent out.
    pub sent: Option<f64>,
    /// Stage of the post already standing.
    pub built: u8,
}

impl Annal {
    pub fn valid(&self) -> bool {
        self.at.is_finite() && self.layers as usize <= tell::MAX_LAYERS && self.sent.is_none_or(f64::is_finite) && self.built <= ARRIVES.len() as u8
    }

    pub fn stage(&self, year: f64) -> u8 {
        self.sent.map_or(0, |s| ARRIVES.iter().filter(|a| year - s >= **a).count() as u8)
    }
}

#[derive(Default)]
pub struct Digs {
    round: f64,
    /// The hill around the player.
    pub hill: Option<Tell>,
}

const fn ordinal(from_below: usize) -> &'static str {
    match from_below {
        0 => "Primeira",
        1 => "Segunda",
        2 => "Terceira",
        3 => "Quarta",
        _ => "Quinta",
    }
}

impl Game {
    fn hill_grid(&self) -> Grid {
        Grid::new(self.planet.radius_m)
    }

    /// Rooms that people built are no cave, however deep.
    pub(super) fn in_hill(&self, at: DVec3) -> bool {
        self.digs.hill.as_ref().is_some_and(|t| {
            let grid = self.hill_grid();
            t.local(grid, Cell::at(grid, at)).is_some_and(|(x, y, h)| (x as f64).hypot(y as f64) < tell::REACH && h >= Tell::floor_of(t.layers().len() - 1))
        })
    }

    fn annal(&self, t: &Tell) -> Option<&Annal> {
        self.progress.memory.annals.iter().find(|a| a.planet == self.planet.seed && a.hash == t.hash)
    }

    /// Keeps `digs.hill` on the closest hill; called now and then.
    pub(super) fn find_hill(&mut self) {
        self.digs.hill = tell::near(&self.generator, self.planet.radius_m, self.astronaut, NEAR_M).into_iter().next();
        let Some(t) = self.digs.hill else { return };
        let far = t.position(self.hill_grid(), (0, 0, tell::RISE)).distance(self.astronaut);
        if self.mode == Mode::Foot && far < SEEN_M && self.awakened_ruins.insert(t.hash ^ 0x5445_4c4c) {
            self.progress.xp += 25;
            self.vesper.announce("tell", Mood::Info, "Isto não é um morro. São cidades, uma construída em cima da outra. A mais nova está aqui em cima e a mais velha lá no fundo. Procure a placa de bronze, e depois um pedaço de piso feito de pedregulho: é por ali que se desce.");
        }
    }

    /// Right click on a plaque.
    pub fn read_plaque(&mut self, cell: Cell, block: Voxel) -> bool {
        if block.id != PLAQUE {
            return false;
        }
        let (grid, radius) = (self.hill_grid(), self.planet.radius_m);
        let found = tell::at(&self.generator, radius, cell.center(grid)).and_then(|t| Some((t, t.local(grid, cell)?)));
        let Some((t, spot)) = found else {
            self.chat.print("Fora da colina de onde saiu, a placa não diz de que época é.");
            return true;
        };
        let year = self.world_year();
        if spot == t.post_plaque() {
            let since = self.annal(&t).and_then(|a| a.sent).map_or(0.0, |s| s + ARRIVES[0]);
            self.chat.print(format!("\"Posto de estudo, fundado há {:.0} anos por quem ouviu a história desta colina. Entre e use o que precisar.\"", (year - since).max(0.0)));
            return true;
        }
        let Some(i) = (0..t.layers().len()).find(|i| t.plaque(*i) == spot) else {
            self.chat.print("A placa saiu do lugar e já não dá para saber de que camada ela fala.");
            return true;
        };
        for line in self.layer_story(&t, i) {
            self.chat.print(line);
        }
        self.sounds.push(crate::audio::Sfx::Click);
        self.note_plaque(&t, i);
        true
    }

    /// What the plaque of layer `i` says today.
    fn layer_story(&self, t: &Tell, i: usize) -> Vec<String> {
        let (l, n, year) = (&t.layers()[i], t.layers().len(), self.world_year());
        let ago = |y: u16| f64::from(y) + year;
        let mut out = vec![
            format!("{} cidade · {}: chegaram há {:.0} anos e {}.", ordinal(n - 1 - i), l.era().name, ago(l.years.0), l.era().craft),
            format!("O fim, há {:.0} anos: {}.", ago(l.years.1), l.end.story()),
        ];
        if i > 0 {
            let above = &t.layers()[i - 1];
            out.push(format!("Depois disso o lugar ficou {} anos vazio. Quem veio a seguir: {}.", l.years.1 - above.years.0, above.era().name));
        }
        out
    }

    fn note_plaque(&mut self, t: &Tell, i: usize) {
        let (planet, n, year) = (self.planet.seed, t.layers().len(), self.world_year());
        let at = t.position(self.hill_grid(), (0, 0, tell::RISE));
        let all = &mut self.progress.memory.annals;
        let k = all.iter().position(|a| a.planet == planet && a.hash == t.hash).unwrap_or_else(|| {
            if all.len() >= MAX_ANNALS {
                all.remove(0);
            }
            all.push(Annal { planet, hash: t.hash, at, read: 0, layers: n as u8, sent: None, built: 0 });
            all.len() - 1
        });
        let a = &mut all[k];
        let new = a.read & 1 << i == 0;
        a.read |= 1 << i;
        let whole = a.sent.is_none() && a.read.count_ones() as usize == n;
        if whole {
            a.sent = Some(year);
        }
        if new {
            self.progress.xp += PLAQUE_XP;
        }
        if whole {
            self.progress.xp += STORY_XP;
            self.sounds.push(crate::audio::Sfx::Confirm);
            let ends: Vec<&str> = t.layers().iter().rev().map(|l| l.end.label()).collect();
            self.chronicle(format!("Colina de {n} cidades decifrada: {}.", ends.join(", depois ")));
            self.vesper.announce("tell_whole", Mood::Info, format!("Agora a história está inteira: {n} cidades no mesmo lugar, e todas acabaram. Mandei tudo por rádio, para quem estiver ouvindo. Se alguém vier, vai levar décadas."));
        } else if new {
            let text = match t.way_down(i) {
                Some(p) => format!("Há outra cidade embaixo desta. A descida está entupida de pedregulho: {}.", self.bearing_text(t.position(self.hill_grid(), p))),
                None => "Esta é a mais funda: embaixo dela só há chão. Falta ler o que ficou para trás lá em cima.".into(),
            };
            self.vesper.announce("tell_layer", Mood::Info, text);
        }
    }

    /// Builds what the years brought to the hill at hand.
    pub(super) fn tick_hill(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        self.digs.round -= dt;
        if self.digs.round > 0.0 {
            return 0;
        }
        self.digs.round = ROUND_S;
        let Some(t) = self.digs.hill else { return 0 };
        let (year, planet) = (self.world_year(), self.planet.seed);
        let Some(k) = self.progress.memory.annals.iter().position(|a| a.planet == planet && a.hash == t.hash) else { return 0 };
        let a = self.progress.memory.annals[k];
        let stage = a.stage(year);
        if stage <= a.built || !self.party.leads() {
            return 0;
        }
        let grid = self.hill_grid();
        let (new, old) = (t.post(stage), t.post(a.built));
        let mut cells = Vec::with_capacity(new.len());
        for (at, v) in &new {
            let c = t.cell(grid, *at);
            let Some(chunk) = chunks.chunks.get(&c.chunk) else { return 0 };
            let now = chunk.get(c.xyz[0].into(), c.xyz[1].into(), c.xyz[2].into());
            // What a player changed stays; so does what already stands.
            let was = old.get(at).copied().or_else(|| match t.part(at.0, at.1, at.2) {
                Some(Part::Set(v)) => Some(v),
                _ => None,
            });
            if now != *v && was.is_none_or(|w| w == now) {
                cells.push((c.chunk, c.xyz, *v));
            }
        }
        self.progress.memory.annals[k].built = stage;
        self.vesper.announce("tell_post", Mood::Info, if a.built == 0 && stage == 1 {
            "Alguém ouviu! Consertaram um cômodo lá em cima, tem luz acesa e um baú para quem chegar. Há uma placa nova: esta colina tem mais uma camada, e ela começou com você."
        } else {
            "O posto da colina cresceu: já são três cômodos de pé, com luz. As cidades daqui tinham parado. Agora há outra começando."
        });
        self.lay(&cells, chunks)
    }

    pub(super) fn hill_news(&self, left: f64) -> Vec<String> {
        let (then, now, planet) = (left / YEAR_S, self.world_year(), self.planet.seed);
        let me = self.astronaut;
        self.progress
            .memory
            .annals
            .iter()
            .filter(|a| a.planet == planet && a.at.distance(me) < TOLD_M && a.stage(now) > a.stage(then))
            .take(1)
            .map(|a| if a.stage(now) == 1 { "Vieram estudar a colina que você decifrou: há um posto com luz em cima dela.".into() } else { "O posto de estudo na colina que você decifrou já tem três cômodos.".into() })
            .collect()
    }

    /// Floors of the cities under a drill hole, when it stands on a hill.
    pub(super) fn hill_under(&self, at: DVec3) -> Option<String> {
        let grid = self.hill_grid();
        let t = tell::at(&self.generator, self.planet.radius_m, at)?;
        let (_, _, h) = t.local(grid, Cell::at(grid, at))?;
        let floors: Vec<String> = (0..t.layers().len()).map(|i| h - 1 - Tell::floor_of(i)).filter(|d| *d > 1).map(|d| d.to_string()).collect();
        (!floors.is_empty()).then(|| format!("há pisos feitos por gente a {} m de profundidade", floors.join(", ")))
    }

    /// Lines about the hill at hand for the field guide.
    pub fn hill_reading(&self) -> Option<Vec<String>> {
        let t = self.digs.hill.as_ref().filter(|_| self.mode == Mode::Foot)?;
        let known = self.annal(t);
        let read = known.map_or(0, |a| a.read);
        let (n, year) = (t.layers().len(), self.world_year());
        if read == 0 {
            return Some(vec!["Várias cidades, uma sobre a outra. Leia as placas de bronze, de cima para baixo.".into()]);
        }
        let mut out: Vec<String> = t
            .layers()
            .iter()
            .enumerate()
            .map(|(i, l)| {
                if read & 1 << i == 0 {
                    return format!("{} cidade: placa ainda não lida", ordinal(n - 1 - i));
                }
                format!("{} cidade · {}: de {:.0} a {:.0} anos atrás; {}", ordinal(n - 1 - i), l.era().name, f64::from(l.years.0) + year, f64::from(l.years.1) + year, l.end.label())
            })
            .collect();
        if let Some(a) = known.filter(|a| a.sent.is_some()) {
            out.push(match a.stage(year) {
                0 => "História completa, enviada por rádio. Ninguém respondeu ainda.".into(),
                1 => "Posto de estudo com um cômodo de pé.".into(),
                _ => "Posto de estudo com três cômodos de pé.".into(),
            });
        } else {
            let next = (0..n).rfind(|i| read & 1 << i != 0).and_then(|i| t.way_down(i));
            if let Some(p) = next {
                out.push(format!("Descida seguinte, sob o pedregulho: {}", self.bearing_text(t.position(self.hill_grid(), p))));
            }
        }
        Some(out)
    }

    /// `/tp colina`: to the foot of the closest hill.
    pub fn visit_hill(&mut self) -> String {
        let radius = self.planet.radius_m;
        let Some(t) = tell::closest(&self.generator, radius, self.astronaut) else {
            return "Nenhuma colina de ruínas neste mundo (só em universos v19 ou mais novos, em mundos rochosos nem muito frios nem muito quentes).".into();
        };
        let up = t.position(self.hill_grid(), (33, 0, 0)).normalize();
        self.astronaut = up * (self.generator.surface_radius(to_core(up), radius) + 2.0);
        self.foot_velocity = DVec3::ZERO;
        format!("Teleportado para uma colina de {} cidades.", t.layers().len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        universe::tell::tests::worlds,
        voxel::{chunk::ChunkData, storage::DeltaStore},
    };
    use std::sync::Arc;

    /// A player on top of a hill, all of it loaded.
    fn on_a_hill() -> (Game, ChunkStreamer, Tell) {
        for planet in worlds() {
            let mut g = Game::new(planet, 11);
            let radius = g.planet.radius_m;
            let Some(t) = tell::near(&g.generator, radius, DVec3::X * radius, 12_000.0).into_iter().next() else { continue };
            let grid = Grid::new(radius);
            g.mode = Mode::Foot;
            g.inventory.set_creative(false);
            g.astronaut = t.position(grid, (0, 0, tell::RISE + 1));
            let mut s = ChunkStreamer::with_store(g.planet.seed, radius, Some(Arc::new(DeltaStore::in_memory())));
            for x in [-24, 0, 24] {
                for y in [-24, 0, 24] {
                    for h in [-22, 0, 10] {
                        let pos = t.cell(grid, (x, y, h)).chunk;
                        s.chunks.entry(pos).or_insert_with(|| Arc::new(ChunkData::generate(pos, &g.generator, radius)));
                    }
                }
            }
            g.find_hill();
            return (g, s, t);
        }
        panic!("no hill");
    }

    fn block_at(t: &Tell, s: &ChunkStreamer, at: (i64, i64, i64)) -> (Cell, Voxel) {
        let c = t.cell(s.grid, at);
        (c, s.chunks[&c.chunk].get(c.xyz[0].into(), c.xyz[1].into(), c.xyz[2].into()))
    }

    fn read(g: &mut Game, s: &ChunkStreamer, t: &Tell, i: usize) {
        let (cell, v) = block_at(t, s, t.plaque(i));
        assert!(g.read_plaque(cell, v));
    }

    #[test]
    fn the_whole_story_brings_people_after_decades() {
        let (mut g, mut s, t) = on_a_hill();
        assert_eq!(g.digs.hill, Some(t));
        let n = t.layers().len();
        let xp = g.progress.xp;
        read(&mut g, &s, &t, 0);
        read(&mut g, &s, &t, 0);
        assert_eq!(g.progress.xp, xp + PLAQUE_XP, "each plaque once");
        assert!(g.hill_reading().unwrap().iter().any(|l| l.contains("Descida")));
        g.progress.years += 200.0;
        assert_eq!(g.tick_hill(2.0, &mut s), 0, "half a story brings nobody");
        (1..n).for_each(|i| read(&mut g, &s, &t, i));
        assert_eq!(g.progress.xp, xp + PLAQUE_XP * n as u32 + STORY_XP);
        assert!(g.progress.memory.chronicle.iter().any(|e| e.text.contains("decifrada")));
        let left = g.world_clock();
        g.progress.years += 20.0;
        assert!(g.tick_hill(2.0, &mut s) == 0 && g.hill_news(left).is_empty());
        // Something of the player stands where they will build.
        let mine = Voxel { id: 134, orientation: 0, state_data: 0 };
        let spot = *t.post(1).iter().find(|(at, v)| v.id == 1036 && at.2 == tell::RISE + 4).unwrap().0;
        let c = t.cell(s.grid, spot);
        s.edit(c.chunk, c.xyz, mine).unwrap();
        g.progress.years += 10.0;
        assert_eq!(g.hill_news(left).len(), 1);
        assert!(g.tick_hill(2.0, &mut s) > 60);
        assert_eq!(block_at(&t, &s, spot).1, mine);
        let (cell, plaque) = block_at(&t, &s, t.post_plaque());
        assert!(plaque.id == PLAQUE && g.read_plaque(cell, plaque));
        assert_eq!(g.tick_hill(2.0, &mut s), 0, "built once");
        g.progress.years += 40.0;
        assert!(g.tick_hill(2.0, &mut s) > 100);
        for (at, v) in t.post(2).iter().filter(|x| *x.0 != spot) {
            assert_eq!(block_at(&t, &s, *at).1, *v, "{at:?}");
        }
        // The old plaque and the way down are as they were.
        assert_eq!(block_at(&t, &s, t.plaque(0)).1.id, PLAQUE);
        let text = ron::to_string(&g.progress.memory).unwrap();
        let back: crate::ecomemory::Memory = ron::from_str(&text).unwrap();
        assert!(back.annals == g.progress.memory.annals && back.annals[0].valid());
        assert!(ron::from_str::<crate::ecomemory::Memory>("()").unwrap().annals.is_empty());
    }

    #[test]
    fn a_plaque_away_from_its_place_tells_nothing() {
        let (mut g, s, t) = on_a_hill();
        let plaque = Voxel { id: PLAQUE, orientation: 0, state_data: 0 };
        for at in [(0, 0, 60), (t.plaque(0).0 + 1, t.plaque(0).1, t.plaque(0).2)] {
            assert!(g.read_plaque(t.cell(s.grid, at), plaque));
        }
        assert!(g.progress.memory.annals.is_empty());
        assert!(!g.read_plaque(t.cell(s.grid, (0, 0, 5)), Voxel { id: 1, ..plaque }));
    }

    #[test]
    fn a_core_through_the_hill_finds_the_floors() {
        let (g, s, t) = on_a_hill();
        let on_top = t.position(s.grid, (9, 9, tell::RISE + 1));
        let text = g.hill_under(on_top).unwrap();
        let depths: Vec<i64> = text.split(|c: char| !c.is_ascii_digit()).filter_map(|w| w.parse().ok()).collect();
        assert_eq!(depths, (1..t.layers().len() as i64).map(|i| i * tell::STOREY).collect::<Vec<_>>());
        assert!(g.hill_under(t.position(s.grid, (60, 0, 5))).is_none());
        let (x, y, h) = t.plaque(t.layers().len() - 1);
        assert!(g.cave_community(t.position(s.grid, (x, y - 1, h))).is_none(), "a room is no cave");
    }
}
