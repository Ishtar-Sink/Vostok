#!/usr/bin/env bash
# Cria um projeto de exemplo para o Início: 1 bloqueio, 3 tarefas a conferir (9 evidências), 11 linhas de aprovação
# (uma a mais que o limite de 10) e 3 specs em execução, uma delas só aguardando o agente.
# Uso: bash apps/painel/scripts/fixture-inicio.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh / <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-inicio.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-inicio.sh <pasta> <vostok>}"

mkdir -p "$TARGET"
cd "$TARGET"

"$VOSTOK" init --yes >/dev/null

SPECS="vostok/work/specs"
mkdir -p "$SPECS/refined" "$SPECS/draft"

write_spec() {
  local folder="$1" id="$2" title="$3" status="$4" hour="$5"
  {
    printf -- '---\nid: %s\ntitle: "%s"\nstatus: %s\n' "$id" "$title" "$status"
    printf 'author: "Exemplo"\ncreated_at: 2026-12-05T08:00:00Z\nupdated_at: 2026-12-05T%s:00:00Z\ntags: []\ntype: feature\n' "$hour"
    printf -- '---\n\n# %s\n\nSpec de exemplo.\n' "$title"
  } > "$SPECS/$folder/$id-exemplo.md"
}

write_task() {
  local spec="$1" id="$2" title="$3" status="$4" reason="${5:-}" dir="vostok/work/tasks/$1/$2"
  mkdir -p "$dir"
  printf 'id: %s\nspec: %s\ntitle: "%s"\ndescription: "Tarefa de exemplo."\nprofile: padrao\npersona: desenvolvedor\ndepends_on: []\ncloses_after: []\nwave: 1\ncovers: []\ntype: tarefa\nlabels: [%s]\nstatus: %s\nadjustments: 0\nattempts: 0\n' \
    "$id" "$spec" "$title" "$spec" "$status" > "$dir/estado.yml"
  [ -z "$reason" ] || printf 'waiting_reason: "%s"\n' "$reason" >> "$dir/estado.yml"
}

# Declara N evidências (print) na tarefa; com "gerada", grava também as imagens, que ficam a conferir.
write_evidence() {
  local dir="vostok/work/tasks/$1/$2" generated="$3" count="$4" n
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

# Grava em registro.md a entrada no status atual, N dias atrás, que a linha do Início usa como idade.
write_since() {
  local dir="vostok/work/tasks/$1/$2" status="$3" days="$4"
  mkdir -p "$dir"
  printf '## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n| 1 | %s | estado | %s | |\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n' "$(date -u -d "$days days ago" +%Y-%m-%dT%H:%M:%SZ)" "$status" > "$dir/registro.md"
}

# SPEC-001: 1 bloqueio, 2 tarefas a aprovar (uma linha), 3 conferências (9 evidências) e 1 tarefa aguardando o agente.
write_spec refined SPEC-001 "Catálogo" planned 09
write_task SPEC-001 TASK-01 "Vitrine" blocked "aguarda a revisão do contrato de pagamentos, que o time ainda não respondeu ao pedido feito na semana passada"
write_since SPEC-001 TASK-01 blocked 3
write_task SPEC-001 TASK-02 "Filtro por preço" pending
write_task SPEC-001 TASK-03 "Filtro por marca" pending
write_task SPEC-001 TASK-04 "Ordenação" awaiting_review
write_evidence SPEC-001 TASK-04 gerada 3
write_since SPEC-001 TASK-04 awaiting_review 5
write_task SPEC-001 TASK-05 "Paginação" awaiting_review
write_evidence SPEC-001 TASK-05 gerada 2
write_since SPEC-001 TASK-05 awaiting_review 1
write_task SPEC-001 TASK-06 "Busca" awaiting_review
write_evidence SPEC-001 TASK-06 gerada 4
write_task SPEC-001 TASK-07 "Destaques" awaiting_review
write_evidence SPEC-001 TASK-07 pendente 1

# SPEC-002: 2 tarefas a finalizar (uma linha) e 1 em execução.
write_spec refined SPEC-002 "Carrinho" planned 10
write_task SPEC-002 TASK-01 "Somar itens" executed
write_task SPEC-002 TASK-02 "Cupom" executed
write_task SPEC-002 TASK-03 "Frete" in_progress

# SPEC-003 a SPEC-005: 1 tarefa a finalizar cada.
for n in 3 4 5; do
  write_spec refined "SPEC-00$n" "Relatório $n" planned "1$n"
  write_task "SPEC-00$n" TASK-01 "Fechar o relatório $n" executed
done

# SPEC-006 e SPEC-007: specs a aprovar; SPEC-008 a SPEC-010: 1 tarefa a aprovar cada.
write_spec refined SPEC-006 "Pagamento" refined 16
write_spec refined SPEC-007 "Recibo" refined 17
for n in 8 9; do
  write_spec refined "SPEC-00$n" "Painel $n" planned "1$n"
  write_task "SPEC-00$n" TASK-01 "Montar o painel $n" pending
done
write_spec refined SPEC-010 "Painel 10" planned 20
write_task SPEC-010 TASK-01 "Montar o painel 10" pending

# SPEC-011: spec a finalizar.
write_spec refined SPEC-011 "Busca" implemented 21
write_task SPEC-011 TASK-01 "Buscar por nome" done

# SPEC-012: em execução.
write_spec refined SPEC-012 "Relatório 12" planned 22
write_task SPEC-012 TASK-01 "Montar o relatório 12" in_progress

echo "$TARGET"
