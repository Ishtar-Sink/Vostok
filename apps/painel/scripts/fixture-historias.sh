#!/usr/bin/env bash
# Cria um projeto de exemplo com uma spec de três histórias já criadas e outra com o mapa ainda no plano,
# para os prints do plano, do Trabalho, da página da spec e da página da história (SPEC-115).
# Uso: bash apps/painel/scripts/fixture-historias.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh /trabalho?nivel=tarefas <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-historias.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-historias.sh <pasta> <vostok>}"

SPECS="vostok/work/specs/refined"
PLANS="vostok/work/plans"
TASKS="vostok/work/tasks/SPEC-001"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
IMAGE="$HERE/fixtures/midia/demo.png"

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

# Recebe a tarefa concluída e, no stdin, as evidências dela.
write_evidence() {
  local dir="$TASKS/$1"
  mkdir -p "$dir/evidencias/oraculos"
  printf 'oracle: 1\ntests_result: passed\nregression_result: passed\nevidence_result: passed\n' >> "$dir/estado.yml"
  { printf '### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n'; cat; } > "$dir/verificacao.md"
  printf '## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n' > "$dir/registro.md"
}

# write_review <tarefa> <arquivo> <origem> <texto>
write_review() {
  local dir="$TASKS/$1" hash
  hash="$(python3 -I -c 'import hashlib, sys; print(hashlib.sha256(open(sys.argv[1], "rb").read()).hexdigest())' "$dir/evidencias/$2")"
  printf '| ID | Arquivo | Estado | sha256 | Data | Origem | Texto | Marcas |\n|---|---|---|---|---|---|---|---|\n| EV-01 | %s | conferida | %s | 2026-12-05T20:00:00Z | %s | %s |  |\n' "$2" "$hash" "$3" "$4" > "$dir/conferencias.md"
}

STORE='import json, sys
for item in json.load(sys.stdin)["evidencias"]:
    with open(sys.argv[1] + "/" + item["evidencia"] + ".json", "w") as out:
        json.dump(item, out)'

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

write_evidence TASK-01 <<'MD'
- `saida.txt` (automática): `true`
  - Título: Testes da planilha passam
  - Trecho: `test planilha_do_mes ... ok`
  - Cobre: CT-01
MD
printf '$ true\n# data: 2026-12-05T19:50:00Z\n# commit: 5a43c5a\n# código de saída: 0\ntest planilha_do_mes ... ok\n' > "$TASKS/TASK-01/evidencias/saida.txt"
write_review TASK-01 saida.txt chat "ok"

write_evidence TASK-02 <<'MD'
- `tela.png` (print): `true`
  - Título: Tela com o botão de baixar
  - Trecho: `Baixar a planilha`
  - Cobre: CT-02
MD
cp "$IMAGE" "$TASKS/TASK-02/evidencias/tela.png"
printf 'arvore: |\n  - main\ntexto: |\n  Baixar a planilha\n' > "$TASKS/TASK-02/evidencias/tela.estrutura.yml"
write_review TASK-02 tela.png oraculo "aprovada pela máquina"
"$VOSTOK" task oracle check SPEC-001 TASK-02 --json | python3 -I -c "$STORE" "$TASKS/TASK-02/evidencias/oraculos"

# Uma recusa antiga, já corrigida, para a aba Condução ter histórico.
DECISION='decisions:
  - result: rejected
    at: "2026-12-05"
    version: exemplo
    origin: chat
    words: "falta o total do mês"
    tasks: [TASK-02]'
python3 -I - "$TASKS/historias/STO-01.yml" "$DECISION" <<'PY'
import sys
path, decision = sys.argv[1:]
text = open(path, encoding="utf-8").read()
open(path, "w", encoding="utf-8").write(text.replace("decisions: []", decision))
PY

python3 -I - "$TASKS" "$SPECS/SPEC-001-exemplo.md" <<'PY'
import sys
tasks, spec = sys.argv[1:]
COVERS = {"TASK-01": "RF-01, CB-01, CT-01", "TASK-02": "RF-02, CT-02", "TASK-03": "RF-03", "TASK-04": "RF-03, CT-03", "TASK-05": "RF-04, CT-04"}
DESCRIPTIONS = {
    "TASK-01": "Junta os números do mês numa planilha igual ao relatório da tela.",
    "TASK-02": "Põe na tela do relatório o botão que baixa a planilha.",
}
DELIVERIES = {
    "TASK-01": ("O relatório agora gera uma planilha com as mesmas linhas da tela e o total do mês no fim.", "O mês sem vendas gerava um arquivo vazio. Agora a planilha sai com o cabeçalho e o total zerado."),
    "TASK-02": ("A tela do relatório tem o botão **Baixar a planilha**. O arquivo sai com o nome do mês.", "Nenhum."),
}
for task, covers in COVERS.items():
    path = f"{tasks}/{task}/estado.yml"
    lines = open(path, encoding="utf-8").read().splitlines()
    for index, line in enumerate(lines):
        if line.startswith("covers: "):
            lines[index] = f"covers: [{covers}]"
        if line.startswith("description: ") and task in DESCRIPTIONS:
            lines[index] = f'description: "{DESCRIPTIONS[task]}"'
    open(path, "w", encoding="utf-8").write("\n".join(lines) + "\n")
for task, (executed, problems) in DELIVERIES.items():
    with open(f"{tasks}/{task}/entrega.md", "w", encoding="utf-8") as out:
        out.write(f"## O que foi executado\n\n{executed}\n\n## Problemas encontrados\n\n{problems}\n\n## Como interpretar as evidências\n\nVeja o teste e a tela.\n")
with open(spec, "a", encoding="utf-8") as out:
    out.write("""
## Requisitos funcionais

| ID | Requisito |
|---|---|
| RF-01 | O relatório deve gerar uma planilha com os mesmos números da tela. |
| RF-02 | A pessoa deve baixar a planilha pela tela do relatório. |
| RF-03 | A planilha deve ser gerada sozinha no horário escolhido. |
| RF-04 | A planilha agendada deve ir por e-mail. |

## Casos de borda

| ID | Situação | Comportamento esperado |
|---|---|---|
| CB-01 | Mês sem vendas | A planilha sai com o cabeçalho e o total zerado |

## Casos de teste

| ID | Caso |
|---|---|
| CT-01 | Planilha com os números do mês |
| CT-02 | Baixar pela tela |
| CT-03 | Gerar no horário |
| CT-04 | Enviar por e-mail |
""")
PY

# Recusa aqui o arquivo de história ou de tarefa escrito errado, e não só no print.
"$VOSTOK" story list SPEC-001 >/dev/null
SHOWN="$("$VOSTOK" story show SPEC-001 STO-01)"
for expected in "pronta para o aceite" "Para olhar depois: 1 print"; do
  case "$SHOWN" in *"$expected"*) ;; *) printf 'a STO-01 do exemplo não traz "%s":\n%s\n' "$expected" "$SHOWN" >&2; exit 1 ;; esac
done
case "$SHOWN" in *"por conferir"*) printf 'a STO-01 do exemplo tem evidência por conferir:\n%s\n' "$SHOWN" >&2; exit 1 ;; esac
