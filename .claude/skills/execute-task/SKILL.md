---
name: execute-task
description: "Executa uma tarefa aprovada de uma especificação (spec), em work/tasks/: confere se ela pode começar, coleta o baseline antes de qualquer mudança, implementa os testes pedidos em Verificação e depois o código, seguindo os passos, sem commit nem stage, e termina com a tarefa em execução, pronta para ser finalizada. Uma tarefa ou uma onda por pedido; o Coordenador executa na própria sessão a onda de uma tarefa e as tarefas em sequência, e dispara um subagente por tarefa só para as que rodam em paralelo. Use quando o usuário pedir para executar, implementar, fazer ou começar uma tarefa ou uma onda, citar um ID como TASK-03 para execução ou pedir para executar a onda N. Vale também para a tarefa avulsa QT-NNN."
allowed-tools: Read Edit Write Glob Grep Bash
---

> Este é apenas um redirecionamento para a skill.
> Leia e siga o arquivo `vostok/skills/default/execute-task/SKILL.md`.
