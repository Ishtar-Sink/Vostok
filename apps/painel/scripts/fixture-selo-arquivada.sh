#!/usr/bin/env bash
# Cria um projeto de exemplo com uma spec archived e uma cancelled no arquivo, para os prints do selo Arquivada (SPEC-127).
# Uso: bash apps/painel/scripts/fixture-selo-arquivada.sh <pasta> <vostok>

set -euo pipefail

TARGET="${1:?uso: fixture-selo-arquivada.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-selo-arquivada.sh <pasta> <vostok>}"

mkdir -p "$TARGET"
cd "$TARGET"
"$VOSTOK" init --yes >/dev/null

spec_file() {
  printf -- '---\nid: %s\ntitle: "%s"\nstatus: %s\nauthor: "Exemplo"\ncreated_at: 2026-12-05T08:00:00Z\nupdated_at: 2026-12-05T09:00:00Z\ntags: []\ntype: feature\n---\n\n# %s\n\n## Objetivo\n\nSpec de exemplo.\n' "$1" "$2" "$3" "$2"
}

mkdir -p vostok/work/specs/refined
spec_file SPEC-001 "Catálogo" planned > vostok/work/specs/refined/SPEC-001-catalogo.md

mkdir -p vostok/work/.archive/SPEC-010
spec_file SPEC-010 "Recibos" archived > vostok/work/.archive/SPEC-010/spec.md
mkdir -p vostok/work/.archive/SPEC-011
spec_file SPEC-011 "Pedidos" cancelled > vostok/work/.archive/SPEC-011/spec.md

echo "$TARGET"
