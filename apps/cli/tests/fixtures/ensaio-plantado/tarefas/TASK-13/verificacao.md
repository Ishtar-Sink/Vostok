### Baseline

- `cat valor.txt`

### Verificação

```bash
# evidência: pasta.txt
test -d src && echo pasta
```

### Evidências

- `pasta.txt` (automática, da verificação)
  - Falha: se aparecer `quebrou`, quebrou.
