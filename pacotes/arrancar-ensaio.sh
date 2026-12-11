#!/usr/bin/env bash
# Ensaio de arranque: corre o comando dado (o programa e os seus argumentos), espera e confirma que continua a correr
# ao fim de ESPERA segundos (por omissão 20); depois termina-o. Falha se o programa terminar antes, mostrando a saída.
# Uso: bash pacotes/arrancar-ensaio.sh <comando> [argumentos...]
set -uo pipefail

ESPERA="${ESPERA:-20}"
REGISTO="$(mktemp)"
"$@" >"$REGISTO" 2>&1 &
PID=$!
for _ in $(seq 1 "$ESPERA"); do
  if ! kill -0 "$PID" 2>/dev/null; then
    wait "$PID"
    CODIGO=$?
    echo "O programa terminou antes de $ESPERA s (código $CODIGO):" >&2
    cat "$REGISTO" >&2
    exit 1
  fi
  sleep 1
done
echo "O programa continua a correr ao fim de $ESPERA s."
# xvfb-run deixa o programa num processo filho: termina o grupo todo.
pkill -P "$PID" 2>/dev/null || true
kill "$PID" 2>/dev/null || true
wait "$PID" 2>/dev/null || true
cat "$REGISTO"
exit 0
