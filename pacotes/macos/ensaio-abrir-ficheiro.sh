#!/usr/bin/env bash
# Ensaio (macOS): o programa abre um .ppen entregue pelo Finder? Um duplo clique no Finder corresponde a
# "open -a PurplePen.app <ficheiro>": o macOS entrega o ficheiro por um evento da aplicação (Apple Event), não pela
# linha de comandos. Compara com o caso de controlo, "open -a PurplePen.app --args <ficheiro>" (linha de comandos).
# Um evento aberto fica registado como LastLoadedFile nas definições do programa; o ensaio lê esse registo.
# Só informa: termina sempre com 0 e escreve RESULTADO controlo=<sim|nao> finder=<sim|nao>.
# Uso: bash pacotes/macos/ensaio-abrir-ficheiro.sh <PurplePen.app>
set -uo pipefail

APP="$(cd "$1" && pwd)"
EXE="$APP/Contents/MacOS/purple-pen"
DEFINICOES="$HOME/Library/Application Support/PurplePen-rs/PurplePenSettings.json"
PASTA="$(mktemp -d)"
cp "$APP/Contents/Resources/Samples/"* "$PASTA/"
FICHEIRO="$PASTA/Sample Event.ppen"
export PP_SEM_ATUALIZACAO=1

parar() {
  pkill -f "$EXE" 2>/dev/null || true
  sleep 2
}

# Corre um modo de abertura e diz se o evento ficou registado como o último aberto.
ensaiar() {
  parar
  rm -f "$DEFINICOES"
  "$@"
  for _ in $(seq 1 30); do
    if [ -f "$DEFINICOES" ] && grep -q "Sample Event.ppen" "$DEFINICOES"; then
      parar
      echo sim
      return
    fi
    sleep 1
  done
  parar
  echo nao
}

# O Launch Services tem de conhecer a aplicação e o tipo .ppen da sua Info.plist.
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$APP" || true

CONTROLO="$(ensaiar open -n --env PP_SEM_ATUALIZACAO=1 -a "$APP" --args "$FICHEIRO")"
echo "Controlo (linha de comandos): $CONTROLO"
FINDER="$(ensaiar open --env PP_SEM_ATUALIZACAO=1 -a "$APP" "$FICHEIRO")"
echo "Finder (evento da aplicação): $FINDER"
# Também como o Finder escolhe a aplicação: pelo tipo do ficheiro, sem -a.
TIPO="$(ensaiar open --env PP_SEM_ATUALIZACAO=1 "$FICHEIRO")"
echo "Finder (aplicação escolhida pelo tipo .ppen): $TIPO"
echo "RESULTADO controlo=$CONTROLO finder=$FINDER tipo=$TIPO"
rm -rf "$PASTA"
exit 0
