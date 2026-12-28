---
name: approve-commit
description: "Faz commits a pedido do usuário, já liberados, e libera ou desfaz os commits apontados pela verificação de commits (vostok commit check): commits feitos sem liberação, pelo agente ou pelo próprio usuário. Liberar grava o estado atual do repositório como referência; desfazer remove os commits novos da branch atual mantendo as alterações na pasta de trabalho. Use quando o usuário pedir para fazer commit, ou para liberar, aprovar, aceitar, desfazer ou reverter os commits apontados. Vale também para a tarefa avulsa QT-NNN."
allowed-tools: Read Bash(vostok *)
metadata:
  version: "1.2.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok commit check, vostok commit show, vostok commit approve, vostok commit revert, vostok commit commit, vostok task commit propose, vostok task commit apply"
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

[approve-commit-01]: Só execute esta skill a pedido do usuário, numa mensagem dele posterior à que mostrou os commits. Nunca libere nem desfaça na mesma resposta em que os commits foram apontados. Sob o aval da própria spec, o Coordenador commita pela seção [Sob o aval](#sob-o-aval) só os arquivos dessa spec, com `vostok commit commit` (na condução, quem commita é o `vostok conduct run`), e o push só com `push: true` em `external_effects`, registrado com `--efeito push` ([agent/boundaries-05]).
[approve-commit-02]: O pedido tem que dizer o que fazer: liberar ou desfazer. "Ok", "segue" ou um pedido sobre outro assunto não são liberação; na dúvida, pergunte (passo 3).
[approve-commit-03]: Nunca edite nem apague o arquivo de referência. Só o comando o altera.
[approve-commit-04]: Desfaça só pelo `vostok commit revert`. Se ele recusar, não use `git reset`, `git revert` nem outro comando: mostre o motivo e deixe a decisão com o usuário.
[approve-commit-05]: Commite só pelo `vostok commit commit` ou, com a proposta de tarefas concluídas, pelo `vostok task commit apply`, e só quando a mensagem do usuário pedir commit. Nunca use `git commit`, `git commit-tree` nem outro comando que crie commits. Sob o aval da própria spec, o Coordenador commita pela seção [Sob o aval](#sob-o-aval) só os arquivos dessa spec, com `vostok commit commit` (na condução, quem commita é o `vostok conduct run`), e o push só com `push: true` em `external_effects`, registrado com `--efeito push` ([agent/boundaries-05]).
[approve-commit-06]: O commit tem só o que o usuário pediu. Não coloque em stage nem passe caminhos fora do pedido; na dúvida sobre o escopo, pergunte antes de commitar.
[approve-commit-07]: Tarefa avulsa concluída (`QT-NNN`): a proposta é `vostok task commit propose QT-NNN` e a aplicação é `vostok task commit apply QT-NNN --commit <K> --versao <hash> --pedido "<palavras do usuário>"`, sem lista de tarefas nem `--onda`.

## Sob o aval

Vale só com o aval da condução autônoma dado pelo usuário. As instruções ficam no bloco "# Sob o aval" que o `vostok context load --skill approve-commit` imprime quando há aval ativo, com os itens numerados que as regras desta skill citam. Sem o aval, a skill segue como nas regras acima.

Na condução (skill `conduct`), o commit sob o aval é feito pelo `vostok conduct run <ID>`, que calcula a proposta, usa a mensagem que cada tarefa guardou com `vostok task commit message` e registra a decisão. Não rode o `vostok task commit apply` nem o `vostok commit commit` à parte, salvo quando a linha `Próximo:` do comando pedir. Commit que o `conduct run` recusou ou bloqueou só sai com o pedido do usuário.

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

Commit de tarefas `done` (uma onda, a spec ou as tarefas citadas): use a proposta da CLI, que calcula os commits e os arquivos pelas tarefas concluídas, no lugar de montar os grupos à mão. Execute:

```bash
vostok task commit propose <SPEC_ID> [TASK_ID...] [--onda N]
```

O comando imprime os commits propostos, os arquivos de cada um, o que ficou de fora e a `Versão:` da proposta. Mostre a proposta ao usuário com o template `question` e, com o ok dele, execute para cada commit, com a mensagem pela entrada padrão:

```bash
vostok task commit apply <SPEC_ID> [TASK_ID...] [--onda N] --commit <K> --versao <hash> --pedido "<palavras do usuário>" <<'MSG'
tipo(escopo): mensagem
MSG
```

Só aplica a proposta que o usuário viu: se a proposta mudou, o comando recusa; rode o `propose` de novo e mostre outra vez. Siga a linha `Próximo:` que o comando imprime; com `Parar:` e uma recusa, **PARE** e responda com o template `blocker`. Sob o aval que cobre as tarefas, o `apply` dispensa o `--pedido`.

Commit de arquivos que não vêm de tarefas concluídas: um commit por chamada, com a mensagem pela entrada padrão. Para commits atômicos, chame uma vez por grupo de arquivos:

```bash
vostok commit commit caminho/a caminho/b <<'MSG'
tipo(escopo): mensagem
MSG
```

Com caminhos, relativos à raiz do projeto, o comando commita só eles, com o conteúdo atual da pasta de trabalho, inclusive arquivos novos e removidos. Sem caminhos, commita o que está em stage, para quando um arquivo precisa ser dividido entre commits. O comando recusa se já houver commits sem liberação: nesse caso, siga os passos 2 a 5 antes. Se ele recusar por outro motivo, **PARE** e responda com o template `blocker`.

Para repassar opções ao `git commit`, escreva-as depois de `--`: `vostok commit commit <caminhos> -- <opções>`, como `vostok commit commit caminho/a -- --no-verify`. Uma opção com valor vai na forma `--opção=valor`. O comando recusa, antes do commit, as opções que conflitam com ele, como `--amend`, `-m` e `-a`. Só repasse uma opção que o usuário pediu, inclusive sob o aval: um hook que falha é uma parada, nunca motivo para usar `--no-verify` por conta própria.

Depois do último commit, execute `vostok commit check` e responda com o template `completion`, com os commits feitos (hash e mensagem).
