### Baseline

- `cat valor.txt`

### Verificação

```bash
true
```

### Evidências

- `espacos.txt` (automática): `[ "$(printf '%8d' 3)" = "3" ] && echo tres`
  - Falha: se aparecer `quebrou`, quebrou.
