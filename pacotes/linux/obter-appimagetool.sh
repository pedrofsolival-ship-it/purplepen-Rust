#!/usr/bin/env bash
# Descarrega o appimagetool 1.9.1 e o runtime do AppImage 20251108 (projeto AppImage, versões fixas, verificadas por
# SHA-256) para vendor/appimagetool/. O construir-linux.sh usa-os quando existem: o AppImage fica igual de uma
# compilação para a outra, sem depender da versão "continuous" que o appimagetool descarregaria.
# Uso (de qualquer pasta): bash pacotes/linux/obter-appimagetool.sh
set -euo pipefail

RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
DESTINO="$RAIZ/vendor/appimagetool"
mkdir -p "$DESTINO"

obter() { # <endereço> <ficheiro> <sha256>
  local ficheiro="$DESTINO/$2"
  if [ -f "$ficheiro" ] && [ "$(sha256sum "$ficheiro" | cut -d' ' -f1)" = "$3" ]; then
    return
  fi
  curl -sSfL --retry 4 -o "$ficheiro.tmp" "$1"
  local obtido
  obtido="$(sha256sum "$ficheiro.tmp" | cut -d' ' -f1)"
  if [ "$obtido" != "$3" ]; then
    rm -f "$ficheiro.tmp"
    echo "SHA-256 inesperado de $2: $obtido (esperado $3)" >&2
    exit 1
  fi
  mv "$ficheiro.tmp" "$ficheiro"
  chmod +x "$ficheiro"
}

obter https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
  appimagetool-x86_64.AppImage ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
obter https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
  runtime-x86_64 2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
echo "appimagetool: $DESTINO"
