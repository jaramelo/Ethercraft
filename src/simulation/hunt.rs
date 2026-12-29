//! Food chain between wild land animals. Every step they share one board of
//! who is where; each eater scores what it could do and takes the best.
use crate::universe::species::{BodyPlan, Diet, FaunaSpecies};
use glam::DVec3;

/// Seconds a full stomach lasts; hunting starts below 60%.
pub const FULL_S: f64 = 120.0;
/// A carcass nobody finishes is gone after this.
pub const ROT_S: f64 = 180.0;
const SMELL_M: f64 = 45.0;
const SIGHT_M: f64 = 30.0;
const PACK_M: f64 = 45.0;
/// Calm prey notices a hunter this close; once running it minds them farther.
const NOTICE_M: f64 = 6.5;
const CHASED_M: f64 = 15.0;
/// Above this the prey is no longer grazing, m/s.
const RUNS: f64 = 3.0;
/// Seconds of hard running before a hunter lets go.
pub const GIVE_UP_S: f64 = 9.0;
/// Rivals at a carcass keep this far from the one that owns it.
const RING_M: f64 = 5.0;

/// One animal as the others see it.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub id: u64,
    pub species: u64,
    pub body: BodyPlan,
    pub size: f64,
    pub at: DVec3,
    /// Metres per second along the ground.
    pub velocity: DVec3,
    /// Bites left on it; above zero only for a carcass.
    pub meat: f64,
    pub dead: bool,
    pub eater: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Roam,
    /// Creep closer, still unseen.
    Stalk(DVec3, f64),
    Chase { prey: usize, goal: DVec3, pace: f64 },
    Feed(usize),
    /// Wait around a stronger animal's meal, or be driven off it.
    Yield(DVec3),
    /// Its own meal, but a rival came too close: face it.
    Guard(DVec3),
}

pub fn eats_meat(species: &FaunaSpecies) -> bool {
    species.body == BodyPlan::Predator || matches!(species.diet, Diet::Carnivore | Diet::Detritivore)
}

pub fn hunts(species: &FaunaSpecies) -> bool {
    species.body == BodyPlan::Predator || species.diet == Diet::Carnivore
}

/// Bites a body yields.
pub fn meat_of(size: f64) -> f64 {
    (size * 24.0).clamp(8.0, 60.0)
}

/// Running tires: full speed for six seconds, half after twelve.
pub fn stamina(effort: f64) -> f64 {
    1.0 - ((effort - 6.0) / 6.0).clamp(0.0, 1.0) * 0.5
}

fn mates<'a>(me: &'a Seen, board: &'a [Seen]) -> impl Iterator<Item = &'a Seen> {
    board.iter().filter(move |o| !o.dead && o.species == me.species && o.at.distance(me.at) < PACK_M)
}

/// Weight in a dispute: size, and friends close to the meal.
fn might(who: &Seen, board: &[Seen], meal: DVec3) -> f64 {
    who.size * board.iter().filter(|o| !o.dead && o.species == who.species && o.at.distance(meal) < 9.0).count().max(1) as f64
}

/// Where this member of the pack goes. The first creeps up from behind while
/// the others walk round to both far sides; then all of them close in.
fn flank(me: &Seen, prey: &Seen, board: &[Seen], up: DVec3, running: bool) -> (DVec3, f64) {
    let gap = me.at.distance(prey.at);
    let mut pack: Vec<&Seen> = mates(me, board).collect();
    pack.sort_unstable_by_key(|o| o.id);
    let rank = pack.iter().position(|o| o.id == me.id).unwrap_or(0);
    let lead = prey.at + prey.velocity * (gap / 9.0).min(1.0);
    if running && (rank == 0 || gap < 4.0) {
        return (lead, 2.5);
    }
    if rank == 0 {
        // Slow while the others are still on their way.
        return (prey.at, if pack.len() > 1 { 0.45 } else { 0.8 });
    }
    let past = prey.at - pack[0].at;
    let past = (past - up * past.dot(up)).normalize_or(up.any_orthonormal_vector());
    let side = up.cross(past) * if rank % 2 == 1 { 1.0 } else { -1.0 };
    if running {
        return (lead + side * (gap * 0.4).min(5.0), 2.5);
    }
    // Round it, never past its nose.
    let behind = (me.at - prey.at).dot(past) < 0.0 && (me.at - prey.at).dot(side) < NOTICE_M;
    (prey.at + if behind { side * 12.0 } else { side * 6.5 + past * 8.0 }, 1.35)
}

/// `full` = seconds of satiety left. `me` indexes the board.
pub fn choose(me: usize, full: f64, hunter: bool, board: &[Seen], up: DVec3) -> Act {
    let own = &board[me];
    let hunger = 1.0 - (full / FULL_S).clamp(0.0, 1.0);
    let mut best = (0.4, Act::Roam);
    let mut offer = |score: f64, act: Act| if score > best.0 { best = (score, act) };
    for (i, o) in board.iter().enumerate().filter(|(i, o)| *i != me && o.dead && o.meat > 0.0) {
        let gap = o.at.distance(own.at);
        // Meat already on the ground is worth more than a chase.
        let score = hunger.max(if gap < RING_M { 0.5 } else { 0.0 }) * 1.4 * (1.0 - gap / SMELL_M);
        // The strongest eater at the meal owns it; equals settle by id.
        let force = might(own, board, o.at);
        let rivals = board.iter().filter(|r| !r.dead && r.eater && r.species != own.species && r.at.distance(o.at) < RING_M + 3.0);
        let owner = rivals.map(|r| (r, might(r, board, o.at)))
            .max_by(|a, b| a.1.total_cmp(&b.1).then(a.0.id.cmp(&b.0.id)));
        match owner {
            Some((r, f)) if gap < RING_M + 3.0 && (f, r.id) > (force, own.id) => {
                let out = (own.at - o.at).normalize_or(up.any_orthonormal_vector());
                // Circles the meal instead of standing still.
                offer(score.max(0.45), Act::Yield(o.at + (out + up.cross(out) * 0.35).normalize() * RING_M));
            }
            Some((r, _)) if gap < 3.0 && r.at.distance(own.at) < RING_M * 0.8 => offer(score * 1.1, Act::Guard(r.at)),
            _ => offer(score, Act::Feed(i)),
        }
    }
    if hunter && hunger > 0.4 {
        let pack = mates(own, board).count() as f64;
        for (i, o) in board.iter().enumerate().filter(|(_, o)| !o.dead && o.species != own.species && matches!(o.body, BodyPlan::Hopper | BodyPlan::Grazer)) {
            let gap = o.at.distance(own.at);
            // One takes what is smaller than itself; a pack, larger prey.
            let ease = own.size * (0.6 + 0.6 * pack) / o.size.max(0.1);
            if gap > SIGHT_M || ease < 1.0 {
                continue;
            }
            let score = hunger * (1.0 - gap / SIGHT_M * 0.5) * ease.min(1.5);
            let running = gap < NOTICE_M || o.velocity.length() > RUNS;
            let (goal, pace) = flank(own, o, board, up, running);
            let act = if running { Act::Chase { prey: i, goal, pace } } else { Act::Stalk(goal, pace) };
            offer(score, act);
        }
    }
    best.1
}

/// Where prey runs: away from every hunter near it, the closest most.
pub fn flee(me: &Seen, hunters: impl Iterator<Item = DVec3>) -> Option<DVec3> {
    let reach = if me.velocity.length() > RUNS { CHASED_M } else { NOTICE_M };
    let mut out = DVec3::ZERO;
    for at in hunters {
        let gap = me.at - at;
        let d = gap.length();
        if d < reach {
            out += gap / d.max(0.5).powi(2);
        }
    }
    (out != DVec3::ZERO).then(|| out.normalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    const UP: DVec3 = DVec3::Y;

    fn seen(id: u64, species: u64, body: BodyPlan, size: f64, x: f64, z: f64) -> Seen {
        Seen { id, species, body, size, at: DVec3::new(x, 0.0, z), velocity: DVec3::ZERO, meat: 0.0, dead: false, eater: body == BodyPlan::Predator }
    }

    /// Runs hunters 1.. after prey 0 on open ground; seconds until the bite.
    fn hunt(pack: usize, start: f64) -> Option<f64> {
        let mut board = vec![seen(100, 9, BodyPlan::Hopper, 0.5, 0.0, 0.0)];
        board.extend((0..pack).map(|i| seen(i as u64, 1, BodyPlan::Predator, 0.9, 20.0, start + i as f64 * 5.0)));
        let mut effort = vec![0.0; board.len()];
        let dt = 0.05;
        for step in 0..600 {
            let old = board.clone();
            for i in 0..board.len() {
                let (goal, pace) = if i == 0 {
                    match flee(&old[0], old[1..].iter().map(|h| h.at)) {
                        Some(way) => (old[0].at + way * 10.0, 2.3),
                        None => (old[0].at, 0.0),
                    }
                } else {
                    match choose(i, 0.0, true, &old, UP) {
                        Act::Stalk(goal, pace) => (goal, pace),
                        Act::Chase { goal, pace, .. } => (goal, pace),
                        // Out of sight for now.
                        _ => (old[i].at, 0.0),
                    }
                };
                effort[i] = f64::max(effort[i] + if pace > 1.5 { dt } else { -dt }, 0.0);
                let wish = (goal - old[i].at).clamp_length_max(1.0) * if i == 0 { 3.3 } else { 3.0 } * pace * stamina(effort[i]);
                // Bodies have weight: the course bends, it does not snap.
                board[i].velocity += (wish - old[i].velocity) * 0.2;
                let moved = board[i].velocity * dt;
                board[i].at += moved;
                if i > 0 && board[i].at.distance(board[0].at) < 1.6 {
                    return Some(f64::from(step) * dt);
                }
            }
            if effort[1..].iter().all(|e| *e > GIVE_UP_S) {
                return None;
            }
        }
        None
    }

    #[test]
    fn a_pack_cuts_prey_off_that_outruns_a_lone_hunter() {
        let caught = |pack| (0..12).filter(|i| hunt(pack, f64::from(*i) - 6.0).is_some()).count();
        let (alone, together) = (caught(1), caught(3));
        assert!(together > alone + 3 && together >= 8, "alone {alone}, pack {together}");
    }

    #[test]
    fn the_stronger_eats_and_the_weaker_waits_in_a_ring() {
        let mut meal = seen(50, 9, BodyPlan::Hopper, 0.5, 0.0, 0.0);
        (meal.dead, meal.meat) = (true, 5.0);
        let big = seen(1, 1, BodyPlan::Predator, 1.6, 1.0, 0.0);
        let small = seen(2, 2, BodyPlan::Predator, 0.8, 3.0, 0.0);
        let board = [meal, big, small];
        assert!(matches!(choose(1, 20.0, true, &board, UP), Act::Guard(_)), "a rival at 2 m is faced");
        let Act::Yield(ring) = choose(2, 20.0, true, &board, UP) else { panic!("the small one must give way") };
        assert!((ring.length() - RING_M).abs() < 1e-9);
        // Three small ones together outweigh the big one.
        let gang = [meal, big, small, seen(3, 2, BodyPlan::Predator, 0.8, 4.0, 1.0), seen(4, 2, BodyPlan::Predator, 0.8, 4.0, -1.0)];
        assert!(matches!(choose(1, 20.0, true, &gang, UP), Act::Yield(_)));
        assert!(matches!(choose(2, 20.0, true, &gang, UP), Act::Feed(0) | Act::Guard(_)));
        // Alone with it: it just eats, and a full one leaves far meat alone.
        assert_eq!(choose(1, 20.0, true, &[meal, big], UP), Act::Feed(0));
        let mut far = meal;
        far.at.x = 30.0;
        assert_eq!(choose(1, FULL_S, true, &[far, big], UP), Act::Roam);
    }

    #[test]
    fn a_lone_hunter_leaves_prey_too_big_for_it() {
        let deer = seen(7, 9, BodyPlan::Grazer, 1.6, 5.0, 0.0);
        let one = [deer, seen(1, 1, BodyPlan::Predator, 0.9, 0.0, 0.0)];
        assert_eq!(choose(1, 0.0, true, &one, UP), Act::Roam);
        let three = [deer, one[1], seen(2, 1, BodyPlan::Predator, 0.9, 2.0, 0.0), seen(3, 1, BodyPlan::Predator, 0.9, -2.0, 0.0)];
        assert!(matches!(choose(1, 0.0, true, &three, UP), Act::Chase { prey: 0, .. }));
    }
}
