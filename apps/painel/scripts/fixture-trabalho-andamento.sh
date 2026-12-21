#!/usr/bin/env bash
# Cria quatro projetos de exemplo, com rascunhos, specs arquivadas e uma pausa, para os prints do filtro e do progresso do Trabalho (SPEC-127).
# Uso: bash apps/painel/scripts/fixture-trabalho-andamento.sh <pasta> <vostok>; o <vostok> precisa trazer project pause (o binário desta árvore)

set -euo pipefail

TARGET="${1:?uso: fixture-trabalho-andamento.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-trabalho-andamento.sh <pasta> <vostok>}"

mkdir -p "$TARGET"
cd "$TARGET"

"$VOSTOK" init --yes >/dev/null
for title in "Loja virtual" "Blog" "Newsletter" "Painel interno"; do
  "$VOSTOK" project new "$title" >/dev/null
done

for project in PRJ-001 PRJ-002 PRJ-003 PRJ-004; do
  file="vostok/work/projects/$project/estado.yml"
  sed "s/^status: draft$/status: approved/" "$file" > "$file.novo" && mv "$file.novo" "$file"
done

SPECS="vostok/work/specs"
ARCHIVE="vostok/work/.archive"
mkdir -p "$SPECS/refined" "$SPECS/draft" "$ARCHIVE"

spec_file() {
  local id="$1" title="$2" status="$3" parent="$4"
  printf -- '---\nid: %s\ntitle: "%s"\nstatus: %s\nauthor: "Exemplo"\ncreated_at: 2026-12-05T08:00:00Z\nupdated_at: 2026-12-05T09:00:00Z\ntags: []\ntype: feature\n' "$id" "$title" "$status"
  if [ -n "$parent" ]; then printf 'parent: %s\n' "$parent"; fi
  printf -- '---\n\n# %s\n\n## Objetivo\n\nSpec de exemplo.\n' "$title"
}

open_spec() { spec_file "$1" "$2" "$3" "$5" > "$SPECS/$4/$1-exemplo.md"; }
archived_spec() { mkdir -p "$ARCHIVE/$1" && spec_file "$1" "$2" "$3" "$4" > "$ARCHIVE/$1/spec.md"; }

archived_spec SPEC-001 "Catálogo" archived PRJ-001
archived_spec SPEC-002 "Pedidos" archived PRJ-001
archived_spec SPEC-012 "Cupons" cancelled PRJ-001
open_spec SPEC-003 "Carrinho" planned refined PRJ-001
open_spec SPEC-004 "Pagamento" draft draft PRJ-001
open_spec SPEC-005 "Entrega" draft draft PRJ-001
open_spec SPEC-006 "Frete" implemented refined PRJ-001

archived_spec SPEC-007 "Posts" archived PRJ-002
archived_spec SPEC-008 "Comentários" archived PRJ-002

open_spec SPEC-009 "Relatórios" draft draft PRJ-004
open_spec SPEC-010 "Permissões" planned refined PRJ-004
"$VOSTOK" project pause PRJ-004 --motivo "prioridade mudou" >/dev/null

open_spec SPEC-011 "Ideia solta" draft draft ""

echo "$TARGET"
