---
name: create-project
description: "Cria um projeto acima da spec a partir da conversa: abre a pasta com vostok project new e preenche o brief e os insumos só com o que o usuário já disse, sem decompor nem refinar. Use quando o usuário pedir para criar, abrir ou registrar um projeto, uma iniciativa ou um conjunto de specs sobre um assunto, ou /create-project. Não use para decompor o projeto em specs (skill decompose-project) nem para criar uma spec avulsa (skill create-spec)."
allowed-tools: Read Edit Bash(vostok *)
metadata:
  version: "1.0.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok project list, vostok project new, vostok project research, vostok project status"
  templates: "templates/project/projeto.md templates/project/insumos.md templates/responses/question.md templates/responses/completion.md templates/responses/blocker.md"
---

# Criar projeto

Registra um assunto grande da conversa como um projeto em `draft`, com o brief e os insumos prontos para a decomposição em specs.

## Termos

- **Projeto:** a pasta `work/projects/PRJ-NNN/` criada pelo `vostok project new`, com status `draft`.
- **Brief:** o `projeto.md` do projeto: objetivo, escopo, fora do escopo e requisitos do projeto (`RP-NN`).
- **Insumo:** caminho, issue ou documento que o usuário indicou como base do projeto, listado em `insumos.md`.
- **Modo de pesquisa:** `informados` (só os insumos, o padrão) ou `ampliar` (pesquisa além dos insumos), gravado em `estado.yml`.
- **Conversa:** o pedido, as mensagens anteriores e os arquivos que o usuário citou.

## Regras

[create-project-01]: Só crie o projeto e preencha o brief e os insumos. Nunca decomponha, refine nem aprove nesta skill: a decomposição é da skill decompose-project.
[create-project-02]: Preencha só com o que o usuário disse. Organize e resuma, mas não invente requisitos, escopo nem insumos.
[create-project-03]: O modo de pesquisa fica `informados`. Só rode `vostok project research <PRJ_ID> ampliar --motivo "<frase do usuário>"` quando o usuário pedir pesquisa além dos insumos, com a frase dele como motivo.
[create-project-04]: Não edite `estado.yml`, `decomposicao.md` nem `correlacao.md`: o estado é do comando, e a decomposição e a correlação são das próximas etapas.
[create-project-05]: Seção sem informação na conversa fica com o texto do template, para a decomposição tratá-la como lacuna.
[create-project-06]: Não faça commit nem stage do projeto ([agent/boundaries-01], [agent/boundaries-02]).

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Reunir o assunto
- [ ] 3. Conferir os projetos existentes
- [ ] 4. Criar o projeto
- [ ] 5. Preencher o brief e os insumos
- [ ] 6. Gravar o modo de pesquisa
- [ ] 7. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill create-project
```

### 2. Reunir o assunto

Separe da conversa o que vai para cada parte: o objetivo, o escopo, o fora do escopo, os requisitos do projeto e os insumos (caminhos, issues e documentos citados pelo usuário).

Sem assunto na conversa (por exemplo, só `/create-project`): **PARE** e pergunte o assunto com o template `question`, com as opções "descrever o projeto numa mensagem (recomendada)" e "citar um arquivo ou issue com o assunto".

### 3. Conferir os projetos existentes

Execute:

```bash
vostok project list
```

Se já houver projeto com o mesmo assunto, **PARE** e pergunte com o template `question`, com as opções "usar o projeto existente (recomendada)" e "criar um projeto novo mesmo assim".

### 4. Criar o projeto

Escolha um título curto (até 60 caracteres), no idioma do projeto, sem ID, sem aspas e sem ponto final. Execute:

```bash
vostok project new "<título>"
```

A saída traz o ID (`PRJ-NNN`) e a pasta criada. Se o comando recusar, **PARE** e responda com o template `blocker`, com a mensagem dele.

### 5. Preencher o brief e os insumos

Preencha só com o que o usuário disse ([create-project-02]):

- `projeto.md`: troque a linha em itálico de `## Objetivo`, `## Escopo` e `## Fora do escopo` pelo conteúdo; em `## Requisitos do projeto`, troque a linha `| - | - |` por uma linha `| RP-NN | <requisito> |` por requisito, numerados a partir de `RP-01`.
- `insumos.md`: em `## Insumos`, troque a linha `| - | - | - | - |` por uma linha por insumo, com o número, o caminho, a issue ou o documento, o tipo e o uso dele no projeto.

Não mexa em `## Pendências` nem em `## Histórico de ajustes` ([create-project-04]).

### 6. Gravar o modo de pesquisa

Sem pedido de pesquisa além dos insumos, o modo segue `informados` e nada é executado. Com o pedido, execute, com a frase do usuário:

```bash
vostok project research <PRJ_ID> ampliar --motivo "<frase do usuário>"
```

Se o comando recusar, **PARE** e responda com o template `blocker`.

### 7. Responder ao usuário

Confira o projeto com `vostok project status <PRJ_ID>` e responda com o template `completion`:

- **O que foi feito:** o ID, a pasta do projeto, as partes preenchidas, as que ficaram com o texto do template e o modo de pesquisa.
- **Pendências:** "para decompor o projeto em specs, peça para decompor o PRJ-NNN (skill decompose-project)".

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. Formatos próprios desta skill:

Esta skill não tem formatos próprios.
