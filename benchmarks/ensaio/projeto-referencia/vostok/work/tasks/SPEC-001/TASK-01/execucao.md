### Ler

- `vostok/work/specs/refined/SPEC-001-contagem-de-caracteres-e-saida-json.md` (RF-01, CT-01)
- `bin/contar.sh`
- `tests/rodar.sh`
- `tests/exemplo.txt`

### Mudar

- `bin/contar.sh` (alterar): opção `--caracteres`
- `tests/rodar.sh` (alterar): função `teste_caracteres`

### Passos

1. `bin/contar.sh` (alterar): acrescente no `case` o ramo `--caracteres)` com `wc -m < "$2" | tr -d ' '`, antes do ramo `*)`. Confira: `bash bin/contar.sh --caracteres tests/exemplo.txt` imprime `33`.
2. `tests/rodar.sh` (alterar): acrescente, depois de `teste_palavras`, a função `teste_caracteres` que compara a saída de `bash "$CONTAR" --caracteres "$EXEMPLO"` com `33`. Confira: `bash tests/rodar.sh caracteres` imprime `ok teste_caracteres`.
3. `tests/rodar.sh` (alterar): confira a suíte inteira. Confira: `bash tests/rodar.sh` imprime `testes=3 falhas=0`.
