---
name: adjust-task
description: "Ajusta uma tarefa de uma especificação (spec) planejada, em work/tasks/, em qualquer status menos done. Aplica um ou vários ajustes pedidos numa mesma mensagem (arquivos a ler ou mudar, passos, baseline, verificação, evidências, critérios de conclusão ou descrição), registra edições feitas à mão e mantém o histórico de ajustes da tarefa. Uma tarefa aprovada volta para aprovação; uma em execução volta para in_progress, sem nova aprovação. Use quando o usuário pedir para ajustar, corrigir, mudar ou detalhar algo de uma tarefa, ou comentar uma tarefa antes de executá-la. Vale também para a tarefa avulsa QT-NNN."
allowed-tools: Read Edit Glob Bash(vostok *)
metadata:
  version: "1.11.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok memory search, vostok task load, vostok task adjust record-manual, vostok task adjust record, vostok task status, vostok task rehearse, vostok review brief, vostok task detail brief, vostok task detail validate, vostok task detail record"
  templates: "templates/responses/question.md templates/responses/blocker.md templates/responses/completion.md"
---

# Ajustar tarefa

Aplica à tarefa certa todos os ajustes que o usuário pediu, deixando a tarefa válida e cada ajuste registrado no histórico.

## Persona

Esta skill atua como Arquiteto, Engenheiro e QA Lead, carregada(s) no passo 1 pelo `vostok context load`. Ao terminar, inclusive numa parada, o chat volta à persona Coordenador; nenhum estado de persona ativa é gravado.

## Termos

- **Tarefa:** o arquivo `vostok/work/tasks/<SPEC_ID>/<TASK_ID>.md`. Tarefas com status `pending`, `approved`, `in_progress`, `executed`, `validating` ou `blocked` são ajustadas; `done`, não.
- **Tarefa a detalhar:** tarefa `pending` com ao menos uma variável `#{...}` em `execucao.md`, `verificacao.md`, `criterios.md`, `executivo.md` ou `tecnico.md`, criada pela aprovação do plano e detalhada quando as dependências dela ficam `done`.
- **Pedido:** a mensagem do usuário com um ou mais ajustes.
- **Ajuste:** uma mudança pedida, com um único alvo e uma única ação. Um pedido pode ter vários ajustes.
- **Alvo:** o ponto da tarefa que o ajuste muda: uma subseção ("Passos", "Baseline"), um item ou um critério.
- **Edição manual:** mudança feita à mão na tarefa, fora desta skill. O comando a detecta pelo hash do conteúdo.
- **Histórico:** a seção "Histórico de ajustes" da tarefa, escrita só pelo comando.
- **Inferência:** decisão tomada pelo agente sem perguntar ao usuário.

## Regras

[adjust-task-01]: Não ajuste tarefas `done`. Nunca edite a spec, o plano nem outras tarefas.
[adjust-task-02]: Nunca edite uma tarefa sem ter certeza de que é a correta. Na dúvida, pergunte (passo 2).
[adjust-task-03]: Nunca edite o front-matter nem o "Histórico de ajustes". Só os comandos os alteram.
[adjust-task-04]: Um ajuste não muda `covers`, `depends_on`, `wave`, `profile` (ou `effort`, nas tarefas antigas), `persona` nem `type`, nem os campos do card que os repetem ("Tipo", "Estimativa", "Rótulos", "Bloqueada por"). Pedido que exige mudá-los vai para um novo plano: responda com o template `blocker`. Exceção: a pedido do usuário, a dependência de uma tarefa `pending`, `approved`, `in_progress`, `executed`, `validating` ou bloqueada por dependência muda com `vostok task depends add|remove <SPEC_ID> <TASK_ID> <DEPENDENCIA> --motivo "<decisão do usuário>"`, sem editar a tarefa (passo 8). Ao descobrir sozinho que uma tarefa espera outra, avise o usuário e não rode o comando. Outra exceção: título, descrição, rótulos, modelo e tipo (inclusive "Tipo" e "Rótulos" do card) mudam com `vostok task set <SPEC_ID> <TASK_ID> --titulo|--descricao|--rotulos|--modelo|--tipo`, sem editar a tarefa nem nova aprovação (passo 8).
[adjust-task-05]: Todo ajuste do pedido é aplicado ou vira pergunta. Nenhum é descartado sem aviso.
[adjust-task-06]: No máximo 1 rodada de perguntas, sempre antes de qualquer edição.
[adjust-task-07]: Não amplie o pedido. O que não foi pedido e for necessário para a tarefa continuar coerente (um passo que cita o arquivo removido de "Mudar") é inferência e aparece na resposta.
[adjust-task-08]: Todos os ajustes de um pedido são registrados juntos, com um único `vostok task adjust record`.
[adjust-task-09]: Não aprove nem execute a tarefa como parte do ajuste. A aprovação é feita pela skill `approve-task`, só a pedido do usuário.
[adjust-task-10]: Numa tarefa em execução (`in_progress`, `executed`, `validating` ou `blocked`) com baseline coletado, não mude a subseção "Baseline": o baseline gravado deixaria de corresponder a ela. Pedido que a muda: responda com o template `blocker`. Exceção: com a decisão do usuário, mude a subseção e, depois do `vostok task adjust record`, recolete com `vostok task baseline <SPEC_ID> <TASK_ID> --recoletar --motivo "<decisão do usuário>"`. Sem mudar a subseção, ofereça a recoleta quando o baseline gravado deixou de valer por uma mudança fora da tarefa (como a de uma dependência), sempre com a decisão do usuário; o baseline anterior fica em `evidencias/baseline-anterior-N/`.
[adjust-task-11]: O ajuste de uma tarefa em execução não pede nova aprovação: o comando a deixa `in_progress`, com tentativas e resultados zerados (no ajuste leve, com testes e regressão mantidos, passo 8), mantém o baseline e o código e acrescenta a linha `ajuste` ao "Registro de execução".
[adjust-task-12]: Ao ajustar "Verificação" ou "Evidências", use os formatos de `approve-plan/references/formatos.md`: comandos focados em "Mudar" e conferidos, rótulo `# evidência:`, `(automática)`, `(automática, da verificação)`, `(diff): caminho`, `(print): comando`, `(manual)` (com o roteiro opcional de `approve-plan/references/caso-manual.md`: `Preparar:`, `Passos:` e `Antes:`), o subitem `Espera:` e o subitem opcional `Como:`, uma frase de até 160 caracteres sobre o que o script ou o comando faz, só quando o comando não se explica sozinho; cada evidência leva o subitem `Título:`, um nome curto em linguagem simples com até 60 caracteres, antes de `Prova`, `Trecho` e `Falha`. A evidência mostra o comportamento entregue, nunca a leitura do texto da tarefa. Mudar o roteiro de um caso manual descarta as marcas já salvas e mantém os anexos: avise o usuário antes.
[adjust-task-13]: Ao ajustar "Passos" ou "Baseline", todo comando de "Baseline" que mede algo que os passos renomeiam ou removem leva `(muda): motivo`, como na skill `approve-plan`.
[adjust-task-14]: Recuse em "Concluída quando" o critério que só se comprova na finalização da spec. Se nenhum critério de aceite da spec o cobre, **PARE** e responda com o template `blocker`, propondo ajustar a spec pela skill `adjust-spec`, com `--ids` numa spec `planned`.
[adjust-task-15]: Tarefa que voltou a `pending` pela reaprovação de uma spec com `changed_ids` é detalhada de novo: reescreva, nos formatos de `approve-plan/references/formatos.md`, as partes que cobrem os IDs mudados, registre o ajuste e informe que ela precisa ser aprovada de novo (skill `approve-task`).
[adjust-task-16]: Nunca aplique sem o usuário a correção do revisor ou do ensaio que muda a cobertura da tarefa, o escopo ou um critério de aceite da spec.
[adjust-task-17]: Tarefa a detalhar segue o [caminho "detalhar"](#caminho-detalhar), não os passos 3 a 9: detalhar não é ajustar, não incrementa `adjustments` nem usa o `vostok task adjust record`. O detalhamento de tarefa com dependência fora de `done` (antecipado) só acontece a pedido do usuário.
[adjust-task-18]: Tarefa avulsa (`QT-NNN`, pasta `vostok/work/tasks/QT-NNN/`): onde esta skill escreve `<SPEC_ID> <TASK_ID>` vai só o ID dela, como em `vostok task adjust record-manual QT-NNN` e `vostok task adjust record QT-NNN "<resumo>"`. "Pedido" e "Pronto quando", no `README.md`, também são alvos de ajuste. Não há spec, plano, onda, dependências (`depends`, `closes-after`), caminho "detalhar" (quem detalha a avulsa é a skill `create-task`), revisor da tarefa (`vostok review brief task`) nem `vostok task status`; o ensaio vale, com `vostok task rehearse QT-NNN`.
[adjust-task-19]: Sob o aval, na tarefa aprovada, não afrouxe o oráculo: retirar texto do `Trecho:` ou da `Falha:`, teste do `Testes:` ou uma evidência, ou passar a conferência ao usuário (`Oráculo: humano`, `(manual)`). O `vostok task adjust record` recusa. Pergunte com o template `question` e, só com a resposta, repita com `--weaken-oracle "<palavras do usuário>"`, nunca com palavras suas. Endurecer a prova não pede nada. Definição mudada sem registro: a máquina não confere até o `adjust record`.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Identificar a tarefa
- [ ] 3. Registrar edições manuais
- [ ] 4. Decompor o pedido em ajustes
- [ ] 5. Analisar os ajustes
- [ ] 6. Rodada de perguntas (máx. 1)
- [ ] 7. Editar a tarefa
- [ ] 8. Registrar o ajuste
- [ ] 9. Revisar a tarefa ajustada
- [ ] 10. Responder ao usuário
```

## Caminho "detalhar"

Vale para a tarefa a detalhar, pedida pelo usuário ou listada em "Prontas para detalhar" pelo `vostok task detail ready <SPEC_ID>` que a skill `finish-task` roda depois do `done`. Carregue o contexto pelo passo 1 e siga:

1. Execute `vostok task detail brief <SPEC_ID> <TASK_ID>` e siga o que ele imprime: as personas, o modelo do detalhamento, o comando de contexto e as tarefas `done` de "Contexto", cujas `Decisões` do `execucao.md` (sem `flow: 2`, o `tecnico.md`) guardam o desenho. Com `(passada única)`, um único subagente `vostok-engenheiro` detalha a tarefa; nos demais casos, o trio arquiteto, engenheiro e QA Lead. Execute também `vostok review personas <SPEC_ID> <TASK_ID>` e carregue as personas listadas com a etapa `approve-plan`, como no passo 4 da skill `approve-plan`.
2. A tarefa com `flow: 2` no `estado.yml` tem `Decisões` no `execucao.md`: escreva `executivo.md` e `tecnico.md` completos, uma vez só, e não escreva o `entrega.md`, que é da execução. Escreva os arquivos da tarefa nos formatos de `approve-plan/references/formatos.md`, a partir da spec aprovada, do front-matter da tarefa e do "Contexto" do brief. A mensagem ao subagente que detalha traz este recado: "Rode `vostok task detail brief <SPEC_ID> <TASK_ID>` e leia primeiro só os trechos que ele lista; leia além dos trechos quando a tarefa pedir e diga no retorno o que leu a mais. Investigue o que cada tarefa precisa e grave cada um dos arquivos dela assim que ele fechar; valide com `vostok task detail validate <SPEC_ID> <TASK_ID>` ao gravar o último, antes de passar para a próxima tarefa; nunca encurte a investigação para gravar antes. Se parar antes de terminar, por qualquer motivo, devolva a linha `Parcial: <TASK_ID>: <o que falta>; ...` só com as tarefas ainda não gravadas." Com a linha `Parcial:` no retorno, continue o mesmo subagente com uma mensagem que pede só as tarefas da linha e, em cada uma, só os arquivos que a linha cita, sem disparar outro nem refazer os já gravados.
3. Execute `vostok task detail record <SPEC_ID> <TASK_ID>...`: o comando valida e, com problemas, recusa com a lista deles (corrija e execute de novo; se recusar de novo, **PARE** e responda com o template `blocker`); sem problemas, grava o hash e a linha `detalhamento` no `registro.md`, sem mudar `adjustments`. Ele recusa a tarefa com dependência fora de `done`; só a pedido do usuário, acrescente `--antecipado`, que grava `detalhamento antecipado` e as dependências pendentes. Numa tarefa já detalhada, ele recusa: o pedido segue pelos passos 2 a 10 como ajuste.
4. Rode o ensaio e o revisor do passo 9 só nas tarefas recém-detalhadas: `vostok task rehearse <SPEC_ID> <TASK_ID>...` e `vostok review brief task <SPEC_ID> <TASK_ID>...` com os IDs delas; as demais tarefas da spec entram em "## Contexto". Trate os achados como no passo 9.
5. Responda pelo passo 10, com as tarefas detalhadas no lugar da tabela de ajustes; o próximo passo é a aprovação de cada uma (skill `approve-task`).

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill adjust-task --persona arquiteto --persona engenheiro --persona qa-lead
```

Os formatos de cada subseção da tarefa estão em [approve-plan/references/formatos.md](../approve-plan/references/formatos.md), carregado por este `vostok context load`. Na tarefa em pasta, leia só o arquivo do alvo com `vostok task load <SPEC_ID> <TASK_ID> --part <execucao|verificacao|criterios|executivo|tecnico>`; o `entrega.md` é lido direto, porque o `--part` não o aceita; o `vostok task adjust record-manual` cita o arquivo editado à mão.

### 2. Identificar a tarefa

As tarefas ficam em `vostok/work/tasks/<SPEC_ID>/`, e os IDs são numerados dentro de cada spec. Procure a tarefa citada com Glob (`vostok/work/tasks/*/TASK-03.md`).

Use a tarefa sem perguntar em qualquer um destes casos:

- O usuário cita a tarefa pelo ID, título ou arquivo, e ela existe numa única spec.
- O pedido vem logo depois de a tarefa ser criada, carregada ou ajustada nesta conversa.

Nos demais casos, **PARE** e pergunte qual ajustar, com o template `question`, uma opção por tarefa candidata (spec, ID e título). Não edite nada antes da resposta.

Tarefa citada que não existe: **PARE** e informe as tarefas da spec. Tarefa `done`: o comando recusa no passo 3; **PARE** e informe o status.

### 3. Registrar edições manuais

Execute:

```bash
vostok task adjust record-manual <SPEC_ID> <TASK_ID>
```

Como o `vostok task adjust record-manual` já lista os `Problemas de validação:`, não há validação separada: corrija-os no passo 7, junto com os ajustes do pedido.

### 4. Decompor o pedido em ajustes

Leia a tarefa inteira e as partes da spec que ela cobre. Depois, separe o pedido em ajustes, qualquer que seja a forma:

| Forma do pedido | Como separar |
|---|---|
| Prosa | Cada verbo de mudança sobre um alvo diferente é um ajuste. "Tire o AGENTS.md de 'Mudar' e acrescente um passo de teste" são dois. |
| Lista enumerada ou com marcadores | Cada item é um ajuste. Um item com dois alvos vira dois. |
| Citação exata (subseção, item, trecho entre aspas) | O alvo é o citado. Mude só ele. |
| Texto a substituir ("onde está A, coloque B") | O alvo é o trecho A. |
| Mistura das formas acima | Aplique cada regra à sua parte. |

O mesmo pedido repetido em formas diferentes é um único ajuste.

### 5. Analisar os ajustes

Classifique cada ajuste:

| Situação | Ação |
|---|---|
| Claro, com alvo existente | Aplicar |
| Ambíguo: mais de uma interpretação válida | Pergunta |
| Contradiz outro ajuste do mesmo pedido | Pergunta |
| Cita um alvo que não existe | Pergunta |
| Contradiz uma decisão ativa da memória (`vostok memory search decision <termos>`) | Pergunta, citando o ID da decisão |
| Muda `depends_on` de tarefa não concluída, a pedido do usuário | Aplicar com `vostok task depends` ([adjust-task-04], passo 8) |
| Muda título, descrição, rótulos, modelo ou tipo da tarefa | Aplicar com `vostok task set` ([adjust-task-04], passo 8) |
| Muda `covers`, `wave`, `profile` (ou `effort`, nas tarefas antigas), `persona`, ou `depends_on` fora da exceção | **PARE**: responda com o template `blocker`; a mudança exige um novo plano. |
| Exige mudar a spec | **PARE**: responda com o template `blocker`; a spec planejada é ajustada pela skill `adjust-spec`, com `--ids` dos IDs mudados. |
| Critério de "Concluída quando" que só se comprova na finalização da spec | Recusar ([adjust-task-14]) |

Sem perguntas, vá para o passo 7.

### 6. Rodada de perguntas

Envie numa única mensagem, com o template `question`, uma pergunta para cada ajuste classificado como pergunta, citando o ajuste e o trecho da tarefa. **PARE** e aguarde a resposta.

Não edite nada antes da resposta, nem os ajustes claros. Depois dela, aplique todos juntos. O que continuar sem resposta não é aplicado e aparece em "Pendências" da resposta.

### 7. Editar a tarefa

Aplique os ajustes nos formatos de `approve-plan/references/formatos.md`: na tarefa em pasta, em `execucao.md`, `verificacao.md`, `criterios.md`, `executivo.md` ou `tecnico.md` (o card é gerado e nunca é editado); no formato antigo, nas seções "Execução" e "Descrição", mantendo as duas coerentes (um critério de conclusão novo também entra nos "Critérios de aceite" do card). O `entrega.md`, escrito na execução, é editado direto. Mudar só `entrega.md`, `executivo.md` ou `tecnico.md` não pede nova aprovação e, numa tarefa em execução, conta como enriquecimento para o `vostok task finish`. Numa tarefa que voltou a `pending` por `changed_ids`, refaça as partes ligadas aos IDs mudados ([adjust-task-15]). O ajuste feito por um subagente segue o **Pedido ao subagente** do passo 4 da skill `approve-plan`: ao parar antes de terminar, ele devolve a linha `Parcial: <TASK_ID>: <variáveis>; ...`, você continua o mesmo subagente pedindo só o que falta e só registra (passo 8) com ele de volta sem a linha `Parcial:`.

**Subtarefas:** divida só a tarefa com mais de um ciclo de teste (teste que falha, código, teste que passa), em duas ou mais; com um ciclo só, não escreva a subseção. A lista vai em `### Subtarefas`, depois de "Passos" no `execucao.md`: `SUB-NN: título`, `Descrição:` (obrigatória, logo depois do título, uma linha que diz o que muda para quem usa), `Teste:` e `Arquivos do teste:` (ou `Prova:` e `Motivo:`) e `Passos:`, no formato de [approve-plan/references/formatos.md](../approve-plan/references/formatos.md). Na execução, uma por vez: teste, `vostok task subtask red`, código e `vostok task subtask green --delivery "<frase>"`. No ajuste, a subtarefa com a mesma prova segue pronta, mesmo com outro título, descrição, número ou passos; mudar `Teste:`, `Prova:`, `Arquivos do teste:`, `Falha esperada:` ou `Motivo:` a devolve ao início; a nova entra pendente. Ao mudar "Passos", acerte os `Passos:` das subtarefas.

### 8. Registrar o ajuste

Execute, com um item por ajuste no resumo, separados por `; `:

```bash
vostok task adjust record <SPEC_ID> <TASK_ID> "Passo de teste acrescentado; AGENTS.md removido de Mudar"
```

O comando valida a tarefa e, com problemas, recusa com a lista deles, sem registrar nada: corrija-os e execute de novo e, se recusar de novo, **PARE** e responda com o template `blocker`. Sem problemas, ele incrementa `adjustments`, atualiza as datas e o hash e acrescenta uma linha ao histórico. Numa tarefa aprovada, ele a devolve para `pending` e avisa. Numa tarefa em execução, ele a deixa `in_progress`; o trabalho segue pela skill `execute-task`, sem nova aprovação. No ajuste leve, o que muda, em `execucao.md`, `criterios.md` e `verificacao.md`, só a subseção "Evidências" e os pares de rótulo `# evidência:` com o comando logo abaixo, com o código de "Mudar" igual e os testes aprovados, ele imprime `Ajuste leve: testes e regressão mantidos.`, zera só o resultado das evidências e mantém as conferências das evidências cujo nome, tipo e comando não mudaram. Mudar um passo, um critério, o Baseline ou um comando sem rótulo não é ajuste leve. A tarefa aprovada antes desta versão, sem a impressão da estrutura no estado, segue a regra anterior: com o Baseline, a Verificação e os arquivos de "Mudar" iguais aos da última execução dos testes, mantém testes e regressão com o aviso `testes e regressão mantidos (Verificação igual)`. Nos demais casos, zera tudo. Lista as conferências na linha `Conferências:`: "derrubada" quando o comando ou o tipo da evidência mudou e "mantida se a saída não mudar" nos demais. A conferência mantida com `Trecho:` ou `Falha:` trocados ganha a marca `conferida sob o trecho anterior (ajuste N)`. Siga a linha `Próximo:` que o comando imprime. Recusa de afrouxamento: siga [adjust-task-19], sem repetir o comando.

Dependência de tarefa não concluída ([adjust-task-04]): sem editar a tarefa nem rodar `vostok task adjust record`, execute, com a decisão do usuário no motivo:

```bash
vostok task depends add <SPEC_ID> <TASK_ID> <DEPENDENCIA> --motivo "<decisão do usuário>"
```

O comando muda `depends_on`, grava a linha `ajuste`, que derruba as conferências de evidência anteriores, e, com a dependência fora de `done`, deixa a tarefa `blocked` com `waiting_on` e `waiting_reason` (linha `bloqueio`). Ele recusa, sem gravar, a própria tarefa, ciclo, tarefa de outra spec, dependência repetida e tarefa bloqueada por falha (nesta, rode antes o `vostok task resume`, com a decisão do usuário). Com `vostok task depends remove`, a tarefa que fica sem espera volta a `approved`. Quando a dependência é concluída, a tarefa volta a `approved` e o `vostok task start` a recomeça sem coletar o baseline de novo; se a regressão vier da dependência, a skill `finish-task` oferece a recoleta. Numa tarefa `pending` ou `approved`, o comando só muda `depends_on`, recalcula a onda das tarefas ainda não iniciadas da spec e mantém o status e a aprovação; ele recusa a tarefa `done`.

Título, descrição, rótulos, modelo ou tipo ([adjust-task-04]): sem editar a tarefa nem rodar `vostok task adjust record`, execute só com as opções pedidas:

```bash
vostok task set <SPEC_ID> <TASK_ID> --titulo "<título>" --descricao "<descrição>" --rotulos "<a>,<b>" --modelo <modelo> --tipo <tarefa|historia|bug>
```

Para várias tarefas da mesma spec, grave um arquivo temporário fora do projeto com um mapa por tarefa (`TASK-03:` e, recuadas, as chaves `titulo`, `descricao`, `rotulos`, `modelo` e `tipo`) e execute `vostok task set <SPEC_ID> --de <arquivo>`. O comando valida tudo antes de gravar: com qualquer problema, nenhuma tarefa muda. Ele grava os campos, regera o `README.md` com o card, acrescenta uma linha `agente` ao histórico com o antes e o depois de cada campo e mantém o status, a aprovação, os resultados e as conferências. `--rotulos` troca a lista inteira; o tipo aceita só os valores de `task_types` em `config/tasks.yml`.

### 9. Revisar a tarefa ajustada

Se a saída do `vostok task adjust record` do passo 8 tem a linha `Ajuste leve: testes e regressão mantidos.`, o ajuste mudou só as evidências: não rode o ensaio nem o roteiro, não dispare o revisor, siga para o passo 10 e diga na resposta "Ensaio dispensado (ajuste leve)" e "Revisão dispensada (ajuste leve)". Os demais ajustes seguem com a revisão abaixo.

Só a tarefa de risco passa pelo ensaio e pela revisão do roteiro; rode os dois comandos mesmo assim, e a CLI diz se dispensou.

Antes da revisão, ensaie a tarefa ajustada. Numa tarefa em execução (`in_progress`, `executed`, `validating` ou `blocked`), não rode o ensaio: o baseline já foi coletado e o comando recusa a tarefa iniciada; siga para a revisão abaixo e diga na resposta "Ensaio dispensado (tarefa em execução)". Nas demais, execute:

```bash
vostok task rehearse <SPEC_ID> <TASK_ID>
```

O ensaio roda uma vez o Baseline, as evidências automáticas com comando e os comandos rotulados da Verificação da tarefa, sem mudar a tarefa, e aponta os defeitos que só aparecem rodando.

Com a saída `Ensaio desligado para task.`, siga para a revisão abaixo e diga na resposta "Ensaio desligado". Com `Nenhum achado.`, siga para a revisão abaixo e diga na resposta "Nenhum achado" no ensaio.

Com a tabela de achados do ensaio, com as colunas `#`, `Tarefa`, `Local`, `Tipo`, `Problema`, `Prova` e `Correção sugerida`, trate cada achado como os do revisor:

1. O achado `defeito` quebra a execução ou a regressão: aplique nos arquivos da tarefa a "Correção sugerida" que não muda a cobertura, o escopo nem um critério de aceite da spec, sem editar o front-matter nem o "Histórico de ajustes" (regra adjust-task-03).
2. O achado `a conferir` é um sinal que você julga pela "Prova" e não exige correção: corrija só o que a prova mostra como problema e descarte o resto sem registrar.
3. Registre com `vostok task adjust record <SPEC_ID> <TASK_ID> "<resumo>" --ensaio`. A correção que deixa a tarefa inválida e não se acerta pela mensagem da recusa é desfeita e vai para o usuário.
4. A correção que muda a cobertura, o escopo ou um critério de aceite da spec não é aplicada: vai para o usuário na mesma pergunta das correções do revisor, com o template `question` (regra adjust-task-16).
5. O ensaio não tem nova rodada: siga para a revisão abaixo, que lê a tarefa já corrigida.

Execute:

```bash
vostok review brief task <SPEC_ID> <TASK_ID>
```

O roteiro lista a tarefa ajustada em "# Arquivos" e as demais tarefas da spec em "## Contexto", para o revisor achar também o que deixou de bater entre elas.

Com a saída `Revisão desligada para task.`, siga para o passo 10 e diga na resposta que a revisão está desligada.

Senão, dispare o subagente `vostok-revisor` com a mensagem "Rode `vostok review brief task <SPEC_ID> <TASK_ID>` e siga o que ele imprime. Se parar antes de terminar, devolva a linha `Parcial: <TASK_ID>: <o que falta>; ...`.", sem a conversa. Com a linha `Parcial:` no retorno, continue o mesmo subagente pedindo só o que falta e trate os achados só quando ele voltar sem ela. Sem subagentes na ferramenta, faça a revisão na própria sessão, pelo roteiro impresso, e avise na resposta que ela não foi feita sem contexto.

Numa tarefa em execução, a revisão vale para o ajuste, e a correção registrada com `--revisor` segue o efeito do ajuste: a tarefa continua em execução, sem nova aprovação.

Com a tabela de achados do revisor:

1. Descarte o achado que não causaria retrabalho, como estilo ou preferência, sem registrar.
2. Aplique nos arquivos da tarefa as correções com "Muda o escopo" igual a `não`, sem editar o front-matter nem o "Histórico de ajustes" (regra adjust-task-03). Uma tarefa de "## Contexto" não recebe correção (regra adjust-task-01): o achado que só ela resolveria vai para o usuário.
3. Registre com `vostok task adjust record <SPEC_ID> <TASK_ID> "<resumo>" --revisor`. A correção que deixa a tarefa inválida e não se acerta pela mensagem da recusa é desfeita e vai para o usuário.
4. Num achado com uma parte que muda o escopo e outra que não, aplique só a segunda.
5. As correções com `sim` não são aplicadas: vão para o usuário numa única pergunta, com o template `question`.
6. Se aplicou alguma correção, rode `vostok review brief task <SPEC_ID> <TASK_ID> --rodada <N+1>`, com N a rodada que terminou (o roteiro mostra `- Rodada: N de M`). Com o roteiro, dispare o revisor de novo, com a mesma mensagem e a opção `--rodada`, e repita os itens 1 a 6. Com `Limite de M rodada(s) de revisão para task atingido.`, não há nova rodada: o que a última rodada apontou e não foi aplicado vai para o usuário na resposta. Com `Nenhum achado.`, a revisão termina.

### 10. Responder ao usuário

Responda com o template `completion`:

- **O que foi feito:** o caminho da tarefa, o número do ajuste e a [tabela de ajustes](#tabela-de-ajustes).
- Se houve ajuste manual no passo 3, informe o número dele.
- Acrescente a lista de inferências, se houver, com a letra e o que foi inferido.
- **Ensaio:** logo antes de "Revisão", as correções aplicadas pelo ensaio, uma por linha, ou "Nenhum achado", "Ensaio desligado", "Ensaio dispensado (ajuste leve)" ou "Ensaio dispensado (tarefa em execução)"; as correções do ensaio que mudam o escopo entram na pergunta da revisão, ou numa pergunta própria com a revisão desligada.
- **Revisão:** depois de "O que foi feito", as correções aplicadas pelo revisor, uma por linha, ou "Nenhum achado", "Revisão desligada" ou "Revisão dispensada (ajuste leve)"; e a pergunta das correções que mudam o escopo, se houver.
- **Pendências:** os ajustes que ficaram sem resposta. Se a tarefa voltou para `pending`, informe que precisa ser aprovada de novo; se estava em execução, informe que voltou para `in_progress`, sem nova aprovação. Se a tarefa ficou à espera de uma dependência, informe qual e que ela recomeça quando a dependência for concluída. Se o baseline foi recoletado, informe o motivo e onde ficou o anterior.
- **Próximos passos:** novos ajustes ou a aprovação da tarefa (skill `approve-task`).
- **Status das tarefas:** execute `vostok task status <SPEC_ID>` e cole a saída, sem alteração, na seção "Status das tarefas" ([agent/responses-07]).

Esta resposta encerra a persona da skill: o chat volta à persona Coordenador.

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. Formatos próprios desta skill:

### Tabela de ajustes

Uma linha por ajuste identificado no pedido, na ordem em que aparecem.

```markdown
| # | Ajuste pedido | O que foi feito |
|---|---|---|
| 1 | Resumo do pedido, com o alvo. | Subseções e itens alterados. |
```
