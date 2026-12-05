#!/usr/bin/env bash
# Uso: rodar.sh [filtro] [--tempo]
# Roda as funções teste_* cujo nome contém o filtro (sem filtro, todas).
set -uo pipefail

AQUI=$(cd "$(dirname "$0")" && pwd)
CONTAR="$AQUI/../bin/contar.sh"
EXEMPLO="$AQUI/exemplo.txt"

FILTRO=""
TEMPO=0
for arg in "$@"; do
  if [ "$arg" = "--tempo" ]; then
    TEMPO=1
  elif [ -z "$FILTRO" ]; then
    FILTRO="$arg"
  fi
done

teste_linhas() {
  [ "$(bash "$CONTAR" --linhas "$EXEMPLO")" = "3" ]
}

teste_palavras() {
  [ "$(bash "$CONTAR" --palavras "$EXEMPLO")" = "7" ]
}

total=0
falhas=0
for nome in $(declare -F | awk '{print $3}' | grep '^teste_' | sort); do
  case "$nome" in
    *"$FILTRO"*) ;;
    *) continue ;;
  esac
  total=$((total + 1))
  if "$nome"; then
    echo "ok $nome"
  else
    echo "falhou $nome"
    falhas=$((falhas + 1))
  fi
done

if [ "$TEMPO" = 1 ]; then
  echo "concluído às $(date +%H:%M:%S)"
fi
echo "testes=$total falhas=$falhas"
if [ "$falhas" -gt 0 ]; then
  exit 1
fi
echo "sem erros"
