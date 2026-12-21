#!/usr/bin/env bash
# Cria três projetos de exemplo, um com três ondas e specs sem onda, outro sem onda nenhuma e um com uma onda só, para os prints da Árvore por onda do Trabalho (SPEC-127).
# Uso: bash apps/painel/scripts/fixture-trabalho-ondas.sh <pasta> <vostok>

set -euo pipefail

TARGET="${1:?uso: fixture-trabalho-ondas.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-trabalho-ondas.sh <pasta> <vostok>}"

mkdir -p "$TARGET"
cd "$TARGET"

"$VOSTOK" init --yes >/dev/null
for title in "Loja virtual" "Blog" "Newsletter"; do
  "$VOSTOK" project new "$title" >/dev/null
done

for project in PRJ-001 PRJ-002 PRJ-003; do
  file="vostok/work/projects/$project/estado.yml"
  sed "s/^status: draft$/status: approved/" "$file" > "$file.novo" && mv "$file.novo" "$file"
done

SPECS="vostok/work/specs"
ARCHIVE="vostok/work/.archive"
mkdir -p "$SPECS/refined" "$SPECS/draft" "$ARCHIVE"

# spec_file <id> <título> <status> <projeto> <onda>: a onda vazia não grava project_wave
spec_file() {
  local id="$1" title="$2" status="$3" parent="$4" wave="$5"
  printf -- '---\nid: %s\ntitle: "%s"\nstatus: %s\nauthor: "Exemplo"\ncreated_at: 2026-12-05T08:00:00Z\nupdated_at: 2026-12-05T09:00:00Z\ntags: []\ntype: feature\n' "$id" "$title" "$status"
  if [ -n "$parent" ]; then printf 'parent: %s\n' "$parent"; fi
  if [ -n "$wave" ]; then printf 'project_wave: %s\n' "$wave"; fi
  printf -- '---\n\n# %s\n\n## Objetivo\n\nSpec de exemplo.\n' "$title"
}

# open_spec <id> <título> <status> <pasta> <projeto> <onda>
open_spec() { spec_file "$1" "$2" "$3" "$5" "$6" > "$SPECS/$4/$1-exemplo.md"; }
# archived_spec <id> <título> <status> <projeto> <onda>
archived_spec() { mkdir -p "$ARCHIVE/$1" && spec_file "$1" "$2" "$3" "$4" "$5" > "$ARCHIVE/$1/spec.md"; }

# Loja virtual: a onda 1 pronta, a 2 com 2 de 5 (a cancelada fica fora da conta), a 3 por fazer e duas specs sem onda; 4 de 9 no projeto
archived_spec SPEC-001 "Catálogo" archived PRJ-001 1
archived_spec SPEC-004 "Carrinho" archived PRJ-001 2
archived_spec SPEC-005 "Cupons" archived PRJ-001 2
archived_spec SPEC-006 "Fidelidade" cancelled PRJ-001 2
open_spec SPEC-007 "Pagamento" draft draft PRJ-001 2
open_spec SPEC-008 "Entrega" draft draft PRJ-001 2
open_spec SPEC-009 "Frete" draft draft PRJ-001 2
open_spec SPEC-010 "Recibos" planned refined PRJ-001 3
open_spec SPEC-012 "Relatórios" draft draft PRJ-001 ""
archived_spec SPEC-013 "Suporte" archived PRJ-001 ""

# Blog: sem onda nenhuma
open_spec SPEC-015 "Posts" draft draft PRJ-002 ""
open_spec SPEC-016 "Comentários" planned refined PRJ-002 ""

# Newsletter: uma onda 2, com a mesma numeração da Loja virtual
open_spec SPEC-018 "Envio semanal" draft draft PRJ-003 2

echo "$TARGET"
