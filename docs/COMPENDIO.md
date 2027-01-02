# Compêndio de 1000 itens (01/01/2027)

Os 1000 itens do documento estão no jogo. Cada um tem de onde vir e para que serve.

| Quantos | O que são |
|---|---|
| 51 | já existiam no jogo com outro número; o Compêndio aponta para eles |
| 90 | vêm da natureza: rocha, gelo, mar, plantas e animais |
| 859 | têm receita em uma estação que já existia |
| 722 | fazem algo por si; os demais são material de receita, combustível ou munição |

## Como mudar
- Os dados ficam em `docs/compendio/<categoria>_.txt`, uma linha por item.
- `python tools/compendium.py` confere tudo e escreve `assets/compendium.tsv`.
- Ele recusa item sem origem, sem uso ou com receita impossível.
- O item N do documento tem id **2000 + N - 1**. Ids vão para o save: não reordene.

## O que cada tipo faz
| Tipo | Como usar |
|---|---|
| Amostras | quebre rocha natural, colha plantas, cace ou capture animais |
| Roupas e módulos | botão direito veste; aba Traje mostra e tira. Até 4 módulos |
| Consumíveis | botão direito; não gasta se não faria diferença |
| Ferramentas | como as antigas; algumas rendem mais de um material |
| Armas | botão esquerdo atira, direito mira, R recarrega; empurram, prendem, adormecem, cegam, marcam |
| Leituras | botão direito; gasta bateria e responde no chat ou na bússola |
| Robôs | botão direito solta; até 3 ao mesmo tempo |
| Veículos | botão direito monta e desmonta; gastam bateria |
| Peças de nave | aba Nave; uma por lugar e com limite de massa |
| Aparelhos | coloque no chão; formam uma base (aba Base) |

## Base (`game/base.rs`)
- Aparelhos a até 48 m dividem energia e um estoque.
- Com pouca energia, as máquinas ficam lentas em vez de parar.
- Geradores dependem de sol, vento, mar, água ou calor; há baterias e combustível.
- O material só sai do estoque quando o lote termina: parar não perde nada.
- Cada aparelho diz por que parou: falta X, sem energia, estoque cheio.
- Na sua ausência ela segue por até 6 horas e escreve no diário o que fez.
- Estoque: 300, mais 400 por caixa. O excedente pode subir sozinho à nave.
- Terminais: estoque, fabricação, energia, colônia, pedidos, pesquisa e trocas.
- Pedidos aceitam entrega parcial e pagam experiência e um material raro.
- Defesas: torres, armadilhas, alarmes, repelentes. Abrigos repõem oxigênio.
- Quebrar o último aparelho derruba o estoque no chão.

## Também nesta rodada
- Relatório da última queda (aba Traje): o que mais feriu e o que mudar.
- Marcadores com nome, no atlas (aba Expedição).

## As 200 Teses
Estado avaliado lendo o código e com testes automáticos, **não jogando**.

| Teses | Estado | Onde |
|---|---|---|
| 45 equipamento por missão | Feita | peças da SSTO com lugar e massa |
| 52, 58 utilidade dos materiais | Feita | o compilador recusa item sem uso |
| 53, 54 prospecção e sinal | Feita | leituras de minério, ferro, cristal, camadas, vazios |
| 55 decisões industriais | Feita | máquinas com várias receitas e energia dividida |
| 56, 57, 59, 60 receitas, cadeia, reciclagem, fila | Feita | abas Fabricação, Rumo e Nave |
| 61 tecnologia por observação | Feita | estudar dá experiência e acelera as máquinas da base em até 40% |
| 62, 63, 64, 65 equipamento e traje | Feita | roupas, módulos e proteções |
| 76 marcadores | Parcial | nome, categoria e cor; sem envio a amigos |
| 94, 113, 118 mergulho e pressão | Parcial | pressão por profundidade e equipamento; sem dano a peças |
| 98 rotas interestelares | Parcial | peças barateiam o cruzeiro; rotas continuam iguais |
| 114, 117 perceber e sonar | Feita | ecos com incerteza, rugido e animais em fuga |
| 115 combate com leviatã | Feita | cerca, avisa, investe e cansa; ver `BIOSFERA.md` |
| 116 fuga embaixo d'água | Feita | propulsão, rede, atordoar e se esconder atrás de rocha |
| 125, 126, 127 arsenal e retirada | Feita | efeitos diferentes por arma |
| 130 relatório de combate | Feita | aba Traje |
| 151, 153, 154, 155, 156, 157, 158 base | Feita | aba Base |
| 152 fluxo de itens | Feita | mostra bloqueio e estoque; prioridade de energia por máquina |
| 160 base opcional | Feita | tudo se fabrica também na nave e nas bancadas |
| 162, 163 pedidos | Feita | terminal de pedidos |
| 167 objetivos do que se encontra | Parcial | pedidos e sinais ao pousar |
| demais | Não reavaliadas | 1 a 51, 66 a 93 e outras já tinham sistemas antes ou ficaram de fora |

## Limites conhecidos
- No multiplayer cada jogador cuida dos próprios aparelhos e vê só a sua base.
- Ausência conta no relógio do mundo; com o jogo fechado nada anda.
- Veículos são rápidos e carregam peso, mas não têm física própria.
- Plantas só crescem mais depressa com a base se você está por perto.
- Ícones e faces dos aparelhos são desenhados por regra, não um a um.
- Custos e forças não foram equilibrados jogando.
