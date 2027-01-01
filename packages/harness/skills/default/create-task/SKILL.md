---
name: create-task
description: "Cria uma tarefa avulsa (QT-NNN), para um trabalho pequeno, sem spec e sem plano: cria com vostok task new, detalha os arquivos da tarefa, valida, confere com o usuário os três sinais de promoção a spec e, com a decisão dele, aprova a tarefa ou a promove a spec. Use quando o usuário pedir para criar, abrir ou registrar uma tarefa avulsa ou uma tarefa sem spec, ou /create-task. Não use para uma spec (skill create-spec) nem para tarefas de uma spec planejada (skills approve-plan e adjust-task)."
allowed-tools: Read Edit Write Glob Grep Bash AskUserQuestion
metadata:
  version: "1.2.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok task new, vostok task detail validate, vostok task approve approve, vostok task promote"
  templates: "templates/responses/question.md templates/responses/blocker.md templates/responses/completion.md"
---

# Criar tarefa avulsa

Registra um trabalho pequeno como tarefa avulsa, detalhada e aprovada, sem spec nem plano, ou a promove a spec quando ela se mostra maior.

## Termos

- **Tarefa avulsa:** a pasta `vostok/work/tasks/QT-NNN/`, no formato das tarefas, sem spec, plano, onda nem dependências.
- **Sinais de promoção:** os três sinais de que o trabalho pede uma spec.
  - `mais de um dia de trabalho`: o trabalho não cabe num dia.
  - `mais de um grupo de arquivos`: "Mudar" toca partes diferentes do projeto.
  - `decisão de produto em aberto`: falta uma escolha que só o usuário faz.
- **Promoção:** a avulsa vira um rascunho de spec, com tudo o que já foi escrito, e não é mais executada.

## Regras

[create-task-01]: Só crie uma avulsa a pedido do usuário, uma por pedido.
[create-task-02]: O `--request` leva as palavras do usuário. Não invente requisito.
[create-task-03]: Nunca edite `estado.yml` nem `registro.md`. No `README.md`, edite só o texto de "Pronto quando" e, a pedido do usuário, o de "Pedido".
[create-task-04]: Não implemente nem inicie a tarefa nesta skill.
[create-task-05]: Aprovar ou promover é decisão do usuário. Nunca rode nenhum dos dois sem a resposta dele, e a promoção leva as palavras dele em `--pedido`.
[create-task-06]: Os comandos `vostok task detail ready`, `brief` e `record` são de spec e não valem para a avulsa. Dela, só o `vostok task detail validate`.
[create-task-07]: Não faça commit nem stage ([agent/boundaries-01], [agent/boundaries-02]).

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Reunir o pedido
- [ ] 3. Criar a avulsa
- [ ] 4. Detalhar a avulsa
- [ ] 5. Validar
- [ ] 6. Conferir os sinais com o usuário
- [ ] 7. Aprovar ou promover
- [ ] 8. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill create-task
```

### 2. Reunir o pedido

Separe da conversa:

- o título, com até 60 caracteres, que diz o resultado esperado;
- o pedido, nas palavras do usuário;
- o critério de pronto, que dê para conferir.

Sem assunto na conversa, **PARE** e pergunte com o template `question`.

### 3. Criar a avulsa

Execute:

```bash
vostok task new "<título>" --request "<pedido>"
```

A saída traz o `QT-NNN` e a pasta. Se o comando recusar, **PARE** e responda com o template `blocker`, com a mensagem dele.

### 4. Detalhar a avulsa

Investigue no projeto o que a tarefa precisa. Depois:

1. No `README.md` da pasta, troque a variável de "Pronto quando" pelo critério de pronto.
2. A avulsa nova é tarefa com `flow: 2` no `estado.yml`: escreva `execucao.md` (com `Decisões`), `verificacao.md` e `criterios.md`; escreva `executivo.md` e `tecnico.md` completos, uma vez só, e não escreva o `entrega.md`, que é da execução. A avulsa antiga, sem `flow: 2`, não tem `Decisões`. Use os formatos de `approve-plan/references/formatos.md`, carregado no passo 1. A avulsa não tem spec: os critérios e as evidências não citam IDs de requisito.
3. Rode cada comando de "Baseline" uma vez e confira que ele funciona.

**Subtarefas:** divida só a tarefa com mais de um ciclo de teste (teste que falha, código, teste que passa), em duas ou mais; com um ciclo só, não escreva a subseção. A lista vai em `### Subtarefas`, depois de "Passos" no `execucao.md`: `SUB-NN: título`, `Descrição:` (obrigatória, logo depois do título, uma linha que diz o que muda para quem usa), `Teste:` e `Arquivos do teste:` (ou `Prova:` e `Motivo:`) e `Passos:`, no formato de `approve-plan/references/formatos.md`. Na execução, uma por vez: teste, `vostok task subtask red QT-NNN`, código e `vostok task subtask green QT-NNN --delivery "<frase>"`.

### 5. Validar

Execute:

```bash
vostok task detail validate QT-NNN
```

O comando confere os arquivos e imprime os três sinais de promoção. Com problemas, corrija e valide de novo; na terceira recusa, **PARE** e responda com o template `blocker`. Toda edição depois da validação pede validar de novo.

### 6. Conferir os sinais com o usuário

Decida se cada um dos três sinais está presente. Depois, **PARE** e pergunte pelo AskUserQuestion, explicando por que cada sinal está ou não presente, em linguagem simples. A explicação vai na própria pergunta, não só no texto do chat.

A sugestão vem primeiro, marcada com `(Recomendado)`:

- sem nenhum sinal presente, "Aprovar como tarefa avulsa (Recomendado)" e depois "Promover a spec";
- com algum sinal presente, "Promover a spec (Recomendado)" e depois "Aprovar como tarefa avulsa".

Uma evidência com `Tempo-limite` acima de 120, ou 0, também entra na pergunta. Sem o AskUserQuestion na ferramenta, use o template `question`.

### 7. Aprovar ou promover

Com a decisão de aprovar, execute:

```bash
vostok task approve approve QT-NNN
```

O próximo passo é a skill `execute-task`, a pedido do usuário.

Com a decisão de promover, execute:

```bash
vostok task promote QT-NNN --reason "<porquê>" --pedido "<palavras do usuário>"
```

O próximo passo é a skill `refine-spec`, a pedido do usuário.

Se o usuário pedir uma mudança, edite a avulsa, volte ao passo 5 e pergunte de novo. Se um dos comandos recusar, **PARE** e responda com o template `blocker`, com a mensagem dele.

### 8. Responder ao usuário

Responda com o template `completion`: o ID, a pasta, a decisão e o próximo pedido em linguagem natural, como "executa a QT-NNN" ou "refina a SPEC-NNN".

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`.

Esta skill não tem formatos próprios.
