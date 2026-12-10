#!/usr/bin/env bash
# Cria um projeto de exemplo com 9 specs em andamento, um rascunho, uma spec concluída e 12 aprovações,
# para os prints dos limites da barra lateral ("Em andamento") e do grupo "Aprovações" do Início.
# A SPEC-002 tem uma tarefa com evidência a conferir e outra aguardando conferência sem evidência gerada.
# Uso: bash apps/painel/scripts/fixture-andamento.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh / <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-andamento.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-andamento.sh <pasta> <vostok>}"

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
  local spec="$1" id="$2" title="$3" status="$4" dir="vostok/work/tasks/$1/$2"
  mkdir -p "$dir"
  printf 'id: %s\nspec: %s\ntitle: "%s"\ndescription: "Tarefa de exemplo."\nprofile: padrao\npersona: desenvolvedor\ndepends_on: []\ncloses_after: []\nwave: 1\ncovers: []\ntype: tarefa\nlabels: [%s]\nstatus: %s\nadjustments: 0\nattempts: 0\n' \
    "$id" "$spec" "$title" "$spec" "$status" > "$dir/estado.yml"
}

# Declara uma evidência na tarefa; com "gerada", grava também o arquivo dela, que fica a conferir.
write_evidence() {
  local dir="vostok/work/tasks/$1/$2" generated="$3"
  printf '### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n- `tela.png` (print): `true`\n  - Título: Tela de exemplo\n  - Prova: a tela abre.\n  - Trecho: o título da tela.\n  - Falha: se aparecer `erro`, a tela quebrou.\n  - Depende: `README.md`\n' > "$dir/verificacao.md"
  printf '## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n' > "$dir/registro.md"
  if [ "$generated" = gerada ]; then
    mkdir -p "$dir/evidencias"
    printf 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=' | base64 -d > "$dir/evidencias/tela.png"
  fi
}

write_spec refined SPEC-001 "Catálogo" planned 09
write_task SPEC-001 TASK-01 "Vitrine" blocked
for n in 2 3 4 5 6 7 8; do write_task SPEC-001 "TASK-0$n" "Filtro $n" pending; done

write_spec refined SPEC-002 "Carrinho" planned 10
write_task SPEC-002 TASK-01 "Somar itens" awaiting_review
write_evidence SPEC-002 TASK-01 gerada
write_task SPEC-002 TASK-02 "Cupom" executed
write_task SPEC-002 TASK-03 "Frete" executed
write_task SPEC-002 TASK-04 "Estoque" awaiting_review
write_evidence SPEC-002 TASK-04 pendente

write_spec refined SPEC-003 "Pagamento" refined 11
write_spec refined SPEC-004 "Recibo" refined 12

hour=13
for n in 5 6 7 8 9; do
  write_spec refined "SPEC-00$n" "Relatório $n" planned "$hour"
  write_task "SPEC-00$n" TASK-01 "Montar o relatório $n" in_progress
  hour=$((hour + 1))
done

write_spec draft SPEC-010 "Sobre nós" draft 18
write_spec refined SPEC-011 "Busca" implemented 19
write_task SPEC-011 TASK-01 "Buscar por nome" done

echo "$TARGET"
