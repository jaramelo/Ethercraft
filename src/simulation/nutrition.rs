//! Survival pacing in real seconds. Idle ~67 min, walking ~33 min and
//! sprinting ~17 min per full food bar, before perks and healing costs.
#[allow(clippy::too_many_arguments)]
/// Food level from which lost health slowly comes back.
pub const REGEN_HUNGER: f64 = 60.0;

pub fn tick(
    hunger: &mut f64,
    health: &mut f64,
    dt: f64,
    moving: bool,
    sprint: bool,
    aboard: bool,
    metabolism: f64,
    hurt: bool,
) {
    if !dt.is_finite() || dt <= 0.0 {
        return;
    }
    let rate = if sprint && moving {
        0.10
    } else if moving {
        0.05
    } else {
        0.025
    };
    *hunger = (*hunger
        + if aboard {
            2.0 * dt
        } else {
            -rate * metabolism * dt
        })
    .clamp(0.0, 100.0);
    if *hunger <= 0.0 {
        *health = (*health - 0.15 * dt).max(0.0);
    } else if *hunger >= REGEN_HUNGER && *health > 0.0 && *health < 100.0 && !hurt {
        let healed = (0.18 * dt).min(100.0 - *health);
        *health += healed;
        *hunger = (*hunger - healed).max(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thirty_minute_walk_requires_food_but_idle_does_not_starve() {
        let run = |moving, sprint| {
            let (mut food, mut hp) = (100.0, 100.0);
            for _ in 0..1800 {
                tick(&mut food, &mut hp, 1.0, moving, sprint, false, 1.0, false);
            }
            (food, hp)
        };
        let idle = run(false, false);
        let walk = run(true, false);
        let sprint = run(true, true);
        assert!(idle.0 > 50.0 && walk.0 < 15.0);
        assert_eq!(walk.1, 100.0);
        assert!(sprint.0 == 0.0 && sprint.1 < 100.0);
    }
    #[test]
    fn healing_costs_food_and_pauses_when_hurt() {
        let (mut food, mut hp) = (100.0, 50.0);
        tick(&mut food, &mut hp, 10.0, false, false, false, 1.0, true);
        assert_eq!(hp, 50.0);
        let before = food;
        tick(&mut food, &mut hp, 10.0, false, false, false, 1.0, false);
        assert!(hp > 50.0 && food < before - 1.0);
    }
}
