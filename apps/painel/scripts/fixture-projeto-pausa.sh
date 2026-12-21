#!/usr/bin/env bash
# Cria três projetos de exemplo, um em andamento, um pausado e um fechado com a pausa gravada, para os prints do selo do projeto (SPEC-127).
# Uso: bash apps/painel/scripts/fixture-projeto-pausa.sh <pasta> <vostok>; o <vostok> precisa trazer project pause (o binário desta árvore)

set -euo pipefail

TARGET="${1:?uso: fixture-projeto-pausa.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-projeto-pausa.sh <pasta> <vostok>}"

mkdir -p "$TARGET"
cd "$TARGET"

"$VOSTOK" init --yes >/dev/null
"$VOSTOK" project new "Loja virtual" >/dev/null
"$VOSTOK" project new "Blog" >/dev/null
"$VOSTOK" project new "Newsletter" >/dev/null

set_status() {
  local file="vostok/work/projects/$1/estado.yml"
  sed "s/^status: draft$/status: $2/" "$file" > "$file.novo" && mv "$file.novo" "$file"
}

set_status PRJ-001 approved
set_status PRJ-002 approved
set_status PRJ-003 closed

SPECS="vostok/work/specs"
mkdir -p "$SPECS/refined" "$SPECS/draft"

write_spec() {
  local path="$1" id="$2" title="$3" status="$4" parent="$5"
  {
    printf -- '---\nid: %s\ntitle: "%s"\nstatus: %s\n' "$id" "$title" "$status"
    printf 'author: "Exemplo"\ncreated_at: 2026-12-05T19:00:00Z\nupdated_at: 2026-12-05T19:30:00Z\ntags: []\ntype: feature\n'
    if [ -n "$parent" ]; then printf 'parent: %s\n' "$parent"; fi
    printf -- '---\n\n# %s\n\nSpec de exemplo.\n' "$title"
  } > "$path"
}

write_spec "$SPECS/refined/SPEC-001-catalogo.md" SPEC-001 "Catálogo" implemented PRJ-001
write_spec "$SPECS/draft/SPEC-002-carrinho.md" SPEC-002 "Carrinho" draft PRJ-001
write_spec "$SPECS/refined/SPEC-003-posts.md" SPEC-003 "Posts" implemented PRJ-002
write_spec "$SPECS/draft/SPEC-004-comentarios.md" SPEC-004 "Comentários" draft PRJ-002

"$VOSTOK" project pause PRJ-002 --motivo "prioridade mudou" >/dev/null
printf 'paused_at: 2026-12-10T12:00:00Z\npaused_reason: "pausado antes do fechamento"\n' >> vostok/work/projects/PRJ-003/estado.yml

echo "$TARGET"
