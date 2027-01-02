# Naves: SSTO e Lázaro-09

Inspirado no que a página do Exoverse descreve (https://www.curseforge.com/minecraft/mc-mods/exo-planet). Código e modelos são deste projeto.

## Teclas

| Onde | Tecla | Efeito |
|---|---|---|
| Assento da SSTO | W S, Espaço, Shift | acelerar, frear, subir, descer |
| | A D | inclinar; no ar a nave vira junto e nivela sozinha |
| | Q E | deslizar de lado |
| | botão esquerdo | canhões, só no espaço |
| | R | pulso até o mundo na mira; R de novo cancela durante a carga |
| | G | pouso automático |
| | H | voltar e acoplar |
| | C | levantar; a nave segura a posição |
| Em pé | W A S D, F, C | andar, usar, sentar |
| Leme da nave-mãe | F, A D, R, J | pegar ou largar, mudar a órbita, pulso, salto até a estrela na mira |

## Partes

- `craft.rs`: propelente, casco, motores e as salas (medidas, obstáculos, pontos de uso).
- `game/cabin.rs`: atitude da nave, andar a bordo, máquinas da nave-mãe.
- `game/space.rs`: mira, pulso, salto, canhões, piratas, asteroides, nave à deriva, estação, resgate.
- `rendering/cabin_art.rs`: interior e tudo que flutua. `rendering/space_hud.rs`: nomes, mira, riscos e balcão.

## Regras

- Decolar gasta 12% de propelente, pousar 5%, o pulso da SSTO 10%; voar gasta aos poucos.
- Acoplada, a SSTO reabastece com a água da nave-mãe. No campo: 2 hidrogênios e 1 água dão 10%.
- Tanque vazio: a nave-mãe puxa a SSTO com 15% da energia dela.
- Batida, entrada rápida demais e tiros tiram casco ou motores. Motor ruim empurra menos.
- Casco em zero: resgate até a nave-mãe, com 25% da energia dela.
- Reparo: 1 carcaça de alumínio (casco) ou 1 motor elétrico (motores) devolve 35%.
- Nave à deriva: sobre três mundos em cada cinco; a carga sai uma vez só e isso fica salvo.
- Estação: uma por sistema, sobre um só mundo; troca itens, repara por 20 ferros, dá pistas.
- Piratas chegam quando a SSTO fica tempo demais longe da nave-mãe.

## Limites

- O mundo é trocado na chegada do pulso, com a tela de carga.
- No multiplayer, piratas, tiros, asteroides quebrados e interiores são só de quem joga.
- Asteroides quebrados voltam ao recarregar o mundo.

## Testar no criativo

`/espaco nave`, `/espaco ssto`, `/espaco estacao`, `/espaco deriva`, `/espaco pedra`, `/espaco pirata`.
