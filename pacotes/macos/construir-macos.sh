#!/usr/bin/env bash
# NAO TESTADO (lote 6.3): escrito num computador Windows, sem Mac para o experimentar.
# Constroi PurplePen.app e o .dmg (hdiutil) do Purple Pen (Rust), para a arquitectura em que corre (arm64 ou x86_64).
#
# Precisa de: um Mac (macOS 11 ou mais recente) ou um executor de CI macOS, Xcode Command Line Tools (xcode-select
#   --install: clang, hdiutil, iconutil, codesign), Rust 1.99.1 (rustup; alvos aarch64-apple-darwin e/ou
#   x86_64-apple-darwin).
# Descargas (fora do git):
#   - PDFium chromium/8100 para macOS (fonte de descarga por confirmar; licenca do PDFium por obter, ver
#     THIRD-PARTY-NOTICES.md): copiar libpdfium.dylib para vendor/pdfium/mac-arm64/ ou mac-x64/.
#   - Binarios Skia pre-compilados do skia-safe 0.157.0: o cargo descarrega-os no primeiro build, se existirem para o
#     alvo; senao compila o Skia (Python 3, clang, ninja).
#   - Assinatura e notarizacao (conta Apple Developer) fora do ambito: sem elas o Gatekeeper pede "Abrir mesmo
#     assim" (ou: xattr -cr PurplePen.app). A assinatura ad hoc abaixo serve so para o arranque em arm64.
# Uso (a partir da raiz do repositorio): bash pacotes/macos/construir-macos.sh
set -euo pipefail

RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
ASSETS="$RAIZ/assets"
VERSAO="0.1.0"
SAIDA="${SAIDA:-$RAIZ/pacotes/saida}"
case "$(uname -m)" in arm64) ARQ=mac-arm64 ;; *) ARQ=mac-x64 ;; esac
EXE="${CARGO_TARGET_DIR:-$RAIZ/target}/release/purple-pen"
PDFIUM="$RAIZ/vendor/pdfium/$ARQ/libpdfium.dylib"

(cd "$RAIZ" && cargo build --release -p pp-app)
[ -f "$PDFIUM" ] || { echo "Falta $PDFIUM (ver o cabecalho)"; exit 1; }

APP="$SAIDA/PurplePen.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/fonts" "$APP/Contents/Resources/Samples"
cp "$EXE" "$APP/Contents/MacOS/purple-pen"
cp "$RAIZ/pacotes/macos/Info.plist" "$APP/Contents/Info.plist"
# O programa procura ../Resources a partir de Contents/MacOS.
cp "$PDFIUM" "$APP/Contents/Resources/libpdfium.dylib"
cp "$ASSETS"/fonts/*.ttf "$ASSETS"/fonts/*.otf "$ASSETS"/fonts/LICENSE.txt \
   "$APP/Contents/Resources/fonts/"
cp -R "$ASSETS"/Samples/. "$APP/Contents/Resources/Samples/"
cp "$RAIZ/LICENSE" "$RAIZ/THIRD-PARTY-NOTICES.md" "$APP/Contents/Resources/"

# Icone .icns a partir dos PNG do Purple Pen.
ICONES="$SAIDA/PurplePen.iconset"
rm -rf "$ICONES"
mkdir -p "$ICONES"
P="$ASSETS/AppIcon"
cp "$P/PurplePen.16x16.png"     "$ICONES/icon_16x16.png"
cp "$P/PurplePen.32x32.png"     "$ICONES/icon_16x16@2x.png"
cp "$P/PurplePen.32x32.png"     "$ICONES/icon_32x32.png"
cp "$P/PurplePen.64x64.png"     "$ICONES/icon_32x32@2x.png"
cp "$P/PurplePen.128x128.png"   "$ICONES/icon_128x128.png"
cp "$P/PurplePen.256x256.png"   "$ICONES/icon_128x128@2x.png"
cp "$P/PurplePen.256x256.png"   "$ICONES/icon_256x256.png"
cp "$P/PurplePen.512x512.png"   "$ICONES/icon_256x256@2x.png"
cp "$P/PurplePen.512x512.png"   "$ICONES/icon_512x512.png"
cp "$P/PurplePen.1024x1024.png" "$ICONES/icon_512x512@2x.png"
iconutil -c icns "$ICONES" -o "$APP/Contents/Resources/PurplePen.icns"

codesign --force --deep --sign - "$APP" || echo "codesign ad hoc falhou (ignorado)"

# .dmg: pasta com a aplicacao e uma ligacao para /Applications.
DMGDIR="$SAIDA/dmg-raiz"
rm -rf "$DMGDIR"
mkdir -p "$DMGDIR"
cp -R "$APP" "$DMGDIR/"
ln -s /Applications "$DMGDIR/Applications"
hdiutil create -volname "Purple Pen (Rust)" -srcfolder "$DMGDIR" -ov -format UDZO \
  "$SAIDA/PurplePen-rs-${VERSAO}-${ARQ}.dmg"
echo "Feito: $SAIDA"
