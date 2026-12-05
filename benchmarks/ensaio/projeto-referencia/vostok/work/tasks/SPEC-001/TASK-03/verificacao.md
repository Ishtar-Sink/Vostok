### Baseline

- `bash tests/rodar.sh linhas`

### Verificação

```bash
# evidência: testes-json.txt
bash tests/rodar.sh -- json
```

### Evidências

- `testes-json.txt` (automática, da verificação)
  - Título: A saída JSON traz as três contagens
  - Mostra: o teste da saída JSON roda e passa com as três contagens.
  - Cobre: RF-03, CT-03
  - Onde olhar: a linha do teste e o resumo no fim.
  - Trecho: `ok teste_json`
  - Falha: se aparecer `falhou teste_json`, a saída JSON quebrou.
