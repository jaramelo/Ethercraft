//! The helper drone over an old ruin: it flies line after line, reads what is
//! under each one and leaves an excavation map that the brush then follows.
use super::*;
use crate::vesper::Mood;
use crate::{
    fieldwork::{self, Dig, Fate, Kind, Mark, DEEP_MARK, HALF_STRIP},
    universe::ruins_v9::{self, Site},
    voxel::{
        block::{Voxel, CHEST},
        cubesphere::Grid,
        interaction::Cell,
        streamer::ChunkStreamer,
    },
};

/// How far past its walls a ruin still counts as "here".
const NEAR_M: f64 = 45.0;
/// Seconds between two looks for a ruin and at the marks.
const ROUND_S: f64 = 1.0;
/// Battery used while mapping, times the usual.
pub(super) const EFFORT: f64 = 2.0;
/// The drone flies this far over the highest wall.
const CLEAR_M: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Outside,
    Floor,
    Wall,
    Thing,
}

/// The ruin at hand as drawn on the map: ground floor, then basement.
pub struct Plan {
    pub half: i64,
    pub levels: Vec<Vec<Tile>>,
}

impl Plan {
    fn of(site: &Site) -> Self {
        let half = site.half_extent();
        let floors = if site.has_basement() { &ruins_v9::FLOORS[..] } else { &ruins_v9::FLOORS[..1] };
        let tile = |dx, dy, floor: i64| match (site.voxel(dx, dy, floor + 2), site.voxel(dx, dy, floor + 1)) {
            (None, _) | (_, None) => Tile::Outside,
            (Some(v), _) if v != Voxel::AIR => Tile::Wall,
            (_, Some(v)) if v != Voxel::AIR => Tile::Thing,
            _ => Tile::Floor,
        };
        let levels = floors.iter().map(|f| (-half..=half).flat_map(|dx| (-half..=half).map(move |dy| (dx, dy))).map(|(dx, dy)| tile(dx, dy, *f)).collect()).collect();
        Self { half, levels }
    }

    pub fn tile(&self, level: usize, dx: i64, dy: i64) -> Tile {
        let side = 2 * self.half + 1;
        self.levels[level][((dx + self.half) * side + dy + self.half) as usize]
    }
}

pub struct Here {
    pub planet: u64,
    pub site: Site,
    pub plan: Plan,
}

#[derive(Default)]
pub struct Survey {
    pub here: Option<Here>,
    /// The drone is over the ruin, reading.
    pub flying: bool,
    /// Metres done of the current line.
    along: f64,
    timer: f64,
    /// The ground under the line is still being loaded.
    pub waiting: bool,
}

fn cell(site: &Site, grid: Grid, at: (i16, i16, i16)) -> Cell {
    let p = grid.world(site.face, site.center.0 as f64 + f64::from(at.0) + 0.5, site.center.1 as f64 + f64::from(at.1) + 0.5, site.floor as f64 + f64::from(at.2) + 0.5);
    let (chunk, xyz) = grid.cell(p);
    Cell { chunk, xyz }
}

fn kind_of(v: Voxel) -> Option<Kind> {
    use crate::universe::ruins::{LOOT_CHEST, RELIC_CHEST};
    match (v.id, v.state_data) {
        (crate::rendering::building_blocks::SUSPICIOUS, _) => Some(Kind::Earth),
        (CHEST, LOOT_CHEST) => Some(Kind::Chest),
        (CHEST, RELIC_CHEST) => Some(Kind::Vault),
        _ => None,
    }
}

/// What the ground really holds there now; `None` while it is not loaded.
fn actual(chunks: &ChunkStreamer, c: Cell) -> Option<Voxel> {
    chunks.chunks.get(&c.chunk).map(|k| k.get(c.xyz[0].into(), c.xyz[1].into(), c.xyz[2].into()))
}

impl Game {
    fn dig_here(&self) -> Option<usize> {
        let key = self.survey.here.as_ref()?.site.key;
        let planet = self.planet.seed;
        self.progress.memory.digs.iter().position(|d| d.planet == planet && d.site == key)
    }

    /// The map of the ruin at hand, if the drone began one.
    pub fn dig(&self) -> Option<&Dig> {
        self.dig_here().map(|i| &self.progress.memory.digs[i])
    }

    /// World position of a mark of the ruin at hand.
    pub fn mark_at(&self, m: &Mark) -> DVec3 {
        let grid = Grid::new(self.planet.radius_m);
        self.survey.here.as_ref().map_or(DVec3::ZERO, |h| cell(&h.site, grid, m.at).center(grid))
    }

    /// The player on the plan: cells from the centre, and one step ahead.
    pub fn on_plan(&self) -> Option<[(f64, f64); 2]> {
        let site = &self.survey.here.as_ref()?.site;
        let grid = Grid::new(self.planet.radius_m);
        let (up, look) = (self.astronaut.normalize(), self.forward_direction());
        let ahead = (look - up * look.dot(up)).normalize_or_zero() * 4.0;
        Some([self.astronaut, self.astronaut + ahead].map(|p| {
            let g = grid.locate(p);
            (g.a - site.center.0 as f64, g.b - site.center.1 as f64)
        }))
    }

    /// Does the plan show the ground as seen from below, against the map?
    pub fn plan_mirrored(&self) -> bool {
        let Some(h) = &self.survey.here else { return false };
        let grid = Grid::new(self.planet.radius_m);
        let (a, b, r) = (h.site.center.0 as f64, h.site.center.1 as f64, h.site.floor as f64);
        let p = grid.world(h.site.face, a, b, r);
        let (u, v) = (grid.world(h.site.face, a + 1.0, b, r) - p, grid.world(h.site.face, a, b + 1.0, r) - p);
        let (east, north) = crate::rendering::minimap::local_axes(p.normalize());
        u.cross(v).dot(p) * east.cross(north).dot(p) < 0.0
    }

    /// Crouched X: sends the drone over the ruin, or calls it back.
    pub fn order_survey(&mut self) {
        if self.drone.mark == 0 || self.mode != Mode::Foot {
            return;
        }
        if self.survey.flying {
            self.survey.flying = false;
            self.chat.print("Drone de volta. O mapa fica guardado e continua de onde parou.");
            return;
        }
        self.find_ruin();
        let deep_drone = self.drone.mark >= DEEP_MARK;
        let Some(h) = &self.survey.here else {
            self.chat.print("Nenhuma ruína de salas por perto para o drone mapear.");
            return;
        };
        let lines = fieldwork::lines(h.site.half_extent());
        let whole = deep_drone || !h.site.has_basement();
        let (name, at, site) = (h.site.label(), ruins_v9::position(&h.site, self.planet.radius_m), h.site.key);
        let i = match self.dig_here() {
            Some(i) => i,
            None => {
                let (planet, year) = (self.planet.seed, self.world_year());
                let digs = &mut self.progress.memory.digs;
                fieldwork::make_room(digs);
                digs.push(Dig { planet, site, name, at, year, rows: 0, of: lines, deep: whole, marks: Vec::new(), done: false });
                digs.len() - 1
            }
        };
        let dig = &mut self.progress.memory.digs[i];
        if dig.scanned() && (dig.deep || !whole) {
            let line = if dig.deep { "Esta ruína já está inteira no mapa: abra a Expedição." } else { "O térreo já está no mapa. O porão pede um drone Mk II." };
            self.chat.print(line);
            return;
        }
        if whole && !dig.deep {
            // A better drone: the same lines again, now down to the basement.
            (dig.rows, dig.deep) = (0, true);
        }
        if !self.drone.out {
            self.toggle_drone();
            if !self.drone.out {
                return;
            }
        }
        self.survey.flying = true;
        self.survey.along = 0.0;
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.vesper.announce("survey", Mood::Info, "O drone vai ler a ruína faixa por faixa. Fica por perto: é ele que vê através do chão, mas é o pincel que tira as coisas inteiras.");
    }

    fn find_ruin(&mut self) {
        let (at, radius) = (self.astronaut, self.planet.radius_m);
        let far = |s: &Site| ruins_v9::position(s, radius).distance(at) - s.half_extent() as f64;
        if self.survey.here.as_ref().is_some_and(|h| h.planet == self.planet.seed && far(&h.site) < NEAR_M) {
            return;
        }
        let near = ruins_v9::sites_within(&self.generator, radius, at, NEAR_M).into_iter().filter(|s| far(s) < NEAR_M).min_by(|a, b| far(a).total_cmp(&far(b)));
        self.survey.here = near.map(|site| Here { planet: self.planet.seed, plan: Plan::of(&site), site });
    }

    /// Looks for a ruin and at what became of its marks.
    pub(super) fn tick_survey(&mut self, dt: f64, chunks: &ChunkStreamer) {
        self.survey.timer -= dt;
        if self.survey.timer > 0.0 {
            return;
        }
        self.survey.timer = ROUND_S;
        self.find_ruin();
        self.survey.flying &= self.drone.out && self.survey.here.is_some();
        let Some(i) = self.dig_here() else { return };
        if self.progress.memory.digs[i].done {
            return;
        }
        let grid = Grid::new(self.planet.radius_m);
        let mut marks = std::mem::take(&mut self.progress.memory.digs[i].marks);
        if let Some(h) = &self.survey.here {
            for m in marks.iter_mut().filter(|m| m.fate == Fate::Buried) {
                let c = cell(&h.site, grid, m.at);
                if m.kind != Kind::Earth && self.stations.map.contains_key(&self.station_key(c)) {
                    m.fate = Fate::Recovered;
                } else if actual(chunks, c).is_some_and(|v| kind_of(v) != Some(m.kind)) {
                    m.fate = Fate::Lost;
                }
            }
        }
        self.progress.memory.digs[i].marks = marks;
        self.close_dig(i);
    }

    /// Puts a finished site on record.
    fn close_dig(&mut self, i: usize) {
        let dig = &mut self.progress.memory.digs[i];
        if !dig.ready() {
            return;
        }
        dig.done = true;
        let (worth, saved, all, name) = (dig.worth(), dig.recovered(), dig.marks.len(), dig.name.clone());
        self.progress.xp += worth;
        self.sounds.push(crate::audio::Sfx::Confirm);
        let how = match (saved, all) {
            (_, 0) => "nada restava enterrado".to_string(),
            (s, a) if s == a => format!("{a} achado(s), todos recuperados"),
            (s, a) => format!("{s} de {a} achado(s) recuperados"),
        };
        self.vesper.announce("dig_done", Mood::Info, format!("Sítio documentado: {name}; {how}. Agora alguém sabe o que foi este lugar."));
        self.chronicle(format!("Sítio documentado: {name}; {how}."));
    }

    /// A find came out of `at` by hand. True when the map had it marked: a
    /// piece whose place is known tells more.
    pub(super) fn unearthed(&mut self, at: Cell) -> bool {
        let grid = Grid::new(self.planet.radius_m);
        let (Some(i), Some(h)) = (self.dig_here(), &self.survey.here) else { return false };
        let dig = &mut self.progress.memory.digs[i];
        let Some(m) = dig.marks.iter_mut().find(|m| m.fate == Fate::Buried && cell(&h.site, grid, m.at) == at) else { return false };
        m.fate = Fate::Recovered;
        true
    }

    /// One step of the drone over the ruin; false when it is not mapping.
    pub(super) fn fly_survey(&mut self, dt: f64, chunks: &ChunkStreamer) -> bool {
        if !self.survey.flying {
            return false;
        }
        let (Some(i), Some(h)) = (self.dig_here(), &self.survey.here) else {
            self.survey.flying = false;
            return false;
        };
        let grid = Grid::new(self.planet.radius_m);
        let half = h.site.half_extent();
        let length = (2 * half + 1) as f64;
        let row = self.progress.memory.digs[i].rows;
        let speed = 5.0 + 1.5 * f64::from(self.drone.mark);
        let point = |along: f64| {
            let b = if row.is_multiple_of(2) { along } else { length - along } - half as f64;
            let a = fieldwork::line(half, row) as f64 + 0.5;
            let c = h.site.center;
            grid.world(h.site.face, c.0 as f64 + a, c.1 as f64 + b, h.site.floor as f64 + h.site.crown() as f64 + CLEAR_M)
        };
        // To the start of the line first, then along it.
        let goal = point(self.survey.along);
        let start = if self.drone.position == DVec3::ZERO { self.astronaut + self.astronaut.normalize() * 1.5 } else { self.drone.position };
        let gap = goal - start;
        // From the player's hand it hurries; within the ruin it keeps its pace.
        let step = speed * dt * if gap.length() > 6.0 { 2.0 } else { 1.0 };
        if gap.length() > step {
            self.drone.position = start + gap.normalize() * step;
            return true;
        }
        self.survey.along = (self.survey.along + step).min(length);
        self.drone.position = point(self.survey.along);
        if self.survey.along < length {
            return true;
        }
        // The line ends: everything under it goes on the map at once.
        let deep = self.progress.memory.digs[i].deep;
        let middle = fieldwork::line(half, row);
        let mut found = Vec::new();
        for dx in (middle - HALF_STRIP).max(-half)..=(middle + HALF_STRIP).min(half) {
            for dy in -half..=half {
                for (dh, kind) in h.site.buried(dx, dy, deep).into_iter().filter_map(|(dh, v)| Some((dh, kind_of(v)?))) {
                    let at = (dx as i16, dy as i16, dh as i16);
                    let c = cell(&h.site, grid, at);
                    let Some(now) = actual(chunks, c) else {
                        self.survey.waiting = true;
                        return true;
                    };
                    let opened = self.stations.map.contains_key(&(self.planet.seed, c.chunk, c.xyz));
                    if kind_of(now) == Some(kind) && !(kind != Kind::Earth && opened) {
                        found.push((at, kind));
                    }
                }
            }
        }
        self.survey.waiting = false;
        self.survey.along = 0.0;
        let dig = &mut self.progress.memory.digs[i];
        let new = found.into_iter().filter(|(at, kind)| dig.note(*at, *kind)).count();
        dig.rows += 1;
        if new > 0 {
            self.sounds.push(crate::audio::Sfx::Click);
        }
        if dig.scanned() {
            self.survey.flying = false;
            let (left, deep, name) = (dig.left(), dig.deep, dig.name.clone());
            let below = if deep { "" } else { " Tem porão aí embaixo, mas só um drone Mk II lê através do piso." };
            self.vesper.announce("survey_done", Mood::Info, format!("Mapa pronto: {name}. {left} ponto(s) para escavar; a planta está na Expedição.{below}"));
            self.close_dig(i);
        }
        true
    }

    /// Lines of the ruin at hand for the drone's corner of the screen.
    pub fn survey_hint(&self) -> Option<String> {
        if self.drone.mark == 0 || self.mode != Mode::Foot {
            return None;
        }
        let here = self.survey.here.as_ref()?;
        let key = format!("{} + {}", self.keymap.now("ShiftLeft").trim_end_matches("Left"), self.keymap.now("X"));
        let Some(d) = self.dig() else {
            return Some(format!("{}\n{key}: o drone mapeia a ruína", here.site.label()));
        };
        if self.survey.flying {
            let wait = if self.survey.waiting { " · aproxime-se" } else { "" };
            return Some(format!("Mapeando · faixa {} de {} · {} ponto(s){wait}", (d.rows + 1).min(d.of), d.of, d.left()));
        }
        if d.done {
            return None;
        }
        if !d.scanned() {
            return Some(format!("Mapa pela metade · faixa {} de {}\n{key}: continuar", d.rows, d.of));
        }
        let near = d.marks.iter().filter(|m| m.fate == Fate::Buried).map(|m| (self.mark_at(m), m.kind)).min_by(|a, b| a.0.distance(self.astronaut).total_cmp(&b.0.distance(self.astronaut)));
        let Some((at, kind)) = near else {
            return Some(if self.drone.mark >= DEEP_MARK { format!("Falta o porão\n{key}: mapear") } else { "Falta o porão: pede um drone Mk II".into() });
        };
        Some(format!("Escavação · faltam {} de {}\n{} · {}", d.left(), d.marks.len(), kind.label(), self.bearing_text(at)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::seed::mix64,
        inventory::Stack,
        universe::{ruins_v9::Scale, star_system::StarSystem},
        voxel::{chunk::ChunkData, storage::DeltaStore},
    };
    use std::sync::Arc;

    /// A player with a drone beside a ruin with a basement, on a real planet.
    fn at_a_ruin(mark: u8) -> (Game, ChunkStreamer) {
        for planet in (0..40_u64).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x434f), 14, true).planets).filter(|p| p.landable() && p.radius_m > 200_000.0) {
            let mut g = Game::new(planet, 17);
            let radius = g.planet.radius_m;
            let Some(site) = ruins_v9::sites_within(&g.generator, radius, g.astronaut, 2500.0).into_iter().find(|s| s.scale == Scale::Complex) else { continue };
            let at = ruins_v9::position(&site, radius);
            let grid = Grid::new(radius);
            g.mode = Mode::Foot;
            g.inventory.set_creative(false);
            g.astronaut = at + at.normalize() * 1.5;
            (g.drone.mark, g.drone.battery) = (mark, 100.0);
            let mut s = ChunkStreamer::with_store(g.planet.seed, radius, Some(Arc::new(DeltaStore::in_memory())));
            let half = site.half_extent() as i16;
            for dx in (-half - 1..=half + 1).step_by(8) {
                for dy in (-half - 1..=half + 1).step_by(8) {
                    for dh in [-9, -1, 0] {
                        let c = cell(&site, grid, (dx.min(half), dy.min(half), dh));
                        s.chunks.entry(c.chunk).or_insert_with(|| Arc::new(ChunkData::generate(c.chunk, &g.generator, radius)));
                    }
                }
            }
            return (g, s);
        }
        panic!("no complex close to any landing site");
    }

    fn fly(g: &mut Game, s: &ChunkStreamer, seconds: usize) {
        for _ in 0..seconds * 10 {
            g.tick_survey(0.1, s);
            g.tick_drone(0.1, s);
        }
    }

    /// Everything the ground holds, read straight from the chunks.
    fn truth(g: &Game, s: &ChunkStreamer) -> Vec<((i16, i16, i16), Kind)> {
        let site = &g.survey.here.as_ref().unwrap().site;
        let (grid, half) = (Grid::new(g.planet.radius_m), site.half_extent() as i16);
        let mut all = Vec::new();
        for dx in -half..=half {
            for dy in -half..=half {
                for dh in -12..=1 {
                    if let Some(k) = actual(s, cell(site, grid, (dx, dy, dh))).and_then(kind_of) {
                        all.push(((dx, dy, dh), k));
                    }
                }
            }
        }
        all
    }

    #[test]
    fn the_map_is_exactly_what_the_ground_holds() {
        let (mut g, s) = at_a_ruin(2);
        g.order_survey();
        assert!(g.survey.flying && g.drone.out);
        fly(&mut g, &s, 400);
        assert!(!g.survey.flying, "it ends by itself");
        let dig = g.dig().unwrap().clone();
        assert!(dig.scanned() && dig.deep && !dig.done);
        let mut map: Vec<_> = dig.marks.iter().map(|m| (m.at, m.kind)).collect();
        let mut real = truth(&g, &s);
        map.sort_by_key(|m| m.0);
        real.sort_by_key(|m| m.0);
        assert!(real.len() >= 3, "{real:?}");
        assert_eq!(map, real);
        // Again: nothing doubles.
        g.order_survey();
        assert!(!g.survey.flying);
        assert_eq!(g.dig().unwrap(), &dig);
    }

    #[test]
    fn a_first_drone_reads_one_floor_and_a_better_one_goes_down() {
        let (mut g, s) = at_a_ruin(1);
        g.order_survey();
        fly(&mut g, &s, 400);
        let dig = g.dig().unwrap();
        assert!(dig.scanned() && !dig.deep && dig.marks.iter().all(|m| m.at.2 >= -1));
        let above = dig.marks.len();
        assert!(above < truth(&g, &s).len());
        g.drone.mark = 2;
        g.drone.battery = 100.0;
        g.order_survey();
        fly(&mut g, &s, 400);
        assert_eq!(g.dig().unwrap().marks.len(), truth(&g, &s).len());
    }

    #[test]
    fn brush_and_pick_leave_different_records_and_the_site_closes() {
        let (mut g, mut s) = at_a_ruin(4);
        g.order_survey();
        fly(&mut g, &s, 300);
        let grid = Grid::new(g.planet.radius_m);
        let site = g.survey.here.as_ref().unwrap().site.clone();
        let marks = g.dig().unwrap().marks.clone();
        let earth: Vec<_> = marks.iter().filter(|m| m.kind == Kind::Earth).map(|m| cell(&site, grid, m.at)).collect();
        assert!(earth.len() >= 2);
        // The first one falls to a pick.
        s.edit(earth[0].chunk, earth[0].xyz, Voxel::AIR).unwrap();
        fly(&mut g, &s, 2);
        assert_eq!(g.dig().unwrap().marks.iter().filter(|m| m.fate == Fate::Lost).count(), 1);
        g.inventory.slots[g.inventory.selected] = Stack { id: crate::archaeology::BRUSH, count: 1, wear: 0 };
        for c in &earth[1..] {
            for _ in 0..crate::archaeology::STROKES {
                let next = g.brush_suspicious(*c, actual(&s, *c).unwrap()).unwrap();
                s.edit(c.chunk, c.xyz, next).unwrap();
            }
        }
        for m in marks.iter().filter(|m| m.kind != Kind::Earth) {
            g.open_loot_chest(cell(&site, grid, m.at));
        }
        let xp = g.progress.xp;
        fly(&mut g, &s, 2);
        let dig = g.dig().unwrap();
        assert!(dig.done);
        assert_eq!((dig.recovered(), dig.left()), (marks.len() - 1, 0));
        assert_eq!(g.progress.xp, xp + dig.worth());
        assert!(g.progress.memory.chronicle.last().unwrap().text.contains("Sítio documentado"));
        fly(&mut g, &s, 3);
        assert_eq!(g.progress.xp, xp + g.dig().unwrap().worth(), "paid once");
        let back: crate::progression::Progress = ron::from_str(&ron::to_string(&g.progress).unwrap()).unwrap();
        assert_eq!(back.memory.digs, g.progress.memory.digs);
        assert!(back.memory.digs.iter().all(Dig::valid));
    }

    #[test]
    fn an_empty_battery_or_a_recall_keeps_the_lines_already_read() {
        let (mut g, s) = at_a_ruin(3);
        g.order_survey();
        fly(&mut g, &s, 40);
        let rows = g.dig().unwrap().rows;
        assert!(rows > 0 && !g.dig().unwrap().scanned());
        g.drone.battery = 0.01;
        fly(&mut g, &s, 2);
        assert!(!g.survey.flying && !g.drone.out && g.dig().unwrap().rows >= rows);
        g.drone.battery = 100.0;
        g.order_survey();
        assert!(g.survey.flying && g.dig().unwrap().rows >= rows);
        // Walking away ends the flight as well.
        let up = g.astronaut.normalize();
        g.astronaut += up.any_orthonormal_vector() * 300.0;
        fly(&mut g, &s, 2);
        assert!(!g.survey.flying && g.survey.here.is_none() && g.progress.memory.digs.len() == 1);
    }

    #[test]
    fn it_waits_over_ground_that_is_not_loaded() {
        let (mut g, mut s) = at_a_ruin(4);
        let chunks = std::mem::take(&mut s.chunks);
        g.order_survey();
        fly(&mut g, &s, 300);
        assert!(g.survey.waiting && g.survey.flying && !g.dig().unwrap().scanned());
        s.chunks = chunks;
        fly(&mut g, &s, 300);
        assert!(g.dig().unwrap().scanned() && g.dig().unwrap().marks.len() == truth(&g, &s).len());
    }
}
