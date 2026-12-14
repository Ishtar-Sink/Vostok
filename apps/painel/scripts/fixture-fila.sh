#!/usr/bin/env bash
# Cria um projeto de exemplo com duas tarefas aguardando conferência e quatro evidências a conferir
# (log, print, diff e vídeo), para os prints e o vídeo da fila da conferência em /conferir.
# Uso: bash apps/painel/scripts/fixture-fila.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh /conferir <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-fila.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-fila.sh <pasta> <vostok>}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MEDIA="$HERE/fixtures/midia"

mkdir -p "$TARGET"
cd "$TARGET"

"$VOSTOK" init --yes >/dev/null

TASKS="vostok/work/tasks/SPEC-001"
mkdir -p vostok/work/specs/refined
{
  printf -- '---\nid: SPEC-001\ntitle: "Painel novo"\nstatus: planned\n'
  printf 'author: "Exemplo"\ncreated_at: 2026-12-05T08:00:00Z\nupdated_at: 2026-12-05T09:00:00Z\ntags: []\ntype: feature\n'
  printf -- '---\n\n# Painel novo\n\nSpec de exemplo.\n'
} > vostok/work/specs/refined/SPEC-001-painel-novo.md

write_task() {
  local id="$1" title="$2" dir="$TASKS/$1"
  mkdir -p "$dir/evidencias"
  printf 'id: %s\nspec: SPEC-001\ntitle: "%s"\ndescription: "Tarefa de exemplo."\nprofile: padrao\npersona: desenvolvedor\ndepends_on: []\ncloses_after: []\nwave: 1\ncovers: []\ntype: tarefa\nlabels: [SPEC-001]\nstatus: awaiting_review\nadjustments: 0\nattempts: 0\ntests_result: passed\nregression_result: passed\nevidence_result: passed\n' \
    "$id" "$title" > "$dir/estado.yml"
  printf '### Ler\n\n- `exemplo.txt`: arquivo de exemplo.\n\n### Mudar\n\n- `exemplo.txt` (alterar): exemplo.\n\n### Passos\n\n1. Exemplo.\n' > "$dir/execucao.md"
  printf '### Concluída quando\n\n- [x] A fila da conferência abre em tela cheia.\n\n  > Como comprovar: abrir /conferir.\n' > "$dir/criterios.md"
  printf '## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n' > "$dir/registro.md"
}

# Grava o verificacao.md da tarefa com as evidências recebidas no stdin.
write_verification() {
  {
    printf '### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n'
    cat
  } > "$TASKS/$1/verificacao.md"
}

write_task TASK-01 "Casca nova"
write_verification TASK-01 <<'MD'
- `log.txt` (automática): `true`
  - Título: Testes da casca passam
  - Trecho: as linhas `test a ... ok` e `test b ... ok`.
  - Falha: se aparecer `FAILED`, então a casca quebrou.
- `tela.png` (print): `true`
  - Título: Tela da casca
  - Trecho: o título da tela.
  - Falha: imagem em branco.
MD
printf '$ pnpm exec vitest run\n# data: 2026-11-11T12:00:00Z\n# commit: 5a43c5a\n# código de saída: 0\ntest a ... ok\ntest b ... ok\n' > "$TASKS/TASK-01/evidencias/log.txt"
cp "$MEDIA/demo.png" "$TASKS/TASK-01/evidencias/tela.png"

write_task TASK-02 "Início"
write_verification TASK-02 <<'MD'
- `mudanca.diff` (diff): `true`
  - Título: Linha nova no Início
  - Trecho: `+linha nova`
  - Falha: se aparecer `FAILED`, então o teste quebrou.
- `demo.mp4` (print): `true`
  - Título: Vídeo do Início
  - Onde olhar: aos 0:01 a tela aparece.
  - Trecho: o vídeo de teste.
  - Falha: tela preta.
MD
printf -- '--- a/inicio.txt\n+++ b/inicio.txt\n@@ -1 +1,2 @@\n linha antiga\n+linha nova\n' > "$TASKS/TASK-02/evidencias/mudanca.diff"
cp "$MEDIA/demo.mp4" "$TASKS/TASK-02/evidencias/demo.mp4"

echo "$TARGET"
