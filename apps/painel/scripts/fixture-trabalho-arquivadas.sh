#!/usr/bin/env bash
# Cria um projeto de exemplo com uma spec aberta e uma spec arquivada com 3 tarefas e uma evidência, para os prints do Trabalho.
# Uso: bash apps/painel/scripts/fixture-trabalho-arquivadas.sh <pasta> <vostok>

set -euo pipefail

TARGET="${1:?uso: fixture-trabalho-arquivadas.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-trabalho-arquivadas.sh <pasta> <vostok>}"

mkdir -p "$TARGET"
cd "$TARGET"
"$VOSTOK" init --yes >/dev/null

spec_file() {
  printf -- '---\nid: %s\ntitle: "%s"\nstatus: %s\nauthor: "Exemplo"\ncreated_at: 2026-12-05T08:00:00Z\nupdated_at: 2026-12-05T09:00:00Z\ntags: []\ntype: feature\n---\n\n# %s\n\n## Objetivo\n\nSpec de exemplo.\n' "$1" "$2" "$3" "$2"
}

task_state() {
  printf 'id: %s\nspec: %s\ntitle: "%s"\ndescription: "Tarefa de exemplo."\nprofile: padrao\npersona: desenvolvedor\ndepends_on: []\ncloses_after: []\nwave: 1\ncovers: []\ntype: tarefa\nlabels: [%s]\nstatus: %s\nadjustments: 0\nattempts: 0\n' "$1" "$2" "$3" "$2" "$4"
}

mkdir -p vostok/work/specs/refined
spec_file SPEC-001 "Catálogo" planned > vostok/work/specs/refined/SPEC-001-catalogo.md
mkdir -p vostok/work/tasks/SPEC-001/TASK-01
task_state TASK-01 SPEC-001 "Vitrine" in_progress > vostok/work/tasks/SPEC-001/TASK-01/estado.yml

ARCHIVE="vostok/work/.archive/SPEC-010"
mkdir -p "$ARCHIVE/tasks"
spec_file SPEC-010 "Recibos" implemented > "$ARCHIVE/spec.md"
for n in 1 2 3; do
  dir="$ARCHIVE/tasks/TASK-0$n"
  mkdir -p "$dir/evidencias"
  task_state "TASK-0$n" SPEC-010 "Recibo parte $n" done > "$dir/estado.yml"
done
printf '### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n- `saida.txt` (automática): `true`\n  - Título: Saída do recibo\n  - Prova: o recibo é gerado.\n  - Trecho: `ok`\n  - Falha: se aparecer `erro`, o recibo quebrou.\n' > "$ARCHIVE/tasks/TASK-01/verificacao.md"
printf 'ok\n' > "$ARCHIVE/tasks/TASK-01/evidencias/saida.txt"

echo "$TARGET"
