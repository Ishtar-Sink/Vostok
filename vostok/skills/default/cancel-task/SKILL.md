---
name: cancel-task
description: "Cancela tarefas de uma especificação (spec) planejada que ficaram impossíveis, só a pedido do usuário: confirma as tarefas e o motivo com ele, executa vostok task cancel com o motivo, que marca as tarefas como canceladas, mostra os IDs sem entrega e fecha a spec quando só restam tarefas concluídas, e, quando uma tarefa iniciada tem arquivos sem commit, mostra os arquivos do rollback e só o aplica com a confirmação do usuário. Use quando o usuário pedir para cancelar, descartar ou tirar tarefas de uma spec, ou /cancel-task. Não use para cancelar a spec inteira, que segue pela skill cancel-spec. Vale também para a tarefa avulsa QT-NNN."
allowed-tools: Read Bash(vostok *)
metadata:
  version: "1.1.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok task status, vostok task cancel"
  templates: "templates/responses/question.md templates/responses/blocker.md templates/responses/completion.md"
---

# Cancelar tarefa

Tira de uma spec planejada as tarefas que ficaram impossíveis: marca como canceladas com o motivo registrado, mostra o que deixou de ser entregue e não deixa pendência falsa na spec.

## Termos

- **Tarefa cancelável:** tarefa de spec `planned` com status diferente de `done` e `cancelled`.
- **Motivo:** o texto do usuário gravado em `cancel_reason`.
- **Tarefa iniciada:** tarefa `in_progress`, `executed`, `validating`, `awaiting_review` ou `blocked`.
- **IDs sem entrega:** IDs cobertos só por tarefas canceladas.
- **Rollback:** volta ao `baseline_commit` os arquivos do Mudar das tarefas citadas com mudança sem commit e remove os que elas criaram.

## Regras

[cancel-task-01]: Nunca cancele uma tarefa por iniciativa própria, nem como parte de outro fluxo nem sob o aval de condução; só a pedido do usuário, com as tarefas citadas ou confirmadas por ele (RN-01).
[cancel-task-02]: O motivo vem do usuário e é confirmado por ele antes do comando; nunca invente nem resuma o motivo sem a confirmação (RN-02).
[cancel-task-03]: Nunca aplique o rollback sem a confirmação do usuário, dada depois de ver a lista de arquivos do --rollback (RN-03, RF-16).
[cancel-task-04]: O rollback é só o do vostok task cancel; não use git checkout, git restore, git reset nem rm para desfazer arquivos.
[cancel-task-05]: Cancelar todas as tarefas da spec segue pela skill cancel-spec; tarefa `done` ou `cancelled` não é cancelada; não mude a spec, o plano nem as tarefas não citadas (RN-05, RN-06).
[cancel-task-06]: Não faça commit nem stage ([agent/boundaries-01], [agent/boundaries-02]).
[cancel-task-07]: A confirmação do rollback leva em `--version` a última versão mostrada ao usuário nesta conversa, a da lista que ele viu. Nunca calcule nem invente uma versão, e nunca use a que o usuário não viu.
[cancel-task-08]: Tarefa avulsa (`QT-NNN`): onde esta skill escreve `<SPEC_ID> <TASK_ID...>` vai só o ID dela, com as mesmas confirmações. É cancelável com status diferente de `done`, `cancelled` e `promoted`. Não há spec, dependentes, IDs sem entrega, `cancel-spec` nem `vostok task status`, e o ID não é reaproveitado.

## Checklist

- [ ] 1. Carregar o contexto
- [ ] 2. Identificar as tarefas
- [ ] 3. Confirmar as tarefas e o motivo
- [ ] 4. Cancelar
- [ ] 5. Listar o rollback
- [ ] 6. Confirmar o rollback
- [ ] 7. Conferir o status
- [ ] 8. Responder ao usuário

## Passos

### 1. Carregar o contexto

```bash
vostok context load --skill cancel-task
```

### 2. Identificar as tarefas

Use a spec e as tarefas citadas pelo usuário. Sem citação, execute `vostok task status <SPEC_ID>` e **PARE**: pergunte quais com o template `question`.

Com spec fora de `planned` ou tarefa `done` ou `cancelled`, **PARE** e responda com o template `blocker`.

### 3. Confirmar as tarefas e o motivo

**PARE** e pergunte com o template `question`, mostrando a spec, cada tarefa com o título e o motivo tirado das palavras do usuário, com as opções "cancelar com este motivo (recomendada)" e "escrever outro motivo". Sem motivo na conversa, peça o motivo.

### 4. Cancelar

```bash
vostok task cancel <SPEC_ID> <TASK_ID...> --motivo "<motivo>"
```

Na avulsa: `vostok task cancel QT-NNN --motivo "<motivo>"`.

No sucesso, siga para o passo 8. Na recusa por tarefa iniciada com arquivos sem commit, siga para o passo 5. Na recusa por dependentes, **PARE** e pergunte com o template `question` se as dependentes entram no cancelamento (volte ao passo 3 com a lista nova) ou se o usuário ajusta as dependências antes. Na recusa por todas as tarefas ficarem canceladas, **PARE** e responda com o template `blocker`, indicando a skill `cancel-spec`. Em qualquer outra recusa, **PARE** e responda com o template `blocker` e a mensagem do comando.

### 5. Listar o rollback

```bash
vostok task cancel <SPEC_ID> <TASK_ID...> --rollback
```

O comando não muda nada e lista as tarefas iniciadas e os arquivos. A saída traz a linha `Versão: <hash>`. Com `Nenhum arquivo` na saída, não há o que confirmar: volte ao passo 4.

### 6. Confirmar o rollback

**PARE** e pergunte com o template `question`, mostrando a lista inteira do passo 5 e os avisos de arquivos fora do rollback, com as opções "aplicar o rollback e cancelar (recomendada)" e "não cancelar agora". Termine a resposta com a linha `Versão: <hash>` da lista mostrada.

Sem a versão mostrada na conversa (conversa nova ou compactada), volte ao passo 5, mostre a lista de novo com a versão atual e pergunte outra vez antes de aplicar.

Só com a primeira resposta, execute:

```bash
vostok task cancel <SPEC_ID> <TASK_ID...> --rollback --confirm --version <hash>
```

Na avulsa: `vostok task cancel QT-NNN --rollback --confirm --version <hash>`.

e volte ao passo 4 com o mesmo motivo. Com a segunda, encerre sem mudar nada.

Com a recusa `a versão <hash> não é a atual`, os arquivos mudaram depois da lista: não repita com a versão nova por conta própria. Volte ao passo 5, mostre a lista nova, terminando com a versão nova, e pergunte outra vez.

### 7. Conferir o status

```bash
vostok task status <SPEC_ID>
```

### 8. Responder ao usuário

Responda com o template `completion`: as tarefas canceladas, o motivo, os IDs sem entrega, as tarefas que faltam, os arquivos desfeitos no rollback, se houve, e a saída do `vostok task status` na seção "Status das tarefas", sem alteração; com a spec marcada como `implemented`, sugira a skill `finalize-spec`.

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`.

Esta skill não tem formatos próprios.
