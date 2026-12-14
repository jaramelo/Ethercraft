//! What worldgen cannot read from a planet seed alone: its star and its
//! surface gravity. Star systems register their planets when generated; the
//! terrain and vegetation workers look them up by seed. A seed never
//! registered (tests, tools) gets `None` and keeps the original behaviour.
use super::star_system::StarKind;
use std::{
    collections::HashMap,
    sync::{OnceLock, RwLock},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Context {
    pub star: StarKind,
    /// Surface gravity in Earth g.
    pub gravity_g: f64,
}

fn table() -> &'static RwLock<HashMap<u64, Context>> {
    static TABLE: OnceLock<RwLock<HashMap<u64, Context>>> = OnceLock::new();
    TABLE.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn register(seed: u64, context: Context) {
    if let Ok(mut map) = table().write() {
        map.insert(seed, context);
    }
}

pub fn get(seed: u64) -> Option<Context> {
    table().read().ok().and_then(|map| map.get(&seed).copied())
}

/// Tree height multiplier from gravity. Water must be lifted to the crown
/// and the trunk must carry itself, so the ceiling scales roughly with
/// 1/√g: low-gravity moons grow taller forests, super-Earths shrubs.
pub fn tree_height_factor(gravity_g: f64) -> f64 {
    if !gravity_g.is_finite() || gravity_g <= 0.0 {
        return 1.0;
    }
    gravity_g.recip().sqrt().clamp(0.65, 1.45)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gravity_scales_trees_within_bounds_and_context_round_trips() {
        assert!((tree_height_factor(1.0) - 1.0).abs() < 1e-9);
        assert!(tree_height_factor(0.3) > 1.4 && tree_height_factor(0.3) <= 1.45);
        assert!(tree_height_factor(3.0) < 0.66);
        assert_eq!(tree_height_factor(f64::NAN), 1.0);
        let seed = 0xC0DE_0001;
        assert_eq!(get(seed), None);
        let ctx = Context { star: StarKind::RedDwarf, gravity_g: 0.5 };
        register(seed, ctx);
        assert_eq!(get(seed), Some(ctx));
    }
}
