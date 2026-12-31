---
name: approve-spec
description: "Aprova uma especificação (spec) refinada, com status refined. Confere se a spec está válida, sem pendências abertas e sem edições manuais sem registro, muda o status para approved, grava a versão aprovada para a granularização e remove o rascunho. Use quando o usuário pedir para aprovar uma spec, disser que aprova ou que a spec está aprovada, ou citar um ID como SPEC-001 para aprovação."
allowed-tools: Read Bash(vostok *)
metadata:
  version: "1.1.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok spec candidates, vostok spec next, vostok spec impact, vostok spec approve validate, vostok spec approve approve"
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
[approve-spec-06]: O `--version` leva a última versão mostrada ao usuário nesta conversa: a linha `Versão:` da resposta que mostrou a spec. Nunca calcule nem invente uma versão, e nunca use a que o usuário não viu.

## Sob o aval

Vale só com o aval da condução autônoma dado pelo usuário. As instruções ficam no bloco "# Sob o aval" que o `vostok context load --skill approve-spec` imprime quando há aval ativo, com os itens numerados que as regras desta skill citam. Sem o aval, a skill segue como nas regras acima.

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

Execute `vostok spec candidates approve-spec`, com o ID no fim quando o usuário cita a spec (ID, título ou arquivo) ou o pedido vem logo depois de ela ser refinada ou ajustada nesta conversa. A saída 4 não é erro.

- Saída 0: use a spec indicada, sem perguntar.
- Saída 4 ou recusa: **PARE**, informe o status e o que a saída diz (`draft` precisa ser refinada antes; `approved` já está aprovada). Com mais de um candidato, pergunte qual aprovar, com o template `question`, uma opção por spec (ID e título), aceitando resposta livre. Não aprove nada antes da resposta.

### 3. Conferir os impedimentos

Execute:

```bash
vostok spec next <SPEC_ID>
```

As saídas 3 e 4 não são erro. Há impedimento quando a saída traz `Falta:` ou manda rodar `record-manual`: **PARE** e responda com o template `blocker`. Revisão sem registro não impede a aprovação: cite-a na resposta.

| Impedimento | Como resolver |
|---|---|
| Problema de validação | Ajustar a spec com a skill `adjust-spec`. |
| Pendência aberta | Responder à pendência; o ajuste é feito com a skill `adjust-spec`. |
| Edição manual sem registro (inclusive spec sem `content_hash`) | Executar o comando indicado na saída (`vostok spec adjust record-manual`) ou pedir um ajuste. |

### 4. Aprovar

Escolha a versão ([approve-spec-06]):

- **Mostrada na conversa:** use a última versão mostrada ao usuário para esta spec.
- **Sem a versão mostrada na conversa** (conversa nova ou compactada): execute `vostok spec approve validate <SPEC_ID>`, **PARE**, mostre o resumo da spec (ID, título, objetivo, critérios de aceite e, na reaprovação, a saída de `vostok spec impact <SPEC_ID>`), termine com a linha `Versão: <hash>` impressa e pergunte de novo, com o template `question`, se o usuário aprova. Só aprove depois da resposta.
- **Sob o aval:** use a versão impressa por `vostok spec approve validate <SPEC_ID>`, no mesmo fluxo.

Execute:

```bash
vostok spec approve approve <SPEC_ID> --version <hash>
```

Com a recusa `a versão <hash> não é a atual`, o conteúdo mudou depois de mostrado: não repita com a versão nova por conta própria. Execute `vostok spec approve validate <SPEC_ID>`, mostre o resumo de novo, terminando com a versão nova, e pergunte outra vez.

O comando confere os impedimentos, muda o status para `approved`, grava `approved_at` e `approved_hash` e remove o rascunho. Numa spec com `changed_ids`, o comando a devolve a `planned`, sem plano novo, volta a `pending` as tarefas `pending` ou `approved` que cobrem os IDs, registra um ajuste (linha `ajuste`) nas `in_progress`, `executed`, `validating` ou `blocked` que os cobrem, lista as `done` que os cobrem sem mudá-las, grava em `extend_ids` os IDs cobertos só por tarefas `done` e indica `vostok plan extend` quando há IDs sem tarefa, mantém as demais e limpa `changed_ids`. Em outra falha, **PARE** e responda com o template `blocker`, com a mensagem do comando.

### 5. Responder ao usuário

Responda com o template `completion`:

- **O que foi feito:** o ID e o caminho da spec aprovada e se o rascunho foi removido.
- **Verificação:** os comandos executados e o resultado.
- **Pendências:** informe que um ajuste na spec derruba a aprovação e que ela está pronta para a granularização (skill `plan-tasks`). Na reaprovação com `changed_ids`, informe que a spec voltou a `planned` sem plano novo ([approve-spec-05]).
- **Tarefas a refazer:** só na reaprovação com `changed_ids`, as tarefas listadas pelo comando em três grupos: refeitas (voltaram a `pending`: detalhar de novo pela skill `adjust-task` e aprovar pela `approve-task`), ajustadas (seguem em execução, sem nova aprovação, com as conferências de evidência derrubadas) e só avisadas (`done`, sem mudança: cobertas pelo plano de extensão). Sem tarefa que cubra os IDs, diga que nenhuma é refeita.
