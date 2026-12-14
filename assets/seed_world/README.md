# Seed World — pacote procedural v2

Gerar novamente: `python tools/generate_asset_pack.py` (sem dependências externas).
Todos os desenhos e sons são sintetizados pelo script; sem assets de terceiros.

## Texturas

22 materiais em 64×64, cada um com:
- `*_albedo.png`: RGBA, cor sRGB; partículas têm transparência radial.
- `*_orm.png`: dados lineares: R=oclusão (255), G=roughness, B=metallic.
- `*_emission.png`: máscara linear de emissão, não iluminação já calculada.
- `*_normal.png`: normal tangent-space +Y, dados lineares, derivada do relevo.
- `*_height.png`: relevo relativo em tons de cinza (sem escala física calibrada).

ORM agora varia por pixel; rebaixos escurecem oclusão e painéis apresentam
variação de metalicidade. Partículas têm silhuetas distintas (faísca longa,
cristal em losango, plasma alongado e poeira difusa).
`preview.png` exibe albedos sobre quadriculado; ordem de leitura e caminhos
dos cinco mapas estão em `manifest.json`.
Testar: `python -m unittest discover -s tools -p test_asset_pack.py`.

Categorias: biomas, tronco térmico/folhagem negra/cactoide/musgo,
quatro revestimentos de fauna, quatro líquidos, painéis/anteparas/CRT,
poeira/gelo/plasma/faíscas. Padrões direcionais de fibras, placas e veios.
O ruído fino não garante continuidade perfeita nas bordas.

Quatro paletas de céu 256×128: haze de hidrocarbonetos, enxofre,
atmosfera tênue e noite estrelada. São referências de gradiente, não mapas
esféricos completos nem uma solução física Rayleigh/Mie.

## Som

Quatro WAV mono PCM 16-bit / 22050 Hz / 2 segundos: ventilação do traje,
reator, contato de mineração e alerta estilizado de Geiger.
Possuem fade de entrada/saída; não são loops seamless nem leituras científicas.

## Integração e limites

Os albedos de basalto, regolito férrico, gelo, antepara, painel oxidado e
musgo agora são incorporados ao executável e enviados ao texture array do
terreno por `blocks_textures.rs`. Biomas de classes correspondentes combinam
o detalhe dos PNGs com sua paleta procedural individual. Outros materiais
mantêm o caminho procedural. WAVs e demais PNGs ainda não são carregados.
Mapas ORM necessitam bindings e shader PBR;
emissão necessita iluminação apropriada; transparência dos líquidos exige
pipeline própria. Nenhuma criatura, árvore, chuva ou fluido aparece apenas
por existir uma textura no disco.

Ainda pendentes: spawn e comportamento de fauna/flora, modelo climático e
dia/noite integrado à iluminação, autômato conservativo de líquidos com
gravidade radial, compute particles, áudio espacial e propagação de luz.

Lore de evolução especulativa não é validação científica: musgos e
tardígrados não formam uma linhagem ancestral única, e siphonophora são
cnidários, não anelídeos. Os nomes visuais são propostas ficcionais; massas,
metabolismo e restrições ambientais precisam ser modelados separadamente.
