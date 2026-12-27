//! Names checked against dated catalogues of life on Earth: every phylum of
//! the Catalogue of Life and of GTDB, and the genera the fauna and flora use.
//! The table is `assets/taxa/registry.tsv`; sources disagree, so each row says
//! whose opinion it is.

#[cfg(test)]
pub const SOURCES: [(&str, &str); 2] = [
    ("COL", "Catalogue of Life Base Release 2026 (4/12/2026), doi 10.48580/dgzzv, CC BY 4.0"),
    ("GTDB", "Genome Taxonomy Database, API 2.28.1, consultada em 27/12/2026, CC BY-SA 4.0"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub rank: &'static str,
    pub name: &'static str,
    /// `accepted`, `synonym` or `ambiguous`.
    pub status: &'static str,
    /// Taxon above; for a synonym or ambiguous phylum, the accepted name.
    pub parent: &'static str,
    pub source: &'static str,
    pub id: &'static str,
}

pub fn entries() -> &'static [Entry] {
    static ALL: std::sync::OnceLock<Vec<Entry>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        include_str!("../../assets/taxa/registry.tsv")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let f: Vec<_> = l.split('\t').collect();
                let [rank, name, status, parent, source, id] = f[..] else { return None };
                Some(Entry { rank, name, status, parent, source, id })
            })
            .collect()
    })
}

pub fn genus(name: &str) -> Option<&'static Entry> {
    entries().iter().find(|e| e.rank == "genus" && e.name == name)
}

/// "COL 6PP3" for a genus on record; None for the lineages the game made up.
pub fn citation(name: &str) -> Option<String> {
    genus(name).map(|e| format!("{} {}{}", e.source, e.id, if e.status == "accepted" { "" } else { " (sinônimo)" }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_table_is_whole_and_agrees_with_itself() {
        let all = entries();
        let lines = include_str!("../../assets/taxa/registry.tsv").lines().filter(|l| !l.starts_with('#')).count();
        assert_eq!(all.len(), lines, "a malformed row was dropped");
        let ids: HashSet<_> = all.iter().map(|e| (e.source, e.id)).collect();
        assert_eq!(ids.len(), all.len());
        let phyla = |source| all.iter().filter(move |e| e.rank == "phylum" && e.source == source);
        assert_eq!((phyla("COL").count(), phyla("GTDB").count()), (173, 197));
        for e in all {
            assert!(SOURCES.iter().any(|s| s.0 == e.source) && matches!(e.status, "accepted" | "synonym" | "ambiguous"), "{e:?}");
            if e.rank == "phylum" && e.status != "accepted" {
                assert!(phyla("COL").any(|p| p.name == e.parent && p.status == "accepted"), "{e:?}");
            }
        }
    }

    #[test]
    fn every_earth_lineage_in_the_game_is_on_record() {
        use crate::universe::wildlife::{BEASTS, GIANTS, HERBS};
        let taxa = BEASTS.iter().chain(GIANTS).map(|b| b.taxon).chain(HERBS.iter().map(|h| h.1));
        for t in taxa {
            let e = genus(t.genus).unwrap_or_else(|| panic!("{} is on no record", t.genus));
            assert_eq!(e.parent, t.family, "{}", t.genus);
            assert!(entries().iter().any(|p| p.rank == "phylum" && p.name == t.phylum && p.status == "accepted"), "{}", t.phylum);
        }
    }
}
