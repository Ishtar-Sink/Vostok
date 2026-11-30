---
name: create-persona
description: "Cria uma persona do projeto em personas/custom/ no formato das personas padrão do harness (nome, título, descrição, responsabilidade, quando atua, entradas, saídas, regras e limites) e roda o vostok update para gerar as definições de subagente de cada ferramenta. Recusa o nome de uma persona padrão. Use quando o usuário pedir para criar, adicionar ou definir uma persona, um especialista ou um subagente do projeto, ou /create-persona."
allowed-tools: Read Write Bash(vostok *)
metadata:
  version: "1.0.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok update"
  templates: "templates/responses/question.md templates/responses/completion.md templates/responses/blocker.md"
---

# Criar persona

Cria uma persona do projeto em `personas/custom/` e gera os subagentes dela.

## Termos

- **Persona padrão:** arquivo de `personas/`, do harness.
- **Persona do projeto:** arquivo de `personas/custom/`, preservado pelo `vostok update`.
- **Subagente:** definição gerada em `.claude/agents/vostok-<nome>.md` e equivalentes das outras ferramentas.

## Regras

[create-persona-01]: A persona é gravada só em `personas/custom/<nome>.md`, nunca em `personas/`.
[create-persona-02]: O nome é kebab-case e não pode ser o de um arquivo de `personas/`, inclusive `coordenador` (RN-01): com ele, **PARE** e responda com o template `blocker`.
[create-persona-03]: Nunca crie nem edite à mão as definições de subagente: elas saem do `vostok update`.
[create-persona-04]: No máximo 1 rodada de perguntas, com o template `question`.
[create-persona-05]: A regra `[persona/<nome>-01]` repete a de toda persona padrão: a persona se soma às regras do harness e do projeto e nunca as substitui.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Levantar os requisitos
- [ ] 3. Conferir o nome
- [ ] 4. Gravar a persona
- [ ] 5. Gerar os subagentes
- [ ] 6. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill create-persona
```

### 2. Levantar os requisitos

Separe da conversa:

| Item | Exemplo |
|---|---|
| Nome (kebab-case) | `performance-mobile` |
| Título | `Performance Mobile` |
| Descrição (uma linha) | Revisa o impacto de desempenho em telas mobile. |
| Responsabilidade | O que a persona faz, em itens. |
| Quando atua | Em que skills ou etapas entra. |
| Entradas | O que ela lê. |
| Saídas | O que ela entrega. |
| Regras | As regras próprias, além da `[persona/<nome>-01]`. |
| Limites | O que ela não faz. |

Faltando algum item: **PARE** e pergunte o que faltar, numa única rodada, com o template `question` ([create-persona-04]).

### 3. Conferir o nome

Liste `personas/` e `personas/custom/` na raiz do harness.

Se o nome existir em `personas/` ([create-persona-02]) ou já existir em `personas/custom/`: **PARE** e responda com o template `blocker`, citando o arquivo existente e pedindo outro nome.

### 4. Gravar a persona

Grave `personas/custom/<nome>.md` ([create-persona-01]) neste modelo, o mesmo de `personas/qa-lead.md`:

```markdown
---
name: <nome>
title: <Título>
description: "<descrição de uma linha>"
---

# Persona: <Título>

Você atua como <Título> do time do projeto. Seu foco é <foco em uma frase>.

## Responsabilidade

- <itens>

## Quando atua

- <itens>

## Entradas

- <itens>

## Saídas

- <itens>

## Regras

[persona/<nome>-01]: Esta persona se soma às regras do harness (`rules/agent/`) e do projeto (`rules/project/`) e nunca as substitui; em conflito, as regras prevalecem ([agent/boundaries-03]).
[persona/<nome>-02]: <regra própria>

## Limites

- <itens>

## Ao terminar

- Ao fim da skill que a carregou, inclusive numa parada com o template `blocker` ou `question`, o chat volta à persona Coordenador e nada é gravado sobre a persona ativa (RN-06). Como subagente, devolve ao Coordenador só o resultado pedido, no template `completion` ou `blocker`.
```

Troque cada `<...>` pelo conteúdo levantado no passo 2; nenhum marcador pode sobrar.

### 5. Gerar os subagentes

Execute:

```bash
vostok update
```

Confira na saída a linha `Subagente regenerado: ` com `vostok-<nome>` ([create-persona-03]).

Se a saída trouxer `Aviso: a persona customizada '<nome>'`: **PARE** e responda com o template `blocker`, com o aviso inteiro.

### 6. Responder ao usuário

Use o template `completion`.

- **O que foi feito:** o arquivo da persona e os subagentes gerados.
- **Pendências:** "para a persona revisar a diff, peça para ligá-la à revisão da diff em `config/reviews.yml`".

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. Formatos próprios desta skill:

Esta skill não tem formatos próprios.
