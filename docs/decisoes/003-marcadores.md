# 003 · Marcadores com nome

**Problema.** O save guardava só posições, e a leitura cortava a lista em 9 marcadores somando todos os planetas.

**Decisão.** Nome e tipo vão num campo novo, `mark_notes`, ligado à posição. O campo antigo continua igual. O limite passou a ser 24 por planeta e nenhum marcador some sozinho.

**Compatibilidade.** Um save antigo abre sem nomes. Um save novo aberto na versão anterior perde os nomes e, se passar de 9, os marcadores excedentes.
