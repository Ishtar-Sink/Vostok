### Baseline

- `bash tests/rodar.sh --tempo`

### Verificação

```bash
bash tests/rodar.sh caracteres
bash tests/rodar.sh
```

### Evidências

- `testes-caracteres.txt` (automática): `bash tests/rodar.sh caracteres`
  - Título: Caracteres são contados e o teste passa
  - Mostra: a opção de caracteres conta o arquivo de exemplo e o teste dela passa.
  - Cobre: RF-01, CT-01
  - Onde olhar: a linha do teste e o resumo no fim.
  - Trecho: `ok teste_caracteres`
  - Falha: se aparecer `erros`, algum teste de caracteres falhou.
