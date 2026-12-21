#!/usr/bin/env bash
# Cria o projeto de exemplo das 9 perguntas com uma segunda rodada na SPEC-001 e um projeto com uma pergunta
# herdada: a SPEC-001 fica com 4 perguntas em aberto (Q-06 em rever, Q-08, Q-10 e Q-11) e o PRJ-001 com 1,
# que a SPEC-001 herda e o Início não repete. Dados só de exemplo.
# Uso: bash apps/painel/scripts/fixture-inicio-perguntas.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh "/" <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-inicio-perguntas.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-inicio-perguntas.sh <pasta> <vostok>}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

bash "$HERE/fixture-perguntas.sh" "$TARGET" "$VOSTOK" >/dev/null
cd "$TARGET"

# Uma pergunta com duas opções, a recomendada A e o porquê; o terceiro argumento, opcional, é um YAML indentado a mais.
question() {
  printf '  - titulo: "%s"\n    decide: "%s"\n    opcoes:\n      - { id: A, rotulo: "Sim", consequencia: "Segue o caminho mais curto." }\n      - { id: B, rotulo: "Não", consequencia: "Mantém como está hoje." }\n    recomendada: A\n    porque: "É o que menos muda para quem usa."\n%s' \
    "$1" "$2" "${3:-}"
}

{
  printf 'rodada: 2\nperguntas:\n'
  question "Como mostrar o total de pendências?" "Escolher como o Início mostra o total."
  question "Onde ficam os atalhos do Início?" "Escolher o lugar dos atalhos."
} | "$VOSTOK" question write SPEC-001 >/dev/null

"$VOSTOK" project new "Loja de exemplo" >/dev/null

{
  printf 'rodada: 1\nperguntas:\n'
  question "Quem aprova a rodada do projeto?" "Decidir quem aprova a rodada do projeto." "    specs: [SPEC-001]
"
} | "$VOSTOK" question write PRJ-001 >/dev/null

echo "$TARGET"
