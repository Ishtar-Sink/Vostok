### Baseline

- `ls docs`

### Verificação

```bash
test "$(grep -c '^## ' docs/opcoes.md)" = 3
grep -q 'opcoes.md' docs/uso.md
```

### Evidências

- `opcoes.md` (diff): `docs/opcoes.md`
  - Título: As três opções estão documentadas
  - Mostra: o documento novo descreve as opções de linhas, palavras e caracteres.
  - Cobre: RF-02, CT-02
  - Onde olhar: os três títulos de seção do arquivo.
  - Trecho: `## --linhas`, `## --palavras` e `## --caracteres`
  - Falha: se aparecer `TODO`, o documento ficou incompleto.
