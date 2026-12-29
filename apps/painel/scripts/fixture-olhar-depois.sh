#!/usr/bin/env bash
# Cria um projeto de exemplo com três prints na lista "Para olhar depois" (um deles de tarefa avulsa)
# e uma evidência a conferir, para os prints do Início e de /conferir?lista=depois.
# Uso: bash apps/painel/scripts/fixture-olhar-depois.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh / <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-olhar-depois.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-olhar-depois.sh <pasta> <vostok>}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
IMAGE="$HERE/fixtures/midia/demo.png"

mkdir -p "$TARGET"
cd "$TARGET"

"$VOSTOK" init --yes >/dev/null

TASKS="vostok/work/tasks"
mkdir -p vostok/work/specs/refined
{
  printf -- '---\nid: SPEC-001\ntitle: "Painel novo"\nstatus: planned\n'
  printf 'author: "Exemplo"\ncreated_at: 2026-12-05T08:00:00Z\nupdated_at: 2026-12-05T09:00:00Z\ntags: []\ntype: feature\n'
  printf -- '---\n\n# Painel novo\n\nSpec de exemplo.\n'
} > vostok/work/specs/refined/SPEC-001-painel-novo.md

# Recebe a pasta, as linhas de identidade do estado.yml (id e spec ou kind), o título e o status.
write_task() {
  local dir="$1" identity="$2" title="$3" status="$4"
  mkdir -p "$dir/evidencias/oraculos"
  printf '%b\ntitle: "%s"\ndescription: "Tarefa de exemplo."\nprofile: padrao\npersona: desenvolvedor\ndepends_on: []\ncloses_after: []\nwave: 1\ncovers: []\ntype: tarefa\nlabels: []\nstatus: %s\nadjustments: 0\nattempts: 0\ntests_result: passed\nregression_result: passed\nevidence_result: passed\noracle: 1\n' \
    "$identity" "$title" "$status" > "$dir/estado.yml"
  printf '### Ler\n\n- `exemplo.txt`: arquivo de exemplo.\n\n### Mudar\n\n- `exemplo.txt` (alterar): exemplo.\n\n### Passos\n\n1. Exemplo.\n' > "$dir/execucao.md"
  printf '### Concluída quando\n\n- [x] A tela do exemplo abre.\n\n  > Como comprovar: abrir o print.\n' > "$dir/criterios.md"
  printf '## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n' > "$dir/registro.md"
}

# Grava o verificacao.md da tarefa com as evidências recebidas no stdin.
write_verification() {
  {
    printf '### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n'
    cat
  } > "$1/verificacao.md"
}

# Recebe a pasta, o nome do print e o texto da tela; grava o acompanhante depois da imagem e a conferência da máquina.
write_print() {
  local dir="$1" name="$2" screen="$3" hash
  cp "$IMAGE" "$dir/evidencias/$name"
  printf 'arvore: |\n  - main\ntexto: |\n%b' "$screen" > "$dir/evidencias/${name%.png}.estrutura.yml"
  hash="$(python3 -I -c 'import hashlib, sys; print(hashlib.sha256(open(sys.argv[1], "rb").read()).hexdigest())' "$dir/evidencias/$name")"
  printf '| ID | Arquivo | Estado | sha256 | Data | Origem | Texto | Marcas |\n|---|---|---|---|---|---|---|---|\n| EV-01 | %s | conferida | %s | 2026-12-05T10:00:00Z | oraculo | aprovada pela máquina |  |\n' \
    "$name" "$hash" > "$dir/conferencias.md"
}

STORE='import json, sys
for item in json.load(sys.stdin)["evidencias"]:
    with open(sys.argv[1] + "/" + item["evidencia"] + ".json", "w") as out:
        json.dump(item, out)'

# Grava o veredicto pela própria CLI; recebe a pasta da tarefa e os IDs.
store_verdict() {
  local dir="$1"
  shift
  "$VOSTOK" task oracle check "$@" --json | python3 -I -c "$STORE" "$dir/evidencias/oraculos"
}

FIRST="$TASKS/SPEC-001/TASK-01"
write_task "$FIRST" 'id: TASK-01\nspec: SPEC-001' "Tela de cancelamento" done
write_verification "$FIRST" <<'MD'
- `tela.png` (print): `true`
  - Título: Tela da spec cancelada
  - Trecho: `Spec cancelada` e `Motivo`
  - Falha: `Erro 500`
  - Deve:
    1. A tela diz que a spec foi cancelada.
    2. O motivo aparece abaixo do título.
MD
write_print "$FIRST" tela.png '  Spec cancelada\n  Motivo: fora do roteiro\n'

SECOND="$TASKS/SPEC-001/TASK-02"
write_task "$SECOND" 'id: TASK-02\nspec: SPEC-001' "Resumo do carrinho com o total, o frete, o cupom aplicado e o prazo de entrega em dias úteis" done
write_verification "$SECOND" <<'MD'
- `resumo.png` (print): `true`
  - Título: Resumo do carrinho
  - Trecho: `Total do carrinho`
MD
write_print "$SECOND" resumo.png '  Total do carrinho\n'

THIRD="$TASKS/SPEC-001/TASK-03"
write_task "$THIRD" 'id: TASK-03\nspec: SPEC-001' "Busca por nome" awaiting_review
write_verification "$THIRD" <<'MD'
- `saida.txt` (automática): `true`
  - Título: Testes da busca passam
  - Trecho: `test a ... ok`
MD
printf '$ true\n# data: 2026-12-05T12:00:00Z\n# commit: 5a43c5a\n# código de saída: 0\ntest a ... ok\n' > "$THIRD/evidencias/saida.txt"

QUICK="$TASKS/QT-001"
write_task "$QUICK" 'id: QT-001\nkind: quick' "Ajuste do rodapé" done
write_verification "$QUICK" <<'MD'
- `rodape.png` (print): `true`
  - Título: Rodapé ajustado
  - Trecho: `Fale conosco`
MD
write_print "$QUICK" rodape.png '  Fale conosco\n'

store_verdict "$FIRST" SPEC-001 TASK-01
store_verdict "$SECOND" SPEC-001 TASK-02
store_verdict "$QUICK" QT-001

echo "$TARGET"
