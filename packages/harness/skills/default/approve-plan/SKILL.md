---
name: approve-plan
description: "Aprova o plano de tarefas de uma especificação (spec) aprovada. Cria um arquivo por tarefa na pasta de tarefas da spec, em work/tasks/, detalha cada uma com a execução para o agente (arquivos, passos, verificação) e a descrição para pessoas (resumo executivo, detalhes técnicos e card para board), remove o plano e marca a spec como planned. Use quando o usuário pedir para aprovar o plano de tarefas ou disser que aprova o plano."
allowed-tools: Read Edit Glob Bash(vostok *)
metadata:
  version: "1.9.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok plan approve create-tasks, vostok plan approve validate, vostok plan approve mark-planned, vostok task load, vostok task status, vostok task rehearse, vostok review brief, vostok review personas"
  templates: "templates/task/task.md"
---

# Aprovar plano

Transforma o plano de tarefas aprovado pelo usuário em arquivos de tarefa detalhados: prontos para um agente executar e para pessoas acompanharem num board.

## Persona

Esta skill atua como Arquiteto, Engenheiro e QA Lead, mais as personas de `load_personas` (em `config/reviews.yml`) aplicáveis a cada tarefa, como o UI/UX Designer nas tarefas com interface, carregada(s) no passo 1 pelo `vostok context load`. Ao terminar, inclusive numa parada, o chat volta à persona Coordenador; nenhum estado de persona ativa é gravado.

## Termos

- **Plano:** o arquivo `vostok/work/plans/<SPEC_ID>.md`. É removido pelo comando depois da aprovação.
- **Plano de extensão:** o plano de uma spec `planned` com as tarefas novas, criado por `vostok plan extend <SPEC_ID>`, com os IDs sem tarefa e os de `extend_ids`, numeradas depois da última tarefa e com a primeira onda depois da maior existente (`first_task` e `first_wave` no front-matter). A aprovação cria e detalha só as tarefas novas.
- **Tarefa:** a pasta `vostok/work/tasks/<SPEC_ID>/TASK-NN/`, criada pelo comando a partir do plano, com `execucao.md` (Ler, Mudar, Passos), `verificacao.md` (Baseline, Verificação, Evidências), `criterios.md` (Concluída quando), `executivo.md`, `tecnico.md`, `estado.yml`, `registro.md`, o `README.md` gerado e a subpasta `evidencias/`. Specs planejadas antes têm o arquivo único `TASK-NN.md`; `vostok task migrate <SPEC_ID>` as converte.
- **Execução:** a seção da tarefa lida pelo agente que a executa (`vostok task load`): "Ler", "Mudar", "Passos", "Baseline", "Verificação", "Evidências" e "Concluída quando".
- **Descrição:** o que é para leitura humana: `executivo.md` e `tecnico.md`, escritos no detalhamento com o que a tarefa vai fazer e enriquecidos na finalização (skill `finish-task`), e o card, gerado pelo `vostok` no `README.md`. No formato antigo, a seção "Descrição" do arquivo único.
- **Planejada:** a spec com status `planned`, depois da aprovação do plano. Não é planejada de novo; só é ajustada pela skill `adjust-spec`, com `vostok spec adjust record <SPEC_ID> "<resumo>" --ids <IDs mudados>`, que volta o status para `refined` (RF-15 a RF-17).
- **Impedimento:** o que impede a aprovação: spec fora de `approved` ou alterada, plano desatualizado, edição manual sem registro ou problema de validação.

## Regras

[approve-plan-01]: Só aprove a pedido do usuário ou sob o aval da própria spec, pela seção [Sob o aval](#sob-o-aval). Fora dele, nunca aprove por iniciativa própria, nem como parte de outro fluxo.
[approve-plan-02]: Nunca aprove um plano sobre o qual tenha dúvida de ser o correto. Na dúvida, pergunte (passo 2).
[approve-plan-03]: Não resolva impedimentos por conta própria. Responda com o template `blocker`; mudanças no plano são feitas pela skill `adjust-plan`.
[approve-plan-04]: Nunca edite o plano, a spec nem o front-matter das tarefas. Nas tarefas, só substitua as variáveis `#{...}`.
[approve-plan-05]: O detalhamento segue o plano e a spec. Não acrescente escopo, tarefas nem cobertura.
[approve-plan-06]: A "Execução" é escrita para um agente sem outro contexto: caminhos exatos, passos na ordem e comandos que possam ser executados.
[approve-plan-07]: O "Resumo executivo" usa linguagem de negócio: o resultado na primeira frase, sem nomes de arquivos, funções ou comandos e sem os termos do harness (perfil de execução, onda, baseline, Coordenador).
[approve-plan-08]: Detalhe cada tarefa para o modelo do perfil dela: em `mecanica`, passos quase mecânicos, com o texto-alvo e os caminhos exatos; em `padrao`, as decisões locais já tomadas; em `julgamento`, as alternativas e os critérios de escolha.
[approve-plan-09]: Nos "Detalhes técnicos", cite os arquivos que a tarefa divide com outras da mesma onda, para o Coordenador executá-las em sequência.
[approve-plan-10]: Recuse em "Concluída quando" o critério que só se comprova na finalização da spec (documentos finais, conferência dos critérios de aceite da spec, `vostok finalize`). Se nenhum critério de aceite da spec cobre o critério recusado, **PARE** e responda com o template `blocker`, propondo o ajuste da spec pela skill `adjust-spec`.
[approve-plan-11]: Os critérios de "Concluída quando" dizem em palavras o que fica comprovado, com os IDs só no parêntese final, e cada "Como comprovar" traz o comando exato ou o lugar exato para conferir.
[approve-plan-12]: Nunca aplique sem o usuário a correção do revisor ou do ensaio que muda a cobertura da tarefa, o escopo ou um critério de aceite da spec. Sob o aval, o achado que muda o escopo segue o item 6 da seção [Sob o aval](#sob-o-aval).

## Sob o aval

Vale só com o aval da condução autônoma dado pelo usuário à spec (`vostok spec autonomy grant`). Sem o aval, a skill segue como nas regras acima.

1. Antes de seguir sem o pedido ou a resposta do usuário, execute `vostok spec autonomy status <SPEC_ID>` com o ID da spec que esta skill toca, nunca o de outra spec achada na fila ou na lista de candidatas. Só o código 0 libera. Com o código 1 ou com o aviso de que a regra mudou, pergunte como hoje, com o template `question`. O aval de outra spec nunca conta, nem o da spec que estava em condução.
2. Com o código 0, confira para a decisão cada checagem de `config/autonomy.yml`. Com todas verdadeiras, registre a decisão antes de agir, com `vostok decision log <SPEC_ID> "<decisão>" --checks <checagens> --etapa approve-plan --fonte "<fonte>"`, e siga sem perguntar. A fonte é o ID da spec, da regra ou da memória que sustenta a decisão, ou a citação da mensagem do usuário (C1). Numa decisão com efeito externo, acrescente `--efeito <efeito>`, com o nome do efeito em `external_effects`. Com alguma falsa, pergunte como hoje, com o template `question`. A recusa do `decision log` (fonte ausente, efeito desligado, validação da etapa falhando ou limite de decisões atingido) vale como checagem falsa: não siga e pergunte.
3. Depois de mudar o status da spec, execute de novo `vostok spec autonomy status <SPEC_ID>`. Com o código 1, a spec chegou ao `ate` ou o aval foi revogado: **PARE** e responda com o relatório das decisões.
4. Diante de trabalho de outra spec (uma spec criada durante a condução, a próxima da fila ou uma dependência), **PARE** e pergunte com o template `question`, sem começar nenhuma ação nela: o aval vale só para a spec que o recebeu.
5. Pedido do usuário para parar: execute `vostok spec autonomy revoke <SPEC_ID> --motivo "<palavras do usuário>"` e siga sem o aval.
6. Achado do revisor com "Muda o escopo" igual a `sim`: tente cumprir o critério da spec ajustando só as tarefas (ou o plano, antes de elas existirem), nunca a spec, e registre o ajuste como decisão. Se a saída exigir mudar a spec, **PARE** e pergunte com o template `question`: sob o aval, a spec nunca muda sem o usuário.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Identificar o plano
- [ ] 3. Criar as tarefas
- [ ] 4. Detalhar as tarefas
- [ ] 5. Validar
- [ ] 6. Marcar a spec como planejada
- [ ] 7. Revisar as tarefas
- [ ] 8. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill approve-plan --persona arquiteto --persona engenheiro --persona qa-lead
```

### 2. Identificar o plano

Os planos existentes são os arquivos de `vostok/work/plans/`, um por spec, com o ID da spec no nome.

Use o plano sem perguntar em qualquer um destes casos:

- O usuário cita a spec ou o plano por ID, título ou arquivo.
- O pedido vem logo depois de o plano ser criado ou ajustado nesta conversa.
- Existe um único plano.

Nos demais casos:

1. Nenhum plano: **PARE** e informe que não há plano de tarefas para aprovar.
2. Mais de um: **PARE** e pergunte qual aprovar, com o template `question`, com uma opção por plano (ID e título da spec). Aceite também resposta livre. Não aprove nada antes da resposta.

### 3. Criar as tarefas

Se o plano não é de extensão e a pasta `vostok/work/tasks/<SPEC_ID>/` já existe, ou se é de extensão e a pasta de alguma tarefa dele já existe, uma aprovação anterior foi interrompida: não execute o `vostok plan approve create-tasks` e vá para o passo 4 com as tarefas existentes do plano.

Senão, execute:

```bash
vostok plan approve create-tasks <SPEC_ID>
```

O comando confere os impedimentos e cria um arquivo por tarefa, com o front-matter e os campos conhecidos do card. Se ele recusar, **PARE** e responda com o template `blocker`, com a mensagem do comando:

| Impedimento | Como resolver |
|---|---|
| Spec fora de `approved` ou alterada depois da aprovação | Aprovar a spec de novo e recriar o plano com a skill `plan-tasks`. |
| Plano desatualizado | Recriar o plano com a skill `plan-tasks`. |
| Edição manual sem registro | Executar o comando indicado na saída (`vostok plan adjust record-manual`) ou pedir um ajuste. |
| Problema de validação do plano | Ajustar o plano com a skill `adjust-plan`. |

### 4. Detalhar as tarefas

Num plano de extensão, detalhe só as tarefas do plano; as existentes não são lidas para mudança.

O detalhamento, inclusive o dos subagentes, escreve só `execucao.md`, `verificacao.md`, `criterios.md`, `executivo.md` e `tecnico.md`; nunca cria, edita nem regrava `estado.yml`, `registro.md` ou `README.md`, que são gravados só pelo vostok.

**Pedido ao subagente:** a mensagem a cada subagente que detalha, revisa ou ajusta tarefas manda, se ele parar antes de terminar (limite de turnos ou outro motivo), devolver a linha `Parcial: <TASK_ID>: <variáveis>; ...`, com cada tarefa e as variáveis ou partes que faltam. Com a linha `Parcial:` no retorno, continue o mesmo subagente com uma mensagem que pede só o que falta, sem disparar outro nem completar na própria sessão. Nunca rode o `vostok plan approve validate` antes de todos os subagentes voltarem sem a linha `Parcial:`.

Personas da tarefa (`load_personas` em `config/reviews.yml`): depois de escrever o "Mudar" de uma tarefa e antes dos passos, execute `vostok review personas <SPEC_ID> <TASK_ID>`. Para cada persona de `load_personas` listada com a etapa `approve-plan`, execute `vostok context load --skill approve-plan --persona <nome>` e inclua os critérios e as evidências da persona. Sem `config/reviews.yml`, o padrão executa `vostok context load --skill approve-plan --persona ui-ux-designer` nas tarefas com arquivos de interface (`.html`, `.css`, `.scss`, `.tsx`, `.jsx`, `.vue`, `.svelte`), como antes. Com o `ui-ux-designer` listado, a tarefa exige ao menos um `(print)` (ou manual de imagem), e o print é conferido pelo usuário na finalização. As personas de `diff_reviewers` listadas não mudam o detalhamento: elas revisam a diff na execução.

Leia a spec aprovada e o plano. Para cada tarefa, investigue os arquivos do projeto que ela toca e substitua as variáveis `#{...}` de `execucao.md`, `verificacao.md` e `criterios.md` (no formato antigo, do arquivo único). Substitua também `#{TASK_EXECUTIVE}` (até 5 linhas, resultado na primeira frase e sem termos do harness, regra approve-plan-07) e `#{TASK_TECHNICAL}` (na **Forma do técnico**, com a abordagem, as decisões com alternativas, riscos, referências da spec e arquivos em comum com a onda, regra approve-plan-09): a aprovação recusa a tarefa com eles no template. Não escreva card nem README: o `vostok` os gera.

**Execução** (para o agente):

- **`#{TASK_READ}`:** lista de `` - `caminho` `` com o que ler antes de mudar: arquivos afetados, vizinhos que servem de exemplo e a spec. Para arquivo com mais de 400 linhas, o item cita a função, o teste ou a faixa de linhas que importam (`` - `caminho` (fn nome, teste nome) ``): quem executa lê por busca e trecho, nunca o arquivo inteiro.
- **`#{TASK_CHANGE}`:** lista no formato `` - `caminho` (ação): motivo ``, com caminhos relativos à raiz do projeto e ação `criar`, `alterar` ou `remover`. `criar` só para caminhos que ainda não existem; as demais, só para caminhos existentes ou criados por uma tarefa de que esta depende, direta ou indiretamente.
- **`#{TASK_STEPS}`:** passos numerados, na ordem, em formato fixo: cada passo com o caminho, a ação e a conferência, para que um modelo mais simples siga sem decidir nada. Decisões de desenho vão para os "Detalhes técnicos" do plano, não para os passos.

  ```markdown
  1. `apps/cli/src/commands/task.rs` (alterar): em `fn start`, marque `in_progress` antes do baseline. Confira: `cargo test --test task -- start_progress_`.
  ```
- **`#{TASK_BASELINE}`:** lista de `` - `comando` ``, ao menos um, com os comandos rodados antes da mudança e de novo depois, para comparar o resultado. O baseline detecta regressão: mede o que já existe, que a tarefa toca e não pode quebrar. Para cada `alterar` de "Mudar", inclua os testes, o lint e a checagem de tipos que cobrem esses arquivos, e as saídas atuais que eles produzem. Para cada `remover`, inclua o que referencia o caminho (build, imports, links). Meça isso e nunca a entrega da tarefa: nem os caminhos `criar` (o `vostok plan approve validate` recusa), nem o texto ou os testes que a tarefa acrescenta; quando a saída lista testes, filtre os nomes novos da tarefa e tire o resumo de contagem (`grep -v '^test result'` ou equivalente), que muda com os testes novos. Prefira comandos focados no que a tarefa toca à suíte inteira, e ordene saídas que mudam de ordem entre execuções. Só comandos estáveis: sem data, sem caminho temporário e sem nada que mude entre execuções. Na finalização, linhas novas com o mesmo código de saída não bloqueiam (acréscimo), salvo as que contêm um texto de `regression_alert` em `config/tasks.yml` (`FAILED`, `error`, `warning`, `panicked`); linha que some, saída reordenada ou código diferente bloqueiam. Um comando que a tarefa muda de propósito, como uma contagem que ela aumenta, leva o motivo: `` - `ls rules/agent | wc -l` (muda): o número de regras passa de 5 para 6 ``. Todo comando que mede algo que os passos renomeiam ou removem (um teste, uma função, um arquivo, uma linha da saída) também leva `(muda): motivo`, citando o que é renomeado ou removido: `` - `cargo test --test task -- start_ 2>&1 | grep '^test ' | sort` (muda): o teste start_antigo é renomeado para start_novo ``. A diferença aparece com o motivo sem bloquear; nunca use `(muda)` para esconder uma regressão.
- **`#{TASK_VERIFY}`:** bloco `bash` com os comandos que comprovam a tarefa (testes, validações) e o resultado esperado. Os comandos são focados nos caminhos de "Mudar": a suíte inteira fica para a tarefa de integração. Rode cada comando de teste uma vez no planejamento e confira que ele seleciona só esse escopo e que os filtros e o reporter fazem efeito. Um comando cuja saída é evidência leva antes a linha `# evidência: <arquivo>`; o item de evidência `(automática, da verificação)` reaproveita essa saída em vez de repetir o comando. O bloco roda com `set -e` e `pipefail`, e o primeiro comando com erro para o bloco; um `grep` sem ocorrência sai com código 1, inclusive em `a=$(grep ... | wc -l)`: use `grep -c` ou `|| true`; o `vostok plan approve validate` avisa desses casos.

  ```bash
  # evidência: brief-tests.txt
  cargo test --manifest-path apps/cli/Cargo.toml --test task -- brief_
  cargo clippy --manifest-path apps/cli/Cargo.toml -- -D warnings
  ```
- **`#{TASK_EVIDENCE}`:** lista com um item por evidência: `` - `arquivo` (automática): `comando` `` (a saída do comando vira o arquivo) ou `` - `arquivo` (manual): o que o usuário deve anexar ``. `arquivo` é só o nome do arquivo, sem caminho, sem começar por `.` e diferente de `baseline` e `validation`: a evidência é gravada com esse nome na pasta de evidências da tarefa. Com `persist_dir` configurado em `config/tasks.yml`, a cópia das evidências para o projeto é feita pelo `vostok task persist`: o item nunca leva o destino da cópia. Prefira a automática; use a manual só quando não houver comando que a produza. A evidência mostra o comportamento entregue: o produto executando o caso do CT, gravado como log com comando, data, commit e código de saída, nunca a leitura do texto que a tarefa escreveu (`grep`, `sed` ou `cat` de um caminho de "Mudar" é recusado). Formatos: `(automática)`, com o comando; `(automática, da verificação)`, para a saída de um comando rotulado da Verificação; `(diff): caminho`, para entrega de texto; `(print): comando`, para tela (o comando grava a imagem em `$VOSTOK_EVIDENCE/<arquivo>`); e `(manual)`. Subitem opcional `Espera:`, com um texto curto que o `vostok task evidence` procura na saída. Subitem opcional `` Requer: `caminho` ``, com os caminhos `criar` da tarefa de que a evidência depende, separados por vírgula: sem eles, ela não roda no baseline e grava `não executada: <caminho> ainda não existe` (por exemplo, `` Requer: `src/app/registro.ts` `` para um teste ponta a ponta da tela nova). Subitem `` Depende: `caminho` ``, obrigatório em toda evidência `(print)` e em vídeo e opcional nas `(automática)`, com os arquivos ou pastas que determinam a saída, separados por vírgula (por exemplo, `` Depende: `assets/fase1/`, `src/render/` ``): a CLI calcula a chave de reaproveitamento pelo comando exato e pelo conteúdo desses caminhos e copia a evidência já gravada com a mesma chave, em vez de rodar o comando; sem o subitem, a chave usa a árvore inteira do projeto. Uma pasta citada entra com os arquivos que o git lista, sem os ignorados pelo `.gitignore`: um arquivo ignorado só entra quando citado diretamente (por exemplo, `` Depende: `.env.local` ``), e uma pasta citada que está inteira ignorada é percorrida sem `.git`, `node_modules` e `target` abaixo dela. Diferente do `Requer:`, que lista o que a tarefa cria, o `Depende:` lista tudo o que a captura lê (assets, código da tela, dados e configuração): um `Depende:` incompleto faz reaproveitar uma imagem que mudaria. Os caminhos existem, ficam dentro do projeto e fora de `vostok/work/`, e o `vostok plan approve validate` e o `vostok task adjust validate` recusam os demais; para um arquivo que a tarefa cria, cite a pasta existente que vai contê-lo. As evidências `(diff)`, `(manual)` e `(automática, da verificação)` não levam `Depende:`, porque não são reaproveitadas pela chave. No baseline, cada evidência tem o tempo-limite de `evidence_baseline_timeout` em `config/tasks.yml`; subitem opcional `Tempo-limite: <segundos>` (0 sem limite) só para evidência legitimamente lenta, porque vira uma exceção que o usuário aprova com a tarefa. Antes de escrever uma evidência automática, rode o comando e confira que a saída de hoje não é a esperada. O `vostok task baseline` grava a saída de cada evidência automática antes da mudança, e o `vostok task evidence` avisa quando a saída final é igual. Sem evidência, escreva `Não se aplica.` Sob cada evidência, recuados com dois espaços, escreva os subitens que explicam como interpretá-la para quem não executou a tarefa:
  - `Título:` o resultado, em frase afirmativa e em linguagem simples, com até 60 caracteres (`evidence_title_max` em `config/tasks.yml`): "Valor inválido é recusado e nada é gravado", não "Testes de validação".
  - `Mostra:` opcional, o que a evidência mostra numa frase em linguagem de usuário, sem IDs, com até 200 caracteres. Com `Mostra:`, o `Prova:` fica opcional; com os dois, vale o `Mostra:`.
  - `Prova:` o que a evidência prova e os critérios ou IDs que ela cobre, com os IDs só no fim. Obrigatório quando não há `Mostra:`.
  - `Cobre:` opcional, os IDs cobertos separados por vírgula (`RF-01, CT-01`); com ele, os IDs saem do texto de `Mostra:`.
  - `Onde olhar:` opcional, texto livre sobre onde olhar: no log, a linha e a posição; no print, a região da tela; no vídeo, o tempo no formato `m:ss` e o que acontece nele (`0:05 aparece "Configurações salvas"`).
  - `Trecho:` o que procurar na saída (a linha, o valor ou a mensagem que comprova); cada texto entre crases aparece igual na saída, sem crase dentro dele e sem símbolo solto, como `+`, que acha quase qualquer linha. A busca diferencia maiúsculas; espaços repetidos contam como um; as quatro linhas do cabeçalho do log (comando, data, commit, código de saída) e as cores ANSI são ignoradas; a linha igual ao texto vence e, sem ela, vale a que contém o texto como palavra inteira (`exit=` não acha `exit=0`). Por isso, o texto não termina em `=` nem em `:`: escreva `ms=...` para aceitar qualquer valor ou o texto com o valor, como `fail=0`; o `vostok plan approve validate` e o `vostok task adjust validate` recusam o texto terminado em `=` ou `:`; `...` separa partes da mesma linha, na ordem. O `vostok task evidence --antecipada` lista o texto que não apareceu, e o agente corrige o texto antes de pedir a conferência.
  - `Falha:` o que apareceria se a tarefa tivesse falhado, no formato "se aparecer `X`, então Y quebrou". Os textos entre crases seguem a regra do `Trecho:` e as regras de `rules/agent/evidence.md`: nunca um texto do `Trecho:` nem parte dele, e o valor errado por extenso, com a condição fora das crases. Certo: "se aparecer `rm_na_referencia=1`, a bateria apagou a referência". Errado: "se `rm_na_referencia` for maior que 0", que o painel acusa em toda evidência certa. O texto também não termina em `=` nem em `:`, porque nunca acusaria: a Falha leva o valor errado literal, como `fail=1`.
  - `Reproduzir:` opcional, um comando entre crases, curto e pronto para copiar, quando o comando da evidência for longo ou montar um ambiente.
  - `Artefato:` opcional, o artefato medido (versão, build type, SHA-256).
  - `Como:` opcional, uma frase de até 160 caracteres sobre o que o script ou o comando faz, que o painel mostra em "Como foi feita". Escreva só quando o comando não se explica sozinho (um script do projeto, uma fixture montada no próprio comando, variáveis de ambiente que mudam o comportamento); omita em comandos óbvios, como `cargo test` ou `pnpm ... vitest run`, e em `(diff)` e `(manual)`, que o painel já explica pelo tipo e pelo comando.

  ```markdown
  - `cargo-test.txt` (automática): `cargo test`
    - Título: Aceite válido é gravado e inválido é recusado
    - Mostra: o aceite com dados válidos é gravado, e o inválido é recusado com a mensagem do campo.
    - Cobre: RF-01, CT-01
    - Onde olhar: no fim do log, `test result: ok` sem testes ignorados.
    - Trecho: as linhas `test accepted_valid ... ok` e `test result: ok`.
    - Falha: se aparecer `FAILED`, o aceite quebrou; se aparecer `running 0 tests`, o filtro não achou os testes.
  ```
- **`#{TASK_DONE}`:** checklist dos critérios objetivos de conclusão. Cada critério diz em palavras o que fica comprovado, como quem usa o resultado o descreveria (ex.: "Valor fora da faixa é recusado e nada é gravado"), sem sigla no meio da frase; os IDs cobertos vão só no parêntese final. Cada critério é um item `- [ ] critério (IDs).`, seguido de uma linha em branco e da comprovação numa citação recuada com dois espaços, `  > Como comprovar: ...`, com uma linha em branco entre os critérios. "Como comprovar" é escrito para uma pessoa entender: diz em linguagem simples o que conferir e qual o resultado esperado, com o comando exato para rodar ou o lugar exato para olhar (ex.: "abrir `config/tasks.yml` e ver `max_attempts: 2`", "rodar a suíte e ver 'Falhou: 0'"), citando o caso da suíte ou o arquivo de evidência só como apoio. O agente que executa a tarefa marca `[x]` em cada item só depois de conferir a comprovação. Nenhum critério depende da finalização da spec: um critério que só se comprova nela é recusado ([approve-plan-10]); o que a spec exige nesse momento fica nos critérios de aceite dela, conferidos pela skill `finalize-spec`.

**Descrição** (para pessoas; `executivo.md` e `tecnico.md` na tarefa em pasta e as variáveis abaixo no arquivo único):

- **`#{TASK_EXECUTIVE_SUMMARY}`:** até 5 linhas, em linguagem de negócio: o resultado na primeira frase, depois o benefício, o risco e o que a tarefa bloqueia ou desbloqueia. Não cite o perfil de execução nem termos do harness (onda, baseline, Coordenador), nem arquivos ou comandos.
- **`#{TASK_TECHNICAL_DETAILS}`:** a abordagem, os componentes afetados, as decisões com as alternativas descartadas, os riscos técnicos, as referências da spec (RF, CT e decisões) e os arquivos em comum com tarefas da mesma onda.

**Forma do técnico:** o técnico abre com a frase e o panorama em prosa, e detalha o resto em tabelas; use este modelo:

```markdown
**Em uma frase**

Uma frase com o que a tarefa faz.

**Como funciona**

Dois ou três parágrafos curtos, sem código, com o panorama: o que acontece, em que ordem e por quê.

**O que muda**

| Onde | O que muda | Por quê |
|---|---|---|
| `caminho`, função | O que muda nesse ponto | Motivo, com os IDs da spec |

**Decisões**

| Decisão | Descartado | Motivo |
|---|---|---|
| O que foi escolhido | A alternativa descartada | Por que ela foi descartada |

**Riscos**

- Um risco por item, com o que o cobre.

**Referências**

Os IDs da spec cobertos e os arquivos em comum com tarefas da mesma onda.
```

Sem passos encadeados por ponto e vírgula e sem blocos de código no meio da abordagem.

- **`#{TASK_CARD_DESCRIPTION}`:** uma ou duas frases sobre o que a tarefa entrega, pronta para o card.
- **`#{TASK_CARD_CRITERIA}`:** checklist de critérios de aceite, cada item como `  - [ ] critério`, indentado sob "Critérios de aceite".

### 5. Validar

Só com todos os subagentes do passo 4 de volta, sem linha `Parcial:` pendente, execute:

```bash
vostok plan approve validate <SPEC_ID>
```

O comando lista os problemas das tarefas sem alterar nada. Corrija-os e execute de novo. Se falhar de novo, **PARE** e responda com o template `blocker`.

### 6. Marcar a spec como planejada

Execute:

```bash
vostok plan approve mark-planned <SPEC_ID>
```

O comando valida de novo, muda o status da spec para `planned` e remove o plano. Num plano de extensão, o comando mantém a spec `planned`, limpa `extend_ids` e remove o plano. Se ele falhar, volte ao passo 5.

### 7. Revisar as tarefas

A revisão vem depois do `mark-planned` porque o ajuste de tarefa exige a spec `planned`.

Antes da revisão, ensaie as tarefas. Execute:

```bash
vostok task rehearse <SPEC_ID>
```

Num plano de extensão, passe os mesmos IDs de tarefa da revisão abaixo: `vostok task rehearse <SPEC_ID> <TASK_ID>...`.

O ensaio roda uma vez o Baseline, as evidências automáticas com comando e os comandos rotulados da Verificação de cada tarefa, sem mudar a tarefa, e aponta os defeitos que só aparecem rodando.

Com a saída `Ensaio desligado para task.`, siga para a revisão abaixo e diga na resposta "Ensaio desligado". Com `Nenhum achado.`, siga para a revisão abaixo e diga na resposta "Nenhum achado" no ensaio.

Com a tabela de achados do ensaio, com as colunas `#`, `Tarefa`, `Local`, `Tipo`, `Problema`, `Prova` e `Correção sugerida`, trate cada achado como os do revisor:

1. O achado `defeito` quebra a execução ou a regressão: aplique nos arquivos da tarefa a "Correção sugerida" que não muda a cobertura, o escopo nem um critério de aceite da spec, sem editar o front-matter (regra approve-plan-04).
2. O achado `a conferir` é um sinal que você julga pela "Prova" e não exige correção: corrija só o que a prova mostra como problema e descarte o resto sem registrar.
3. Valide cada tarefa alterada com `vostok task adjust validate <SPEC_ID> <TASK_ID>` e registre com `vostok task adjust record <SPEC_ID> <TASK_ID> "<resumo>" --ensaio`. A correção que deixa a tarefa inválida e não se acerta pela mensagem da validação é desfeita e vai para o usuário.
4. A correção que muda a cobertura, o escopo ou um critério de aceite da spec não é aplicada: vai para o usuário na mesma pergunta das correções do revisor, com o template `question` (regra approve-plan-12).
5. O ensaio não tem nova rodada: siga para a revisão abaixo, que lê as tarefas já corrigidas.

Execute:

```bash
vostok review brief task <SPEC_ID>
```

Num plano de extensão, passe os IDs das tarefas do plano, os que o `vostok plan approve create-tasks` listou no passo 3 ou, numa aprovação retomada, os das tarefas existentes do plano que foram para o passo 4: `vostok review brief task <SPEC_ID> <TASK_ID>...`. As tarefas originais entram na seção "## Contexto" do roteiro.

Com a saída `Revisão desligada para task.`, siga para o passo 8 e diga na resposta que a revisão está desligada.

Senão, dispare um único subagente `vostok-revisor`, com a mensagem "Rode `<o comando acima>` e siga o que ele imprime. Se parar antes de terminar, devolva a linha `Parcial: <TASK_ID>: <o que falta>; ...`.", sem a conversa; com a linha `Parcial:` no retorno, continue o mesmo subagente pedindo só o que falta (passo 4). Ele lê a spec e todas as tarefas juntas e aponta também as inconsistências entre elas. Sem subagentes na ferramenta, faça a revisão na própria sessão, pelo roteiro impresso, e avise na resposta que ela não foi feita sem contexto.

Com a tabela de achados, que traz a coluna "Tarefa":

1. Descarte o achado que não causaria retrabalho, como estilo ou preferência, sem registrar.
2. Aplique nos arquivos da tarefa de cada achado as correções com "Muda o escopo" igual a `não`, sem editar o front-matter (regra approve-plan-04). Um achado entre tarefas corrige cada tarefa revisada que ele cita. Uma tarefa de "## Contexto" não recebe correção: o achado que só ela resolveria vai para o usuário.
3. Valide cada tarefa alterada com `vostok task adjust validate <SPEC_ID> <TASK_ID>` e registre com `vostok task adjust record <SPEC_ID> <TASK_ID> "<resumo>" --revisor`. A correção que deixa a tarefa inválida e não se acerta pela mensagem da validação é desfeita e vai para o usuário.
4. Num achado com uma parte que muda o escopo e outra que não, aplique só a segunda.
5. As correções com `sim` não são aplicadas: vão para o usuário numa única pergunta, com o template `question`. Sob o aval, o achado que muda o escopo segue o item 6 da seção [Sob o aval](#sob-o-aval).
6. Se aplicou alguma correção, rode `vostok review brief task <SPEC_ID> <TASK_ID>... --rodada <N+1>`, só com as tarefas corrigidas, com N a rodada que terminou (o roteiro mostra `- Rodada: N de M`); as demais entram em "## Contexto". Com o roteiro, dispare o revisor de novo, com a mesma mensagem e a opção `--rodada`, e repita os itens 1 a 6. Com `Limite de M rodada(s) de revisão para task atingido.`, não há nova rodada: o que a última rodada apontou e não foi aplicado vai para o usuário na resposta. Com `Nenhum achado.`, a revisão termina.

### 8. Responder ao usuário

Responda com o template `completion`:

- **O que foi feito:** a pasta das tarefas, a [lista de tarefas](#lista-de-tarefas), a remoção do plano e o novo status da spec.
- **Ensaio:** logo antes de "Revisão", as correções aplicadas pelo ensaio, uma por linha, com a tarefa e o local, ou "Nenhum achado" ou "Ensaio desligado"; as correções do ensaio que mudam o escopo entram na pergunta da revisão, ou numa pergunta própria com a revisão desligada.
- **Revisão:** depois de "O que foi feito", uma tabela com a tarefa, o número de correções aplicadas e o que ficou para o usuário, ou "Nenhum achado" ou "Revisão desligada"; e a pergunta das correções que mudam o escopo, se houver.
- **Verificação:** os comandos executados e o resultado.
- **Pendências:** informe que cada tarefa é carregada para execução com `vostok task load <SPEC_ID> <TASK_ID>` e que o perfil é a sugestão de modelo de cada tarefa.
- **Status das tarefas:** execute `vostok task status <SPEC_ID>` e cole a saída, sem alteração, na seção "Status das tarefas" ([agent/responses-07]).

Esta resposta encerra a persona da skill: o chat volta à persona Coordenador.

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. Formatos próprios desta skill:

### Lista de tarefas

```markdown
| ID | Título | Tipo | Perfil | Bloqueada por |
|---|---|---|---|---|
| TASK-01 | Título curto | tarefa | mecanica | - |
```
