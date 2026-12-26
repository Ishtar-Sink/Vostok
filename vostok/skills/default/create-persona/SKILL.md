---
name: create-persona
description: "Cria uma persona do projeto em personas/custom/ no formato das personas padrão do harness (nome, título, descrição, responsabilidade, quando atua, entradas, saídas, regras e limites) com o vostok persona create e gera os subagentes dela em cada ferramenta com o vostok persona finalize. Recusa o nome de uma persona padrão. Use quando o usuário pedir para criar, adicionar ou definir uma persona, um especialista ou um subagente do projeto, ou /create-persona."
allowed-tools: Read Bash(vostok *)
metadata:
  version: "1.1.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok persona create, vostok persona finalize"
  templates: "templates/responses/question.md templates/responses/completion.md templates/responses/blocker.md"
---

# Criar persona

Cria uma persona do projeto em `personas/custom/` e gera os subagentes dela.

## Termos

- **Persona padrão:** arquivo de `personas/`, do harness.
- **Persona do projeto:** arquivo de `personas/custom/`, preservado pelo `vostok update`.
- **Subagente:** definição gerada em `.claude/agents/vostok-<nome>.md` e equivalentes das outras ferramentas.

## Regras

[create-persona-01]: A persona é criada só com o `vostok persona create`, que grava `personas/custom/<nome>.md`; nunca escreva o arquivo à mão nem em `personas/`.
[create-persona-02]: O nome é kebab-case e não pode ser o de uma persona existente. Quem confere é o comando: com a recusa de nome, **PARE** e responda com o template `blocker`, com a mensagem dele.
[create-persona-03]: Nunca crie nem edite à mão as definições de subagente: elas saem do `vostok persona finalize`.
[create-persona-04]: No máximo 1 rodada de perguntas, com o template `question`.
[create-persona-05]: A regra `[persona/<nome>-01]` é gravada pelo comando; em `regras` vão só as regras próprias.
[create-persona-06]: Siga o `Próximo:` de cada comando. Com `Parar:`, faça o que ele diz antes de continuar. Os códigos 3 (trabalho do agente) e 4 (decisão do usuário) não são erro; o 1 é erro, com o `Próximo:` impresso antes do `Erro:`.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Levantar os requisitos
- [ ] 3. Criar a persona
- [ ] 4. Gerar os subagentes
- [ ] 5. Responder ao usuário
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
| Foco (uma frase) | Desempenho em telas mobile. |
| Responsabilidade | O que a persona faz, em itens. |
| Quando atua | Em que skills ou etapas entra. |
| Entradas | O que ela lê. |
| Saídas | O que ela entrega. |
| Regras | As regras próprias, além da `[persona/<nome>-01]`. |
| Limites | O que ela não faz. |

Faltando algum item: **PARE** e pergunte o que faltar, numa única rodada, com o template `question` ([create-persona-04]).

### 3. Criar a persona

Passe os campos do passo 2 em YAML na entrada padrão:

```bash
vostok persona create <nome> <<'YAML'
titulo: "<Título>"
descricao: "<uma linha>"
foco: "<uma frase>"
responsabilidade: ["<item>"]
quando_atua: ["<item>"]
entradas: ["<item>"]
saidas: ["<item>"]
regras: ["<regra própria>"]
limites: ["<item>"]
YAML
```

Sem regras próprias, omita a linha `regras`. Campo faltando na recusa: complete o YAML com o que o usuário disse (ou pergunte, se não houve a rodada) e rode de novo. Aceito, siga o `Próximo:`.

### 4. Gerar os subagentes

Execute o comando do `Próximo:`:

```bash
vostok persona finalize <nome>
```

Ele gera só os subagentes dessa persona e lista os arquivos. Com `Parar:` ou erro, responda com o template `blocker`, com a saída inteira.

### 5. Responder ao usuário

Use o template `completion`.

- **O que foi feito:** o arquivo da persona e os subagentes gerados.
- **Pendências:** "para a persona revisar a diff, peça para ligá-la à revisão da diff em `config/reviews.yml`".

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. Formatos próprios desta skill:

Esta skill não tem formatos próprios.
