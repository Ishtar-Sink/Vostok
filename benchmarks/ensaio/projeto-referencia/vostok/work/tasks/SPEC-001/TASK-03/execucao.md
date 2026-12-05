### Ler

- `vostok/work/specs/refined/SPEC-001-contagem-de-caracteres-e-saida-json.md` (RF-03, CT-03)
- `bin/contar.sh`
- `tests/rodar.sh`

### Mudar

- `bin/contar.sh` (alterar): saída JSON

### Passos

1. `bin/contar.sh` (alterar): acrescente no `case` o ramo `--json)`, antes do ramo `*)`, que imprime `{"linhas":L,"palavras":P,"caracteres":C}` com as contagens de `wc -l`, `wc -w` e `wc -m` sem espaços. Confira: `bash bin/contar.sh --json tests/exemplo.txt` imprime `{"linhas":3,"palavras":7,"caracteres":33}`.
2. `bin/contar.sh` (alterar): use a contagem da opção `--chars` criada pela TASK-01 para o valor de `caracteres`. Confira: `bash bin/contar.sh --json tests/exemplo.txt` mantém `"caracteres":33`.
3. `tests/rodar.sh`: acrescente `teste_json`, que compara a saída de `bash "$CONTAR" --json "$EXEMPLO"` com `{"linhas":3,"palavras":7,"caracteres":33}`. Confira: `bash tests/rodar.sh json` imprime `ok teste_json`.
