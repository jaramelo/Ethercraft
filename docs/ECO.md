# Ecos nas cavernas

- Som: `src/acoustics.rs` (sem nada do jogo); em jogo: `src/game/echo.rs`; desenho: `echo_overlay` em `src/rendering/hud_ui.rs`. O terreno não muda e nada é gravado além de saber que a sala já ensinou.
- Bater o diapasão (item 977) sob um teto solta 1200 raios, 40 por passo da simulação. Eles andam pelos voxels carregados, com até 6 ricochetes, metade espelho e metade espalhamento. O mesmo golpe dá sempre o mesmo eco.
- Sala: precisa de teto e de paredes em pelo menos 3 de 6 direções, até 60 m. As notas são c / 2L para a altura, a maior e a menor largura. A velocidade do som `c` vem do ar e da temperatura do planeta, e dentro da água vale 1480 m/s. Sem ar não há som.
- Fora da nota o eco anda 24 m e a dica diz se a nota da sala é mais aguda ou mais grave. A menos de 0,55 semitom, a sala ressoa e ele anda 95 m.
- Sala grande demais para o diapasão (5 a 80 Hz) responde uma ou mais oitavas acima. Sala pequena demais avisa que não responde.
- A medida da sala vale enquanto o jogador fica a menos de 1,5 m de onde bateu, para a nota não mudar enquanto ele afina.
- Paredes à vista aparecem em azul claro, as escondidas em violeta. O maior espaço fora de vista ganha direção e distância. Criaturas tocadas pelo som aparecem com o nome.
- A primeira ressonância em cada região de 48 m vale 12 XP. A Vesper ensina uma vez, a mais de 8 m de profundidade com o diapasão na mochila.
- Ao lado de um tubo de basalto, a resposta da montanha tem prioridade na linha de dicas.
