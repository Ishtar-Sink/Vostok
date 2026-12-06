#!/usr/bin/env bash
# Cria um projeto de exemplo com dois projetos, specs filhas, ondas, uma pendência, uma volta
# e o aval do projeto, para os prints das telas de projeto do painel.
# Uso: bash apps/painel/scripts/fixture-projeto.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh /projetos <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-projeto.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-projeto.sh <pasta> <vostok>}"

mkdir -p "$TARGET"
cd "$TARGET"

"$VOSTOK" init --yes >/dev/null
"$VOSTOK" project new "Loja virtual" >/dev/null
"$VOSTOK" project new "Blog" >/dev/null

PROJECT="vostok/work/projects/PRJ-001"
SPECS="vostok/work/specs"
mkdir -p "$SPECS/refined" "$SPECS/draft"

cat > "$PROJECT/projeto.md" <<'PROJETO'
# PRJ-001: Loja virtual

## Objetivo

Vender produtos pela internet, com catálogo, carrinho e pagamento.

## Requisitos do projeto

| ID | Requisito |
|---|---|
| RP-01 | O cliente encontra os produtos num catálogo. |
| RP-02 | O cliente paga o pedido pelo carrinho. |

## Pendências

| # | Pendência | Opções em aberto |
|---|---|---|
| 1 | Definir o meio de pagamento | Pix ou cartão |
PROJETO

write_spec() {
  local path="$1" id="$2" title="$3" status="$4" parent="$5"
  {
    printf -- '---\nid: %s\ntitle: "%s"\nstatus: %s\n' "$id" "$title" "$status"
    printf 'author: "Exemplo"\ncreated_at: 2026-12-05T19:00:00Z\nupdated_at: 2026-12-05T19:30:00Z\ntags: []\ntype: feature\n'
    if [ -n "$parent" ]; then printf 'parent: %s\n' "$parent"; fi
    printf -- '---\n\n# %s\n\nSpec de exemplo.\n' "$title"
  } > "$path"
}

write_spec "$SPECS/refined/SPEC-001-catalogo.md" SPEC-001 "Catálogo" refined PRJ-001
write_spec "$SPECS/draft/SPEC-002-carrinho.md" SPEC-002 "Carrinho" draft PRJ-001
write_spec "$SPECS/refined/SPEC-003-pagamento.md" SPEC-003 "Pagamento" approved PRJ-001
write_spec "$SPECS/draft/SPEC-004-sobre-nos.md" SPEC-004 "Sobre nós" draft ""

write_task() {
  local id="$1" title="$2" status="$3" dir="vostok/work/tasks/SPEC-003/$1"
  mkdir -p "$dir"
  printf 'id: %s\nspec: SPEC-003\ntitle: "%s"\ndescription: "Tarefa de exemplo."\nprofile: padrao\npersona: desenvolvedor\ndepends_on: []\ncloses_after: []\nwave: 1\ncovers: []\ntype: tarefa\nlabels: [SPEC-003]\nstatus: %s\nadjustments: 0\nattempts: 0\n' "$id" "$title" "$status" > "$dir/estado.yml"
}

write_task TASK-01 "Cobrança" done
write_task TASK-02 "Recibo" pending

cat > "$PROJECT/decomposicao.md" <<'DECOMPOSICAO'
# Decomposição: PRJ-001

## Specs propostas

| ID | Título | Tipo | Objetivo | Fora | Cobre | Depende de | Onda | Spec |
|---|---|---|---|---|---|---|---|---|
| P-01 | Catálogo | feature | objetivo | fronteira | RP-01 | - | 1 | SPEC-001 |
| P-02 | Carrinho | feature | objetivo | fronteira | RP-02 | P-01 | 2 | SPEC-002 |
| P-03 | Pagamento | feature | objetivo | fronteira | RP-02 | P-02 | 3 | SPEC-003 |
| P-04 | Relatórios | feature | objetivo | fronteira | RP-01 | P-01 | 2 | - |

## Perguntas do projeto

| # | Pergunta | Specs | Status |
|---|---|---|---|
| - | - | - | - |
DECOMPOSICAO

mkdir -p vostok/work/voltas
cat > vostok/work/voltas/PRJ-001.md <<'VOLTAS'
# Voltas: PRJ-001

| # | Data | Sinal | Alvo | Assinatura | Contagem | Teto | Freio |
|---|---|---|---|---|---|---|---|
| 1 | 2026-12-05T20:00:00Z | validacao-recusada | PRJ-001 | 3f2a9c1b7d4e | 3 | 2 | não |
VOLTAS

STATE="$PROJECT/estado.yml"
sed 's/^status: draft$/status: clear/' "$STATE" | grep -v '^autonomy: null$' > "$STATE.novo"
cat >> "$STATE.novo" <<'AVAL'
autonomy:
  desde: clear
  ate: implemented
  motivo: "conduzir a loja"
  data: 2026-12-05T20:00:00Z
  correlation_hash: abc
  children_hash: def
  revogado: null
AVAL
mv "$STATE.novo" "$STATE"

echo "$TARGET"
