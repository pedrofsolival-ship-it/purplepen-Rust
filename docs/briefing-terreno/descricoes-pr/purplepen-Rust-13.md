## Resumo

Retira das tabelas de textos os 43 textos do modelo de terreno, que o programa deixou de usar quando o modelo de terreno passou para o repositório [TerrainModel-fork-rust](https://github.com/pedrofsolival-ship-it/TerrainModel-fork-rust) (pedrofsolival-ship-it/purplepen-Rust#12).

## Alterações

- **Ficheiros alterados:** só `crates/pp-core/src/textos/gerados/neutro.rs` (inglês) e `pt.rs` (português). As outras 32 tabelas não tinham estes textos.
- **Textos retirados:** `CommandNameText.ChangeTerrainSettings`, `MiscText.Terrain*`, `UIText.DistanceClimb_Terrain*`, `UIText.DistanceClimb_UncertainContoursLabel`, `UIText.MainFrame_exportTerrainModelMenu_Text`, `UIText.MainFrame_terrainSettingsMenu_Text` e `UIText.TerrainSettings_*`.
- **Cabeçalho das duas tabelas:** tem agora uma nota a dizer que estes textos foram retirados à mão.

## Verificação

- Antes de os retirar, confirmei que nenhum destes textos era usado no código.
- `cargo clippy --workspace --all-targets --features pp-app/galeria`: sem avisos novos. Fica só o aviso que já existia em `add_course.rs`.
- `cargo test --workspace` (Linux): 661 testes passam, 0 falham, 52 ficam ignorados, os mesmos números de antes.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01HnVUz742kuLPZYnfhgnU75
