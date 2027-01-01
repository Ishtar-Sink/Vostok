---
name: accept-story
description: "Leva ao usuário o aceite ou a recusa de uma história pronta de uma especificação (spec): escolhe a história com vostok story list, mostra com vostok story show o que ela prometeu, as provas de cada critério e os prints ainda não olhados, pergunta e só grava a decisão que o usuário deu, com vostok story accept e a versão mostrada ou com vostok story reject, o motivo e as tarefas que voltam a ser corrigidas. Use quando o usuário pedir para aceitar, recusar ou conferir uma história, como \"aceito a STO-01\" ou \"recusa a STO-02 da SPEC-NNN\", quando uma história ficar pronta para o aceite ou quando a condução parar aguardando o aceite. Não use para conferir as evidências de uma tarefa (skill review-evidence)."
allowed-tools: Read Bash(vostok *)
metadata:
  version: "1.0.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok story list, vostok story show, vostok story accept, vostok story reject, vostok task oracle list, vostok commit check"
  templates: "templates/responses/question.md templates/responses/blocker.md templates/responses/completion.md"
---

# Aceitar história

Mostra ao usuário uma história pronta, com o que ela prometeu e as provas, e grava a decisão que ele tomar: aceitar, ou recusar com o motivo e as tarefas a corrigir.

## Termos

- **História:** um grupo de tarefas da spec que entrega um valor a quem usa (`STO-NN`), com critérios que o usuário confere.
- **Pronta para o aceite:** história com todas as tarefas fechadas, ao menos uma concluída, e sem aceite válido.
- **Versão:** a linha `Versão: <hash>` do `vostok story show`. Muda quando mudam os critérios, as tarefas, as evidências ou as decisões sobre elas.
- **Print não olhado:** print aprovado só pela máquina, que o usuário ainda não abriu. Não impede o aceite.
- **Recusa:** a decisão que reabre as tarefas indicadas, com o motivo no registro de cada uma.

## Regras

[accept-story-01]: Só o usuário aceita ou recusa uma história. Nunca decida por ele, nem por as provas estarem todas aceitas, nem como parte de outro fluxo.
[accept-story-02]: O aval da condução nunca aceita nem recusa: com aval ativo, a pergunta ao usuário continua obrigatória.
[accept-story-03]: Mostre a história com `vostok story show` antes de perguntar. O `--version` leva a última versão mostrada ao usuário nesta conversa; nunca calcule nem invente uma versão, e nunca use a que o usuário não viu.
[accept-story-04]: O `--pedido` e o `--reason` levam as palavras literais do usuário, sem resumo nem melhoria. Resposta vaga, como "ok" sem dizer a quê, é confirmada antes de gravar.
[accept-story-05]: Na recusa, o motivo e as tarefas a reabrir vêm do usuário. Sugira as tarefas pelos critérios apontados, mas não grave sem ele confirmar.
[accept-story-06]: Informe sempre os prints não olhados, com a quantidade e onde ver. Não os confira nem marque por ele ([agent/evidence-06]).
[accept-story-07]: Não chame as rotas do painel nem edite os arquivos de `historias/`: a decisão só é gravada pelos comandos desta skill ou pelo próprio usuário no painel.
[accept-story-08]: Um pedido que a spec não prevê não é recusa: ele muda a spec pela skill `adjust-spec` e vira tarefa nova com `vostok plan extend <SPEC_ID>`.
[accept-story-09]: Não faça commit nem stage ([agent/boundaries-01], [agent/boundaries-02]).

## Checklist

- [ ] 1. Carregar o contexto
- [ ] 2. Identificar a história
- [ ] 3. Mostrar a história
- [ ] 4. Perguntar a decisão
- [ ] 5. Gravar a decisão
- [ ] 6. Responder ao usuário

## Passos

### 1. Carregar o contexto

```bash
vostok context load --skill accept-story
```

### 2. Identificar a história

Use a spec e a história citadas pelo usuário ou pela linha `Próximo:` da condução. Sem a história, execute:

```bash
vostok story list <SPEC_ID>
```

- Uma só `pronta para o aceite`: use-a.
- Mais de uma: **PARE** e pergunte qual, com o template `question`, mostrando o ID, o título e o valor de cada uma.
- Nenhuma: **PARE** e responda com o template `blocker`, com o estado de cada história e o que falta.

Sem a spec, pergunte qual é, com o template `question`; nunca escolha.

### 3. Mostrar a história

```bash
vostok story show <SPEC_ID> <STO_ID>
```

Mostre a saída ao usuário: o valor, cada critério com as provas, as tarefas e os prints não olhados. Com prints não olhados, diga quantos são e que `vostok task oracle list <SPEC_ID>` e a página da história no painel os mostram.

História que não está `pronta para o aceite`: **PARE** e responda com o template `blocker`, com o que falta. Com o pedido de recusar uma história `aceita`, siga para o passo 4; com o de aceitá-la de novo, só informe a data e a origem da decisão.

### 4. Perguntar a decisão

**PARE** e pergunte com o template `question`, com as opções "aceitar a história", "recusar, dizendo o que corrigir" e "decidir depois". Diga o que cada uma causa: o aceite libera as histórias que esperam por esta e fecha a spec quando é o último; a recusa reabre as tarefas indicadas. A opção recomendada segue as provas: com print não olhado, é "decidir depois", para o usuário olhar antes. Termine com a linha `Versão: <hash>` da saída mostrada.

Se o usuário já decidiu na mensagem dele, mas ainda não viu esta versão nesta conversa, mostre a história e confirme a decisão antes de gravar.

Na recusa, peça na mesma pergunta o que faltar: o motivo e as tarefas, dentre as concluídas da história.

### 5. Gravar a decisão

No aceite:

```bash
vostok story accept <SPEC_ID> <STO_ID> --version <hash> --pedido "<palavras do usuário>"
```

Com a recusa `a versão <hash> não é a atual`, a história mudou depois de mostrada: não repita com a versão nova por conta própria. Volte ao passo 3, mostre de novo e pergunte outra vez.

Na recusa:

```bash
vostok story reject <SPEC_ID> <STO_ID> --reason "<palavras do usuário>" --tasks <TASK_ID,...>
```

Com "decidir depois", não grave nada: vá para o passo 6, diga o que falta olhar e encerre.

Em outra recusa do comando, nada foi gravado: **PARE** e responda com o template `blocker`, com a mensagem dele.

### 6. Responder ao usuário

Execute `vostok commit check` e responda com o template `completion`: a decisão gravada ou adiada, as histórias liberadas ou as tarefas reabertas, os prints que ficaram para olhar, o novo status da spec quando mudou e a linha `Próximo:` do comando.

Quando a parada veio da condução, volte ao laço da skill `conduct`: depois do aceite, ela segue para a próxima história; depois da recusa, para a correção das tarefas reabertas; com "decidir depois", a condução fica parada até o usuário decidir.

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`.

Esta skill não tem formatos próprios.
