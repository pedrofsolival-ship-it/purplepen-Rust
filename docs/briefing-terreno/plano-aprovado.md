# Retirar o modelo de terreno do Purple Pen e passá-lo para TerrainModel-fork-rust

## Context
O modelo de terreno (cálculo do desnível a partir das curvas de nível) vive hoje no workspace `purplepen-Rust`
(crates `pp-terrain`, cerca de 6800 linhas, e `pp-terrain-cli`) e está ligado ao `pp-core`, ao `pp-app-core` e ao
`pp-app`. O utilizador quer (P1) **mover o código para outro repositório e retirar a funcionalidade por completo
do Purple Pen**, tendo como destino (P4) `pedrofsolival-ship-it/TerrainModel-fork-rust` (público, ainda não
anexado a esta sessão).

## Fase A: levar o código para TerrainModel-fork-rust
1. Anexar o repositório com `add_repo` (access `push`), clonar e inspecionar o conteúdo atual (não apagar nada
   que já lá esteja; se houver conflito de estrutura, parar e perguntar).
2. Extrair `crates/pp-terrain` e `crates/pp-terrain-cli` **com histórico** (`git filter-repo --path ...` num clone
   temporário no scratchpad; alternativa: `git subtree split` por pasta) e juntar ao destino numa branch
   `claude/serene-turing-mck33j`.
3. Criar no destino um `Cargo.toml` de workspace próprio com as dependências do terreno (serde, serde_json, geo,
   rstar, spade, approx, versões iguais às do workspace atual) e lints equivalentes.
4. Dependências internas `pp-dotnet`, `pp-graphics`, `pp-map` (e `pp-skia` em dev): como o `purplepen-Rust` é
   público, declará-las como dependências git fixadas ao commit atual
   (`{ git = "https://github.com/pedrofsolival-ship-it/purplepen-Rust", rev = "<sha>" }`), sem duplicar 44 000
   linhas de código.
5. Levar também a documentação relevante (secção do `README.md`, entradas de `docs/TESTES-EXCLUIDOS.md` sobre o
   terreno) para um README no destino; copiar `LICENSE`/avisos de terceiros aplicáveis.
6. `cargo build` e `cargo test` no destino; commit e push para a branch indicada.

## Fase B: retirar a funcionalidade do purplepen-Rust (branch `claude/serene-turing-mck33j`)
- **Workspace**: remover `crates/pp-terrain` e `crates/pp-terrain-cli` de `members`, do `[workspace.dependencies]`
  e dos `Cargo.toml` de `pp-core`, `pp-app-core`, `pp-app`; atualizar `Cargo.lock`. Rever se `geo`, `rstar`,
  `spade` ficam sem utilizador e retirá-los do workspace.
- **pp-core**: apagar `src/terrain_manager.rs`; no `controller/mod.rs` retirar o campo `terrain_manager`,
  `new_terrain_manager`, `terrain_model()`, `terrain_model_state()`, `analyze_terrain`, `export_terrain_model`,
  `get/set_terrain_settings`, `get_terrain_map_inventory`, `get_terrain_viewer_courses` e os comandos em
  `controller/commands.rs`; retirar `TerrainModelState` de `climb_source.rs` mas **manter o trait `IClimbSource`**
  e `DistanceClimbReport::create_with_climb_source` (genéricos, testados com `MockClimbSource`), passando `None`.
  Retirar `change_terrain_settings` (`change_event.rs`) e `CHANGE_TERRAIN_SETTINGS` (`command_name_text.rs`) e os
  textos do terreno em `textos/gerados/{neutro,pt}.rs`.
- **Ficheiro .ppen**: manter a leitura/escrita do elemento `<terrain>` em `event_db/event.rs` (campos
  `contour_interval`, `index_contour_every`, `terrain_roles`), para que abrir e gravar um evento não apague dados
  existentes. Apenas deixam de ser usados.
- **pp-app-core**: apagar `dialogs/terrain_settings.rs`, `dialogs/terrain_view.rs` e os `pub use` em `dialogs.rs`;
  em `main_window_commands.rs` retirar `ExportTerrainModelCommand`, `TerrainSettingsCommand` e os métodos
  correspondentes; em `distance_climb.rs` retirar `terrain_state` e os `is_terrain_*`/`can_configure_terrain`;
  retirar textos de `ui_text.rs` e as verificações de `lib.rs`. Apagar `tests/terrain_model_tests.rs`,
  `tests/terrain_view_tests.rs` e os casos do terreno em `tests/dialogs_print_export_text_tests.rs`.
- **pp-app**: apagar `janelas/terrain_settings.rs`, `terrain_view.rs`, `terrain_view_2d.rs`, `terrain_view_3d.rs`
  e o registo em `janelas/mod.rs`, `dialogos.rs`, `janela_principal.rs`; retirar os itens de menu em
  `menus_gerados.rs`, as mensagens e o botão "Modelo de terreno..." do painel em `paineis.rs` e os casos
  `TerrainView*` de `galeria.rs`.
- **pp-ui**: retirar `esqueletos/terrain_settings_dialog.rs` e as referências em `distance_climb_panel.rs`,
  `main_window.rs` e `COBERTURA.md`.
- **Documentação**: `README.md` (linha da tabela de crates passa a apontar para o novo repositório),
  `docs/TESTES-EXCLUIDOS.md`, comentário de topo do `Cargo.toml`. Manter `docs/releases/v0.2.1.md` (histórico).
- Comentários que só mencionam o terreno em `pp-map/src/ocad/*` e `pp-dotnet` ficam, ou são ajustados se
  passarem a ser enganadores; `symbols.xml` fica intacto.

Ordem: a Fase A tem de estar concluída e verificada (com o `rev` fixado) antes de apagar seja o que for na Fase B.

## Verificação
- Destino: `cargo build --workspace` e `cargo test --workspace`; `cargo run -p pp-terrain-cli -- --help`.
- Purple Pen: `cargo build --workspace`, `cargo clippy --workspace --all-targets`, `cargo test --workspace`;
  `grep -rni terrain crates` só deve devolver o `<terrain>` do .ppen, `IClimbSource` e comentários históricos.
- Abrir e gravar um .ppen com elemento `<terrain>` (teste existente de `event_db`) e confirmar que se mantém.
- Se possível, arrancar o `pp-app` e confirmar que o painel Distância e desnível funciona sem o botão do terreno.
- Commits nas duas branches `claude/serene-turing-mck33j` e push; sem pull requests salvo pedido expresso.
