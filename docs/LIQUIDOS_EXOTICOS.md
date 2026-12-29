# Líquidos exóticos

Os mares e poças de outros mundos já tinham nome, cor e dano, mas todos se nadavam como água. Agora cada líquido tem densidade, viscosidade e temperatura próprias (`universe/liquid.rs`), e o resto sai dessas três. Nenhum terreno muda: vale também para universos antigos.

| Líquido | kg/m³ | Viscosidade (água = 1) | Temperatura | O corpo |
|---|---|---|---|---|
| Água | 1000 | 1 | ambiente | como sempre foi |
| Metano-etano | 550 | 0,3 | −179 °C | afunda, nada mais rápido |
| Nitrogênio | 807 | 0,16 | −196 °C | afunda, nada mais rápido |
| Amônia | 680 | 0,26 | −38 °C | afunda, nada mais rápido |
| Salmoura | 1200 | 1,9 | ambiente | boia; mergulhar cansa |
| Solução ácida | 1400 | 5 | ambiente | boia; corrói a ferramenta na mão |
| Enxofre fundido | 1800 | 11 | 127 °C | boia, nado lento |
| Lava | 2700 | 100 000 | 1127 °C | boia, quase não anda |

Os valores são aproximações de manual perto do ponto em que cada um é líquido.

- **Sempre dá para sair:** segurar "subir" vence qualquer líquido, e com a cabeça de fora o impulso é o da água, para alcançar a margem.
- **Frio:** líquidos abaixo de 0 °C gastam bateria do traje (nitrogênio 0,8% por segundo, metano 0,7%, amônia 0,15%). No criativo, não.
- **Ácido:** a cada 5 s, um ponto de desgaste na ferramenta que estiver na mão.
- **Objetos caídos:** o que for mais leve que o líquido sobe. Madeira boia na água e afunda no metano.
- **Debaixo do líquido:** o céu some na cor dele conforme a profundidade. Antes aparecia limpo, também na água.
- **Laboratório portátil:** a leitura de um líquido traz densidade e comportamento.

## Frasco amostrador (item 987)

2 vidros + 1 barra de ferro = 3 frascos. Com ele na mão, botão direito olhando para o líquido a até 5 m.

| Cheio de | Para que serve |
|---|---|
| Metano (988) | combustível de fornalha por 90 s, onde o ar tem oxigênio |
| Nitrogênio (989) | botão direito em lava ou enxofre fundido: endurece cerca de 2 m em volta; o frasco volta |
| Amônia (990) | com 1 fibra vegetal, 4 adubos |
| Ácido (991) | 1 ácido sulfúrico |
| Enxofre (992) | 2 enxofre |

Só o de nitrogênio volta vazio; nos outros usos o frasco se perde.

## Onde achar

Nos universos novos há mares de metano-etano e de amônia. Nitrogênio, ácido e enxofre aparecem em poças (nitrogênio em cerca de um mundo em cinco; ácido e enxofre são raros). Criativo: `/tp mar` leva à beira do mar mais próximo ou, sem mar, a uma poça.

## Limites

- O desenho da superfície não muda com a viscosidade.
- Animais e veículos ainda nadam e navegam como em água.
