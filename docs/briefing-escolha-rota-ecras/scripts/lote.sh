#!/bin/bash
# usage: lote.sh <n> <item>...   item = Comando:nome or D:Dialogo:nome
S=/tmp/claude-0/s/178697407159/scratchpad
n=$1; shift; D=$S/lote$n; mkdir -p $D
for it in "$@"; do
  nome=${it##*:}; cmd=${it%:*}
  for sz in 1366x768 958x600 600x450; do $S/capturar.sh $cmd 1 ${sz%x*} ${sz#*x} $D/${nome}_${sz}.png; done
  montage $D/${nome}_1366x768.png $D/${nome}_958x600.png $D/${nome}_600x450.png -tile 3x1 -geometry +6+0 -background '#444' -resize x768 $D/folha_${nome}.png
done
echo FIM
