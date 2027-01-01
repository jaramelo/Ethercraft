//! The other players, as the simulation sees them.
use super::{
    proto::{flag, Deed, Harm, PlayerId, Pose, HOST},
    track::Track,
};
use glam::DVec3;

/// Within this distance a group shares one keeper, who runs the creatures.
const JOIN_M: f64 = 64.0;
const PART_M: f64 = 90.0;
/// A flyer this near leaves eruptions and marks on the ground to others.
const SHARE_M: f64 = 1500.0;

#[derive(Clone, Debug)]
pub struct Peer {
    pub id: PlayerId,
    pub name: String,
    /// `None` until the first packet arrives.
    pub pose: Option<Pose>,
    pub track: Track,
    pub ship_track: Track,
    /// Where they are drawn.
    pub at: DVec3,
    pub ship: DVec3,
    /// Where the ship pointed when last flown; zero if nobody saw.
    pub ship_way: DVec3,
    pub walk_phase: f64,
    /// Eased 0..1: sprinting and swimming.
    pub sprint: f64,
    pub swim: f64,
}

/// Another player a creature can notice and hurt.
#[derive(Clone, Copy, Debug)]
pub struct Prey {
    pub id: PlayerId,
    /// Torso, like `Game::astronaut`.
    pub at: DVec3,
    pub look: DVec3,
    pub crouched: bool,
    pub vibration: f64,
    pub peaceful: bool,
    /// Its creatures are mine to run.
    pub mine: bool,
}

#[derive(Default)]
pub struct Party {
    pub on: bool,
    pub me: PlayerId,
    pub peers: Vec<Peer>,
    /// Blows and rewards for other players, sent at the end of the frame.
    pub deeds: Vec<(PlayerId, Deed)>,
    pub harm: Vec<(PlayerId, Harm)>,
    /// Chat lines to send, and who the host wants out.
    pub say: Vec<String>,
    pub kick: Option<String>,
    pub prey: Vec<Prey>,
    /// Everybody on foot on this planet and who runs what lives near them.
    planet: u64,
    /// What other players' creatures did to me, until the next step.
    pub wound: Harm,
    keepers: Vec<(PlayerId, DVec3, PlayerId)>,
    /// Off the ground, near somebody else who runs that place.
    passes: bool,
    fresh: u32,
}

impl Party {
    pub fn joined(me: PlayerId) -> Self {
        // A returning player gets the same `me`: starting anywhere keeps
        // the ids of the last visit from being handed out again.
        let start = u32::from_le_bytes(super::link::new_token()[..4].try_into().expect("4 of 8 bytes"));
        Self { on: true, me, fresh: start, ..Self::default() }
    }

    /// Ids that no other player hands out.
    pub fn fresh_id(&mut self) -> u64 {
        self.fresh = self.fresh.wrapping_add(1);
        u64::from(self.me) + 1 << 40 | u64::from(self.fresh)
    }

    pub fn peer(&self, id: PlayerId) -> Option<&Peer> {
        self.peers.iter().find(|p| p.id == id)
    }
    pub fn name(&self, id: PlayerId) -> &str {
        self.peer(id).map_or("alguém", |p| &p.name)
    }

    /// Recomputes who keeps what, from where I am and whether I walk there.
    pub fn arrange(&mut self, planet: u64, at: DVec3, walks: bool) {
        self.planet = planet;
        let mut all: Vec<(PlayerId, DVec3)> = walks.then_some((self.me, at)).into_iter().collect();
        self.passes = !walks && self.peers.iter().any(|p| {
            p.pose.is_some_and(|q| q.planet == planet && match q.mode {
                0 => p.at.distance(at) < SHARE_M,
                1 => p.id < self.me && p.ship.distance(at) < SHARE_M,
                _ => false,
            })
        });
        all.extend(self.peers.iter().filter_map(|p| p.pose.filter(|q| q.planet == planet && q.mode == 0).map(|_| (p.id, p.at))));
        all.sort_by_key(|p| p.0);
        let mut next: Vec<(PlayerId, DVec3, PlayerId)> = Vec::new();
        for (id, at) in all {
            let before = self.keepers.iter().find(|k| k.0 == id).map(|k| k.2);
            // The lowest id nearby leads; an old leader keeps its group a
            // little farther, so the border does not flicker.
            let lead = next.iter().find(|(lead, spot, own)| lead == own && at.distance(*spot) < if before == Some(*lead) { PART_M } else { JOIN_M });
            let lead = lead.map_or(id, |l| l.0);
            next.push((id, at, lead));
        }
        self.keepers = next;
        self.prey.clear();
        for peer in &self.peers {
            let (Some(pose), Some(k)) = (peer.pose, self.keepers.iter().find(|k| k.0 == peer.id)) else { continue };
            self.prey.push(Prey {
                id: peer.id,
                at: peer.at,
                look: look(&pose, peer.at),
                crouched: pose.flags & flag::CROUCHED != 0,
                vibration: f64::from(pose.vibration),
                peaceful: pose.flags & flag::PEACEFUL != 0 || pose.health <= 0.0,
                mine: k.2 == self.me,
            });
        }
    }

    /// Who runs a creature standing at `at`: the keeper of the nearest player.
    pub fn keeper(&self, at: DVec3) -> PlayerId {
        self.keepers.iter().min_by(|a, b| a.1.distance_squared(at).total_cmp(&b.1.distance_squared(at))).map_or(self.me, |k| k.2)
    }
    /// Who should take over a creature kept here, once they are clearly
    /// nearer than this group.
    pub fn heir(&self, at: DVec3) -> Option<PlayerId> {
        let near = |mine: bool| {
            let side = self.keepers.iter().filter(|k| (k.2 == self.me) == mine).map(|k| (k.1.distance(at), k.2));
            side.min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let (gap, heir) = near(false)?;
        near(true).map_or(true, |(own, _)| gap + 8.0 < own).then_some(heir)
    }
    /// As if somebody else led here.
    #[cfg(test)]
    pub fn as_guest(&mut self) {
        (self.keepers, self.passes) = (Vec::new(), true);
    }
    /// This player brings new creatures in, and is not a guest in the area of
    /// another.
    pub fn leads(&self) -> bool {
        self.keepers.iter().find(|k| k.0 == self.me).map_or(!self.passes, |k| k.2 == self.me)
    }
    /// Others close enough to see what I keep.
    pub fn watched(&self, planet: u64, at: DVec3) -> bool {
        self.peers.iter().any(|p| p.pose.is_some_and(|q| q.planet == planet && q.mode != 2) && p.at.distance(at) < 400.0)
    }

    /// Machines are run by one player: who has it open, else the first one
    /// on that planet, else the host.
    pub fn runs(&self, key: &crate::stations::StationKey, open: Option<&crate::stations::StationKey>) -> bool {
        if !self.on {
            return true;
        }
        if open == Some(key) || self.using(key).is_some() {
            return open == Some(key) && self.using(key).map_or(true, |id| self.me < id);
        }
        let there = self.peers.iter().filter(|p| p.pose.is_some_and(|q| q.planet == key.0)).map(|p| p.id);
        there.chain((self.planet == key.0).then_some(self.me)).min().unwrap_or(HOST) == self.me
    }
    /// Who else has this container open.
    pub fn using(&self, key: &crate::stations::StationKey) -> Option<PlayerId> {
        self.peers.iter().find(|p| p.pose.is_some_and(|q| q.open.as_ref() == Some(key))).map(|p| p.id)
    }

    pub fn hurt(&mut self, id: PlayerId, harm: Harm) {
        match self.harm.iter_mut().find(|h| h.0 == id) {
            Some(h) => h.1.add(&harm),
            None => self.harm.push((id, harm)),
        }
    }

}

/// View direction of a player, from the angles `Game::directions` uses.
pub fn look(pose: &Pose, at: DVec3) -> DVec3 {
    let (forward, up) = heading(at, pose.yaw);
    forward * pose.pitch.cos() + up * pose.pitch.sin()
}

/// Horizontal forward and up for a yaw at a place.
pub fn heading(at: DVec3, yaw: f64) -> (DVec3, DVec3) {
    let up = at.normalize_or(DVec3::X);
    let (east, north) = crate::game::surface_axes(up);
    (north * yaw.cos() + east * yaw.sin(), up)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(id: PlayerId, x: f64) -> Peer {
        let at = DVec3::new(1000.0, x, 0.0);
        Peer {
            id,
            name: format!("p{id}"),
            pose: Some(Pose { planet: 5, at, health: 1.0, ..Default::default() }),
            track: Track::new(id, at, 0.0),
            ship_track: Track::default(),
            ship_way: DVec3::ZERO,
            at,
            ship: DVec3::ZERO,
            walk_phase: 0.0,
            sprint: 0.0,
            swim: 0.0,
        }
    }

    #[test]
    fn every_machine_agrees_on_who_keeps_each_place() {
        let spots = [0.0, 50.0, 100.0, 400.0];
        let place = |x: f64| DVec3::new(1000.0, x, 0.0);
        for me in 0..4_u8 {
            let mut party = Party { on: true, me, ..Default::default() };
            party.peers = (0..4_u8).filter(|i| *i != me).map(|i| peer(i, spots[usize::from(i)])).collect();
            party.arrange(5, place(spots[usize::from(me)]), true);
            // 0 leads 1; 2 is too far from 0 and leads itself; so does 3.
            assert_eq!([0.0, 55.0, 95.0, 390.0].map(|x| party.keeper(place(x))), [0, 0, 2, 3]);
            assert_eq!(party.leads(), me != 1);
            let at = |planet: u64| (planet, crate::voxel::chunk::ChunkPos::new(0, 0, 0), [0; 3]);
            assert!(party.runs(&at(5), None) == (me == 0) && party.runs(&at(6), None) == (me == 0));
            assert!(party.runs(&at(5), Some(&at(5))), "whoever uses it");
            // The one who left is nobody's keeper any more.
            party.peers.retain(|p| p.id != 0);
            party.arrange(5, place(spots[usize::from(me)]), false);
            assert!(!party.leads(), "flying over somebody on foot");
            party.arrange(5, place(9000.0), false);
            assert!(party.leads(), "flying alone");
            party.arrange(5, place(spots[usize::from(me)]), true);
            if me != 0 {
                assert_eq!(party.keeper(place(0.0)), 1);
            }
        }
        let alone = Party::default();
        assert!(alone.leads() && alone.keeper(place(3.0)) == 0);
    }
}
