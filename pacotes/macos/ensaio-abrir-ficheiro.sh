#!/usr/bin/env bash
# Ensaio (macOS): a aplicacao abre os .ppen entregues pelo Finder. Um duplo clique no Finder corresponde a
# "open -a PurplePen.app <ficheiro>" (ou "open <ficheiro>"): o macOS entrega o ficheiro por um evento da aplicacao, que
# o lancador (pacotes/macos/lancador.m) passa ao purple-pen como argumento. Um evento aberto fica registado como
# LastLoadedFile nas definicoes do programa; o ensaio le esse registo.
# Casos: linha de comandos (controlo), Finder com a aplicacao indicada, Finder pelo tipo .ppen, e um segundo ficheiro
# aberto com o programa ja aberto (abre noutra janela e a primeira continua). Termina com 1 se algum falhar.
# Uso: bash pacotes/macos/ensaio-abrir-ficheiro.sh <PurplePen.app>
set -uo pipefail

APP="$(cd "$1" && pwd)"
DEFINICOES="$HOME/Library/Application Support/PurplePen-rs/PurplePenSettings.json"
PASTA="$(mktemp -d)"
cp "$APP/Contents/Resources/Samples/"* "$PASTA/"
A="$PASTA/Sample Event.ppen"
B="$PASTA/Segundo Evento.ppen"
cp "$A" "$B"
ABRIR=(open --env PP_SEM_ATUALIZACAO=1)

parar() {
  pkill -f "$APP/Contents/MacOS/" 2>/dev/null || true
  sleep 2
}

# Espera ate 30 s que o ultimo evento aberto seja o ficheiro de nome $1.
esperar() {
  for _ in $(seq 1 30); do
    if [ -f "$DEFINICOES" ] && grep -q "$1" "$DEFINICOES"; then
      echo sim
      return
    fi
    sleep 1
  done
  echo nao
}

# Corre um modo de abertura do ficheiro A, a partir do programa fechado.
ensaiar() {
  parar
  rm -f "$DEFINICOES"
  "$@"
  esperar "Sample Event.ppen"
  parar
}

/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$APP" || true

CONTROLO="$(ensaiar "${ABRIR[@]}" -n -a "$APP" --args "$A")"
echo "Linha de comandos (controlo): $CONTROLO"
FINDER="$(ensaiar "${ABRIR[@]}" -a "$APP" "$A")"
echo "Finder, com a aplicacao indicada: $FINDER"
TIPO="$(ensaiar "${ABRIR[@]}" "$A")"
echo "Finder, aplicacao escolhida pelo tipo .ppen: $TIPO"

# Segundo ficheiro com o programa ja aberto.
parar
rm -f "$DEFINICOES"
"${ABRIR[@]}" -a "$APP" "$A"
PRIMEIRO="$(esperar "Sample Event.ppen")"
"${ABRIR[@]}" -a "$APP" "$B"
SEGUNDO="$(esperar "Segundo Evento.ppen")"
JANELAS="$(pgrep -f "$APP/Contents/MacOS/purple-pen" | wc -l | tr -d ' ')"
echo "Segundo ficheiro com o programa aberto: primeiro=$PRIMEIRO segundo=$SEGUNDO programas abertos=$JANELAS"
parar
rm -rf "$PASTA"

echo "RESULTADO controlo=$CONTROLO finder=$FINDER tipo=$TIPO segundo=$SEGUNDO programas=$JANELAS"
if [ "$CONTROLO$FINDER$TIPO$PRIMEIRO$SEGUNDO" = "simsimsimsimsim" ] && [ "$JANELAS" = 2 ]; then
  exit 0
fi
exit 1
