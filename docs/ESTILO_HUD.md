# Estilo da HUD

Toda tela do jogo nasce de `rendering::ui_context()`: vidro escuro, borda ciano, destaque âmbar. Um painel novo usa os tokens abaixo em vez de criar cores.

| Token | Onde está | Uso |
| --- | --- | --- |
| `AMBER` | `rendering/mod.rs` | o que pede atenção, está escolhido ou é título de seção |
| `CYAN` | `rendering/mod.rs` | leitura de instrumento |
| `FAINT` | `rendering/mod.rs` | nota, unidade, nome de campo |
| `good()` / `bad()` | `rendering/mod.rs` | certo e perigo; seguem a opção para daltônicos (azul e laranja) |

Regras:

- Cor nunca é o único sinal. Perigo leva `▲`, rota e meta levam texto.
- Cores que são **legenda de mapa** (solo, fauna, cultivo solto) ficam no próprio painel: identificam uma coisa, não um estado.
- Título de painel recolhível: `Nome · contagem`. Painel sem nada a mostrar não aparece.
- Número com unidade, vírgula decimal, e `±` quando é estimativa.
- Nada essencial só no passar do mouse.
- Esc fecha qualquer painel. No menu inicial, volta à página de título.

Instrumentos que servem de modelo: `hud_ui::compass`, `flight_ui`, `marks_ui`, `crafting_ui`, `catalog_ui`.
