//! Presentation state for real destination streaming, not a timer-based load.
//! The minimum duration only keeps the transit cinematic readable; the
//! arrival gate in `window.rs` still waits for generated chunks and meshes.
use crate::universe::galaxy::GalaxyCell;

#[derive(Clone, Copy, Debug)]
pub enum Destination {
    Current,
    NewUniverse(u64),
    Saved,
    Training,
    /// A friend's world.
    Visit,
    Planet(usize),
    System(GalaxyCell),
    /// Away for this many years, and back to the same star.
    Loop(f64),
    /// Demiurge mode: a body of any system, at once.
    Leap(GalaxyCell, usize),
}

pub struct Journey {
    pub destination: Destination,
    pub started: std::time::Instant,
    pub applied: bool,
    /// Body name for planet transfers ("Lua II de Planeta 3").
    pub label: Option<String>,
}

impl Journey {
    pub fn new(destination: Destination) -> Self {
        Self {
            destination,
            started: std::time::Instant::now(),
            applied: false,
            label: None,
        }
    }

    pub fn labelled(mut self, label: String) -> Self {
        self.label = Some(label);
        self
    }

    pub fn title(&self) -> String {
        match self.destination {
            Destination::System(s) => {
                format!("VIAGEM RELATIVÍSTICA  ·  SETOR [{}, {}, {}]", s.x, s.y, s.z)
            }
            Destination::Loop(years) => format!("IDA E VOLTA RELATIVÍSTICA  ·  {years:.0} ANOS LÁ FORA"),
            Destination::Leap(..) => format!("SALTO DO DEMIURGO  ·  {}", self.label.clone().unwrap_or_default().to_uppercase()),
            Destination::Planet(i) => format!(
                "TRANSFERÊNCIA INTERPLANETÁRIA  ·  {}",
                self.label
                    .clone()
                    .unwrap_or_else(|| format!("Planeta {i}"))
                    .to_uppercase()
            ),
            Destination::NewUniverse(_) => "GERANDO NOVO UNIVERSO".into(),
            Destination::Training => "MONTANDO O CAMPO DE TREINO".into(),
            Destination::Saved => "RESTAURANDO EXPEDIÇÃO".into(),
            Destination::Visit => "ENTRANDO NO MUNDO DO ANFITRIÃO".into(),
            Destination::Current => "PREPARANDO EXPEDIÇÃO".into(),
        }
    }

    pub fn in_transit(&self) -> bool {
        matches!(
            self.destination,
            Destination::System(_) | Destination::Planet(_) | Destination::Loop(_) | Destination::Leap(..)
        )
    }

    pub fn minimum_seconds(&self) -> f32 {
        match self.destination {
            Destination::System(_) | Destination::Loop(_) => 6.0,
            Destination::Planet(_) => 4.0,
            Destination::Leap(..) => 1.5,
            _ => 1.2,
        }
    }

    /// Narrative phase. Never reports "arrived" before the terrain is ready.
    pub fn phase(&self, elapsed: f32, ready: bool) -> &'static str {
        let t = elapsed / self.minimum_seconds();
        match self.destination {
            Destination::System(_) => match () {
                _ if t < 0.18 => "SSTO recolhida · astronauta entra na câmara criogênica",
                _ if t < 0.75 => "Hibernação · cruzeiro abaixo da velocidade da luz, sem atalhos",
                _ if !ready => "Despertar · frenagem e mapeamento do planeta de chegada",
                _ => "Inserção orbital concluída · 250 km de altitude",
            },
            Destination::Loop(_) => match () {
                _ if t < 0.18 => "SSTO recolhida · astronauta entra na câmara criogênica",
                _ if t < 0.45 => "Hibernação · a nave se afasta da estrela",
                _ if t < 0.80 => "Hibernação · meia-volta feita, a caminho de casa",
                _ if !ready => "Despertar · frenagem e mapeamento do planeta",
                _ => "Inserção orbital concluída · 250 km de altitude",
            },
            Destination::Planet(_) => match () {
                _ if t < 0.25 => "Queima de ejeção orbital",
                _ if t < 0.75 => "Cruzeiro interplanetário",
                _ if !ready => "Inserção orbital · escaneando a superfície",
                _ => "Órbita estável · SSTO pronta para descida",
            },
            Destination::Leap(..) => {
                if ready {
                    "Órbita estável · SSTO pronta para descida"
                } else {
                    "O espaço se dobra · escaneando a superfície"
                }
            }
            Destination::NewUniverse(_) => {
                if ready {
                    "Universo pronto"
                } else {
                    "Ano 5700: a Guerra no Céu extinguiu quase toda a humanidade. Restam estações, naves-mãe e mundos abandonados"
                }
            }
            Destination::Training => if ready { "Pronto para começar" } else { "Erguendo o percurso · nada daqui vai para o seu universo" },
            Destination::Visit => {
                if ready {
                    "Mundo recebido"
                } else {
                    "Recebendo as construções e o terreno"
                }
            }
            Destination::Saved => {
                if ready {
                    "Expedição restaurada"
                } else {
                    "Lendo casco, inventário e edições do terreno"
                }
            }
            Destination::Current => {
                if ready {
                    "Sistemas prontos"
                } else {
                    "Gerando terreno ao redor da nave-mãe"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transit_phases_never_claim_arrival_before_terrain_is_ready() {
        let j = Journey::new(Destination::System(GalaxyCell::ORIGIN));
        assert!(j.in_transit());
        assert!(!j.phase(60.0, false).contains("concluída"));
        assert!(j.phase(60.0, true).contains("concluída"));
        assert!(!Journey::new(Destination::Saved).in_transit());
    }
}
