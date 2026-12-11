#!/usr/bin/env bash
# Constroi PurplePen.app e o .dmg (hdiutil) do Purple Pen (Rust), para a arquitectura em que corre (arm64 ou x86_64).
# Ensaiado no CI (.github/workflows/plataformas.yml, macos-14, arm64): compila, gera a .app e o .dmg e o programa
# arranca. Nunca foi experimentado por uma pessoa num Mac.
#
# Precisa de: macOS 11 ou mais recente, Xcode Command Line Tools (clang, tambem para o lancador lancador.m, hdiutil,
#   iconutil, codesign), Rust estavel
#   (rustup), curl e unzip (PDFium).
# Descargas: o PDFium chromium/8100 (pacotes/obter-pdfium.sh, verificado por SHA-256) e os binarios Skia
#   pre-compilados do skia-safe, que o cargo descarrega no primeiro build.
# Sem assinatura nem notarizacao (conta Apple Developer): o Gatekeeper pede "Abrir mesmo assim" (ou: xattr -cr
#   PurplePen.app). A assinatura ad hoc abaixo serve so para o arranque em arm64.
# A versao e a do Cargo.toml da raiz.
# Uso (de qualquer pasta): bash pacotes/macos/construir-macos.sh
set -euo pipefail

RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
ASSETS="$RAIZ/assets"
VERSAO="$(sed -n 's/^version = "\(.*\)"/\1/p' "$RAIZ/Cargo.toml" | head -n 1)"
SAIDA="${SAIDA:-$RAIZ/pacotes/saida}"
case "$(uname -m)" in arm64) ARQ=mac-arm64 ;; *) ARQ=mac-x64 ;; esac
EXE="${CARGO_TARGET_DIR:-$RAIZ/target}/release/purple-pen"
PDFIUM="$RAIZ/vendor/pdfium/$ARQ/libpdfium.dylib"

[ -n "$VERSAO" ] || { echo "Versao nao encontrada no Cargo.toml"; exit 1; }
bash "$RAIZ/pacotes/obter-pdfium.sh" "$ARQ"
(cd "$RAIZ" && cargo build --release -p pp-app --locked)

APP="$SAIDA/PurplePen.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/fonts" "$APP/Contents/Resources/Samples"
cp "$EXE" "$APP/Contents/MacOS/purple-pen"
# O executável da aplicacao e o lancador (pacotes/macos/lancador.m): recebe os ficheiros abertos no Finder e arranca o
# purple-pen com cada um como argumento.
clang -fobjc-arc -O2 -mmacosx-version-min=11.0 -framework Cocoa -o "$APP/Contents/MacOS/PurplePen" \
  "$RAIZ/pacotes/macos/lancador.m"
sed "s/@VERSAO@/$VERSAO/g" "$RAIZ/pacotes/macos/Info.plist" > "$APP/Contents/Info.plist"
# O programa procura ../Resources a partir de Contents/MacOS.
cp "$PDFIUM" "$APP/Contents/Resources/libpdfium.dylib"
# Os mesmos ficheiros do instalador de Windows (instalador/PurplePen-rs.iss), licencas incluidas.
cp "$ASSETS"/fonts/*.ttf "$ASSETS"/fonts/*.otf "$ASSETS"/fonts/LICENSE.txt "$ASSETS"/fonts/GUST-FONT-LICENSE.txt \
   "$APP/Contents/Resources/fonts/"
cp "$RAIZ/crates/pp-ui/assets/fonts/OFL.txt" "$APP/Contents/Resources/fonts/OFL-Inter-SourceSans3.txt"
mkdir -p "$APP/Contents/Resources/licenses"
cp "$RAIZ"/licenses/*.txt "$APP/Contents/Resources/licenses/"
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
