---
name: conduct
description: "Conduz uma tarefa, spec ou projeto sozinho até um status pelo aval do usuário: propõe o plano com vostok conduct propose, mostra no AskUserQuestion com a sugestão primeiro, dá o aval com vostok conduct grant só depois da resposta, segue o laço do vostok conduct next portão a portão, commita por onda, revoga o aval no pedido de parar e responde à pergunta de andamento sem agir. Use quando o usuário pedir para conduzir algo sozinho, como \"conduza a TASK-02 até executed\", \"conduza a SPEC-NNN até implemented\" ou \"conduza o PRJ-NNN\", para parar a condução ou perguntar como ela está. Vale também para a tarefa avulsa QT-NNN."
allowed-tools: Read Edit Write Glob Grep Bash AskUserQuestion
metadata:
  version: "1.2.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok conduct propose, vostok conduct grant, vostok conduct next, vostok conduct status, vostok conduct revoke, vostok task advance, vostok task wave advance, vostok task commit propose, vostok task commit apply, vostok loops status, vostok decision report, vostok commit check, vostok project status, vostok project plan"
  templates: "templates/responses/question.md templates/responses/blocker.md templates/responses/completion.md"
---

# Conduzir

Esta skill é a porta de entrada da condução autônoma: o pedido do usuário, como "conduza a TASK-02 até executed", vira o aval do escopo (tarefa, spec ou projeto), e a skill segue de portão em portão até o destino ou até uma parada. Ela só orquestra: cada portão segue os próprios passos e o bloco "Sob o aval" do `vostok context load`.

## Termos

- **Escopo:** a tarefa (`TASK-NN` ou `SPEC-NNN/TASK-NN`), a spec (`SPEC-NNN`) ou o projeto (`PRJ-NNN`) que recebe o aval.
- **Condução:** o percurso do escopo, do status atual até o destino, sob o aval do usuário.
- **Destino:** o status em que a condução termina, o `--ate` do `grant`.
- **Proposta:** o plano e a `Versão:` impressos pelo `vostok conduct propose`.
- **Portão:** a skill indicada pela linha `Próximo:` do `vostok conduct next`.
- **Relatório das decisões:** a saída de `vostok decision report <SPEC_ID>`, com as decisões (`## Decisões`) e as voltas (`## Voltas`) do último aval, com a fonte de cada decisão, e o motivo da parada.

## Regras

[conduct-01]: Conduza só o escopo citado pelo usuário e nunca escolha o escopo; sem ID no pedido, mostre os `Candidatos:` e pergunte.
[conduct-02]: O próximo portão vem só do `next`. Não deduza, não pule e não reordene portões.
[conduct-03]: Cada portão segue o bloco "Sob o aval" do `vostok context load`, sem dispensar checagens nem registro.
[conduct-04]: O aval nunca passa para outro escopo: o `grant`, o `revoke` e o `next` usam sempre o ID citado.
[conduct-05]: Efeitos externos (push, tag, release, comentário ou fechamento de issue) seguem `[agent/boundaries-05]`.
[conduct-06]: O `grant` só vem depois da resposta do usuário no AskUserQuestion, com a `Versão:` do plano mostrado.
[conduct-07]: Sem contorno: a recusa de qualquer comando `vostok conduct` é mostrada ao usuário, sem outro caminho para o aval.
[conduct-08]: Tarefa avulsa (`QT-NNN`) também é um escopo: `vostok conduct propose QT-NNN` e os demais `vostok conduct` com o mesmo ID. Os portões levam só o ID dela; o commit é `vostok task commit propose QT-NNN`, sem `--onda`. Não há spec, projeto, onda, `wave advance` nem `vostok loops status`; no freio das voltas, pergunte com a linha `Motivo:` do `next`. O relatório é `vostok decision report QT-NNN`.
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

Execute:

```bash
vostok conduct next <ID>
```

- Código 0: leia a linha `Próximo:` e siga os passos da skill indicada na própria sessão, com os argumentos dela. Ao terminar a skill, rode o `next` de novo. O próximo portão vem só do `next`.
- Portão `finish-task`: siga a skill pelo `vostok task advance <SPEC_ID> <TASK_ID>` e, com várias tarefas prontas da onda, pelo `vostok task wave advance <SPEC_ID> <N>`. Cada comando do ciclo termina com `Parar:` e `Próximo:` e sai com 3 (trabalho do agente) ou 4 (decisão do usuário): no 3, faça o trabalho indicado e rode o `next` de novo; no 4, pergunte ao usuário, como no item da pergunta de um portão. Sob o aval, esses comandos dispensam o `--pedido`.
- Linha `Próximo: approve-commit`: commite pela skill `approve-commit` só os arquivos das tarefas da onda, com `vostok task commit propose <SPEC_ID> --onda <N>` e, com o aval que cobre as tarefas, `vostok task commit apply`.
- Tarefa `executed` ou `validating` à espera de fechamento (`closes_after` com tarefas fora de `done`): o `next` pede o commit da onda, segue para as ondas seguintes com a espera citada no `Motivo:` e devolve `finish-task` da tarefa quando as esperadas ficam `done`. Não finalize a tarefa antes desse portão.
- Portão `adjust-task <SPEC_ID> <TASK_ID>...` (tarefas prontas para detalhar): siga o caminho "detalhar" da skill `adjust-task` com as tarefas da linha `Próximo:`, sem o caminho de ajuste, e registre a decisão com `--etapa adjust-task` no `vostok decision log`. Depois rode o `next` de novo: o `approve-task` dessas tarefas vem nele.
- Na tarefa com `flow: 2` no `estado.yml`, o `next` segue com a tarefa livre, sem esperar o preparo das outras nem a conferência dos prints. Na parada `aguardando conferência do usuário`, peça todos os prints listados numa única pergunta. O commit da onda leva só as tarefas concluídas.
- Quando um portão pergunta ao usuário, a condução espera, e a resposta retoma o laço por este passo.
- Portão `parar-e-perguntar` na linha `Próximo:` (freio de emergência das voltas): não siga nenhum portão. **PARE** e pergunte ao usuário com o template `question`, com o resumo das voltas: a linha `Motivo:` do `next`, com o sinal e a contagem, e a saída de `vostok loops status <SPEC_ID>`. A resposta do usuário retoma o laço por este passo.
- Código 1: vá para o passo 6 com a linha `Parar:`.

### 5. Parar ou responder ao andamento

No pedido de parar, execute, do escopo em condução, e vá para o passo 6:

```bash
vostok conduct revoke <ID> --motivo "<palavras do usuário>"
```

Sem aval ativo, informe que não há condução em andamento, sem `revoke`.

Na condução de um projeto, o pedido de parar revoga o aval do projeto e o das filhas com `vostok conduct revoke <PRJ_ID> --motivo "<palavras do usuário>"`.

Na pergunta sobre o andamento, rode `vostok conduct status <ID>` e `vostok decision report <SPEC_ID>` e responda com o [relatório das decisões](#relatório-das-decisões), sem nenhuma ação.

### 6. Responder ao usuário

Execute `vostok commit check` e `vostok decision report <SPEC_ID>` e responda com o template `completion`, com o motivo da linha `Parar:`, o [relatório das decisões](#relatório-das-decisões) e, se o escopo chegou ao destino com arquivos da última onda sem commit, a pergunta do commit com o template `question`.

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
