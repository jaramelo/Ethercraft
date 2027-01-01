# 012 · O olhar é do jogador

**Problema.** O giro da vista é medido contra uma referência que troca em |z| = 0,95. Ao cruzar essa linha a vista dava um salto de até 125°. Além disso, ao carregar um jogo, ou até 30 s depois, a câmera virava sozinha para um marco.

**Decisão.** Todo deslocamento do corpo leva o olhar junto (`carry_yaw`). Só o pouso vira a câmera para o marco, no primeiro instante. A nave pousada guarda para onde foi deixada, no save, e não gira mais com quem olha. A nave de um amigo guarda o último rumo visto em voo; quem entra depois a vê voltada para o norte.

**Provas.** `going_straight_never_turns_the_view_nor_the_needle`, `a_parked_ship_keeps_its_way_and_a_shape_seen_from_inside_is_not_drawn`.
