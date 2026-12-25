---
name: cancel-spec
description: "Cancela uma especificação (spec) de draft a planned que não vai seguir, só a pedido do usuário: confirma o motivo com ele, executa vostok spec cancel com o motivo, que arquiva a spec em work/.archive/ sem documentos finais e revoga o aval, e, quando há tarefa em execução, mostra os arquivos do rollback e só o aplica com a confirmação do usuário. Use quando o usuário pedir para cancelar, descartar ou abandonar uma spec, ou /cancel-spec. Não use para spec implementada, que segue pela skill finalize-spec."
allowed-tools: Read Bash(vostok *)
metadata:
  version: "1.1.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok spec list, vostok spec cancel"
  templates: "templates/responses/question.md templates/responses/blocker.md templates/responses/completion.md"
---

# Cancelar spec

Tira do caminho uma spec que não vai seguir: arquiva com o motivo registrado, sem documentos finais e sem deixar pendência falsa no projeto.

## Termos

- **Spec cancelável:** spec com status `draft`, `refined`, `approved` ou `planned`.
- **Motivo:** o texto do usuário gravado em `cancel_reason`.
- **Arquivo:** `work/.archive/<SPEC_ID>/`, com a spec, as tarefas, o plano e as decisões, sem `docs/`.
- **Rollback:** volta ao `baseline_commit` os arquivos do Mudar das tarefas da spec com mudança sem commit e remove os que elas criaram.

## Regras

[cancel-spec-01]: Só cancele a pedido do usuário, com a spec citada ou confirmada por ele. Nunca cancele uma spec por iniciativa própria, nem como parte de outro fluxo nem sob o aval de condução (RN-02).
[cancel-spec-02]: O motivo vem do usuário e é confirmado por ele antes do comando; nunca invente nem resuma o motivo sem a confirmação (RN-01, RF-15).
[cancel-spec-03]: Nunca aplique o rollback sem a confirmação do usuário, dada depois de ver a lista de arquivos do --rollback (RN-02, RF-16).
[cancel-spec-04]: O rollback é só o do vostok spec cancel; não use git checkout, git restore, git reset nem rm para desfazer arquivos (RN-04).
[cancel-spec-05]: Spec implemented segue pela skill finalize-spec; spec archived ou cancelled já terminou e não é cancelada.
[cancel-spec-06]: Não faça commit nem stage ([agent/boundaries-01], [agent/boundaries-02]).
[cancel-spec-07]: A confirmação do rollback leva em `--version` a última versão mostrada ao usuário nesta conversa, a da lista que ele viu. Nunca calcule nem invente uma versão, e nunca use a que o usuário não viu.

## Checklist

- [ ] 1. Carregar o contexto
- [ ] 2. Identificar a spec
- [ ] 3. Confirmar o motivo
- [ ] 4. Cancelar
- [ ] 5. Listar o rollback
- [ ] 6. Confirmar o rollback
- [ ] 7. Responder ao usuário

## Passos

### 1. Carregar o contexto

```bash
vostok context load --skill cancel-spec
```

### 2. Identificar a spec

Use a spec citada pelo usuário. Sem citação, execute `vostok spec list` e **PARE**: pergunte qual com o template `question`.

Com spec `implemented`, `archived` ou `cancelled`, **PARE** e responda com o template `blocker`, indicando a skill `finalize-spec` ou que a spec já terminou.

### 3. Confirmar o motivo

**PARE** e pergunte com o template `question`, mostrando o ID, o título e o motivo tirado das palavras do usuário, com as opções "cancelar com este motivo (recomendada)" e "escrever outro motivo". Sem motivo na conversa, peça o motivo.

### 4. Cancelar

```bash
vostok spec cancel <SPEC_ID> --motivo "<motivo>"
```

No sucesso, siga para o passo 7. Na recusa por tarefa em execução, siga para o passo 5. Em qualquer outra recusa, **PARE** e responda com o template `blocker` e a mensagem do comando.

### 5. Listar o rollback

```bash
vostok spec cancel <SPEC_ID> --rollback
```

O comando não muda nada e lista as tarefas em execução e os arquivos. A saída traz a linha `Versão: <hash>`. Com `Nenhum arquivo` na saída, não há o que confirmar: volte ao passo 4.

### 6. Confirmar o rollback

**PARE** e pergunte com o template `question`, mostrando a lista inteira do passo 5 e os avisos de arquivos fora do rollback, com as opções "aplicar o rollback e cancelar (recomendada)" e "não cancelar agora". Termine a resposta com a linha `Versão: <hash>` da lista mostrada.

Sem a versão mostrada na conversa (conversa nova ou compactada), volte ao passo 5, mostre a lista de novo com a versão atual e pergunte outra vez antes de aplicar.

Só com a primeira resposta, execute:

```bash
vostok spec cancel <SPEC_ID> --rollback --confirm --version <hash>
```

e volte ao passo 4 com o mesmo motivo. Com a segunda, encerre sem mudar nada.

Com a recusa `a versão <hash> não é a atual`, os arquivos mudaram depois da lista: não repita com a versão nova por conta própria. Volte ao passo 5, mostre a lista nova, terminando com a versão nova, e pergunte outra vez.

### 7. Responder ao usuário

Responda com o template `completion`: o caminho do arquivo, o motivo, o aval revogado quando havia e os arquivos desfeitos no rollback, se houve.

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`.

Esta skill não tem formatos próprios.
