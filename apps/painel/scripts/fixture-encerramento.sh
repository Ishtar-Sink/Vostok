#!/usr/bin/env bash
# Soma ao projeto de fixture-fila.sh uma terceira tarefa a conferir, uma tarefa já conferida e uma spec
# arquivada com evidência, para o vídeo e os prints do encerramento da conferência e de "Continuar na fila".
# Uso: bash apps/painel/scripts/fixture-encerramento.sh <pasta> <vostok>

set -euo pipefail

TARGET="${1:?uso: fixture-encerramento.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-encerramento.sh <pasta> <vostok>}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

bash "$HERE/fixture-fila.sh" "$TARGET" "$VOSTOK" >/dev/null
cd "$TARGET"

# Cria uma tarefa a partir da TASK-01 da fila, só com o log: <pasta da tarefa> <spec> <id> <título> <status> <título da evidência>
write_log_task() {
  local dir="$1" spec="$2" id="$3" title="$4" status="$5" evidence="$6"
  mkdir -p "$dir"
  cp -R vostok/work/tasks/SPEC-001/TASK-01/. "$dir"
  rm "$dir/evidencias/tela.png"
  sed -e "s/^id: .*/id: $id/" -e "s/^spec: .*/spec: $spec/" -e "s/^title: .*/title: \"$title\"/" -e "s/^status: .*/status: $status/" \
    vostok/work/tasks/SPEC-001/TASK-01/estado.yml > "$dir/estado.yml"
  printf '### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n- `log.txt` (automática): `true`\n  - Título: %s\n  - Trecho: as linhas `test a ... ok` e `test b ... ok`.\n  - Falha: se aparecer `FAILED`, o teste quebrou.\n' "$evidence" > "$dir/verificacao.md"
}

# Grava a evidência EV-01 da tarefa como conferida, no formato de conferencias.md.
accept_log() {
  local dir="$1" hash
  hash="$(python3 -c 'import hashlib, sys; print(hashlib.sha256(open(sys.argv[1], "rb").read()).hexdigest()[:8])' "$dir/evidencias/log.txt")"
  printf '| ID | Arquivo | Estado | sha256 | Data | Origem | Texto |\n|---|---|---|---|---|---|---|\n| EV-01 | log.txt | conferida | %s | 2026-12-05T12:00:00Z | painel | ok |\n' "$hash" > "$dir/conferencias.md"
}

write_log_task vostok/work/tasks/SPEC-001/TASK-03 SPEC-001 TASK-03 "Busca" awaiting_review "Testes da busca passam"
write_log_task vostok/work/tasks/SPEC-001/TASK-04 SPEC-001 TASK-04 "Rodapé" awaiting_review "Testes do rodapé passam"
accept_log vostok/work/tasks/SPEC-001/TASK-04

ARCHIVE="vostok/work/.archive/SPEC-010"
write_log_task "$ARCHIVE/tasks/TASK-01" SPEC-010 TASK-01 "Recibos" done "Testes do recibo passam"
accept_log "$ARCHIVE/tasks/TASK-01"
sed -e 's/^id: .*/id: SPEC-010/' -e 's/^title: .*/title: "Recibos"/' -e 's/^status: .*/status: implemented/' -e 's/^# .*/# Recibos/' \
  vostok/work/specs/refined/SPEC-001-painel-novo.md > "$ARCHIVE/spec.md"

echo "$TARGET"
