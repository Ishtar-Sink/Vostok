#!/usr/bin/env bash
# Executor falso: filtra testes.txt pelo primeiro argumento; com `--` antes do filtro, roda todos.
if [ "$1" = "--" ]; then filtro=""; else filtro="$1"; fi
achados=0
while IFS= read -r nome; do
  case "$nome" in
    *"$filtro"*) echo "test $nome ... ok"; achados=$((achados + 1)) ;;
  esac
done < testes.txt
echo "running $achados tests"
[ "$achados" -gt 0 ]
