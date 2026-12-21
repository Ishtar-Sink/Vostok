#!/usr/bin/env bash
# Cria um projeto de exemplo com a TASK-01 aguardando conferência e duas evidências em log: EV-01 com
# Objetivo, Feito, Deve (3 itens), Falha se e Bordas, e EV-02 só com Título, Prova, Trecho e Falha,
# para os prints da conferência em duas colunas com marcas.
# Uso: bash apps/painel/scripts/fixture-conferencia-marcas.sh <pasta> <vostok>
# Depois: PAINEL_PASTA=<pasta> PAINEL_BIN=<vostok> bash apps/painel/scripts/print.sh "/conferir?spec=SPEC-001&tarefa=TASK-01&evidencia=EV-01" <arquivo.png>

set -euo pipefail

TARGET="${1:?uso: fixture-conferencia-marcas.sh <pasta> <vostok>}"
VOSTOK="${2:?uso: fixture-conferencia-marcas.sh <pasta> <vostok>}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

bash "$HERE/fixture-fila.sh" "$TARGET" "$VOSTOK" >/dev/null

DIR="$TARGET/vostok/work/tasks/SPEC-001/TASK-01"
rm -f "$DIR"/evidencias/*

cat > "$DIR/verificacao.md" <<'MD'
### Baseline

- `true`

### Verificação

```bash
true
```

### Evidências

- `saida.txt` (automática): `pnpm exec vitest run`
  - Título: A conferência abre em duas colunas
  - Objetivo: Mostrar a explicação à esquerda e o que decide o aceite à direita.
  - Feito: Montei as duas colunas e a marca por item do que deve acontecer.
  - Cobre: RF-01, CT-01
  - Deve:
    1. A tela abre em duas colunas.
    2. O título da evidência aparece no topo.
    3. Nenhum bloco fica em branco.
  - Falha se: a coluna da direita some ou o aceite liga com item sem marca.
  - Bordas: Em 400 px as duas colunas viram duas abas.
  - Trecho: as linhas `test x ... ok`.
  - Falha: se aparecer `FAILED`, então um teste quebrou.
- `antiga.txt` (automática): `pnpm exec vitest run`
  - Título: Evidência sem a lista de itens
  - Prova: Os testes passam como antes.
  - Trecho: as linhas `test x ... ok`.
  - Falha: se aparecer `FAILED`, então um teste quebrou.
MD

LOG='$ pnpm exec vitest run\n# data: 2026-11-11T12:00:00Z\n# commit: 5a43c5a\n# código de saída: 0\ntest x ... ok\ntest x ... ok\ntest x ... ok\n'
printf "$LOG" > "$DIR/evidencias/saida.txt"
printf "$LOG" > "$DIR/evidencias/antiga.txt"

echo "$TARGET"
