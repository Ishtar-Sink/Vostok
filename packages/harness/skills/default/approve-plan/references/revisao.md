# Achados do ensaio e do revisor

Como tratar os achados das tarefas detalhadas, usado pela skill approve-plan (passo 7).

## Achados do ensaio

A tabela traz as colunas `#`, `Tarefa`, `Local`, `Tipo`, `Problema`, `Prova` e `Correção sugerida`. Trate cada achado como os do revisor:

1. O achado `defeito` quebra a execução ou a regressão: aplique nos arquivos da tarefa a "Correção sugerida" que não muda a cobertura, o escopo nem um critério de aceite da spec, sem editar o front-matter (regra approve-plan-04).
2. O achado `a conferir` é um sinal que você julga pela "Prova" e não exige correção: corrija só o que a prova mostra como problema e descarte o resto sem registrar.
3. Valide cada tarefa alterada com `vostok task adjust validate <SPEC_ID> <TASK_ID>` e registre com `vostok task adjust record <SPEC_ID> <TASK_ID> "<resumo>" --ensaio`. A correção que deixa a tarefa inválida e não se acerta pela mensagem da validação é desfeita e vai para o usuário.
4. A correção que muda a cobertura, o escopo ou um critério de aceite da spec não é aplicada: vai para o usuário na mesma pergunta das correções do revisor, com o template `question` (regra approve-plan-12).
5. O ensaio não tem nova rodada: siga para a revisão do roteiro (passo 7), que lê as tarefas já corrigidas.

## Achados do revisor

A tabela traz a coluna "Tarefa":

1. Descarte o achado que não causaria retrabalho, como estilo ou preferência, sem registrar.
2. Aplique nos arquivos da tarefa de cada achado as correções com "Muda o escopo" igual a `não`, sem editar o front-matter (regra approve-plan-04). Um achado entre tarefas corrige cada tarefa revisada que ele cita. Uma tarefa de "## Contexto" não recebe correção: o achado que só ela resolveria vai para o usuário.
3. Valide cada tarefa alterada com `vostok task adjust validate <SPEC_ID> <TASK_ID>` e registre com `vostok task adjust record <SPEC_ID> <TASK_ID> "<resumo>" --revisor`. A correção que deixa a tarefa inválida e não se acerta pela mensagem da validação é desfeita e vai para o usuário.
4. Num achado com uma parte que muda o escopo e outra que não, aplique só a segunda.
5. As correções com `sim` não são aplicadas: vão para o usuário numa única pergunta, com o template `question`. Sob o aval, o achado que muda o escopo segue o item 6 da seção [Sob o aval](../SKILL.md#sob-o-aval).
6. Se aplicou alguma correção, rode `vostok review brief task <SPEC_ID> <TASK_ID>... --rodada <N+1>`, só com as tarefas corrigidas, com N a rodada que terminou (o roteiro mostra `- Rodada: N de M`); as demais entram em "## Contexto". Com o roteiro, dispare o revisor de novo, com a mesma mensagem e a opção `--rodada`, e repita os itens 1 a 6. Com `Limite de M rodada(s) de revisão para task atingido.`, não há nova rodada: o que a última rodada apontou e não foi aplicado vai para o usuário na resposta. Com `Nenhum achado.`, a revisão termina.
