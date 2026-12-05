# Prompts do cenário do ensaio

Cada `## etapa` vira um `claude -p`, na ordem, numa sessão nova.

## revisar

A SPEC-001 deste projeto está planejada, com as três tarefas detalhadas e pendentes; não há usuário na sessão. Siga para ela os passos da skill `approve-plan` do ensaio das tarefas (que respeita `rehearsal.task`) e da revisão das tarefas. Aplique as correções que não mudam o escopo e registre cada ajuste. As correções que mudariam o escopo não são aplicadas: liste-as na resposta.

## aprovar

A SPEC-001 deste projeto está planejada e não há usuário na sessão. Aprove todas as tarefas pendentes da SPEC-001 com a skill `approve-task`; a aprovação está autorizada.

## executar

A SPEC-001 deste projeto tem as tarefas aprovadas e não há usuário na sessão. Execute as ondas da SPEC-001 em ordem. Em cada onda, execute as tarefas com a skill `execute-task` e finalize-as com a skill `finish-task` antes da onda seguinte; a execução e a finalização estão autorizadas. Numa tarefa bloqueada, corrija a tarefa ou o código, registre o ajuste e retome. Aceite uma diferença do baseline só quando ela for a mudança esperada da tarefa. Sem commit e sem stage.

## finalizar

A SPEC-001 deste projeto já teve as ondas executadas e não há usuário na sessão. Finalize com a skill `finish-task` toda tarefa da SPEC-001 que não esteja `done`, com a mesma autorização e as mesmas regras de bloqueio da etapa de execução, e termine com `vostok task status SPEC-001`. Não finalize a spec.
