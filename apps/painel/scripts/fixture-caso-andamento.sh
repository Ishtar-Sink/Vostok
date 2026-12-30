#!/usr/bin/env bash
# Cria um projeto de exemplo com um teste manual em cada resultado na TASK-01: a EV-01 falta, com marcas e
# notas salvas; a EV-02 passou, a EV-03 falhou e a EV-04 está bloqueada, para os prints do andamento.
# Uso: bash apps/painel/scripts/fixture-caso-andamento.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh "/tarefas/SPEC-001/TASK-01?aba=evidencias" <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-caso-andamento.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-caso-andamento.sh <pasta> <vostok>}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

bash "$HERE/fixture-caso-manual.sh" "$TARGET" "$VOSTOK" >/dev/null
cd "$TARGET"

DIR="vostok/work/tasks/SPEC-001/TASK-01"
PROGRESS="$DIR/evidencias/manual/abertura-do-app.md/andamento.yml"

cat >> "$DIR/verificacao.md" <<'MD'

- `cadastro-salvo.md` (manual): Salvar um cadastro e abrir de novo.
  - Título: O cadastro salvo aparece ao abrir de novo
  - Objetivo: Conferir que nada do cadastro se perde.
  - Passos:
    1. Preencher o cadastro e tocar em `Salvar`.
  - Deve:
    1. O cadastro aparece com os mesmos dados.

- `busca-por-nome.md` (manual): Buscar um cadastro pelo nome.
  - Título: A busca encontra o cadastro pelo nome
  - Objetivo: Conferir a busca com parte do nome.
  - Passos:
    1. Digitar as três primeiras letras do nome.
  - Deve:
    1. O cadastro aparece na lista.

- `aviso-na-tela-bloqueada.md` (manual): Receber um aviso com o aparelho bloqueado.
  - Título: O aviso chega com o aparelho bloqueado
  - Objetivo: Conferir o aviso sem o aplicativo aberto.
  - Passos:
    1. Bloquear o aparelho e esperar o aviso.
  - Deve:
    1. O aviso aparece na tela bloqueada.
MD

decide() {
  "$VOSTOK" task evidence SPEC-001 TASK-01 "$@" >/dev/null
}

decide --reviewed EV-02 --marcas 1:ok
decide --rejected EV-03 --marcas 1:falhou --motivo "A lista fica vazia com três letras."
decide --blocked EV-04 --marcas 1:bloqueado --motivo "O aparelho de teste não recebe avisos."

sed -e 's/^  marks: ""$/  marks: "A1:ok"/' \
  -e 's/^marks: ""$/marks: "1:ok 2:ok B1:bloqueado"/' \
  -e 's/^notes: {}$/notes:\n  2: "O formulário abriu na primeira tentativa."\n  B1: "O aparelho de teste não desliga a internet."/' \
  "$PROGRESS" > "$PROGRESS.novo"
mv "$PROGRESS.novo" "$PROGRESS"

echo "$TARGET"
