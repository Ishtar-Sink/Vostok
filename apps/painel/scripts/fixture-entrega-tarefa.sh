#!/usr/bin/env bash
# Cria um projeto de exemplo com uma tarefa concluída do formato novo, com o texto de entrega
# escrito, para os prints da página da tarefa (SPEC-130).
# Uso: bash apps/painel/scripts/fixture-entrega-tarefa.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh /tarefas/SPEC-001/TASK-01 <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-entrega-tarefa.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-entrega-tarefa.sh <pasta> <vostok>}"

mkdir -p "$TARGET"
cd "$TARGET"

"$VOSTOK" init --yes >/dev/null

SPECS="vostok/work/specs/refined"
TASK="vostok/work/tasks/SPEC-001/TASK-01"
mkdir -p "$SPECS" "$TASK"
printf -- '---\nid: SPEC-001\ntitle: "Recibos"\nstatus: planned\nauthor: "Exemplo"\ncreated_at: 2026-12-05T19:00:00Z\nupdated_at: 2026-12-05T19:30:00Z\ntags: []\ntype: feature\n---\n\n# Recibos\n\nSpec de exemplo.\n' > "$SPECS/SPEC-001-recibos.md"
printf 'id: TASK-01\nspec: SPEC-001\ntitle: "Copiar o aviso"\ndescription: "Botão de copiar no aviso do fim do refinamento."\nprofile: padrao\npersona: desenvolvedor\ndepends_on: []\ncloses_after: []\nwave: 1\ncovers: []\ntype: tarefa\nlabels: [SPEC-001]\nstatus: done\nadjustments: 0\nattempts: 0\nflow: 2\n' > "$TASK/estado.yml"
printf '### Resumo executivo\n\nQuem termina de responder às perguntas copia a frase do chat com um clique, sem selecionar o texto à mão.\n' > "$TASK/executivo.md"
printf '### Detalhes técnicos\n\n**Em uma frase**\n\nO aviso do fim do refinamento usa o mesmo botão de copiar das outras telas.\n\n**O que muda**\n\n| Onde | O que muda |\n|---|---|\n| Aviso do refinamento | Botão de copiar ao lado da frase |\n' > "$TASK/tecnico.md"
cat > "$TASK/entrega.md" <<'EOF'
## O que foi executado

O aviso do fim do refinamento ganhou um botão que copia a frase para o chat.

## Problemas encontrados

O navegador pode recusar a cópia. Nesse caso, a frase continua visível para copiar à mão.

## Como interpretar as evidências

- **O botão copia a frase para o chat:** log dos testes. Os dois testes do botão aparecem como aprovados, um deles com a cópia recusada.
- **Tela do refinamento concluído:** print. O botão fica ao lado da frase.
EOF
printf '### Concluída quando\n\n- [x] O aviso tem o botão de copiar.\n' > "$TASK/criterios.md"
