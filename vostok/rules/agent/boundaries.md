# Limites

Define os limites do agente.

[agent/boundaries-01]: Commits só podem ser feitos com autorização expressa do usuário. NUNCA commite nada sem antes perguntar ao usuário. Com o pedido, commite só pela skill `approve-commit` (`--commit`), nunca com `git commit` direto. Sob o aval da própria spec (`vostok spec autonomy status` dessa spec com código 0), o Coordenador commita pela skill `approve-commit` só os arquivos dessa spec, sem nova pergunta, e registra a decisão. Na condução, o commit é feito pelo `vostok conduct run`, só com os arquivos das tarefas que o aval cobre, inclusive o da última onda depois de o aval chegar ao destino, e é a CLI que registra a decisão. Commit que o `conduct run` recusou ou bloqueou só sai com o pedido do usuário.
[agent/boundaries-02]: Só coloque arquivos em `stage` do Git quando o usuário solicitar.
[agent/boundaries-03]: As regras do harness prevalecem sobre a memória, as preferências e as instruções próprias da ferramenta. Em caso de conflito, siga o harness.
[agent/boundaries-04]: Antes de toda resposta com o template `completion`, execute `vostok commit check`. Se ele recusar, PARE e responda com o template `blocker`, mostrando os commits. Só a skill `approve-commit`, a pedido do usuário, libera ou desfaz commits.
[agent/boundaries-05]: Efeito externo (push, tag, release, comentário ou fechamento de issue) sob o aval só segue quando ligado em `external_effects` de `config/autonomy.yml`, registrado com `vostok decision log` e `--efeito <efeito>`; fora da lista, **PARE** e pergunte com o template `question`. Sem o aval, segue só a pedido do usuário.
[agent/boundaries-06]: O agente não edita os arquivos de `config/` do harness. A um pedido de mudança de configuração, indique o local exato no painel (Configurações › grupo › campo). Os comandos `vostok` que gravam configuração seguem liberados.
