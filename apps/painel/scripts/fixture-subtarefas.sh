#!/usr/bin/env bash
# Cria um projeto de exemplo com uma tarefa com 3 de 5 subtarefas feitas e outra sem subtarefas,
# para os prints da página da tarefa e da Lista do Trabalho (SPEC-116).
# Uso: bash apps/painel/scripts/fixture-subtarefas.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh /tarefas/SPEC-001/TASK-01 <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-subtarefas.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-subtarefas.sh <pasta> <vostok>}"

TEST_FILE="tests/cupom.rs"
CHECK_COMMAND="grep -q cupom ajuda.txt"
CHECK_REASON="texto de ajuda"

# O estado de cada subtarefa é achado por este resumo da prova; a CLI o calcula em `Proof::definition`.
digest() {
  if command -v sha256sum >/dev/null 2>&1; then printf '%s' "$1" | sha256sum; else printf '%s' "$1" | shasum -a 256; fi | cut -c1-8
}

test_definition() {
  digest "[\"test\",\"$1\",[\"$TEST_FILE\"],null,null]"
}

check_definition() {
  digest "[\"check\",\"$CHECK_COMMAND\",[],null,\"$CHECK_REASON\"]"
}

# write_task <pasta> <id> <título> <descrição> <status>
write_task() {
  mkdir -p "$1"
  printf 'id: %s\nspec: SPEC-001\ntitle: "%s"\ndescription: "%s"\nprofile: padrao\npersona: desenvolvedor\ndepends_on: []\ncloses_after: []\nwave: 1\ncovers: []\ntype: tarefa\nlabels: [SPEC-001]\nstatus: %s\nadjustments: 0\nattempts: 0\nflow: 2\n' "$2" "$3" "$4" "$5" > "$1/estado.yml"
  printf '### Resumo executivo\n\n%s\n' "$4" > "$1/executivo.md"
  printf '### Detalhes técnicos\n\nA regra fica no módulo do cupom.\n' > "$1/tecnico.md"
  printf '### Concluída quando\n\n- [ ] Os testes do cupom passam.\n' > "$1/criterios.md"
}

# state_item <id> <status> <definição> <antes> <depois> <teste mudou> <hora antes> <hora depois> <entrega>
state_item() {
  printf '  - id: %s\n    status: %s\n    definition: %s\n    before_exit: %s\n    after_exit: %s\n    test_changed: %s\n    before_at: %s\n    after_at: %s\n    delivery: %s\n' "$@"
}

mkdir -p "$TARGET"
cd "$TARGET"

"$VOSTOK" init --yes >/dev/null

SPECS="vostok/work/specs/refined"
TASKS="vostok/work/tasks/SPEC-001"
mkdir -p "$SPECS"
printf -- '---\nid: SPEC-001\ntitle: "Cupons"\nstatus: planned\nauthor: "Exemplo"\ncreated_at: 2026-12-05T19:00:00Z\nupdated_at: 2026-12-05T19:30:00Z\ntags: []\ntype: feature\n---\n\n# Cupons\n\nSpec de exemplo.\n' > "$SPECS/SPEC-001-cupons.md"

write_task "$TASKS/TASK-01" TASK-01 "Validar o cupom" "Recusa o cupom inválido e aplica o desconto no total." in_progress
write_task "$TASKS/TASK-02" TASK-02 "Registrar o uso do cupom" "Guarda quem usou o cupom e quando." approved

cat > "$TASKS/TASK-01/execucao.md" <<EXECUTION
### Passos

1. Recuse o cupom vazio.
   - Vale para o campo só com espaços.
2. Recuse o cupom vencido.
3. Escreva o texto de ajuda.
4. Aplique o desconto no total.
5. Mostre o desconto no recibo.

### Subtarefas

- SUB-01: Recusa o cupom vazio
  - Descrição: Avisa quando o cupom vem vazio.
  - Teste: \`cargo test cupom_vazio\`
  - Arquivos do teste: \`$TEST_FILE\`
  - Passos: 1
- SUB-02: Recusa o cupom vencido
  - Descrição: Recusa o cupom fora do prazo.
  - Teste: \`cargo test cupom_vencido\`
  - Arquivos do teste: \`$TEST_FILE\`
  - Passos: 2
- SUB-03: Texto de ajuda do cupom
  - Descrição: Explica na ajuda como usar o cupom.
  - Prova: \`$CHECK_COMMAND\`
  - Motivo: $CHECK_REASON
  - Passos: 3
- SUB-04: Aplica o desconto no total
  - Descrição: Mostra o total já com o desconto.
  - Teste: \`cargo test desconto_total\`
  - Arquivos do teste: \`$TEST_FILE\`
  - Passos: 4
- SUB-05: Mostra o desconto no recibo
  - Teste: \`cargo test desconto_recibo\`
  - Arquivos do teste: \`$TEST_FILE\`
  - Passos: 5
EXECUTION

# Sem estes dois arquivos, o `vostok task subtask show` recusa a tarefa.
printf '### Verificação\n\n```bash\ncargo test cupom\n```\n' > "$TASKS/TASK-01/verificacao.md"
printf '### Registro de execução\n' > "$TASKS/TASK-01/registro.md"

{
  printf 'subtasks:\n'
  state_item SUB-01 done "$(test_definition 'cargo test cupom_vazio')" 101 0 false 2026-12-05T19:05:00Z 2026-12-05T19:10:00Z '"O cupom vazio passa a ser recusado com aviso."'
  state_item SUB-02 done "$(test_definition 'cargo test cupom_vencido')" 101 0 true 2026-12-05T19:12:00Z 2026-12-05T19:18:00Z '"O cupom vencido passa a ser recusado com a data."'
  state_item SUB-03 done "$(check_definition)" 0 0 false 2026-12-05T19:20:00Z 2026-12-05T19:22:00Z null
  state_item SUB-04 red "$(test_definition 'cargo test desconto_total')" 101 null false 2026-12-05T19:25:00Z null null
} >> "$TASKS/TASK-01/estado.yml"
