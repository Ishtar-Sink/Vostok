#!/usr/bin/env bash
# Projeto de exemplo da fixture-projeto.sh com conteúdo para os prints do corpo das páginas de item:
# a SPEC-003 sob aval, com decisões e voltas registradas, a TASK-02 com resumo, detalhes e critérios
# escritos, e duas specs arquivadas e uma cancelada, para o filtro Arquivadas do Trabalho.
# Uso: bash apps/painel/scripts/fixture-conducao.sh <pasta> <vostok>

set -euo pipefail

TARGET="${1:?uso: fixture-conducao.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-conducao.sh <pasta> <vostok>}"
bash "$(dirname "$0")/fixture-projeto.sh" "$TARGET" "$VOSTOK" >/dev/null
cd "$TARGET"

SPEC="vostok/work/specs/refined/SPEC-003-pagamento.md"
awk 'NR > 1 && /^---$/ && !done { print "autonomy:\n  nivel: spec\n  id: SPEC-003\n  desde: approved\n  ate: implemented\n  motivo: \"pode conduzir o pagamento até implementado\"\n  data: 2026-12-05T20:10:00Z\n  revogado: null"; done = 1 } { print }' "$SPEC" > "$SPEC.novo"
mv "$SPEC.novo" "$SPEC"
cat >> "$SPEC" <<'DOC'

## Objetivo

O cliente paga o pedido pelo carrinho, com Pix ou cartão, e recebe o recibo por e-mail.

## Requisitos funcionais

| ID | Requisito |
|---|---|
| RF-01 | O carrinho oferece Pix e cartão. |
| RF-02 | O pagamento aprovado gera o recibo. |

## Critérios de aceite

- [ ] **CA-01**: o pedido pago aparece como pago no painel da loja.
- [ ] **CA-02**: o recibo chega ao e-mail do cliente.
DOC

mkdir -p vostok/work/decisoes vostok/work/voltas
cat > vostok/work/decisoes/SPEC-003.md <<'DEC'
# Decisões autônomas: SPEC-003

| # | Data | Etapa | Decisão | Checagens | Fonte |
|---|---|---|---|---|---|
| 1 | 2026-12-05T20:12:00Z | approve-plan | Aprovar o plano com duas tarefas na onda 1 | C1,C2,C3,C4,C5,C6 | usuário: 'pode conduzir o pagamento' |
| 2 | 2026-12-05T20:20:00Z | approve-task | Aprovar a TASK-01 (cobrança) | C1,C2,C3,C4,C5,C6 | usuário: 'pode conduzir o pagamento' |
| 3 | 2026-12-05T21:05:00Z | execute-task | Executar a TASK-01 num subagente, com o recibo na TASK-02 | C1,C2,C3,C4,C5,C6 | RF-02 |
DEC
cat > vostok/work/voltas/SPEC-003.md <<'VOLTAS'
# Voltas: SPEC-003

| # | Data | Sinal | Alvo | Assinatura | Contagem | Teto | Freio |
|---|---|---|---|---|---|---|---|
| 1 | 2026-12-05T21:30:00Z | ajustes-tarefa | TASK-01 | 3f2a9c1b7d4e | 5 | 4 | não |
VOLTAS

TASK="vostok/work/tasks/SPEC-003/TASK-02"
printf '## Resumo executivo\n\nO cliente recebe o recibo do pedido pago por e-mail, com o valor, a forma de pagamento e o número do pedido. Assim, ele não precisa entrar na loja para guardar o comprovante, e o suporte deixa de receber pedidos de segunda via.\n' > "$TASK/executivo.md"
printf '## Detalhes técnicos\n\n### Em uma frase\n\nO evento de pagamento aprovado dispara o envio do recibo, montado a partir do pedido.\n\n### Como funciona\n\nO serviço de pedidos escuta o pagamento aprovado, monta o recibo com o modelo `recibo.html` e o envia pela fila de e-mails, que tenta de novo em caso de falha.\n' > "$TASK/tecnico.md"
printf '## Critérios de conclusão\n\n- [ ] O recibo chega ao e-mail do cliente depois do pagamento aprovado.\n- [ ] O recibo mostra o valor, a forma de pagamento e o número do pedido.\n' > "$TASK/criterios.md"

archive() {
  local id="$1" title="$2" status="$3" dir="vostok/work/.archive/$1"
  mkdir -p "$dir"
  printf -- '---\nid: %s\ntitle: "%s"\nstatus: %s\nauthor: "Exemplo"\ncreated_at: 2026-11-01T10:00:00Z\nupdated_at: 2026-11-03T10:00:00Z\ntags: []\ntype: feature\n---\n\n# %s\n' "$id" "$title" "$status" "$title" > "$dir/spec.md"
}
archive SPEC-005 "Cadastro de clientes" archived
archive SPEC-006 "Página inicial" archived
archive SPEC-007 "Cupom de desconto" cancelled

echo "$TARGET"
