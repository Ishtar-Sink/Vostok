---
name: completion
description: Conclusão de uma tarefa que alterou arquivos ou executou um fluxo, inclusive o fim de uma skill.
usage: |
  ANTES DE RESPONDER: execute `vostok commit check` ([agent/boundaries-04]). Se ele recusar, não use este
    template: responda com `blocker`, com os commits listados pelo comando.
  SUMMARY: o efeito para o usuário em uma ou duas frases, em prosa: o que muda para quem usa, não o que foi editado.
  CHANGES: o que mudou, um efeito por linha, do ponto de vista de quem usa. Sem lista de arquivos aqui.
  VERIFICATION: lista "- comando: resultado", inclusive o do `vostok commit check`; depois um item com o que não foi verificado; por último, quando importar, uma linha `Arquivos: caminho, caminho` com o que foi alterado.
  TASK_STATUS: obrigatória nas respostas sobre tarefas (aprovar o plano, aprovar, executar, ajustar e finalizar tarefa): a saída de `vostok task status <SPEC_ID>`, colada sem alteração ([agent/responses-07]). Nas demais respostas, omita a seção.
  MEMORY_RECORDS: opcional. Entradas criadas ou alteradas na memória, `- ID: título`. Sem entradas, omita a seção.
  PENDING: opcional. O que ficou em aberto e não depende do usuário. Sem pendências, omita a seção.
  NEXT_STEPS: opcional. O que o usuário pode pedir em seguida, um por item: `- pedido em linguagem natural ou skill: quando usar`
    (ex.: `- "aprova o plano" (skill approve-plan): criar as tarefas`). O usuário conversa com o agente: não indique
    scripts nem comandos de terminal. Cite só o que é possível no estado atual. Sem próximos passos, omita a seção.
  NEEDS_USER: opcional. Só o que depende do usuário, uma ação por item ([agent/responses-08]). É a última seção. Sem item, omita a seção inteira.
---

**#{SUMMARY}**

## O que foi feito

#{CHANGES}

## Verificação

#{VERIFICATION}

## Status das tarefas

#{TASK_STATUS}

## Memória

#{MEMORY_RECORDS}

## Pendências

#{PENDING}

## Próximos passos

#{NEXT_STEPS}

## Preciso de você

#{NEEDS_USER}
