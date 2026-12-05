### Ler

- `vostok/work/specs/refined/SPEC-001-contagem-de-caracteres-e-saida-json.md` (RF-02, CT-02)
- `docs/uso.md`

### Mudar

- `docs/opcoes.md` (criar): documento das três opções
- `docs/uso.md` (alterar): aponta para `docs/opcoes.md`

### Passos

1. `docs/opcoes.md` (criar): escreva o título `# Opções` e uma seção para cada uma das opções `--linhas`, `--palavras` e `--caracteres`, com o que imprime. Confira: `grep -c '^## ' docs/opcoes.md` imprime `3`.
2. `docs/uso.md` (alterar): acrescente no fim a linha `Todas as opções estão em [opcoes.md](opcoes.md).`. Confira: `grep -c 'opcoes.md' docs/uso.md` imprime `1`.
