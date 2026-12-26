#!/usr/bin/env bash
# Cria o projeto de exemplo de fixture-trabalho-grupo.sh com três tarefas avulsas (em execução, promovida e concluída), para os prints da Árvore e da página da avulsa.
# Uso: bash apps/painel/scripts/fixture-quick.sh <pasta> <vostok>
# Depois: abra /trabalho?nivel=tarefas (grupo "Tarefas avulsas") ou /tarefas/QT-002 (a promovida).

set -euo pipefail

TARGET="${1:?uso: fixture-quick.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-quick.sh <pasta> <vostok>}"
HERE="$(cd "$(dirname "$0")" && pwd)"

bash "$HERE/fixture-trabalho-grupo.sh" "$TARGET" "$VOSTOK" >/dev/null
cd "$TARGET"

write_quick() {
  local id="$1" title="$2" status="$3" extra="${4:-}" dir="vostok/work/tasks/$1"
  mkdir -p "$dir"
  printf 'id: %s\nkind: quick\ntitle: "%s"\nstatus: %s\nprofile: padrao\npersona: desenvolvedor\ndepends_on: []\nattempts: 0\n%s' "$id" "$title" "$status" "$extra" > "$dir/estado.yml"
  printf 'Quem usa o site vê o texto certo na página.\n' > "$dir/executivo.md"
  printf 'Muda só o componente da página, sem tocar na API.\n' > "$dir/tecnico.md"
  printf -- '- [ ] A página mostra o texto novo.\n' > "$dir/criterios.md"
  printf '1. Altere o texto da página.\n' > "$dir/execucao.md"
  printf 'Rode os testes da página.\n' > "$dir/verificacao.md"
  printf 'Tarefa de exemplo.\n' > "$dir/registro.md"
}

write_quick QT-001 "Ajustar o texto do rodapé" in_progress
write_quick QT-002 "Filtrar o relatório" promoted $'promoted_to: SPEC-008\n'
write_quick QT-003 "Corrigir o link de ajuda" done

echo "$TARGET"
