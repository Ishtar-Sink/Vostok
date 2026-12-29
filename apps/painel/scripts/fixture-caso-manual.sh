#!/usr/bin/env bash
# Cria um projeto de exemplo com um teste manual completo na EV-01 da TASK-01: roteiro com todas as
# partes, um anexo de antes e dois de depois (uma imagem do usuário e um log do agente), para os prints
# do teste manual na conferência.
# Uso: bash apps/painel/scripts/fixture-caso-manual.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh "/conferir?spec=SPEC-001&tarefa=TASK-01&evidencia=EV-01" <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-caso-manual.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-caso-manual.sh <pasta> <vostok>}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SOURCES="$(mktemp -d)"
trap 'rm -rf "$SOURCES"' EXIT

bash "$HERE/fixture-fila.sh" "$TARGET" "$VOSTOK" >/dev/null
cd "$TARGET"

DIR="vostok/work/tasks/SPEC-001/TASK-01"
rm -f "$DIR"/evidencias/*

cat > "$DIR/verificacao.md" <<'MD'
### Baseline

- `true`

### Verificação

```bash
true
```

### Evidências

- `abertura-do-app.md` (manual): Abrir o aplicativo e percorrer a tela inicial no aparelho.
  - Título: O aplicativo abre com a tela inicial nova
  - Objetivo: Comparar a abertura antes e depois da mudança, no mesmo aparelho.
  - Feito: Troquei a tela inicial e mantive o caminho até o cadastro.
  - Cobre: RF-01, CT-01
  - Preparar:
    1. Instalar a versão de teste no aparelho.
    2. Fechar os outros aplicativos.
  - Passos:
    1. Abrir o aplicativo.
    2. Esperar a tela inicial aparecer.
    3. Tocar em `Cadastro`.
  - Antes:
    1. A tela inicial antiga aparece.
  - Deve:
    1. A tela inicial nova aparece em até 3 segundos.
    2. O botão `Cadastro` abre o formulário.
  - Falha se: o aplicativo fecha sozinho ou a tela fica em branco.
  - Bordas:
    1. Sem internet, a tela inicial ainda aparece.
    2. Com a letra grande do aparelho, nenhum texto sai cortado.
MD

cp "$HERE/fixtures/midia/demo.png" "$SOURCES/tela-antes.png"
cp "$HERE/fixtures/midia/demo.png" "$SOURCES/tela-depois.png"
{
  printf '10:02:11 app iniciado\n10:02:12 tela inicial pronta\n'
  printf '10:02:14 medidas:'
  for step in $(seq 1 24); do printf ' etapa-%s=%sms' "$step" "$((step * 7))"; done
  printf '\n10:02:15 formulário de cadastro aberto\n'
} > "$SOURCES/saida.log"

attach() {
  local file="$1"
  shift
  "$VOSTOK" task manual SPEC-001 TASK-01 EV-01 --attach "$SOURCES/$file" "$@" >/dev/null
}

attach tela-antes.png --stage before
attach tela-depois.png --stage after
attach saida.log --stage after --from-agent

echo "$TARGET"
