#!/usr/bin/env bash
# Uso: contar.sh --linhas <arquivo> | --palavras <arquivo>
set -euo pipefail

case "${1:-}" in
  --linhas)
    wc -l < "$2" | tr -d ' '
    ;;
  --palavras)
    wc -w < "$2" | tr -d ' '
    ;;
  *)
    echo "opção desconhecida: ${1:-}" >&2
    exit 2
    ;;
esac
