### Baseline

- `cat valor.txt`

### Verificação

```bash
# evidência: contagem.txt
grep -c naoexiste valor.txt
```

### Evidências

- `contagem.txt` (automática, da verificação)
  - Falha: se aparecer `quebrou`, quebrou.
