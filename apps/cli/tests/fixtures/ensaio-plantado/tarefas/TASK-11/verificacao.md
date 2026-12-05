### Baseline

- `cat valor.txt`

### Verificação

```bash
# evidência: testes-novos.txt
bash scripts/testes.sh -- novo_teste
```

### Evidências

- `testes-novos.txt` (automática, da verificação)
  - Falha: se aparecer `quebrou`, quebrou.
