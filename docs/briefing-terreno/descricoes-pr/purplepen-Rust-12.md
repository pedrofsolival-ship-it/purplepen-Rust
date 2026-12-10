## Resumo

O modelo de terreno (cálculo do desnível a partir das curvas de nível) sai do Purple Pen e passa para o repositório [TerrainModel-fork-rust](https://github.com/pedrofsolival-ship-it/TerrainModel-fork-rust), com o respetivo histórico.

## Alterações

- **Workspace:** saem os crates `pp-terrain` e `pp-terrain-cli`, bem como as dependências que só eles usavam (`geo`, `rstar`, `spade`, `tiff`).
- **pp-core:** sai o `TerrainManager` e saem os comandos do controlador ligados ao terreno (estado e modelo, definições, inventário do mapa, análise, percursos do visualizador, exportação), assim como `change_terrain_settings`. O relatório Distância e desnível usa só o desnível introduzido à mão.
- **pp-app-core:** saem os diálogos de definições e de visualização do terreno, os comandos `TerrainSettingsCommand` e `ExportTerrainModelCommand` e o estado do terreno no modelo do painel.
- **pp-app:** saem as janelas 2D/3D e a de definições, os itens de menu, as mensagens e o botão do painel Distância e desnível e os casos `TerrainView*` da galeria.
- **pp-ui (esqueletos não compilados) e documentação:** foram atualizados (`README.md`, `docs/TESTES-EXCLUIDOS.md`).

## Mantém-se de propósito

- A leitura e a escrita do elemento `<terrain>` dos ficheiros `.ppen`, para que gravar um evento não apague essas definições. Este código não foi alterado.
- O trait `IClimbSource`: o relatório continua a aceitar uma fonte de desnível opcional.
- As tabelas de textos geradas (34 línguas): os textos do terreno ficam nelas sem uso.

## Verificação

- `cargo build --workspace` e `cargo clippy --workspace --all-targets --features pp-app/galeria`: sem avisos novos. Fica só o aviso que já existia em `add_course.rs`.
- `cargo test --workspace` (Linux): 661 testes passam, 0 falham, 52 ficam ignorados. Antes, os números eram 722 e 53; a diferença são os testes do terreno que saíram.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01HnVUz742kuLPZYnfhgnU75
