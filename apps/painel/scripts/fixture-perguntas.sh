#!/usr/bin/env bash
# Cria um projeto de exemplo com 9 perguntas de refinamento da SPEC-001, em todos os estados:
# Q-01 outra opção, Q-02 e Q-03 não se aplicam, Q-04 recomendada, Q-05 outro com comentário,
# Q-06 em rever, Q-07 respondida, Q-08 pendente e Q-09 bloqueada. Dados só de exemplo.
# Uso: bash apps/painel/scripts/fixture-perguntas.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh "/refinar/SPEC-001" <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-perguntas.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-perguntas.sh <pasta> <vostok>}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

bash "$HERE/fixture-fila.sh" "$TARGET" "$VOSTOK" >/dev/null
cd "$TARGET"

# Uma pergunta simples: título, o que decide, duas opções e a recomendada; o quarto argumento, opcional, é um YAML já indentado com os campos a mais.
simple() {
  local title="$1" decide="$2" recommended="$3" extra="${4:-}"
  printf '  - titulo: "%s"\n    decide: "%s"\n    opcoes:\n      - { id: A, rotulo: "Sim", consequencia: "Segue o caminho mais curto." }\n      - { id: B, rotulo: "Não", consequencia: "Mantém como está hoje." }\n    recomendada: %s\n    porque: "É o que menos muda para quem usa."\n%s' \
    "$title" "$decide" "$recommended" "$extra"
}

{
  printf 'rodada: 1\nperguntas:\n'
  cat <<'YAML'
  - titulo: "Onde o formulário grava as respostas?"
    decide: "Escolher onde ficam as respostas do formulário."
    hoje: "As respostas só existem no chat."
    spec_preve: "O estudo recomenda um arquivo por escopo."
    opcoes:
      - { id: A, rotulo: "Arquivo do harness", consequencia: "Painel e chat respondem o mesmo arquivo." }
      - { id: B, rotulo: "Navegador", consequencia: "Sem paridade com o chat." }
      - { id: C, rotulo: "Banco local", consequencia: "Exige um serviço a mais para manter." }
    recomendada: A
    porque: "Sem o arquivo não há paridade com o chat."
    sugerido_em: "Estudo do painel, decisão 8"
    codigo: { antes: "respostas: chat", depois: "respostas: arquivo", linguagem: "yaml" }
YAML
  simple "Qual o nome do arquivo?" "Escolher o nome do arquivo de respostas." A "    depende: { pergunta: Q-01, opcao: B }
"
  simple "Guardar o histórico?" "Decidir se as respostas antigas ficam guardadas." A "    depende: { pergunta: Q-01, opcao: B }
"
  simple "Qual o limite do corpo?" "Escolher o tamanho máximo de uma resposta." A
  simple "Como avisar o conflito?" "Escolher como a tela avisa que o arquivo mudou." A
  simple "Quem fecha a rodada?" "Decidir quem encerra a rodada de perguntas." A "    depende: { pergunta: Q-07 }
"
  simple "Quando mostrar a revisão?" "Escolher o momento da revisão final." A
  simple "Quantas rodadas cabem?" "Escolher o limite de rodadas por spec." B
  simple "Onde mostrar o resumo?" "Escolher o lugar do resumo das respostas." A "    depende: { pergunta: Q-08 }
"
} | "$VOSTOK" question write SPEC-001 >/dev/null

answer() { "$VOSTOK" question answer SPEC-001 "$@" >/dev/null; }

answer Q-01 --opcao B --origem chat
answer Q-02 --opcao A --origem painel
answer Q-01 --opcao C --origem painel
answer Q-04 --recomendada --origem painel
answer Q-05 --outro "Aviso na própria linha" --comentario "Prefiro assim" --origem chat
answer Q-07 --opcao A --origem chat
answer Q-06 --recomendada --origem painel
answer Q-07 --opcao B --origem painel

echo "$TARGET"
