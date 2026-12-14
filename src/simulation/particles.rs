//! Bounded CPU reference simulation. GPU compute integration is separate.
use glam::DVec3;

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub position: DVec3,
    pub velocity: DVec3,
    pub lifetime: f64,
}
pub struct ParticlePool {
    particles: Vec<Particle>,
    capacity: usize,
}
impl ParticlePool {
    pub fn new(capacity: usize) -> Self {
        Self {
            particles: Vec::with_capacity(capacity),
            capacity,
        }
    }
    pub fn emit(&mut self, particle: Particle) -> bool {
        if self.particles.len() == self.capacity
            || !particle.position.is_finite()
            || !particle.velocity.is_finite()
            || !particle.lifetime.is_finite()
            || particle.lifetime <= 0.0
        {
            return false;
        }
        self.particles.push(particle);
        true
    }
    /// Snapshot access used by tests and future GPU emit counts.
    #[allow(dead_code)]
    pub fn particles(&self) -> &[Particle] {
        &self.particles
    }
    pub fn tick(&mut self, dt: f64, acceleration: DVec3, blocked: impl Fn(DVec3) -> bool) {
        if !dt.is_finite() || dt <= 0.0 || !acceleration.is_finite() {
            return;
        }
        let dt = dt.min(0.05);
        for particle in &mut self.particles {
            particle.lifetime -= dt;
            particle.velocity += acceleration * dt;
            let next = particle.position + particle.velocity * dt;
            if blocked(next) {
                particle.lifetime = 0.0;
            } else {
                particle.position = next;
            }
        }
        self.particles.retain(|p| p.lifetime > 0.0);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_and_expires_or_collides() {
        let mut pool = ParticlePool::new(1);
        let p = Particle {
            position: DVec3::ZERO,
            velocity: DVec3::X,
            lifetime: 1.0,
        };
        assert!(pool.emit(p));
        assert!(!pool.emit(p));
        pool.tick(0.05, DVec3::ZERO, |_| true);
        assert!(pool.particles().is_empty());
        assert!(pool.emit(Particle {
            lifetime: 0.01,
            ..p
        }));
        pool.tick(0.05, DVec3::ZERO, |_| false);
        assert!(pool.particles().is_empty());
    }
}
