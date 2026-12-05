### Baseline

- `cat valor.txt`

### Verificação

```bash
true
```

### Evidências

- `erro.txt` (automática): `echo 'error: quebrou'; exit 1`
  - Falha: se aparecer `error`, quebrou.
