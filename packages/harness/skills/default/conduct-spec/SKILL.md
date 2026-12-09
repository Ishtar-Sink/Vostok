---
name: conduct-spec
description: "Conduz uma spec sozinha até um status pelo aval do usuário: transforma o pedido em aval com vostok spec autonomy grant, segue o laço do vostok spec autonomy next portão a portão, commita por onda, revoga o aval no pedido de parar e responde à pergunta de andamento sem agir na spec. Use quando o usuário pedir para conduzir uma spec sozinho, como \"conduza a SPEC-NNN até implemented\", para parar a condução ou perguntar como ela está."
allowed-tools: Read Edit Write Glob Grep Bash
metadata:
  version: "1.5.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok spec autonomy grant, vostok spec autonomy next, vostok spec autonomy status, vostok spec autonomy revoke, vostok loops status, vostok decision report, vostok commit check, vostok project status, vostok project plan, vostok project autonomy grant, vostok project autonomy revoke"
  templates: "templates/responses/question.md templates/responses/blocker.md templates/responses/completion.md"
---

# Conduzir spec

Esta skill é a porta de entrada da condução autônoma da SPEC-082: o pedido do usuário, como "conduza a SPEC-NNN até implemented", vira o aval da spec, e a skill segue de portão em portão até o destino ou até uma parada. Ela só orquestra: cada portão segue os próprios passos e a própria seção "Sob o aval".

## Termos

- **Condução:** o percurso da spec, do status atual até o destino, sob o aval do usuário.
- **Destino:** o status em que a condução termina, o `--ate` do `grant`.
- **Portão:** a skill indicada pela linha `Próximo:` do `vostok spec autonomy next`.
- **Relatório das decisões:** a saída de `vostok decision report <SPEC_ID>`, com as decisões (`## Decisões`) e as voltas (`## Voltas`) do último aval, com a fonte de cada decisão, e o motivo da parada.

## Regras

[conduct-spec-01]: Conduza só a spec citada pelo usuário e nunca escolha a spec (RN-01).
[conduct-spec-02]: O próximo portão vem só do `next`. Não deduza, não pule e não reordene portões (RN-03).
[conduct-spec-03]: Cada portão segue a própria seção "Sob o aval", sem dispensar checagens nem registro (RN-04).
[conduct-spec-04]: O aval nunca passa para outra spec: o `grant`, o `revoke` e o `next` usam sempre o ID da spec citada.
[conduct-spec-05]: Efeitos externos (push, tag, release, comentário ou fechamento de issue) seguem `[agent/boundaries-05]`.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Identificar o pedido
- [ ] 3. Dar o aval
- [ ] 4. Seguir o laço do próximo portão
- [ ] 5. Parar ou responder ao andamento
- [ ] 6. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill conduct-spec
```

### 2. Identificar o pedido

O pedido é de condução, de parar ou de andamento. Sem o ID da spec no pedido, **PARE** e pergunte qual spec conduzir com o template `question`; nunca escolha a spec. No pedido de parar ou na pergunta de andamento, vá direto para o passo 5, sem os passos 3 e 4. Sem o status de destino, use `implemented` e diga isso na resposta.

Pedido de conduzir um projeto (`PRJ-NNN`): execute `vostok project status <PRJ_ID>`; sem o status `clear`, **PARE** e informe o que falta, sem dar nenhum aval.

### 3. Dar o aval

Só o pedido de condução passa por este passo.

Execute:

```bash
vostok spec autonomy status <SPEC_ID>
```

Com o aval ativo, não rode o `grant` de novo: siga para o passo 4 (retomada, inclusive depois da resposta a uma pergunta de um portão). Sem ele, execute, com o texto do pedido do usuário:

```bash
vostok spec autonomy grant <SPEC_ID> --ate <status> --motivo "<palavras do usuário>"
```

Com a recusa do `grant` (destino anterior ao status atual ou `archived`), **PARE**, mostre a recusa e pergunte o destino com o template `question`.

No pedido de conduzir um projeto, dê o aval do projeto com `vostok project autonomy grant <PRJ_ID> --ate <status> --motivo "<palavras do usuário>"`, que cria o aval de cada spec filha, e conduza uma spec filha por vez, na ordem das ondas de `vostok project plan <PRJ_ID>`, pelo passo 4.

Pedido de conduzir uma spec filha (com `parent` no front-matter) de um projeto `approved` que ainda não está `clear`: dê o aval próprio da spec com o `vostok spec autonomy grant` acima e diga ao usuário que o aval vale só para essa spec, não para as specs irmãs nem para o projeto. Com o projeto em `draft` ou `proposed`, ou com a spec em `draft`, a recusa do `grant` é mostrada ao usuário, sem contorno.

### 4. Seguir o laço do próximo portão

Execute:

```bash
vostok spec autonomy next <SPEC_ID>
```

- Código 0: leia a linha `Próximo:` e siga os passos da skill indicada na própria sessão, com os argumentos dela. Ao terminar a skill, rode o `next` de novo. O próximo portão vem só do `next`.
- Linha `Próximo: approve-commit`: commite pela skill `approve-commit` só os arquivos das tarefas da onda.
- Tarefa `executed` ou `validating` à espera de fechamento (`closes_after` com tarefas fora de `done`): o `next` pede o commit da onda, segue para as ondas seguintes com a espera citada no `Motivo:` e devolve `finish-task` da tarefa quando as esperadas ficam `done`. Não finalize a tarefa antes desse portão.
- Portão `adjust-task <SPEC_ID> <TASK_ID>...` (tarefas prontas para detalhar): siga o caminho "detalhar" da skill `adjust-task` com as tarefas da linha `Próximo:`, sem o caminho de ajuste, e registre a decisão com `--etapa adjust-task` no `vostok decision log`. Depois rode o `next` de novo: o `approve-task` dessas tarefas vem nele.
- Quando um portão pergunta ao usuário, a condução espera, e a resposta retoma o laço por este passo.
- Portão `parar-e-perguntar` na linha `Próximo:` (freio de emergência das voltas): não siga nenhum portão. **PARE** e pergunte ao usuário com o template `question`, com o resumo das voltas: a linha `Motivo:` do `next`, com o sinal e a contagem, e a saída de `vostok loops status <SPEC_ID>`. A resposta do usuário retoma o laço por este passo.
- Código 1: vá para o passo 6 com a linha `Parar:`.

### 5. Parar ou responder ao andamento

No pedido de parar, execute, da spec em condução, e vá para o passo 6:

```bash
vostok spec autonomy revoke <SPEC_ID> --motivo "<palavras do usuário>"
```

Sem aval ativo, informe que não há condução em andamento, sem `revoke`.

Na condução de um projeto, o pedido de parar revoga o aval do projeto e o das filhas com `vostok project autonomy revoke <PRJ_ID> --motivo "<palavras do usuário>"`.

Na pergunta sobre o andamento, rode `vostok spec autonomy status <SPEC_ID>` e `vostok decision report <SPEC_ID>` e responda com o [relatório das decisões](#relatório-das-decisões), sem nenhuma ação na spec.

### 6. Responder ao usuário

Execute `vostok commit check` e `vostok decision report <SPEC_ID>` e responda com o template `completion`, com o motivo da linha `Parar:`, o [relatório das decisões](#relatório-das-decisões) e, se a spec chegou ao destino com arquivos da última onda sem commit, a pergunta do commit com o template `question`.

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. Formato próprio desta skill:

### Relatório das decisões

A saída de `vostok decision report <SPEC_ID>`, colada sem alteração: o aval, as decisões e as voltas registradas na janela do último aval. Com o código 1 (spec que nunca teve aval), responda sem o relatório e cite a mensagem do comando.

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
