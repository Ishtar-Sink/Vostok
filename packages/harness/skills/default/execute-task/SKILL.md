---
name: execute-task
description: "Executa uma tarefa aprovada de uma especificação (spec), em work/tasks/: confere se ela pode começar, coleta o baseline antes de qualquer mudança, implementa os testes pedidos em Verificação e depois o código, seguindo os passos, sem commit nem stage, e termina com a tarefa em execução, pronta para ser finalizada. Uma tarefa ou uma onda por pedido; o Coordenador executa na própria sessão a onda de uma tarefa e as tarefas em sequência, e dispara um subagente por tarefa só para as que rodam em paralelo. Use quando o usuário pedir para executar, implementar, fazer ou começar uma tarefa ou uma onda, citar um ID como TASK-03 para execução ou pedir para executar a onda N. Vale também para a tarefa avulsa QT-NNN."
allowed-tools: Read Edit Write Glob Grep Bash
metadata:
  version: "1.8.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok task status, vostok task wave show, vostok task wave close, vostok task accept-path, vostok task detail ready, vostok task load, vostok task start, vostok task reuse candidates, vostok task reuse apply, vostok task brief, vostok task check, vostok commit check, vostok review personas, vostok review brief, vostok review record, vostok review decide, vostok task oracle check, vostok task evidence, vostok task manual"
  templates: "templates/responses/question.md templates/responses/blocker.md templates/responses/completion.md"
---

# Executar tarefa

Leva uma tarefa aprovada, ou as tarefas de uma onda, de `approved` a `in_progress`, coleta o estado anterior (baseline) e implementa cada tarefa, deixando-as `executed`, prontas para serem finalizadas pela skill `finish-task`. O Coordenador faz o máximo possível: executa na própria sessão a onda de uma tarefa e as tarefas que mudam os mesmos arquivos, e só dispara subagentes, com a persona e o modelo do perfil de cada tarefa, para as tarefas que rodam em paralelo.

## Persona

Esta skill atua como Desenvolvedor, mais as personas de `load_personas` (em `config/reviews.yml`) aplicáveis a cada tarefa, como o UI/UX Designer nas tarefas com interface, carregada(s) no passo 1 pelo `vostok context load`. O chat segue como Coordenador, que escolhe o modelo, executa as tarefas que não vão para subagente, dispara os subagentes e consolida a resposta; cada tarefa recebe a persona pelo `vostok task brief`, na própria sessão ou no [pedido ao subagente](#pedido-ao-subagente). Ao terminar, inclusive numa parada, o chat volta à persona Coordenador; nenhum estado de persona ativa é gravado.

## Termos

- **Tarefa:** o arquivo `vostok/work/tasks/<SPEC_ID>/<TASK_ID>.md`.
- **Executável:** tarefa com status `approved` e todas as dependências (`depends_on`) com status `done`, inclusive a que voltou de um bloqueio por dependência e já tem baseline: o `start` a recomeça.
- **À espera:** tarefa `blocked` com `waiting_on`, à espera de uma dependência acrescentada em execução; aparece na espera de dependência do `vostok task status` e não é executável.
- **Baseline:** a saída e o código de saída dos comandos de "Baseline", gravados antes de qualquer mudança em `<TASK_ID>/evidencias/baseline/` (no formato antigo, `evidence/<TASK_ID>/baseline/`). A `finish-task` os executa de novo e compara, para achar regressões.
- **Registro:** o `registro.md` da tarefa em pasta (no formato antigo, a seção "Registro de execução"), com uma linha por etapa, escrito só pelos comandos. `estado.yml`, `registro.md` e `README.md` nunca são editados à mão.
- **Onda:** as tarefas da spec com o mesmo `wave`, mostrado pelo `vostok task status`; podem rodar em paralelo.
- **Perfil e modelo:** o bloco "Modelo" do `vostok task load`: perfil, descrição e apelido de reserva da ferramenta em uso.
- **Na fila:** tarefa `queued`, iniciada com `vostok task start --fila` para um subagente da onda, com o baseline coletado, à espera de começar; só o `vostok task begin` a põe em `in_progress`.
- **Aguardando conferência:** tarefa `awaiting_review`, com evidência a conferir pelo usuário; com tudo conferido, fica `executed`.
- **Arquivos em comum:** caminhos que aparecem em "Mudar" de mais de uma tarefa da onda.

## Regras

[execute-task-01]: Uma tarefa ou uma onda por pedido. Ao terminar, não comece outra sem um novo pedido do usuário. Sob o aval, a próxima onda da mesma spec segue a seção [Sob o aval](#sob-o-aval); de outra spec, nunca.
[execute-task-02]: Só execute tarefas que o `vostok task start` aceitar. Não contorne uma recusa mudando o status, o hash ou as dependências. Tarefa à espera de dependência não é executada: avise o usuário de qual tarefa ela espera. Ao descobrir sozinho que uma tarefa espera outra, avise o usuário e não rode `vostok task depends`; a mudança de dependência em execução é feita só a pedido dele, pela skill `adjust-task`. Tarefa `in_progress` com recusa do usuário no `conferencias.md` não passa pelo `vostok task start`: siga o `vostok task brief` e o passo 7.
[execute-task-03]: Colete o baseline antes de mudar qualquer arquivo do projeto.
[execute-task-04]: Siga "Mudar" e "Passos" da tarefa. Não amplie o escopo: o que for necessário e não estiver na tarefa vira pergunta ao usuário. O arquivo fora de "Mudar" que o `vostok task check` avisa só é aceito com o ok do usuário: `vostok task accept-path <SPEC_ID> <TASK_ID> <CAMINHO> --motivo "<palavras do usuário>"`.
[execute-task-05]: Não faça commit nem stage ([agent/boundaries-01], [agent/boundaries-02]).
[execute-task-06]: Nunca edite o front-matter, o "Registro de execução" nem o "Histórico de ajustes" da tarefa. Só os comandos os alteram.
[execute-task-07]: Esta skill não valida nem conclui a tarefa e não chama a `finish-task` (RN-03). A única exceção é do Coordenador: com todas as tarefas da onda terminadas, ele roda `vostok task wave close <SPEC_ID> <N>` (passo 6), que roda o `vostok task check` de cada tarefa e o `vostok task evidence <SPEC_ID> <TASK_ID> --antecipada`, que gera as evidências, sem mudar os resultados, e deixa a tarefa `executed`. O `--antecipada` reaproveita a rodada gravada pelo `vostok task check` que passou, sem rodar de novo os comandos rotulados, quando a Verificação, o Baseline e os arquivos de "Mudar" não mudaram (`verification_reuse` em `config/tasks.yml`). O subagente nunca roda `vostok task evidence`. A finalização é um pedido separado do usuário.
[execute-task-08]: O chat segue como Coordenador: ele escolhe o modelo, executa as tarefas que ficam na própria sessão, dispara os subagentes das paralelas e consolida a resposta. Cada tarefa segue a persona do `vostok task brief` (persona Coordenador, RF-25).
[execute-task-09]: O modelo vem do perfil da tarefa, nunca do usuário (RN-03): o Coordenador escolhe, entre os modelos que a ferramenta oferece, o que atende à descrição do perfil; se a ferramenta não deixa listar ou escolher, usa o apelido de reserva; com "modelo da sessão", segue com o modelo da sessão. O modelo usado vai no `vostok task start --model`.
[execute-task-10]: Tarefas da onda com arquivos em comum rodam em sequência, na ordem dos IDs, na própria sessão, e o usuário é avisado (RF-16, FA-02). As demais, quando são 2 ou mais, rodam em paralelo em subagentes, com no máximo o valor de `max_subagents` (linha `Subagentes ao mesmo tempo` do `vostok task status`) ao mesmo tempo; as excedentes esperam uma vaga.
[execute-task-11]: Sem subagentes ou sem escolha de modelo na ferramenta, as tarefas rodam uma por vez na própria sessão, com o modelo da sessão (FA-01).
[execute-task-12]: O Coordenador faz o máximo possível: a onda com uma tarefa e as tarefas em sequência são executadas na própria sessão, seguindo o `vostok task brief` de cada uma; subagente só existe para paralelismo real (RN-01). Sob o aval, a onda de uma tarefa pode ir para um subagente, para preservar o contexto do Coordenador.
[execute-task-13]: Na tarefa com `oracle: 1`, o Coordenador nunca julga a evidência ([agent/evidence-06]): sob o aval com `evidence_review: coordenador`, a CLI grava o que o oráculo aprova, com a origem `oraculo`, e o que ela não decide espera o usuário. Na tarefa sem a marca (sem `oracle: 1`), vale o fluxo anterior: a conferência é do usuário. Sob o aval, vale `evidence_review` de `config/autonomy.yml`. Com `usuario`, só a evidência de tipo exigido em `evidence_review_kinds` de `config/tasks.yml` deixa a tarefa aguardando conferência; as demais não param a finalização, e o Coordenador segue com o que não depende dela. Com `coordenador`, ele confere e registra com `vostok task evidence <SPEC_ID> <TASK_ID> --reviewed <EV-NN> --origem autonoma`, que grava a origem `autonoma` e é aceita só sob o aval da própria spec e com `coordenador`, e com `vostok decision log`, com a fonte. Nos dois casos, `--reviewed` sem `--origem`, `--rejected --motivo` e `--undo --motivo` só com a decisão explícita do usuário no chat, para as tarefas que ele citou; o que ele fez no painel já vale (DEC-006). Sem aval, também só os tipos de `evidence_review_kinds` esperam conferência. Na marcada sob o aval, o que a máquina não decide (vídeo, manual, print sem o texto da página, `Oráculo: humano`, evidência já recusada) espera o usuário com qualquer `evidence_review`, mesmo de tipo fora dessa lista.
[execute-task-14]: O baseline de imagem ou vídeo vindo de outra tarefa ou spec só é copiado com a decisão explícita do usuário no chat: o Coordenador lista as candidatas, explica por que fazem sentido e as opções, e roda `vostok task reuse apply` só nas aceitas, com as palavras dele no `--motivo`. Nunca aplique uma candidata por conta própria.
[execute-task-15]: Tarefa avulsa (`QT-NNN`): é uma tarefa só, sem spec, plano, onda, dependências nem candidatas de baseline, executada na própria sessão. Não use `vostok task status`, `vostok task wave show`, `vostok task wave close` nem `vostok task reuse`. A ordem é `vostok task load QT-NNN` (modelo), `vostok task start QT-NNN --model <MODELO>`, `vostok task brief QT-NNN`, implementar, `vostok task check QT-NNN` e `vostok task evidence QT-NNN --antecipada`; a conferência do passo 7 usa `--reviewed`, `--rejected` e `--blocked` com o mesmo `QT-NNN`, o teste manual usa `vostok task manual QT-NNN`, e as frases ficam em `vostok/work/tasks/QT-NNN/frases.json`. Os comandos `vostok review` pedem o ID duas vezes: `vostok review personas QT-NNN QT-NNN` e, na revisão da diff, `vostok review brief diff QT-NNN QT-NNN --persona <nome>`, com `record` e `decide` do mesmo jeito.
[execute-task-16]: Tarefa nova só entra em spec já iniciada quando um critério da spec não fecha sem ela. Nesse caso, explique ao usuário qual critério não fecha e peça o aceite antes de `vostok plan extend <SPEC_ID> --delivery <IDs>`. O que não impede a entrega vai em `vostok task later add <SPEC_ID> "<título>" --motivo "<motivo>"` e é mostrado uma vez, no fim da spec. O pedido direto do usuário leva `--pedido "<palavras do usuário>"`.

## Sob o aval

Vale só com o aval da condução autônoma dado pelo usuário. As instruções ficam no bloco "# Sob o aval" que o `vostok context load --skill execute-task` imprime quando há aval ativo, com os itens numerados que as regras desta skill citam. Sem o aval, a skill segue como nas regras acima.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Identificar a tarefa ou a onda
- [ ] 3. Escolher o modelo
- [ ] 4. Conferir os arquivos em comum
- [ ] 5. Disparar os subagentes
- [ ] 6. Consolidar
- [ ] 7. Gerar as evidências e pedir a conferência
- [ ] 8. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill execute-task --persona desenvolvedor
```

### 2. Identificar a tarefa ou a onda

As tarefas ficam em `vostok/work/tasks/<SPEC_ID>/`, e os IDs são numerados dentro de cada spec. Com tarefa citada, procure-a com Glob (`vostok/work/tasks/*/TASK-05.md`); ela é tratada como uma onda de uma tarefa:

- Tarefa citada que existe numa única spec: use essa.
- Tarefa citada que existe em mais de uma spec: **PARE** e pergunte de qual, com o template `question`.
- Sem citação ("executa a próxima"): leia o front-matter das tarefas e liste as executáveis. Uma só: use essa. Mais de uma: **PARE** e pergunte qual, com o template `question`, usando a [lista de tarefas executáveis](#lista-de-tarefas-executáveis). Nenhuma: informe as tarefas aprovadas com dependências pendentes e as pendentes de aprovação, e encerre.

Com onda citada ("executa a onda 2 da SPEC-014") ou "a próxima onda", execute:

```bash
vostok task wave show <SPEC_ID> [N]
```

Sem N, o comando usa a onda de menor número ainda sem todas as tarefas `done`. A saída traz as tarefas executáveis, as de fora com o motivo, a tabela `Grupos em sequência` e os comandos `vostok task start` exatos. As tarefas a executar são as da tabela de executáveis; as de fora são listadas na resposta. A tarefa a detalhar (`pending` com variáveis `#{...}`, nas listas do `vostok task detail ready <SPEC_ID>`) nunca é executada: fica fora da onda, com o motivo `a detalhar` e o próximo passo, detalhar pela skill `adjust-task` (caminho "detalhar"). Onda só com tarefas a detalhar: **PARE** sem executar nada e responda listando as tarefas e o próximo passo. Nenhuma executável: **PARE** e informe, com o `Parar:` e o `Próximo:` do `wave show`.

### 3. Escolher o modelo

A coluna `Modelo` do `wave show` traz o modelo do perfil de cada tarefa a executar. Para escolher entre os modelos que a ferramenta oferece, execute `vostok task load <SPEC_ID> <TASK_ID>` e leia o bloco "Modelo". Siga, para a ferramenta de "Ferramenta", o que `docs/estudos/multiagentes.md` registra em "Escolha do modelo pelo Coordenador":

- A ferramenta lista os modelos: escolha o que atende à "Descrição" do perfil.
- Não lista nem deixa escolher: use o "Apelido de reserva".
- "Modelo da sessão": use o modelo da sessão.

Anote o nome do modelo escolhido: com o modelo da sessão, o nome dele, se o agente o conhece, ou o texto `modelo da sessão`. O pedido do usuário não muda o modelo ([execute-task-09]).

### 4. Conferir os arquivos em comum

Use a tabela `Grupos em sequência` do `wave show`: tarefas que dividem um caminho ficam no mesmo grupo, executado em sequência na ordem dos IDs; tarefas sem caminho em comum ficam sozinhas. Antes de disparar, avise o usuário numa linha por grupo em sequência:

```markdown
TASK-08 e TASK-13 mexem em `apps/cli/src/commands/task.rs`: rodam em sequência.
```

### 5. Executar a onda

Tarefa `in_progress` com recusa do usuário no `conferencias.md` não passa pelo `vostok task start`: siga o `vostok task brief` e o passo 7.

**Antes de executar ou disparar qualquer tarefa**, o Coordenador inicia cada tarefa da onda, inclusive numa onda de uma tarefa (veja o comando e as recusas abaixo).

Com todas iniciadas, separe as tarefas:

- **Na própria sessão ([execute-task-12]):** a onda com uma tarefa e cada grupo em sequência do passo 4. Execute uma por vez, na ordem dos IDs, rodando `vostok task brief <SPEC_ID> <TASK_ID>` e seguindo o que ele imprime.
- **Em subagentes:** as tarefas sem arquivo em comum, quando são 2 ou mais, com no máximo `max_subagents` ao mesmo tempo (linha `Subagentes ao mesmo tempo` do `vostok task status`). As excedentes esperam uma vaga.

Cada subagente recebe:

- o [pedido ao subagente](#pedido-ao-subagente);
- a persona da tarefa: o campo `persona` mostrado pelo `vostok task status`; `-` ou `null` vale `desenvolvedor`;
- o modelo do passo 3.

Se a ferramenta tem as definições de subagente das personas (`vostok-<persona>`), use a da persona.

**Candidatas de baseline de imagem ([execute-task-14]).** Antes do primeiro `vostok task start` da spec, quando o `vostok task status <SPEC_ID>` não mostra nenhuma tarefa fora de `pending` e `approved`, execute:

```bash
vostok task reuse candidates <SPEC_ID>
```

Com a saída `Nenhuma evidência para reaproveitar.` ou `Reaproveitamento desligado em config/tasks.yml (evidence_reuse).`, não há candidatas: siga para o início das tarefas. Com candidatas, a saída traz o título `### Candidatas de baseline da <SPEC_ID>` e a tabela `| Tarefa | Evidência | Origem | Data | Entradas |`, só com as tarefas cujo baseline ainda não foi coletado. **PARE** e faça uma única pergunta, com o template `question`, com um item por linha da tabela: a tarefa e a evidência, a origem e a data, a coluna Entradas, por que faz sentido usá-la como baseline (com Entradas `iguais`, o mesmo comando já gravou essa imagem sobre os mesmos arquivos e a captura de hoje sairia igual; com Entradas `mudaram`, os arquivos que determinam a imagem mudaram desde a gravação, o que é motivo para não reaproveitar) e as opções: reaproveitar como baseline ou não reaproveitar, e a tarefa segue sem essa imagem de antes. Só com a decisão do usuário, execute, em cada candidata aceita:

```bash
vostok task reuse apply <SPEC_ID> <TASK_ID> <arquivo> --de <SPEC> <TASK> <EV-NN> --motivo "<palavras do usuário>"
```

A candidata recusada não é copiada. O `vostok task start` move as cópias aceitas para o baseline das evidências da tarefa ao coletar o baseline.

Para iniciar cada tarefa, execute o comando da coluna `Comando` do `wave show`, na forma:

```bash
vostok task start <SPEC_ID> <TASK_ID> --model <MODELO>
vostok task start <SPEC_ID> <TASK_ID> --model <MODELO> --fila
```

O primeiro é para a tarefa executada na própria sessão; o segundo, para a tarefa entregue a um subagente.

O `--model` grava no front-matter e no registro de execução o modelo escolhido no passo 3 (RF-19). O comando confere se a tarefa está aprovada, sem mudança depois da aprovação e com as dependências concluídas, muda o status para `in_progress` e coleta o baseline no mesmo comando, para que nenhum baseline contenha a mudança de outra tarefa. Numa tarefa `approved` que já tem baseline (voltou de um bloqueio por dependência), o `start` recomeça a execução sem coletar o baseline de novo e grava a etapa `recomeço` no registro (`recomeço | in_progress | baseline mantido`); o código já feito continua e a tarefa segue pelos "Passos" que faltam. Sem `--fila`, o `start` deixa a tarefa em `in_progress`, e a sessão segue direto para o `vostok task brief`. Com `--fila`, a tarefa fica na fila (`queued`) até o subagente rodar `vostok task begin <SPEC_ID> <TASK_ID>` como primeiro passo do pedido.

Se ele recusar, **PARE** e repasse a mensagem do comando com o template `blocker`:

| Recusa | Como resolver |
|---|---|
| Tarefa fora de `approved` | Aprovar a tarefa (skill `approve-task`), a pedido do usuário. |
| Tarefa mudou depois da aprovação | Registrar o ajuste (skill `adjust-task`) e aprovar de novo. |
| Dependência fora de `done` | Executar e concluir a dependência antes. |
| Tarefa recomeçada mudou depois do último ajuste | Registrar o ajuste (skill `adjust-task`), sem nova aprovação, e iniciar de novo. |
| Tarefa à espera de dependência (`blocked` com `waiting_on`) | Concluir a dependência; ao concluí-la, a tarefa volta a `approved` e é iniciada de novo. |
| Caminho `criar` de Mudar já existe | O estado anterior já foi alterado: restaurar o estado anterior, com a decisão do usuário, e iniciar de novo. |

O código 4 do `start` não é recusa: falta o teste de antes de um caso manual, a tarefa não começou e nada mudou. **PARE** antes de liberar as outras tarefas da onda: nenhum `vostok task brief`, `vostok task begin`, subagente ou edição, porque a mudança delas altera o que o usuário vai testar. Mostre os casos como o comando os imprimiu, pergunte com o template `question`, grave a resposta com `vostok task manual <SPEC_ID> <TASK_ID> <EV-NN> --before "A1:ok"` ou `--no-before "<palavras do usuário>"` e repita o `start` com as mesmas opções. Os passos estão em [references/teste-manual.md](references/teste-manual.md).

Sem subagentes (FA-01): a sessão também inicia todas as tarefas da onda antes de implementar a primeira (CB-05); depois executa cada tarefa na própria sessão, uma por vez, seguindo o `vostok task brief` de cada uma, com o modelo da sessão.

### 6. Consolidar

Espere todos os subagentes. Para cada tarefa, confira com `vostok task status <SPEC_ID>` que ela está `in_progress`, confira no "Registro de execução" a linha `baseline` (ou `recomeço`, na tarefa recomeçada) e veja o que mudou com `git diff --stat`, sem reler os diffs; o bloco de até 5 linhas devolvido por cada subagente vai para a resposta. Um subagente que parou com `blocker` ou `question` tem a mensagem repassada ao usuário, sem resolver por ele.

Com todas as tarefas da onda de volta, feche a execução:

```bash
vostok task wave close <SPEC_ID> <N>
```

O comando roda o `vostok task check` de cada tarefa em execução, lista as personas `after_check` a disparar e gera as evidências antecipadas (passo 7) das tarefas sem impedimento. Siga a linha `Próximo:` que o comando imprime: com a verificação falhando, corrija o que ela aponta e rode o `wave close` de novo.

Revisão especialista da diff (`after_check`): as personas vêm da tabela do `wave close` (as mesmas de `vostok review personas <SPEC_ID> <TASK_ID>`). Sem persona de `diff_reviewers` com o momento `after_check`, nada é disparado e a execução segue (FA-03). Para cada uma, na ordem da lista:

1. Execute `vostok review brief diff <SPEC_ID> <TASK_ID> --persona <nome>` (na rodada seguinte, com `--rodada <N+1>`). Se ele avisar que a diff está vazia, que não mudou desde a rodada anterior ou que o limite de rodadas foi atingido, não dispare o subagente: siga para a próxima persona.
2. Dispare um subagente com a definição da persona (`vostok-<nome>`), sem o contexto da conversa, com a saída do `brief diff` como pedido. Ele devolve só a tabela `| # | Severidade | Onde | Problema | Sugestão |` ou `Nenhum achado.`. Sem subagentes, carregue a persona com `vostok context load --persona <nome>` e revise na própria sessão.
3. Grave a resposta com `vostok review record diff <SPEC_ID> <TASK_ID> --persona <nome>` (com a mesma `--rodada` do `brief diff`), passando a tabela ou `Nenhum achado.` pela entrada padrão. Se ele recusar (severidade fora de `bloqueia`, `recomenda` e `observa`), devolva a mensagem ao subagente uma vez e grave a nova resposta.
Na tarefa com `flow: 2` no `estado.yml`, o `wave close` pede a revisão da diff pelo `revisor` antes das evidências. O achado `bloqueia` que não muda o escopo, corrija sem perguntar e registre com `vostok review decide diff <SPEC_ID> <TASK_ID> --persona revisor <N> corrigir`, sem `--motivo`; depois rode o `wave close` de novo. O que muda o escopo ou sobra na última rodada vai ao usuário numa pergunta só. Os itens 4 e 5 valem sem `flow: 2`.

4. Leve os achados `bloqueia` de todas as personas ao usuário numa única pergunta, com o template `question`, um bloco por achado (persona, número, onde e problema) e as opções `corrigir`, `aceitar` e `nova-tarefa`. A decisão é sempre do usuário. Com a resposta, execute `vostok review decide diff <SPEC_ID> <TASK_ID> --persona <nome> <N> <decisão> --motivo "<palavras do usuário>"` para cada achado.
5. Com `corrigir`, corrija o que o achado aponta seguindo o roteiro da tarefa, rode `vostok task wave close <SPEC_ID> <N>` de novo e repita os itens 1 a 5 com `--rodada <N+1>`, até o limite de `review_rounds.task`. Com `nova-tarefa`, cite o achado em Pendências para o usuário pedir a tarefa nova.

Os achados `recomenda` e `observa` não bloqueiam: vão para as Pendências da resposta. A resposta cita, por tarefa, a contagem de achados por persona e severidade e as decisões; os achados também aparecem no `vostok task reviews` e na tela da tarefa no painel. A revisão não muda os arquivos da tarefa, a aprovação nem os resultados.

### 7. Gerar as evidências e pedir a conferência

O `vostok task wave close` do passo 6 já gerou as evidências de cada tarefa sem impedimento, com `vostok task evidence <SPEC_ID> <TASK_ID> --antecipada`; rode esse comando sozinho só para gerar de novo uma tarefa, depois de uma recusa ou de um ajuste.

O comando gera as evidências de tarefa `in_progress` ou `executed` sem mudar `tests_result`, `regression_result`, `evidence_result` nem `attempts` e, sem erro, deixa a tarefa `awaiting_review` (Aguardando conferência) quando há evidência a conferir e `executed` (Pronta para finalizar) quando não há. A última conferência, no chat ou no painel, leva a tarefa a `executed`. Lista cada uma que exige aval e ainda não tem conferência válida, e os casos manuais sem resultado, como `- EV-NN arquivo (caminho)`. Evidência com conferência válida, feita depois do último ajuste ou retomada, é mantida e não é gerada de novo (SPEC-046). Depois de um ajuste ou de uma retomada, a evidência é gerada de novo e a conferência continua valendo se o conteúdo for igual: nos logs, o hash ignora o cabeçalho de data e commit e as linhas de `regression_ignore`; prints e vídeos só mantêm a conferência com bytes iguais. A saída lista `Conferências mantidas (hash igual): …; a conferir de novo (mudou): …`.

Na tarefa com `oracle: 1`, a evidência reprovada faz o comando sair com 1, com o texto que faltou ou apareceu: corrija a entrega e gere de novo. Prova escrita errada, inclusive o comando, não se corrige na entrega: sem o aval, **PARE** e leve o ajuste ao usuário com o template `blocker`; sob o aval, siga a `adjust-task`, em que a [adjust-task-19] pede a resposta dele para afrouxar ([agent/evidence-04]). Sob o aval com `evidence_review: coordenador`, a aprovada já sai registrada: pergunte só pelas que a saída ainda lista. `vostok task oracle check <SPEC_ID> <TASK_ID>` refaz a comparação sem rodar comando nem gravar.

O usuário também confere, recusa e retira a conferência pelo painel, sem o agente (DEC-006): essas decisões ficam no `conferencias.md` da tarefa, com a origem `painel`, valem como as do chat e o `vostok task evidence` as considera. A lista do `--antecipada` traz só as evidências que ainda pedem conferência: pergunte só por elas e nunca registre `--reviewed` ou `--rejected` numa evidência que o painel já conferiu ou recusou (RF-23).

O texto de entrega: na tarefa com `flow: 2` no `estado.yml`, depois das evidências geradas e antes de pedir a conferência, escreva o `entrega.md` na pasta da tarefa, na própria sessão, sem subagente e sem reescrever `executivo.md` nem `tecnico.md`. Ele tem as seções `## O que foi executado`, `## Problemas encontrados` e `## Como interpretar as evidências`, em linguagem simples, até `delivery_max_chars` de `config/tasks.yml`, e serve de comentário no board: o que foi feito, os problemas achados (sem problemas, diga isso numa frase) e o que olhar em cada evidência. Em tarefa com subtarefas, "O que foi executado" parte das frases de entrega das subtarefas (`vostok task subtask show <SPEC_ID> <TASK_ID> --json`, campo `entrega`). Depois de uma recusa ou de outra correção, atualize o `entrega.md`.

Faça uma única pergunta, com o template `question`, para a tarefa ou para a onda inteira (CB-16), com um bloco por tarefa (`TASK-NN — título`) e, em cada bloco, cada evidência a conferir citada pelo ID e pelo título (o subitem `Título`; sem ele, o arquivo), no formato `EV-02 Menu da conta aberto a 1280 px`, e o que olhar nela (o subitem `Trecho`); não anexe nem cole o arquivo: o usuário confere no painel, pela tarefa e pelo ID, e responde no chat, por tarefa (ex.: "TASK-02: EV-01 e EV-03 ok; EV-02 corrigir o espaçamento"). Caso manual sem resultado: peça o teste na mesma pergunta, com os passos e os itens que o `vostok task manual <SPEC_ID> <TASK_ID>` mostra; o anexo é opcional. Antes de pedir, leia [references/teste-manual.md](references/teste-manual.md) e prepare o ambiente.

Aval que cita uma tarefa ("TASK-04 ok") vale só para ela e é registrado sem nova pergunta (CB-07). Aval que não cita tarefa, ou que cita um grupo sem nomeá-lo ("pode marcar", "o restante ok", "tudo certo"), não é registrado: confirme com o template `question` a quais tarefas e evidências ele vale, listando os IDs pendentes de cada tarefa, e registre só depois da resposta (RF-10, RN-01).

Se ele conferiu várias tarefas e pede para tratar o lote ("conferi", "conferi a SPEC-052"), use a skill `review-evidence`. Quando o usuário volta ao chat depois de conferir no painel (ex.: "conferi no painel"), rode `vostok task status <SPEC_ID>` antes de qualquer pergunta. Tarefa de volta a `in_progress` tem recusa feita no painel: leia o motivo no `conferencias.md` da tarefa e corrija o que ele aponta antes de gerar de novo, como numa recusa do chat. Tarefa `executed`: rode `vostok task evidence <SPEC_ID> <TASK_ID> --antecipada`, que mantém as conferidas no painel, e pergunte só pelas que a saída ainda lista; sem nenhuma, diga que a tarefa está pronta para finalizar (RF-23).

Com a resposta, execute `vostok task evidence <SPEC_ID> <TASK_ID> --reviewed <EV-NN> --motivo "<palavras do usuário>"` (com o `--version` do comando sugerido, exigido sob o aval) em cada aceita (o `--motivo` é opcional e leva o aval como o usuário o escreveu) e `vostok task evidence <SPEC_ID> <TASK_ID> --rejected <EV-NN> --motivo "<motivo do usuário>"` em cada rejeitada (o nome do arquivo também é aceito); a recusa devolve a tarefa para `in_progress` sem bloquear e sem contar tentativa, e as recusas da mesma rodada se acumulam. Corrija o que cada motivo aponta e gere de novo com o `--antecipada` só a evidência recusada e as que ainda não têm conferência válida; a recusa não conta como mudança, e o `finish` recusa enquanto houver recusa pendente. O `--reviewed` e o `--rejected` só registram a decisão sobre o arquivo que o `--antecipada` gerou: não rodam comando, não apagam evidências e não mudam os resultados da tarefa. Conferência ou recusa registrada por engano, a pedido do usuário: `vostok task evidence <SPEC_ID> <TASK_ID> --undo <EV-NN> --motivo "<palavras do usuário>"`, que retira só aquela, sem ajuste nem retomada; a evidência volta a pedir conferência.

Caso manual: grave com as marcas que o usuário disse (`--marcas "1:ok,B1:na"`). O que ele não conseguiu testar é `vostok task evidence <SPEC_ID> <TASK_ID> --blocked <EV-NN> --motivo "<palavras do usuário>"`: a tarefa espera o usuário e não há correção no código. Depois de uma correção, o `vostok task check` devolve para teste os casos que falharam e os bloqueados; o aprovado que ela pode ter afetado volta com `vostok task manual <SPEC_ID> <TASK_ID> <EV-NN> --retest "<motivo>"`. Correção só fora de "Mudar" não devolve o caso: peça o novo teste e grave a resposta. Depois do aceite de um caso que tinha sido recusado, rode o `--antecipada` de novo, para a tarefa avançar.

Tarefa reaberta pela lista para olhar depois: a recusa de um print da lista devolve a tarefa `done` a `in_progress`, com o motivo no `conferencias.md`, e a spec `implemented` a `planned`. Corrija pelo `vostok task brief`, sem `vostok task start`, e gere o print com `--antecipada`: o novo espera o usuário. As dependentes já iniciadas só são listadas.

Nenhuma evidência a conferir: não pergunte e diga isso na resposta (FA-03). Evidência automática com erro no `--antecipada`, fora a reprovada pelo oráculo: não corrija nem repita; cite a falha em Pendências (FA-04).

### 8. Responder ao usuário

Execute `vostok commit check` e responda com o template `completion`:

- **Resumo:** as tarefas foram implementadas e ficaram `awaiting_review` ou `executed`.
- **O que foi feito:** uma linha por tarefa (ID, persona, modelo, resultado), os avisos de sequência do passo 4 e as tarefas da onda que ficaram fora, com o motivo (as a detalhar, com o próximo passo).
- **Verificação:** o que foi feito nesta execução, com as linhas do "Registro de execução" de cada tarefa (início e baseline), e o que não foi verificado: as evidências geradas pelo `--antecipada`, as conferidas e as rejeitadas; os testes, a regressão e a validação ficam para a `finish-task`.
- **Status das tarefas:** a saída de `vostok task status <SPEC_ID>`.
- **Próximos passos:** o pedido em linguagem natural para finalizar cada tarefa, por exemplo `- "finaliza a TASK-04" (skill finish-task): executar os testes, comparar com o baseline e concluir a tarefa`. Nunca indique um comando.

Esta skill não chama a `finish-task` nem roda `vostok task tests` ou `vostok task regression`, e só roda `vostok task evidence` com `--antecipada`, `--reviewed`, `--rejected`, `--blocked` ou `--undo`, como no passo 7 (RN-03, RN-06): a conclusão só começa quando o usuário pedir.

Esta resposta encerra a persona da skill: o chat volta à persona Coordenador.

## Roteiro do subagente

O roteiro de cada tarefa vem do `vostok task brief <SPEC_ID> <TASK_ID>`, seguido na própria sessão ou pelo subagente: conferir a linha `baseline`, ler os arquivos de "Ler" por busca e trecho (nunca inteiro um arquivo com mais de 400 linhas), implementar primeiro os testes, seguir os "Passos" mudando só os arquivos de "Mudar", gravar as frases da diff (abaixo), verificar com `vostok task check <SPEC_ID> <TASK_ID>` (o `check` que passa grava a rodada para reaproveitamento), sem commit, sem stage e sem finalizar, e devolver o bloco de até 5 linhas. Se um passo exigir algo fora da tarefa, **PARE** e devolva a pergunta com o template `question`.

As frases da diff: antes do `vostok task check`, grave `vostok/work/tasks/<SPEC_ID>/<TASK_ID>/frases.json` com uma frase em linguagem simples por trecho da diff, dizendo o que o trecho muda, no formato `{"<arquivo>": {"@@ -a,b +c,d @@": "frase"}}`. A chave do trecho é a linha `@@` sem o contexto de função que o git escreve depois do segundo `@@`. Os trechos de cada arquivo que a tarefa mudou vêm de `git diff --no-color --no-ext-diff --no-textconv --no-renames <baseline_commit> -- <arquivo>`, rodado na raiz do projeto com o `baseline_commit` do estado da tarefa, e, para o arquivo fora do git, de `git diff --no-color --no-ext-diff --no-textconv --no-index -- /dev/null <arquivo>`. O painel mostra cada frase acima do trecho; o trecho que muda depois da frase fica sem ela.

Personas da tarefa (`load_personas` em `config/reviews.yml`): antes de implementar, execute `vostok review personas <SPEC_ID> <TASK_ID>` e, para cada persona de `load_personas` listada com a etapa `execute-task`, execute `vostok context load --skill execute-task --persona <nome>`. Sem `config/reviews.yml`, o padrão executa `vostok context load --skill execute-task --persona ui-ux-designer` nas tarefas com arquivos de interface (`.html`, `.css`, `.scss`, `.tsx`, `.jsx`, `.vue`, `.svelte`), como antes.

**Subtarefas:** o detalhamento só divide a tarefa com mais de um ciclo de teste, em `### Subtarefas` do `execucao.md` (`SUB-NN`, com `Teste:` ou `Prova:` e `Passos:`); a execução não cria nem muda a lista. Com a lista, esta ordem vale no lugar de implementar primeiro todos os testes: faça uma subtarefa por vez, escreva só o teste dela, rode `vostok task subtask red <SPEC_ID> <TASK_ID>`, escreva o código mínimo dos passos dela e rode `vostok task subtask green <SPEC_ID> <TASK_ID> --delivery "<frase>"`, com uma frase do que ela entregou. Com `Prova:`, rode o `red` antes de mudar qualquer arquivo; ele não precisa falhar. O `vostok task subtask show <SPEC_ID> <TASK_ID>` diz onde a tarefa parou; na avulsa, vai só o `QT-NNN`.

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. Formatos próprios desta skill:

### Lista de tarefas executáveis

```markdown
| Spec | ID | Título | Perfil | Onda |
|---|---|---|---|---|
| SPEC-002 | TASK-05 | Título curto | julgamento | 2 |
```

### Pedido ao subagente

```markdown
Você é o subagente da tarefa <TASK_ID> da <SPEC_ID>, com a persona <persona> e o modelo <MODELO>.

1. Rode `vostok task begin <SPEC_ID> <TASK_ID>` e depois `vostok task brief <SPEC_ID> <TASK_ID>`, e siga o que ele imprime.
2. A tarefa já foi iniciada com `--fila` e está na fila, e o baseline já foi coletado: não rode `vostok context load`, `vostok task start` nem `vostok task baseline`, e não leia a skill `execute-task`.
3. Devolva o bloco de até 5 linhas do briefing (Resultado, Arquivos, Verificação, Em aberto); se precisar parar, devolva a mensagem no template `blocker` ou `question`.
```
