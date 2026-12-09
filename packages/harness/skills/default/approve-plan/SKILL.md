---
name: approve-plan
description: "Aprova o plano de tarefas de uma especificação (spec) aprovada. Cria um arquivo por tarefa na pasta de tarefas da spec, em work/tasks/, detalha cada uma com a execução para o agente (arquivos, passos, verificação) e a descrição para pessoas (resumo executivo, detalhes técnicos e card para board), remove o plano e marca a spec como planned. Use quando o usuário pedir para aprovar o plano de tarefas ou disser que aprova o plano."
allowed-tools: Read Edit Glob Bash(vostok *)
metadata:
  version: "1.10.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok plan approve create-tasks, vostok task detail ready, vostok task detail brief, vostok task detail validate, vostok plan approve validate, vostok plan approve mark-planned, vostok task load, vostok task status, vostok task rehearse, vostok review brief, vostok review personas"
  templates: "templates/task/task.md"
---

# Aprovar plano

Transforma o plano de tarefas aprovado pelo usuário em arquivos de tarefa detalhados: prontos para um agente executar e para pessoas acompanharem num board.

## Persona

Esta skill atua como Arquiteto, Engenheiro e QA Lead, mais as personas de `load_personas` (em `config/reviews.yml`) aplicáveis a cada tarefa, como o UI/UX Designer nas tarefas com interface, carregada(s) no passo 1 pelo `vostok context load`. Ao terminar, inclusive numa parada, o chat volta à persona Coordenador; nenhum estado de persona ativa é gravado.

## Termos

- **Plano:** o arquivo `vostok/work/plans/<SPEC_ID>.md`. É removido pelo comando depois da aprovação.
- **Plano de extensão:** o plano de uma spec `planned` com as tarefas novas, criado por `vostok plan extend <SPEC_ID>`, com os IDs sem tarefa e os de `extend_ids`, numeradas depois da última tarefa e com a primeira onda depois da maior existente (`first_task` e `first_wave` no front-matter). A aprovação cria e detalha só as tarefas novas.
- **Tarefa:** a pasta `vostok/work/tasks/<SPEC_ID>/TASK-NN/`, criada pelo comando a partir do plano, com `execucao.md` (Ler, Mudar, Passos), `verificacao.md` (Baseline, Verificação, Evidências), `criterios.md` (Concluída quando), `executivo.md`, `tecnico.md`, `estado.yml`, `registro.md`, o `README.md` gerado e a subpasta `evidencias/`. Specs planejadas antes têm o arquivo único `TASK-NN.md`; `vostok task migrate <SPEC_ID>` as converte.
- **Execução:** a seção da tarefa lida pelo agente que a executa (`vostok task load`): "Ler", "Mudar", "Passos", "Baseline", "Verificação", "Evidências" e "Concluída quando".
- **Descrição:** o que é para leitura humana: `executivo.md` e `tecnico.md`, escritos no detalhamento com o que a tarefa vai fazer e enriquecidos na finalização (skill `finish-task`), e o card, gerado pelo `vostok` no `README.md`. No formato antigo, a seção "Descrição" do arquivo único.
- **Planejada:** a spec com status `planned`, depois da aprovação do plano. Não é planejada de novo; só é ajustada pela skill `adjust-spec`, com `vostok spec adjust record <SPEC_ID> "<resumo>" --ids <IDs mudados>`, que volta o status para `refined` (RF-15 a RF-17).
- **Impedimento:** o que impede a aprovação: spec fora de `approved` ou alterada, plano desatualizado, edição manual sem registro ou problema de validação.

## Regras

[approve-plan-01]: Só aprove a pedido do usuário ou sob o aval da própria spec, pela seção [Sob o aval](#sob-o-aval). Fora dele, nunca aprove por iniciativa própria, nem como parte de outro fluxo.
[approve-plan-02]: Nunca aprove um plano sobre o qual tenha dúvida de ser o correto. Na dúvida, pergunte (passo 2).
[approve-plan-03]: Não resolva impedimentos por conta própria. Responda com o template `blocker`; mudanças no plano são feitas pela skill `adjust-plan`.
[approve-plan-04]: Nunca edite o plano, a spec nem o front-matter das tarefas. Nas tarefas, só substitua as variáveis `#{...}`.
[approve-plan-05]: O detalhamento segue o plano e a spec. Não acrescente escopo, tarefas nem cobertura.
[approve-plan-06]: A "Execução" é escrita para um agente sem outro contexto: caminhos exatos, passos na ordem e comandos que possam ser executados.
[approve-plan-07]: O "Resumo executivo" usa linguagem de negócio: o resultado na primeira frase, sem nomes de arquivos, funções ou comandos e sem os termos do harness (perfil de execução, onda, baseline, Coordenador).
[approve-plan-08]: Detalhe cada tarefa para o modelo do perfil dela: em `mecanica`, passos quase mecânicos, com o texto-alvo e os caminhos exatos; em `padrao`, as decisões locais já tomadas; em `julgamento`, as alternativas e os critérios de escolha.
[approve-plan-09]: Nos "Detalhes técnicos", cite os arquivos que a tarefa divide com outras da mesma onda, para o Coordenador executá-las em sequência.
[approve-plan-10]: Recuse em "Concluída quando" o critério que só se comprova na finalização da spec (documentos finais, conferência dos critérios de aceite da spec, `vostok finalize`). Se nenhum critério de aceite da spec cobre o critério recusado, **PARE** e responda com o template `blocker`, propondo o ajuste da spec pela skill `adjust-spec`.
[approve-plan-11]: Os critérios de "Concluída quando" dizem em palavras o que fica comprovado, com os IDs só no parêntese final, e cada "Como comprovar" traz o comando exato ou o lugar exato para conferir.
[approve-plan-12]: Nunca aplique sem o usuário a correção do revisor ou do ensaio que muda a cobertura da tarefa, o escopo ou um critério de aceite da spec. Sob o aval, o achado que muda o escopo segue o item 6 da seção [Sob o aval](#sob-o-aval).

## Sob o aval

Vale só com o aval da condução autônoma dado pelo usuário à spec (`vostok spec autonomy grant`). Sem o aval, a skill segue como nas regras acima.

1. Antes de seguir sem o pedido ou a resposta do usuário, execute `vostok spec autonomy status <SPEC_ID>` com o ID da spec que esta skill toca, nunca o de outra spec achada na fila ou na lista de candidatas. Só o código 0 libera. Com o código 1 ou com o aviso de que a regra mudou, pergunte como hoje, com o template `question`. O aval de outra spec nunca conta, nem o da spec que estava em condução.
2. Com o código 0, confira para a decisão cada checagem de `config/autonomy.yml`. Com todas verdadeiras, registre a decisão antes de agir, com `vostok decision log <SPEC_ID> "<decisão>" --checks <checagens> --etapa approve-plan --fonte "<fonte>"`, e siga sem perguntar. A fonte é o ID da spec, da regra ou da memória que sustenta a decisão, ou a citação da mensagem do usuário (C1). Numa decisão com efeito externo, acrescente `--efeito <efeito>`, com o nome do efeito em `external_effects`. Com alguma falsa, pergunte como hoje, com o template `question`. A recusa do `decision log` (fonte ausente, efeito desligado, validação da etapa falhando ou limite de decisões atingido) vale como checagem falsa: não siga e pergunte.
3. Depois de mudar o status da spec, execute de novo `vostok spec autonomy status <SPEC_ID>`. Com o código 1, a spec chegou ao `ate` ou o aval foi revogado: **PARE** e responda com o relatório das decisões.
4. Diante de trabalho de outra spec (uma spec criada durante a condução, a próxima da fila ou uma dependência), **PARE** e pergunte com o template `question`, sem começar nenhuma ação nela: o aval vale só para a spec que o recebeu.
5. Pedido do usuário para parar: execute `vostok spec autonomy revoke <SPEC_ID> --motivo "<palavras do usuário>"` e siga sem o aval.
6. Achado do revisor com "Muda o escopo" igual a `sim`: tente cumprir o critério da spec ajustando só as tarefas (ou o plano, antes de elas existirem), nunca a spec, e registre o ajuste como decisão. Se a saída exigir mudar a spec, **PARE** e pergunte com o template `question`: sob o aval, a spec nunca muda sem o usuário.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Identificar o plano
- [ ] 3. Criar as tarefas
- [ ] 4. Detalhar as tarefas
- [ ] 5. Validar
- [ ] 6. Marcar a spec como planejada
- [ ] 7. Revisar as tarefas
- [ ] 8. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill approve-plan --persona arquiteto --persona engenheiro --persona qa-lead
```

### 2. Identificar o plano

Os planos existentes são os arquivos de `vostok/work/plans/`, um por spec, com o ID da spec no nome.

Use o plano sem perguntar em qualquer um destes casos:

- O usuário cita a spec ou o plano por ID, título ou arquivo.
- O pedido vem logo depois de o plano ser criado ou ajustado nesta conversa.
- Existe um único plano.

Nos demais casos:

1. Nenhum plano: **PARE** e informe que não há plano de tarefas para aprovar.
2. Mais de um: **PARE** e pergunte qual aprovar, com o template `question`, com uma opção por plano (ID e título da spec). Aceite também resposta livre. Não aprove nada antes da resposta.

### 3. Criar as tarefas

Se o plano não é de extensão e a pasta `vostok/work/tasks/<SPEC_ID>/` já existe, ou se é de extensão e a pasta de alguma tarefa dele já existe, uma aprovação anterior foi interrompida: não execute o `vostok plan approve create-tasks` e vá para o passo 4, que retoma só as tarefas listadas pelo `vostok task detail ready <SPEC_ID>`.

Senão, execute:

```bash
vostok plan approve create-tasks <SPEC_ID>
```

O comando confere os impedimentos e cria um arquivo por tarefa, com o front-matter e os campos conhecidos do card. Se ele recusar, **PARE** e responda com o template `blocker`, com a mensagem do comando:

| Impedimento | Como resolver |
|---|---|
| Spec fora de `approved` ou alterada depois da aprovação | Aprovar a spec de novo e recriar o plano com a skill `plan-tasks`. |
| Plano desatualizado | Recriar o plano com a skill `plan-tasks`. |
| Edição manual sem registro | Executar o comando indicado na saída (`vostok plan adjust record-manual`) ou pedir um ajuste. |
| Problema de validação do plano | Ajustar o plano com a skill `adjust-plan`. |

### 4. Detalhar as tarefas

Num plano de extensão, detalhe só as tarefas do plano; as existentes não são lidas para mudança.

O detalhamento, inclusive o dos subagentes, escreve só `execucao.md`, `verificacao.md`, `criterios.md`, `executivo.md` e `tecnico.md`; nunca cria, edita nem regrava `estado.yml`, `registro.md` ou `README.md`, que são gravados só pelo vostok.

**Tarefas a detalhar:** execute `vostok task detail ready <SPEC_ID>` e detalhe só as tarefas da lista "Prontas para detalhar"; as de "A detalhar, esperando dependências" ficam com as variáveis `#{...}` e são detalhadas depois, pela skill `finish-task`, quando todas as dependências delas ficarem `done`. Com `detail_by_dependency: false` em `config/tasks.yml`, o comando lista todas as tarefas do plano, como antes. Com `Nenhuma tarefa pronta para detalhar.`, siga para o passo 5. Para cada tarefa pronta, execute `vostok task detail brief <SPEC_ID> <TASK_ID>` e detalhe com as personas, o modelo e o comando de contexto que ele imprime: com `(passada única)`, um único subagente `vostok-engenheiro` detalha a tarefa; nos demais casos, o trio arquiteto, engenheiro e QA Lead.

**Pedido ao subagente:** a mensagem a cada subagente que detalha tarefas traz este recado: "Investigue o que cada tarefa precisa e, assim que a investigação dela fechar, grave os cinco arquivos dela e valide com `vostok task detail validate <SPEC_ID> <TASK_ID>`, antes de passar para a próxima tarefa; nunca encurte a investigação para gravar antes. Se parar antes de terminar (limite de turnos ou outro motivo), devolva a linha `Parcial: <TASK_ID>: <o que falta>; ...` só com as tarefas ainda não gravadas." A mensagem ao subagente que revisa ou ajusta manda, numa parada antes do fim, devolver a mesma linha com cada tarefa e o que falta. Com a linha `Parcial:` no retorno, continue o mesmo subagente com uma mensagem que pede só as tarefas da linha, sem disparar outro, sem refazer as já gravadas nem completar na própria sessão. Nunca rode o `vostok plan approve validate` antes de todos os subagentes voltarem sem a linha `Parcial:`.

Personas da tarefa (`load_personas` em `config/reviews.yml`): depois de escrever o "Mudar" de uma tarefa e antes dos passos, execute `vostok review personas <SPEC_ID> <TASK_ID>`. Para cada persona de `load_personas` listada com a etapa `approve-plan`, execute `vostok context load --skill approve-plan --persona <nome>` e inclua os critérios e as evidências da persona. Sem `config/reviews.yml`, o padrão executa `vostok context load --skill approve-plan --persona ui-ux-designer` nas tarefas com arquivos de interface (`.html`, `.css`, `.scss`, `.tsx`, `.jsx`, `.vue`, `.svelte`), como antes. Com o `ui-ux-designer` listado, a tarefa exige ao menos um `(print)` (ou manual de imagem), e o print é conferido pelo usuário na finalização. As personas de `diff_reviewers` listadas não mudam o detalhamento: elas revisam a diff na execução.

Leia a spec aprovada e o plano. Para cada tarefa, investigue os arquivos do projeto que ela toca e substitua as variáveis `#{...}` de `execucao.md`, `verificacao.md` e `criterios.md` (no formato antigo, do arquivo único). Substitua também `#{TASK_EXECUTIVE}` (até 5 linhas, resultado na primeira frase e sem termos do harness, regra approve-plan-07) e `#{TASK_TECHNICAL}` (na **Forma do técnico** de `references/formatos.md`, com a abordagem, as decisões com alternativas, riscos, referências da spec e arquivos em comum com a onda, regra approve-plan-09): a aprovação recusa a tarefa com eles no template. Não escreva card nem README: o `vostok` os gera.

Os formatos de cada variável (Ler, Mudar, Passos, Baseline, Verificação, Evidências, Concluída quando, executivo e a **Forma do técnico**) estão em [references/formatos.md](references/formatos.md), carregado pelo `vostok context load --skill approve-plan` do passo 1: siga-os à risca.

### 5. Validar

Só com todos os subagentes do passo 4 de volta, sem linha `Parcial:` pendente, execute:

```bash
vostok plan approve validate <SPEC_ID>
```

O comando lista os problemas das tarefas sem alterar nada. Corrija-os e execute de novo. Se falhar de novo, **PARE** e responda com o template `blocker`.

### 6. Marcar a spec como planejada

Execute:

```bash
vostok plan approve mark-planned <SPEC_ID>
```

O comando valida de novo, muda o status da spec para `planned` e remove o plano. Num plano de extensão, o comando mantém a spec `planned`, limpa `extend_ids` e remove o plano. Se ele falhar, volte ao passo 5.

### 7. Revisar as tarefas

A revisão vem depois do `mark-planned` porque o ajuste de tarefa exige a spec `planned`.

Antes da revisão, ensaie as tarefas. Execute:

```bash
vostok task rehearse <SPEC_ID> <TASK_ID>...
```

Ensaie só as tarefas detalhadas: execute `vostok task rehearse <SPEC_ID> <TASK_ID>...` com as tarefas detalhadas no passo 4, inclusive num plano de extensão.

O ensaio roda uma vez o Baseline, as evidências automáticas com comando e os comandos rotulados da Verificação de cada tarefa, sem mudar a tarefa, e aponta os defeitos que só aparecem rodando.

Com a saída `Ensaio desligado para task.`, siga para a revisão abaixo e diga na resposta "Ensaio desligado". Com `Nenhum achado.`, siga para a revisão abaixo e diga na resposta "Nenhum achado" no ensaio.

Com a tabela de achados do ensaio, com as colunas `#`, `Tarefa`, `Local`, `Tipo`, `Problema`, `Prova` e `Correção sugerida`, trate cada achado como os do revisor:

1. O achado `defeito` quebra a execução ou a regressão: aplique nos arquivos da tarefa a "Correção sugerida" que não muda a cobertura, o escopo nem um critério de aceite da spec, sem editar o front-matter (regra approve-plan-04).
2. O achado `a conferir` é um sinal que você julga pela "Prova" e não exige correção: corrija só o que a prova mostra como problema e descarte o resto sem registrar.
3. Valide cada tarefa alterada com `vostok task adjust validate <SPEC_ID> <TASK_ID>` e registre com `vostok task adjust record <SPEC_ID> <TASK_ID> "<resumo>" --ensaio`. A correção que deixa a tarefa inválida e não se acerta pela mensagem da validação é desfeita e vai para o usuário.
4. A correção que muda a cobertura, o escopo ou um critério de aceite da spec não é aplicada: vai para o usuário na mesma pergunta das correções do revisor, com o template `question` (regra approve-plan-12).
5. O ensaio não tem nova rodada: siga para a revisão abaixo, que lê as tarefas já corrigidas.

Execute:

```bash
vostok review brief task <SPEC_ID> <TASK_ID>...
```

Revise só as tarefas detalhadas no passo 4: execute `vostok review brief task <SPEC_ID> <TASK_ID>...` com os IDs delas; as demais tarefas da spec, inclusive as a detalhar e as originais de um plano de extensão, entram na seção "## Contexto" do roteiro.

Com a saída `Revisão desligada para task.`, siga para o passo 8 e diga na resposta que a revisão está desligada.

Senão, dispare um único subagente `vostok-revisor`, com a mensagem "Rode `<o comando acima>` e siga o que ele imprime. Se parar antes de terminar, devolva a linha `Parcial: <TASK_ID>: <o que falta>; ...`.", sem a conversa; com a linha `Parcial:` no retorno, continue o mesmo subagente pedindo só o que falta (passo 4). Ele lê a spec e todas as tarefas juntas e aponta também as inconsistências entre elas. Sem subagentes na ferramenta, faça a revisão na própria sessão, pelo roteiro impresso, e avise na resposta que ela não foi feita sem contexto.

Com a tabela de achados, que traz a coluna "Tarefa":

1. Descarte o achado que não causaria retrabalho, como estilo ou preferência, sem registrar.
2. Aplique nos arquivos da tarefa de cada achado as correções com "Muda o escopo" igual a `não`, sem editar o front-matter (regra approve-plan-04). Um achado entre tarefas corrige cada tarefa revisada que ele cita. Uma tarefa de "## Contexto" não recebe correção: o achado que só ela resolveria vai para o usuário.
3. Valide cada tarefa alterada com `vostok task adjust validate <SPEC_ID> <TASK_ID>` e registre com `vostok task adjust record <SPEC_ID> <TASK_ID> "<resumo>" --revisor`. A correção que deixa a tarefa inválida e não se acerta pela mensagem da validação é desfeita e vai para o usuário.
4. Num achado com uma parte que muda o escopo e outra que não, aplique só a segunda.
5. As correções com `sim` não são aplicadas: vão para o usuário numa única pergunta, com o template `question`. Sob o aval, o achado que muda o escopo segue o item 6 da seção [Sob o aval](#sob-o-aval).
6. Se aplicou alguma correção, rode `vostok review brief task <SPEC_ID> <TASK_ID>... --rodada <N+1>`, só com as tarefas corrigidas, com N a rodada que terminou (o roteiro mostra `- Rodada: N de M`); as demais entram em "## Contexto". Com o roteiro, dispare o revisor de novo, com a mesma mensagem e a opção `--rodada`, e repita os itens 1 a 6. Com `Limite de M rodada(s) de revisão para task atingido.`, não há nova rodada: o que a última rodada apontou e não foi aplicado vai para o usuário na resposta. Com `Nenhum achado.`, a revisão termina.

### 8. Responder ao usuário

Responda com o template `completion`:

- **O que foi feito:** a pasta das tarefas, a [lista de tarefas](#lista-de-tarefas), a remoção do plano e o novo status da spec.
- **Ensaio:** logo antes de "Revisão", as correções aplicadas pelo ensaio, uma por linha, com a tarefa e o local, ou "Nenhum achado" ou "Ensaio desligado"; as correções do ensaio que mudam o escopo entram na pergunta da revisão, ou numa pergunta própria com a revisão desligada.
- **Revisão:** depois de "O que foi feito", uma tabela com a tarefa, o número de correções aplicadas e o que ficou para o usuário, ou "Nenhum achado" ou "Revisão desligada"; e a pergunta das correções que mudam o escopo, se houver.
- **Verificação:** os comandos executados e o resultado.
- **Pendências:** informe que cada tarefa é carregada para execução com `vostok task load <SPEC_ID> <TASK_ID>` e que o perfil é a sugestão de modelo de cada tarefa.
- **Status das tarefas:** execute `vostok task status <SPEC_ID>` e cole a saída, sem alteração, na seção "Status das tarefas" ([agent/responses-07]).

Esta resposta encerra a persona da skill: o chat volta à persona Coordenador.

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. Formatos próprios desta skill:

### Lista de tarefas

```markdown
| ID | Título | Tipo | Perfil | Bloqueada por |
|---|---|---|---|---|
| TASK-01 | Título curto | tarefa | mecanica | - |
```
