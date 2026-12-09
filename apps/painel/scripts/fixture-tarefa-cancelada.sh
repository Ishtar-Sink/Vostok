#!/usr/bin/env bash
# Cria um projeto de exemplo com uma spec planejada cujas ondas têm tarefa concluída e cancelada,
# para os prints do painel com tarefa cancelada (SPEC-119).
# Uso: bash apps/painel/scripts/fixture-tarefa-cancelada.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh / <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-tarefa-cancelada.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-tarefa-cancelada.sh <pasta> <vostok>}"

mkdir -p "$TARGET"
cd "$TARGET"

"$VOSTOK" init --yes >/dev/null

SPECS="vostok/work/specs"
mkdir -p "$SPECS/refined"
printf -- '---\nid: SPEC-001\ntitle: "Recibos"\nstatus: planned\nauthor: "Exemplo"\ncreated_at: 2026-12-05T19:00:00Z\nupdated_at: 2026-12-05T19:30:00Z\ntags: []\ntype: feature\n---\n\n# Recibos\n\nSpec de exemplo.\n' > "$SPECS/refined/SPEC-001-recibos.md"

write_task() {
  local id="$1" title="$2" status="$3" wave="$4" depends="$5" extra="${6:-}" dir="vostok/work/tasks/SPEC-001/$1"
  mkdir -p "$dir"
  printf 'id: %s\nspec: SPEC-001\ntitle: "%s"\ndescription: "Tarefa de exemplo."\nprofile: padrao\npersona: desenvolvedor\ndepends_on: %s\ncloses_after: []\nwave: %s\ncovers: []\ntype: tarefa\nlabels: [SPEC-001]\nstatus: %s\nadjustments: 0\nattempts: 0\n%s' "$id" "$title" "$depends" "$wave" "$status" "$extra" > "$dir/estado.yml"
}

write_task TASK-01 "Gerar o recibo" done 1 "[]"
write_task TASK-02 "Enviar por e-mail" cancelled 1 "[]" 'cancelled_at: 2026-12-09T10:00:00Z
cancel_reason: "Serviço de e-mail indisponível"
'
write_task TASK-03 "Anexar ao pedido" approved 2 "[TASK-02]"
write_task TASK-04 "Listar os recibos" pending 2 "[]"
