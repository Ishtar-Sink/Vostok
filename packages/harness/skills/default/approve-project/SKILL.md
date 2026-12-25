---
name: approve-project
description: "Aprova a decomposição de um projeto proposto, só a pedido do usuário: confere a decomposição com vostok project validate, roda vostok project approve, que cria uma spec em rascunho por spec proposta com o parent do projeto, e pergunta se as specs serão refinadas uma por vez ou todas juntas. Use quando o usuário pedir para aprovar a decomposição ou o projeto PRJ-NNN, ou disser que aprova o projeto. Não use para ajustar a decomposição (skill adjust-project)."
allowed-tools: Read Bash(vostok *)
metadata:
  version: "1.1.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok project list, vostok project status, vostok project validate, vostok project approve"
  templates: "templates/responses/question.md templates/responses/completion.md templates/responses/blocker.md"
---

# Aprovar projeto

Aprova a decomposição do projeto certo e cria as specs filhas em rascunho, uma por spec proposta, deixando registrada a versão aprovada.

## Termos

- **Proposto:** o projeto com status `proposed`, com a decomposição válida. É o único que pode ser aprovado.
- **Aprovado:** o projeto com status `approved`, com as specs filhas criadas e o ID de cada uma na coluna `Spec` de `decomposicao.md`.
- **Spec filha:** a spec em rascunho criada pela aprovação, com `parent` igual ao ID do projeto.
- **Impedimento:** o que impede a aprovação: status errado, problema de validação ou edição manual sem registro.

## Regras

[approve-project-01]: Só aprove a pedido do usuário. Nunca aprove por iniciativa própria, como parte de outro fluxo nem sob aval: a aprovação do projeto não tem caminho autônomo.
[approve-project-02]: Nunca aprove um projeto sobre o qual tenha dúvida de ser o correto. Na dúvida, pergunte (passo 2).
[approve-project-03]: Nunca edite `decomposicao.md`, `projeto.md` nem `estado.yml` nesta skill. Quem cria as specs e grava os IDs é o comando.
[approve-project-04]: Não resolva impedimentos por conta própria. Responda com o template `blocker`; correções na decomposição são feitas pela skill adjust-project.
[approve-project-05]: O `--version` leva a última versão mostrada ao usuário nesta conversa: a linha `Versão:` da resposta que mostrou a decomposição. Nunca calcule nem invente uma versão, e nunca use a que o usuário não viu.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Identificar o projeto
- [ ] 3. Conferir a decomposição
- [ ] 4. Aprovar
- [ ] 5. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill approve-project
```

### 2. Identificar o projeto

Use o projeto sem perguntar quando o usuário o cita por ID, título ou pasta, ou quando o pedido vem logo depois de o projeto ser decomposto ou ajustado nesta conversa. Senão, execute `vostok project list proposed`: com um único projeto, use-o; com nenhum, **PARE** e informe que não há projetos propostos; com mais de um, **PARE** e pergunte qual aprovar, com o template `question`.

Projeto citado em `draft`: **PARE** e informe que ele precisa ser decomposto antes (skill decompose-project). Projeto `approved` ou depois: **PARE** e informe que ele já foi aprovado.

### 3. Conferir a decomposição

Execute:

```bash
vostok project validate <PRJ_ID>
```

Sem problemas, a última linha é `Versão: <hash>`. Com problemas, **PARE** e responda com o template `blocker`, indicando o ajuste pela skill adjust-project.

### 4. Aprovar

Só aprove a pedido do usuário ([approve-project-01]). Escolha a versão ([approve-project-05]):

- **Mostrada na conversa:** use a última versão mostrada ao usuário para este projeto, mesmo que o passo 3 tenha impresso outra.
- **Sem a versão mostrada na conversa** (conversa nova ou compactada): **PARE**, mostre o resumo da decomposição (cada `P-NN` com o título e os `RP` cobertos), termine com a linha `Versão: <hash>` do passo 3 e pergunte de novo, com o template `question`, se o usuário aprova. Só aprove depois da resposta.

Execute:

```bash
vostok project approve <PRJ_ID> --version <hash>
```

Com a recusa `a versão <hash> não é a atual`, a decomposição mudou depois de mostrada: não repita com a versão nova por conta própria. Volte ao passo 3, mostre o resumo de novo, terminando com a versão nova, e pergunte outra vez.

O comando cria uma spec em rascunho por spec proposta, com `parent` igual ao projeto e o rascunho preenchido com o objetivo, a fronteira, os `RP` cobertos e as dependências, grava o ID de cada spec em `decomposicao.md` e muda o projeto para `approved`.

Com a recusa por edição manual sem registro, **PARE** e responda com o template `blocker`: a edição é registrada pela skill adjust-project, com `vostok project adjust record-manual <PRJ_ID>`. Com outra recusa, **PARE** e responda com o template `blocker`, com a mensagem do comando.

### 5. Responder ao usuário

Execute `vostok project status <PRJ_ID>` e responda com o template `completion`:

- **O que foi feito:** o ID do projeto e as specs criadas, uma por linha, com o `P-NN` de origem.
- **Verificação:** os comandos executados e o resultado.

Em seguida, pergunte com o template `question` como refinar as specs filhas, com as opções "todas juntas, numa rodada do projeto (skill refine-project) (recomendada)" e "uma por vez (skill refine-spec)".

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. Formatos próprios desta skill:

Esta skill não tem formatos próprios.
