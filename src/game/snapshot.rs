//! F3+S: the state of the game in one text file, to attach to a report. It
//! holds the seed, places and numbers of the session; no name, address or
//! invitation of anybody.
use super::*;

impl Game {
    pub fn diagnostic(&self, chunks: (usize, usize), window: (u32, u32), gpu: &str) -> String {
        use std::fmt::Write;
        let mut t = String::new();
        let p = self.astronaut;
        let g = crate::voxel::cubesphere::Grid::new(self.planet.radius_m).locate(p);
        let e = &self.environment;
        let _ = writeln!(t, "JarameloCraft {} · {} {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH);
        let _ = writeln!(t, "Placa: {gpu} · janela {}x{} · {:.0} fps", window.0, window.1, self.fps);
        let _ = writeln!(t, "Opções: {:?} · distância {}", self.graphics, self.stream_radius);
        let _ = writeln!(t, "Universo {} · terreno v{} · planeta {} (índice {}, {}, raio {:.0} m)", self.navigation.galaxy_seed(), self.navigation.generation_version(), self.planet.seed, self.active_planet, self.planet.class().name, self.planet.radius_m);
        let _ = writeln!(t, "Astronauta XYZ {:.2} {:.2} {:.2} · face {} coluna {:.0} {:.0} camada {:.0} · altitude {:.1} m", p.x, p.y, p.z, g.face, g.a, g.b, g.r, self.altitude());
        let _ = writeln!(t, "Movimento: {} · {:.1} m/s · vertical {:+.1} · modo {:?} · criativo {} · freio: {}", self.stance().label(), self.foot_velocity.length(), self.vertical_speed, self.mode, self.inventory.creative, self.slowed().unwrap_or_else(|| "nenhum".into()));
        let _ = writeln!(t, "SSTO: {} · {:.0} m/s · altura {:.1} m · distância {:.0} m · fase {:?} · casco {:.0}%", self.ship_state().label(), self.ship_velocity.length(), self.ship_height(), p.distance(self.ship), self.flight_phase, self.ship_systems.craft.hull);
        let _ = writeln!(t, "Traje: vida {:.0} · fome {:.0} · O₂ {:.2} · bateria {:.2} · dose {:.1} mSv", self.health, self.hunger, e.oxygen, e.battery, e.dose_msv);
        let _ = writeln!(t, "Bioma {} · hora {:.3} · luz {:.2} · tempo de mundo {:.0} s", self.generator.biome_at(to_core(p)).name(), (e.time_s / e.day_period_s().max(1.0)).rem_euclid(1.0), e.daylight, e.time_s);
        let _ = writeln!(t, "Terreno: fila {} · gerando {} · animais {} · inimigos {} · itens no chão {}", chunks.0, chunks.1, self.biosphere.animals.len(), self.enemies.items.len(), self.drops.items.len());
        let _ = writeln!(t, "Pessoas na sessão: {}", self.party.peers.len());
        if let Some(error) = crate::session_save::last_error() {
            let _ = writeln!(t, "Última falha ao salvar: {error}");
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_names_the_place() {
        let g = Game::new(Planet::generate(72, 0), 17);
        let t = g.diagnostic((3, 2), (1280, 720), "placa de teste");
        assert!(t.contains(&format!("planeta {}", g.planet.seed)) && t.contains("fila 3 · gerando 2") && t.contains("1280x720"));
        assert!(t.lines().count() >= 11, "{t}");
    }
}
