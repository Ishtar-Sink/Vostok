---
name: approve-commit
description: "Faz commits a pedido do usuário, já liberados, e libera ou desfaz os commits apontados pela verificação de commits (vostok commit check): commits feitos sem liberação, pelo agente ou pelo próprio usuário. Liberar grava o estado atual do repositório como referência; desfazer remove os commits novos da branch atual mantendo as alterações na pasta de trabalho. Use quando o usuário pedir para fazer commit, ou para liberar, aprovar, aceitar, desfazer ou reverter os commits apontados."
allowed-tools: Read Bash(vostok *)
metadata:
  version: "1.0.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok commit check, vostok commit show, vostok commit approve, vostok commit revert, vostok commit commit"
  templates: "templates/responses/question.md templates/responses/completion.md"
---

# Commits

Único caminho do agente para commitar: o pedido de commit do usuário é a liberação, e o commit é feito e liberado no mesmo passo. Também registra a decisão do usuário sobre os commits feitos sem liberação: liberá-los ou desfazê-los. Até essa decisão, o `vostok commit check` recusa e o agente não conclui nenhuma resposta ([agent/boundaries-04]).

## Termos

- **Referência:** o estado das refs locais (HEAD, branches e tags) na última liberação, gravado em `vostok/.state/commit-ack`, fora do git.
- **Commit novo:** commit alcançável hoje e não alcançável pela referência. Inclui `--amend`, rebase e commits em outras branches.
- **Commit removido:** commit da referência que saiu do histórico, por `reset`, rebase ou branch apagada.
- **Código de liberação:** identifica o estado mostrado ao usuário. Se o repositório mudar depois, o comando recusa a ação.

## Regras

[approve-commit-01]: Só execute esta skill a pedido do usuário, numa mensagem dele posterior à que mostrou os commits. Nunca libere nem desfaça na mesma resposta em que os commits foram apontados. Sob o aval da própria spec, o Coordenador commita pela seção [Sob o aval](#sob-o-aval) só os arquivos dessa spec, com `vostok commit commit`, e o push só com `push: true` em `external_effects`, registrado com `--efeito push` ([agent/boundaries-05]).
[approve-commit-02]: O pedido tem que dizer o que fazer: liberar ou desfazer. "Ok", "segue" ou um pedido sobre outro assunto não são liberação; na dúvida, pergunte (passo 3).
[approve-commit-03]: Nunca edite nem apague o arquivo de referência. Só o comando o altera.
[approve-commit-04]: Desfaça só pelo `vostok commit revert`. Se ele recusar, não use `git reset`, `git revert` nem outro comando: mostre o motivo e deixe a decisão com o usuário.
[approve-commit-05]: Commite só pelo `vostok commit commit` e só quando a mensagem do usuário pedir commit. Nunca use `git commit`, `git commit-tree` nem outro comando que crie commits. Sob o aval da própria spec, o Coordenador commita pela seção [Sob o aval](#sob-o-aval) só os arquivos dessa spec, com `vostok commit commit`, e o push só com `push: true` em `external_effects`, registrado com `--efeito push` ([agent/boundaries-05]).
[approve-commit-06]: O commit tem só o que o usuário pediu. Não coloque em stage nem passe caminhos fora do pedido; na dúvida sobre o escopo, pergunte antes de commitar.

## Sob o aval

Vale só com o aval da condução autônoma dado pelo usuário à spec (`vostok spec autonomy grant`). Sem o aval, a skill segue como nas regras acima.

1. Antes de seguir sem o pedido ou a resposta do usuário, execute `vostok spec autonomy status <SPEC_ID>` com o ID da spec que esta skill toca, nunca o de outra spec achada na fila ou na lista de candidatas. Só o código 0 libera. Com o código 1 ou com o aviso de que a regra mudou, pergunte como hoje, com o template `question`. O aval de outra spec nunca conta, nem o da spec que estava em condução.
2. Com o código 0, confira para a decisão cada checagem de `config/autonomy.yml`. Com todas verdadeiras, registre a decisão antes de agir, com `vostok decision log <SPEC_ID> "<decisão>" --checks <checagens> --etapa approve-commit --fonte "<fonte>"`, e siga sem perguntar. A fonte é o ID da spec, da regra ou da memória que sustenta a decisão, ou a citação da mensagem do usuário (C1). Numa decisão com efeito externo, acrescente `--efeito <efeito>`, com o nome do efeito em `external_effects`. Com alguma falsa, pergunte como hoje, com o template `question`. A recusa do `decision log` (fonte ausente, efeito desligado, validação da etapa falhando ou limite de decisões atingido) vale como checagem falsa: não siga e pergunte.
3. Depois de mudar o status da spec, execute de novo `vostok spec autonomy status <SPEC_ID>`. Com o código 1, a spec chegou ao `ate` ou o aval foi revogado: **PARE** e responda com o relatório das decisões.
4. Diante de trabalho de outra spec (uma spec criada durante a condução, a próxima da fila ou uma dependência), **PARE** e pergunte com o template `question`, sem começar nenhuma ação nela: o aval vale só para a spec que o recebeu.
5. Pedido do usuário para parar: execute `vostok spec autonomy revoke <SPEC_ID> --motivo "<palavras do usuário>"` e siga sem o aval.
6. Achado do revisor com "Muda o escopo" igual a `sim`: tente cumprir o critério da spec ajustando só as tarefas (ou o plano, antes de elas existirem), nunca a spec, e registre o ajuste como decisão. Se a saída exigir mudar a spec, **PARE** e pergunte com o template `question`: sob o aval, a spec nunca muda sem o usuário.
7. O relatório das decisões lista cada linha de `work/decisoes/<SPEC_ID>.md`, com as checagens, a fonte, os commits feitos sob o aval e o que ficou pendente.

## Checklist

Pedido de commit: siga [Fazer commits](#fazer-commits). Pedido de liberar ou desfazer, copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Mostrar os commits
- [ ] 3. Confirmar a decisão
- [ ] 4. Liberar ou desfazer
- [ ] 5. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill approve-commit
```

### 2. Mostrar os commits

Execute:

```bash
vostok commit show
```

O comando lista os commits novos e removidos e o código de liberação. Sem commits, responda que não há nada a liberar e encerre.

### 3. Confirmar a decisão

Compare a lista com a que o usuário viu. Execute o passo 4 sem perguntar só se as duas forem iguais e o pedido disser liberar ou desfazer.

Nos demais casos, **PARE** e pergunte com o template `question`, mostrando a lista e as opções: liberar todos ou desfazer os novos.

### 4. Liberar ou desfazer

Execute, com o código do passo 2:

```bash
vostok commit approve <código>
vostok commit revert <código>
```

O `vostok commit revert` desfaz os commits novos da branch atual com `git reset --mixed`: as alterações continuam na pasta de trabalho, fora de stage. Ele recusa commits já enviados ao remoto, commits removidos e commits fora da branch atual. Se recusar, **PARE** e responda com o template `blocker`, com a mensagem do comando.

### 5. Responder ao usuário

Execute `vostok commit check` e confirme que ele passa. Responda com o template `completion`:

- **O que foi feito:** os commits liberados ou desfeitos, com hash e assunto.
- **Verificação:** a saída do `vostok commit check`.

## Fazer commits

Um commit por chamada, com a mensagem pela entrada padrão. Para commits atômicos, chame uma vez por grupo de arquivos:

```bash
vostok commit commit caminho/a caminho/b <<'MSG'
tipo(escopo): mensagem
MSG
```

Com caminhos, relativos à raiz do projeto, o comando commita só eles, com o conteúdo atual da pasta de trabalho, inclusive arquivos novos e removidos. Sem caminhos, commita o que está em stage, para quando um arquivo precisa ser dividido entre commits. O comando recusa se já houver commits sem liberação: nesse caso, siga os passos 2 a 5 antes. Se ele recusar por outro motivo, **PARE** e responda com o template `blocker`.

Para repassar opções ao `git commit`, escreva-as depois de `--`: `vostok commit commit <caminhos> -- <opções>`, como `vostok commit commit caminho/a -- --no-verify`. Uma opção com valor vai na forma `--opção=valor`. O comando recusa, antes do commit, as opções que conflitam com ele, como `--amend`, `-m` e `-a`. Só repasse uma opção que o usuário pediu, inclusive sob o aval: um hook que falha é uma parada, nunca motivo para usar `--no-verify` por conta própria.

Depois do último commit, execute `vostok commit check` e responda com o template `completion`, com os commits feitos (hash e mensagem).
