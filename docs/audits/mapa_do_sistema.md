# Mapa do sistema

Onde cada parte mexida vive. A regra fica em `src/game/` ou na raiz de `src/`; a tela fica em `src/rendering/`.

| Assunto | Regra | Tela | Teses |
|---|---|---|---|
| Direção, norte, coordenadas | `core/compass.rs`, `game.rs` (`surface_axes`, `carry_yaw`) | `hud_ui.rs` (`compass`), `minimap.rs`, `planet_scanner.rs` | 25, 30, 31, 36 |
| Movimento, água, degraus | `game/movement.rs` | — | 6, 19 a 23 |
| Estado do corpo e da nave | `game/flight.rs` | `flight_ui.rs` | 21, 26, 41 a 45 |
| Pistas de teste | `game/playground.rs` | — | 6, 22 |
| Campo de treino | `game/training.rs` | `menu_ui.rs` | 3 |
| Gigantes do mar | `simulation/leviathan.rs`, `game/deep.rs` | dossiê em `hud_ui.rs` | 7, 11 a 18 |
| Marcadores | `game/waypoints.rs`, `net/` | `marks_ui.rs` | 33 |
| Rota a pé | `game/route.rs` | `marks_ui.rs` | 8, 37 |
| Chão conhecido | `game/explored.rs` | `planet_scanner.rs` | 10, 32 |
| Meta | `game/goal.rs` | `crafting_ui.rs` | 5, 67, 73 |
| Grafo de fabricação | `production.rs`, `fabrication.rs` | `crafting_ui.rs` | 59, 69 a 74 |
| Detector | `game/ore_detector.rs` | `hud_ui.rs` | 38, 66 |
| Ficha de expedição | `expedition.rs` | `nav_ui.rs` | 9, 55, 58, 64 |
| Catálogo de seres | `universe/exobio.rs` | `catalog_ui.rs` | 39, 72 |
| Chão distante | `voxel/horizon.rs` | `horizon_view.rs`, `voxel_textured.wgsl` | 48 a 52, 77, 84 |
| Cores e estilo | — | `rendering/mod.rs` | 29 |
| Relatório F3+S | `game/snapshot.rs` | — | 88 |

Dependências que pegam de surpresa:

- A cena é desenhada espelhada. Direita na tela é `-right` no mundo. Use `core::compass`, nunca refaça a conta.
- O giro (`yaw`) é medido contra `surface_axes`, que muda de referência em |z| = 0,95. Ao mover o corpo, use `carry_yaw`.
- `hypot` do sistema não entra na geração de terreno: use `same_hypot`.
- `Progress` é salvo: campo novo sempre com `#[serde(default)]`.
