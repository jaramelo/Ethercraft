//! Escala do avatar hard sci-fi (traje pesado / exosqueleto).
//!
//! A mesma estatura guia o modelo renderizado, a altura de encaixe acima do
//! chão, a postura agachada e — no futuro — colisão de corpo/teto e step-up.
//! O voxel segue 0,5 m (2 voxels ≈ 1 m), e a hitbox 0,6 m de largura cabe em
//! corredores de naves e becos de 1 bloco sem prender nas esquinas.
pub const PLAYER_HEIGHT_M: f64 = 1.85;
pub const PLAYER_EYE_HEIGHT_M: f64 = 1.70;
/// Reservado para colisão de corpo (passageiros em naves, paredes):
/// ainda não há bunny-hop contra paredes, mas o valor é o contrato.
#[allow(dead_code)]
pub const PLAYER_HITBOX_RADIUS_M: f64 = 0.30;
#[allow(dead_code)]
pub const PLAYER_HITBOX_WIDTH_M: f64 = 0.60;
pub const PLAYER_CROUCH_HEIGHT_M: f64 = 1.10;
pub const PLAYER_CROUCH_EYE_HEIGHT_M: f64 = 0.90;
/// Altura do peito/ombro — onde fica o ponto de referência ("astronaut").
pub const PLAYER_TORSO_HEIGHT_M: f64 = 1.00;
pub const PLAYER_CROUCH_TORSO_HEIGHT_M: f64 = 0.60;
/// Razão entre altura agachada e em pé (squash vertical do modelo).
pub const CROUCH_SQUASH: f32 = (PLAYER_CROUCH_HEIGHT_M / PLAYER_HEIGHT_M) as f32;

#[cfg(test)]
mod tests {
    use super::*;

    const _: () = assert!(PLAYER_EYE_HEIGHT_M < PLAYER_HEIGHT_M);
    const _: () = assert!(PLAYER_CROUCH_HEIGHT_M < PLAYER_HEIGHT_M);
    const _: () = assert!(PLAYER_CROUCH_EYE_HEIGHT_M < PLAYER_CROUCH_HEIGHT_M);
    const _: () = assert!(PLAYER_HITBOX_RADIUS_M * 2.0 == PLAYER_HITBOX_WIDTH_M);

    #[test]
    fn player_dimensions_match_spec() {
        assert_eq!(PLAYER_HEIGHT_M, 1.85);
        assert_eq!(PLAYER_EYE_HEIGHT_M, 1.70);
        assert_eq!(PLAYER_HITBOX_WIDTH_M, 0.60);
        assert_eq!(PLAYER_CROUCH_HEIGHT_M, 1.10);
        assert_eq!(PLAYER_CROUCH_EYE_HEIGHT_M, 0.90);
    }
}
