# Ciclo de expedição (01/01/2027)

Base: "200 Teses do Ciclo de Gameplay", "Compêndio de 1000 Itens Funcionais"
e "Protocolo Spiral/Anti-Spiral". A regra que guiou tudo: o jogo deve sempre
responder **o que faço agora, por que, e o que isso permite depois**.

Terreno, ids antigos e saves não mudam. Protocolo de rede `/22`.

## O ciclo
1. **Rumo** mostra o próximo passo do projeto fixado.
2. Coleta no planeta, com o **kit de expedição** contra os perigos dele.
3. Envio ao depósito; a **linha de produção** da Lázaro-09 trabalha de longe.
4. As peças recuperam **módulos** da Lázaro-09 e da SSTO.
5. Cada módulo deixa a próxima expedição mais longa, segura ou rentável.

## Rumo (`recipe_chain.rs`, `game/workshop.rs`, `rendering/route_ui.rs`)
- Aba **Rumo**: AGORA, DEPOIS e LONGE, cada um com o motivo.
- "Fixar" em qualquer receita ou módulo cria um projeto. Só um por vez.
- A cadeia desce do item pronto até a matéria-prima e diz onde consegui-la.
- Conta mochila e depósito juntos; avisa quando o material só está no depósito.
- O passo atual ocupa a linha de objetivo na tela.

## Linha de produção e reciclagem (`production.rs`)
- "Pedir à nave" na aba Fabricação, também do planeta (Shift: cinco lotes).
- 12 s e 0,8 de energia por lote; para com 20 de energia; até 6 pedidos.
- Usa o que a impressora e as bancadas de bordo sabem fazer.
- Cancelar devolve o material do lote em andamento.
- "Desmontar item da mão": devolve 50% das peças (75% com Manutenção).
- A conta usa a receita mais barata do item, para não haver lucro em ciclo.

## Módulos (`ship_modules.rs`, `rendering/workshop_ui.rs`)
| Nave | Módulo | Efeito |
|---|---|---|
| Lázaro-09 | Energia auxiliar | Núcleo recarrega com o jogador no planeta |
| Lázaro-09 | Controle de carga | Envio gasta metade da bateria |
| Lázaro-09 | Recuperação hídrica | Água do núcleo se recompõe |
| Lázaro-09 | Módulo de fabricação | Dois pedidos ao mesmo tempo |
| Lázaro-09 | Sensor planetário | Elementos comuns de cada mundo no mapa |
| Lázaro-09 | Docagem da SSTO | Libera os módulos da SSTO |
| Lázaro-09 | Manutenção | Alinhamento nunca abaixo de 50%; desmonte a 75% |
| Lázaro-09 | Recuperação de emergência | A barra rápida fica com o jogador ao morrer |
| SSTO | Compartimento de carga | Envio grátis a até 15 m |
| SSTO | Módulo de oxigênio | Recarrega O₂ e bateria a até 15 m |
| SSTO | Propulsão reforçada | Empuxo +35%; chamado mais rápido |
| SSTO | Lidar de aproximação | Marca a ruína mais próxima ao pousar |
| SSTO | Campo de abrigo | +2 de proteção a até 15 m |

- Os instalados aparecem na parede acima da carga e no casco da SSTO.
- O **Controlador de bordo** (1416) sai da Eletrônica ou dos baús de ruína.

## Kit de expedição (`expedition_kit.rs`, ids 1400 a 1417)
- 18 itens do Compêndio, todos com receita e uso (botão direito).
- Proteção temporária contra um perigo, oxigênio, bateria, cura, reparo.
- Cápsula de carga envia a mochila sem gastar bateria.
- Sonda meteorológica diz o tempo que vem.
- Item que não faria diferença agora não é gasto.
- O mapa compara os perigos do destino com o traje e sugere o item.

## O que veio de cada documento
| Origem | Estado |
|---|---|
| Tese 57, cadeia de receitas | Feita |
| Tese 59, reciclagem | Feita |
| Tese 60, fila de produção | Feita |
| Nave-mãe e SSTO que evoluem (fase P6) | Feita, 13 módulos |
| Preparação comparada ao destino | Feita |
| Compêndio de 1000 itens | Feito na rodada seguinte; ver `COMPENDIO.md` |
| Ferramentas Mark I a VI (fase P5) | Já existiam |
| Mergulho, sonar e bases | Ver a tabela de teses em `COMPENDIO.md` |

## Limites conhecidos
- A linha de produção não avança com o jogo fechado.
- No multiplayer, módulos e pedidos são de cada jogador.
- A SSTO dos outros jogadores aparece sem módulos.
