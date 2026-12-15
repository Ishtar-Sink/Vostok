#!/usr/bin/env bash
# Cria um projeto de exemplo com uma spec de 13 tarefas em quatro ondas, para os prints da aba Tarefas da spec: a onda 1 só com concluídas e a 2 com uma cancelada (as duas começam recolhidas), a 3 com uma tarefa em cada ação (bloqueada, a conferir, a aprovar, a finalizar e aguardando o agente) e a 4 em andamento.
# Uso: bash apps/painel/scripts/fixture-spec-ondas.sh <pasta> <vostok>
# Depois: abra /specs/SPEC-001?aba=tarefas. A pasta pode ter nome fixo, como <tmp>/projeto-exemplo, porque a barra lateral mostra o nome dela.

set -euo pipefail

TARGET="${1:?uso: fixture-spec-ondas.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-spec-ondas.sh <pasta> <vostok>}"

mkdir -p "$TARGET"
cd "$TARGET"
"$VOSTOK" init --yes >/dev/null

mkdir -p vostok/work/specs/refined
printf -- '---\nid: SPEC-001\ntitle: "Pagamentos"\nstatus: planned\nauthor: "Exemplo"\ncreated_at: 2026-12-05T08:00:00Z\nupdated_at: 2026-12-05T09:00:00Z\ntags: []\ntype: feature\n---\n\n# Pagamentos\n\n## Objetivo\n\nReceber pedidos pagos.\n' > vostok/work/specs/refined/SPEC-001-exemplo.md

# write_task <id> <título> <status> <onda> <persona> [motivo da espera]
write_task() {
  local id="$1" title="$2" status="$3" wave="$4" persona="$5" reason="${6:-}" dir="vostok/work/tasks/SPEC-001/$1"
  mkdir -p "$dir"
  printf 'id: %s\nspec: SPEC-001\ntitle: "%s"\ndescription: "Tarefa de exemplo."\nprofile: padrao\npersona: %s\ndepends_on: []\ncloses_after: []\nwave: %s\ncovers: []\ntype: tarefa\nlabels: [SPEC-001]\nstatus: %s\nadjustments: 0\nattempts: 0\n' "$id" "$title" "$persona" "$wave" "$status" > "$dir/estado.yml"
  [ -z "$reason" ] || printf 'waiting_reason: "%s"\n' "$reason" >> "$dir/estado.yml"
}

# write_evidence <id> <gerada|pendente> <quantidade>: declara N evidências (print) e o registro da tarefa, que a leitura exige; com "gerada" grava as imagens, que ficam a conferir.
write_evidence() {
  local dir="vostok/work/tasks/SPEC-001/$1" generated="$2" count="$3" n
  printf '### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n' > "$dir/verificacao.md"
  for n in $(seq 1 "$count"); do
    printf -- '- `tela-%s.png` (print): `true`\n  - Título: Tela %s de exemplo\n  - Prova: a tela abre.\n  - Trecho: o título da tela.\n  - Falha: se aparecer `erro`, a tela quebrou.\n  - Depende: `README.md`\n' "$n" "$n" >> "$dir/verificacao.md"
    if [ "$generated" = gerada ]; then
      mkdir -p "$dir/evidencias"
      printf 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=' | base64 -d > "$dir/evidencias/tela-$n.png"
    fi
  done
  printf '## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n' > "$dir/registro.md"
}

write_task TASK-01 "Modelar o pedido" done 1 desenvolvedor
write_task TASK-02 "Criar a tabela de pagamentos" done 1 desenvolvedor
write_task TASK-03 "Integrar o gateway antigo" cancelled 2 desenvolvedor
write_task TASK-04 "Integrar o gateway novo" done 2 desenvolvedor
write_task TASK-05 "Calcular o frete" blocked 3 desenvolvedor "aguarda a tabela de frete da transportadora"
write_task TASK-06 "Tela de pagamento" awaiting_review 3 ui-ux-designer
write_evidence TASK-06 gerada 2
write_task TASK-07 "Regras de cupom" pending 3 arquiteto
write_task TASK-08 "Recibo em PDF" executed 3 desenvolvedor
write_task TASK-09 "Aviso por e-mail" awaiting_review 3 qa-lead
write_evidence TASK-09 pendente 1
write_task TASK-10 "Relatório diário" in_progress 4 desenvolvedor
write_task TASK-11 "Exportar o relatório" validating 4 desenvolvedor
write_task TASK-12 "Painel de vendas" queued 4 ui-ux-designer
write_task TASK-13 "Alertas de falha" approved 4 desenvolvedor

echo "$TARGET"
