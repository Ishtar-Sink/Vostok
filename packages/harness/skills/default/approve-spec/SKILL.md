---
name: approve-spec
description: "Aprova uma especificação (spec) refinada, com status refined. Confere se a spec está válida, sem pendências abertas e sem edições manuais sem registro, muda o status para approved, grava a versão aprovada para a granularização e remove o rascunho. Use quando o usuário pedir para aprovar uma spec, disser que aprova ou que a spec está aprovada, ou citar um ID como SPEC-001 para aprovação."
allowed-tools: Read Bash(vostok *)
metadata:
  version: "1.0.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok spec list, vostok spec approve validate, vostok spec approve approve"
---

# Aprovar spec

Aprova a spec refinada certa, de forma determinística, deixando registrado qual versão foi aprovada.

## Termos

- **Refinada:** a spec em `refined/`, com status `refined`. É a única que pode ser aprovada.
- **Aprovada:** a refinada com status `approved`. Continua em `refined/`, com `approved_at` e `approved_hash` no front-matter.
- **Rascunho:** a spec original, em `draft/`. É removido pelo comando depois da aprovação.
- **Impedimento:** o que impede a aprovação: status errado, problema de validação, pendência aberta ou edição manual sem registro.
- **Versão aprovada:** o `content_hash` no momento da aprovação, gravado em `approved_hash`. Um ajuste depois dela derruba a aprovação.
- **IDs mudados:** o `changed_ids` do front-matter, gravado pelo ajuste de uma spec `planned` (skill `adjust-spec`). A spec com `changed_ids` está `refined`, mas já tem tarefas: a aprovação dela é uma reaprovação.

## Regras

[approve-spec-01]: Só aprove a pedido do usuário ou sob o aval da própria spec, pela seção [Sob o aval](#sob-o-aval). Fora dele, nunca aprove por iniciativa própria, nem como parte de outro fluxo.
[approve-spec-02]: Nunca aprove uma spec sobre a qual tenha dúvida de ser a correta. Na dúvida, pergunte (passo 2).
[approve-spec-03]: Nunca edite a spec nem o front-matter nesta skill. Quem aprova e remove o rascunho é o comando.
[approve-spec-04]: Não resolva impedimentos por conta própria. Responda com o template `blocker`; correções na spec são feitas pela skill `adjust-spec`.
[approve-spec-05]: Na reaprovação de uma spec com `changed_ids`, não chame a skill `plan-tasks` nem crie plano: a spec volta a `planned` com as mesmas tarefas, e a resposta lista as tarefas a refazer, as ajustadas e as só avisadas. Quando o comando indica `vostok plan extend`, ofereça o plano de extensão (skill `plan-tasks`) como próximo passo.

## Sob o aval

Vale só com o aval da condução autônoma dado pelo usuário à spec (`vostok spec autonomy grant`). Sem o aval, a skill segue como nas regras acima.

1. Antes de seguir sem o pedido ou a resposta do usuário, execute `vostok spec autonomy status <SPEC_ID>` com o ID da spec que esta skill toca, nunca o de outra spec achada na fila ou na lista de candidatas. Só o código 0 libera. Com o código 1 ou com o aviso de que a regra mudou, pergunte como hoje, com o template `question`. O aval de outra spec nunca conta, nem o da spec que estava em condução.
2. Com o código 0, confira para a decisão cada checagem de `config/autonomy.yml`. Com todas verdadeiras, registre a decisão antes de agir, com `vostok decision log <SPEC_ID> "<decisão>" --checks <checagens> --etapa approve-spec --fonte "<fonte>"`, e siga sem perguntar. A fonte é o ID da spec, da regra ou da memória que sustenta a decisão, ou a citação da mensagem do usuário (C1). Numa decisão com efeito externo, acrescente `--efeito <efeito>`, com o nome do efeito em `external_effects`. Com alguma falsa, pergunte como hoje, com o template `question`. A recusa do `decision log` (fonte ausente, efeito desligado, validação da etapa falhando ou limite de decisões atingido) vale como checagem falsa: não siga e pergunte.
3. Depois de mudar o status da spec, execute de novo `vostok spec autonomy status <SPEC_ID>`. Com o código 1, a spec chegou ao `ate` ou o aval foi revogado: **PARE** e responda com o relatório das decisões.
4. Diante de trabalho de outra spec (uma spec criada durante a condução, a próxima da fila ou uma dependência), **PARE** e pergunte com o template `question`, sem começar nenhuma ação nela: o aval vale só para a spec que o recebeu.
5. Pedido do usuário para parar: execute `vostok spec autonomy revoke <SPEC_ID> --motivo "<palavras do usuário>"` e siga sem o aval.
6. Achado do revisor com "Muda o escopo" igual a `sim`: tente cumprir o critério da spec ajustando só as tarefas (ou o plano, antes de elas existirem), nunca a spec, e registre o ajuste como decisão. Se a saída exigir mudar a spec, **PARE** e pergunte com o template `question`: sob o aval, a spec nunca muda sem o usuário.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Identificar a spec
- [ ] 3. Conferir os impedimentos
- [ ] 4. Aprovar
- [ ] 5. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill approve-spec
```

### 2. Identificar a spec

Para saber quais specs podem ser aprovadas, execute `vostok spec list refined` e considere só as linhas com arquivo em `refined/`. O rascunho de uma spec refinada também aparece na lista, com o mesmo ID.

Use a spec sem perguntar em qualquer um destes casos:

- O usuário a cita por ID, título ou arquivo.
- O pedido vem logo depois de a spec ser refinada ou ajustada nesta conversa.
- Existe uma única spec refinada.

Nos demais casos:

1. Nenhuma spec refinada: **PARE** e informe que não há specs refinadas para aprovar.
2. Mais de uma: **PARE** e pergunte qual aprovar, com o template `question`, com uma opção por spec (ID e título). Aceite também resposta livre. Não aprove nada antes da resposta.

Spec citada com status `draft`: **PARE** e informe que ela precisa ser refinada antes. Spec citada com status `approved`: **PARE** e informe que ela já está aprovada.

### 3. Conferir os impedimentos

Execute:

```bash
vostok spec approve validate <SPEC_ID>
```

O comando lista cada impedimento, sem alterar nada. Com impedimentos, **PARE** e responda com o template `blocker`:

| Impedimento | Como resolver |
|---|---|
| Problema de validação | Ajustar a spec com a skill `adjust-spec`. |
| Pendência aberta | Responder à pendência; o ajuste é feito com a skill `adjust-spec`. |
| Edição manual sem registro (inclusive spec sem `content_hash`) | Executar o comando indicado na saída (`vostok spec adjust record-manual`) ou pedir um ajuste. |

### 4. Aprovar

Execute:

```bash
vostok spec approve approve <SPEC_ID>
```

O comando confere os impedimentos de novo, muda o status para `approved`, grava `approved_at` e `approved_hash` e remove o rascunho. Numa spec com `changed_ids`, o comando a devolve a `planned`, sem plano novo, volta a `pending` as tarefas `pending` ou `approved` que cobrem os IDs, registra um ajuste (linha `ajuste`) nas `in_progress`, `executed`, `validating` ou `blocked` que os cobrem, lista as `done` que os cobrem sem mudá-las, grava em `extend_ids` os IDs cobertos só por tarefas `done` e indica `vostok plan extend` quando há IDs sem tarefa, mantém as demais e limpa `changed_ids`. Se ele falhar, **PARE** e responda com o template `blocker`, com a mensagem do comando.

### 5. Responder ao usuário

Responda com o template `completion`:

- **O que foi feito:** o ID e o caminho da spec aprovada e se o rascunho foi removido.
- **Verificação:** os comandos executados e o resultado.
- **Pendências:** informe que um ajuste na spec derruba a aprovação e que ela está pronta para a granularização (skill `plan-tasks`). Na reaprovação com `changed_ids`, informe que a spec voltou a `planned` sem plano novo ([approve-spec-05]).
- **Tarefas a refazer:** só na reaprovação com `changed_ids`, as tarefas listadas pelo comando em três grupos: refeitas (voltaram a `pending`: detalhar de novo pela skill `adjust-task` e aprovar pela `approve-task`), ajustadas (seguem em execução, sem nova aprovação, com as conferências de evidência derrubadas) e só avisadas (`done`, sem mudança: cobertas pelo plano de extensão). Sem tarefa que cubra os IDs, diga que nenhuma é refeita.
