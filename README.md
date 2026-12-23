# Purple Pen (Rust)

Porte para Rust do [Purple Pen](http://purple-pen.org), o programa de traçado de percursos de orientação criado por Peter Golde em C#.

> **Atenção (licenças):** há pendências por resolver antes de qualquer distribuição, sem validação jurídica:
> código derivado do DotSpatial (LGPL-2.1) em `crates/pp-map/src/projection/omerc_dotspatial.rs`;
> PDFium chromium/8100 (binário não incluído; licenças em `licenses/`, faltando as das bibliotecas internas);
> as licenças dos tipos de letra estão junto deles (Roboto Apache-2.0, TeX Gyre Pagella GFL, Inter e Source Sans 3 OFL).
> Ver [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## Resumo em inglês (English summary)

A Rust port of Purple Pen, the orienteering course-setting program written in C# by Peter Golde. During the migration the port was checked for equivalence against the C# program (test suites, reference outputs and byte-identical re-saves of `.ppen` files); the final acceptance gate (G6) was passed on Windows. Since December 2026 the program is also built and tested on Linux (Ubuntu 24.04, where it was also run, packaged as .deb and AppImage and used to print through CUPS) and on macOS (arm64, only in GitHub Actions CI: tests, .app/.dmg and a start-up check). Build with `cargo build --release -p pp-app`; test with `cargo test --workspace`. The PDFium library (chromium/8100) is not included: `bash pacotes/obter-pdfium.sh <platform>` downloads it into `vendor/pdfium/`. Licence issues are still open (DotSpatial LGPL-2.1 derived code, PDFium licence, OFL text of the UI fonts) and have had no legal review. Licence: three-clause BSD, as the original Purple Pen (see `LICENSE`).

## Estado

- **Equivalência:** durante a migração, cada fase foi verificada contra o programa C# (suites de testes portadas, saídas de referência do C# e regravação idêntica, byte a byte, dos ficheiros `.ppen`). Essa verificação usou dados de referência que não vêm neste repositório (ver [docs/TESTES-EXCLUIDOS.md](docs/TESTES-EXCLUIDOS.md)).
- **Portão final (G6):** aceite em Windows (dezembro de 2026).
- **Plataformas:** Windows 10 ou mais recente (x64), a plataforma principal.
  - **Linux x86_64:** compilado, testado e usado em Ubuntu 24.04 (dezembro de 2026). Gera o `.deb` e o AppImage, e o programa instalado pelo `.deb` abre o evento de exemplo. A impressão por CUPS foi ensaiada numa impressora PDF virtual.
  - **macOS (arm64):** só no CI do GitHub, num servidor macOS 26. Compila, passa os testes, gera a `.app` e o `.dmg`, e o programa arranca. Ninguém o experimentou num Mac.
  - O fluxo [`.github/workflows/plataformas.yml`](.github/workflows/plataformas.yml) repete estes ensaios nas três plataformas a cada envio.

## Organização

| Pasta | Conteúdo |
|---|---|
| `crates/pp-dotnet` | Funções de compatibilidade com o .NET (formatação, ordenação, cultura) |
| `crates/pp-graphics` | Geometria e destinos gráficos |
| `crates/pp-map` | Modelo de mapa, leitura e escrita OCAD e OpenOrienteering Mapper, projeções |
| `crates/pp-core` | Núcleo de dados e formato `.ppen` |
| `crates/pp-skia` | Desenho com Skia, impressão e exportações |
| `crates/pp-pdf` | Escrita, leitura e rasterização de PDF |
| `crates/pp-impressao-windows` | Chamadas às funções de impressão do Windows |
| `crates/pp-app-core` | Estado das janelas, sem interface |
| `crates/pp-ui` | Tema e componentes de interface (egui) |
| `crates/pp-app` | O programa (`purple-pen.exe`) |
| `crates/pp-proj-pilot` | Piloto de projeções (testes contra a referência C#) |
| `assets/` | Recursos copiados do Purple Pen em C# (ícones, imagens, tipos de letra, evento de exemplo) |
| `instalador/` | Guião do Inno Setup para Windows |
| `pacotes/` | Guiões para Linux e macOS e para obter o PDFium |

O modelo de terreno (cálculo do desnível a partir das curvas de nível, crates `pp-terrain` e `pp-terrain-cli`) foi retirado deste programa e está no repositório [TerrainModel-fork-rust](https://github.com/pedrofsolival-ship-it/TerrainModel-fork-rust). O antigo painel Distância e desnível foi substituído pela **escolha de rota** (inspirada na função *route choice* do Condes), descrita abaixo.

## Escolha de rota

As linhas de escolha de rota servem para comparar os caminhos possíveis de uma pernada. Ficam no menu **Item > Escolha de rota** e na faixa por cima do mapa, à frente da parte e da variação do percurso (só quando um percurso está aberto; na Matriz de Pontos de Controlo não aparecem):

| Comando | Atalho | Função |
|---|---|---|
| Desenhar escolha de rota | Ctrl+R | Desenha uma rota na pernada selecionada: cada clique acrescenta um ponto; Enter, o botão «Concluir rota», um clique no controlo de destino ou um duplo clique grava (e a rota nova fica selecionada); Backspace retira o último ponto; Esc cancela |
| Selecionar linha de rota | Ctrl+Shift+R | Clicar numa linha seleciona-a; arrastar um ponto move-o; arrastar outro ponto da linha acrescenta um vértice; clique com o botão direito num ponto apaga-o; Delete apaga a rota. Também funciona sem a ferramenta: no modo normal, premir sobre uma rota visível, longe de qualquer objeto do percurso, passa logo para esta edição (se a rota coincidir com a linha da pernada ou com um controlo, ganha a pernada ou o controlo). Um clique que não apanha nenhuma rota sai da ferramenta e atua como no modo normal (seleciona o que estiver por baixo), e um arrasto desloca o mapa |
| Marcar como melhor rota | | Marca (ou desmarca) a rota selecionada como a melhor da pernada |
| Apagar escolha de rota | | Apaga a rota selecionada |
| Mostrar escolhas de rota | | Mostra ou oculta as rotas do percurso ativo (só no ecrã; nunca são impressas nem exportadas). Vêm mostradas por omissão |
| Comprimento do percurso pela escolha de rota | | Opção do percurso ativo: mede o percurso pela melhor rota de cada pernada que as tenha |

Quando uma pernada tem mais do que uma rota, cada rota leva no mapa o seu número («1», «2», ...), o mesmo do painel «Rotas», na cor da rota e com um contorno claro. O botão «Só a pernada selecionada», ao lado de «Mostrar rotas», limita as rotas mostradas às da pernada selecionada (sem pernada selecionada, mostram-se todas); carregado de novo, voltam a mostrar-se todas. Cores: a melhor rota é verde e as outras são azuis. Sem marcação, a melhor rota é a mais curta; se o traçador marcar outra rota como a melhor, essa fica verde e a mais curta passa a vermelho.

**Painel «Rotas».** O terceiro botão da coluna esquerda («Descrições», «Ordenação», «Rotas») mostra:

- **Comprimento do percurso:** o comprimento oficial, que segue a opção «Comprimento do percurso pela escolha de rota» (a caixa «Medir pelas melhores rotas» do painel liga e desliga essa opção). Por baixo, o comprimento medido da outra forma e a distância pelas rotas mais curtas e pelas mais longas.
- **Uma linha por rota, em cada pernada:** o botão × para a apagar, o círculo para a marcar como a melhor (cheio quando está marcada), a cor, o comprimento, a diferença para a mais curta e a indicação «mais curta» ou «mais longa».

Um clique na linha de uma rota só a mostra no mapa (não altera o evento). Um clique no círculo marca-a como a melhor, e outro clique no círculo da rota marcada retira a marca, de modo que a mais curta volta a ser a melhor. Para apagar uma rota, use o × da sua linha, ou selecione-a no painel e prima Delete. As marcações e as remoções podem ser anuladas (Ctrl+Z ou Editar > Anular).

As rotas são desenhadas só no ecrã, com traço escuro, translúcido e com um brilho suave à volta, por isso as linhas do mapa e as outras rotas continuam visíveis através dela. O botão «Desenhar rota» fica carregado enquanto se desenha, e, quando está desativado, a sua dica diz que é preciso selecionar primeiro uma pernada.

Com uma rota selecionada, a barra de estado mostra o seu comprimento, o da melhor rota e o da linha da pernada. Quando o percurso tem rotas, o painel de seleção do percurso mostra também o comprimento medido da outra forma (pelas linhas das pernadas ou pela escolha de rota).

No ficheiro `.ppen`, cada rota é um elemento `route` dentro de `routes` no elemento `leg`, com o atributo `preferred="true"` na rota marcada como a melhor; a opção do percurso é o atributo `route-choice-length="true"` do elemento `options`. Os atributos `climb` e `climb-manual` de ficheiros antigos são ignorados ao ler e deixam de ser gravados.

## Copiar, colar e duplicar itens

Os itens que se acrescentam ao mapa pelo menu **Adicionar** (linhas, retângulos, elipses, textos, imagens e os outros itens especiais) podem ser copiados no menu **Editar**:

| Comando | Atalho | Função |
|---|---|---|
| Copiar | Ctrl+C | Copia o item selecionado, com a cor, a espessura, o texto, a imagem e os percursos onde aparece |
| Colar | Ctrl+V | Acrescenta uma cópia 3 mm à direita e abaixo da anterior (cada nova colagem afasta-se mais) e seleciona-a |
| Duplicar | Ctrl+D | Copia e cola o item selecionado de uma vez |

A cópia aparece sempre no percurso ativo, mesmo que o original só apareça noutros percursos. A sinalética (as descrições) não se copia, porque há uma por percurso. Cada colagem anula-se com Ctrl+Z. O mapa nunca é alterado.

## Posição e tamanho dos itens

Com um item selecionado, o painel por baixo da sinalética mostra a secção **«Posição e tamanho»**, com valores em milímetros no mapa:

| Campo | Significado |
|---|---|
| X e Y | Canto superior esquerdo do item (o Y cresce para cima, como no mapa) |
| Largura e Altura | Tamanho da caixa do item; o item estica-se a partir do canto superior esquerdo |
| Ângulo | Rotação em graus, no sentido contrário ao dos ponteiros do relógio, à volta do centro do item: retângulos, elipses, textos, imagens e ponto de passagem facultativo |
| Manter proporções | Ao mudar a largura, a altura acompanha (e vice-versa); ligado por omissão nas imagens |

Escreve-se um valor e prime-se Enter (ou Tab), ou arrasta-se o rato sobre o número. Cada alteração anula-se com Ctrl+Z. Os pontos (primeiros socorros, abastecimento, marca de mira e outros) e a sinalética só mudam de posição, porque o seu tamanho é fixo ou vem das colunas e das linhas. O mapa nunca é alterado.

Num item rodado, X, Y, largura e altura referem-se à caixa do item antes da rotação.

No mapa, retângulos, elipses, textos e imagens selecionados mostram oito pegas quadradas de tamanho e uma pega redonda de rotação, por cima do meio do lado de cima:

| Pega | Função |
|---|---|
| Redonda (rotação) | Arrastar roda o item à volta do centro; o ângulo arredonda ao grau e prende-se aos múltiplos de 45° quando passa a menos de 3° |
| Quadradas (tamanho) | Arrastar muda o tamanho, também num item rodado: o lado oposto fica no mesmo lugar do mapa |

Com «Manter proporções» ligado no painel, as pegas dos retângulos e das elipses mantêm as proporções; as imagens mantêm-nas sempre. A rotação é gravada no ficheiro .ppen; o Purple Pen original ignora-a e mostra o item direito. Ao criar ficheiros OCAD 11 ou posteriores, as imagens rodadas ficam direitas, porque o formato dos objetos de paginação não guarda o ângulo; nos ficheiros OCAD até à versão 10, as imagens entram como fundos e mantêm a rotação.

## Mover com guias inteligentes

Ao arrastar, redimensionar ou rodar um item do Purple Pen, o próprio item (cores, imagem, texto) acompanha o rato e o lugar antigo fica vazio até largar o botão; antes via-se apenas um contorno.

| Durante o arrasto | Comportamento |
|---|---|
| Guias | A margem ou o centro do item prende-se à margem ou ao centro de outro item, e às margens e ao centro da área de impressão, quando passa a menos de 6 pixels do ecrã; linhas tracejadas cor-de-rosa mostram o que ficou alinhado |
| Alt | Enquanto estiver premido, o item segue o rato sem se prender às guias |
| Pegas de tamanho | O canto ou o lado arrastado também se prende às guias (itens não rodados) |
| Etiqueta junto ao cursor | Ao redimensionar, mostra a largura e a altura em milímetros («L: 57,4 mm  A: 38,3 mm»); ao rodar, o ângulo |

As guias usam as caixas dos itens sem a espessura do contorno. Vários itens selecionados movem-se da mesma forma, alinhados pela caixa que os envolve. Cada movimento anula-se com um só Ctrl+Z. O mapa nunca é alterado.

## Selecionar vários itens

Vários itens do Purple Pen (linhas, retângulos, elipses, textos, imagens e os outros itens especiais) podem ficar selecionados ao mesmo tempo:

| Ação | Resultado |
|---|---|
| Shift + clique num item | Junta o item à seleção ou tira-o dela |
| Shift + arrastar numa zona vazia do mapa | Seleciona os itens que ficam inteiros dentro do retângulo, mantendo os que já estavam selecionados |
| Editar > Selecionar todos os itens (Ctrl+Shift+A) | Seleciona todos os itens do percurso ativo, exceto a sinalética |
| Arrastar um dos itens selecionados | Move-os todos; anula-se com um só Ctrl+Z |
| Delete | Apaga-os todos; anula-se com um só Ctrl+Z |

Com vários itens selecionados, o painel e o menu **Editar > Alinhar e distribuir** alinham-nos e distribuem-nos:

| Comando | Resultado |
|---|---|
| Esquerda, Centro, Direita | Alinha as margens esquerdas, os centros ou as margens direitas pela caixa que envolve todos os itens |
| Cima, Meio, Baixo | O mesmo na vertical (cima e baixo tal como se veem no mapa) |
| Distribuir na horizontal ou na vertical | Com três itens ou mais, deixa espaços iguais entre eles; o primeiro e o último ficam no lugar |

As caixas são as que os itens mostram no mapa, já rodadas. Cada alinhamento ou distribuição anula-se com um só Ctrl+Z e os itens continuam selecionados.

Os itens selecionados juntos não mostram pegas. Um clique sem Shift, a tecla Escape ou outra seleção terminam a seleção de vários itens. Arrastar com o botão esquerdo numa zona vazia, sem Shift, continua a deslocar o mapa. O mapa nunca é alterado.

## Tamanho da página

O tamanho do papel (A2, A3, A4, A5, A6, Letter, Legal ou definido pelo utilizador), a orientação (retrato ou paisagem) e a margem escolhem-se na janela **«Definir Área de Impressão»**, que se abre de duas maneiras:

- no painel **«Mapa»** da coluna esquerda, botão **«Tamanho e orientação da página…»**, para o nível escolhido (este percurso, esta parte ou todo o evento);
- no menu **Ficheiro > Definir Área de Impressão > Este Percurso** ou **A Todos os Percursos**.

As medidas aparecem em milímetros e os eventos novos começam em A4 sempre que o programa está em português, ou noutra língua de um país que usa o sistema métrico; em inglês dos Estados Unidos aparecem em polegadas e em Letter. Um evento criado antes guarda o tamanho com que foi criado até se escolher outro.

## Recorte do mapa

O quarto botão da coluna esquerda, **«Mapa»**, abre o tamanho da página e o recorte do mapa: a parte do mapa que aparece, é impressa e é exportada. Serve para tirar a moldura do cartógrafo (legenda, título, autor) ou para dar a cada escalão o seu mapa, por exemplo um mapa maior para a Elite e um mais pequeno para a T10.

- **Níveis:** cada percurso pode ter o seu recorte («Este percurso»); um percurso sem recorte próprio usa o do evento («Todo o evento»), que também vale para a Matriz de Pontos de Controlo. Nos percursos com várias partes, cada parte pode ter o seu («Esta parte»).
- **Retângulo:** arraste as alças no mapa, ou arraste dentro do recorte para o mover.
- **Polígono:** arraste um canto para o mover, uma alça do meio de um lado para acrescentar um canto, ou um canto para cima do vizinho para o retirar.
- **Aplicar** grava o recorte; **Cancelar** desiste. A caixa **«Recorte ativo»** desliga o recorte sem o apagar, e **«Remover este recorte»** volta ao recorte do nível acima.
- **Ajustar a página ao recorte** põe a área de impressão desse nível igual ao retângulo à volta do recorte.
- **Copiar o recorte de outro percurso** dá ao percurso ativo o recorte de outro, para o ajustar a partir daí.

Fora do recorte, o mapa sai em branco na impressão, no PDF e na exportação de imagem. No ecrã também fica em branco; só aparece esbatido enquanto o recorte está a ser desenhado ou ajustado (até carregar em «Aplicar» ou «Cancelar»), para se ver onde fica o contorno. O recorte nunca altera o ficheiro do mapa nem move os percursos, e todas as alterações podem ser anuladas (Ctrl+Z).

No ficheiro `.ppen`, cada recorte é um elemento `map-crop` (com os atributos `enabled` e `shape`, um atributo `part` nas partes e um elemento `point` por canto), no elemento `event` (recorte do evento) ou no elemento `course`. O Purple Pen original ignora estes elementos ao ler o ficheiro e perde-os se gravar o evento.

## Compilar

Requisitos: Rust 1.99.1 ou compatível (edição 2024) e acesso à rede na primeira compilação (o `cargo` descarrega as crates e os binários pré-compilados do Skia usados pelo `skia-safe`).

```
cargo build --release -p pp-app
```

O executável fica em `target/release/purple-pen.exe` (`purple-pen` em Linux e macOS), ou na pasta indicada por `CARGO_TARGET_DIR`.

Em Linux, a ligação do Skia precisa dos pacotes de desenvolvimento `libfontconfig1-dev` e `libfreetype-dev` (Debian e Ubuntu).

### PDFium

A leitura e a rasterização de PDF (mapas em PDF, pré-visualização de impressão) usam a biblioteca PDFium, carregada em tempo de execução. A versão usada na migração é a **chromium/8100**. O binário **não vem no repositório**: a migração usou o `pdfium.dll` (win-x64) do pacote NuGet `bblanchon.pdfium.win32` 157.0.8100 (https://github.com/bblanchon/pdfium-binaries; licenças em `licenses/`). O guião `pacotes/obter-pdfium.sh` descarrega a mesma versão para cada plataforma (pacotes NuGet `bblanchon.pdfium.win32`, `.linux` e `.macos`), confirma o SHA-256 e copia a biblioteca para `vendor/pdfium/`:

```
bash pacotes/obter-pdfium.sh win-x64     # ou linux-x64, mac-arm64, mac-x64
```

Em Windows, também pode colocar o ficheiro à mão em

```
vendor/pdfium/win-x64/pdfium.dll
```

O programa procura o `pdfium.dll` (`libpdfium.so` em Linux, `libpdfium.dylib` em macOS) ao lado do executável. Em Linux e macOS procura também em `../share/purple-pen`, `../lib/purple-pen` e `../Resources`. Depois usa o caminho da variável `PP_PDFIUM_DLL` e, por fim, `vendor/pdfium/<plataforma>/`. Para usar o executável fora deste repositório, copie o `pdfium.dll` para a pasta do `purple-pen.exe`.

### Executar

```
target/release/purple-pen.exe "assets/Samples/Sample Event.ppen"
```

O programa procura os tipos de letra dos símbolos em `PP_FONTES`, depois na pasta `fonts` ao lado do executável e por fim em `assets/fonts` do repositório.

## Testar

```
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

Os testes de rasterização com o PDFium falham, com uma mensagem que indica `bash pacotes/obter-pdfium.sh <plataforma>` (ou `PP_PDFIUM_DLL`), se a biblioteca não estiver em `vendor/pdfium/`; no CI define-se `PP_EXIGIR_PDFIUM`. Os testes de impressão por CUPS (Linux e macOS) só imprimem com `PP_IMPRESSORA_CUPS` definida com o nome de uma impressora virtual, por exemplo a do pacote `printer-driver-cups-pdf`.

O CI ([`plataformas.yml`](.github/workflows/plataformas.yml)) corre os testes com o Rust estável. O `rustfmt` e o `clippy` correm com o Rust 1.99.1, a versão do projeto, porque os avisos do `clippy` mudam de versão para versão.

Os testes que dependem das fontes C# ou dos dados de referência da migração não vêm neste repositório ou estão marcados como ignorados. A lista está em [docs/TESTES-EXCLUIDOS.md](docs/TESTES-EXCLUIDOS.md).

## Instalador (Windows)

Com o Inno Setup 6, depois de `cargo build --release -p pp-app` e com o `pdfium.dll` no sítio indicado acima:

```
ISCC.exe instalador\PurplePen-rs.iss
```

Se a pasta de compilação não for `target`, indique-a com `/DExeDir=<pasta do purple-pen.exe>`. O instalador fica em `instalador/saida/`. Não há assinatura digital.

## Pacotes de Linux e macOS

Os guiões compilam o programa, obtêm o PDFium e geram os pacotes em `pacotes/saida/`, com a versão do `Cargo.toml` e os mesmos ficheiros e licenças do instalador de Windows:

```
bash pacotes/linux/construir-linux.sh    # .deb e, com appimagetool no PATH, AppImage (SEM_APPIMAGE=1 salta-o)
bash pacotes/macos/construir-macos.sh    # PurplePen.app e .dmg da arquitetura do Mac
```

- **Linux:** o `.deb` instala o programa em `/usr/bin/purple-pen` e os dados em `/usr/share/purple-pen`. Também regista o tipo de ficheiro `.ppen` e o atalho no menu.
- **macOS:** o executável da `.app` é um lançador em Objective-C (`pacotes/macos/lancador.m`, compilado com o `clang`). O Finder entrega os ficheiros abertos com duplo clique por um evento da aplicação, que o programa em Rust não recebe. O lançador recebe-os e arranca o `purple-pen` com cada ficheiro como argumento, numa janela por ficheiro. Fica a correr, sem ícone na Dock, enquanto houver uma janela aberta. O CI confirma os casos seguintes: linha de comandos, duplo clique e um segundo ficheiro com o programa já aberto.
- **macOS:** a `.app` e o `.dmg` não têm assinatura nem notarização (é precisa uma conta Apple Developer). O Gatekeeper pede «Abrir mesmo assim»; em alternativa, `xattr -cr PurplePen.app`.
- O CI guarda o `.deb` e o `.dmg` como artefactos de cada execução.

## Atualizações automáticas

O programa procura uma versão nova na última release estável deste repositório no GitHub. As pré-versões são ignoradas.

- **Quando procura:** ao arrancar, no máximo uma vez por dia e sem avisar se falhar. Também em Ajuda, «Check for Updates...».
- **Quando encontra:** mostra as notas da release. «Download and Install» descarrega o ficheiro da release que corresponde à instalação do programa e confirma o SHA-256 publicado pelo GitHub. Depois fecha o programa (perguntando se grava o evento), instala a versão nova e volta a abrir o programa (`crates/pp-app-core/src/installation.rs`):

  | Instalação | Ficheiro | Como instala |
  |---|---|---|
  | Windows | `purplepen-rs-setup-X.Y.Z.exe` | Corre o instalador em modo silencioso |
  | AppImage | `PurplePen-rs-X.Y.Z-x86_64.AppImage` | Substitui o ficheiro AppImage pelo novo, sem pedir permissões |
  | `.deb` | `purple-pen-rs_X.Y.Z_amd64.deb` | Pede a palavra-passe de administrador (`pkexec`) e instala com o `apt-get`. Sem `pkexec`, ou se falhar, abre o `.deb` no instalador de software do sistema |
  | macOS (processador Apple) | `PurplePen-rs-X.Y.Z-mac-arm64.dmg` | Monta a imagem e substitui a `PurplePen.app`; repõe a antiga se a cópia falhar. Se algo falhar, abre a imagem no Finder |

- **Outras instalações** (uma compilação de desenvolvimento, uma cópia feita à mão, um Mac Intel): mostra apenas a ligação da release.
- **Ensaios:** a troca do AppImage é testada nos testes do módulo. A instalação do `.deb` e a substituição da `.app` são ensaiadas no CI (`plataformas.yml`).
- **Para desligar a verificação automática** (testes, máquinas sem rede): defina a variável `PP_SEM_ATUALIZACAO`.
- **Para simular uma versão antiga em testes:** `PP_VERSAO_SIMULADA=0.0.9`.

Para publicar uma versão nova:

1. Suba `version` no `Cargo.toml` da raiz e `MyAppVersion` em `instalador/PurplePen-rs.iss`, sempre com o mesmo número `X.Y.Z`.
2. Escreva as notas em `docs/releases/vX.Y.Z.md`. Aparecem na página da release e no diálogo de atualização do programa.
3. Integre estas alterações no `main` e crie a etiqueta `vX.Y.Z` sobre esse commit (por exemplo `git tag vX.Y.Z && git push origin vX.Y.Z`).

A etiqueta dispara o workflow `.github/workflows/release.yml`, que faz o seguinte:

- confirma que as três versões coincidem e que as notas existem;
- compila em três servidores do GitHub, com o PDFium verificado por SHA-256:
  - **Windows:** o instalador Inno Setup;
  - **Linux (Ubuntu 22.04, para servir as distribuições com glibc 2.35 ou mais recente):** o `.deb` e o AppImage, este com o `appimagetool` 1.9.1 e o runtime `20251108` fixos (`pacotes/linux/obter-appimagetool.sh`);
  - **macOS (processador Apple):** o `.dmg`;
- antes de publicar, instala e arranca o `.deb`, arranca o AppImage e abre um `.ppen` na `.app`;
- publica a release estável `vX.Y.Z` com quatro ficheiros anexados: `purplepen-rs-setup-X.Y.Z.exe`, `purple-pen-rs_X.Y.Z_amd64.deb`, `PurplePen-rs-X.Y.Z-x86_64.AppImage` e `PurplePen-rs-X.Y.Z-mac-arm64.dmg`. O GitHub calcula o SHA-256 de cada um.

Num pull request que altere o workflow, o instalador ou `pacotes/`, o workflow só compila e guarda os pacotes como artefactos, sem publicar (ensaio).

Para repetir a publicação de uma etiqueta que já existe, use em Actions «Release», «Run workflow», com essa etiqueta. Continua possível criar a release à mão, com um instalador gerado localmente. O nome do ficheiro tem de começar por `purplepen-rs-setup-` e acabar em `.exe`, e a release não pode estar marcada como pré-versão.

## Impressão

Em Windows, cada página é desenhada pelo PDFium à resolução da impressora (no máximo 720 ppp, como no C#) e enviada diretamente com as funções de impressão do Windows (`crates/pp-pdf/src/system_printing.rs` e `crates/pp-impressao-windows`, a única crate com código `unsafe`, porque essas funções não se podem chamar de outra forma). Em «Alterar Impressora», o botão «Propriedades da impressora...» abre a janela do controlador, com o tabuleiro, a qualidade e a frente e verso; a escolha vale para essa impressora até o programa fechar. Em Linux e macOS usam-se as definições da impressora no CUPS. A página é desenhada em faixas horizontais de até 16 MiB: cada faixa é gravada num ficheiro BMP próprio, e o programa carrega, desenha e liberta uma faixa de cada vez. Antes, a página inteira ficava em memória (achado M12 da revisão G5). Medição em Linux, com uma página A4 a 720 ppp (5950 × 8420 píxeis): pico de 401 MB com a página inteira e de 42 MB em faixas. Em algumas arestas suavizadas, os píxeis das faixas diferem em 1 nível (em 255) dos da página inteira. Em Linux e macOS, o PDF segue para o CUPS (`lp`). Cada sequência de páginas do mesmo tamanho vai num trabalho próprio (`-P`), que pede papel desse tamanho (`-o media=Custom.<largura>x<altura>`). Sem essa opção, o CUPS imprimia no papel por omissão da impressora e encolhia a página que não coubesse: uma página Carta numa impressora A4 saía a 97 %, o que muda a escala do mapa. As páginas ao baixo são rodadas pelo CUPS, sem encolher. O ensaio está em `crates/pp-pdf/tests/impressao_cups.rs` e corre no CI de Linux numa impressora PDF virtual.

## Teclas de acesso dos menus

Em Windows e Linux, Alt com a letra sublinhada de um menu abre-o, e a letra sublinhada de uma entrada escolhe-a. Alt sozinho leva o teclado para a barra dos menus.

## Dados que o Purple Pen em C# não reconhece

As escolhas de rota, os recortes do mapa, as definições do terreno e a rotação dos itens não existem no Purple Pen em C#: se um evento com estes dados for gravado nesse programa, perdem-se sem aviso. Por isso, sempre que se grava um evento que os tenha, fica na mesma pasta uma cópia, `<nome> (Rust).ppen`, e o programa avisa da primeira vez. Se o evento voltar sem esses dados, a última cópia passa para `<nome> (Rust 2).ppen` (ou o número livre seguinte) e o programa indica onde está (`crates/pp-core/src/event_db/rust_only.rs`).

## Recuperação depois de uma falha

Quando uma operação falha, o programa desfaz o comando que ficou a meio. Se o evento tiver alterações por gravar, grava uma cópia antes de mostrar o diálogo de erro (porte do `RecoveryManager` do Purple Pen em C#, `crates/pp-app/src/recuperacao.rs`).

- **Onde fica a cópia:** `PurplePen-rs/Recovery/<data e hora UTC>-<processo>/<nome do ficheiro>.ppen`, na pasta de dados locais do utilizador. Em Windows é `%LOCALAPPDATA%`, em macOS `~/Library/Application Support` e em Linux `$XDG_DATA_HOME` ou `~/.local/share`. A variável `PP_RECUPERACAO` substitui esta pasta. O ficheiro original não é tocado.
- **«Restart»:** abre um processo novo com `<ficheiro> -recovery <cópia>` e termina o atual sem perguntar se grava. O processo novo apresenta a cópia como o ficheiro original, com alterações por gravar, e apaga a cópia. Sem cópia de trabalho por gravar (por exemplo, se a escrita falhou), o «Restart» fecha o programa como «Exit», perguntando se grava.
- **«Continue Working» e «Exit»:** apagam a cópia.
- **Cópias esquecidas:** no arranque, apagam-se as cópias com mais de 30 dias.

**Relatório de erro.** O Purple Pen em C# envia os relatórios para o servidor do autor original (`StatisticsReporter`). Este programa não o faz: não é esse programa e o relatório contém dados do computador. Com «Send error report» marcado, ao escolher «Continue Working» ou «Restart», acontece o seguinte (`crates/pp-app/src/relatorio_erro.rs`):

- O relatório é gravado em `PurplePen-rs/Reports/<data e hora UTC>-<processo>.md`, na pasta de dados locais do utilizador. A variável `PP_RELATORIOS` substitui esta pasta.
- O navegador abre a página de uma *issue* nova deste repositório no GitHub, com o título e o texto preenchidos (versão, sistema, a descrição do utilizador e os detalhes do erro).
- Nada é enviado antes de o utilizador rever o texto e o submeter. Se o relatório não couber no endereço da página, os detalhes são cortados e a *issue* indica o nome do ficheiro, para o anexar.

As falhas que já não mostram diálogo (mais de 10 na mesma sessão) ficam em `PurplePen-crash.log`, na pasta temporária.

## Limitações conhecidas

- macOS: só compilado e ensaiado no CI, nunca usado num Mac por uma pessoa.
- A atualização automática de Linux e macOS só fica disponível a partir da primeira release com os pacotes desses sistemas. Até lá, e para quem tiver uma versão anterior, o diálogo mostra a ligação da release.

## Licenças

- O porte segue a licença BSD de 3 cláusulas do Purple Pen original, de Peter Golde (ver [LICENSE](LICENSE)).
- Componentes de terceiros e pendências: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). Nada disto teve validação jurídica.
