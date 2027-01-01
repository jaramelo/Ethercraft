//! Flight panel of the small ship: what a pilot asks while flying by hand.
use super::AMBER;
use crate::game::{
    flight::{ShipState, FIRM_TOUCH_M_S, PAD_SURVEY_M},
    hull::Condition,
    Game, Mode,
};
use egui::{Color32, RichText};

const INK: Color32 = Color32::from_rgb(225, 238, 245);
const DIM: Color32 = Color32::from_rgb(120, 180, 205);

/// Metres or kilometres, whichever reads faster.
pub fn metres(m: f64) -> String {
    if m.abs() < 1_000.0 { format!("{m:.0} m") } else if m.abs() < 100_000.0 { format!("{:.1} km", m / 1000.0) } else { format!("{:.0} km", m / 1000.0) }
}

/// Eight-point name of a heading in degrees.
pub fn cardinal(deg: f64) -> &'static str {
    ["N", "NE", "L", "SE", "S", "SO", "O", "NO"][((deg.rem_euclid(360.0) + 22.5) / 45.0) as usize % 8]
}

pub fn panel(ctx: &egui::Context, game: &Game) {
    let state = game.ship_state();
    let assisted = matches!(state, ShipState::Landing | ShipState::Climbing | ShipState::Orbit | ShipState::Called);
    if game.mode != Mode::Ship || assisted || game.inventory_open || game.hud_hidden {
        return;
    }
    let (speed, climb, height) = (game.ship_velocity.length(), game.ship_climb(), game.ship_height().max(0.0));
    let (forward, _, up) = game.directions();
    let (east, north) = super::minimap::local_axes(up);
    let heading = forward.dot(east).atan2(forward.dot(north)).to_degrees().rem_euclid(360.0);
    egui::Area::new(egui::Id::new("flight_panel")).anchor(egui::Align2::LEFT_CENTER, [14.0, 0.0]).interactable(false).show(ctx, |ui| {
        egui::Frame::none()
            .fill(Color32::from_rgba_unmultiplied(8, 16, 28, 205))
            .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(83, 160, 190)))
            .rounding(6.0)
            .inner_margin(egui::Margin::symmetric(12.0, 9.0))
            .show(ui, |ui| {
                ui.set_width(226.0);
                ui.label(RichText::new(format!("SSTO · {}", state.label().to_uppercase())).size(12.0).color(DIM));
                egui::Grid::new("flight_numbers").num_columns(2).spacing([14.0, 2.0]).show(ui, |ui| {
                    let mut row = |name: &str, value: String, color: Color32| {
                        ui.label(RichText::new(name).small().color(DIM));
                        ui.label(RichText::new(value).size(15.0).color(color));
                        ui.end_row();
                    };
                    row("Altura", metres(height), INK);
                    row("Velocidade", format!("{speed:.0} m/s"), INK);
                    // Falling faster than the hull likes, close to the ground.
                    let hard = climb < -FIRM_TOUCH_M_S && height < -climb * 4.0;
                    let arrow = if climb > 0.5 { "▲" } else if climb < -0.5 { "▼" } else { "–" };
                    row("Vertical", format!("{arrow} {:.0} m/s", climb.abs()), if hard { AMBER } else { INK });
                    let strain = game.progress.ship_strain;
                    if strain > 0.005 {
                        row("Casco", format!("{:.0}%", (1.0 - strain) * 100.0), if game.ship_condition() == Condition::Sound { INK } else { AMBER });
                    }
                    row("Rumo", format!("{heading:03.0}° {}", cardinal(heading)), INK);
                });
                if game.ship_condition() != Condition::Sound {
                    ui.colored_label(AMBER, format!("SSTO {}", game.ship_condition().label()));
                }
                if climb < -FIRM_TOUCH_M_S && height < -climb * 4.0 {
                    ui.colored_label(AMBER, format!("Freie a descida: segure {}", game.keymap.say("Space")));
                }
                if let Some(pad) = game.pad.filter(|_| height < PAD_SURVEY_M && state != ShipState::Parked) {
                    let (text, good) = pad.verdict();
                    ui.label(RichText::new(format!("Pouso aqui: {text}")).small().color(if good { super::good() } else { AMBER }));
                }
                if state == ShipState::Parked {
                    ui.label(RichText::new(format!("{}: sair · {}: subir", game.keymap.now("F"), game.keymap.say("Space"))).small().color(INK));
                }
                if state == ShipState::Edge {
                    ui.label(RichText::new(format!("Segure {} para ir à órbita", game.keymap.say("Space"))).small().color(AMBER));
                }
                let target = game
                    .landing_site
                    .map(|p| ("Pouso marcado", glam::DVec3::from_array(p).normalize_or_zero() * game.ship.length()))
                    .or_else(|| (state == ShipState::Space).then(|| game.mothership.as_ref().map(|g| ("Nave-mãe", g.hull_center()))).flatten());
                if let Some((name, at)) = target {
                    let (far, turn) = game.bearing_to(at);
                    let turn = turn.to_degrees();
                    let side = if turn.abs() < 8.0 { "em frente".to_owned() } else { format!("{:.0}° à {}", turn.abs(), if turn > 0.0 { "direita" } else { "esquerda" }) };
                    ui.label(RichText::new(format!("{name}: {} · {side}", metres(far))).small().color(Color32::from_rgb(150, 230, 150)));
                }
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_headings_read_plainly() {
        assert_eq!((metres(12.4).as_str(), metres(2_340.0).as_str(), metres(250_300.0).as_str()), ("12 m", "2.3 km", "250 km"));
        assert_eq!((cardinal(359.0), cardinal(46.0), cardinal(90.0), cardinal(-90.0)), ("N", "NE", "L", "O"));
    }

    /// The panel's "right" is the same side the D key strafes to.
    #[test]
    fn right_on_the_panel_is_where_d_goes() {
        let mut game = Game::new(crate::universe::planet::Planet::generate(72, 0), 17);
        game.mode = Mode::Ship;
        game.ship = game.ship.normalize() * (game.planet.radius_m + 9_000.0);
        let (forward, right, _) = game.directions();
        let (_, ahead) = game.bearing_to(game.ship + forward * 500.0);
        let (_, d_side) = game.bearing_to(game.ship - right * 500.0);
        assert!(ahead.abs() < 0.01 && (d_side.to_degrees() - 90.0).abs() < 1.0, "{ahead} {d_side}");
    }
}
