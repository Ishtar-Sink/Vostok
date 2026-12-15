#!/usr/bin/env bash
# Cria um projeto de exemplo para os prints do Quadro: a SPEC-001 com uma tarefa em cada ação (bloqueada, a conferir, a aprovar, a finalizar, aguardando o agente) e as demais em andamento, concluída e sem ação; mais cinco specs com pendência vermelha, roxa e sem pendência (uma delas em rascunho).
# Uso: bash apps/painel/scripts/fixture-quadro-cartoes.sh <pasta> <vostok>
# Depois: abra /trabalho?vista=quadro&nivel=tarefas e /trabalho?vista=quadro&nivel=specs&estado=todas. A pasta pode ter nome fixo, como <tmp>/projeto-exemplo, porque a barra lateral mostra o nome dela.

set -euo pipefail

TARGET="${1:?uso: fixture-quadro-cartoes.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-quadro-cartoes.sh <pasta> <vostok>}"

mkdir -p "$TARGET"
cd "$TARGET"
"$VOSTOK" init --yes >/dev/null

mkdir -p vostok/work/specs/refined vostok/work/specs/draft

# write_spec <pasta> <id> <título> <status>
write_spec() {
  printf -- '---\nid: %s\ntitle: "%s"\nstatus: %s\nauthor: "Exemplo"\ncreated_at: 2026-12-05T08:00:00Z\nupdated_at: 2026-12-05T09:00:00Z\ntags: []\ntype: feature\n---\n\n# %s\n\nSpec de exemplo.\n' "$2" "$3" "$4" "$3" > "vostok/work/specs/$1/$2-exemplo.md"
}

# write_task <spec> <id> <título> <status> <onda>
write_task() {
  local dir="vostok/work/tasks/$1/$2"
  mkdir -p "$dir"
  printf 'id: %s\nspec: %s\ntitle: "%s"\ndescription: "Tarefa de exemplo."\nprofile: padrao\npersona: desenvolvedor\ndepends_on: []\ncloses_after: []\nwave: %s\ncovers: []\ntype: tarefa\nlabels: [%s]\nstatus: %s\nadjustments: 0\nattempts: 0\n' "$2" "$1" "$3" "$5" "$1" "$4" > "$dir/estado.yml"
}

# write_evidence <spec> <id> <gerada|pendente> <quantidade>: declara N evidências (print) e o registro da tarefa, que a leitura exige; com "gerada" grava as imagens, que ficam a conferir.
write_evidence() {
  local dir="vostok/work/tasks/$1/$2" n
  printf '### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n' > "$dir/verificacao.md"
  for n in $(seq 1 "$4"); do
    printf -- '- `tela-%s.png` (print): `true`\n  - Título: Tela %s de exemplo\n  - Prova: a tela abre.\n  - Trecho: o título da tela.\n  - Falha: se aparecer `erro`, a tela quebrou.\n  - Depende: `README.md`\n' "$n" "$n" >> "$dir/verificacao.md"
    if [ "$3" = gerada ]; then
      mkdir -p "$dir/evidencias"
      printf 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=' | base64 -d > "$dir/evidencias/tela-$n.png"
    fi
  done
  printf '## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n' > "$dir/registro.md"
}

write_spec refined SPEC-001 "Pagamentos" planned
write_task SPEC-001 TASK-01 "Calcular o frete" blocked 1
write_task SPEC-001 TASK-02 "Tela de pagamento" awaiting_review 1
write_evidence SPEC-001 TASK-02 gerada 3
write_task SPEC-001 TASK-03 "Regras de cupom" pending 2
write_task SPEC-001 TASK-04 "Recibo em PDF" executed 2
write_task SPEC-001 TASK-05 "Aviso por e-mail" awaiting_review 2
write_evidence SPEC-001 TASK-05 pendente 1
write_task SPEC-001 TASK-06 "Relatório diário" in_progress 3
write_task SPEC-001 TASK-07 "Modelar o pedido" done 3

write_spec refined SPEC-002 "Relatórios" refined
write_spec refined SPEC-003 "Busca" planned
write_task SPEC-003 TASK-01 "Índice de busca" blocked 1
write_task SPEC-003 TASK-02 "Filtros da busca" done 1
write_spec refined SPEC-004 "Notificações" planned
write_task SPEC-004 TASK-01 "Fila de envio" in_progress 1
write_spec refined SPEC-005 "Exportação" planned
write_task SPEC-005 TASK-01 "Exportar em CSV" awaiting_review 1
write_evidence SPEC-005 TASK-01 gerada 2
write_spec draft SPEC-006 "Recibo" draft

echo "$TARGET"
