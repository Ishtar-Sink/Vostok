---
name: approve-task
description: "Aprova tarefas de uma especificação (spec) planejada, em work/tasks/: uma, várias ou todas as pendentes. Confere se cada tarefa está pendente, sem edição manual sem registro e válida, e grava a aprovação em todas ou em nenhuma. Use quando o usuário pedir para aprovar tarefas, citar IDs como TASK-01 para aprovação ou disser que aprova as tarefas."
allowed-tools: Read Glob Bash(vostok *)
metadata:
  version: "1.0.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok task load, vostok task approve validate, vostok task approve approve, vostok task status"
  templates: "templates/responses/question.md templates/responses/blocker.md templates/responses/completion.md"
---

# Aprovar tarefas

Aprova as tarefas que o usuário escolheu, de forma determinística: todas as pedidas ficam aprovadas, ou nenhuma.

## Termos

- **Tarefa:** o arquivo `vostok/work/tasks/<SPEC_ID>/<TASK_ID>.md`, criado pela skill `approve-plan`.
- **Pendente:** tarefa com status `pending`. É a única que pode ser aprovada.
- **Aprovada:** tarefa com status `approved`, com `approved_at` e `approved_hash` no front-matter. Só ela pode ser executada.
- **Citação:** tarefa nomeada no pedido pelo ID (`TASK-03`), pelo título ou por um intervalo ("da 1 à 3").
- **Impedimento:** o que impede a aprovação: status fora de `pending`, edição manual sem registro ou problema de validação.

## Regras

[approve-task-01]: Só aprove a pedido do usuário ou sob o aval da própria spec, pela seção [Sob o aval](#sob-o-aval). Fora dele, nunca aprove por iniciativa própria, nem como parte de outro fluxo.
[approve-task-02]: Aprove só as tarefas citadas. Sem citação, não aprove nenhuma: pergunte quais (passo 3). Sob o aval, as tarefas `pending` da própria spec seguem a seção [Sob o aval](#sob-o-aval); as de outra spec, nunca.
[approve-task-03]: Use `--all` só quando o usuário pedir explicitamente todas as tarefas ("aprova todas", "aprova todas as tarefas da SPEC-002"). "Aprova as tarefas" não é pedido de todas. Sob o aval, as tarefas `pending` da própria spec seguem a seção [Sob o aval](#sob-o-aval); as de outra spec, nunca.
[approve-task-04]: Nunca edite as tarefas nem o front-matter nesta skill. Quem grava a aprovação é o comando.
[approve-task-05]: Não resolva impedimentos por conta própria. Responda com o template `blocker`; mudanças na tarefa são feitas pela skill `adjust-task`.

## Sob o aval

Vale só com o aval da condução autônoma dado pelo usuário à spec (`vostok spec autonomy grant`). Sem o aval, a skill segue como nas regras acima.

1. Antes de seguir sem o pedido ou a resposta do usuário, execute `vostok spec autonomy status <SPEC_ID>` com o ID da spec que esta skill toca, nunca o de outra spec achada na fila ou na lista de candidatas. Só o código 0 libera. Com o código 1 ou com o aviso de que a regra mudou, pergunte como hoje, com o template `question`. O aval de outra spec nunca conta, nem o da spec que estava em condução.
2. Com o código 0, confira para a decisão cada checagem de `config/autonomy.yml`. Com todas verdadeiras, registre a decisão antes de agir, com `vostok decision log <SPEC_ID> "<decisão>" --checks <checagens> --etapa approve-task --fonte "<fonte>"`, e siga sem perguntar. A fonte é o ID da spec, da regra ou da memória que sustenta a decisão, ou a citação da mensagem do usuário (C1). Numa decisão com efeito externo, acrescente `--efeito <efeito>`, com o nome do efeito em `external_effects`. Com alguma falsa, pergunte como hoje, com o template `question`. A recusa do `decision log` (fonte ausente, efeito desligado, validação da etapa falhando ou limite de decisões atingido) vale como checagem falsa: não siga e pergunte.
3. Depois de mudar o status da spec, execute de novo `vostok spec autonomy status <SPEC_ID>`. Com o código 1, a spec chegou ao `ate` ou o aval foi revogado: **PARE** e responda com o relatório das decisões.
4. Diante de trabalho de outra spec (uma spec criada durante a condução, a próxima da fila ou uma dependência), **PARE** e pergunte com o template `question`, sem começar nenhuma ação nela: o aval vale só para a spec que o recebeu.
5. Pedido do usuário para parar: execute `vostok spec autonomy revoke <SPEC_ID> --motivo "<palavras do usuário>"` e siga sem o aval.
6. Achado do revisor com "Muda o escopo" igual a `sim`: tente cumprir o critério da spec ajustando só as tarefas (ou o plano, antes de elas existirem), nunca a spec, e registre o ajuste como decisão. Se a saída exigir mudar a spec, **PARE** e pergunte com o template `question`: sob o aval, a spec nunca muda sem o usuário.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Identificar a spec
- [ ] 3. Identificar as tarefas
- [ ] 4. Conferir os impedimentos
- [ ] 5. Aprovar
- [ ] 6. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill approve-task
```

### 2. Identificar a spec

As tarefas ficam em `vostok/work/tasks/<SPEC_ID>/`, uma pasta por spec, e os IDs são numerados dentro de cada spec. Procure as tarefas citadas com Glob (`vostok/work/tasks/*/TASK-03.md`):

- Spec citada no pedido, ou tarefas citadas que existem em uma única spec: use essa spec.
- Tarefa citada que existe em mais de uma spec: **PARE** e pergunte de qual, com o template `question`, uma opção por spec. Não aprove nada antes da resposta.
- Tarefa citada que não existe: **PARE** e informe as tarefas existentes.

Sem citação, considere as specs com tarefas `pending`. Se houver mais de uma, a pergunta do passo 3 traz as tarefas de todas, com a spec de cada uma.

### 3. Identificar as tarefas

Com citação, use as tarefas citadas. Com pedido explícito de todas, use `--all`.

Sem citação: leia o estado das tarefas da spec (`vostok task status <SPEC_ID>`; o `estado.yml` na tarefa em pasta, o front-matter no formato antigo), liste as que estão com status `pending` e **PARE**. Pergunte quais aprovar, com o template `question`, usando a [lista de tarefas pendentes](#lista-de-tarefas-pendentes) e as opções "todas", "só algumas (diga quais)" e "nenhuma". Não aprove nada antes da resposta. Sem tarefas `pending`, informe que não há tarefas para aprovar e encerre.

### 4. Conferir os impedimentos

Execute, com os IDs ou `--all`:

```bash
vostok task approve validate <SPEC_ID> <TASK_ID ...>
```

O comando lista os impedimentos de cada tarefa, sem alterar nada. Na tarefa em pasta, a aprovação cobre `execucao.md`, `verificacao.md` e `criterios.md`; mudar depois só `executivo.md` ou `tecnico.md` não derruba a aprovação. A validação recusa a tarefa em pasta com `executivo.md` ou `tecnico.md` no template; a correção é escrever o documento (skill `adjust-task`). Se houver algum, **PARE** e responda com o template `blocker`, com a mensagem do comando:

| Impedimento | Como resolver |
|---|---|
| Status fora de `pending` | Uma tarefa aprovada que precisa mudar volta a `pending` com um ajuste (skill `adjust-task`). |
| Edição manual sem registro | Registrar a edição com `vostok task adjust record-manual` ou pedir um ajuste (skill `adjust-task`). |
| Problema de validação | Ajustar a tarefa com a skill `adjust-task`. |

Se a saída listar evidências com `Tempo-limite:` acima do padrão (`- TASK-01: tela.txt com tempo-limite de 900 s (padrão 120 s)`) e o usuário ainda não as viu nesta conversa, **PARE** e mostre-as com o template `question`: aprovar a tarefa aprova a exceção, e o início dela pode demorar até esse tempo por evidência.

### 5. Aprovar

Execute, com os mesmos argumentos do passo 4:

```bash
vostok task approve approve <SPEC_ID> <TASK_ID ...>
```

O comando confere de novo e aprova todas as tarefas pedidas, ou nenhuma. Se ele recusar, volte ao passo 4.

### 6. Responder ao usuário

Responda com o template `completion`:

- **O que foi feito:** as tarefas aprovadas, na [lista de tarefas pendentes](#lista-de-tarefas-pendentes), com o novo status.
- **Verificação:** os comandos executados e o resultado.
- **Próximos passos:** a execução de uma tarefa aprovada, pedida pelo ID (skill `execute-task`).
- **Status das tarefas:** execute `vostok task status <SPEC_ID>` e cole a saída, sem alteração, na seção "Status das tarefas" ([agent/responses-07]).

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. Formatos próprios desta skill:

### Lista de tarefas pendentes

```markdown
| Spec | ID | Título | Perfil | Bloqueada por |
|---|---|---|---|---|
| SPEC-002 | TASK-03 | Título curto | padrao | TASK-02 |
```
