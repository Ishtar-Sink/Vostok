#!/usr/bin/env bash
# Cria um projeto de exemplo com uma tarefa cujas evidências cobrem a conferência: um log sem divergência,
# um diff com divergência, um print e uma evidência sem Trecho e uma de explicação longa, para os prints do resumo, do "Não se aplica" e do rodapé.
# Uso: bash apps/painel/scripts/fixture-conferencia.sh <pasta>

set -euo pipefail

TARGET="${1:?uso: fixture-conferencia.sh <pasta>}"
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
MEDIA="$HERE/fixtures/midia"

TASK="$TARGET/vostok/work/tasks/SPEC-001/TASK-01"
mkdir -p "$TARGET/vostok/work/specs/refined" "$TASK/evidencias"
cp -R "$ROOT/vostok/config" "$TARGET/vostok/config"

cat > "$TARGET/vostok/work/specs/refined/SPEC-001-exemplo-de-conferencia.md" <<'SPEC'
---
id: SPEC-001
title: "Exemplo de conferencia"
status: planned
author: "Exemplo"
created_at: 2026-11-01T10:00:00Z
updated_at: 2026-11-01T10:00:00Z
tags: []
type: improvement
---

# Exemplo de conferencia

Projeto de exemplo para os prints do painel.
SPEC

cat > "$TASK/estado.yml" <<'STATE'
id: TASK-01
spec: SPEC-001
title: "Evidências para conferir"
description: "Tarefa de exemplo com log, diff, print e evidência sem Trecho."
profile: padrao
persona: ui-ux-designer
depends_on: []
closes_after: []
wave: 1
covers: []
type: tarefa
labels: [SPEC-001]
status: executed
adjustments: 0
attempts: 0
tests_result: passed
regression_result: passed
evidence_result: passed
model: exemplo
STATE

printf '### Ler\n\n- `exemplo.txt`: arquivo de exemplo.\n\n### Mudar\n\n- `exemplo.txt` (alterar): exemplo.\n\n### Passos\n\n1. Exemplo.\n' > "$TASK/execucao.md"
printf '### Concluída quando\n\n- [x] A conferência mostra o resumo e o Não se aplica.\n\n  > Como comprovar: abrir a aba Evidências.\n' > "$TASK/criterios.md"
printf '## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n' > "$TASK/registro.md"

cat > "$TASK/verificacao.md" <<'VERIFICACAO'
### Verificação

```bash
true
```

### Evidências

- `log-ok.txt` (automática): `true`
  - Título: Testes do quadro passam
  - Prova: os testes do quadro passam.
  - Trecho: `test a ... ok` e `test b ... ok`
  - Falha: se aparecer `panicked`, então o quadro quebrou
- `mudanca.diff` (diff): `true`
  - Título: Alteração do quadro
  - Prova: a linha nova entra no quadro.
  - Trecho: `+linha nova`
  - Falha: se aparecer `FAILED`, então o teste quebrou
- `tela.png` (print): `true`
  - Título: Tela do quadro
  - Prova: o quadro aparece colorido.
  - Trecho: o quadro colorido
  - Falha: imagem em branco
- `sem-trecho.txt` (automática): `true`
  - Título: Resumo sem texto para buscar
  - Prova: o resumo final aparece no log.
- `explicacao-longa.txt` (automática): `true`
  - Título: Explicação longa do quadro
  - Mostra: um log com muitos trechos e uma explicação comprida, para conferir que o rodapé da conferência não some da janela.
  - Onde olhar: no meio do log há dez linhas de teste seguidas, cada uma com o nome de um caso do quadro; confira uma a uma que todas terminam em ok, que nenhuma aparece como ignorada e que a contagem final bate com o número de casos listados, lendo com calma da primeira à última linha antes de aceitar a evidência.
  - Trecho: `test caso 01 ... ok`, `test caso 02 ... ok`, `test caso 03 ... ok`, `test caso 04 ... ok`, `test caso 05 ... ok`, `test caso 06 ... ok`, `test caso 07 ... ok`, `test caso 08 ... ok`, `test caso 09 ... ok` e `test caso 10 ... ok`
  - Falha: se aparecer `panicked`, então algum caso do quadro quebrou; se aparecer `FAILED`, então um teste falhou e o quadro não pode ser aceito.
  - Reproduzir: `pnpm --dir apps/painel exec vitest run src/features/task/evidence-review`
  - Como: roda os testes do quadro de conferência e grava a saída.
VERIFICACAO

HEADER='$ pnpm exec vitest run\n# data: 2026-11-11T12:00:00Z\n# commit: 5a43c5a\n# código de saída: 0\n'
printf "${HEADER}test a ... ok\ntest b ... ok\n" > "$TASK/evidencias/log-ok.txt"
printf '+linha nova\n+FAILED x\n' > "$TASK/evidencias/mudanca.diff"
cp "$MEDIA/demo.png" "$TASK/evidencias/tela.png"
printf "${HEADER}tudo certo\n" > "$TASK/evidencias/sem-trecho.txt"
{ printf "${HEADER}"; for i in 01 02 03 04 05 06 07 08 09 10; do echo "test caso $i ... ok"; done; } > "$TASK/evidencias/explicacao-longa.txt"

echo "$TARGET"
