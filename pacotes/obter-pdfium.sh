#!/usr/bin/env bash
# Descarrega o PDFium chromium/8100 (pacotes NuGet bblanchon.pdfium.*, os mesmos da migração e do release.yml),
# confirma o SHA-256 do pacote e copia a biblioteca para vendor/pdfium/<plataforma>/, onde o programa a procura nas
# compilações de desenvolvimento e onde os guiões de pacotes/ a vão buscar.
# Uso (a partir de qualquer pasta): bash pacotes/obter-pdfium.sh <linux-x64 | mac-arm64 | mac-x64 | win-x64>
# Licenças do PDFium: ver licenses/ e THIRD-PARTY-NOTICES.md.
set -euo pipefail

RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
PLATAFORMA="${1:?indique a plataforma: linux-x64, mac-arm64, mac-x64 ou win-x64}"
VERSAO_NUGET="157.0.8100"

case "$PLATAFORMA" in
  linux-x64) PACOTE=linux; SHA=de8714a5caf0080a567b709dcc50f38ba3246a900546b0ba403acb16e23d8249
             ENTRADA=runtimes/linux-x64/native/libpdfium.so; NOME=libpdfium.so ;;
  mac-arm64) PACOTE=macos; SHA=1447257f278f9e5abfa3cc8bc5019faf7b163461089af3927cd366be178af789
             ENTRADA=runtimes/osx-arm64/native/libpdfium.dylib; NOME=libpdfium.dylib ;;
  mac-x64)   PACOTE=macos; SHA=1447257f278f9e5abfa3cc8bc5019faf7b163461089af3927cd366be178af789
             ENTRADA=runtimes/osx-x64/native/libpdfium.dylib; NOME=libpdfium.dylib ;;
  win-x64)   PACOTE=win32; SHA=5d4f22cd4cab25377e36bc32018cc2051fa8334c2ee5b187449a02e22c092f91
             ENTRADA=runtimes/win-x64/native/pdfium.dll; NOME=pdfium.dll ;;
  *) echo "Plataforma desconhecida: $PLATAFORMA" >&2; exit 1 ;;
esac

DESTINO="$RAIZ/vendor/pdfium/$PLATAFORMA"
if [ -f "$DESTINO/$NOME" ]; then
  echo "Já existe: $DESTINO/$NOME"
  exit 0
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
URL="https://api.nuget.org/v3-flatcontainer/bblanchon.pdfium.$PACOTE/$VERSAO_NUGET/bblanchon.pdfium.$PACOTE.$VERSAO_NUGET.nupkg"
curl -sSfL --retry 4 -o "$TMP/pdfium.nupkg" "$URL"
if command -v sha256sum >/dev/null; then
  OBTIDO="$(sha256sum "$TMP/pdfium.nupkg" | cut -d' ' -f1)"
else
  OBTIDO="$(shasum -a 256 "$TMP/pdfium.nupkg" | cut -d' ' -f1)"
fi
if [ "$OBTIDO" != "$SHA" ]; then
  echo "SHA-256 do pacote PDFium inesperado: $OBTIDO (esperado $SHA)" >&2
  exit 1
fi
mkdir -p "$DESTINO"
if command -v unzip >/dev/null; then
  unzip -o -j -q "$TMP/pdfium.nupkg" "$ENTRADA" -d "$DESTINO"
else
  python3 -c 'import sys, zipfile, shutil
with zipfile.ZipFile(sys.argv[1]) as z, z.open(sys.argv[2]) as e, open(sys.argv[3], "wb") as s: shutil.copyfileobj(e, s)' \
    "$TMP/pdfium.nupkg" "$ENTRADA" "$DESTINO/$NOME"
fi
echo "PDFium: $DESTINO/$NOME"
