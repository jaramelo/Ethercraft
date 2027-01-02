# 001 · Um só norte e um só leste

**Problema.** A câmera desenha o mundo espelhado em relação às coordenadas do planeta. Bússola, minimapa, seta do detector, seta do corpo caído e o lado do som usavam as coordenadas, então apontavam para o lado contrário do que se via. Os ventos escritos em texto usavam outro polo.

**Decisão.** `core::compass` é a única fonte: norte é o polo −Y e leste é `cima × norte`. Com isso a direita da tela é a direita do instrumento, e a estrela continua nascendo no leste. O desenho do mundo não mudou.

**Alternativa recusada.** Corrigir a câmera. Espelharia, para quem já joga, todas as construções e paisagens conhecidas.

**Custo.** As coordenadas de latitude e longitude mostradas mudaram em relação à versão anterior. Marcadores e pousos salvos são posições no planeta e continuam no mesmo lugar.

**Provas.** Testes de `core::compass`: projeção da câmera, nascer do sol, nomes dos rumos.
