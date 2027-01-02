//! Per-mode locomotion: on foot, SSTO flight and mothership deck walking.
//! Split out of step_grounded; behaviour unchanged.
use super::*;
use crate::compendium::K;

/// Frame-invariant control inputs resolved once per tick.
#[derive(Clone, Copy)]
pub(super) struct Controls {
    pub forward: DVec3,
    pub right: DVec3,
    pub up: DVec3,
    pub throttle: f64,
    pub strafe: f64,
}

/// Minecraft feel, per second: gravity 0.08 block/tick² (32 m/s² at Earth
/// gravity), vertical drag 0.98 per tick, ground friction 0.546 per tick and
/// air friction 0.91 per tick (how fast velocity reaches what the keys ask).
pub(super) const MC_GRAVITY_EARTH: f64 = 32.0;
pub(super) const EARTH_G: f64 = 9.81;
const VERTICAL_DRAG: f64 = 0.404; // -ln(0.98) * 20
/// A touch firmer than Minecraft's 12.1/s (-ln(0.546) * 20) so keys answer
/// at once: full speed or a full stop in about 0.15 s.
const GROUND_GRIP: f64 = 20.0;
const AIR_GRIP: f64 = 1.89; // -ln(0.91) * 20
/// Jump apex (a little over one block, so a full block is always cleared).
const JUMP_APEX_M: f64 = 1.32;
/// Ship: below this altitude the craft has a safe top speed.
pub const LOW_FLIGHT_M: f64 = 30_000.0;
/// Up to here the land itself is drawn; higher, the planet as a globe.
pub const SKY_M: f64 = 3_000.0;
pub const LOW_FLIGHT_SPEED: f64 = 340.0;
/// Ship: above this altitude only a held climb keeps gaining height.
pub const ATMOSPHERE_GATE_M: f64 = 40_000.0;
/// Extra forward push of a sprint jump (Minecraft's 0.2 block/tick, tuned
/// so the sprint-jump average lands near 7 m/s).
const SPRINT_JUMP_BOOST: f64 = 2.5;
/// How far above the feet a swimmer reaches the top of a bank: one whole block
/// above the waterline, since the feet of a floating body hang up to 1.8 m below.
const BANK_REACH_M: [f64; 5] = [0.6, 1.1, 1.6, 2.15, 2.72];
/// A swimmer who stops this little below the surface comes back up alone.
const FLOAT_BACK_M: f64 = 1.2;
/// Pace of the pull up onto it, and how long it goes on without contact.
const HAUL_M_S: f64 = 3.4;
const HAUL_S: f64 = 0.25;

impl Game {
    /// Why the step is short right now and what helps, for the HUD: the
    /// strongest cause alone, and only while it is felt.
    pub fn slowed(&self) -> Option<String> {
        if self.mode != Mode::Foot || self.inventory.creative {
            return None;
        }
        let keep = |f: f64| (f * 100.0).round();
        let mut causes: Vec<(f64, &str)> = vec![
            (1.0 - self.chill / 14.0, "frio nas juntas. Procure calor ou um traje melhor"),
            (self.crust_factor(), "crosta de pedra no traje. Abrigue-se ou lave na água"),
            (self.exo.pace_factor(), "algo aqui segura seus passos. Afaste-se da criatura"),
        ];
        if self.progress.crash > 0.0 {
            causes.push((0.85, "rebote do estimulante. Passa sozinho"));
        }
        if self.swimming {
            causes.push((self.bath().swim().pace, "líquido espesso"));
        }
        if let Some((factor, why)) = causes.into_iter().filter(|c| c.0 < 0.9).min_by(|a, b| a.0.total_cmp(&b.0)) {
            return Some(format!("Passo a {:.0}%: {why}", keep(factor)));
        }
        if !self.input.sprint {
            return None;
        }
        if self.hunger <= 6.0 {
            return Some("Sem forças para correr: coma algo".into());
        }
        (self.swimming && self.sprint_exhausted).then(|| "Sem fôlego para nadar rápido: descanse um pouco".into())
    }

    /// Player gravity: Minecraft's at Earth gravity, scaled by the planet.
    pub(super) fn player_gravity(&self) -> f64 {
        MC_GRAVITY_EARTH * self.planet.surface_gravity_m_s2 / EARTH_G * self.exo.gravity_factor()
    }

    /// Landing speed as the matching fall speed under real gravity, so fall
    /// damage keeps meaning "fell N metres" with the faster game gravity.
    fn impact_speed(&self, vertical_speed: f64) -> f64 {
        vertical_speed * (self.planet.surface_gravity_m_s2 / self.player_gravity().max(1e-6)).sqrt()
    }

    pub(super) fn step_foot(&mut self, dt: f64, chunks: Option<&ChunkStreamer>, c: Controls) {
        let Controls {
            forward,
            right,
            up,
            throttle,
            strafe,
        } = c;
        if self.hold_seat(throttle != 0.0 || strafe != 0.0) {
            return;
        }
        if self.inventory.creative && (self.creative_flying || self.spectator) {
            let lift = (self.input.up as i32 - self.input.down as i32) as f64;
            let speed = if self.input.sprint { 22.0 } else { 11.0 } * self.fly_speed.clamp(1.0, 10.0);
            let horizontal = (forward * throttle + right * strafe).normalize_or_zero();
            let step = (horizontal + up * lift).normalize_or_zero() * speed * dt;
            self.grounded = false;
            self.vertical_speed = 0.0;
            match chunks.filter(|_| !self.spectator) {
                // Spectators (and flight with no terrain loaded) pass through.
                None => self.astronaut += step,
                // Creative flight collides like walking does, one axis at a
                // time so the player slides along walls instead of sticking.
                Some(s) => {
                    let blocked = |at: DVec3| {
                        let u = at.normalize();
                        [0.05, 0.9, crate::core::player::PLAYER_HEIGHT_M - 0.05].iter().any(|h| {
                            [DVec3::ZERO, right * 0.3, -right * 0.3, forward * 0.3, -forward * 0.3]
                                .iter()
                                .any(|o| s.voxel_at(at + u * *h + *o, &self.generator, self.planet.radius_m).is_solid())
                        })
                    };
                    let vertical = up * step.dot(up);
                    for part in [step - vertical, vertical] {
                        if part.length_squared() > 0.0 && !blocked(self.astronaut + part) {
                            self.astronaut += part;
                        } else if part.dot(up) < 0.0 {
                            // Flying down into the ground lands, as in Minecraft.
                            self.creative_flying = false;
                            self.grounded = true;
                        }
                    }
                }
            }
            return;
        }
        let obstructed_standing = self.crouched
            && chunks.is_some_and(|s| {
                s.voxel_at(
                    self.astronaut
                        + up * (crate::core::player::PLAYER_HEIGHT_M
                            - crate::core::player::PLAYER_CROUCH_TORSO_HEIGHT_M
                            - 0.05),
                    &self.generator,
                    self.planet.radius_m,
                )
                .is_solid()
            });
        self.crouched = (self.input.crouch && self.grounded) || obstructed_standing;
        let load = (self.inventory.weight_kg() / self.inventory.capacity_kg).clamp(0.0, 1.0);
        let moving = throttle != 0.0 || strafe != 0.0;
        let climbing_gear =
            self.inventory.slots[self.inventory.selected].id == crate::tools::CLIMBING_GEAR || self.has(K::Climb);
        if self.stamina <= 0.1 {
            self.sprint_exhausted = true;
        }
        if self.stamina >= 20.0 {
            self.sprint_exhausted = false;
        }
        let sprinting = moving
            && throttle > 0.0
            && self.input.sprint
            && !self.crouched
            && !self.sprint_exhausted
            && self.stamina > 0.0
            && self.hunger > 6.0;
        // Minecraft pace: a full backpack never slows walking; weight only
        // caps what can be carried.
        // Seven seconds of cold the suit cannot hold back halve the pace.
        let frozen = self.environment.temperature_k < 273.0
            && !self.inventory.creative
            && (self.environment.battery <= 0.0 || self.environment.hazard_gap()[crate::equipment::COLD] > 0);
        self.chill = (self.chill + if frozen && !self.exo.warm { dt } else { -2.0 * dt }).clamp(0.0, 7.0);
        let mut speed = 4.317 * self.progress.speed_factor() * self.exo.pace_factor() * self.crust_factor() * (1.0 - self.chill / 14.0);
        let (ride, vehicle) = self.ride_pace();
        speed *= self.bonus(K::Speed) * (1.0 + ride);
        if self.swimming {
            speed *= 0.55 * self.bath().swim().pace * self.bonus(K::Swim);
        }
        if self.crouched {
            speed *= 0.3;
        }
        if sprinting {
            speed *= if self.swimming { 1.9 } else { 1.3 };
            // As in Minecraft, sprinting is paid in hunger (nutrition tick),
            // not in stamina; only swimming sprints tire the suit.
            if self.swimming {
                self.stamina = (self.stamina
                    - dt * 6.0 * (1.0 + load) * self.environment.suit.stamina_use)
                    .max(0.0);
            }
        } else {
            let regen = if self.progress.withdrawal() || self.progress.crash > 0.0 { 5.0 } else { 10.0 };
            self.stamina = (self.stamina + dt * regen).min(100.0);
        }
        let horizontal = (forward - up * forward.dot(up)).normalize_or_zero();
        let direction = (horizontal * throttle + right * strafe).normalize_or_zero();
        let horizontal_factor = if self.swimming && sprinting {
            (1.0 - forward.dot(up).powi(2)).max(0.0).sqrt()
        } else {
            1.0
        };
        let mut desired_velocity = direction * speed * horizontal_factor;
        if self.guard_timer > 0.0 && self.dodge_timer <= 0.0 {
            desired_velocity *= 0.65;
        }
        if self.dodge_timer > 0.0 {
            desired_velocity += self.dodge_velocity;
        }
        let suit = self.environment.suit;
        // Minecraft-style responsiveness on foot: nearly instant
        // acceleration and a full stop on key release. Jetpack flight
        // keeps inertia instead (v7 section 8).
        if suit.jetpack && !self.grounded {
            self.foot_velocity +=
                (desired_velocity * 2.0 - self.foot_velocity) * (1.0 - (-2.5 * dt).exp());
        } else {
            // Minecraft inertia: firm grip on the ground (full speed in
            // about 0.2 s, quick stop), little control in the air, where
            // momentum carries the jump.
            let grip = if (self.grounded || self.swimming) && !self.exo.slick { GROUND_GRIP } else { AIR_GRIP };
            let tangent = self.foot_velocity - up * self.foot_velocity.dot(up);
            self.foot_velocity = tangent + (desired_velocity - tangent) * (1.0 - (-grip * dt).exp());
            if self.dodge_timer > 0.0 {
                self.foot_velocity = desired_velocity;
            }
        }
        if suit.jetpack && !self.grounded && self.input.up && self.environment.battery > 0.0 {
            self.vertical_speed =
                (self.vertical_speed + (self.player_gravity() + 9.0) * dt).min(11.0);
            self.environment.battery = (self.environment.battery - dt * 0.35).max(0.0);
        }
        let drift = chunks.as_deref().filter(|_| self.swimming).map_or(DVec3::ZERO, |c| self.current_at(self.astronaut, c));
        let mut next = (self.astronaut + (self.foot_velocity + drift) * dt).normalize();
        let standing_height = if self.crouched {
            crate::core::player::PLAYER_CROUCH_TORSO_HEIGHT_M
        } else {
            crate::core::player::PLAYER_TORSO_HEIGHT_M
        };
        let mut auto_jump = false;
        let mut climbing_wall = false;
        let mut bank = false;
        if let Some(stream) = chunks {
            let height = if self.crouched {
                crate::core::player::PLAYER_CROUCH_HEIGHT_M
            } else {
                crate::core::player::PLAYER_HEIGHT_M
            };
            // Collision axes follow the voxel grid at the player, so
            // sliding along a wall works anywhere on the sphere.
            let cell = stream.grid.locate(self.astronaut);
            let origin = stream.grid.direction(cell.face, cell.a, cell.b);
            let axis_a = (stream.grid.direction(cell.face, cell.a + 1.0, cell.b) - origin)
                .normalize_or_zero();
            let axis_b = (stream.grid.direction(cell.face, cell.a, cell.b + 1.0) - origin)
                .normalize_or_zero();
            let foot = self.astronaut.length() - standing_height;
            // Full-body box collision (shared with fauna): every voxel the
            // 0.58 m-wide body overlaps blocks, including thin corners and
            // low ceilings. The toe band is raised 0.1 m so ground contact
            // is resolved by the ground solver, not treated as a wall.
            let body = crate::simulation::body::Body {
                half_width: 0.29,
                height: height - 0.16,
            };
            let solid = |p: DVec3| {
                stream
                    .voxel_at(p, &self.generator, self.planet.radius_m)
                    .is_solid()
            };
            let blocked = |dir: DVec3, lift: f64| {
                let frame = crate::simulation::body::Frame::at(dir, axis_a, axis_b);
                body.overlaps(dir * (foot + 0.1 + lift), frame, &solid)
            };
            // Minecraft-style collision: each grid axis moves on its own
            // and both apply, so brushing a wall sideways slides along it at
            // full speed instead of sticking.
            let mut at = self.astronaut;
            if blocked(at.normalize(), 0.0) {
                // Already touching inside a block (the grid axes turn a
                // little with the sphere): nudge out before moving.
                for push in [axis_a, -axis_a, axis_b, -axis_b] {
                    if !blocked((at + push * 0.06).normalize(), 0.0) {
                        at += push * 0.06;
                        break;
                    }
                }
            }
            let step = (self.foot_velocity + drift) * dt;
            let (da, db) = (axis_a * step.dot(axis_a), axis_b * step.dot(axis_b));
            let order = if da.length_squared() >= db.length_squared() { [da, db] } else { [db, da] };
            let mut wall = None;
            for part in order {
                if part.length_squared() < 1e-14 {
                    continue;
                }
                let moved = (at + part).normalize();
                // Slabs up to half a block are walked up without jumping.
                if !blocked(moved, 0.0) || self.grounded && !blocked(moved, if vehicle.is_some() { 1.05 } else { 0.55 }) {
                    at += part;
                } else {
                    // The velocity into the wall is kept: a running jump
                    // then carries over the edge in an arc, as in Minecraft.
                    wall = Some(moved);
                }
            }
            next = at.normalize();
            // Out of the water: the swimmer pushes against a bank whose top is
            // within reach and has room for the body.
            // Someone wading does the same with the jump key held down.
            let wading = self.input.up && stream.voxel_at(at.normalize() * (foot + 0.3), &self.generator, self.planet.radius_m).is_liquid();
            let afloat = self.swimming && self.eye_liquid.is_none() || self.hauling > 0.0 || wading;
            bank = afloat && !self.crouched && moving && wall.is_some_and(|dir| BANK_REACH_M.iter().any(|h| !blocked(dir, *h) && !blocked(at.normalize(), *h)));
            if wall.is_some() {
                climbing_wall = climbing_gear
                    && !self.swimming
                    && !self.crouched
                    && throttle > 0.0
                    && self.stamina > 0.0;
            }
            if let Some(dir) = wall {
                // Optional auto-jump onto a one-block ledge with room above.
                auto_jump = self.auto_jump
                    && !self.swimming
                    && self.grounded
                    && !self.crouched
                    && self.input.forward
                    && !blocked(dir, 1.1);
            }
            // Living animals are solid to the touch but soft: overlapping
            // bodies push the astronaut aside (as Minecraft mobs do)
            // instead of freezing movement. Pre-filtered to 4 m.
            let radius = self.astronaut.length();
            let here = next * radius;
            let push = self
                .biosphere
                .animals
                .iter()
                .filter(|a| a.active && !a.motion.dead())
                .filter(|a| a.position.distance_squared(here) < 16.0)
                .map(|a| {
                    crate::simulation::body::separation(
                        here,
                        0.3,
                        a.position,
                        (a.spawn.species.size_m * 0.35).max(0.2),
                    )
                })
                .fold(DVec3::ZERO, |sum, p| sum + p)
                * 0.5;
            if push.length_squared() > 1e-10 {
                let pushed = (here + push.clamp_length_max(0.15)).normalize();
                if !blocked(pushed, 0.0) {
                    next = pushed;
                }
            }
        }
        // Measure the ground under the *new* direction, honoring player
        // edits: walking off a ledge starts a fall, walking into a wall
        // blocks nothing (no hull physics on foot yet).
        self.bank_ahead = bank;
        self.hauling = if bank { HAUL_S } else { (self.hauling - dt).max(0.0) };
        let ground = chunks.map_or_else(
            || self.ground_along(next, None, 80.0),
            |stream| {
                // Like a box resting on blocks: any corner over solid ground
                // holds. The corners follow the voxel grid (not east/north,
                // which turn up to 45 degrees against the blocks on a cube
                // face) and stay inside the body, so a wall beside the
                // player is never mistaken for the floor and never lifts
                // them onto it.
                let radius = self.astronaut.length();
                let foot = radius - standing_height;
                let cell = stream.grid.locate(next * radius);
                let origin = stream.grid.direction(cell.face, cell.a, cell.b);
                let frame = crate::simulation::body::Frame::at(
                    next,
                    stream.grid.direction(cell.face, cell.a + 1.0, cell.b) - origin,
                    stream.grid.direction(cell.face, cell.a, cell.b + 1.0) - origin,
                );
                const C: f64 = 0.25;
                [(0.0, 0.0), (C, C), (-C, C), (C, -C), (-C, -C)]
                .into_iter()
                .map(|(x, z)| {
                    stream.ground_below(
                        (next * radius + frame.a * x + frame.b * z).normalize(),
                        foot,
                        &self.generator,
                        self.planet.radius_m,
                    )
                })
                .fold(f64::MIN, f64::max)
            },
        );
        // Sneaking never walks off a drop of more than half a block.
        let ground = if self.crouched
            && self.input.crouch
            && self.grounded
            && self.astronaut.length() - standing_height - ground > 0.55
        {
            next = up;
            self.foot_velocity = DVec3::ZERO;
            self.ground_along(up, chunks, 80.0)
                .min(self.astronaut.length() - standing_height)
        } else {
            ground
        };
        let (met, ground, grip) = self.meet_titans(up, next, ground, standing_height, direction, dt);
        next = met;
        let standing = ground + standing_height;
        if ((self.input.up && !self.jump_latched) || auto_jump)
            && self.grounded
            && !self.crouched
            && !self.swimming
        {
            // Always clears a block, as in Minecraft (about 0.6 s in the
            // air at Earth gravity); lighter worlds let the same legs carry
            // the body higher.
            let g = self.player_gravity();
            self.vertical_speed = (2.0 * g * JUMP_APEX_M).sqrt().max(8.3) * self.bonus(K::Jump).sqrt();
            if sprinting {
                let ahead = (forward - up * forward.dot(up)).normalize_or_zero();
                self.foot_velocity += ahead * SPRINT_JUMP_BOOST;
            }
            self.stamina = (self.stamina - 2.0).max(0.0);
            self.grounded = false;
        }
        self.jump_latched = self.input.up;
        if self.grounded {
            // Ground moved away from underfoot (cliff edge, dug hole): start falling.
            if self.astronaut.length() > standing + 0.05 {
                self.grounded = false;
                self.vertical_speed = 0.0;
                self.height_above_ground = self.astronaut.length() - standing;
            } else {
                // Remember the last known safe surface position so a fall
                // never teleports us back to the analytic SDF when chunks
                // below are still streaming in.
                self.last_safe_position = self.astronaut;
            }
        }
        if self.swimming {
            self.grounded = false;
            let swim = self.bath().swim();
            // With the head out one pushes off the surface, in any liquid.
            let out = self.eye_liquid.is_none();
            let shallow_dip = !out && chunks.is_some_and(|s| {
                let over = self.astronaut + up * (0.8 + FLOAT_BACK_M);
                !s.voxel_at(over, &self.generator, self.planet.radius_m).is_liquid()
            });
            let target = if self.input.up {
                if out { swim.up.max(3.2) } else { swim.up }
            } else if self.input.down || self.input.crouch {
                swim.down
            } else if sprinting {
                // The liquid helps or hinders the climb, never above it.
                let drift = swim.idle + 0.15;
                forward.dot(up) * speed + if out { drift.min(0.0) } else { drift }
            } else if out {
                // What floats stays at the surface.
                swim.idle.min(0.0)
            } else if swim.idle > -0.2 && shallow_dip {
                // Just under the surface the body floats back to it.
                0.7
            } else {
                swim.idle
            };
            self.vertical_speed += (target - self.vertical_speed) * (1.0 - (-dt * 6.0).exp());
            self.vertical_speed = self.vertical_speed.clamp(-3.8, 3.8);
        }
        if climbing_wall {
            // 18 = 8 for the climb plus the 10/s regen already added above.
            self.grounded = false;
            self.stamina = (self.stamina - dt * 18.0).max(0.0);
        }
        // A ladder, a lift or a flying vehicle carries the body by itself.
        let grip = grip.or_else(|| self.lift_speed()).or_else(|| self.ride_climb());
        if grip.is_some_and(|climb| climb > 0.0) || grip.is_some() && !self.grounded || bank {
            self.grounded = false;
        }
        if !self.grounded {
            if let Some(climb) = grip {
                self.vertical_speed = climb;
            } else if bank {
                self.vertical_speed = HAUL_M_S;
            } else if self.swimming {
                // Active buoyancy and dive steering above already
                // apply drag; do not fight the controls with gravity.
            } else if climbing_wall {
                // The grip carries the body at a steady pace while the wall
                // lasts; without it, gravity resumes on the next frame.
                self.vertical_speed = 2.4;
            } else {
                self.vertical_speed = ((self.vertical_speed - self.player_gravity() * dt)
                    * (-VERTICAL_DRAG * dt).exp())
                .max(-78.4);
                if self.input.up && self.vertical_speed < -6.0 && self.environment.battery > 0.0 && self.inventory.carries(crate::biomatter::STABILIZER) {
                    self.vertical_speed = -6.0;
                    self.environment.battery = (self.environment.battery - dt * 0.4).max(0.0);
                }
                if self.input.up && self.vertical_speed < -3.0 && self.has(K::Glide) {
                    self.vertical_speed = -3.0;
                }
            }
            let radius = self.astronaut.length() + self.vertical_speed * dt;
            self.height_above_ground = (radius - standing).max(0.0);
            let mut next_radius = radius.max(standing);
            if self.vertical_speed > 0.0
                && chunks.is_some_and(|s| {
                    s.voxel_at(
                        next * (next_radius + crate::core::player::PLAYER_HEIGHT_M
                            - standing_height
                            - 0.05),
                        &self.generator,
                        self.planet.radius_m,
                    )
                    .is_solid()
                })
            {
                next_radius = self.astronaut.length();
                self.vertical_speed = 0.0;
            }
            self.astronaut = next * next_radius;
            if radius <= standing + 1e-7 && self.vertical_speed <= 0.0 {
                let safe = self.environment.suit.safe_fall_m_s;
                let impact = self.impact_speed(self.vertical_speed);
                if impact < -5.0 && !self.grounded && !self.swimming && self.feedback_bursts.len() < 32 {
                    self.feedback_bursts.push((self.astronaut, [0.62, 0.56, 0.48]));
                }
                if impact < -8.0 && !self.swimming {
                    self.camera_kick = (self.camera_kick + 0.5).min(1.0);
                }
                if impact < -safe && !self.swimming && !self.exo.cushion {
                    self.note_wound(Wound::Fall, (-impact - safe) * 4.0);
                    self.health = (self.health - (-impact - safe) * 4.0).max(0.0);
                }
                // Living cushions throw the body back up.
                let bounce = self.exo.cushion && impact < -5.0;
                self.vertical_speed = if bounce { -self.vertical_speed * 0.7 } else { 0.0 };
                self.height_above_ground = 0.0;
                self.grounded = !bounce;
                self.last_safe_position = self.astronaut;
            }
        } else {
            self.height_above_ground = 0.0;
            self.astronaut = next * standing;
            self.last_safe_position = self.astronaut;
        }
    }

    pub(super) fn step_ship(&mut self, dt: f64, chunks: Option<&ChunkStreamer>, c: Controls) {
        let Controls {
            forward,
            right,
            up,
            throttle,
            strafe,
        } = c;
        let lift = (self.input.up as i32 - self.input.down as i32) as f64;
        // Stick inputs ease in and out (~0.3 s) instead of jumping: Shift
        // used to slam -45 m/s² of descent in a single frame.
        let slide = f64::from(self.input.slide_left as i8 - self.input.slide_right as i8);
        let target = if self.cabin.standing { DVec3::ZERO } else { DVec3::new(throttle, slide, lift) };
        self.ship_stick += (target - self.ship_stick) * (1.0 - (-dt.max(0.0) * 6.0).exp());
        let (throttle, slide, lift) = (self.ship_stick.x, self.ship_stick.y, self.ship_stick.z);
        let boost = if self.input.sprint { 1.5 } else { 1.0 };
        // Nobody at the stick, or a drive charging: the computer holds still.
        let held = self.cabin.standing || self.space.drive.is_some();
        let effort = throttle.abs() * boost + lift.abs() + slide.abs() * 0.5;
        let thrust = self.ship_systems.craft.push() * if self.ship_module(crate::ship_modules::THRUST) { 1.35 } else { 1.0 } * (1.0 + self.kit.ship.get(K::Thrust));
        let radial = self.ship.normalize();
        let r = self.ship.length();
        let gravity =
            -radial * self.planet.surface_gravity_m_s2 * (self.planet.radius_m / r).powi(2);
        // In the void "up" is the roof of the ship, not away from the planet,
        // and the computer carries its weight.
        let void = self.altitude() >= SERVICE_CEILING_M;
        let (right, up) = if void { let axes = self.ship_axes(); (axes.0, axes.1) } else { (right, up) };
        let acceleration =
            (forward * throttle * 38.0 * boost + right * slide * 18.0 + up * lift * 45.0) * thrust + if void || held { DVec3::ZERO } else { gravity };
        self.spend_fuel(effort * dt * 0.06);
        // A and D bank. In the air a bank turns and levels off by itself.
        if !held {
            let roll = &mut self.cabin.roll;
            if void {
                *roll = (*roll + strafe * 1.1 * dt + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
            } else {
                *roll += (strafe * 0.6 - *roll) * (1.0 - (-3.0 * dt).exp());
                self.yaw += *roll * 0.7 * dt;
            }
        }
        // SSTO: drag applies *only* below the service ceiling; above it
        // the craft flies inertially, so orbital velocity persists
        // unpowered — the atmospheric/vacuum reference switch.
        let altitude = self.altitude();
        self.flight_phase = if altitude >= SERVICE_CEILING_M {
            FlightPhase::Vacuum
        } else {
            FlightPhase::Atmospheric
        };
        self.ship_velocity += acceleration * dt;
        if held || void && effort < 0.05 {
            self.ship_velocity *= (-dt * if held { 1.5 } else { 0.4 }).exp();
        }
        // The landing computer softens the last hundred metres.
        if self.kit.ship.get(K::Landing) > 0.0 && altitude < 120.0 && lift < 0.1 {
            let (falling, soft) = (-self.ship_velocity.dot(radial), 2.0 + altitude.max(0.0) * 0.3);
            if falling > soft {
                self.ship_velocity += radial * (falling - soft);
            }
        }
        if self.flight_phase == FlightPhase::Atmospheric {
            let ratio = self.planet.air_density_ratio(altitude);
            let decay = (-AERO_DRAG * ratio * self.ship_velocity.length() * dt).exp();
            self.ship_velocity *= decay;
            let hot = (self.ship_velocity.length() - 700.0) / 400.0;
            if hot > 0.0 && ratio > 0.02 {
                self.hit_ssto(hot * 3.0 * dt, false, "Entrada rápida demais, o casco está queimando!");
            }
            // Low flight has a safe top speed: past it the air bites harder,
            // so terrain streaming keeps up and a pitched-up W stays in the sky.
            let speed = self.ship_velocity.length();
            if altitude < LOW_FLIGHT_M && speed > LOW_FLIGHT_SPEED && lift < 0.5 {
                let over = (speed - LOW_FLIGHT_SPEED) / LOW_FLIGHT_SPEED;
                self.ship_velocity *= (-(over * 3.0).min(8.0) * dt).exp();
            }
            // Orbit is a choice: above the atmosphere gate only a held climb
            // (Space) keeps rising; plain throttle levels off.
            let outward = self.ship_velocity.dot(radial);
            if altitude > ATMOSPHERE_GATE_M && outward > 0.0 && lift < 0.5 {
                self.ship_velocity -= radial * outward;
                if !self.ceiling_warned {
                    self.ceiling_warned = true;
                    self.vesper.announce(
                        "atmosphere_gate",
                        crate::vesper::Mood::Warn,
                        "Limite da atmosfera. Segure Espaço para subir à órbita; sem isso a nave nivela aqui.",
                    );
                }
            } else if altitude < ATMOSPHERE_GATE_M * 0.8 {
                self.ceiling_warned = false;
            }
        }
        let from = self.ship;
        self.ship += self.ship_velocity * dt;
        let surface = self
            .generator
            .exterior_radius(to_core(self.ship), self.planet.radius_m)
            + 1.3;
        let keel = self.ship - self.ship.normalize() * 1.3;
        let surface = self.titan_floor(keel).map_or(surface, |deck| surface.max(deck + 1.3));
        if self.ship.length() < surface {
            let normal = self.ship.normalize();
            self.ship = normal * surface;
            let inward_speed = self.ship_velocity.dot(normal).min(0.0);
            self.touch_down(-inward_speed);
            self.ship_velocity -= normal * inward_speed;
            self.ship_velocity *= (-2.0 * dt).exp();
            self.ship_resting = true;
        } else {
            let was = std::mem::take(&mut self.ship_resting);
            if let Some(s) = chunks {
                // `touch_down` must know a ship that keeps resting from one that lands.
                self.ship_resting = was;
                self.ship_resting = self.ship_against_blocks(from, s);
            }
        }
    }

    pub(super) fn step_mothership(&mut self, dt: f64, c: Controls) {
        let Controls {
            forward,
            right,
            up,
            throttle,
            strafe,
        } = c;
        // At the helm the feet rest and A and D move the ship.
        let (throttle, strafe) = if self.space.helm || self.space.drive.is_some() {
            if strafe != 0.0 && self.space.drive.is_none() && self.altitude() > 120.0 {
                self.shift_orbit(strafe, dt);
            }
            (0.0, 0.0)
        } else {
            (throttle, strafe)
        };
        let Some(grid) = self.mothership.as_mut() else {
            self.mode = Mode::Foot;
            return;
        };
        self.crouched = self.input.crouch && self.grounded;
        // —— 1) interior walking, reference frame = hull grid ——
        let moving = throttle != 0.0 || strafe != 0.0;
        if self.stamina <= 0.1 {
            self.sprint_exhausted = true;
        }
        if self.stamina >= 20.0 {
            self.sprint_exhausted = false;
        }
        let sprinting = moving
            && throttle > 0.0
            && self.input.sprint
            && !self.crouched
            && !self.sprint_exhausted
            && self.stamina > 0.0
            && self.hunger > 6.0;
        let mut speed = 4.317;
        if self.crouched {
            speed *= 0.3;
        }
        if sprinting {
            speed *= 1.3;
        } else {
            let regen = if self.progress.withdrawal() || self.progress.crash > 0.0 { 5.0 } else { 10.0 };
            self.stamina = (self.stamina + dt * regen).min(100.0);
        }
        let horizontal = (forward - up * forward.dot(up)).normalize_or_zero();
        let direction = (horizontal * throttle + right * strafe).normalize_or_zero();
        let grip = if self.grounded { GROUND_GRIP } else { AIR_GRIP };
        self.foot_velocity += (direction * speed - self.foot_velocity) * (1.0 - (-grip * dt).exp());
        let mut local = grid.to_local(self.astronaut);
        let local_velocity = DVec3::new(
            self.foot_velocity.dot(grid.frame.0),
            self.foot_velocity.dot(grid.frame.1),
            self.foot_velocity.dot(grid.frame.2),
        );
        local += local_velocity * dt;
        // Wall bump: the hull membrane is solid, so a candidate step
        // into a shell cell is reverted instead of tunneling through.
        if grid.blocks_volume(local) {
            local -= local_velocity * dt;
            self.foot_velocity = DVec3::ZERO;
        }
        let keel = (-(grid.half_sizes[1] + 1)) as f64 * crate::voxel::chunk::VOXEL_SIZE_M;
        let standing_height = if self.crouched {
            crate::core::player::PLAYER_CROUCH_TORSO_HEIGHT_M
        } else {
            crate::core::player::PLAYER_TORSO_HEIGHT_M
        };
        // No support (breach or outside the hull): the reference plane
        // drops to the keel, so leaving the deck starts a fall.
        let standing = grid
            .support_height(local)
            .map_or(keel, |top| top + standing_height);
        // The rider is pinned to the deck while grounded: only a deck
        // gap (breach) releases them into a grid-local fall. The `up`
        // key is reserved for hull thrust, not for jumping.
        if !self.grounded {
            let g = MC_GRAVITY_EARTH * self.planet.surface_gravity_m_s2 / EARTH_G;
            self.vertical_speed =
                ((self.vertical_speed - g * dt) * (-VERTICAL_DRAG * dt).exp()).max(-78.4);
            local.y += self.vertical_speed * dt;
            if local.y <= standing {
                let impact = self.vertical_speed * (self.planet.surface_gravity_m_s2 / g.max(1e-6)).sqrt();
                if impact < -8.0 {
                    self.health = (self.health - (-impact - 8.0) * 4.0).max(0.0);
                }
                self.vertical_speed = 0.0;
                self.grounded = true;
                local.y = standing;
            }
        } else {
            // Walking off the deck (or over a breached tile) starts a
            // grid-local fall, exactly like the planetary surface.
            if local.y > standing + 0.05 {
                self.grounded = false;
                self.vertical_speed = 0.0;
            } else {
                local.y = standing;
            }
        }
        self.height_above_ground = (local.y - standing).max(0.0);

        // —— 2) hull flight: only vertical thrust is helm-controlled
        // from inside; WASD drives the *crew* on the deck, not the
        // craft, so walking below decks never skims the hull across
        // the terrain.
        let lift = (self.input.up as i32 - self.input.down as i32) as f64;
        let hull = grid.hull_center();
        let radial = hull.normalize();
        let r = hull.length();
        let gravity =
            -radial * self.planet.surface_gravity_m_s2 * (self.planet.radius_m / r).powi(2);
        let acceleration = up * lift * 24.0 + gravity;
        let altitude = hull.length() - self.planet.radius_m;
        self.flight_phase = if altitude >= SERVICE_CEILING_M {
            FlightPhase::Vacuum
        } else {
            FlightPhase::Atmospheric
        };
        self.ship_velocity += acceleration * dt;
        if self.flight_phase == FlightPhase::Atmospheric {
            let ratio = self.planet.air_density_ratio(altitude);
            let decay = (-AERO_DRAG * ratio * self.ship_velocity.length() * dt).exp();
            self.ship_velocity *= decay;
        }
        // The mothership maintains its orbital parking position;
        // manual lift remains only for legacy surface test fixtures.
        if altitude > 120.0 {
            self.ship_velocity = DVec3::ZERO;
        }
        grid.advance(self.ship_velocity * dt);

        // Soft hull clamp onto the (analytic) surface while the crew
        // works below decks.
        let hull = grid.hull_center();
        let radial = hull.normalize();
        let surface = self
            .generator
            .surface_radius(to_core(radial), self.planet.radius_m)
            + 2.2;
        if hull.length() < surface {
            grid.anchor += radial * (surface - hull.length());
            let inward = self.ship_velocity.dot(radial).min(0.0);
            self.ship_velocity -= radial * inward;
            self.ship_velocity *= (-2.0 * dt).exp();
        }

        // —— 3) astronaut stays pinned to grid-local coordinates ——
        self.astronaut = grid.to_world(local);
    }
}
