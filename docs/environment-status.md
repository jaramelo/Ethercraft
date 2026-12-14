# Ambiente integrado — primeira etapa

`simulation/environment.rs` avança no tick ativo do jogo; pausa congela o
relógio. Cada planeta usa sua seed, período de rotação próprio e longitude
do observador. O céu usa uma cor global variável com dia e clima (não um
shader de scattering). Meteorologia discreta por região/época: claro,
poeira, precipitação corrosiva e nevasca, selecionados por temperatura.

No modo a pé, massa aumenta consumo de oxigênio; frio aumenta consumo de
bateria. Falta de oxigênio, frio sem energia e chuva corrosiva causam dano.
SSTO e nave-mãe suspendem o consumo externo como aproximação de abrigo.
Título mostra O2, bateria, clima, temperatura e dose acumulada.

Limitações: coeficientes são ajustes de gameplay, não fisiologia calibrada.
Ainda não há detecção de abrigo em bases, recarga, persistência destes
recursos, latitude/inclinação axial, transição climática suave, exposição
real a gás/ácido, dano por dose ou integração com sombras do terreno.
O céu orbital também necessita tratamento próprio de vácuo.

Outras frentes pendentes: PBR completo, fauna/flora sistêmicas, fluidos,
partículas compute, áudio espacial, estruturas e propagação de iluminação.
