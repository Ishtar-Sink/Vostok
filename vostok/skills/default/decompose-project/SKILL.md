---
name: decompose-project
description: "Decompõe um projeto em rascunho em specs propostas: investiga só os insumos informados, escreve em decomposicao.md uma spec proposta P-NN por linha e as perguntas do projeto, valida com vostok project validate e marca o projeto como proposto. Use quando o usuário pedir para decompor, quebrar ou dividir um projeto em specs, ou propor as specs de um projeto PRJ-NNN. Não use para ajustar uma decomposição proposta (skill adjust-project) nem para aprová-la (skill approve-project)."
allowed-tools: Read Edit Bash(vostok *)
metadata:
  version: "1.1.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok project list, vostok project status, vostok project round, vostok project validate, vostok project mark-proposed, vostok project plan, vostok decision answer"
  templates: "templates/project/decomposicao.md templates/responses/question.md templates/responses/completion.md templates/responses/blocker.md"
---

# Decompor projeto

Transforma o brief de um projeto em `draft` numa decomposição válida: as specs propostas, com fronteira, cobertura e dependências, e as perguntas do projeto, deixando o projeto `proposed` para a revisão do usuário.

## Persona

Esta skill atua como Planejador, carregada(s) no passo 1 pelo `vostok context load`. Ao terminar, inclusive numa parada, o chat volta à persona Coordenador; nenhum estado de persona ativa é gravado.

## Termos

- **Brief:** o `projeto.md` do projeto, com os requisitos do projeto (`RP-NN`).
- **Spec proposta:** uma linha `P-NN` de `## Specs propostas` em `decomposicao.md`. Vira spec só na aprovação (skill approve-project).
- **Fronteira:** a coluna `Fora`: o que a spec proposta não faz, para não invadir as vizinhas.
- **Pergunta do projeto:** dúvida que afeta mais de uma spec proposta ou a própria decomposição, em `## Perguntas do projeto`.
- **Modo de pesquisa:** o `research` de `estado.yml`: `informados` (só os insumos) ou `ampliar`.
- **Rodada:** uma mensagem com as perguntas abertas do projeto, seguida da resposta do usuário.

## Regras

[decompose-project-01]: Só decomponha projeto em `draft`. Não crie specs nesta skill: quem cria é o `vostok project approve`, na skill approve-project.
[decompose-project-02]: Com `research: informados`, investigue só nos insumos de `insumos.md`; não busque outras opções sem o modo `ampliar`, gravado pelo `vostok project research` com a frase do usuário.
[decompose-project-03]: Antes de cada rodada de perguntas, rode `vostok project round <PRJ_ID> decompose`. Com a recusa, não faça a rodada: **PARE** e leve o que sobrou como pendência do projeto.
[decompose-project-04]: Todo `RP-NN` do brief é coberto por ao menos uma spec proposta. Não crie requisitos do projeto: o que não está no brief e não veio do usuário é inferência e aparece na resposta.
[decompose-project-05]: Dividir, juntar ou retirar specs só a pedido do usuário. Você apenas sugere, na resposta, sem aplicar.
[decompose-project-06]: Grave cada resposta do usuário com `vostok decision answer <PRJ_ID> --pergunta "<pergunta>" --resposta "<resposta>"` e nunca repita uma pergunta que já tem resposta vigente sem um fato novo.
[decompose-project-07]: Não edite `estado.yml` nem o `## Histórico de ajustes` de `projeto.md`: só os comandos os alteram.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Identificar o projeto
- [ ] 3. Investigar os insumos
- [ ] 4. Propor as specs
- [ ] 5. Rodada de perguntas do projeto
- [ ] 6. Validar e marcar como proposto
- [ ] 7. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill decompose-project --persona planejador
```

### 2. Identificar o projeto

Use o projeto citado pelo usuário (ID, título ou pasta). Sem citação, execute `vostok project list draft`: com um único projeto, use-o; sem nenhum, **PARE** e informe que não há projetos em `draft`; com mais de um, **PARE** e pergunte qual decompor, com o template `question`, uma opção por projeto.

Execute `vostok project status <PRJ_ID>`. Status diferente de `draft`: **PARE** e informe o status; um projeto `proposed` é ajustado pela skill adjust-project.

### 3. Investigar os insumos

Leia `projeto.md`, `insumos.md` e `estado.yml` do projeto. Depois leia os insumos listados e, só com `research: ampliar`, outras fontes que o assunto pedir ([decompose-project-02]). Anote o que cada insumo mostrou. Não altere nenhum arquivo neste passo.

### 4. Propor as specs

Em `decomposicao.md`, troque a linha de traços de `## Specs propostas` por uma linha por spec proposta, com as colunas do contrato:

```
| ID | Título | Tipo | Objetivo | Fora | Cobre | Depende de | Onda | Spec |
```

- **ID:** `P-01`, `P-02`, ... na ordem em que aparecem.
- **Tipo:** `feature`, `improvement`, `fix`, `study` ou `analysis`.
- **Cobre:** os `RP-NN` do brief, separados por vírgula.
- **Depende de:** os `P-NN` de que a spec depende, ou `-`.
- **Onda:** o número da onda pelas dependências, a partir de 1.
- **Spec:** sempre `-`; o ID é gravado pela aprovação.

Para cada parte do projeto, decida se ela é uma spec ou uma tarefa de estudo dentro de outra spec: o que não entrega resultado próprio nem tem critério de aceite separado não vira spec. Se uma spec proposta parecer grande ou pequena demais, sugira dividir ou juntar na resposta, sem aplicar ([decompose-project-05]).

Em `## Perguntas do projeto`, troque a linha de traços por uma linha por pergunta: número, pergunta, os `P-NN` que ela toca e o status `aberta`.

### 5. Rodada de perguntas do projeto

Sem perguntas abertas, vá para o passo 6.

Com perguntas, antes de enviá-las, execute:

```bash
vostok project round <PRJ_ID> decompose
```

Com a recusa (teto de `project_rounds.decompose` atingido), não envie a rodada: as perguntas abertas viram pendências do projeto, em `## Pendências` de `projeto.md`, e siga para o passo 6. Sem recusa, envie numa única mensagem todas as perguntas abertas, com o template `question`, e **PARE** até a resposta. Tire da rodada as perguntas com resposta vigente em `work/decisoes/<PRJ_ID>.md`.

Ao receber as respostas, grave cada uma com `vostok decision answer <PRJ_ID> --pergunta "<pergunta>" --resposta "<resposta>"`, aplique-as em `decomposicao.md` e mude o status da pergunta para `respondida`. Com perguntas novas, repita este passo.

### 6. Validar e marcar como proposto

Execute:

```bash
vostok project validate <PRJ_ID>
```

O comando lista todos os problemas sem alterar nada: `RP` sem spec, `P-NN` repetido, tipo inválido e dependência em ciclo. Corrija `decomposicao.md` e execute de novo até passar. Se continuar falhando, **PARE** e responda com o template `blocker`.

Com a decomposição válida, execute:

```bash
vostok project mark-proposed <PRJ_ID>
```

O comando grava o hash de `decomposicao.md` e muda o projeto para `proposed`.

### 7. Responder ao usuário

Execute `vostok project plan <PRJ_ID>` e responda com o template `completion`:

- **O que foi feito:** o projeto, o número de specs propostas, a ordem em ondas do `project plan` e as inferências.
- **Sugestões:** dividir ou juntar specs, sem aplicar ([decompose-project-05]).
- **Pendências:** as perguntas que viraram pendências do projeto e, ao fim, "para ajustar, peça um ajuste da decomposição (skill adjust-project); para aprovar, peça para aprovar o PRJ-NNN (skill approve-project)".
- **Versão:** Termine a resposta com a linha `Versão: <hash>` impressa pelo `vostok project mark-proposed`, copiada sem mudar nem recalcular. Ela é a última linha.

Esta resposta encerra a persona da skill: o chat volta à persona Coordenador.

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. Formatos próprios desta skill:

Esta skill não tem formatos próprios.
