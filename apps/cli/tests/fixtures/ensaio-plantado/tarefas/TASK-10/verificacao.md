### Baseline

- `cat valor.txt`

### Verificação

```bash
true
```

### Evidências

- `tres.txt` (automática): `[ "$(printf '%d' 3)" = "3" ] && echo tres`
  - Falha: se aparecer `quebrou`, quebrou.
