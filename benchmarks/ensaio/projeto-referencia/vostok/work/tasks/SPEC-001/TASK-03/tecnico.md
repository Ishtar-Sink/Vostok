<!-- Escrito no planejamento com o que a tarefa vai fazer e enriquecido na conclusão com o que foi feito. -->

**Em uma frase**

Acrescenta a opção `--json` e o teste dela.

**Como funciona**

O ramo novo do contador monta uma linha com as três contagens, reaproveitando a de caracteres. O teste compara a linha com o valor conhecido do arquivo de exemplo.

**O que muda**

| Onde | O que muda | Por quê |
|---|---|---|
| `bin/contar.sh`, `case` | Ramo `--json` | Entrega a saída em JSON (RF-03) |
| `tests/rodar.sh` | Função `teste_json` | Comprova a saída (CT-03) |

**Decisões**

| Decisão | Descartado | Motivo |
|---|---|---|
| JSON montado com `printf` | Usar `jq` | O projeto não tem dependências além de `wc` e `tr` |

**Riscos**

- Conflito de edição em `bin/contar.sh` com a tarefa da contagem de caracteres: a dependência as põe em ondas diferentes.

**Referências**

- RF-03, CT-03.
- Arquivos em comum com a onda: nenhum.
