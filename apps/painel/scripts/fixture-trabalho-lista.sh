#!/usr/bin/env bash
# Cria um projeto de exemplo com uma spec de N tarefas (padrão 320), para os prints do limite de linhas do Trabalho.
# Uso: bash apps/painel/scripts/fixture-trabalho-lista.sh <pasta> <vostok> [N]

set -euo pipefail

TARGET="${1:?uso: fixture-trabalho-lista.sh <pasta> <vostok> [N]}"
VOSTOK="${2:?uso: fixture-trabalho-lista.sh <pasta> <vostok> [N]}"
COUNT="${3:-320}"

mkdir -p "$TARGET"
cd "$TARGET"
"$VOSTOK" init --yes >/dev/null

mkdir -p vostok/work/specs/refined
printf -- '---\nid: SPEC-001\ntitle: "Volume"\nstatus: planned\nauthor: "Exemplo"\ncreated_at: 2026-12-05T08:00:00Z\nupdated_at: 2026-12-05T09:00:00Z\ntags: []\ntype: feature\n---\n\n# Volume\n\nSpec de exemplo.\n' > vostok/work/specs/refined/SPEC-001-exemplo.md

for n in $(seq 1 "$COUNT"); do
  id="$(printf 'TASK-%03d' "$n")"
  dir="vostok/work/tasks/SPEC-001/$id"
  mkdir -p "$dir"
  case $((n % 3)) in 0) status=done ;; 1) status=pending ;; *) status=in_progress ;; esac
  printf 'id: %s\nspec: SPEC-001\ntitle: "Tarefa de volume %s"\ndescription: "Tarefa de exemplo."\nprofile: padrao\npersona: desenvolvedor\ndepends_on: []\ncloses_after: []\nwave: %s\ncovers: []\ntype: tarefa\nlabels: [SPEC-001]\nstatus: %s\nadjustments: 0\nattempts: 0\n' \
    "$id" "$n" "$(( (n - 1) / 40 + 1 ))" "$status" > "$dir/estado.yml"
done

echo "$TARGET"
