#!/usr/bin/env bash
# Cria um projeto de exemplo com um projeto e specs filhas, e cinco specs sem projeto (uma com 3 tarefas, uma com 1 tarefa e três sem tarefas), para os prints da Árvore e da Lista do Trabalho.
# Uso: bash apps/painel/scripts/fixture-trabalho-grupo.sh <pasta> <vostok>
# Depois: abra /trabalho?vista=arvore&nivel=specs&estado=todas (as specs sem projeto ficam sob "Specs sem projeto").

set -euo pipefail

TARGET="${1:?uso: fixture-trabalho-grupo.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-trabalho-grupo.sh <pasta> <vostok>}"
HERE="$(cd "$(dirname "$0")" && pwd)"

bash "$HERE/fixture-projeto.sh" "$TARGET" "$VOSTOK" >/dev/null
cd "$TARGET"

write_spec() {
  printf -- '---\nid: %s\ntitle: "%s"\nstatus: %s\nauthor: "Exemplo"\ncreated_at: 2026-12-05T19:00:00Z\nupdated_at: 2026-12-05T19:30:00Z\ntags: []\ntype: feature\n---\n\n# %s\n\nSpec de exemplo.\n' "$1" "$2" "$3" "$2" > "vostok/work/specs/refined/$1-exemplo.md"
}

write_task() {
  local spec="$1" id="$2" title="$3" status="$4" dir="vostok/work/tasks/$1/$2"
  mkdir -p "$dir"
  printf 'id: %s\nspec: %s\ntitle: "%s"\ndescription: "Tarefa de exemplo."\nprofile: padrao\npersona: desenvolvedor\ndepends_on: []\ncloses_after: []\nwave: 1\ncovers: []\ntype: tarefa\nlabels: [%s]\nstatus: %s\nadjustments: 0\nattempts: 0\n' "$id" "$spec" "$title" "$spec" "$status" > "$dir/estado.yml"
}

write_spec SPEC-005 "Relatórios" planned
write_task SPEC-005 TASK-01 "Exportar" done
write_task SPEC-005 TASK-02 "Agendar" in_progress
write_task SPEC-005 TASK-03 "Enviar por e-mail" blocked
write_spec SPEC-006 "Avisos" planned
write_task SPEC-006 TASK-01 "Notificar" pending
write_spec SPEC-007 "Recibo" refined
write_spec SPEC-008 "Busca" refined

echo "$TARGET"
