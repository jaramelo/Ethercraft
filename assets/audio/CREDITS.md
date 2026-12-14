# Áudio de terceiros

Os arquivos não foram modificados. O jogo os mistura e toca em tempo real.

| Pasta | Origem | Licença |
|---|---|---|
| `music/`, `ambience/`, `creatures/`, `combat/`, `steps/` | Veloren, https://github.com/veloren/veloren (`assets/voxygen/audio`) | GPL-3.0, licença declarada pelo projeto; ver `LICENSE-veloren.txt` |
| `blocks/` | Minetest Game, https://github.com/luanti-org/minetest_game (`mods/default/sounds`) | CC BY-SA 3.0, CC BY 3.0 ou CC0, por arquivo; ver `../textures/minetest/LICENSE-minetest_game.txt` |
| `monsters/` | mobs_monster, https://github.com/Cr8zyIc3/mobs_monster | MIT, licença do repositório; ver `LICENSE-mobs_monster.txt` |

Distribuir o jogo com a pasta do Veloren implica cumprir a GPL-3.0.

Sons que nenhuma dessas fontes tinha (vulcão, metano, radiação, metal, ar
denso, vácuo, plantas e arma de energia) são gerados pelo próprio jogo em
`src/audio/synth.rs`, sem material de terceiros.
