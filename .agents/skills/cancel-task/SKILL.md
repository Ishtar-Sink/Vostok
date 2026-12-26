---
name: cancel-task
description: "Cancela tarefas de uma especificação (spec) planejada que ficaram impossíveis, só a pedido do usuário: confirma as tarefas e o motivo com ele, executa vostok task cancel com o motivo, que marca as tarefas como canceladas, mostra os IDs sem entrega e fecha a spec quando só restam tarefas concluídas, e, quando uma tarefa iniciada tem arquivos sem commit, mostra os arquivos do rollback e só o aplica com a confirmação do usuário. Use quando o usuário pedir para cancelar, descartar ou tirar tarefas de uma spec, ou /cancel-task. Não use para cancelar a spec inteira, que segue pela skill cancel-spec. Vale também para a tarefa avulsa QT-NNN."
allowed-tools: Read Bash(vostok *)
---

> Este é apenas um redirecionamento para a skill.
> Leia e siga o arquivo `vostok/skills/default/cancel-task/SKILL.md`.
