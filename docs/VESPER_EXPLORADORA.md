# Vesper como exploradora

- Regras sem nada do jogo: `src/scouting.rs` (busca de caminho, nitidez, lugares lembrados). Em jogo: `src/game/scouting.rs`. Painel: `src/rendering/vesper_ui.rs`, em Expedição. O terreno, a geração e o protocolo de rede não mudam.

## Voo de reconhecimento (tecla O)
- Debaixo da terra ou sob um teto, ela procura passagem célula a célula nos blocos carregados (até 26 mil células, 1500 por passo) e voa de verdade até o ponto alcançável mais longe: 48 m de caminho, ou 90 m com o módulo de exploração. Nunca atravessa rocha. A morcega passa por frestas de um bloco; o corpo sintético precisa de dois de altura.
- Enquanto voa, solta raios de som de onde está. As paredes aparecem na tela como no eco do diapasão, azul claro à vista e violeta atrás da rocha, por 40 s. Criaturas só são ouvidas dentro do alcance da voz e sem rocha no meio.
- Ao voltar, conta o caminho livre, água, lava e saída para a superfície, sempre só do trecho por onde passou, e as criaturas.
- Ao ar livre, sobe 26 m, dá uma volta de 24 m de raio, conta os animais por tipo e diz o estado do ecossistema.
- O de novo chama de volta. Depois de um voo ela descansa 12 s. O primeiro voo em cada região de 48 m de caverna vale 10 XP.

## Interferência
- A nitidez vai de 10% a 100% e vale a cada instante do voo. Tiram nitidez: tempestade iônica (60%), elétrica (45%), tremor (70%), tiros (60%), mineração (45%), montanha que canta (30%), anomalia (50%) e campo magnético muito forte (25%); ao ar livre, também poeira e nevasca (50%). Abaixo de 25 m a rocha corta pela metade o efeito das tempestades.
- Menos nitidez encurta a voz e o caminho e faz com que ela perca criaturas. O relato diz o que atrapalhou. Sem ar não há eco, e ela não entra na caverna.

## Observadora
- Avisa quando três ou mais animais ficam em alerta longe do jogador e sem barulho dele, mas só se achar a causa: um predador caçando, um inimigo ou a primeira onda de um terremoto. Sem causa, não inventa.
- Os animais agora sentem a primeira onda de um terremoto forte e se agitam antes do tremor, o que serve de aviso mesmo sem sismógrafo.
- Uma vez por década e região, avisa se os tipos de animais estão sumindo.

## Módulos do corpo sintético
- Itens 978 a 981, feitos com placa de circuito, carcaça de alumínio e mais duas peças. Botão direito encaixa; cabem dois; o painel retira. Só funcionam no corpo sintético, e cada um acende uma luz no quadril dela.
- Exploração: caminho e voz maiores, metade da interferência. Análise: nomeia minérios e inimigos e dá números. Manutenção: 1 ponto de desgaste a cada 6 s na ferramenta mais gasta, com 0,25% da bateria do traje, só acima de 25%. Social: para os animais, o jogador parece 1,7 vez mais longe, e o barulho dele alcança menos.

## Memória dos lugares
- Guarda o chão visto de cima (33 x 33 pontos, 2 m entre eles, com a altura), a copa das árvores, os animais, o estágio da mata e, nas cavernas, as notas da sala. Grava a cada voo e quando o jogador fica 25 s num lugar novo.
- De volta depois de um ano ou mais, ela compara sozinha e conta o que mudou; o painel mostra os dois mapas, com um canto amarelo no que é diferente, e a crônica guarda a frase.
- De cada lugar ficam o primeiro registro e os dois últimos, até 48 no total, compactados no save (`Memory.scenes`). Saves antigos abrem com a memória vazia.

## Limites
- Só enxerga a parte carregada do mundo. O voo não aparece para os outros jogadores. O som dela ainda não foi ouvido por ninguém, só testado como sinal.
