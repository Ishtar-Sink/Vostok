---
name: conduct
description: "Conduz uma tarefa, spec ou projeto sozinho até um status pelo aval do usuário: propõe o plano com vostok conduct propose, mostra no AskUserQuestion com a sugestão primeiro, dá o aval com vostok conduct grant só depois da resposta, segue o laço do vostok conduct run, que aprova, finaliza e commita por onda, mostra o aviso de troca de sessão sem parar, revoga o aval no pedido de parar e responde à pergunta de andamento sem agir. Use quando o usuário pedir para conduzir algo sozinho, como \"conduza a TASK-02 até executed\", \"conduza a SPEC-NNN até implemented\" ou \"conduza o PRJ-NNN\", para parar a condução ou perguntar como ela está. Vale também para a tarefa avulsa QT-NNN."
allowed-tools: Read Edit Write Glob Grep Bash AskUserQuestion
metadata:
  version: "1.4.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok conduct propose, vostok conduct grant, vostok conduct run, vostok conduct status, vostok conduct revoke, vostok task advance, vostok task wave advance, vostok task commit propose, vostok task commit apply, vostok loops status, vostok decision report, vostok commit check, vostok project status, vostok project plan, vostok task commit message, vostok decision log, vostok story show"
  templates: "templates/responses/question.md templates/responses/blocker.md templates/responses/completion.md"
---

# Conduzir

Esta skill é a porta de entrada da condução autônoma: o pedido do usuário, como "conduza a TASK-02 até executed", vira o aval do escopo (tarefa, spec ou projeto), e a skill segue de portão em portão até o destino ou até uma parada. Ela só orquestra: cada portão segue os próprios passos e o bloco "Sob o aval" do `vostok context load`.

## Termos

- **Escopo:** a tarefa (`TASK-NN` ou `SPEC-NNN/TASK-NN`), a spec (`SPEC-NNN`) ou o projeto (`PRJ-NNN`) que recebe o aval.
- **Condução:** o percurso do escopo, do status atual até o destino, sob o aval do usuário.
- **Destino:** o status em que a condução termina, o `--ate` do `grant`.
- **Proposta:** o plano e a `Versão:` impressos pelo `vostok conduct propose`.
- **Portão:** a skill indicada pela linha `Próximo:` do `vostok conduct run`.
- **Relatório das decisões:** a saída de `vostok decision report <SPEC_ID>`, com as decisões (`## Decisões`) e as voltas (`## Voltas`) do último aval, com a fonte de cada decisão, e o motivo da parada.

## Regras

[conduct-01]: Conduza só o escopo citado pelo usuário e nunca escolha o escopo; sem ID no pedido, mostre os `Candidatos:` e pergunte.
[conduct-02]: O próximo portão vem só da CLI, na linha `Próximo:` do `vostok conduct run`. Não deduza, não pule e não reordene portões.
[conduct-03]: Cada portão segue o bloco "Sob o aval" do `vostok context load`, sem dispensar checagens nem registro.
[conduct-04]: O aval nunca passa para outro escopo: o `grant`, o `revoke` e o `run` usam sempre o ID citado.
[conduct-05]: Efeitos externos (push, tag, release, comentário ou fechamento de issue) seguem `[agent/boundaries-05]`.
[conduct-06]: O `grant` só vem depois da resposta do usuário no AskUserQuestion, com a `Versão:` do plano mostrado.
[conduct-07]: Sem contorno: a recusa de qualquer comando `vostok conduct` é mostrada ao usuário, sem outro caminho para o aval.
[conduct-08]: Tarefa avulsa (`QT-NNN`) também é um escopo: `vostok conduct propose QT-NNN` e os demais `vostok conduct` com o mesmo ID. Os portões levam só o ID dela; o commit é do `conduct run`, com a mensagem gravada por `vostok task commit message QT-NNN`; só quando a linha `Próximo:` pedir, use `vostok task commit propose QT-NNN`, sem `--onda`. Com `Nada a propor`, **PARE** e peça ao usuário o commit pela skill `approve-commit` (`vostok commit commit <caminhos>`). Não há spec, projeto, onda, `wave advance` nem `vostok loops status`; no freio das voltas, pergunte com a linha `Parar:`. O relatório é `vostok decision report QT-NNN`.
[conduct-09]: Tarefa nova só entra em spec já iniciada quando um critério da spec não fecha sem ela. Nesse caso, explique ao usuário qual critério não fecha e peça o aceite antes de `vostok plan extend <SPEC_ID> --delivery <IDs>`. O que não impede a entrega vai em `vostok task later add <SPEC_ID> "<título>" --motivo "<motivo>"` e é mostrado uma vez, no fim da spec. O pedido direto do usuário leva `--pedido "<palavras do usuário>"`.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Identificar o pedido
- [ ] 3. Propor e dar o aval
- [ ] 4. Seguir o laço do próximo portão
- [ ] 5. Parar ou responder ao andamento
- [ ] 6. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill conduct
```

### 2. Identificar o pedido

O pedido é de condução, de parar ou de andamento. Para o escopo, extraia só o ID do pedido: `TASK-NN`, `SPEC-NNN`, `SPEC-NNN/TASK-NN` ou `PRJ-NNN`. No pedido de parar ou na pergunta de andamento, vá direto para o passo 5, sem os passos 3 e 4.

Sem o ID no pedido de condução, execute `vostok conduct propose` sem ID: a saída traz a lista `Candidatos:` e a sugestão da CLI. Mostre os candidatos no AskUserQuestion, com a sugestão primeiro, e use o ID escolhido. Com a saída `Sem escopo:`, **PARE** e peça o ID com o template `question`; nunca escolha o escopo.

Pedido de conduzir um projeto (`PRJ-NNN`): execute `vostok project status <PRJ_ID>`; sem o status `clear`, **PARE** e informe o que falta, sem dar nenhum aval.

### 3. Propor e dar o aval

Só o pedido de condução passa por este passo.

Execute:

```bash
vostok conduct propose <ID>
```

- Saída `Aval ativo:`: não há `grant`. Com o aval ativo, não rode o `grant` de novo: siga para o passo 4 (retomada, inclusive depois da resposta a uma pergunta de um portão).
- Saída com `Plano:` e `Versão:`: mostre o plano ao usuário no AskUserQuestion, com a sugestão primeiro e as opções confirmar o plano sugerido, escolher o destino alternativo ou desistir. Só depois da resposta, e sem a opção de desistir, execute, com a `Versão:` do plano mostrado e o texto do pedido do usuário:

```bash
vostok conduct grant <ID> --ate <status> --versao <hash> --motivo "<palavras do usuário>"
```

Se a CLI recusar o `grant` por a proposta ter mudado, rode o `propose` de novo e pergunte outra vez. Com a recusa por destino anterior ao status atual ou `archived`, **PARE**, mostre a recusa e pergunte o destino com o template `question`.

No pedido de conduzir um projeto, o `grant` do projeto, com `vostok conduct grant <PRJ_ID> --ate <status> --versao <hash> --motivo "<palavras do usuário>"`, cria o aval de cada spec filha: conduza uma spec filha por vez, na ordem das ondas de `vostok project plan <PRJ_ID>`, pelo passo 4.

Pedido de conduzir uma spec filha (com `parent` no front-matter) de um projeto `approved` que ainda não está `clear`: dê o aval próprio da spec e diga ao usuário que o aval vale só para essa spec, não para as specs irmãs nem para o projeto. Com o projeto em `draft` ou `proposed`, ou com a spec em `draft`, a recusa do `grant` é mostrada ao usuário, sem contorno.

### 4. Seguir o laço do próximo portão

Termine antes o portão anterior, inclusive a revisão das tarefas detalhadas, e execute:

```bash
vostok conduct run <ID>
```

O comando aprova, finaliza e commita sob o aval, registra cada decisão e só para quando precisa de você ou do usuário, com as linhas `Parar:` e `Próximo:`. Rode em primeiro plano; interrompido por tempo, rode o mesmo comando, que retoma. Recusado por outra chamada em andamento, espere ela terminar.

- **Troca de sessão:** o aviso vem na própria saída do comando, então registre antes cada decisão do usuário ou escolha sua que só está na conversa: ANTES de rodar o `conduct run`, com o aval ativo, use `vostok decision log`. Com o bloco `## Troca de sessão` na saída, confira de novo se falta alguma, mostre o bloco no chat, como veio, e continue sem parar nem esperar resposta. Se o `decision log` recusar porque o aval terminou, cite a decisão na resposta final e continue.
- Código 3: leia a linha `Próximo:`, siga na própria sessão os passos da skill indicada, com os argumentos dela, e rode o `conduct run` de novo.
- Depois de executar uma onda, escreva os documentos e grave a mensagem de commit de cada tarefa com `vostok task commit message <SPEC_ID> <TASK_ID>` (skill `finish-task`) antes de rodar o comando. Na parada `sem mensagem de commit`, grave as que faltam.
- A finalização é do `conduct run`. Só quando a linha `Próximo:` pedir, rode `vostok task advance <SPEC_ID> <TASK_ID>` ou `vostok task wave advance <SPEC_ID> <N>` pela skill `finish-task`. Cada comando do ciclo termina com `Parar:` e `Próximo:` e sai com 3 (trabalho do agente) ou 4 (decisão do usuário). Sob o aval, esses comandos dispensam o `--pedido`.
- O `approve-commit` é do `conduct run`, só os arquivos das tarefas da onda, inclusive o da última onda, depois de a spec chegar ao destino: não pergunte por ele nem commite por fora. Só quando a linha `Próximo:` pedir (tarefa em arquivo único), commite pela skill `approve-commit`, com `vostok task commit propose <SPEC_ID> --onda <N>` e `vostok task commit apply`. Com `Nada a propor`, **PARE** e peça ao usuário o commit pela skill `approve-commit` (`vostok commit commit <caminhos>`).
- Código 4 com `<arquivo> também mudado pela <SPEC_ID>/<TASK_ID>, ainda aberta` (tarefa de outra spec ou avulsa): **PARE** e pergunte com o template `question`, citando o arquivo e a tarefa, com as opções de esperar a tarefa ser concluída e rodar o `conduct run` de novo ou de o usuário pedir o commit pela skill `approve-commit`. Não decida, não mexa na outra tarefa e não commite sem o pedido.
- Tarefa `executed` ou `validating` à espera de fechamento (`closes_after` com tarefas fora de `done`): o `conduct run` commita a onda, segue para as ondas seguintes e finaliza a tarefa quando as esperadas ficam `done`. Não finalize a tarefa antes disso.
- Portão `adjust-task <SPEC_ID> <TASK_ID>...` (tarefas prontas para detalhar): siga o caminho "detalhar" da skill `adjust-task` com as tarefas da linha `Próximo:`, sem o caminho de ajuste, e registre a decisão com `--etapa adjust-task` no `vostok decision log`. Depois rode o `conduct run` de novo: ele aprova essas tarefas.
- Na tarefa com `flow: 2` no `estado.yml`, o `conduct run` segue com a tarefa livre, sem esperar o preparo das outras nem a conferência das evidências. Na parada `aguardando conferência do usuário`, peça todas as listadas numa única pergunta, com o motivo de cada uma, e não as confira você ([agent/evidence-06]). O commit da onda leva só as tarefas concluídas.
- Quando um portão pergunta ao usuário, a condução espera, e a resposta retoma o laço por este passo.
- Portão `parar-e-perguntar` na linha `Próximo:` (freio de emergência das voltas): não siga nenhum portão. **PARE** e pergunte ao usuário com o template `question`, com o resumo das voltas: a linha `Parar:`, o bloco `## Voltas detectadas` e a saída de `vostok loops status <SPEC_ID>`. A resposta do usuário retoma o laço por este passo.
- Caso manual que falta testar, bloqueado ou à espera do teste de antes: só o usuário testa e decide, mesmo sob o aval. Peça o teste com o template `question`, pelos passos de [execute-task/references/teste-manual.md](../execute-task/references/teste-manual.md), grave a resposta e rode o `conduct run` de novo. Se ele parar outra vez só por um caso que segue bloqueado, vá para o passo 6 citando o impedimento, sem perguntar de novo.
- Parada `aguardando o aceite de <SPEC_ID>/<STO_ID>`: siga a skill `accept-story`, que mostra o `vostok story show <SPEC_ID> <STO_ID>` e pergunta ao usuário; o aval não aceita nem recusa uma história. Depois do aceite ou da recusa, rode o `conduct run` de novo; com "decidir depois", vá para o passo 6, sem repetir a pergunta.
- Na retomada, o usuário pode já ter decidido pelo painel: com a história da parada fora de `pronta para o aceite`, leia as `decisoes` de `vostok story show <SPEC_ID> <STO_ID> --json`, diga no chat a que tiver origem `painel` (aceite, ou recusa com o motivo e as tarefas reabertas) e continue sem perguntar de novo.
- Outro código 4: mostre o motivo da linha `Parar:` e pergunte com o template `question`.
- Código 0 (destino do aval) ou 1 (recusa): vá para o passo 6 com a linha `Parar:`.

### 5. Parar ou responder ao andamento

No pedido de parar, execute, do escopo em condução, e vá para o passo 6:

```bash
vostok conduct revoke <ID> --motivo "<palavras do usuário>"
```

O pedido de parar vale até o último commit: rode o `revoke` mesmo com o aval já no destino, porque enquanto o commit da última onda não saiu ele é aceito e impede o commit. Com a recusa do `revoke`, ou sem nunca ter havido aval, informe que não há condução em andamento.

Na condução de um projeto, o pedido de parar revoga o aval do projeto e o das filhas com `vostok conduct revoke <PRJ_ID> --motivo "<palavras do usuário>"`.

Na pergunta sobre o andamento, rode `vostok conduct status <ID>` e `vostok decision report <SPEC_ID>` e responda com o [relatório das decisões](#relatório-das-decisões), sem nenhuma ação.

### 6. Responder ao usuário

Execute `vostok commit check` e `vostok decision report <SPEC_ID>` e responda com o template `completion`, com o motivo da linha `Parar:` e o [relatório das decisões](#relatório-das-decisões). Só com o destino `done` na tarefa, ou `implemented` ou além na spec e no projeto, o commit da última onda já foi feito pelo `conduct run`: não pergunte por ele, e cite na resposta o arquivo que a linha `Parar:` apontar como sem commit. Nos demais destinos, a resposta diz que os arquivos seguem sem commit, e o agente não commita.

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. Formato próprio desta skill:

### Relatório das decisões

A saída de `vostok decision report <SPEC_ID>`, colada sem alteração: o aval, as decisões e as voltas registradas na janela do último aval. Com o código 1 (escopo que nunca teve aval), responda sem o relatório e cite a mensagem do comando.

```markdown
# Relatório da condução: SPEC-NNN

Aval: desde approved, até implemented, dado em 2026-12-05T10:00:00Z.

## Decisões

| # | Etapa | Decisão | Fonte |
|---|---|---|---|
| 1 | approve-plan | plano aprovado | aval da SPEC-NNN |

## Voltas

| # | Data | Sinal | Alvo | Assinatura | Contagem | Teto | Freio |
|---|---|---|---|---|---|---|---|
| 1 | 2026-12-05T10:30:00Z | rodada-sem-progresso | portão revisão diff | 3f2a9c1b7d4e | 2 | 1 | não |

Voltas no aval: 1 de 1 registradas na spec.
```
