# 011 · Chão distante: cor média, peças à frente primeiro e divisas seguidas de perto

**Problema.** De 1200 m o chão parecia pontilhado, em voo rápido faltavam peças, e uma tira sumia nas divisas entre regiões do planeta.

**Decisão.**
- A cor de uma célula distante tende à média do seu entorno entre 120 e 600 m.
- Em voo rápido o nível mais fino espera, as peças à frente vêm primeiro e as esquecidas dão lugar.
- A escolha das peças segue cada divisa a cada 128 m, dos dois lados.
- Vidro visto de longe tem a cor do ar: antes era preto.

**Custo.** A cor viaja nos 16 bits altos do índice de textura: o limite passa a ser 65 mil texturas.

**Provas.** `no_strip_of_land_is_forgotten_at_the_seams` e as medidas de `docs/audits/gameplay_baseline.md`.
