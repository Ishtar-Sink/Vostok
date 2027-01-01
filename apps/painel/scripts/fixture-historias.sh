#!/usr/bin/env bash
# Cria um projeto de exemplo com uma spec de três histórias já criadas e outra com o mapa ainda no plano,
# para os prints do plano, do Trabalho e da página da spec (SPEC-115).
# Uso: bash apps/painel/scripts/fixture-historias.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh /trabalho?nivel=tarefas <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-historias.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-historias.sh <pasta> <vostok>}"

SPECS="vostok/work/specs/refined"
PLANS="vostok/work/plans"
TASKS="vostok/work/tasks/SPEC-001"

# write_spec <id> <título> <status> <linha extra do cabeçalho>
write_spec() {
  printf -- '---\nid: %s\ntitle: "%s"\nstatus: %s\nauthor: "Exemplo"\ncreated_at: 2026-12-05T19:00:00Z\nupdated_at: 2026-12-05T19:30:00Z\ntags: []\ntype: feature\n%s---\n\n# %s\n\n## Objetivo\n\nSpec de exemplo.\n' "$1" "$2" "$3" "$4" "$2" > "$SPECS/$1-exemplo.md"
}

# write_task <id> <título> <status> <onda> <tipo> <história, vazia na tarefa avulsa>
write_task() {
  local dir="$TASKS/$1"
  mkdir -p "$dir"
  printf 'id: %s\nspec: SPEC-001\ntitle: "%s"\ndescription: "%s."\nprofile: padrao\npersona: desenvolvedor\ndepends_on: []\ncloses_after: []\nwave: %s\ncovers: []\ntype: %s\nlabels: [SPEC-001]\nstatus: %s\nadjustments: 0\nattempts: 0\nflow: 2\n' "$1" "$2" "$2" "$4" "$5" "$3" > "$dir/estado.yml"
  if [ -n "$6" ]; then printf 'story: %s\n' "$6" >> "$dir/estado.yml"; fi
  printf '### Resumo executivo\n\n%s.\n' "$2" > "$dir/executivo.md"
  printf '### Detalhes técnicos\n\nA regra fica no módulo do relatório.\n' > "$dir/tecnico.md"
  printf '### Concluída quando\n\n- [ ] Os testes do relatório passam.\n' > "$dir/criterios.md"
  printf '### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n- nenhuma\n' > "$dir/verificacao.md"
  printf '### Passos\n\n1. Escrever o teste e depois a regra.\n' > "$dir/execucao.md"
  printf '### Registro de execução\n' > "$dir/registro.md"
}

# write_story <id> <ordem> <título> <valor> <depende de> <dado> <quando> <então> <testes>
write_story() {
  printf 'id: %s\norder: %s\ntitle: "%s"\nvalue: "%s"\ndepends_on: [%s]\ncriteria:\n  - given: "%s"\n    when: "%s"\n    then: "%s"\n    tests: [%s]\ndecisions: []\n' "$@" > "$TASKS/historias/$1.yml"
}

mkdir -p "$TARGET"
cd "$TARGET"

"$VOSTOK" init --yes >/dev/null

mkdir -p "$SPECS" "$PLANS" "$TASKS/historias"

write_spec SPEC-001 "Relatório mensal" planned ""
write_story STO-01 1 "Exportar o relatório" "Economiza a cópia manual dos números" "" "um relatório aberto" "a pessoa pede para exportar" "a planilha é baixada com os mesmos números" "CT-01, CT-02"
write_story STO-02 2 "Agendar a exportação" "O relatório fica pronto antes da reunião" "STO-01" "um horário escolhido" "o horário chega" "a planilha do mês é gerada" "CT-03"
write_story STO-03 3 "Enviar por e-mail" "O time recebe o relatório sem pedir" "STO-02" "um endereço válido" "a planilha agendada fica pronta" "a mensagem chega com o anexo" "CT-04"
write_task TASK-01 "Montar a planilha do mês" done 1 tarefa STO-01
write_task TASK-02 "Baixar a planilha pela tela" done 1 tarefa STO-01
write_task TASK-03 "Escolher o horário" in_progress 2 tarefa STO-02
write_task TASK-04 "Gerar a planilha no horário" approved 2 tarefa STO-02
write_task TASK-05 "Mandar a mensagem com o anexo" approved 3 tarefa STO-03
write_task TASK-06 "Revisar os textos do relatório" approved 3 historia ""

write_spec SPEC-002 "Filtros do relatório" approved $'approved_hash: exemplo\n'
cat > "$PLANS/SPEC-002.md" <<'PLAN'
---
spec: SPEC-002
spec_hash: exemplo
---

# Plano: Filtros do relatório

## Visão geral

Primeiro o filtro por período, que já serve sozinho; depois, a opção de guardar o filtro.

## Tarefas

| ID | Título | Descrição | Tipo | Persona | Perfil | Dependências | Fecha depois de | Onda | Cobre |
|---|---|---|---|---|---|---|---|---|---|
| TASK-01 | Ler o período escolhido | Recusa o período inválido. | tarefa | desenvolvedor | padrao | - | - | 1 | RF-01, CT-01 |
| TASK-02 | Mostrar só o período | Filtra as linhas do relatório. | tarefa | desenvolvedor | padrao | TASK-01 | - | 2 | RF-02, CT-02 |
| TASK-03 | Guardar o filtro com um nome | Grava o filtro escolhido. | tarefa | desenvolvedor | padrao | TASK-02 | - | 3 | RF-03, CT-03 |

## Histórias

A ordem das linhas é a ordem de valor.

| ID | Título | Valor | Tarefas | Depende de |
|---|---|---|---|---|
| STO-01 | Filtrar por período | Mostra só os meses que interessam | TASK-01, TASK-02 | - |
| STO-02 | Salvar o filtro | Evita escolher o mesmo período todo mês | TASK-03 | STO-01 |

### Critérios das histórias

| História | Dado | Quando | Então | Testes |
|---|---|---|---|---|
| STO-01 | um relatório de doze meses | a pessoa escolhe março a maio | só os três meses aparecem | CT-01, CT-02 |
| STO-02 | um período escolhido | a pessoa salva o filtro com um nome | o filtro aparece na próxima visita | CT-03 |
PLAN

# Recusa aqui o arquivo de história ou de tarefa escrito errado, e não só no print.
"$VOSTOK" story list SPEC-001 >/dev/null
"$VOSTOK" story show SPEC-001 STO-01 >/dev/null
