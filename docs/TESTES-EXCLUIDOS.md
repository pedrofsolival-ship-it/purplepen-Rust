# Testes excluídos deste repositório

Durante a migração, a equivalência com o Purple Pen em C# foi verificada com testes que leem dados que **não vêm neste repositório**: os ficheiros de teste do C# (`TestFiles`), as saídas de referência produzidas pelo programa C# (o «oráculo»), o corpus de eventos congelado e as próprias fontes C# (`.resx`, `.axaml`). Esses dados ficaram no arquivo do projeto de trabalho.

## Testes ativos

Neste repositório, `cargo test --workspace` dá 688 testes a passar, 0 a falhar e 49 ignorados (47 por precisarem da referência C#, listados abaixo, e 2 de `pair_tests.rs` que em Rust são verificações em tempo de compilação).

## Como foram classificados

Correu-se `cargo test --workspace --no-fail-fast` neste repositório sem os dados de referência. Todo o ficheiro de `crates/*/tests/` com pelo menos um teste a falhar por falta desses dados (ou que dependia deles de forma silenciosa) foi retirado. Os testes unitários em `src/` que dependem deles ficaram no código com:

```rust
#[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
```

## Como voltar a correr os testes ignorados

Os caminhos dos dados de referência apontam para a pasta `reference/` na raiz do repositório (excluída pelo `.gitignore`). Quem tiver os dados da migração pode colocá-los aí (`reference/corpus-fase2/...`, `reference/out-fase5/...`, `reference/csharp/TestFiles`, etc.) e correr:

```
cargo test --workspace -- --ignored
```

Os ficheiros de `crates/*/tests/` retirados não estão neste repositório; ficam no histórico do projeto de trabalho.

## Testes unitários ignorados em `src/` (47)

| Ficheiro | N.º | Motivo |
|---|---|---|
| `crates/pp-core/src/change_event.rs` | 6 | Eventos de `corpus-fase2/TestFiles/changeevent` |
| `crates/pp-core/src/distance_climb_report.rs` | 3 | Eventos de `corpus-fase2/TestFiles/courseview` |
| `crates/pp-core/src/event_db/db.rs` | 6 | Eventos de `corpus-fase2/TestFiles/eventdb` |
| `crates/pp-core/src/query_event.rs` | 3 | Eventos de `corpus-fase2/TestFiles/queryevent` |
| `crates/pp-core/src/relay_variations.rs` | 7 | Eventos de `corpus-fase2/TestFiles/relay` |
| `crates/pp-core/src/reports.rs` | 14 | Eventos e relatórios esperados de `corpus-fase2/TestFiles/reports` |
| `crates/pp-ui/src/icones.rs` | 2 | Bitmaps do oráculo C# (`out-fase5/icons`); o segundo gera a página da galeria G5 |
| `crates/pp-ui/src/tema.rs` | 5 | Inventário de estilos do C# (`ui-inventario/out/estilo.tsv`) |
| `crates/pp-terrain/src/levels.rs` | 1 | Medição de tempo sobre `out/sample/terrain/layers.json` |

## Ficheiros de teste retirados

Contagem de testes: testes executados por ficheiro na corrida de classificação (passados, falhados e ignorados); para `tps_haiku.rs` e `pp-render-pilot`, que não chegaram a correr, o número de funções `#[test]`. Total retirado: 1982 testes.

| Ficheiro | N.º de testes | Motivo |
|---|---|---|
| `crates/pp-app-core/tests/main_window_tests.rs` | 6 | Inventário da fase 5 e TestFiles do C# |
| `crates/pp-app/tests/aplicacao.rs` | 9 | Eventos e mapas de TestFiles do C#, corpus ou fontes C# (.axaml, .resx) |
| `crates/pp-app/tests/janelas_5_5b.rs` | 26 | Eventos e mapas de TestFiles do C#, corpus ou fontes C# (.axaml, .resx) |
| `crates/pp-app/tests/janelas_5_5c.rs` | 20 | Eventos e mapas de TestFiles do C#, corpus ou fontes C# (.axaml, .resx) |
| `crates/pp-app/tests/janelas_5_5d.rs` | 23 | Eventos e mapas de TestFiles do C#, corpus ou fontes C# (.axaml, .resx) |
| `crates/pp-app/tests/janelas_5_5e.rs` | 4 | Eventos e mapas de TestFiles do C#, corpus ou fontes C# (.axaml, .resx) |
| `crates/pp-app/tests/janelas_5_6.rs` | 1 | Eventos e mapas de TestFiles do C#, corpus ou fontes C# (.axaml, .resx) |
| `crates/pp-app/tests/janelas_5_7_2.rs` | 10 | Eventos e mapas de TestFiles do C#, corpus ou fontes C# (.axaml, .resx) |
| `crates/pp-app/tests/janelas_pos_g5.rs` | 3 | Eventos e mapas de TestFiles do C#, corpus ou fontes C# (.axaml, .resx) |
| `crates/pp-app/tests/medicao_previsao.rs` | 1 | Medição comparativa com o C# (já ignorado; usa TestFiles do C#) |
| `crates/pp-app/tests/medicao_repouso.rs` | 1 | Medição comparativa com o C# (já ignorado; usa TestFiles do C#) |
| `crates/pp-core/tests/change_event_tests_1.rs` | 54 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-core/tests/change_event_tests_2.rs` | 54 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-core/tests/course_view_tests.rs` | 18 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-core/tests/description_formatter_tests.rs` | 21 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-core/tests/description_localize_tests.rs` | 7 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-core/tests/event_db_tests.rs` | 15 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-core/tests/ppen_roundtrip.rs` | 5 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-core/tests/query_event_tests.rs` | 82 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-core/tests/relay_variations_tests.rs` | 33 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-core/tests/symbol_db_tests.rs` | 6 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-core/tests/textifier_tests.rs` | 20 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-core/tests/textos_resx_tests.rs` | 3 | Lê os .resx das fontes C#; sem elas saltava em silêncio |
| `crates/pp-core/tests/undo_mgr_tests.rs` | 23 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-core/tests/util_tests.rs` | 17 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-core/tests/xml_input_tests.rs` | 4 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-map/tests/map_load_tests.rs` | 1 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-map/tests/map_model_tests.rs` | 14 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-map/tests/map_tests.rs` | 26 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-map/tests/ocad_export_tests.rs` | 2 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-map/tests/ocad_format_tests.rs` | 18 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-map/tests/ocad_import_csharp_tests.rs` | 10 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-map/tests/ocad_import_tests.rs` | 5 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-map/tests/open_mapper_import_csharp_tests.rs` | 65 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-map/tests/openmapper_import_tests.rs` | 16 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-map/tests/projection_tests.rs` | 5 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-map/tests/roundtrip_ocad_tests.rs` | 3 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-map/tests/undo_tests.rs` | 12 | Ficheiros de teste do C# (TestFiles) ou corpus de referência |
| `crates/pp-pdf/tests/convert_pdfs.rs` | 10 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-pdf/tests/pdf_import_tests.rs` | 3 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-pdf/tests/pdf_rendering_tests.rs` | 98 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-pdf/tests/pdf_structure_tests.rs` | 13 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-pdf/tests/pilot_tests.rs` | 5 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-pdf/tests/simple_drawing_tests.rs` | 20 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-proj-pilot/tests/reference.rs` | 3 | Coordenadas de referência calculadas pelo C# |
| `crates/pp-skia/tests/add_control_mode_tests.rs` | 21 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/add_corner_mode_tests.rs` | 4 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/add_remove_gap_mode_tests.rs` | 7 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/bitmap_tests.rs` | 41 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/controller_tests.rs` | 76 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/course_formatter_tests.rs` | 34 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/course_layout_tests.rs` | 5 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/course_obj_highlight_tests.rs` | 131 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/course_obj_render_tests.rs` | 99 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/course_obj_tests.rs` | 67 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/course_printing_tests.rs` | 20 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/course_renderer_tests.rs` | 43 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/create_bitmap_tests.rs` | 11 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/default_mode_tests.rs` | 18 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/description_printing_tests.rs` | 24 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/description_renderer_tests.rs` | 59 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/export_kml_tests.rs` | 4 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/g3_gallery.rs` | 1 | Gera as galerias de aceitação a partir do oráculo C# (já ignorado) |
| `crates/pp-skia/tests/g4_gallery.rs` | 1 | Gera as galerias de aceitação a partir do oráculo C# (já ignorado) |
| `crates/pp-skia/tests/gpx_tests.rs` | 11 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/map_display_tests.rs` | 30 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/map_dump_text_tests.rs` | 2 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/move_all_controls_mode_tests.rs` | 1 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/ocad_creation_tests.rs` | 27 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/openmapper_export_tests.rs` | 1 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/openmapper_roundtrip_render_tests.rs` | 1 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/pdf_course_tests.rs` | 34 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/pdf_map_file_tests.rs` | 4 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/progress_cancel_tests.rs` | 7 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/punchcard_printing_tests.rs` | 8 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/punches_renderer_tests.rs` | 6 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/recording_rendering_tests.rs` | 7 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/rendering_tests.rs` | 186 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/route_gadget_tests.rs` | 8 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/sample_event_pdf_tests.rs` | 1 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/sample_event_render_tests.rs` | 1 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/selection_describer_tests.rs` | 41 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/selection_mgr_tests.rs` | 29 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/simple_drawing_tests.rs` | 14 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/skia_backend_tests.rs` | 53 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/symbol_db_render_tests.rs` | 3 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-skia/tests/topology_formatter_tests.rs` | 8 | Ficheiros de teste do C# e imagens ou PDF de referência do oráculo |
| `crates/pp-terrain/tests/equivalence.rs` | 22 | Resultados de referência do terreno (out/sample/terrain) e corpus |
| `crates/pp-terrain/tests/from_map.rs` | 4 | Resultados de referência do terreno (out/sample/terrain) e corpus |
| `crates/pp-ui/tests/map_viewer_mouse_tests.rs` | 6 | Tabelas do oráculo C# (out-fase5/mapviewer) |
| `crates/pp-ui/tests/map_viewer_tiles_tests.rs` | 1 | Tabelas do oráculo C# (out-fase5/mapviewer) |
| `crates/pp-ui/tests/map_viewer_transform_tests.rs` | 2 | Tabelas do oráculo C# (out-fase5/mapviewer) |
| `crates/pp-pdf/tests/pdf_common/ (módulo comum)` | 0 | Módulo de apoio usado só por ficheiros retirados |
| `crates/pp-skia/tests/controller_common/ (módulo comum)` | 0 | Módulo de apoio usado só por ficheiros retirados |
| `crates/pp-skia/tests/course_format_common/ (módulo comum)` | 0 | Módulo de apoio usado só por ficheiros retirados |
| `crates/pp-skia/tests/course_obj_common/ (módulo comum)` | 0 | Módulo de apoio usado só por ficheiros retirados |
| `crates/pp-skia/tests/export_common/ (módulo comum)` | 0 | Módulo de apoio usado só por ficheiros retirados |
| `crates/pp-skia/tests/printing_common/ (módulo comum)` | 0 | Módulo de apoio usado só por ficheiros retirados |
| `crates/pp-terrain/tests/common/ (módulo comum)` | 0 | Módulo de apoio usado só por ficheiros retirados |
| `crates/pp-terrain/tests/tps_haiku.rs` | 3 | Incluía código do piloto (`pilot/`), que não vem no repositório |
| `crates/pp-render-pilot/` (crate inteiro) | 2 | Piloto da fase 3 (comparação de bibliotecas gráficas), retirado do espaço de trabalho |
