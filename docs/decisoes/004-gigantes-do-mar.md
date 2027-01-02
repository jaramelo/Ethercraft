# 004 · Gigantes do mar por estágios

**Problema.** Os gigantes usavam o comportamento dos bichos de terra: quem chegava a 12 m da casa de um territorial levava mordida sem nenhum aviso.

**Decisão.** `simulation::leviathan` decide por estágios: vaga, percebe, cerca, avisa, ataca, vai embora. O aviso dura 4 s e sempre vem antes do ataque. Ficar parado, sair do território ou acertar um golpe encerram a ameaça. O temperamento (calmo, curioso, arisco, territorial) sai do identificador do animal, então é igual para todos na partida.

**Alcance.** Vale para todo nadador de 4,5 m ou mais. Um em cada três gigantes de águas com 24 m ou mais é um ancião, 1,8 vez maior.

**Rede.** O estágio viaja num byte (protocolo /22). A morte e a mordida continuam com quem cuida do animal.

**Custo.** Quem abre um universo já existente encontra os anciões também. O terreno é o mesmo.

**Onde dói (01/01/2027).** O golpe era medido contra uma bola no meio do corpo: cabeça e cauda de um animal de dez metros não podiam ser atingidas. Agora o corpo inteiro conta. A cabeça deixa passar metade; cada espécie tem um lugar macio (barriga, flancos ou cauda) que vale o dobro, revelado na ficha de quem a observa por 12 segundos.
