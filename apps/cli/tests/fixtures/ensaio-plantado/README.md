# Defeitos plantados do ensaio

Esta fixture mede o `vostok task rehearse` (SPEC-077, RF-18, RF-19, CT-17): 30 tarefas, 3 por categoria com o defeito plantado em formas diferentes e 2 de controle sem o defeito.

```text
ensaio-plantado/
  README.md
  gabarito.txt                 # <TASK_ID> <categoria> <plantado|controle>
  projeto/                     # copiado para a raiz do projeto de teste
    valor.txt  testes.txt
    src/lib.txt  src/existente.txt
    lib/util.txt  docs/guias.md
    scripts/testes.sh          # executor de testes falso
  tarefas/TASK-NN/             # TASK-01 a TASK-30
    execucao.md  verificacao.md
```

## Categorias

| Categoria | Conferência |
|---|---|
| `falha` | RF-04 |
| `codigo` | RF-05 |
| `ja-passa` | RF-06 |
| `instavel` | RF-07 |
| `entrega` | RF-08 |
| `alterar` | RF-09 |

Regra: cada tarefa planta um defeito só, e a de controle usa o mesmo tipo de comando sem o defeito.
