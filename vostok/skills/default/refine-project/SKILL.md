---
name: refine-project
description: "Refina juntas as specs filhas em rascunho de um projeto aprovado: uma investigação, as perguntas de todas as specs deduplicadas e juntadas numa única rodada do projeto, as respostas gravadas no projeto e cada spec refinada por um subagente com janela limpa até passar na validação, seguidas da análise entre specs e, a pedido do usuário, do clear. Use quando o usuário pedir para refinar todas as specs de um projeto PRJ-NNN, refinar o projeto ou escolher o refinamento conjunto depois da aprovação. Não use para refinar uma spec só (skill refine-spec)."
allowed-tools: Read Edit Glob Grep Bash
metadata:
  version: "1.1.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok project list, vostok project status, vostok project round, vostok decision answer, vostok spec validate, vostok project analyze, vostok project mark-clear, vostok question enabled, vostok question write, vostok question list, vostok question show, vostok question answer"
  templates: "templates/project/correlacao.md templates/responses/question.md templates/responses/completion.md templates/responses/blocker.md"
---

# Refinar projeto

Refina de uma vez todas as specs filhas em `draft` de um projeto: as perguntas comuns vão ao usuário numa rodada só, as respostas valem para todas as specs que tocam, e cada spec sai refinada e válida, com os contratos entre elas registrados e cruzados.

## Persona

Esta skill atua como Planejador, carregada(s) no passo 1 pelo `vostok context load`. Ao terminar, inclusive numa parada, o chat volta à persona Coordenador; nenhum estado de persona ativa é gravado.

## Termos

- **Spec filha:** spec com `parent` igual ao ID do projeto, listada pelo `vostok project status`.
- **Rodada do projeto:** uma mensagem com as perguntas abertas de todas as specs filhas, seguida da resposta do usuário, contada pelo `vostok project round`.
- **Assinatura:** o texto normalizado da pergunta (minúsculas, sem pontuação), o mesmo que o `vostok decision answer` usa para achar uma pergunta já respondida.
- **Teto de rodadas:** o `project_rounds.refine` de `config/main.yml` (padrão 2).
- **Perguntas abertas:** as perguntas ainda sem resposta no fim de uma rodada, passadas em `--abertas <N>`.
- **Correlação:** o `correlacao.md` do projeto: contratos entre specs, matriz `RP` → spec e glossário.
- **Achado:** cada item listado pelo `vostok project analyze`, com ID estável e severidade.

## Regras

[refine-project-01]: Esta skill não tem caminho sob aval: o projeto nunca é refinado de forma autônoma. Toda pergunta vai ao usuário, mesmo com aval dado a uma spec filha.
[refine-project-02]: Uma investigação para todas as specs filhas, e as perguntas de todas elas deduplicadas pela assinatura e juntadas em uma única rodada do projeto. Nunca pergunte por spec.
[refine-project-03]: Antes de cada rodada, rode `vostok project round <PRJ_ID> refine --abertas <N>`. Com a recusa, por passar do teto de rodadas ou por rodada sem queda das perguntas abertas, não faça a rodada: as perguntas que sobraram viram pendências do projeto.
[refine-project-04]: Grave cada resposta com `vostok decision answer <PRJ_ID> --pergunta "<pergunta>" --resposta "<resposta>"` e aplique-a a todas as specs que ela toca. Nunca repita uma pergunta com resposta vigente no projeto sem um fato novo. Com a saída 0 de `vostok question enabled refine-project`, a resposta é gravada com `vostok question answer` ([refine-project-09]).
[refine-project-05]: Cada spec filha é refinada por um subagente `vostok-planejador` com janela limpa, pelos passos da skill refine-spec, sem perguntar ao usuário, até passar em `vostok spec validate <SPEC_ID>`.
[refine-project-06]: O `vostok project analyze <PRJ_ID>` só lê e já conta a rodada de análise: nunca rode `vostok project round <PRJ_ID> analyze` junto. As correções aceitas pelo usuário são aplicadas pela skill adjust-spec.
[refine-project-07]: Rode `vostok project mark-clear <PRJ_ID>` só a pedido do usuário.
[refine-project-08]: Dividir, juntar ou retirar spec do projeto só a pedido do usuário, pela skill adjust-project. Você apenas sugere.
[refine-project-09]: Antes de enviar a rodada, rode `vostok question enabled refine-project`. Com a saída 0, as perguntas da rodada do projeto vão pelo arquivo de perguntas do projeto (`vostok question write`, `show` e `answer`) e a resposta nunca é gravada também com `vostok decision answer`. Com a saída 1, a rodada segue como hoje.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Identificar o projeto
- [ ] 3. Investigar uma vez
- [ ] 4. Juntar as perguntas
- [ ] 5. Rodada do projeto
- [ ] 6. Refinar cada spec filha
- [ ] 7. Registrar os contratos
- [ ] 8. Analisar entre specs
- [ ] 9. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill refine-project --persona planejador
```

### 2. Identificar o projeto

Use o projeto citado pelo usuário ou o que acabou de ser aprovado nesta conversa. Senão, execute `vostok project list approved`: com um único projeto, use-o; com nenhum ou mais de um, **PARE** e pergunte com o template `question`.

Execute `vostok project status <PRJ_ID>`. Sem spec filha em `draft`: **PARE** e informe que não há o que refinar. Projeto fora de `approved`: **PARE** e informe o status.

### 3. Investigar uma vez

Uma investigação para todas as specs filhas em `draft`: leia `projeto.md`, `correlacao.md`, `decomposicao.md` e o rascunho de cada filha, e depois os arquivos que eles citam, pelo passo "Investigar o projeto" da skill refine-spec. Não altere nenhum arquivo neste passo.

### 4. Juntar as perguntas

Analise cada spec filha pelo passo "Analisar a spec" da skill refine-spec e junte as perguntas de todas numa só lista:

1. Escreva cada pergunta com o texto que vale para todas as specs que ela toca.
2. Deduplique pela assinatura: perguntas com o mesmo texto normalizado viram uma, com a lista das specs que ela toca.
3. Tire da lista as perguntas com resposta vigente em `work/decisoes/<PRJ_ID>.md` e use a resposta vigente.

Sem perguntas, vá para o passo 6.

### 5. Rodada do projeto

Antes de enviar a rodada, execute, com N o número de perguntas abertas:

```bash
vostok project round <PRJ_ID> refine --abertas <N>
```

Com a recusa ([refine-project-03]), não envie a rodada: as perguntas abertas viram pendências do projeto, em `## Pendências` de `projeto.md`, e siga para o passo 6.

Sem recusa, execute `vostok question enabled refine-project`. A saída 1 não é erro.

**Com a saída 0 de `vostok question enabled refine-project`**:

1. Grave a rodada do projeto com `vostok question write <PRJ_ID>`, com o YAML na entrada padrão, no formato da skill refine-spec e com `specs: [SPEC-NNN, ...]` em cada pergunta, com as specs filhas que ela toca. O comando avisa a pergunta repetida e a resposta vigente dela.
2. Rode `vostok question list <PRJ_ID>`, `vostok question show <PRJ_ID> <Q-NN>` para a primeira linha em `pendente` ou `rever` (a `próxima` não conta as que estão em `rever`) e mostre a saída inteira no chat, com os campos e as specs que ela toca. Pergunte uma por vez, com o template `question`, e **PARE** a cada pergunta.
3. Grave cada resposta antes de seguir, com `vostok question answer <PRJ_ID> <Q-NN> --opcao <A a E>`, `--recomendada` ou `--outro "<texto>"`, e `--comentario "<comentário>"` quando houver. A resposta vale para todas as specs que citam a pergunta.
4. Repita até nenhuma linha do `question list` estar em `pendente` ou `rever`. Com perguntas novas ou ainda abertas, volte ao início deste passo com o novo N: o comando `vostok project round` segue recusando a rodada que passa do teto ou que vem sem queda das perguntas abertas.

**Com a saída 1 de `vostok question enabled refine-project`**, siga como hoje: Sem recusa, envie numa única mensagem todas as perguntas, com o template `question`, cada uma com as specs que ela toca. **PARE** e aguarde a resposta.

Ao receber as respostas, grave cada uma antes de seguir:

```bash
vostok decision answer <PRJ_ID> --pergunta "<pergunta>" --resposta "<resposta>"
```

Se o comando mostrar a resposta vigente, a pergunta já tinha resposta: siga com ela. Com perguntas novas ou ainda abertas, volte ao início deste passo com o novo N; o comando recusa a rodada que passa do teto de rodadas ou que vem sem queda das perguntas abertas.

### 6. Refinar cada spec filha

Para cada spec filha em `draft`, dispare um subagente `vostok-planejador`, com janela limpa e sem a conversa, com a mensagem: "Refine a <SPEC_ID> pelos passos da skill refine-spec, sem perguntar ao usuário. As respostas do projeto estão em `work/decisoes/<PRJ_ID>.md`; o que continuar em aberto vai para as Pendências da spec. Termine só com `vostok spec validate <SPEC_ID>` passando e devolva o caminho da refinada e os contratos que a spec produz ou consome."

Sem subagentes na ferramenta, refine uma spec por vez na própria sessão, pelos mesmos passos, e avise na resposta que o refinamento não foi feito com janela limpa.

Confira cada spec com `vostok spec validate <SPEC_ID>`. A que não passar volta ao subagente com a mensagem do comando; se continuar falhando, **PARE** e responda com o template `blocker`.

### 7. Registrar os contratos

Em `correlacao.md`, registre os contratos devolvidos pelos subagentes (quem produz e quem consome), a matriz `RP` → spec e os termos do glossário comuns às specs.

### 8. Analisar entre specs

Execute:

```bash
vostok project analyze <PRJ_ID>
```

O comando cruza as specs filhas e lista os achados, sem alterar nada ([refine-project-06]). Leve os achados ao usuário numa única pergunta, com o template `question`. As correções aceitas são aplicadas pela skill adjust-spec; depois delas, rode o `vostok project analyze <PRJ_ID>` de novo. Achado que reaparece com o mesmo ID vai ao usuário. Com a recusa por teto, os achados abertos viram pendências do projeto.

Só a pedido do usuário ([refine-project-07]), execute:

```bash
vostok project mark-clear <PRJ_ID>
```

Com a recusa, mostre o que falta, listado pelo comando; o projeto segue `approved`.

### 9. Responder ao usuário

Responda com o template `completion`:

- **O que foi feito:** as specs refinadas, uma por linha, com o caminho da refinada, e o número de rodadas do projeto.
- **Análise:** os achados do `project analyze` e o que foi corrigido.
- **Pendências:** as perguntas que viraram pendências do projeto e, sem pedido de `clear`, "para liberar o projeto, peça o clear do PRJ-NNN".

Esta resposta encerra a persona da skill: o chat volta à persona Coordenador.

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. Formatos próprios desta skill:

Esta skill não tem formatos próprios.
