# Avisos de terceiros (Third-party notices)

Este ficheiro reúne os componentes de terceiros do porte para Rust do Purple Pen e o estado das respetivas licenças. Foi preparado a partir do levantamento feito durante a migração (dezembro de 2026). **Nada do que aqui consta teve validação jurídica.**

*English summary: third-party components of the Rust port of Purple Pen and the state of their licences. Several items are still open (see «Pendências»); none of this has had legal review.*

## Pendências (por resolver antes de uma distribuição)

> **Atenção:** os pontos seguintes estão em aberto e não tiveram validação jurídica.

1. **DotSpatial (LGPL-2.1):** o ficheiro `crates/pp-map/src/projection/omerc_dotspatial.rs` é derivado de `HotineObliqueMercatorAzimuthCenter.cs` da biblioteca DotSpatial.Projections. Na cópia usada pelo Purple Pen em C#, a biblioteca traz o texto da LGPL-2.1, mas os cabeçalhos dos ficheiros C# referem a licença MIT, com uma nota de histórico que diz ter passado a LGPL. O ficheiro Rust tem agora um aviso no cabeçalho a tratá-lo como LGPL-2.1 até a licença ser esclarecida; manter, isolar numa crate própria ou reescrever continua por decidir.
2. **PDFium:** o programa carrega em tempo de execução uma biblioteca PDFium (versão chromium/8100; `pdfium.dll` no Windows). O binário **não vem neste repositório**. O `pdfium.dll` usado na migração é idêntico (mesmo MD5) ao do pacote NuGet `bblanchon.pdfium.win32` 157.0.8100 (projeto https://github.com/bblanchon/pdfium-binaries). O workflow de release (`.github/workflows/release.yml`) descarrega esse mesmo pacote do nuget.org e confirma o SHA-256 do `.nupkg` antes de o incluir no instalador. Licenças, com os textos em `licenses/` (descarregados das fontes oficiais em 2026-12-09): PDFium, licença de tipo BSD, «Copyright 2014 The PDFium Authors» (`licenses/PDFium-LICENSE.txt`, de https://pdfium.googlesource.com/pdfium/+/refs/heads/main/LICENSE, que inclui também o texto da Apache 2.0); empacotamento pdfium-binaries, licença MIT (`licenses/pdfium-binaries-LICENSE.txt`; o pacote NuGet declara Apache-2.0). Por verificar: as licenças das bibliotecas de terceiros compiladas dentro do PDFium (zlib, FreeType, ICU e outras), que os arquivos do pdfium-binaries trazem numa pasta `licenses/`.
3. **Tipos de letra da interface (SIL Open Font License 1.1):** `crates/pp-ui/assets/fonts/` contém Inter (Copyright 2020 The Inter Project Authors) e Source Sans 3 (Copyright 2023 Adobe, com o nome reservado «Source»). A licença OFL 1.1 consta da tabela «name» dos ficheiros; o texto integral está em `crates/pp-ui/assets/fonts/OFL.txt` (cópia do OFL.txt da crate epaint_default_fonts 0.37.0) e é instalado com o programa. Resolvido.
4. **Anos de copyright do Purple Pen:** o `license.htm` original indica 2006-2007; os cabeçalhos dos ficheiros C# indicam sobretudo 2006-2008 (e outros anos em ficheiros isolados). O `LICENSE` deste repositório reproduz o texto do `license.htm`.

## Componentes

| Componente | Onde | Licença | Notas |
|---|---|---|---|
| Purple Pen (C#), de Peter Golde | código de origem do porte | BSD de 3 cláusulas | Ver `LICENSE` |
| Recursos do Purple Pen (ícones, imagens da barra de ferramentas e das picotagens, evento de exemplo) | `assets/` | BSD de 3 cláusulas (Purple Pen) | Copiados das fontes C# |
| Roboto, Roboto Condensed | `assets/fonts/` | Apache-2.0 | Texto em `assets/fonts/LICENSE.txt` |
| TeX Gyre Pagella | `assets/fonts/` | GUST Font License (GFL) 1.0, equivalente à LPPL 1.3c ou posterior | Texto em `assets/fonts/GUST-FONT-LICENSE.txt` (de https://www.gust.org.pl/projects/e-foundry/licenses; licença indicada em https://ctan.org/pkg/tex-gyre-pagella) |
| Inter, Source Sans 3 | `crates/pp-ui/assets/fonts/` | SIL OFL 1.1 | Texto em `OFL.txt` (pendência 3 resolvida) |
| DotSpatial.Projections (derivado) | `crates/pp-map/src/projection/omerc_dotspatial.rs` | LGPL-2.1 ou MIT (por decidir) | Ver pendência 1 |
| Tabelas de dados do Purple Pen (`symbols.xml`, `swopsamples.dat`, imagens do OCAD Toolbox, `AuthorityCodeToProj4.ds`) | `crates/pp-core/data/`, `crates/pp-map/data/` | Como o Purple Pen | Copiadas das fontes C# |
| PDFium chromium/8100 | não incluído (instalador: sim) | BSD (PDFium); MIT (pdfium-binaries) | `licenses/`; ver pendência 2 |
| Binários pré-compilados do Skia (via `skia-safe`) | descarregados pelo `cargo` na compilação | BSD de 3 cláusulas (Skia) | Não vêm no repositório |
| `rfd` 0.17.2 (diálogos de ficheiros do sistema) | `Cargo.lock` | MIT | Acrescentado em 2026-12-14 a pedido do utilizador; traz `pollster` |
| Crates Rust (crates.io) | `Cargo.lock` | ver tabelas abaixo | 430 pacotes de registo |

## Crates Rust

Levantamento automático do campo `license` de cada pacote do `Cargo.lock`, a partir das fontes locais do registo do `cargo` (2026-12-03). Os pacotes do próprio espaço de trabalho (`pp-*`) ficam de fora. Depois do levantamento, saiu do espaço de trabalho o crate `pp-render-pilot` (piloto), sem alteração das dependências de terceiros.

### Contagem por licença (pacotes com fonte local)

| Licença (campo `license` do Cargo.toml) | Nº de pacotes |
|---|---|
| MIT OR Apache-2.0 | 204 |
| MIT | 103 |
| Apache-2.0 OR MIT | 38 |
| MIT/Apache-2.0 | 17 |
| Apache-2.0 | 11 |
| Zlib OR Apache-2.0 OR MIT | 8 |
| MIT OR Apache-2.0 OR Zlib | 6 |
| Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | 5 |
| Unlicense OR MIT | 5 |
| BSD-3-Clause | 3 |
| Zlib | 3 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | 2 |
| Apache-2.0/MIT | 2 |
| BSD-2-Clause OR Apache-2.0 OR MIT | 2 |
| BSD-3-Clause OR Apache-2.0 | 2 |
| BSD-3-Clause OR MIT OR Apache-2.0 | 2 |
| BSL-1.0 | 2 |
| ISC | 2 |
| MIT OR Zlib OR Apache-2.0 | 2 |
| Unlicense/MIT | 2 |
| (Apache-2.0 OR MIT) AND BSD-3-Clause | 1 |
| (MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0 | 1 |
| 0BSD OR MIT OR Apache-2.0 | 1 |
| Apache-2.0 AND MIT | 1 |
| Apache-2.0 OR BSL-1.0 | 1 |
| Apache-2.0 OR GPL-2.0-only | 1 |
| BSD-2-Clause | 1 |
| MIT / Apache-2.0 | 1 |
| MIT OR Apache-2.0 OR LGPL-2.1-or-later | 1 |

### A rever

Inclui tudo o que não seja exclusivamente MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, Zlib, ISC, Unicode-3.0, Unicode-DFS-2016, 0BSD, CC0-1.0 ou BSL-1.0. Expressões OR com alternativa não permissiva também ficam aqui, por cautela, para decisão humana.

| Nome | Versão | Licença | Motivo |
|---|---|---|---|
| aho-corasick | 1.1.5 | Unlicense OR MIT | termo fora da lista permissiva: Unlicense |
| byteorder | 1.5.0 | Unlicense OR MIT | termo fora da lista permissiva: Unlicense |
| byteorder-lite | 0.1.0 | Unlicense OR MIT | termo fora da lista permissiva: Unlicense |
| epaint_default_fonts | 0.37.0 | (MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0 | termo fora da lista permissiva: OFL-1.1 |
| linux-raw-sys | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | termo fora da lista permissiva: LLVM-exception |
| linux-raw-sys | 0.4.15 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | termo fora da lista permissiva: LLVM-exception |
| memchr | 2.8.3 | Unlicense OR MIT | termo fora da lista permissiva: Unlicense |
| r-efi | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | termo fora da lista permissiva: LGPL-2.1-or-later |
| rustix | 0.38.44 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | termo fora da lista permissiva: LLVM-exception |
| rustix | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | termo fora da lista permissiva: LLVM-exception |
| same-file | 1.0.6 | Unlicense/MIT | termo fora da lista permissiva: Unlicense |
| self_cell | 1.3.0 | Apache-2.0 OR GPL-2.0-only | termo fora da lista permissiva: GPL-2.0-only |
| walkdir | 2.5.1 | Unlicense/MIT | termo fora da lista permissiva: Unlicense |
| wasi | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | termo fora da lista permissiva: LLVM-exception |
| winapi-util | 0.1.11 | Unlicense OR MIT | termo fora da lista permissiva: Unlicense |

### Acrescentados depois do levantamento: atualização automática (2026-12-10)

Pacotes que entraram no `Cargo.lock` com `ureq`, `rustls` (fornecedor `ring`, verificação pelo sistema) e `sha2`. As licenças foram lidas do campo `license` das fontes locais. Os pacotes de outras plataformas (Windows e macOS) não têm fonte local aqui e ficam por confirmar.

| Nome | Versão | Licença |
|---|---|---|
| base64 | 0.23.1 | MIT OR Apache-2.0 |
| block-buffer | 0.12.2 | MIT OR Apache-2.0 |
| const-oid | 0.10.3 | Apache-2.0 OR MIT |
| core-foundation | 0.10.1 | por confirmar (só macOS) |
| digest | 0.11.3 | MIT OR Apache-2.0 |
| http | 1.6.0 | MIT OR Apache-2.0 |
| httparse | 1.10.1 | MIT OR Apache-2.0 |
| openssl-probe | 0.2.2 | MIT OR Apache-2.0 |
| ring | 0.17.14 | Apache-2.0 AND ISC |
| rustls | 0.23.48 | Apache-2.0 OR ISC OR MIT |
| rustls-native-certs | 0.8.5 | Apache-2.0 OR ISC OR MIT |
| rustls-pki-types | 1.16.0 | MIT OR Apache-2.0 |
| rustls-platform-verifier | 0.7.1 | MIT OR Apache-2.0 |
| rustls-platform-verifier-android | 0.2.0 | por confirmar (só Android) |
| rustls-webpki | 0.103.17 | ISC |
| schannel | 0.1.31 | por confirmar (só Windows) |
| security-framework | 3.7.0 | por confirmar (só macOS) |
| security-framework-sys | 2.17.0 | por confirmar (só macOS) |
| sha2 | 0.11.3 | MIT OR Apache-2.0 |
| subtle | 2.6.1 | BSD-3-Clause |
| untrusted | 0.9.0 | ISC |
| ureq | 3.6.0 | MIT OR Apache-2.0 |
| ureq-proto | 0.7.2 | MIT OR Apache-2.0 |
| utf8-zero | 0.8.1 | MIT OR Apache-2.0 |
| webpki-root-certs | 1.0.12 | por confirmar (sem fonte local) |
| zeroize | 1.9.2 | Apache-2.0 OR MIT |

### Tabela completa

| Nome | Versão | Licença | Ficheiros de licença |
|---|---|---|---|
| accesskit | 0.25.2 | MIT OR Apache-2.0 | nenhum |
| accesskit_atspi_common | 0.21.1 | MIT OR Apache-2.0 | nenhum |
| accesskit_consumer | 0.39.2 | MIT OR Apache-2.0 | nenhum |
| accesskit_ios | 0.2.2 | MIT OR Apache-2.0 | nenhum |
| accesskit_macos | 0.27.2 | MIT OR Apache-2.0 | nenhum |
| accesskit_unix | 0.24.1 | MIT OR Apache-2.0 | nenhum |
| accesskit_windows | 0.35.2 | MIT OR Apache-2.0 | nenhum |
| accesskit_winit | 0.34.2 | Apache-2.0 | nenhum |
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | LICENSE-0BSD, LICENSE-APACHE, LICENSE-MIT |
| aes | 0.9.4 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| ahash | 0.8.14 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| aho-corasick | 1.1.5 | Unlicense OR MIT | COPYING, LICENSE-MIT, UNLICENSE |
| allocator-api2 | 0.2.21 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| android_system_properties | 0.1.6 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| android-activity | 0.6.1 | MIT OR Apache-2.0 | LICENSE, LICENSE-APACHE, LICENSE-MIT |
| android-properties | 0.2.2 | MIT | LICENSE |
| approx | 0.5.1 | Apache-2.0 | LICENSE |
| arboard | 3.7.0 | MIT OR Apache-2.0 | LICENSE-APACHE.txt, LICENSE-MIT.txt |
| arrayref | 0.3.9 | BSD-2-Clause | LICENSE |
| arrayvec | 0.7.8 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| as-raw-xcb-connection | 1.0.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| async-broadcast | 0.7.2 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| async-channel | 2.5.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| async-executor | 1.14.1 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| async-io | 2.6.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| async-lock | 3.5.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| async-process | 2.5.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| async-recursion | 1.2.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| async-signal | 0.2.14 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| async-task | 4.7.1 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| async-trait | 0.1.92 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| atomic-waker | 1.1.2 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT, LICENSE-THIRD-PARTY |
| atspi | 0.29.0 | Apache-2.0 OR MIT | LICENSE-APACHE2.txt, LICENSE-MIT.txt |
| atspi-common | 0.13.0 | Apache-2.0 OR MIT | LICENSE-APACHE2.txt, LICENSE-MIT.txt |
| atspi-proxies | 0.13.0 | Apache-2.0 OR MIT | LICENSE-APACHE2.txt, LICENSE-MIT.txt |
| autocfg | 1.5.1 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| bindgen | 0.73.2 | BSD-3-Clause | LICENSE |
| bitflags | 1.3.2 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| bitflags | 2.13.2 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| block2 | 0.5.1 | MIT | nenhum |
| block2 | 0.6.2 | MIT | nenhum |
| blocking | 1.7.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| block-padding | 0.4.2 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| bumpalo | 3.20.4 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| bytemuck | 1.25.2 | Zlib OR Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT, LICENSE-ZLIB |
| bytemuck_derive | 1.12.1 | Zlib OR Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT, LICENSE-ZLIB |
| byteorder | 1.5.0 | Unlicense OR MIT | COPYING, LICENSE-MIT, UNLICENSE |
| byteorder-lite | 0.1.0 | Unlicense OR MIT | LICENSE-MIT, UNLICENSE |
| bytes | 1.12.2 | MIT | LICENSE |
| calloop | 0.13.0 | MIT | LICENSE.txt |
| calloop | 0.14.5 | MIT | LICENSE.txt |
| calloop-wayland-source | 0.3.0 | MIT | LICENSE.txt |
| calloop-wayland-source | 0.4.1 | MIT | LICENSE.txt |
| cbc | 0.2.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| cc | 1.11.2 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| cexpr | 0.6.0 | Apache-2.0/MIT | LICENSE-APACHE, LICENSE-MIT |
| cfg_aliases | 0.2.2 | MIT | LICENSE, NOTICES.md |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| cgl | 0.3.2 | MIT / Apache-2.0 | COPYING, LICENSE-APACHE, LICENSE-MIT |
| chrono | 0.4.45 | MIT OR Apache-2.0 | LICENSE.txt |
| cipher | 0.5.2 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| clang-sys | 1.9.1 | Apache-2.0 | LICENSE.txt |
| clipboard-win | 5.4.3 | BSL-1.0 | nenhum |
| color | 0.3.3 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| color_quant | 1.1.0 | MIT | LICENSE |
| combine | 4.6.9 | MIT | LICENSE |
| concurrent-queue | 2.5.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| console_error_panic_hook | 0.1.7 | Apache-2.0/MIT | LICENSE-APACHE, LICENSE-MIT |
| console_log | 1.1.0 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| core_detect | 1.0.0 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| core_maths | 0.1.1 | MIT | LICENSE |
| core-foundation | 0.9.4 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| core-foundation-sys | 0.8.7 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| core-graphics | 0.23.2 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| core-graphics-types | 0.1.3 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| cpubits | 0.1.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| cpufeatures | 0.3.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| crc32fast | 1.5.5 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| crossbeam-deque | 0.8.8 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| crossbeam-epoch | 0.9.21 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| crossbeam-utils | 0.8.23 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| crunchy | 0.2.4 | MIT | LICENSE |
| crypto-common | 0.2.2 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| cursor-icon | 1.2.0 | MIT OR Apache-2.0 OR Zlib | LICENSE-APACHE, LICENSE-MIT, LICENSE-ZLIB |
| dispatch | 0.2.0 | MIT | nenhum |
| dispatch2 | 0.3.1 | Zlib OR Apache-2.0 OR MIT | nenhum |
| dlib | 0.5.3 | MIT | LICENSE.txt |
| document-features | 0.2.12 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| downcast-rs | 1.2.1 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| dpi | 0.1.2 | Apache-2.0 AND MIT | LICENSE, LICENSE-LIBM-MIT |
| earcut | 0.4.5 | ISC | LICENSE.txt |
| ecolor | 0.37.0 | MIT OR Apache-2.0 | nenhum |
| eframe | 0.37.0 | MIT OR Apache-2.0 | nenhum |
| egui | 0.37.0 | MIT OR Apache-2.0 | nenhum |
| egui_glow | 0.37.0 | MIT OR Apache-2.0 | nenhum |
| egui-winit | 0.37.0 | MIT OR Apache-2.0 | nenhum |
| either | 1.19.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| emath | 0.37.0 | MIT OR Apache-2.0 | nenhum |
| encoding_rs | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause | LICENSE-APACHE, LICENSE-MIT, LICENSE-WHATWG |
| endi | 1.1.1 | MIT | LICENSE-MIT |
| enumflags2 | 0.7.12 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| enumflags2_derive | 0.7.12 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| epaint | 0.37.0 | MIT OR Apache-2.0 | nenhum |
| epaint_default_fonts | 0.37.0 | (MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0 | nenhum |
| equivalent | 1.0.3 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| errno | 0.3.15 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| error-code | 3.4.0 | BSL-1.0 | LICENSE |
| euclid | 0.22.14 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| event-listener | 5.4.2 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| event-listener-strategy | 0.5.4 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| fastrand | 2.5.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| fax | 0.2.7 | MIT | LICENSE |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| fearless_simd | 0.4.1 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| filetime | 0.2.29 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| find-msvc-tools | 0.1.15 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| flate2 | 1.1.11 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| float_next_after | 2.0.0 | MIT | LICENSE |
| foldhash | 0.2.0 | Zlib | LICENSE |
| font-types | 0.12.7 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| foreign-types | 0.5.0 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| foreign-types-macros | 0.2.4 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| foreign-types-shared | 0.3.1 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| futures-core | 0.3.34 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| futures-io | 0.3.34 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| futures-lite | 2.6.1 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT, LICENSE-THIRD-PARTY |
| futures-macro | 0.3.34 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| futures-task | 0.3.34 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| futures-util | 0.3.34 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| geo | 0.33.1 | MIT OR Apache-2.0 | nenhum |
| geographiclib-rs | 0.2.7 | MIT | LICENSE |
| geo-types | 0.7.20 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| gethostname | 1.1.0 | Apache-2.0 | LICENSE |
| getrandom | 0.2.17 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| getrandom | 0.4.3 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| gif | 0.14.2 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| gl_generator | 0.14.0 | Apache-2.0 | nenhum |
| glifo | 0.3.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| glob | 0.3.4 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| glow | 0.17.0 | MIT OR Apache-2.0 OR Zlib | LICENSE-APACHE, LICENSE-MIT, LICENSE-ZLIB |
| glutin | 0.32.3 | Apache-2.0 | LICENSE |
| glutin_egl_sys | 0.7.1 | Apache-2.0 | LICENSE |
| glutin_wgl_sys | 0.6.1 | Apache-2.0 | LICENSE |
| glutin-winit | 0.5.0 | MIT | LICENSE |
| guillotiere | 0.7.0 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| half | 2.7.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| harfrust | 0.12.0 | MIT | LICENSE |
| hash32 | 0.3.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| hashbrown | 0.16.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| hashbrown | 0.17.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| heapless | 0.8.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| heapless | 0.9.3 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| heck | 0.5.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| hermit-abi | 0.5.3 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| hex | 0.4.3 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| hybrid-array | 0.4.15 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| i_float | 1.16.0 | MIT | LICENSE |
| i_key_sort | 0.10.3 | MIT | nenhum |
| i_overlay | 4.5.2 | MIT OR Apache-2.0 | nenhum |
| i_shape | 1.18.0 | MIT | LICENSE |
| i_tree | 0.18.0 | MIT | LICENSE |
| iana-time-zone | 0.1.65 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| iana-time-zone-haiku | 0.1.2 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| image | 0.25.10 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| image-webp | 0.2.4 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| indexmap | 2.14.2 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| inout | 0.2.6 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| itertools | 0.15.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| itoa | 1.0.19 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| jni | 0.22.4 | MIT OR Apache-2.0 | nenhum |
| jni-macros | 0.22.4 | MIT OR Apache-2.0 | nenhum |
| jni-sys | 0.3.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| jni-sys | 0.4.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| jni-sys-macros | 0.4.1 | MIT OR Apache-2.0 | nenhum |
| jobserver | 0.1.35 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| js-sys | 0.3.107 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| khronos_api | 3.1.0 | Apache-2.0 | nenhum |
| kurbo | 0.13.1 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| libc | 0.2.191 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| libloading | 0.8.9 | ISC | LICENSE |
| libm | 0.2.16 | MIT | LICENSE.txt |
| libredox | 0.1.25 | MIT | LICENSE |
| linebender_resource_handle | 0.1.1 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| linux-raw-sys | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-Apache-2.0_WITH_LLVM-exception, LICENSE-MIT |
| linux-raw-sys | 0.4.15 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-Apache-2.0_WITH_LLVM-exception, LICENSE-MIT |
| litrs | 1.1.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| lock_api | 0.4.14 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| log | 0.4.35 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| maybe-owned | 0.3.4 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| memchr | 2.8.3 | Unlicense OR MIT | COPYING, LICENSE-MIT, UNLICENSE |
| memmap2 | 0.9.12 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| memoffset | 0.9.1 | MIT | LICENSE |
| minimal-lexical | 0.2.1 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT, LICENSE.md |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 | LICENSE, LICENSE-APACHE.md, LICENSE-MIT.md, LICENSE-ZLIB.md |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 | LICENSE, LICENSE-APACHE.md, LICENSE-MIT.md, LICENSE-ZLIB.md |
| moxcms | 0.8.1 | BSD-3-Clause OR Apache-2.0 | LICENSE-APACHE.md, LICENSE.md |
| multiversion_no_op | 1.0.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| ndk | 0.9.0 | MIT OR Apache-2.0 | nenhum |
| ndk-context | 0.1.1 | MIT OR Apache-2.0 | nenhum |
| ndk-sys | 0.6.0+11769913 | MIT OR Apache-2.0 | nenhum |
| nohash-hasher | 0.2.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| nom | 7.1.3 | MIT | LICENSE |
| num_enum | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-BSD, LICENSE-MIT |
| num_enum_derive | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-BSD, LICENSE-MIT |
| num-traits | 0.2.19 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| objc2 | 0.5.3 | MIT | nenhum |
| objc2 | 0.6.5 | MIT | nenhum |
| objc2-app-kit | 0.2.2 | MIT | nenhum |
| objc2-app-kit | 0.3.2 | Zlib OR Apache-2.0 OR MIT | nenhum |
| objc2-cloud-kit | 0.2.2 | MIT | nenhum |
| objc2-contacts | 0.2.2 | MIT | nenhum |
| objc2-core-data | 0.2.2 | MIT | nenhum |
| objc2-core-foundation | 0.3.2 | Zlib OR Apache-2.0 OR MIT | nenhum |
| objc2-core-graphics | 0.3.2 | Zlib OR Apache-2.0 OR MIT | nenhum |
| objc2-core-image | 0.2.2 | MIT | nenhum |
| objc2-core-location | 0.2.2 | MIT | nenhum |
| objc2-encode | 4.1.0 | MIT | nenhum |
| objc2-foundation | 0.2.2 | MIT | nenhum |
| objc2-foundation | 0.3.2 | MIT | nenhum |
| objc2-io-surface | 0.3.2 | Zlib OR Apache-2.0 OR MIT | nenhum |
| objc2-link-presentation | 0.2.2 | MIT | nenhum |
| objc2-metal | 0.2.2 | MIT | nenhum |
| objc2-quartz-core | 0.2.2 | MIT | nenhum |
| objc2-symbols | 0.2.2 | MIT | nenhum |
| objc2-ui-kit | 0.2.2 | MIT | nenhum |
| objc2-ui-kit | 0.3.2 | Zlib OR Apache-2.0 OR MIT | nenhum |
| objc2-uniform-type-identifiers | 0.2.2 | MIT | nenhum |
| objc2-user-notifications | 0.2.2 | MIT | nenhum |
| objc-sys | 0.3.5 | MIT | nenhum |
| once_cell | 1.21.4 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| orbclient | 0.3.55 | MIT | LICENSE |
| ordered-float | 5.5.1 | MIT | LICENSE-MIT |
| ordered-stream | 0.2.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| parking | 2.2.1 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT, LICENSE-THIRD-PARTY |
| parking_lot | 0.12.5 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| parking_lot_core | 0.9.12 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| pdfium-render | 0.9.5 | MIT OR Apache-2.0 | LICENSE.md |
| pdf-writer | 0.15.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| peniko | 0.6.1 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| phf | 0.14.0 | MIT | LICENSE |
| phf_generator | 0.14.0 | MIT | LICENSE |
| phf_macros | 0.14.0 | MIT | LICENSE |
| phf_shared | 0.14.0 | MIT | LICENSE |
| pin-project | 1.2.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| pin-project-internal | 1.2.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| pin-project-lite | 0.2.17 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| piper | 0.2.5 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| piston-float | 1.0.1 | MIT | LICENSE |
| pkg-config | 0.3.34 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| plain | 0.2.3 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| png | 0.18.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| polling | 3.11.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| polycool | 0.4.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| prettyplease | 0.3.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| proc-macro-crate | 3.5.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| profiling | 1.0.18 | MIT OR Apache-2.0 | nenhum |
| proj4rs | 0.3.0 | MIT OR Apache-2.0 | nenhum |
| proj4rs-geodesic | 0.2.0 | MIT OR Apache-2.0 | nenhum |
| pxfm | 0.1.30 | BSD-3-Clause OR Apache-2.0 | LICENSE-APACHE.md, LICENSE.md |
| quick-error | 2.0.1 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| quick-xml | 0.41.0 | MIT | LICENSE-MIT.md |
| quick-xml | 0.42.0 | MIT | LICENSE-MIT.md |
| quote | 1.0.47 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| rand | 0.10.3 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| rand_core | 0.10.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| rand_pcg | 0.10.2 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| raw-window-handle | 0.6.2 | MIT OR Apache-2.0 OR Zlib | LICENSE-APACHE.md, LICENSE-MIT.md, LICENSE-ZLIB.md |
| rayon | 1.12.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| rayon-core | 1.13.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| read-fonts | 0.41.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| redox_syscall | 0.4.1 | MIT | LICENSE |
| redox_syscall | 0.5.18 | MIT | LICENSE |
| redox_syscall | 0.9.5 | MIT | LICENSE |
| r-efi | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | nenhum |
| regex | 1.13.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| regex-automata | 0.4.18 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| regex-syntax | 0.8.11 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| robust | 1.2.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| rstar | 0.12.2 | MIT OR Apache-2.0 | nenhum |
| rstar | 0.14.0 | MIT OR Apache-2.0 | nenhum |
| rustc_version | 0.4.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| rustc-hash | 2.1.3 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| rustix | 0.38.44 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-Apache-2.0_WITH_LLVM-exception, LICENSE-MIT |
| rustix | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-Apache-2.0_WITH_LLVM-exception, LICENSE-MIT |
| rustversion | 1.0.23 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| rustybuzz | 0.20.1 | MIT | LICENSE |
| ryu | 1.0.23 | Apache-2.0 OR BSL-1.0 | LICENSE-APACHE, LICENSE-BOOST |
| same-file | 1.0.6 | Unlicense/MIT | COPYING, LICENSE-MIT, UNLICENSE |
| scoped-tls | 1.0.1 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| self_cell | 1.3.0 | Apache-2.0 OR GPL-2.0-only | LICENSE-APACHE, LICENSE-GPLv2 |
| semver | 1.0.28 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| send_wrapper | 0.6.0 | MIT/Apache-2.0 | LICENSE-APACHE.txt, LICENSE-MIT.txt |
| serde | 1.0.229 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| serde_core | 1.0.229 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| serde_repr | 0.1.21 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| serde_spanned | 1.1.3 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| shlex | 2.0.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| sif-itree | 0.4.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| signal-hook-registry | 1.4.8 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| simd_cesu8 | 1.2.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| simd-adler32 | 0.3.10 | MIT | LICENSE.md |
| simdutf8 | 0.1.5 | MIT OR Apache-2.0 | LICENSE-Apache, LICENSE-MIT |
| siphasher | 1.0.4 | MIT OR Apache-2.0 | COPYING, LICENSE-APACHE, LICENSE-MIT |
| skia-bindings | 0.157.0 | MIT | nenhum |
| skia-safe | 0.157.0 | MIT | nenhum |
| skrifa | 0.44.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| slab | 0.4.12 | MIT | LICENSE |
| slotmap | 1.1.1 | Zlib | LICENSE |
| smallvec | 1.16.5 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| smithay-client-toolkit | 0.19.2 | MIT | LICENSE.txt |
| smithay-client-toolkit | 0.20.0 | MIT | LICENSE.txt |
| smithay-clipboard | 0.7.3 | MIT | LICENSE |
| smol_str | 0.2.2 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| spade | 2.15.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| stable_deref_trait | 1.2.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| static_assertions | 1.1.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| strict-num | 0.1.1 | MIT | LICENSE |
| subsetter | 0.2.6 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT, NOTICE |
| syn | 2.0.119 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| syn | 3.0.10 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| tar | 0.4.46 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| tempfile | 3.27.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| thiserror | 1.0.69 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| thiserror-impl | 1.0.69 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| tiff | 0.11.3 | MIT | LICENSE |
| tiny-skia | 0.12.0 | BSD-3-Clause | LICENSE |
| tiny-skia-path | 0.12.0 | BSD-3-Clause | LICENSE |
| tokio | 1.54.1 | MIT | LICENSE |
| toml | 1.2.1+spec-1.1.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| toml_datetime | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| toml_edit | 0.25.19+spec-1.1.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| toml_parser | 1.1.5+spec-1.1.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| toml_writer | 1.2.0+spec-1.1.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| tracing | 0.1.44 | MIT | LICENSE |
| tracing-attributes | 0.1.31 | MIT | LICENSE |
| tracing-core | 0.1.36 | MIT | LICENSE |
| ttf-parser | 0.25.1 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| typenum | 1.20.1 | MIT OR Apache-2.0 | LICENSE, LICENSE-APACHE, LICENSE-MIT |
| uds_windows | 1.2.1 | MIT | LICENSE |
| unicode-bidi-mirroring | 0.4.0 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| unicode-ccc | 0.4.0 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| unicode-general-category | 1.1.0 | Apache-2.0 | LICENSE |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | LICENSE-APACHE, LICENSE-MIT, LICENSE-UNICODE |
| unicode-properties | 0.1.5 | (MIT OR Apache-2.0) AND Unicode-3.0 | LICENSE-APACHE, LICENSE-MIT, LICENSE-UNICODE |
| unicode-script | 0.5.9 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| unicode-segmentation | 1.13.3 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| utf16string | 0.2.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| uuid | 1.29.3 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| vecmath | 1.0.0 | MIT | LICENSE |
| vello_common | 0.2.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| vello_cpu | 0.2.0 | Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-MIT |
| version_check | 0.9.5 | MIT/Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| walkdir | 2.5.1 | Unlicense/MIT | COPYING, LICENSE-MIT, UNLICENSE |
| wasi | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-Apache-2.0_WITH_LLVM-exception, LICENSE-MIT |
| wasm-bindgen | 0.2.130 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| wasm-bindgen-futures | 0.4.80 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| wasm-bindgen-macro | 0.2.130 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| wasm-bindgen-macro-support | 0.2.130 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| wasm-bindgen-shared | 0.2.130 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| wayland-backend | 0.3.17 | MIT | LICENSE.txt |
| wayland-client | 0.31.15 | MIT | LICENSE.txt |
| wayland-csd-frame | 0.3.0 | MIT | LICENSE |
| wayland-cursor | 0.31.14 | MIT | LICENSE.txt |
| wayland-protocols | 0.32.13 | MIT | LICENSE.txt |
| wayland-protocols-experimental | 20250721.0.1 | MIT | LICENSE.txt |
| wayland-protocols-misc | 0.3.12 | MIT | LICENSE.txt |
| wayland-protocols-plasma | 0.3.12 | MIT | LICENSE.txt |
| wayland-protocols-wlr | 0.3.12 | MIT | LICENSE.txt |
| wayland-scanner | 0.31.11 | MIT | LICENSE.txt |
| wayland-sys | 0.31.11 | MIT | LICENSE.txt |
| web-sys | 0.3.107 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| web-time | 1.1.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| weezl | 0.1.12 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| winapi-util | 0.1.11 | Unlicense OR MIT | COPYING, LICENSE-MIT, UNLICENSE |
| windows | 0.62.2 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows_aarch64_gnullvm | 0.52.6 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows_aarch64_msvc | 0.52.6 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows_i686_gnu | 0.52.6 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows_i686_gnullvm | 0.52.6 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows_i686_msvc | 0.52.6 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows_x86_64_gnu | 0.52.6 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows_x86_64_gnullvm | 0.52.6 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows_x86_64_msvc | 0.52.6 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows-collections | 0.3.2 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows-core | 0.62.2 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows-future | 0.3.2 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows-implement | 0.60.2 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows-interface | 0.59.3 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows-link | 0.2.1 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows-numerics | 0.3.1 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows-result | 0.4.1 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows-strings | 0.5.1 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows-sys | 0.52.0 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows-sys | 0.59.0 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows-targets | 0.52.6 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| windows-threading | 0.2.1 | MIT OR Apache-2.0 | license-apache-2.0, license-mit |
| winit | 0.30.13 | Apache-2.0 | LICENSE |
| winnow | 1.0.5 | MIT | LICENSE-MIT |
| x11-dl | 2.21.0 | MIT | LICENSE-MIT |
| x11rb | 0.13.2 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| x11rb-protocol | 0.13.2 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| xattr | 1.7.0 | MIT OR Apache-2.0 | LICENSE-APACHE, LICENSE-MIT |
| xcursor | 0.3.11 | MIT | LICENSE |
| xkbcommon-dl | 0.4.2 | MIT | LICENSE |
| xkeysym | 0.2.1 | MIT OR Apache-2.0 OR Zlib | LICENSE-APACHE, LICENSE-MIT, LICENSE-ZLIB |
| xml-rs | 0.8.29 | MIT | LICENSE |
| zbus | 5.19.0 | MIT | LICENSE |
| zbus_macros | 5.19.0 | MIT | LICENSE |
| zbus_names | 4.3.5 | MIT | LICENSE |
| zbus_xml | 5.2.1 | MIT | LICENSE |
| zbus-lockstep | 0.5.2 | MIT | LICENSE-MIT |
| zbus-lockstep-macros | 0.5.2 | MIT | LICENSE-MIT |
| zcheapstr | 1.4.0 | MIT | LICENSE |
| zerocopy | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-BSD, LICENSE-MIT |
| zerocopy-derive | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT | LICENSE-APACHE, LICENSE-BSD, LICENSE-MIT |
| zlib-rs | 0.6.8 | Zlib | LICENSE |
| zmij | 1.0.23 | MIT | LICENSE-MIT |
| zune-core | 0.5.3 | MIT OR Apache-2.0 OR Zlib | LICENSE-APACHE, LICENSE-MIT, LICENSE-ZLIB |
| zune-jpeg | 0.5.15 | MIT OR Apache-2.0 OR Zlib | LICENSE-APACHE, LICENSE-MIT, LICENSE-ZLIB |
| zvariant | 5.15.1 | MIT | LICENSE |
| zvariant_derive | 5.15.1 | MIT | LICENSE |
| zvariant_utils | 4.2.0 | MIT | LICENSE |

