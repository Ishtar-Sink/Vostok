#!/usr/bin/env bash
# Grava num PNG as telas reais do painel e as do protótipo do estudo, lado a lado, com os mesmos dados e nos dois temas.
# O painel sobe como em print.sh; o protótipo recebe os dados do mesmo projeto (docs/estudos/prototipo-ux-painel-dados.mjs).
# Uso: PAINEL_PASTA=<pasta do projeto> PAINEL_BIN=<vostok> bash apps/painel/scripts/comparar-estudo.sh <arquivo.png> <largura,altura> "<rota do painel>=><rota do estudo>"...
# Ex.: PAINEL_PASTA=/tmp/projeto-exemplo PAINEL_BIN=vostok bash apps/painel/scripts/comparar-estudo.sh /tmp/spec.png 1280,900 "/specs/SPEC-001=>/spec/SPEC-001"

set -euo pipefail

OUTPUT="${1:?uso: comparar-estudo.sh <arquivo.png> <largura,altura> <rotas>...}"
SIZE="${2:?uso: comparar-estudo.sh <arquivo.png> <largura,altura> <rotas>...}"
shift 2
[ "$#" -gt 0 ] || { echo "uso: comparar-estudo.sh <arquivo.png> <largura,altura> <rotas>..." >&2; exit 2; }
FOLDER="${PAINEL_PASTA:?defina PAINEL_PASTA com a pasta do projeto}"
BIN="${PAINEL_BIN:-vostok}"

PAINEL_DIR="$(cd "$(dirname "$0")/.." && pwd)"
ROOT="$(cd "$PAINEL_DIR/../.." && pwd)"
WORK="$(mktemp -d)"
PIDS=()

cleanup() {
  for pid in "${PIDS[@]:-}"; do
    [ -n "$pid" ] && kill "$pid" 2>/dev/null || true
  done
  rm -rf "$WORK"
}
trap cleanup EXIT

free_port() {
  python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1]); s.close()'
}

wait_for() {
  local url="$1" tries=100
  until curl -fs -o /dev/null "$url"; do
    tries=$((tries - 1))
    [ "$tries" -gt 0 ] || { echo "sem resposta de $url" >&2; exit 1; }
    sleep 0.2
  done
}

node "$ROOT/docs/estudos/prototipo-ux-painel-dados.mjs" "$FOLDER" "$WORK/estudo.html" --vostok "$BIN" >/dev/null

API_PORT="$(free_port)"
(cd "$ROOT" && exec "$BIN" painel --sem-navegador --porta "$API_PORT" --pasta "$FOLDER") >"$WORK/api.log" 2>&1 &
PIDS+=("$!")
wait_for "http://127.0.0.1:$API_PORT/api/marca"

WEB_PORT="$(free_port)"
(cd "$PAINEL_DIR" && PAINEL_API="http://127.0.0.1:$API_PORT" exec pnpm exec vite --port "$WEB_PORT" --strictPort) >"$WORK/vite.log" 2>&1 &
PIDS+=("$!")
wait_for "http://127.0.0.1:$WEB_PORT/"

mkdir -p "$(dirname "$OUTPUT")"
(cd "$PAINEL_DIR" && node scripts/comparar-estudo.mjs "http://127.0.0.1:$WEB_PORT" "file://$WORK/estudo.html" "$OUTPUT" "$SIZE" "$@") >"$WORK/comparar.log" 2>&1 \
  || { cat "$WORK/comparar.log" >&2; exit 1; }

[ -s "$OUTPUT" ] || { cat "$WORK/comparar.log" >&2; exit 1; }
