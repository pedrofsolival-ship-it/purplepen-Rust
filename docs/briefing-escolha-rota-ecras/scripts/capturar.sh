#!/bin/bash
# usage: capturar.sh <comando> <separador> <largura> <altura> <saida.png>
S=/tmp/claude-0/s/178697407159/scratchpad
cd $S/demo
pkill -f target/debug/purple-pen; sleep 1
pgrep Xvfb >/dev/null || { (Xvfb :99 -screen 0 1920x1080x24 >/dev/null 2>&1 &); sleep 2; }
if [[ $1 == D:* ]]; then GANCHO="PROTO_DIALOGO=${1#D:}"; else GANCHO="PROTO_COMANDO=$1"; fi
(env "$GANCHO" DISPLAY=:99 LANG=pt_PT.UTF-8 LC_ALL=pt_PT.UTF-8 LIBGL_ALWAYS_SOFTWARE=1 HOME=$PWD/home \
  PROTO_SEPARADOR=$2 /home/user/purplepen-Rust/target/debug/purple-pen "Escolha de rota.ppen" > app.log 2>&1 &)
sleep 5
python3 -I $S/xctl.py resize:$3,$4 sleep:22 move:5,$(( $4 - 5 )) sleep:1
DISPLAY=:99 import -window root /tmp/full.png
convert /tmp/full.png -crop ${3}x${4}+0+0 +repage "$5"
pkill -f target/debug/purple-pen
