#!/usr/bin/env bash
# Monta um projeto de exemplo com um print recusado numa tarefa que continua concluída, como se a
# recusa tivesse parado no meio.
# Uso: fixture-recusa-interrompida.sh <pasta> <vostok>
set -euo pipefail
TARGET="${1:?uso: fixture-recusa-interrompida.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-recusa-interrompida.sh <pasta> <vostok>}"
bash "$(dirname "${BASH_SOURCE[0]}")/fixture-olhar-depois.sh" "$TARGET" "$VOSTOK" >/dev/null
REVIEWS="$TARGET/vostok/work/tasks/SPEC-001/TASK-02/conferencias.md"
ROW="$(sed -n '/| EV-01 |/{s/conferida/recusada/;s/oraculo/chat/;s/aprovada pela máquina/cor errada/;p}' "$REVIEWS")"
printf '%s\n' "$ROW" >> "$REVIEWS"
echo "$TARGET"
