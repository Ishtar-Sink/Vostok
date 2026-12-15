#!/usr/bin/env bash
# Cria um projeto de exemplo com uma spec de N tarefas (padrão 40), para os prints do Quadro do Trabalho: 2 bloqueadas, 3 em execução e o resto a aprovar.
# Uso: bash apps/painel/scripts/fixture-trabalho-quadro.sh <pasta> <vostok> [N]

set -euo pipefail

TARGET="${1:?uso: fixture-trabalho-quadro.sh <pasta> <vostok> [N]}"
VOSTOK="${2:?uso: fixture-trabalho-quadro.sh <pasta> <vostok> [N]}"
COUNT="${3:-40}"

mkdir -p "$TARGET"
cd "$TARGET"
"$VOSTOK" init --yes >/dev/null

mkdir -p vostok/work/specs/refined
printf -- '---\nid: SPEC-001\ntitle: "Volume"\nstatus: planned\nauthor: "Exemplo"\ncreated_at: 2026-12-05T08:00:00Z\nupdated_at: 2026-12-05T09:00:00Z\ntags: []\ntype: feature\n---\n\n# Volume\n\nSpec de exemplo.\n' > vostok/work/specs/refined/SPEC-001-exemplo.md

for n in $(seq 1 "$COUNT"); do
  id="$(printf 'TASK-%03d' "$n")"
  dir="vostok/work/tasks/SPEC-001/$id"
  mkdir -p "$dir"
  if [ "$n" -le 2 ]; then status=blocked; elif [ "$n" -le 5 ]; then status=in_progress; else status=pending; fi
  printf 'id: %s\nspec: SPEC-001\ntitle: "Tarefa de volume %s"\ndescription: "Tarefa de exemplo."\nprofile: padrao\npersona: desenvolvedor\ndepends_on: []\ncloses_after: []\nwave: 1\ncovers: []\ntype: tarefa\nlabels: [SPEC-001]\nstatus: %s\nadjustments: 0\nattempts: 0\n' \
    "$id" "$n" "$status" > "$dir/estado.yml"
done

echo "$TARGET"
