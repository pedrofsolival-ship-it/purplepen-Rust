#!/usr/bin/env bash
# Constroi o .deb (dpkg-deb) e, se houver appimagetool, o AppImage do Purple Pen (Rust).
# Ensaiado em Ubuntu 24.04 x86_64 (contentor e CI .github/workflows/plataformas.yml): compila, o .deb instala-se e o
# programa arranca.
#
# Precisa de: Linux x86_64 (Debian 12, Ubuntu 22.04 ou mais recentes), Rust estavel (rustup), os pacotes de
#   desenvolvimento libfontconfig1-dev e libfreetype-dev (ligacao do Skia), curl e unzip (PDFium), dpkg-deb e, para o
#   AppImage, o appimagetool fixo de pacotes/linux/obter-appimagetool.sh (ou um appimagetool no PATH; SEM_APPIMAGE=1
#   salta o AppImage).
# Descargas: o PDFium chromium/8100 (pacotes/obter-pdfium.sh, verificado por SHA-256) e os binarios Skia
#   pre-compilados do skia-safe, que o cargo descarrega no primeiro build.
# A versao do pacote e a do Cargo.toml da raiz.
# Uso (de qualquer pasta): bash pacotes/linux/construir-linux.sh
set -euo pipefail

RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
ASSETS="$RAIZ/assets"
VERSAO="$(sed -n 's/^version = "\(.*\)"/\1/p' "$RAIZ/Cargo.toml" | head -n 1)"
SAIDA="${SAIDA:-$RAIZ/pacotes/saida}"
EXE="${CARGO_TARGET_DIR:-$RAIZ/target}/release/purple-pen"
PDFIUM="$RAIZ/vendor/pdfium/linux-x64/libpdfium.so"

[ -n "$VERSAO" ] || { echo "Versao nao encontrada no Cargo.toml"; exit 1; }
bash "$RAIZ/pacotes/obter-pdfium.sh" linux-x64
(cd "$RAIZ" && cargo build --release -p pp-app --locked)

# Disposicao: o programa procura ../share/purple-pen a partir da pasta do executavel (usr/bin).
instalar_em() {
  local D="$1"
  install -Dm755 "$EXE" "$D/usr/bin/purple-pen"
  install -Dm644 "$PDFIUM" "$D/usr/share/purple-pen/libpdfium.so"
  mkdir -p "$D/usr/share/purple-pen/fonts" "$D/usr/share/purple-pen/Samples"
  # Os mesmos ficheiros do instalador de Windows (instalador/PurplePen-rs.iss), licencas incluidas.
  cp "$ASSETS"/fonts/*.ttf "$ASSETS"/fonts/*.otf "$ASSETS"/fonts/LICENSE.txt "$ASSETS"/fonts/GUST-FONT-LICENSE.txt \
     "$D/usr/share/purple-pen/fonts/"
  cp "$RAIZ/crates/pp-ui/assets/fonts/OFL.txt" "$D/usr/share/purple-pen/fonts/OFL-Inter-SourceSans3.txt"
  mkdir -p "$D/usr/share/doc/purple-pen/licenses"
  cp "$RAIZ"/licenses/*.txt "$D/usr/share/doc/purple-pen/licenses/"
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
Depends: libc6, libstdc++6, libgcc-s1, libfontconfig1, libfreetype6, libegl1, libxkbcommon0, libxkbcommon-x11-0,
 libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libwayland-client0, libwayland-egl1
Recommends: libegl-mesa0, cups-client
Description: Purple Pen (Rust), orienteering course designer
 Porte para Rust do Purple Pen. Associa os ficheiros .ppen.
CTRL
printf '#!/bin/sh\nset -e\nupdate-mime-database /usr/share/mime || true\nupdate-desktop-database || true\n' > "$DEB/DEBIAN/postinst"
chmod 755 "$DEB/DEBIAN/postinst"
dpkg-deb --build --root-owner-group "$DEB" "$SAIDA/purple-pen-rs_${VERSAO}_amd64.deb"
# Alternativa: cargo install cargo-deb e cargo deb -p pp-app (precisa de [package.metadata.deb] com os mesmos activos).

# ---- AppImage ----
# O appimagetool e o runtime fixos de pacotes/linux/obter-appimagetool.sh, se existirem; senao, o appimagetool do PATH.
FERRAMENTAS="$RAIZ/vendor/appimagetool"
if [ -x "$FERRAMENTAS/appimagetool-x86_64.AppImage" ] && [ -f "$FERRAMENTAS/runtime-x86_64" ]; then
  appimagetool() {
    "$FERRAMENTAS/appimagetool-x86_64.AppImage" --appimage-extract-and-run --runtime-file "$FERRAMENTAS/runtime-x86_64" "$@"
  }
elif [ -n "${SEM_APPIMAGE:-}" ] || ! command -v appimagetool >/dev/null; then
  echo "AppImage saltado (SEM_APPIMAGE ou sem appimagetool). Feito: $SAIDA"
  exit 0
fi
if [ -n "${SEM_APPIMAGE:-}" ]; then
  echo "AppImage saltado (SEM_APPIMAGE). Feito: $SAIDA"
  exit 0
fi
APPDIR="$SAIDA/PurplePen.AppDir"
rm -rf "$APPDIR"
instalar_em "$APPDIR"
cp "$RAIZ/pacotes/linux/purple-pen.desktop" "$APPDIR/purple-pen.desktop"
cp "$ASSETS/AppIcon/PurplePen.256x256.png" "$APPDIR/purple-pen.png"
printf '#!/bin/sh\nHERE="$(dirname "$(readlink -f "$0")")"\nexec "$HERE/usr/bin/purple-pen" "$@"\n' > "$APPDIR/AppRun"
chmod 755 "$APPDIR/AppRun"
ARCH=x86_64 appimagetool "$APPDIR" "$SAIDA/PurplePen-rs-${VERSAO}-x86_64.AppImage"
echo "Feito: $SAIDA"
