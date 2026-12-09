#!/usr/bin/env bash
# NAO TESTADO (lote 6.3): escrito num computador Windows, sem Linux para o experimentar.
# Constroi o .deb (dpkg-deb) e o AppImage do Purple Pen (Rust).
#
# Precisa de: uma maquina Linux x86_64 (Debian/Ubuntu; ou WSL2 com uma distribuicao), Rust 1.99.1 (rustup, alvo
#   x86_64-unknown-linux-gnu), os pacotes de desenvolvimento do eframe/winit/glow (libxkbcommon-dev, libwayland-dev,
#   libx11-dev, libgl1-mesa-dev, libfontconfig1-dev, libfreetype-dev: confirmar), dpkg-deb e, para o AppImage,
#   appimagetool (fonte de descarga por confirmar).
# Descargas (fora do git):
#   - PDFium chromium/8100 para linux-x64 (fonte de descarga por confirmar; licenca do PDFium por obter, ver
#     THIRD-PARTY-NOTICES.md): copiar libpdfium.so para vendor/pdfium/linux-x64/libpdfium.so.
#   - Binarios Skia pre-compilados do skia-safe 0.157.0: o cargo descarrega-os no primeiro build, se existirem para
#     x86_64-unknown-linux-gnu; senao compila o Skia a partir do codigo (precisa de Python 3, clang, ninja).
#   - Antes: o eframe tem de ter as funcionalidades x11 e wayland (altera o Cargo.lock).
# Uso (a partir da raiz do repositorio): bash pacotes/linux/construir-linux.sh
set -euo pipefail

RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
ASSETS="$RAIZ/assets"
VERSAO="0.1.0"
SAIDA="${SAIDA:-$RAIZ/pacotes/saida}"
EXE="${CARGO_TARGET_DIR:-$RAIZ/target}/release/purple-pen"
PDFIUM="$RAIZ/vendor/pdfium/linux-x64/libpdfium.so"

(cd "$RAIZ" && cargo build --release -p pp-app)
[ -f "$PDFIUM" ] || { echo "Falta $PDFIUM (ver o cabecalho)"; exit 1; }

# Disposicao: o programa procura ../share/purple-pen a partir da pasta do executavel (usr/bin).
instalar_em() {
  local D="$1"
  install -Dm755 "$EXE" "$D/usr/bin/purple-pen"
  install -Dm644 "$PDFIUM" "$D/usr/share/purple-pen/libpdfium.so"
  mkdir -p "$D/usr/share/purple-pen/fonts" "$D/usr/share/purple-pen/Samples"
  cp "$ASSETS"/fonts/*.ttf "$ASSETS"/fonts/*.otf "$ASSETS"/fonts/LICENSE.txt \
     "$D/usr/share/purple-pen/fonts/"
  cp -r "$ASSETS"/Samples/. "$D/usr/share/purple-pen/Samples/"
  install -Dm644 "$RAIZ/LICENSE" "$D/usr/share/doc/purple-pen/copyright"
  install -Dm644 "$RAIZ/THIRD-PARTY-NOTICES.md" "$D/usr/share/doc/purple-pen/THIRD-PARTY-NOTICES.md"
  install -Dm644 "$RAIZ/pacotes/linux/purple-pen.desktop" "$D/usr/share/applications/purple-pen.desktop"
  install -Dm644 "$RAIZ/pacotes/linux/purple-pen-mime.xml" "$D/usr/share/mime/packages/purple-pen.xml"
  for t in 16 32 48 64 128 256 512; do
    install -Dm644 "$ASSETS/AppIcon/PurplePen.${t}x${t}.png" \
      "$D/usr/share/icons/hicolor/${t}x${t}/apps/purple-pen.png"
  done
}

mkdir -p "$SAIDA"

# ---- .deb (dpkg-deb) ----
DEB="$SAIDA/deb-raiz"
rm -rf "$DEB"
instalar_em "$DEB"
mkdir -p "$DEB/DEBIAN"
cat > "$DEB/DEBIAN/control" <<CTRL
Package: purple-pen-rs
Version: $VERSAO
Section: graphics
Priority: optional
Architecture: amd64
Maintainer: Purple Pen (Rust) <desconhecido@example.invalid>
Depends: libc6, libgl1, libfontconfig1, libfreetype6, libxkbcommon0, libx11-6, libwayland-client0
Recommends: cups-client, fonts-liberation
Description: Purple Pen (Rust), orienteering course designer
 Porte para Rust do Purple Pen. Associa os ficheiros .ppen.
CTRL
printf '#!/bin/sh\nset -e\nupdate-mime-database /usr/share/mime || true\nupdate-desktop-database || true\n' > "$DEB/DEBIAN/postinst"
chmod 755 "$DEB/DEBIAN/postinst"
dpkg-deb --build --root-owner-group "$DEB" "$SAIDA/purple-pen-rs_${VERSAO}_amd64.deb"
# Alternativa: cargo install cargo-deb e cargo deb -p pp-app (precisa de [package.metadata.deb] com os mesmos activos).

# ---- AppImage ----
APPDIR="$SAIDA/PurplePen.AppDir"
rm -rf "$APPDIR"
instalar_em "$APPDIR"
cp "$RAIZ/pacotes/linux/purple-pen.desktop" "$APPDIR/purple-pen.desktop"
cp "$ASSETS/AppIcon/PurplePen.256x256.png" "$APPDIR/purple-pen.png"
printf '#!/bin/sh\nHERE="$(dirname "$(readlink -f "$0")")"\nexec "$HERE/usr/bin/purple-pen" "$@"\n' > "$APPDIR/AppRun"
chmod 755 "$APPDIR/AppRun"
ARCH=x86_64 appimagetool "$APPDIR" "$SAIDA/PurplePen-rs-${VERSAO}-x86_64.AppImage"
echo "Feito: $SAIDA"
