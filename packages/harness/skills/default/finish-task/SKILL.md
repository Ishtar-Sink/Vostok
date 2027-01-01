---
name: finish-task
description: "Finaliza uma tarefa em execução, em work/tasks/, só a pedido do usuário: executa os testes da Verificação, compara com o baseline para achar regressões, grava as evidências, confere os critérios de conclusão e marca a tarefa como done, e a spec como implemented na última tarefa. Bloqueia a tarefa depois do máximo de falhas ou numa regressão e a retoma com a decisão do usuário. Use quando o usuário pedir para finalizar, concluir, validar, testar ou revalidar uma tarefa em andamento, ou para retomar uma tarefa bloqueada. Vale também para a tarefa avulsa QT-NNN."
allowed-tools: Read Edit Write Glob Grep Bash
metadata:
  version: "1.8.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok task load, vostok memory search, vostok task resume, vostok task tests, vostok task regression, vostok task evidence, vostok task persist, vostok task finish, vostok task advance, vostok task wave advance, vostok task detail ready, vostok story list, vostok task status, vostok review personas, vostok review brief, vostok review record, vostok review decide, vostok build clean, vostok task oracle check, vostok task manual"
  templates: "templates/responses/question.md templates/responses/blocker.md templates/responses/completion.md"
---

# Finalizar tarefa

Comprova e conclui uma tarefa implementada, só a pedido do usuário: testes da "Verificação", comparação com o baseline, evidências e critérios de conclusão, parando para o usuário decidir sempre que ela ficar bloqueada.

## Persona

Esta skill atua como QA, carregada(s) no passo 1 pelo `vostok context load`. Ao terminar, inclusive numa parada, o chat volta à persona Coordenador; nenhum estado de persona ativa é gravado.

## Termos

- **Tarefa:** o arquivo `vostok/work/tasks/<SPEC_ID>/<TASK_ID>.md`, com status `in_progress`, `awaiting_review`, `executed`, `validating` ou `blocked`.
- **Tentativa:** uma execução de `vostok task tests` com falha. Ao atingir `max_attempts` (`config/tasks.yml`), a tarefa fica `blocked`.
- **Regressão:** um comando de "Baseline" com código de saída ou saída diferente do baseline coletado no início. Na tarefa com `flow: 2` no `estado.yml`, só bloqueia quando piora (passo 4).
- **Bloqueada:** tarefa com status `blocked`. Bloqueada por falha (testes ou regressão) só volta com `vostok task resume` ou com a recoleta do baseline, depois de uma decisão do usuário; bloqueada por dependência (`waiting_on`) volta a `approved` quando a dependência é concluída.
- **Espera de fechamento:** as tarefas de `closes_after` ("Fecha depois de" do plano), que precisam estar `done` antes de esta ser concluída.
- **Registro:** a seção "Registro de execução" da tarefa, com uma linha por etapa, escrita só pelos comandos.
- **Evidência:** item de "Evidências", gravado em `evidence/<TASK_ID>/<arquivo>`. A automática é a saída de um comando; a manual é um caso que o usuário testa e decide, com anexo opcional.
- **Critério de conclusão:** item de "Concluída quando", com a forma de comprová-lo. O agente marca `[x]` só depois de conferir a comprovação.
- **Espaço de build:** o bloco `## Espaço de build` que o `vostok task finish` imprime ao concluir a última tarefa de uma onda quando as pastas de build do checkout e das worktrees passam do limite (`build_space` em `config/tasks.yml`), com as pastas, o total e o comando sugerido.

## Regras

[finish-task-01]: Só os comandos gravam status, resultados, tentativas e o registro. Nunca os edite à mão.
[finish-task-02]: Tarefa bloqueada: **PARE** e responda com o template `blocker`. Não corrija, não retome e não valide de novo sem a decisão do usuário.
[finish-task-03]: Execute `vostok task resume` só com uma decisão do usuário dada numa mensagem dele, e registre essa decisão no comando. Aceite uma diferença de regressão (`--accept-regression`) só para os comandos que o usuário aceitou explicitamente, pelo número mostrado no bloqueio.
[finish-task-04]: Corrija falhas de testes no código da tarefa, nunca na "Verificação", no "Baseline" ou nos testes que comprovam a tarefa. Mudar o que comprova a tarefa é um ajuste (skill `adjust-task`), a pedido do usuário.
[finish-task-05]: Não faça commit nem stage ([agent/boundaries-01], [agent/boundaries-02]).
[finish-task-06]: Marque com `vostok task mark-criteria` um critério de conclusão só depois de conferir a comprovação dele. Nunca marque para destravar o `vostok task finish`.
[finish-task-07]: No caso manual, anexe só o que você mesmo coletou, com `vostok task manual <SPEC_ID> <TASK_ID> <EV-NN> --attach <arquivo> --from-agent`. Nunca marque um item pelo usuário, nem sob o aval, e nunca crie, mude nem remova um anexo dele ([agent/evidence-07]).
[finish-task-08]: Só finalize a pedido do usuário, uma tarefa por pedido, salvo no lote da skill `review-evidence`, que segue estes passos para cada tarefa aceita, e no pedido de finalizar uma onda inteira, tratado pelo `vostok task wave advance` (passo 2). Ao terminar a implementação, a skill `execute-task` não finaliza por conta própria. Sob o aval, a finalização da tarefa da própria spec segue a seção [Sob o aval](#sob-o-aval).
[finish-task-09]: Na tarefa com `oracle: 1`, o agente nunca julga a evidência ([agent/evidence-06]). Sob o aval com `evidence_review: coordenador`, o `vostok task evidence` grava sozinho, com a origem `oraculo`, o que o oráculo aprova, e o `--origem autonoma` só grava isso; o resto espera o usuário. Sem o aval, ou com `usuario`, o oráculo não grava aprovação: só reprova. Na tarefa sem a marca, vale o fluxo anterior: a conferência é do usuário. Sob o aval, vale `evidence_review` de `config/autonomy.yml`. Com `usuario`, só a evidência de tipo exigido em `evidence_review_kinds` de `config/tasks.yml` deixa a tarefa aguardando conferência; as demais não param a finalização, e o Coordenador segue com o que não depende dela. Com `coordenador`, ele confere e registra com `vostok task evidence <SPEC_ID> <TASK_ID> --reviewed <EV-NN> --origem autonoma`, que grava a origem `autonoma` e é aceita só sob o aval da própria spec e com `coordenador`, e com `vostok decision log`, com a fonte. Nos dois casos, `--reviewed` sem `--origem`, `--rejected --motivo` e `--undo --motivo` só com a decisão explícita do usuário no chat, para as tarefas que ele citou (RN-01); o que ele fez no painel já vale (DEC-006). Sem aval, também só os tipos de `evidence_review_kinds` esperam conferência. Na marcada sob o aval, o que a máquina não decide (vídeo, manual, print sem o texto da página, `Oráculo: humano`, evidência já recusada) espera o usuário com qualquer `evidence_review`, mesmo de tipo fora dessa lista. A evidência com `Testes:` vale pelo resultado dos testes.
[finish-task-10]: Execute `vostok task baseline <SPEC_ID> <TASK_ID> --recoletar --motivo "<decisão do usuário>"` só com a decisão explícita do usuário no chat, citando-a no motivo. Ofereça a recoleta como opção, nunca a rode por conta própria nem a use para esconder uma regressão.
[finish-task-11]: Nunca limpe pastas de build sem a escolha do usuário na pergunta do passo 8, nem sob o aval: a limpeza apaga artefatos de outros checkouts e é sempre decisão dele (RN-02).
[finish-task-12]: Tarefa avulsa (`QT-NNN`, pasta `vostok/work/tasks/QT-NNN/`): onde esta skill escreve `<SPEC_ID> <TASK_ID>` vai só o ID dela, como em `vostok task advance QT-NNN --pedido "<palavras do usuário>"`; os comandos `vostok review` pedem o ID duas vezes (`QT-NNN QT-NNN`). Não há onda, `wave advance`, `closes-after`, detalhamento das prontas nem `vostok task status`: informe o status da avulsa. Depois do `done`, o commit (skill `approve-commit`) e os documentos finais (skill `finalize-spec`) são pedidos do usuário; na condução sob o aval, o commit é do `vostok conduct run`.
[finish-task-13]: Tarefa nova só entra em spec já iniciada quando um critério da spec não fecha sem ela. Nesse caso, explique ao usuário qual critério não fecha e peça o aceite antes de `vostok plan extend <SPEC_ID> --delivery <IDs>`. O que não impede a entrega vai em `vostok task later add <SPEC_ID> "<título>" --motivo "<motivo>"` e é mostrado uma vez, no fim da spec. O pedido direto do usuário leva `--pedido "<palavras do usuário>"`.

## Sob o aval

Vale só com o aval da condução autônoma dado pelo usuário. As instruções ficam no bloco "# Sob o aval" que o `vostok context load --skill finish-task` imprime quando há aval ativo, com os itens numerados que as regras desta skill citam. Sem o aval, a skill segue como nas regras acima.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Identificar a tarefa
- [ ] 3. Executar os testes
- [ ] 4. Verificar regressões
- [ ] 5. Gravar as evidências
- [ ] 6. Persistir as evidências
- [ ] 7. Conferir os critérios de conclusão
- [ ] 8. Concluir
- [ ] 9. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill finish-task --persona qa
```

### 2. Identificar a tarefa

Procure a tarefa citada com Glob (`vostok/work/tasks/*/TASK-06.md`); sem citação, use a única com status `in_progress`, `awaiting_review`, `executed`, `validating` ou `blocked`; havendo mais de uma, pergunte qual com o template `question`.

Tarefa `blocked` com decisão do usuário nesta mensagem: aplique o que ele definiu (correção, ajuste ou aceite da diferença) e execute:

```bash
vostok task resume <SPEC_ID> <TASK_ID> "decisão do usuário, em uma linha"
```

Se o usuário aceitou uma diferença de regressão como esperada, informe os números dos comandos aceitos, os mesmos do bloqueio (`- [1] comando`):

```bash
vostok task resume <SPEC_ID> <TASK_ID> --accept-regression <N[,N...]> "decisão do usuário, em uma linha"
```

O aceite vale até o fim da tarefa enquanto o código de saída do comando for o aceito, mesmo que a saída mude de novo; se o código mudar, ou se outro comando divergir, a regressão bloqueia de novo. O aceite mantém os resultados dos testes e das evidências: depois do `vostok task resume … --accept-regression N`, basta executar `vostok task regression` e, com ela aprovada, `vostok task finish`. A retomada sem aceite zera tudo e recomeça por `vostok task tests`.

Tarefa `blocked` sem decisão: **PARE** e responda com o template `blocker`, com as falhas do registro e de `evidence/<TASK_ID>/validation/`.

Tarefa pronta para finalizar (`executed`, `validating` ou `awaiting_review`, ou `in_progress` com evidência recusada): execute, no lugar dos passos 3 a 8 um a um:

```bash
vostok task advance <SPEC_ID> <TASK_ID> --pedido "<palavras do usuário>"
```

O comando roda os testes, a regressão, as evidências e a persistência, marca os critérios que têm `Prova:` e conclui com o `vostok task finish`, e para na primeira etapa que precisa do agente ou do usuário, com as linhas `Parar:` e `Próximo:`. Os códigos de saída são 0 (terminou), 1 (recusa ou erro), 3 (trabalho do agente) e 4 (decisão do usuário). Siga a linha `Próximo:` que o comando imprime e rode o `vostok task advance` de novo depois de cada parada. Os passos 3 a 8 abaixo dizem o que fazer em cada parada, com os mesmos comandos e as mesmas regras: a parada por documentos pede o enriquecimento do passo 7, a da revisão da diff pede o passo 8, e a decisão do usuário vira pergunta com o template `question` (ou `blocker`, se a tarefa ficou bloqueada).

Pedido de finalizar uma onda ("finaliza a onda 2"): execute

```bash
vostok task wave advance <SPEC_ID> <N> --pedido "<palavras do usuário>"
```

O comando finaliza num só pedido as tarefas prontas da onda, na ordem de `depends_on`, `closes_after` e ID, segue com as demais quando uma para e termina com a tabela por tarefa e a lista `Decisões do usuário`. Siga a linha `Próximo:` que o comando imprime; com a onda concluída, ela aponta `vostok task commit propose <SPEC_ID> --onda <N>`, da skill `approve-commit`, que só roda com o pedido de commit do usuário ([finish-task-05]). Na condução sob o aval, quem commita é o `vostok conduct run`.

### 3. Executar os testes

Execute:

```bash
vostok task tests <SPEC_ID> <TASK_ID>
```

O `vostok task tests` executa o bloco `bash` de "Verificação" a partir da raiz do projeto e para no primeiro comando com falha. Se o comando recusar por tarefa sem baseline, ele mostra `vostok task baseline <SPEC_ID> <TASK_ID>`; isso só ocorre em tarefa iniciada antes da correção que coleta o baseline no `start`. Rode o comando mostrado; se ele recusar porque um caminho `criar` de "Mudar" já existe, **PARE** e responda com o template `blocker`. Se os testes falharem:

O `tests` reaproveita a última rodada que passou (do `check` ou do `tests`) quando a impressão bate, grava `passed` e registra "testes reaproveitados da rodada de <horário>"; `vostok task tests <SPEC_ID> <TASK_ID> --forcar` roda a Verificação mesmo assim. Um arquivo lido pela Verificação fora de "Mudar" não invalida a rodada no modo `mudar`, e `verification_reuse: arvore` cobre esse caso. A regressão roda sempre. Na resposta, a Verificação diz se os testes rodaram ou foram reaproveitados, com o horário da rodada.

1. Busque o erro na memória (`vostok memory search issue <trecho estável da mensagem>`), conforme [agent/anti-loop-01].
2. Corrija o código e execute `vostok task tests` de novo.
3. Se não houver o que corrigir no código da tarefa (a falha depende do ambiente ou da própria "Verificação"), execute `vostok task tests` de novo mesmo assim, até o comando bloquear a tarefa. Não pare antes: só uma tarefa bloqueada recebe a decisão do usuário pelo `vostok task resume`.
4. Se o comando bloquear a tarefa, **PARE** e responda com o template `blocker`, com as falhas, as tentativas e o comando que falhou (linha "comando com falha" da saída).

### 4. Verificar regressões

Execute:

```bash
vostok task regression <SPEC_ID> <TASK_ID>
```

O `vostok task regression` executa de novo os comandos de "Baseline" e compara com o baseline, sem as linhas que contêm algum trecho de `regression_ignore` em `vostok/config/tasks.yml` (hora, duração), dos dois lados. Não bloqueiam: linhas novas com o mesmo código de saída (acréscimo), salvo as que contêm um texto de `regression_alert`, e os comandos marcados com `(muda): motivo`, cuja diferença aparece como mudança esperada com o motivo. Se houver outra diferença, a tarefa fica bloqueada: **PARE** e responda com o template `blocker`, com os comandos numerados e as diferenças (o diff completo fica em `evidence/<TASK_ID>/validation/regression/NN.diff`). As opções incluem corrigir a regressão e aceitar a diferença como esperada, citando os números dos comandos aceitos (passo 2).

Na tarefa com `flow: 2` no `estado.yml`, a regressão só bloqueia quando piora: um comando que terminava com 0 passa a terminar com outro código, ou um teste que passava falha ou some. As demais diferenças vão para o `registro.md`, sem parar.

Recoleta do baseline ([finish-task-10]): quando a diferença vem de uma mudança legítima fora desta tarefa, inclua a recoleta nas opções do `blocker`. Numa tarefa recomeçada (linha `recomeço` no registro) cuja regressão vem da mudança da tarefa de que ela dependia, sempre ofereça a recoleta. Com a decisão do usuário, execute `vostok task baseline <SPEC_ID> <TASK_ID> --recoletar --motivo "<decisão do usuário>"`: o baseline anterior fica em `evidencias/baseline-anterior-N/`, o motivo vai para o registro (linha `recoleta`), `regression_result` e `attempts` são zerados e a tarefa `blocked` volta a `validating`. Depois, execute `vostok task regression` de novo.

### 5. Gravar as evidências

Execute:

```bash
vostok task evidence <SPEC_ID> <TASK_ID>
```

O comando grava a saída de cada evidência automática e confere as manuais:

Na tarefa com `oracle: 1`, ele roda o oráculo de cada evidência e sai com 1 na reprovada, com o texto que faltou ou apareceu: corrija a entrega e gere de novo; a mesma saída reprovada conta uma tentativa só. Prova escrita errada, inclusive o comando, não se corrige na entrega: sem o aval, **PARE** e leve o ajuste ao usuário com o template `blocker`; sob o aval, siga a `adjust-task`, em que a [adjust-task-19] pede a resposta dele para afrouxar ([agent/evidence-04]). `vostok task oracle check <SPEC_ID> <TASK_ID>` refaz só a comparação (0 aprovadas, 3 reprovada, 4 só faltam as do usuário). Definição mudada depois da aprovação: registre o ajuste (skill `adjust-task`). Sem a marca, o texto ausente só gera aviso.

Evidência com conferência válida, feita depois do último ajuste ou retomada, é mantida e não é gerada de novo (SPEC-046). Depois de um ajuste ou de uma retomada, a evidência é gerada de novo e a conferência continua valendo se o conteúdo for igual: nos logs, o hash ignora o cabeçalho de data e commit e as linhas de `regression_ignore`; prints e vídeos só mantêm a conferência com bytes iguais. A saída lista `Conferências mantidas (hash igual): …; a conferir de novo (mudou): …`, e só as que mudaram pedem conferência. A saída já considera as conferências, recusas e retiradas feitas pelo usuário no painel, gravadas no `conferencias.md` com a origem `painel` (DEC-006): só as evidências que ela lista pedem conferência (RF-23).


- Evidência automática com erro: corrija a causa no código da tarefa e execute `vostok task evidence` de novo. Se o erro estiver no próprio comando da evidência, **PARE** e responda com o template `blocker`: mudar a evidência é um ajuste (skill `adjust-task`).
- Caso manual sem resultado ou bloqueado: **PARE** e peça o teste ao usuário, com o template `question`, pelos passos de [execute-task/references/teste-manual.md](../execute-task/references/teste-manual.md). Grave a resposta com `--reviewed`, `--rejected` ou, se ele não conseguiu testar, `--blocked <EV-NN> --motivo "<palavras do usuário>"`; sob o aval, o `--reviewed` leva `--version <hash>`. Com o aceite, execute `vostok task evidence` de novo; o caso aceito sem anexo vale. O bloqueado espera o usuário, sem correção no código.
- Evidências sem conferência válida listadas na saída: pergunte com o template `question`, numa única pergunta com as de todas as tarefas finalizadas no mesmo pedido, com um bloco por tarefa (`TASK-NN — título`), só por essas evidências (as já conferidas na execução ficam fora), com cada evidência citada pelo ID e pelo título (o subitem `Título`; sem ele, o arquivo) e o que olhar nela (o subitem `Trecho`), sem anexar nem colar o arquivo: o usuário confere no painel, pela tarefa e pelo ID. Se ele responder que conferiu no painel, rode `vostok task evidence <SPEC_ID> <TASK_ID>` de novo antes de registrar qualquer coisa e pergunte só pelas que a saída ainda lista; nunca registre `--reviewed` ou `--rejected` numa evidência que o painel já conferiu ou recusou. Recusa feita no painel devolve a tarefa para `in_progress`: **PARE** a finalização e informe a recusa com o motivo do `conferencias.md`, como na rejeição pelo chat. Aval que cita a tarefa ("TASK-04 ok") é registrado sem nova pergunta (CB-07); aval genérico ("pode marcar", "o restante ok", "tudo certo") é confirmado com o template `question`, listando os IDs pendentes de cada tarefa, antes de registrar. Com o aceite dele, execute `vostok task evidence <SPEC_ID> <TASK_ID> --reviewed <EV-NN> --motivo "<palavras do usuário>"` (o `--motivo` é opcional), com o `--version` do comando sugerido: sob o aval, o aceite só vale para a versão mostrada, e se a recusa trouxer outra, mostre as evidências de novo; o `--reviewed` só registra a conferência, sem gerar nenhuma evidência de novo, e na última conferência grava o resultado das evidências; com a rejeição, `vostok task evidence <SPEC_ID> <TASK_ID> --rejected <EV-NN> --motivo "<motivo do usuário>"` (o arquivo também é aceito), que devolve a tarefa para `in_progress` sem bloquear e sem contar tentativa, com as recusas acumuladas na tarefa: **PARE** a finalização, informe as recusas com o motivo de cada uma e siga só com o pedido do usuário para corrigir (skill `execute-task`); o `vostok task finish` recusa enquanto houver recusa sem nova geração. Conferência ou recusa registrada por engano, a pedido do usuário: `vostok task evidence <SPEC_ID> <TASK_ID> --undo <EV-NN> --motivo "<palavras do usuário>"`, que retira só aquela, sem ajuste nem retomada, e grava `conferência retirada` no registro; a evidência volta à pergunta de conferência.
- Evidência com a mesma saída do baseline: o comando grava e avisa. Ela não comprova a mudança da tarefa; siga para o passo seguinte e cite o aviso em "Pendências" da resposta, sugerindo ajustar a evidência com a skill `adjust-task`.

### 6. Persistir as evidências

Só quando `persist_dir` estiver preenchido em `vostok/config/tasks.yml`; vazio, pule para o passo 7. Execute:

```bash
vostok task persist <SPEC_ID> <TASK_ID>
```

O comando copia as evidências, `baseline/` e `validation/` para a pasta do projeto, troca caminhos pessoais por `~` e gera o guia (`persist_readme`, por padrão `README.md`). Os arquivos em `vostok/work/` não mudam.

- **Dado sensível** (segredo, IP, e-mail ou CPF): o comando recusa e lista arquivo, linha e tipo, sem copiar nada. **PARE** e mostre os achados ao usuário, sem repetir os valores encontrados, com o template `question`: para cada arquivo, redigir, excluir ou aceitar. Com a decisão, execute de novo com `--redact <arquivo>`, `--exclude <arquivo>` ou `--accept <arquivo>`. O texto e os anexos de um caso manual seguem a mesma regra, pelo caminho listado. Nunca decida por ele.
- **Binários sem revisão:** abra cada imagem e confira se há dado sensível; para vídeos e outros binários que não consegue abrir, peça ao usuário que confira. Execute de novo com `--reviewed <arquivo>=agente` ou `--reviewed <arquivo>=usuário`, repetindo as decisões sobre dado sensível. Achou dado sensível numa imagem: **PARE** e pergunte, como acima.
- **Campos a preencher no guia:** em cada entrada, troque a variável de "Trecho que prova" pelo trecho real do arquivo que comprova o resultado, e preencha os campos que a tarefa não trazia (`Prova`, `O que procurar`, `Sinal de falha`). Não edite os demais campos: rode o comando de novo se algo mudar; ele mantém os trechos já preenchidos.

O `vostok task finish` recusa a conclusão enquanto faltar o guia, uma entrada ou um campo.

### 7. Conferir os critérios de conclusão

Para cada critério de "Concluída quando" (`criterios.md` na tarefa em pasta), faça a comprovação descrita em "Como comprovar". Marque só os comprovados com `vostok task mark-criteria <SPEC_ID> <TASK_ID> <N...>`, pelo número do critério, sem editar o arquivo. Um critério que depende de algo que esta execução não alcança (por exemplo, um cenário de outra tarefa) fica sem marcar: **PARE** e responda com o template `blocker`, citando o critério.

Espera de outra tarefa (`vostok task closes-after`): quando uma evidência ou um critério desta tarefa só se comprova depois de outra tarefa (por exemplo, o print de uma tela com um dado que só outra tarefa entrega, como no DT-018), não é falha desta tarefa: não marque o critério nem mude a evidência. No `blocker`, cite o critério ou a evidência e a tarefa que o entrega, e ofereça acrescentá-la à espera de fechamento. Com a decisão do usuário, execute `vostok task closes-after add <SPEC_ID> <TASK_ID> <TAREFA> --motivo "<motivo>"`, com a decisão dele no motivo: a linha `ajuste` vai para o registro, as conferências de evidência com saída igual continuam valendo e o `vostok task finish` recusa com a espera de fechamento até a tarefa citada estar `done`. Quando a espera deixar de ser necessária, com a decisão do usuário, execute `vostok task closes-after remove <SPEC_ID> <TASK_ID> <TAREFA> --motivo "<motivo>"`.

**Texto de entrega:** na tarefa com `flow: 2` no `estado.yml`, não há enriquecimento. Se faltar o `entrega.md`, execute `vostok task describe <SPEC_ID> <TASK_ID>` e escreva-o sem subagente e sem reescrever `executivo.md` nem `tecnico.md`, a partir do código pronto e das evidências, com as seções `## O que foi executado`, `## Problemas encontrados` e `## Como interpretar as evidências`. Em tarefa com subtarefas, "O que foi executado" parte das frases de entrega das subtarefas (`vostok task subtask show <SPEC_ID> <TASK_ID> --json`, campo `entrega`).

**Documentos da tarefa (em pasta, sem `flow: 2`):** depois das evidências e dos critérios, `executivo.md` e `tecnico.md` são enriquecidos com o que foi feito. Execute `vostok task describe <SPEC_ID> <TASK_ID>` e dispare um subagente de perfil `mecanica` (o mais simples de `vostok/config/models.yml`) com essa saída e os dois documentos como contexto: ele mantém o que o planejamento escreveu, corrige o que mudou e acrescenta o que foi feito, pedindo o executivo (para quem não é técnico: o que mudou e o valor) e o técnico (para quem mantém o código: o que foi feito, como, decisões e pontos de atenção), na **Forma do técnico** da skill `approve-plan`, sem passos encadeados por ponto e vírgula. Confira o texto contra o `describe` antes de seguir. Sem subagente disponível, enriqueça os dois na própria sessão a partir do mesmo `describe`. No formato antigo, pule este bloco.

**Mensagem de commit:** com o aval da condução até `done` na tarefa, ou até `implemented` ou além na spec e no projeto, grave a mensagem de cada tarefa em pasta junto com os documentos dela, com e sem `flow: 2`, antes do `vostok conduct run`:

```bash
vostok task commit message <SPEC_ID> <TASK_ID> <<'MSG'
tipo(escopo): resumo no formato das regras do projeto
MSG
```

A primeira linha é o título do commit; linhas finais `Chave: valor`, como `Co-Authored-By`, só quando o projeto ou o usuário pedirem. A CLI nunca inventa a mensagem: sem ela, o `vostok conduct run` para e lista a tarefa. Na tarefa avulsa, passe só o ID dela. Tarefa em arquivo único não guarda mensagem.

### 8. Concluir

Na tarefa com `flow: 2` no `estado.yml`, a diff passa pelo `revisor` antes das evidências. O achado `bloqueia` que não muda o escopo, corrija sem perguntar e registre com `vostok review decide diff <SPEC_ID> <TASK_ID> --persona revisor <N> corrigir`, sem `--motivo`. O que muda o escopo ou sobra na última rodada vai ao usuário numa pergunta só.

Revisão especialista da diff (`before_done`): antes do `vostok task finish`, execute `vostok review personas <SPEC_ID> <TASK_ID>` e, para cada persona de `diff_reviewers` com o momento `before_done`, siga os itens 1 a 4 da revisão `after_check` da skill `execute-task` (passo 6): `vostok review brief diff`, o subagente `vostok-<nome>`, `vostok review record diff` e a pergunta única pelos achados `bloqueia`, com `vostok review decide diff <SPEC_ID> <TASK_ID> --persona <nome> <N> <decisão> --motivo "<palavras do usuário>"`. Sem persona com `before_done`, siga para o `vostok task finish`. Com `corrigir`, **PARE** a finalização e informe o achado: a correção segue pela skill `execute-task`, a pedido do usuário. O `vostok task finish` recusa a tarefa com achado `bloqueia` sem decisão de persona com `bloqueia: true`. Os achados `recomenda` e `observa` vão para as Pendências da resposta.

Execute:

```bash
vostok task finish <SPEC_ID> <TASK_ID>
```

O comando exige testes, regressão e evidências `passed`, todos os critérios marcados e o `entrega.md` com as três seções (sem `flow: 2`, `executivo.md` e `tecnico.md` enriquecidos), grava `done` e, se esta for a última tarefa da spec, muda a spec para `implemented`. O comando recusa documento no template e documento igual ao do início da tarefa (`não foi enriquecido desde o início`). Se ele recusar, nada é alterado e a mensagem lista os impedimentos nesta ordem, cada um com o próximo comando: testes, regressão, evidências, recusas, critérios, persistência, documentos e espera de fechamento (`a tarefa <TASK_ID> não pode ser concluída; nada foi alterado. Resolva nesta ordem:`). Resolva o primeiro da lista com o comando indicado, siga pelos seguintes e execute o `vostok task finish` de novo.

Espera de fechamento (`espera de fechamento: TASK-NN não está done`): a tarefa só fecha depois das tarefas de `closes_after`. Não é falha desta tarefa: não corrija nem retome; **PARE** e responda com o template `blocker`, citando as tarefas esperadas e informando que a tarefa segue como está e é concluída num novo pedido, depois delas.

Ao concluir, o comando devolve a `approved` as tarefas que só esperavam por esta (linha `desbloqueio` no registro delas); cite-as na resposta: elas recomeçam pela skill `execute-task`, sem coletar o baseline de novo.

**Detalhar as prontas:** depois de o `vostok task finish` gravar `done`, execute `vostok task detail ready <SPEC_ID>`. Com tarefas em "Prontas para detalhar", detalhe-as na mesma resposta, sem novo pedido, pelo caminho "detalhar" da skill `adjust-task`: brief, escrita, `vostok task detail record` (que valida e recusa com a lista de problemas, sem validação separada antes), ensaio e revisor só nelas. Com `Nenhuma tarefa pronta para detalhar.`, siga. Detalhar não finaliza nem aprova outra tarefa ([finish-task-08]).

**História pronta:** numa spec com histórias, execute `vostok story list <SPEC_ID>` depois do `done`. Com uma história `pronta para o aceite`, avise o usuário na resposta e siga a skill `accept-story`, que mostra a história e pergunta: concluir a última tarefa não aceita a história.

Espaço de build:

- Com o bloco `## Espaço de build` na saída do `vostok task finish`, pergunte onde limpar com o template `question`, depois de concluir a tarefa e antes da resposta do passo 9, com as opções nesta ordem: "Maiores primeiro (Recomendado)", que roda `vostok build clean --maiores` (da maior para a menor até ficar abaixo do limite, pulando as worktrees com tarefa em execução); "Todas", que roda `vostok build clean --todas`; "Só este checkout", que roda `vostok build clean --atual`; e "Não limpar", que segue sem limpeza.
- Rode só o comando da opção escolhida. Com "Não limpar", não rode nada: o aviso volta no fim da próxima onda (FA-02).
- O `vostok build clean` imprime o espaço liberado por pasta e no total; com código 1, cite as pastas com `Falhou:` nas Pendências, sem tentar de novo por conta própria.
- Sob o aval, a pergunta continua: a escolha de onde limpar não é uma decisão do Coordenador ([finish-task-11]).
- O bloco também sugere uma regra do projeto (skill `adjust-rules`) para quem não quiser a limpeza: com uma regra do projeto carregada que diga outra coisa sobre o espaço de build, siga a regra e cite-a na resposta.

### 9. Responder ao usuário

Responda com o template `completion`:

- **O que foi feito:** o status da tarefa (e o da spec, se mudou), as linhas do registro desta execução e os caminhos das evidências em `evidence/<TASK_ID>/`. Com o bloco do espaço de build, a opção escolhida e o espaço liberado no total, ou "Não limpar".
- **Tarefas detalhadas:** as tarefas detalhadas depois do `done`, que seguem para a aprovação (skill `approve-task`), ou "Nenhuma tarefa pronta para detalhar".
- **História pronta:** a história que espera o aceite do usuário, quando houver, em "Preciso de você".
- **Verificação:** os comandos executados e o resultado de cada etapa.
- **Status das tarefas:** execute `vostok task status <SPEC_ID>` e cole a saída, sem alteração, na seção "Status das tarefas" ([agent/responses-07]).

Esta resposta encerra a persona da skill: o chat volta à persona Coordenador.
