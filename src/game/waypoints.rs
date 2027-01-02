//! Personal marks: dropped at the astronaut's feet or on the map, shown on the
//! compass, the maps and the list. Positions live in `Game::waypoints`, as
//! every save since the first has them; names, types and authors live beside
//! them in `Game::mark_notes`, so an older game still opens the marks.
use super::*;

/// Marks kept per planet.
pub const MAX_WAYPOINTS: usize = 24;
const NAME_LEN: usize = 32;
/// Two marks closer than this are the same one.
const SAME_M: f64 = 4.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MarkKind {
    #[default]
    Place,
    Base,
    Resource,
    Danger,
    Water,
    Entrance,
    Study,
}

impl MarkKind {
    pub const ALL: [Self; 7] = [Self::Place, Self::Base, Self::Resource, Self::Danger, Self::Water, Self::Entrance, Self::Study];

    pub fn label(self) -> &'static str {
        match self {
            Self::Place => "Lugar",
            Self::Base => "Base",
            Self::Resource => "Recurso",
            Self::Danger => "Perigo",
            Self::Water => "Água",
            Self::Entrance => "Entrada",
            Self::Study => "Pesquisa",
        }
    }

    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::Place => [120, 200, 255],
            Self::Base => [255, 214, 120],
            Self::Resource => [150, 230, 150],
            Self::Danger => [255, 130, 110],
            Self::Water => [110, 160, 255],
            Self::Entrance => [214, 170, 255],
            Self::Study => [120, 235, 215],
        }
    }
}

/// What is known of one mark besides its place.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MarkNote {
    pub planet: u64,
    pub at: [f64; 3],
    pub name: String,
    #[serde(default)]
    pub kind: MarkKind,
    /// The friend who sent it; empty for the player's own.
    #[serde(default)]
    pub from: String,
}

impl MarkNote {
    pub fn valid(&self) -> bool {
        self.name.len() <= NAME_LEN * 4 && self.from.len() < 256 && self.at.iter().all(|v| v.is_finite()) && DVec3::from(self.at).length_squared() > 1.0
    }
}

/// A mark ready to be shown.
#[derive(Clone, Debug)]
pub struct Mark {
    /// 1-based number on this planet.
    pub n: usize,
    pub at: DVec3,
    pub name: String,
    pub kind: MarkKind,
    pub from: String,
}

impl Mark {
    /// "3 Mina" or "3 Lugar": never only a colour.
    pub fn title(&self) -> String {
        format!("{} {}", self.n, if self.name.is_empty() { self.kind.label() } else { &self.name })
    }
}

impl Game {
    /// P drops a mark here, or takes away the one under the feet; Shift+P
    /// clears this planet's.
    pub fn drop_waypoint(&mut self, clear: bool) {
        let seed = self.planet.seed;
        if clear {
            self.waypoints.retain(|(s, _)| *s != seed);
            self.mark_notes.retain(|n| n.planet != seed);
            self.chat.print("Marcadores deste planeta apagados.".to_owned());
            return;
        }
        if self.mode != Mode::Foot {
            self.chat.print("Marcadores só podem ser postos a pé.".to_owned());
            return;
        }
        let here = self.astronaut;
        if let Some(at) = self.waypoints.iter().find(|(s, p)| *s == seed && DVec3::from_array(*p).distance(here) < SAME_M).map(|w| w.1) {
            self.forget_mark(DVec3::from(at));
            self.chat.print("Marcador removido.".to_owned());
            return;
        }
        if !self.mark_waypoint(here) {
            self.chat.print(format!("Já são {MAX_WAYPOINTS} marcadores neste planeta. Apague um no mapa (M)."));
            return;
        }
        let n = self.planet_waypoints().count();
        self.chat.print(format!("Marcador {n} gravado. Dê nome e tipo no mapa (M); P perto dele remove."));
        self.sounds.push(crate::audio::Sfx::Confirm);
    }

    /// Adds a mark on this planet. False when there is no room: a mark of the
    /// player is never thrown away for a new one.
    pub fn mark_waypoint(&mut self, at: DVec3) -> bool {
        self.mark_as(at, "", MarkKind::Place, "")
    }

    pub(crate) fn mark_as(&mut self, at: DVec3, name: &str, kind: MarkKind, from: &str) -> bool {
        let planet = self.planet.seed;
        let known = self.planet_waypoints().any(|(_, p)| p.distance(at) < SAME_M);
        if !known {
            if self.planet_waypoints().count() >= MAX_WAYPOINTS {
                return false;
            }
            self.waypoints.push((planet, at.to_array()));
        }
        let at = if known { self.planet_waypoints().map(|w| w.1).find(|p| p.distance(at) < SAME_M).unwrap_or(at) } else { at };
        if !(name.is_empty() && kind == MarkKind::Place && from.is_empty()) {
            self.note_mark(at, name, kind, from);
        }
        true
    }

    /// Names a mark and gives it a type.
    pub fn note_mark(&mut self, at: DVec3, name: &str, kind: MarkKind, from: &str) {
        let (planet, key) = (self.planet.seed, at.to_array());
        self.mark_notes.retain(|n| n.planet != planet || n.at != key);
        self.mark_notes.push(MarkNote { planet, at: key, name: name.chars().filter(|c| !c.is_control()).take(NAME_LEN).collect(), kind, from: from.to_owned() });
    }

    pub fn forget_mark(&mut self, at: DVec3) {
        let (planet, key) = (self.planet.seed, at.to_array());
        self.waypoints.retain(|w| *w != (planet, key));
        self.mark_notes.retain(|n| n.planet != planet || n.at != key);
    }

    /// Drops what no longer has a place and what cannot be true (used on load).
    pub(crate) fn tidy_marks(&mut self) {
        // Saves of the expedition branch kept names and kinds in two lists.
        let gear = &mut self.progress.gear;
        let (names, kinds) = (std::mem::take(&mut gear.marks), std::mem::take(&mut gear.mark_kinds));
        for (planet, at) in names.iter().map(|m| (m.0, m.1)).chain(kinds.iter().map(|m| (m.0, m.1))) {
            if self.mark_notes.iter().any(|n| (n.planet, n.at) == (planet, at)) {
                continue;
            }
            let name = names.iter().find(|m| (m.0, m.1) == (planet, at)).map_or(String::new(), |m| m.2.clone());
            let kind = match kinds.iter().find(|m| (m.0, m.1) == (planet, at)).map_or(0, |m| m.2) {
                1 => MarkKind::Resource,
                2 => MarkKind::Danger,
                3 => MarkKind::Base,
                4 => MarkKind::Entrance,
                5 => MarkKind::Study,
                _ => MarkKind::Place,
            };
            self.mark_notes.push(MarkNote { planet, at, name, kind, from: String::new() });
        }
        let mut count = std::collections::HashMap::new();
        self.waypoints.retain(|(s, p)| {
            let n = count.entry(*s).or_insert(0);
            *n += 1;
            *n <= MAX_WAYPOINTS && p.iter().all(|v| v.is_finite())
        });
        let places = &self.waypoints;
        self.mark_notes.retain(|n| n.valid() && places.contains(&(n.planet, n.at)));
    }

    /// This planet's waypoints with their 1-based labels.
    pub fn planet_waypoints(&self) -> impl Iterator<Item = (usize, DVec3)> + '_ {
        let seed = self.planet.seed;
        self.waypoints.iter().filter(move |(s, _)| *s == seed).enumerate().map(|(i, (_, p))| (i + 1, DVec3::from_array(*p)))
    }

    /// The same with names and types.
    pub fn marks(&self) -> Vec<Mark> {
        let seed = self.planet.seed;
        self.planet_waypoints()
            .map(|(n, at)| {
                let note = self.mark_notes.iter().find(|m| m.planet == seed && m.at == at.to_array());
                Mark {
                    n,
                    at,
                    name: note.map_or(String::new(), |m| m.name.clone()),
                    kind: note.map_or(MarkKind::Place, |m| m.kind),
                    from: note.map_or(String::new(), |m| m.from.clone()),
                }
            })
            .collect()
    }

    /// Hands a copy of a mark to everybody in the session.
    pub fn share_mark(&mut self, mark: &Mark) {
        if !self.party.on || self.party.peers.is_empty() {
            self.chat.print("Não há ninguém na sessão para receber o marcador.");
            return;
        }
        let note = MarkNote { planet: self.planet.seed, at: mark.at.to_array(), name: mark.name.clone(), kind: mark.kind, from: String::new() };
        self.party.deeds.push((crate::net::proto::ALL, crate::net::proto::Deed::Mark(note)));
        self.chat.print(format!("Marcador \"{}\" enviado aos amigos.", mark.title()));
    }

    /// A friend sent a mark: kept as a copy, never over one of the player's.
    pub(crate) fn receive_mark(&mut self, by: &str, note: &MarkNote) {
        if note.planet != self.planet.seed {
            self.chat.print(format!("{by} marcou um lugar em outro planeta."));
            return;
        }
        let at = DVec3::from(note.at);
        let shown = if note.name.is_empty() { note.kind.label() } else { &note.name };
        let line = if self.planet_waypoints().any(|(_, p)| p.distance(at) < SAME_M) {
            format!("{by} mostrou \"{shown}\", que você já tem marcado.")
        } else if self.mark_as(at, &note.name, note.kind, by) {
            format!("{by} marcou \"{shown}\" no seu mapa.")
        } else {
            format!("{by} quis marcar \"{shown}\", mas seus {MAX_WAYPOINTS} marcadores estão cheios.")
        };
        self.chat.print(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Game {
        let mut g = Game::new(crate::universe::planet::Planet::generate(72, 0), 17);
        g.mode = Mode::Foot;
        g
    }

    #[test]
    fn names_from_the_expedition_branch_are_kept() {
        let mut g = game();
        let (planet, at) = (g.planet.seed, g.astronaut);
        g.mark_waypoint(at);
        g.progress.gear.marks.push((planet, at.to_array(), "mina de ferro".into()));
        g.progress.gear.mark_kinds.push((planet, at.to_array(), 1));
        g.tidy_marks();
        g.tidy_marks();
        assert_eq!((g.mark_notes.len(), g.marks()[0].name.as_str(), g.marks()[0].kind), (1, "mina de ferro", MarkKind::Resource));
        assert!(g.progress.gear.marks.is_empty() && g.progress.gear.mark_kinds.is_empty());
    }

    #[test]
    fn a_full_map_refuses_instead_of_losing_an_old_mark() {
        let mut g = game();
        let side = g.astronaut.normalize().any_orthonormal_vector();
        let first = g.astronaut;
        for i in 0..MAX_WAYPOINTS {
            assert!(g.mark_waypoint(first + side * (i as f64 * 20.0)));
        }
        assert!(!g.mark_waypoint(first - side * 50.0));
        assert_eq!(g.planet_waypoints().next().unwrap().1, first);
    }

    #[test]
    fn names_and_types_survive_the_save_and_old_saves_open_without_them() {
        let mut g = game();
        crate::rendering::window::dock_mothership(&mut g);
        let at = g.astronaut;
        assert!(g.mark_as(at, "Mina do norte", MarkKind::Resource, ""));
        // Marks of many planets were cut to nine in all by the old loader.
        for planet in 1..30 {
            g.waypoints.push((planet, [1.0, 2.0, 3.0]));
        }
        let save = crate::mothership_store::snapshot(&g).unwrap();
        let text = ron::to_string(&save).unwrap();
        let mut back = game();
        crate::mothership_store::apply_carried(&mut back, &ron::from_str(&text).unwrap());
        assert_eq!(back.waypoints.len(), 30);
        let mark = &back.marks()[0];
        assert_eq!((mark.title().as_str(), mark.kind), ("1 Mina do norte", MarkKind::Resource));
        // The same save without the new field, as an older game wrote it.
        let i = text.find("mark_notes:[").unwrap();
        let end = i + text[i..].find("],").unwrap() + 2;
        let old = format!("{}{}", &text[..i], &text[end..]);
        let mut back = game();
        crate::mothership_store::apply_carried(&mut back, &ron::from_str(&old).unwrap());
        assert_eq!(back.marks()[0].title(), "1 Lugar");
    }

    #[test]
    fn a_friends_mark_is_a_copy_and_never_replaces_mine() {
        let mut g = game();
        let at = g.astronaut;
        g.mark_as(at, "Casa", MarkKind::Base, "");
        let note = |at: DVec3| MarkNote { planet: g.planet.seed, at: at.to_array(), name: "Perigo aqui".into(), kind: MarkKind::Danger, from: String::new() };
        let (same, other) = (note(at), note(at + DVec3::Y * 90.0));
        g.receive_mark("Ana", &same);
        assert_eq!(g.marks()[0].name, "Casa");
        g.receive_mark("Ana", &other);
        let mark = &g.marks()[1];
        assert_eq!((mark.name.as_str(), mark.from.as_str()), ("Perigo aqui", "Ana"));
        g.forget_mark(mark.at);
        assert_eq!((g.marks().len(), g.mark_notes.len()), (1, 1));
    }
}
