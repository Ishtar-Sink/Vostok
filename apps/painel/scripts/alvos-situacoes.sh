#!/usr/bin/env bash
# Mede os alvos de toque de /configuracoes em 400 px em seis situações, sobre uma pasta temporária (fixture-projeto.sh).
# Uso: bash apps/painel/scripts/alvos-situacoes.sh (da raiz do projeto). Sai com 1 se alguma situação falhar ou não gravar o relatório.
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
BIN="$ROOT/apps/cli/target/debug/vostok"
DIR="$(mktemp -d)"
trap 'rm -rf "$DIR"' EXIT
bash "$ROOT/apps/painel/scripts/fixture-projeto.sh" "$DIR" "$BIN" >/dev/null || exit 1

failed=0
while IFS='|' read -r rota digitar clicar; do
  rm -f "$DIR/alvos.txt"
  PAINEL_PASTA="$DIR" PAINEL_BIN="$BIN" PAINEL_DIGITAR="$digitar" PAINEL_CLICAR="$clicar" \
    bash "$ROOT/apps/painel/scripts/print.sh" "$rota" "$DIR/alvos.txt" 400,860 >/dev/null || failed=1
  echo "situacao=$rota $digitar $clicar"
  if [ -s "$DIR/alvos.txt" ]; then cat "$DIR/alvos.txt"; else echo "sem relatório"; failed=1; fi
done <<'SITUACOES'
/configuracoes||
/configuracoes#loops.limits.portao-repetido||
/configuracoes#formato||
/configuracoes|input[type=search]::porta|
/configuracoes|[id="main.panel_port"] input::7777|
/configuracoes|[id="main.panel_port"] input::|button:has-text("Salvar")
SITUACOES
exit $failed
