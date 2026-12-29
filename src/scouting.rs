//! How Vesper looks for a way through a cave, how well she hears, and what
//! she remembers of a place. Knows nothing of the game.
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Cells looked at in one search, at most.
const MOST_CELLS: usize = 26_000;
/// Side of a remembered place, in samples, and the metres between two.
pub const SIDE: usize = 33;
pub const SPACING_M: f64 = 2.0;
pub const MAX_SCENES: usize = 48;
/// Within this of a scene it is the same place.
pub const SAME_PLACE_M: f64 = 30.0;

type Cell = [i32; 3];

/// A search through open air, a metre at a time, from one place outwards.
pub struct Search {
    from: DVec3,
    axes: [DVec3; 3],
    /// Metres of way to each cell, and the cell it was reached from.
    seen: HashMap<Cell, (u32, Cell)>,
    queue: std::collections::VecDeque<Cell>,
    range: u32,
    pub done: bool,
}

impl Search {
    /// `axes` are the steps between neighbour cells of the world grid.
    pub fn new(from: DVec3, axes: [DVec3; 3], range: f64) -> Self {
        Self { from, axes, seen: HashMap::from([([0; 3], (0, [0; 3]))]), queue: [[0; 3]].into(), range: range as u32, done: false }
    }

    fn at(&self, c: Cell) -> DVec3 {
        self.from + self.axes[0] * f64::from(c[0]) + self.axes[1] * f64::from(c[1]) + self.axes[2] * f64::from(c[2])
    }

    /// Looks at up to `cells` more; `open` tells where the body fits.
    pub fn step(&mut self, cells: usize, open: &impl Fn(DVec3) -> bool) {
        for _ in 0..cells {
            let Some(c) = self.queue.pop_front().filter(|_| self.seen.len() < MOST_CELLS) else {
                self.done = true;
                return;
            };
            let way = self.seen[&c].0 + 1;
            if way > self.range {
                continue;
            }
            for (axis, step) in [(0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)] {
                let mut next = c;
                next[axis] += step;
                if !self.seen.contains_key(&next) && open(self.at(next)) {
                    self.seen.insert(next, (way, c));
                    self.queue.push_back(next);
                }
            }
        }
    }

    #[cfg(test)]
    fn cells(&self) -> usize {
        self.seen.len()
    }

    /// The way to the farthest reachable place, the side `look` first, in
    /// straight stretches. Empty when there is nowhere to go.
    pub fn route(&self, look: DVec3, wall: &impl Fn(DVec3) -> Option<bool>) -> Vec<DVec3> {
        let worth = |c: &Cell, way: u32| f64::from(way) + 0.35 * (self.at(*c) - self.from).dot(look);
        let far = self.seen.iter().max_by(|a, b| worth(a.0, a.1 .0).total_cmp(&worth(b.0, b.1 .0)).then_with(|| a.0.cmp(b.0)));
        let Some((goal, (way, _))) = far.filter(|(_, (way, _))| *way >= 4) else { return Vec::new() };
        self.back(*goal, *way, wall)
    }

    /// Closest reached place that `wanted` accepts, and the metres to it.
    pub fn closest(&self, wanted: impl Fn(DVec3) -> bool) -> Option<(DVec3, u32)> {
        self.seen.iter().filter(|(c, _)| wanted(self.at(**c))).min_by_key(|(c, (way, _))| (*way, **c)).map(|(c, (way, _))| (self.at(*c), *way))
    }

    fn back(&self, goal: Cell, way: u32, wall: &impl Fn(DVec3) -> Option<bool>) -> Vec<DVec3> {
        let mut cells = Vec::with_capacity(way as usize + 1);
        let mut c = goal;
        while c != [0; 3] {
            cells.push(self.at(c));
            c = self.seen[&c].1;
        }
        cells.push(self.from);
        cells.reverse();
        // Corners only: a stretch ends where the next cell is out of sight.
        let mut out = vec![cells[0]];
        let mut i = 0;
        while i + 1 < cells.len() {
            let mut j = i + 1;
            while j + 1 < cells.len() && j - i < 16 && fits(cells[i], cells[j + 1], wall) {
                j += 1;
            }
            out.push(cells[j]);
            i = j;
        }
        out
    }
}

/// Room for her, and not only for a point, all the way between two places.
fn fits(from: DVec3, to: DVec3, wall: &impl Fn(DVec3) -> Option<bool>) -> bool {
    const HALF_M: f64 = 0.2;
    let (a, b) = (to - from).normalize_or(DVec3::Z).any_orthonormal_pair();
    let steps = (from.distance(to) / 0.4).ceil().max(1.0) as u32;
    (0..=steps).all(|i| {
        let p = from.lerp(to, f64::from(i) / f64::from(steps));
        [a, -a, b, -b].into_iter().all(|side| wall(p + side * HALF_M) == Some(false))
    })
}

/// How well she hears, 1 = perfectly, from everything that disturbs her:
/// each one is a name and the share of the sound that it drowns.
pub fn clarity(noises: &[(&str, f64)], trained: bool) -> f64 {
    let kept: f64 = noises.iter().map(|(_, k)| 1.0 - k * if trained { 0.5 } else { 1.0 }).product();
    kept.clamp(0.1, 1.0)
}

/// A place as she saw it: the ground from above, and who was there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub planet: u64,
    pub at: [f64; 3],
    /// World year.
    pub year: f64,
    pub name: String,
    /// Seen from under a roof.
    #[serde(default)]
    pub cave: bool,
    /// Block on top of each column, `SIDE` rows of `SIDE`; 0 = not seen.
    #[serde(with = "runs")]
    pub top: Vec<u16>,
    /// Its height against the middle, metres.
    #[serde(with = "runs")]
    pub height: Vec<i8>,
    /// Columns with leaves over them.
    pub trees: u16,
    /// Animals by kind, in hundredths of the usual number.
    pub animals: Vec<(String, u16)>,
    /// State of the land in a few words, when it is known.
    #[serde(default)]
    pub state: String,
    /// Notes of the room, Hz: the voice of a cave.
    #[serde(default)]
    pub notes: Option<[f64; 3]>,
}

/// Neighbours are mostly alike: each value once, with how many follow.
mod runs {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer, T: Serialize + PartialEq + Copy>(all: &[T], s: S) -> Result<S::Ok, S::Error> {
        all.chunk_by(|a, b| a == b).map(|c| (c[0], c.len() as u16)).collect::<Vec<_>>().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>, T: Deserialize<'de> + Copy>(d: D) -> Result<Vec<T>, D::Error> {
        let packed = Vec::<(T, u16)>::deserialize(d)?;
        // A broken file must not ask for a mountain of memory.
        let left = super::SIDE * super::SIDE;
        Ok(packed.into_iter().flat_map(|(v, n)| std::iter::repeat_n(v, n.into())).take(left).collect())
    }
}

/// What became of a place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub lines: Vec<String>,
    /// Columns that are not the same.
    pub cells: Vec<bool>,
}

impl Scene {
    pub fn valid(&self) -> bool {
        self.at.iter().all(|x| x.is_finite()) && self.year.is_finite() && self.top.len() == SIDE * SIDE && self.height.len() == SIDE * SIDE && self.animals.len() <= 64
    }

    pub fn place(&self) -> DVec3 {
        DVec3::from(self.at)
    }

    pub fn same_place(&self, planet: u64, at: DVec3, cave: bool) -> bool {
        self.planet == planet && self.cave == cave && self.place().distance(at) < SAME_PLACE_M
    }

    /// What is different in `now`, the most telling first.
    pub fn against(&self, now: &Self) -> Change {
        let known = |i: usize| self.top[i] != 0 && now.top[i] != 0;
        let moved = |i: usize| (i16::from(self.height[i]) - i16::from(now.height[i])).abs() > 1;
        let cells: Vec<bool> = (0..SIDE * SIDE).map(|i| known(i) && (self.top[i] != now.top[i] || moved(i))).collect();
        let mut lines = Vec::new();
        if !self.state.is_empty() && !now.state.is_empty() && self.state != now.state {
            lines.push(format!("era {} e hoje é {}", self.state, now.state));
        }
        let (was, is) = (self.trees, now.trees);
        if was.abs_diff(is) >= 8 && f64::from(was.abs_diff(is)) > 0.2 * f64::from(was.max(is)) {
            // Each column stands for a square of SPACING_M.
            let m2 = |n: u16| f64::from(n) * SPACING_M * SPACING_M;
            lines.push(format!("a copa das árvores {} de {:.0} para {:.0} m²", if is > was { "cresceu" } else { "diminuiu" }, m2(was), m2(is)));
        }
        let many = |s: &Self, name: &str| s.animals.iter().find(|a| a.0 == name).map_or(0, |a| a.1);
        let changed_kinds = |from: &Self, to: &Self| -> Vec<String> { from.animals.iter().filter(|a| a.1 >= 35 && many(to, &a.0) < 10).map(|a| a.0.clone()).collect() };
        let (gone, new) = (changed_kinds(self, now), changed_kinds(now, self));
        if !gone.is_empty() {
            lines.push(format!("não vejo mais {}", some(&gone)));
        }
        if !new.is_empty() {
            lines.push(format!("agora tem {}", some(&new)));
        }
        let rarer: Vec<String> = self.animals.iter().filter(|a| a.1 >= 60 && (10..a.1 / 2).contains(&many(now, &a.0))).map(|a| a.0.clone()).collect();
        if !rarer.is_empty() {
            lines.push(format!("ficou mais raro ver {}", some(&rarer)));
        }
        let changed = cells.iter().filter(|c| **c).count();
        if changed * 50 > cells.len() {
            let dug = (0..cells.len()).filter(|i| known(*i) && moved(*i)).count() * 50 > cells.len();
            lines.push(format!("{:.0}% do que se vê de cima mudou{}", 100.0 * changed as f64 / cells.len() as f64, if dug { ", até no relevo" } else { "" }));
        }
        if let (Some(a), Some(b)) = (self.notes, now.notes) {
            if (b[0] / a[0]).log2().abs() * 12.0 > 1.0 {
                lines.push(format!("a sala soa mais {}", if b[0] > a[0] { "aguda" } else { "grave" }));
            }
        }
        Change { lines, cells }
    }
}

pub fn some(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} e {two}"),
        [one, two, rest @ ..] => format!("{one}, {two} e mais {}", rest.len()),
    }
}

/// Keeps a new scene. Of each place stay the first one and the last two; over
/// the limit, the oldest of the places with more than one goes first.
pub fn remember(scenes: &mut Vec<Scene>, scene: Scene) {
    let here: Vec<usize> = (0..scenes.len()).filter(|i| scenes[*i].same_place(scene.planet, scene.place(), scene.cave)).collect();
    if here.len() >= 3 {
        scenes.remove(here[1]);
    }
    if scenes.len() >= MAX_SCENES {
        let twin = (0..scenes.len()).find(|i| (i + 1..scenes.len()).any(|j| scenes[*i].same_place(scenes[j].planet, scenes[j].place(), scenes[j].cave)));
        scenes.remove(twin.unwrap_or(0));
    }
    scenes.push(scene);
}

#[cfg(test)]
mod tests {
    use super::*;

    const AXES: [DVec3; 3] = [DVec3::X, DVec3::Y, DVec3::Z];

    /// A tunnel along x, 3 wide, that turns to y after 30 m.
    fn tunnel(p: DVec3) -> Option<bool> {
        let along = (-1.5..31.5).contains(&p.x) && p.y.abs() < 1.5;
        let turned = (28.5..31.5).contains(&p.x) && (-1.5..25.0).contains(&p.y);
        Some(!((along || turned) && p.z.abs() < 1.5))
    }

    fn search(range: f64) -> Search {
        let mut s = Search::new(DVec3::ZERO, AXES, range);
        while !s.done {
            s.step(500, &|p| tunnel(p) == Some(false));
        }
        s
    }

    #[test]
    fn she_finds_the_end_of_a_bent_tunnel_and_never_crosses_rock() {
        let route = search(80.0).route(DVec3::X, &tunnel);
        let end = *route.last().unwrap();
        assert!(route.len() >= 3 && end.y > 20.0 && end.x > 27.0, "{route:?}");
        for w in route.windows(2) {
            assert!(fits(w[0], w[1], &tunnel));
        }
        let short = *search(20.0).route(DVec3::X, &tunnel).last().unwrap();
        assert!(short.x > 15.0 && short.length() <= 21.0, "{short}");
        assert!(search(80.0).closest(|p| p.y > 10.0).unwrap().1 >= 38);
        let mut shut = Search::new(DVec3::ZERO, AXES, 80.0);
        shut.step(100, &|_| false);
        assert!(shut.done && shut.route(DVec3::X, &tunnel).is_empty());
    }

    #[test]
    fn a_huge_cave_does_not_cost_more_than_the_limit() {
        let mut s = Search::new(DVec3::ZERO, AXES, 1000.0);
        let mut steps = 0;
        while !s.done {
            s.step(1000, &|_| true);
            steps += 1;
        }
        assert!(s.cells() < MOST_CELLS + 10 && steps < 40);
    }

    #[test]
    fn noise_dulls_her_hearing_and_training_helps() {
        assert_eq!(clarity(&[], false), 1.0);
        let storm = [("tempestade", 0.5), ("mineração", 0.3)];
        assert!((clarity(&storm, false) - 0.35).abs() < 1e-9);
        assert!(clarity(&storm, true) > 0.6 && clarity(&[("tudo", 1.0)], false) == 0.1);
    }

    fn scene(year: f64, x: f64) -> Scene {
        Scene { planet: 1, at: [x, 0.0, 6.0e6], year, name: "Prado".into(), top: vec![28; SIDE * SIDE], height: vec![0; SIDE * SIDE], cave: false, trees: 4, animals: vec![("Lebre".into(), 90), ("Raposa".into(), 100)], state: "terra nua".into(), notes: None }
    }

    #[test]
    fn she_tells_what_the_years_changed() {
        let was = scene(0.0, 0.0);
        assert_eq!(was.against(&was).lines, Vec::<String>::new());
        let mut now = scene(30.0, 3.0);
        now.state = "capoeira".into();
        now.trees = 60;
        now.animals = vec![("Cervo".into(), 120), ("Raposa".into(), 30)];
        now.top[..200].fill(131);
        now.height[..20].fill(6);
        now.top[1000] = 0;
        let c = was.against(&now);
        let text = c.lines.join("; ");
        for wanted in ["era terra nua e hoje é capoeira", "cresceu de 16 para 240 m²", "não vejo mais Lebre", "agora tem Cervo", "mais raro ver Raposa", "18% do que se vê"] {
            assert!(text.contains(wanted), "{wanted}: {text}");
        }
        assert!(c.cells[0] && !c.cells[500] && !c.cells[1000], "what was not seen is not a change");
    }

    #[test]
    fn she_keeps_the_first_and_the_last_of_each_place() {
        let mut all = Vec::new();
        for y in 0..6 {
            remember(&mut all, scene(f64::from(y), 0.0));
        }
        assert_eq!(all.iter().map(|s| s.year).collect::<Vec<_>>(), [0.0, 4.0, 5.0]);
        for k in 1..100 {
            remember(&mut all, scene(10.0, f64::from(k) * 100.0));
        }
        assert_eq!(all.len(), MAX_SCENES);
        assert!(all.iter().all(Scene::valid));
        let text = ron::to_string(&all).unwrap();
        assert_eq!(ron::from_str::<Vec<Scene>>(&text).unwrap(), all);
        assert!(text.len() < 400 * all.len(), "{} bytes", text.len());
        let mut torn = scene(0.0, 0.0);
        torn.top.truncate(9);
        assert!(!ron::from_str::<Scene>(&ron::to_string(&torn).unwrap()).unwrap().valid());
    }
}
