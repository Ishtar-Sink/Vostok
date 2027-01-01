# Changelog

Mudanças de cada versão publicada do vostok. A versão mais recente fica no topo.

## [1.0.0-beta.1] - 2027-01-01

Versão de teste: traz histórias e subtarefas para experimentar antes da 1.0.0. Instale com `sh install.sh --version 1.0.0-beta.1` e volte à oficial com `sh install.sh`. Rode `vostok update` no projeto em que for testar, para receber as skills e as configurações novas. Planos e tarefas que já existem seguem como estavam.

### Recursos

- Histórias entre a spec e a tarefa: o plano com mais de três tarefas passa a agrupá-las em histórias, cada uma com o valor que entrega e os critérios de aceite. O limite é configurável no painel, e 0 desliga. (SPEC-115)
- Aceite por história: o trabalho segue uma história por vez e para no aceite. `vostok story show` reúne os critérios e a prova de cada um, e o usuário aceita ou recusa pelo chat ou pelo painel; a recusa reabre as tarefas indicadas. A skill nova é a `accept-story`. (SPEC-115)
- Histórias no painel: mapa no plano, tarefas agrupadas na spec, nível próprio na tela Trabalho e uma página por história, com o que cada tarefa entregou. (SPEC-115)
- Condução de uma história só, e custo e recusas por história nas métricas. (SPEC-115)
- Subtarefas: uma tarefa maior pode ser dividida em partes, cada uma com o próprio teste. `vostok task subtask red` confirma que o teste falha antes do código, e `green`, que ele passa depois. A tarefa só fecha com todas as partes prontas. (SPEC-116)
- Subtarefa com dados próprios: cada uma tem descrição, passos, a frase do que entregou e os mesmos status da tarefa. (SPEC-136)
- Página da subtarefa no painel, aberta pela tarefa ou pela Árvore do Trabalho, com os passos, a prova, a entrega e o que falta. (SPEC-136)
- `vostok export` gera em JSON um projeto, uma spec ou uma tarefa avulsa, com todos os níveis abaixo, para outro agente ou ferramenta usar, como na sincronização com um board. (SPEC-136)
- Versões de teste: uma versão com sufixo, como esta, sai como pré-lançamento e não substitui a oficial.

### Melhorias

- O agente recebe só a subtarefa da vez, e não a tarefa inteira, o que deixa o contexto menor. (SPEC-136)
- Na Árvore do Trabalho, a linha da tarefa com subtarefas abre e fecha a lista, e a página da tarefa abre pelo "Abrir". (SPEC-136)
- O leitor de tela passa a dizer o nível de cada linha da Árvore do Trabalho. (SPEC-136)

## [0.21.0] - 2026-12-31

Rode `vostok update` em cada projeto para receber as skills, as regras e as configurações do teste manual. O roteiro é opcional: as evidências manuais que já existem continuam valendo como estão.

### Recursos

- Teste manual com roteiro: a evidência manual pode trazer o que preparar, os passos, o que deve acontecer, o que conta como falha e os casos de borda. O roteiro aparece inteiro no painel e, pelo chat, em `vostok task manual`. (SPEC-135, issue #37)
- Teste antes e depois da mudança: com `Antes:` no roteiro, a tarefa espera o resultado de antes para mudar o código. Quando não há como comparar, `--no-before` registra o motivo, e o teste segue só com o depois. (SPEC-135, issue #37)
- Anexos no teste manual: imagens, vídeos e logs entram pelo painel, pelo botão, arrastando ou colando, ou pelo chat com `--attach`. Cada anexo mostra se veio do usuário ou do agente, e antes e depois ficam lado a lado. Anexar é opcional. (SPEC-135, issue #37)
- Teste que continua de onde parou: no painel, cada marca e cada nota é salva na hora e volta ao reabrir a tela. (SPEC-135, issue #37)
- Teste bloqueado: o que não pôde ser testado fica registrado com o motivo, separado do que foi recusado, e volta para teste quando o bloqueio é retirado. (SPEC-135, issue #37)

### Melhorias

- Cada tarefa mostra quantos testes manuais passaram, falharam, estão bloqueados e faltam, no painel e no chat. O que falta testar aparece na fila de conferência e impede a conclusão. (SPEC-135)
- Depois de uma correção, só voltam para teste os casos que falharam, os bloqueados e os que ela afeta (`--retest`). O resultado e os anexos anteriores ficam guardados. (SPEC-135)
- Mudar o roteiro ou um anexo depois da decisão faz o resultado deixar de valer. (SPEC-135)
- O agente prepara o ambiente, coleta o que consegue e acompanha os logs, mas só o usuário marca e decide. (SPEC-135)
- Os documentos finais trazem o resultado e os anexos de cada teste manual. (SPEC-135)

## [0.20.0] - 2026-12-29

Rode `vostok update` em cada projeto para receber as skills, as regras e as configurações novas. O fluxo mais leve e a conferência pela máquina valem para as tarefas criadas a partir desta versão; as que já existem seguem como estavam.

### Recursos

- Condução num comando: `vostok conduct run` aprova, finaliza e commita sozinho sob o aval, registra cada decisão, retoma de onde parou e só para quando precisa do agente ou do usuário. `vostok task commit message` guarda a mensagem de commit junto da tarefa. (SPEC-112)
- Conferência de evidências pela máquina: a evidência é comparada com o que a tarefa prometeu, inclusive o print, pelo texto da página, e a reprovada impede a conclusão. `vostok task oracle check` refaz a comparação. Sob o aval, com `evidence_review: coordenador`, o que a máquina aprova segue sozinho e fica em `vostok task oracle list` e na lista "Para olhar depois" do painel; recusar um desses prints reabre a tarefa. (SPEC-110)
- Próximo passo calculado para spec, plano e projeto: `vostok spec next`, `vostok plan next` e `vostok project next` mostram o que falta e o que fazer. `vostok spec candidates|impact|ids`, `vostok project candidates` e `vostok plan graph` mostram os itens de cada skill, o impacto de um ajuste, a cobertura e as dependências. (SPEC-113)
- Texto de entrega: cada tarefa nova termina com um `entrega.md` curto, com o que foi feito, os problemas encontrados e como ler as evidências, pronto para colar num card. O painel o mostra na aba Entrega, com botão de copiar. (SPEC-130)
- Ideias guardadas: `vostok task later` anota o que não impede a entrega e mostra a lista uma vez, no fim da spec. (SPEC-130)

### Melhorias

- Fluxo de tarefa mais leve: o ensaio e a revisão do roteiro ficam só para as tarefas de risco, a regressão só para quando algo piora, a evidência de teste é aprovada pelo resultado de cada teste citado e a condução segue com as tarefas livres sem esperar a onda inteira. Tarefa nova numa spec já iniciada exige o motivo ou o pedido do usuário. (SPEC-130)
- As respostas do agente terminam com "Preciso de você" quando algo depende do usuário. (SPEC-130)
- Sessões mais curtas: a CLI avisa quando o contexto passa do limite e quando é boa hora de trocar de sessão, com a frase pronta para continuar, e a sessão nova começa mostrando onde você estava. (SPEC-112)
- Os comandos que mudam uma spec, um plano ou um projeto terminam com a linha `Próximo:`, e as skills desses fluxos ficaram menores. (SPEC-113)
- Sob o aval, aceitar uma evidência pelo chat exige `--version` com a versão mostrada. (SPEC-110)
- Ao concluir um refinamento no painel, um botão copia a frase para continuar no chat.

### Correções

- Uma queda de energia ou o disco cheio no meio de uma gravação não zera mais os arquivos do vostok: cada um fica como estava ou é trocado inteiro. Cada gravação passa a esperar o disco, o que deixa um pouco mais lentos os comandos que gravam muitos arquivos. (SPEC-134)
- Arquivo só de leitura, ou numa pasta sem permissão de escrita, é recusado com o nome do arquivo, e a mensagem de erro não se perde com o disco cheio. (SPEC-134)
- Recusar um print de uma tarefa concluída e ser interrompido no meio não perde a recusa: ela aparece na lista e pode ser repetida. (SPEC-134)
- O `vostok update` não apaga mais as perguntas de refinamento gravadas no projeto. (SPEC-133)

## [0.19.1] - 2026-12-26

Reúne tudo o que mudou desde a 0.18.0; a 0.19.0 não foi publicada.

### Recursos

- Tarefa avulsa: `vostok task new` cria um trabalho pequeno sem spec nem plano, com número próprio (`QT-NNN`), pedido, critério de pronto e uma única aprovação. Ela passa pelo mesmo baseline, testes, regressão e evidências, pode ser conduzida e commitada sozinha, aparece na tela Trabalho com página própria e vira spec com `vostok task promote` quando cresce. A skill nova é a `create-task`. (SPEC-108)
- Documentos finais leves: tarefas avulsas e specs de até duas tarefas são encerradas com documentos montados pela CLI a partir dos textos das tarefas, com limite configurável. (SPEC-108)
- Skills de suporte guiadas pela CLI: `vostok persona create|finalize`, `vostok rules add|edit`, `vostok bug new|publish`, `vostok suggest new|publish`, `vostok issue fixes|status|comment` e `vostok spec new|list --issue` gravam os arquivos, numeram as regras, recusam dados pessoais e segredos e publicam só o texto que o usuário viu. (SPEC-114)

### Melhorias

- Aprovar vale só para o que foi mostrado: spec, plano, projeto, regras, identidade visual e o rollback de um cancelamento mostram uma linha `Versão:` e exigem esse valor em `--version`; se o conteúdo mudou, nada é gravado. Rode `vostok update` para receber as skills que já passam a versão. (SPEC-107)
- `vostok documents brand --preview` mostra cores, nome e ícone antes de gravar, e o `spec cancel` aceita `--confirm`, como o `task cancel`; `--confirmar` segue valendo. (SPEC-107)
- `suggest-harness` substitui as skills `suggest-harness-feature` e `suggest-harness-improvement`, que saem do projeto no `vostok update`. (SPEC-114)

### Correções

- O limite de saída da CLI sobe de 25.000 para 28.000 caracteres: o contexto de uma skill cabe numa resposta só também em projetos com caminho longo. Acima disso, a saída segue em partes.
- O cartão "Resultado" do executivo mostra o nome da primeira entrega no lugar da palavra "negrito", e o negrito com código dentro sai formatado nos documentos finais. (SPEC-129)
- `vostok decision report` lista as decisões também depois que a spec é arquivada. (SPEC-129)
- Listas de YAML com itens acentuados são lidas corretamente. (SPEC-114)

## [0.18.0] - 2026-12-22

### Recursos

- Painel redesenhado: casca nova com barra lateral "Em andamento", tela Trabalho em árvore, lista e quadro (com specs e tarefas arquivadas), páginas de item com abas, conferência de evidências em tela cheia que percorre a fila e Configurações em categorias, com busca e barra de salvar. O painel passa para React 19 com a identidade A2. (SPEC-117)
- Ciclo da tarefa num comando: `vostok task advance`, `vostok task wave show|close|advance`, `vostok task commit propose|apply` e `vostok task accept-path` levam uma tarefa ou uma onda da aprovação ao commit, com o próximo passo calculado, conferência de escopo e critérios com prova ligada. (SPEC-111)
- Perguntas e evidências ricas: as perguntas do refinamento ficam num arquivo respondido pelo chat ou pelo painel, numa tela própria, e as evidências ganham título, o que deve acontecer e a marca do usuário em cada item. (SPEC-105)
- Pausa de projeto: `adjust-project` pausa e retoma um projeto com motivo, e a tela Trabalho mostra se ele está em andamento ou pausado, conta todas as specs que faltam e agrupa as specs por onda. (SPEC-127)

### Melhorias

- O limite de turnos dos subagentes passa a ser configurável por persona em `config/models.yml` (`max_turns`), com o engenheiro em 60 de fábrica. (SPEC-124)

### Correções

- Depois de um pull, merge ou troca de branch no meio de uma tarefa, o `check`, o `advance`, o `finish` e a lista de mudanças do painel deixam de acusar como fora de "Mudar" os arquivos que vieram por esses commits, e o `accept-path` deixa de levar dezenas de segundos. (SPEC-128, issue #36)
- O selo "Arquivada" aparece uma vez só na tela Trabalho. (SPEC-127)

## [0.17.0] - 2026-12-09

### Recursos

- Condução pelo aval em três níveis: `vostok conduct propose|grant|next|status|revoke` conduz uma tarefa, uma spec ou um projeto até o status pedido, com o aval preso à versão do plano mostrado ao usuário, um único bloco "Sob o aval" no `vostok context load` e o gancho de parada que avisa commits sem liberação. A skill `conduct` substitui a `conduct-spec`, que vira atalho. (SPEC-103)
- Detalhamento por dependências: o plano é aprovado com só as tarefas cujas dependências estão fechadas, e `vostok task detail ready|brief|validate|record` listam, preparam, validam e registram as tarefas prontas para detalhar, inclusive na condução. (SPEC-109)
- Uma spec filha de projeto aprovado pode ter aval próprio antes do `clear`. (SPEC-120)
- Preparo proporcional: o pacote já traz a passada única para os perfis mecânica e padrão e o modelo pelo perfil, e o `vostok update` troca os valores de fábrica antigos, com uma linha por troca. O `vostok task detail brief` traz recortados os IDs cobertos, os contratos, as dependências concluídas e os trechos de código, dividido em partes. O `validate` imprime `Parcial:` com os arquivos que faltam, as skills de detalhamento mandam gravar cada arquivo ao fechar e limitam as tarefas por subagente, e o relatório de métricas separa preparo e execução por tarefa e avisa quando o preparo passa a execução. (SPEC-123)

### Melhorias

- Saída dos comandos com teto: `--parte` no `context load` e no `task brief`, confirmações curtas com `--detalhe`, formatos do plano em `references/` e mapas de contexto medidos contra o limite. (SPEC-106)
- Configurações › Tarefas no painel ganha as cinco chaves do detalhamento, e o perfil fora de `profile_levels` é recusado. (SPEC-123)

### Correções

- O `vostok update` troca nos mapas instalados os itens movidos para `references/` e remove os itens que o contexto obrigatório já carrega, listando cada mudança. (SPEC-121, SPEC-122)

## [0.16.0] - 2026-12-09

### Recursos

- Cancelar tarefas de uma spec planejada: `vostok task cancel <SPEC_ID> <TASK_ID...> --motivo "..."` marca as tarefas como `cancelled`, grava a data e o motivo no estado e no registro e mostra as canceladas, os IDs da spec que ficaram sem entrega e o que ainda falta. Quando só restam tarefas concluídas ou canceladas, com ao menos uma concluída, a spec passa a `implemented`. (SPEC-119, issue #35)
- O comando recusa, sem alterar nada, tarefa já concluída ou cancelada, tarefa da qual outra fora da lista depende, o cancelamento de todas as tarefas da spec (caminho do `vostok spec cancel`) e tarefa iniciada com arquivos sem commit. Nesse último caso, `--rollback` lista os arquivos com a tarefa de cada um e `--rollback --confirmar` desfaz só os das tarefas citadas. (SPEC-119)
- A tarefa cancelada conta como fechada na onda, nas dependências do `task start`, no `closes_after`, na condução (`vostok spec autonomy next`) e na finalização, e o `vostok task status` mostra as canceladas e os IDs sem entrega. Os documentos finais listam cada cancelada com o motivo e os requisitos sem entrega. (SPEC-119)
- O painel mostra a raia "Canceladas" no quadro, fecha a onda com tarefas canceladas e conta as concluídas sem as canceladas; skill nova `cancel-task`. (SPEC-119)
- Medição de consumo por tarefa: `vostok metrics collect`, ligado pelos hooks Stop e SubagentStop, soma tokens, chamadas e tempo de cada tarefa a partir das transcrições do Claude Code, divide o custo comum entre as tarefas paralelas e atribui o resto à etapa da spec. Falhas só avisam. No Codex, o consumo é estimado pelo tamanho do texto e marcado como estimativa. O `vostok init` e o `vostok update` instalam os hooks. (SPEC-104)
- `vostok metrics report` mostra o consumo por tarefa, spec e projeto, com voltas, retrabalho e perguntas ao usuário, em texto ou `--json`; `--compare` compara a média por tarefa antes e depois de uma versão do harness, e o relatório aponta contexto grande, preparo caro e respostas cortadas, com limites por projeto. (SPEC-104)
- Os documentos finais trazem o consumo total e a média por tarefa contra a referência, quando houver medição, e o registro de execução grava a data e a hora UTC de cada linha. (SPEC-104)

### Melhorias

- O rollback do `vostok spec cancel` passou para um módulo compartilhado com o `vostok task cancel`, com as mesmas mensagens; fora de um repositório git, a conferência de arquivos sem commit é pulada. (SPEC-119)

## [0.15.2] - 2026-12-09

### Correções

- O freio de voltas não soma mais as recusas do hook de sessões diferentes: a contagem recomeça no início de cada sessão e depois de cada compactação, e a da regra context-load recomeça também quando o `vostok context load` termina completo. Três recusas seguidas na mesma sessão ainda acionam o freio, e as contagens dos outros sinais não mudam. No Codex e no Cursor, sem hook de início de sessão, a contagem zera só no context load completo. (SPEC-118)
- A recusa do `vostok context load` com pipe ou redirecionamento passa a dizer que, se a saída for longa e a ferramenta a salvar em arquivo, o agente lê esse arquivo inteiro em vez de encurtar a saída. (SPEC-118)

## [0.15.1] - 2026-12-08

### Correções

- O `vostok task evidence` não esgota mais a memória ao calcular a impressão das entradas: cada arquivo é lido em blocos de 64 KiB com o BLAKE3, sem guardar o conteúdo. Com `Depende: .` num projeto com uma pasta de build de 25 GB, o processo passava de 14 GB e travava a máquina; nos testes com arquivos de 2 e 4 GB, o pico fica abaixo de 1 GB. (SPEC-102)
- As pastas citadas em `Depende:` e em `Mudar` são listadas pelo git, sem os arquivos ignorados, inclusive nos submódulos; os links simbólicos entram pelo destino, sem ser seguidos, e o link citado diretamente é seguido uma vez. Uma pasta citada inteira no `.gitignore` é percorrida sem `.git`, `node_modules` e `target` abaixo dela, com um aviso, e um arquivo ignorado conta quando citado pelo nome. (SPEC-102)
- A impressão ganha o prefixo `v2:`: depois da atualização, as evidências e as verificações já guardadas rodam de novo uma vez. (SPEC-102)
- Uma evidência cujo arquivo de entrada muda durante a rodada é gravada com um aviso, mas fica fora do índice de reaproveitamento e roda de novo na vez seguinte. (SPEC-102)

## [0.15.0] - 2026-12-06

### Recursos

- Projetos acima da spec: `vostok project new` cria um projeto `PRJ-NNN` com o brief, os insumos e a decomposição em specs propostas, e `vostok project list` e `vostok project status` mostram o andamento calculado das specs filhas, ligadas pelo campo `parent`. (SPEC-098)
- A decomposição é validada com `vostok project validate` e aprovada com `vostok project approve`, que cria uma spec em rascunho por spec proposta; as specs filhas são refinadas juntas, com as perguntas deduplicadas numa rodada do projeto, e `vostok project analyze` cruza as specs e aponta conflitos e contratos sem consumidor. (SPEC-098)
- Aval do projeto inteiro: `vostok project autonomy grant` conduz as specs filhas em ondas pela ordem do `vostok project plan`, só com o projeto `clear`, e o aval acaba sozinho quando um contrato entre as specs muda. O projeto também é fechado e arquivado, e as voltas dele são contadas. (SPEC-098)
- O painel ganha a lista de projetos e a página de cada projeto, com as specs filhas, a ordem, as pendências, as voltas e o aval; skills novas `create-project`, `decompose-project`, `adjust-project`, `approve-project` e `refine-project`. (SPEC-098)
- Cancelar uma spec: `vostok spec cancel <SPEC_ID> --motivo "..."` encerra uma spec de `draft` a `planned`, arquiva a spec com as tarefas sem documentos finais e revoga o aval. Com tarefa em execução, o comando recusa e oferece o rollback dos arquivos, aplicado só com `--confirmar`. (SPEC-100)
- A tela da spec no painel oferece cancelar com o motivo, a lista mostra o status `cancelled`, o projeto pai ignora a filha cancelada no andamento e lista as canceladas com o motivo; skill nova `cancel-spec`. (SPEC-100)
- Espaço das pastas de build: `vostok build space` soma as pastas de build do checkout e das worktrees contra o limite (20 GB por padrão), marca as cópias com tarefa em execução e sai com código 1 acima do limite. As pastas e o limite ficam no grupo Tarefas da tela Configurações; sem pastas configuradas, cada `target` ao lado de um `Cargo.toml` é detectada. (SPEC-099)
- `vostok build clean --maiores | --todas | --atual` limpa as pastas rodando o comando de cada uma: as maiores primeiro, só até ficar abaixo do limite e pulando as worktrees em execução, ou todas, ou só as da cópia atual, com o espaço liberado por pasta e no total. No fim de cada onda acima do limite, o `vostok task finish` mostra o bloco `## Espaço de build` e a `finish-task` pergunta onde limpar. (SPEC-099)

### Correções

- Na condução autônoma, a tarefa que fica em `validating` à espera de fechamento por outra tarefa conta como à espera, como a `executed`: o `vostok spec autonomy next` pede o commit da onda e segue, em vez de parar com "nada a avançar sozinho". (SPEC-101)

## [0.14.0] - 2026-12-05

### Recursos

- A CLI passa a medir as voltas do agente: o mesmo portão repetido sem mudança, a alternância entre dois portões, ajustes demais na mesma tarefa ou o achado do revisor reaberto, rodadas de revisão sem progresso, validações recusadas seguidas, criação de tarefas ou reaprovação repetida, recusas repetidas do hook e a mesma pergunta feita de novo. Cada volta acima do teto é gravada em `vostok/work/voltas/<SPEC_ID>.md` e avisada no bloco `## Voltas detectadas` no fim da saída, sem mudar o código de saída. Na falha repetida da mesma tarefa, o aviso propõe dividi-la. (SPEC-097)
- Freio de emergência na condução autônoma: quando uma volta chega a teto vezes `brake_multiplier` (3 por padrão), o `vostok spec autonomy next` devolve `parar-e-perguntar` com o motivo, até um novo aval. (SPEC-097)
- Comandos novos: `vostok loops status <SPEC_ID|harness>` lista as voltas agrupadas, `vostok loops suggest` mostra o percentil 75 do histórico arquivado ao lado de cada teto, `vostok decision answer` registra as respostas do usuário e avisa a pergunta repetida com a resposta vigente, e `vostok decision report` traz as decisões e as voltas do último aval. (SPEC-097)
- Os tetos de cada sinal ficam em `config/loops.yml`, ajustáveis no grupo Voltas da tela Configurações do painel, e as telas da spec e da tarefa mostram o selo de voltas, com o freio em destaque, e a lista de cada volta. (SPEC-097)

### Melhorias

- O `vostok plan approve validate` separa as tarefas ainda em detalhamento das malformadas, e o pedido ao subagente nas skills `approve-plan` e `adjust-task` pede a linha `Parcial:` com o que faltou quando ele para antes de terminar. (SPEC-097)
- Na retomada depois de uma compactação, o `vostok hook session-start` mostra a seção `## Onde você estava`. (SPEC-097)

### Correções

- O `vostok hook pre-bash` não recusa mais um comando que só cita o carregamento de contexto dentro de heredoc ou de aspas, e continua recusando o comando real com pipe ou redirecionamento. (SPEC-097)

## [0.13.0] - 2026-12-04

### Melhorias

- O `vostok task depends add|remove` passa a mudar a dependência de tarefa pendente ou aprovada, e não só de tarefa em execução. As ondas das tarefas ainda não iniciadas são recalculadas, a tarefa aprovada continua aprovada, e só a tarefa concluída é recusada. A skill `adjust-task` descreve o caso. (SPEC-095, issue #29)
- Na condução autônoma, o `vostok spec autonomy next` não para mais numa tarefa executada que espera o fechamento de tarefas de ondas seguintes (`closes_after`). Ele pede o commit da onda, segue para a onda seguinte com a espera citada no motivo e volta à `finish-task` da tarefa quando as esperadas ficam concluídas. A condução para, com o motivo, quando a tarefa esperada não existe ou quando nenhuma onda seguinte tem o que fazer. (SPEC-096, issue #30)

## [0.12.0] - 2026-12-04

### Recursos

- A tela Configurações do painel passa a ajustar todas as chaves dos arquivos de `vostok/config/`, e não só as 15 de antes, organizadas por grupo, com um campo por tipo: número com botões de passo, interruptor, seleção, lista, cor com seletor e prévia, caminho com navegador de pastas e valores compostos editados item a item. As mudanças de vários grupos são gravadas de uma vez, tudo ou nada, preservando os comentários; chave estrutural pede confirmação com o aviso de impacto, contador de `sequences.yml` igual ou abaixo do maior ID é recusado, e as chaves gravadas por uma skill mostram o pedido pronto para o chat. (SPEC-092)
- O grupo novo Tema reúne as cores do tema claro e do escuro, as fontes e a marca dos documentos, separado de Documentos, e a CLI recusa cor fora de `#rrggbb`. (SPEC-092)
- O agente não altera mais a configuração do harness: o hook novo `vostok hook pre-edit`, instalado pelo `vostok update`, e o `vostok hook pre-bash` recusam a edição e a escrita em `vostok/config/`, e a recusa indica o local no painel (Configurações › grupo › campo) com o link `/configuracoes#<chave>`, que abre o campo destacado. A regra `[agent/boundaries-06]` cobre as ferramentas sem hook. (SPEC-092)

## [0.11.2] - 2026-12-03

### Correções

- O `vostok commit commit` repassa ao `git commit` as opções escritas depois de `--`, como `vostok commit commit <caminhos> -- --no-verify`, e recusa antes do commit as que conflitam com ele, como `--amend`, `-m` e `-a`. A skill `approve-commit` documenta o uso e só repassa uma opção pedida pelo usuário. (SPEC-090)
- Na condução autônoma, o `vostok spec autonomy next` não pede mais de novo o commit de uma onda já commitada quando uma onda seguinte muda o mesmo arquivo: o arquivo sem commit conta para a onda mais recente que o lista e já começou, e o motivo do portão lista só os arquivos da onda. (SPEC-091)

## [0.11.1] - 2026-12-02

### Correções

- Sob o aval com `evidence_review: usuario`, o Coordenador não para mais para pedir a conferência de evidências cujo tipo o projeto não exige em `evidence_review_kinds`, como logs num projeto que só confere prints: só os tipos exigidos esperam o usuário. O `vostok spec autonomy next` passa a indicar `finish-task` para a tarefa em `validating`, retomando a finalização interrompida em vez de parar a condução. (SPEC-089)

## [0.11.0] - 2026-12-02

### Recursos

- A skill nova `conduct-spec` inicia e encerra a condução autônoma pelo chat: um pedido como "conduza a SPEC-NNN até implemented" vira o aval da spec com as palavras do usuário (até `implemented` quando o destino não é dito), e a condução segue de portão em portão, com um commit por onda pela `approve-commit`. Pedir para parar revoga o aval, e perguntar pelo andamento só mostra as decisões, sem agir na spec. Sem o número da spec, a skill pergunta qual conduzir. (SPEC-087, SPEC-088, issue #26)
- O comando `vostok spec autonomy next <SPEC_ID>` mostra o próximo portão da spec sob o aval (`Próximo: <skill> <argumentos>` e o motivo), só lendo os arquivos, ou sai com código 1 e a linha `Parar:` com o motivo: sem aval, aval de outra spec, destino alcançado, conferência do usuário pendente ou tarefa bloqueada. (SPEC-087, issue #26)

## [0.10.0] - 2026-12-02

### Recursos

- Condução autônoma por spec: o comando `vostok spec autonomy grant <SPEC_ID> --ate <status> --motivo "<palavras do usuário>"` dá a uma spec, em qualquer status de `draft` a `implemented`, o aval para o Coordenador seguir pelos portões sem perguntar, até o status escolhido. O `revoke` encerra o aval mantendo o histórico, e o `status` sai com código 0 só quando a própria spec tem aval ativo; o aval nunca vale para outra spec, e o `vostok context load` cita o aval ativo pelo ID. (SPEC-082, issue #26)
- O arquivo novo `config/autonomy.yml` define as checagens C1 a C6 da regra de confiança, quem confere as evidências sob o aval (`usuario` ou `coordenador`), o limite `max_decisions` e os efeitos externos liberados (`push`, `tag`, `release`, `issue_comment`, `issue_close`), todos desligados por padrão. Mudar o arquivo encerra as conduções em curso até um novo aval. (SPEC-082, issue #26)
- O comando `vostok decision log` registra cada decisão autônoma em `work/decisoes/<SPEC_ID>.md`, com as checagens e a fonte obrigatória, e recusa sem aval, sem fonte, com efeito externo desligado, com a validação da etapa falhando ou no limite de decisões. O `vostok task evidence --reviewed <EV-NN> --origem autonoma` grava a conferência feita pelo Coordenador, aceita só sob o aval e com `evidence_review: coordenador`. (SPEC-082, issue #26)
- No painel, a tela de configurações ganha o grupo Autonomia, e a página da spec mostra o selo "Condução autônoma", com o intervalo do aval e as decisões com a fonte, só para leitura. A finalização leva as decisões ao documento técnico e as arquiva com a spec. (SPEC-082, issue #26)

### Melhorias

- As skills `refine-spec`, `approve-spec`, `plan-tasks`, `approve-plan`, `approve-task`, `execute-task`, `finish-task`, `approve-commit` e `finalize-spec` seguem sob o aval da própria spec quando todas as checagens passam e perguntam quando não. Sob o aval, o Coordenador commita só os arquivos da spec, a onda de uma tarefa pode ir para subagente, e um efeito externo fora da lista para e pergunta. (SPEC-082, issue #26)

## [0.9.5] - 2026-12-01

### Correções

- Num plano de extensão, a aprovação passa a considerar os arquivos que as tarefas já existentes da spec vão criar: a tarefa nova que altera um desses arquivos é aceita quando depende, direta ou indiretamente, da tarefa que o cria, e o `vostok plan approve mark-planned` conclui a aprovação. Sem a dependência, o arquivo continua recusado, e o plano inicial não muda. (SPEC-085, issue #27)
- O `registro.md` de uma tarefa em pasta que está vazio, ausente ou sem as seções, e ainda não tem nenhuma linha, é recriado pelo template, com o aviso `TASK-NN: registro.md restaurado pelo template`, no `vostok plan approve validate`, no `mark-planned` e no `vostok task adjust validate`, em vez de travar a aprovação com "seção ausente". Um registro com histórico nunca é sobrescrito e continua recusado. A skill `approve-plan` passa a proibir o detalhamento de criar, editar ou regravar `estado.yml`, `registro.md` e `README.md`. (SPEC-086, issue #28)

## [0.9.4] - 2026-11-30

### Recursos

- Personas do projeto: um arquivo em `personas/custom/<nome>.md` é carregado por `vostok context load --persona <nome>`, fica fora do manifesto e de pé depois do `vostok update` e ganha a própria definição de subagente em cada ferramenta. Uma persona do projeto com o nome de uma persona do harness é ignorada com aviso, e a do harness continua valendo. (SPEC-081, issue #25)
- A skill nova `create-persona` cria a persona do projeto no formato das personas do harness, recusa nomes reservados e roda o `vostok update` para gerar os subagentes. (SPEC-081, issue #25)
- Revisão da diff por persona especialista: o arquivo novo `config/reviews.yml` liga personas à revisão do código de cada tarefa pelo mapa `diff_reviewers` (padrões de caminho em `quando`, `momento` `after_check` ou `before_done` e `bloqueia`), e o comando `vostok review personas <SPEC_ID> <TASK_ID>` lista as personas aplicáveis a uma tarefa. (SPEC-081, issue #25)
- Os comandos `vostok review brief diff`, `vostok review record diff` e `vostok review decide diff` montam o pedido com a diff da tarefa, sem a pasta de trabalho do harness e sem `.env`, gravam os achados com severidade `bloqueia`, `recomenda` ou `observa` em `revisoes/<persona>.md` e registram a decisão do usuário (`corrigir`, `aceitar` ou `nova-tarefa`, com motivo). A rodada seguinte só revisa se a diff mudou, dentro de `review_rounds.task`. (SPEC-081, issue #25)
- O `vostok task reviews` mostra os achados por tarefa e persona, o `vostok task finish` recusa a tarefa com achado `bloqueia` sem decisão ou marcado para corrigir, e a aba Mudanças da tarefa no painel ganha a seção só de leitura "Revisão da diff". (SPEC-081, issue #25)

### Melhorias

- As skills `approve-plan` e `execute-task` carregam as personas pelo mapa `load_personas` de `config/reviews.yml`, no lugar da condição fixa do UI/UX Designer; sem o arquivo, o UI/UX continua carregado pelas mesmas extensões de interface. As skills `execute-task` e `finish-task` rodam a revisão da diff nos momentos `after_check` e `before_done`. (SPEC-081, issue #25)

## [0.9.3] - 2026-11-30

### Recursos

- O comando novo `vostok task set <SPEC_ID> <TASK_ID>` muda título, descrição, rótulos, modelo sugerido e tipo de uma tarefa em qualquer status menos `done`, com `--titulo`, `--descricao`, `--rotulos`, `--modelo` e `--tipo`, sem devolver a tarefa para aprovação e sem zerar testes, regressão nem conferências. O título e o card do `README.md` acompanham a mudança, e o histórico de ajustes ganha uma linha com o antes e o depois de cada campo. (SPEC-080, issue #24)
- Com `vostok task set <SPEC_ID> --de <arquivo>`, várias tarefas da mesma spec mudam de uma vez, a partir de um mapa por tarefa. O pedido é conferido inteiro antes de gravar: com uma tarefa `done`, um tipo fora de `task_types` ou um valor vazio, nenhuma tarefa muda e todos os problemas são listados. (SPEC-080, issue #24)
- Prévia do ensaio das tarefas: o comando `vostok task rehearse <SPEC_ID> <TASK_ID>` roda uma vez o Baseline, as evidências automáticas e os comandos rotulados da Verificação de uma tarefa ainda não iniciada e aponta os defeitos que só aparecem rodando, e o `vostok update` acrescenta a chave `rehearsal.task` a `config/main.yml`. As skills ainda não chamam o ensaio; isso chega numa próxima versão. (SPEC-077)

### Melhorias

- A skill `adjust-task` passa a aplicar pelo `vostok task set` os pedidos de mudar título, descrição, rótulos, modelo ou tipo, sem editar a tarefa nem exigir nova aprovação; antes, a mudança de tipo era recusada e exigia um novo plano. (SPEC-080, issue #24)

## [0.9.2] - 2026-11-19

### Melhorias

- A quantidade de rodadas da revisão sem contexto passa a ser configurada por tipo, no grupo novo `review_rounds` de `config/main.yml`, com `spec`, `plan` e `task` independentes, cada um com um inteiro de 1 a 5. Chave ausente ou vazia vale 1, e outro valor é recusado com uma mensagem que diz o que corrigir. (SPEC-076)
- O `vostok review brief` aceita `--rodada <N>`, com padrão 1: dentro do limite, o roteiro traz a linha `- Rodada: N de M`; acima dele, o comando imprime só `Limite de M rodada(s) de revisão para <fluxo> atingido.` e termina sem erro. A revisão desligada em `review` continua desligada em qualquer rodada. (SPEC-076)
- As skills `refine-spec`, `adjust-spec`, `plan-tasks`, `adjust-plan`, `approve-plan` e `adjust-task` deixam a segunda rodada fixa e pedem a rodada seguinte à CLI só depois de aplicar uma correção; no limite, o que sobrou vai para o usuário. (SPEC-076)
- O padrão distribuído é 1 rodada em cada tipo, e o `vostok update` acrescenta `review_rounds` aos projetos instalados, mantendo o valor que o projeto já tiver. Com isso, projetos instalados passam de até 2 para 1 rodada; para voltar a 2, use `review_rounds.<fluxo>: 2`. (SPEC-076)

## [0.9.1] - 2026-11-19

### Recursos

- Logs, prints e vídeos de evidência já gravados com o mesmo comando sobre os mesmos arquivos são copiados em vez de gerados de novo, na mesma tarefa, entre tarefas e entre specs, inclusive no baseline do início da tarefa. A cópia guardada é conferida pelo SHA-256 antes de ser usada, a conferência já feita pelo usuário vem junto quando o arquivo é idêntico e o registro da tarefa ganha a linha `reaproveitada` com a origem. (SPEC-075)
- O subitem novo `Depende:` diz de quais arquivos ou pastas a saída da evidência depende; sem ele, vale a árvore do projeto. A aprovação do plano e o ajuste de tarefa recusam o caminho que não existe, que fica fora do projeto ou na pasta de trabalho do harness, e a aprovação do plano pede o subitem em todo print e vídeo. (SPEC-075)
- Os comandos novos `vostok task reuse candidates <SPEC_ID>` e `vostok task reuse apply` oferecem prints e vídeos de specs anteriores como baseline da tarefa nova, com a origem, a data e se os arquivos de que dependem mudaram, e só copiam com a decisão do usuário em `--motivo`. A skill `execute-task` faz essa pergunta antes do primeiro início da spec. (SPEC-075)
- A opção `--sem-reaproveitar` em `vostok task start`, `vostok task baseline` e `vostok task evidence` roda todos os comandos, e a chave `evidence_reuse: desligado` em `config/tasks.yml` desliga o reaproveitamento. (SPEC-075)

### Melhorias

- O ajuste que muda só as evidências de uma tarefa já testada mantém os testes e a regressão aprovados, a skill `adjust-task` dispensa o revisor e o `vostok task tests` roda só os comandos rotulados novos ou mudados. Mudar passos, critérios, baseline ou código continua refazendo tudo. (SPEC-075)

## [0.9.0] - 2026-11-19

### Melhorias

- A aprovação do plano dispara um único revisor sem contexto para todas as tarefas, no lugar de um por tarefa. Ele lê a spec e as tarefas juntas e aponta, além do que causaria retrabalho em cada uma, o que não bate entre elas: o mesmo arquivo criado por duas tarefas, um passo que usa o resultado de outra tarefa sem depender dela, duas tarefas da mesma onda mudando o mesmo arquivo, nomes ou contratos diferentes para a mesma coisa e IDs da spec sem tarefa. Num plano de extensão, só as tarefas novas são revisadas, e a segunda rodada revisa só as tarefas corrigidas. (SPEC-074)
- O `vostok review brief task <SPEC_ID> [TASK_ID...]` aceita nenhuma ou várias tarefas. Sem ID, lista todas as tarefas da spec; com IDs, lista as demais na seção "## Contexto", só para achar inconsistências. A tabela de resposta ganhou a coluna "Tarefa". (SPEC-074)
- O ajuste de tarefa (`adjust-task`) revisa a tarefa ajustada com as demais como contexto; o achado que só outra tarefa resolveria vai para o usuário. (SPEC-074)
- O padrão distribuído revisa só as tarefas: `review.spec` e `review.plan` vêm em `false` e `review.task` em `true`, e a chave ausente ou vazia segue a mesma regra. Projetos já instalados mantêm o valor que têm em `config/main.yml`. (SPEC-074)

## [0.8.0] - 2026-11-18

### Recursos

- A tela da tarefa no painel ganhou a aba "Mudanças", com tudo o que a tarefa alterou no código desde o início da execução. A leitura é lado a lado por padrão, com a opção unificada. Nas linhas quase iguais, a palavra trocada aparece em negrito, e cada trecho traz uma frase de quem fez a tarefa. A comparação se atualiza durante a execução e fica guardada, sem mudar mais, quando a tarefa é concluída. (SPEC-063)
- A comparação deixa de fora o que não é da tarefa: os arquivos que já estavam alterados quando ela começou, o que está no "Mudar" de outras tarefas, a pasta do harness e os redirecionamentos de skills e agentes, menos os caminhos do "Mudar" da própria tarefa. (SPEC-063)
- A skill `execute-task` e o `vostok task brief` pedem a frase de cada trecho da comparação antes do `vostok task check`. (SPEC-063)

### Correções

- O `vostok plan score` e a validação do plano contam um arquivo novo como criado só na primeira tarefa da cadeia de dependências; as tarefas seguintes que o listam o contam como alteração. Num plano de extensão, a tarefa nova também conta como alteração o arquivo que uma tarefa original já tem no "Mudar". (SPEC-072, issue #23)
- Os documentos finais deixam de cobrar a conferência de evidências que o projeto dispensa em `evidence_review_kinds`. Essas evidências aparecem à parte, como "sem conferência exigida", na linha de métricas, no cartão "Qualidade" e na barra de evidências, e o "N de M" conta só as que pedem conferência. (SPEC-073)

## [0.7.1] - 2026-11-18

### Correções

- Uma spec com tarefas já executadas volta a aceitar ajustes, o registro de edições manuais e uma nova aprovação. A aprovação passa a guardar, no campo `approved_disk` da spec, quais componentes afetados existiam naquele momento, e a validação confere as ações contra esse registro, e não contra os arquivos que as tarefas criaram ou apagaram. Componentes acrescentados depois continuam conferidos contra o disco, e specs aprovadas antes desta versão que já têm tarefas aceitam o ajuste e ganham o registro na próxima aprovação. (SPEC-068, issue #22)

## [0.7.0] - 2026-11-18

### Recursos

- Um revisor sem o contexto da conversa confere a spec refinada, o plano e cada tarefa detalhada antes da aprovação, e de novo a cada ajuste, e aponta só o que causaria retrabalho na execução. As correções que não mudam o escopo são aplicadas e validadas sozinhas; as que criam requisito, mudam o escopo ou um critério de aceite viram uma única pergunta ao usuário; são no máximo duas rodadas por etapa. O revisor é a persona nova `revisor`, gerada como o subagente `vostok-revisor`. (SPEC-067)
- O comando novo `vostok review brief <spec|plan|task> <SPEC_ID> [TASK_ID]` imprime o roteiro do revisor: o modelo do perfil `julgamento`, a persona, o que procurar, os arquivos e o formato da resposta. A chave `review` de `config/main.yml` desliga a revisão de cada etapa (`spec`, `plan` e `task`); sem a chave, as três ficam ligadas. (SPEC-067)

### Melhorias

- O `vostok spec adjust record`, o `vostok plan adjust record` e o `vostok task adjust record` aceitam `--revisor`, que grava o ajuste com a origem `revisor` no histórico. (SPEC-067)
- Os documentos finais mostram à parte quantos ajustes vieram do revisor, na linha "Revisão" das métricas e no cartão "Esforço" do executivo, só quando há algum. (SPEC-067)
- As skills `refine-spec`, `adjust-spec`, `plan-tasks`, `adjust-plan`, `approve-plan` e `adjust-task` ganharam o passo da revisão; na `approve-plan`, cada tarefa tem um revisor próprio, vários ao mesmo tempo. (SPEC-067)

## [0.6.11] - 2026-11-17

### Correções

- O texto de prova que termina em `=` ou `:`, como `ms=`, nunca era encontrado no log e só falhava no fim do fluxo. Agora o `vostok plan approve validate`, o `vostok task approve validate` e o `vostok task adjust validate` recusam esse texto no Trecho e na Falha, com a correção: `ms=...` para aceitar qualquer valor ou o texto com o valor. (SPEC-066, issue #21)
- O `vostok task evidence --antecipada` explica o Trecho que aparece só dentro de um texto maior, com a linha e a correção, e informa a rodada de onde vieram as evidências, lembrando de rodar o `vostok task check` de novo quando o Trecho não aparece. (SPEC-066, issue #21)
- A skill `approve-plan` descreve a regra com os exemplos. (SPEC-066)

## [0.6.10] - 2026-11-17

### Melhorias

- A verificação de uma tarefa roda uma vez no caminho comum, e não três: o `vostok task check` e o `vostok task tests` que passam gravam a rodada em `validation/run.yml`, e o `vostok task evidence --antecipada` e o `vostok task tests` a reaproveitam quando a Verificação, o Baseline e os arquivos de "Mudar" não mudaram. O registro diz de qual rodada veio o resultado, a tentativa não é contada e a regressão roda sempre. (SPEC-065, issue #20)
- A opção `vostok task tests --forcar` roda a Verificação mesmo com rodada válida, e a configuração `verification_reuse` em `config/tasks.yml` escolhe o que a impressão compara: `mudar` (padrão), `arvore` (árvore do projeto, sem a pasta de trabalho) ou `nunca` (comportamento anterior). (SPEC-065, issue #20)
- O `vostok plan approve validate`, o `vostok task approve validate` e o `vostok task adjust validate` avisam do `grep` que derruba a Verificação sob `pipefail` quando não acha nada (`$(grep ... | ...)` ou `grep ... | wc -l` sem `|| true`), sem recusar a tarefa. (SPEC-065, issue #20)
- As skills `execute-task`, `finish-task` e `approve-plan` descrevem o reaproveitamento da rodada e o `set -e` com `pipefail` da Verificação. (SPEC-065)

## [0.6.9] - 2026-11-17

### Recursos

- O comando novo `vostok plan extend <SPEC_ID>` cria o plano de extensão de uma spec `planned`: só com os IDs que nenhuma tarefa cobre e os mudados cobertos só por tarefas concluídas, com as tarefas novas numeradas depois da última e a primeira onda depois da maior existente. O plano passa pelo `score`, pelo `validate` e pela aprovação como o inicial, e a aprovação cria só as tarefas novas, sem alterar as existentes. (SPEC-058, issue #15)
- A reaprovação de uma spec ajustada grava em `extend_ids` os IDs mudados cobertos só por tarefas concluídas e indica `vostok plan extend` quando há IDs que pedem tarefa nova. (SPEC-058)

### Melhorias

- O `vostok plan create` numa spec `planned` indica o `vostok plan extend`. (SPEC-058)
- As skills `approve-spec`, `plan-tasks`, `adjust-plan` e `approve-plan` tratam o plano de extensão. (SPEC-058)

## [0.6.8] - 2026-11-17

### Correções

- O selo "N a conferir" do quadro e o `vostok task reviews` deixam de contar a evidência que ainda não foi gerada: ela aparece como "não gerada", numa coluna própria do `reviews` e numa seção própria da tela da tarefa, em cinza e sem os botões de conferência. (SPEC-062)
- O `vostok task start` deixa a tarefa em `in_progress`, sem depender do `vostok task begin`; a opção `--fila` mantém a tarefa na fila para a onda com subagentes, que segue com o `begin`. Uma sessão que pule o `begin` não deixa mais a tarefa parada na fila do painel. (SPEC-062)

### Melhorias

- A skill `execute-task` usa `vostok task start --fila` só nas tarefas entregues a subagentes. (SPEC-062)

## [0.6.7] - 2026-11-17

### Correções

- Uma evidência recusada e depois trocada ou removida num ajuste não trava mais a conclusão da tarefa: a recusa sai no ajuste e em toda geração de evidências, e o `vostok task finish` não a conta. Uma tarefa já travada destrava com `vostok task evidence <SPEC> <TASK>` seguido do `finish`, depois de instalar esta versão e rodar `vostok update`. (SPEC-061, issue #19)
- A mensagem do `finish` sobre uma recusa indica o `--antecipada` só com a tarefa em execução, e `vostok task evidence <SPEC> <TASK>` nos demais status. (SPEC-061, issue #19)
- A conferência de uma evidência que saiu da tarefa fica no `conferencias.md` com o ID `-` e o estado `removida`, e o ID atual aponta só para a evidência nova. O painel a mostra como "a conferir". (SPEC-061, issue #19)

### Recursos

- O comando novo `vostok task mark-criteria <SPEC_ID> <TASK_ID> <N...>` marca os critérios de conclusão pelo número sem contar como edição manual; a skill `finish-task` passa a usá-lo. (SPEC-061)

### Melhorias

- A tarefa iniciada fica na fila (`queued`) depois do baseline e só entra em execução com `vostok task begin`; a skill de execução roda o `begin` na sessão e em cada subagente. (SPEC-054)
- A geração antecipada de evidências deixa a tarefa em `awaiting_review` até a última conferência, pelo chat ou pelo painel, que a leva a `executed`; uma recusa a devolve a `in_progress`. (SPEC-054)
- O quadro do painel ganhou as raias "Na fila" e "Aguardando conferência", e cada tarefa mostra o selo "N a conferir" com link para a conferência. (SPEC-054)

## [0.6.6] - 2026-11-17

### Recursos

- Depois de conferir as evidências de várias tarefas no painel, basta dizer "conferi" no chat: a skill nova `review-evidence` monta o lote, pergunta uma única vez pelo que ficou sem decisão, finaliza em sequência as tarefas aceitas, corrige as recusadas e responde com uma tabela do lote. (SPEC-053)
- O comando novo `vostok task reviews [SPEC_ID] [TASK_ID...]` lista numa tabela por spec o que cada tarefa tem a conferir, o que foi aceito e o que foi recusado, com a origem e o motivo, inclusive nas tarefas em arquivo único. Sem spec, usa a spec em execução e, com mais de uma, sai com código 2 e lista as candidatas. (SPEC-053)

### Melhorias

- As skills de execução e de finalização indicam a `review-evidence` quando o usuário volta do painel com várias tarefas conferidas. (SPEC-053)

## [0.6.5] - 2026-11-17

### Melhorias

- A aprovação do plano e o ajuste de tarefa recusam a evidência cuja Falha repete um texto do Trecho, que sempre acusaria numa entrega certa, e avisam a Falha com uma condição sobre o valor, como "maior que" ou "sem". (SPEC-059)
- O painel mostra essas Falhas em cinza, como "não dá para buscar" com o motivo, em vez de vermelho, inclusive nas tarefas antigas; a CLI e o painel seguem os mesmos casos. (SPEC-059)
- O agente tem uma regra nova, `rules/agent/evidence.md`, sobre como escrever a Falha, carregada em todo projeto; a skill de aprovação do plano traz um exemplo certo e um errado. (SPEC-059)
- O técnico de cada tarefa segue uma forma única, escolhida pelo usuário: uma frase, o panorama em prosa e depois tabelas com o que muda e as decisões. A aprovação do plano e a finalização da tarefa escrevem nessa forma. (SPEC-059)

## [0.6.4] - 2026-11-17

### Melhorias

- Um ajuste numa tarefa em execução mantém o resultado dos testes e da regressão quando a Verificação, o Baseline e os arquivos da tarefa não mudaram; se o código mudar depois dos testes, a finalização pede os testes de novo. (SPEC-057, issue #17)
- O ajuste diz, por evidência, se a conferência cai ou fica: cai quando o comando ou o tipo mudou, fica se a saída não mudar. A conferência mantida depois de um Trecho ou uma Falha trocados ganha a marca "conferida sob o trecho anterior", também no painel. (SPEC-057, issue #16)
- A CLI procura os textos do Trecho e da Falha com a mesma regra do painel, garantida por uma tabela de casos comum. O `vostok task evidence --antecipada` avisa o trecho que não apareceu e a falha que apareceu, e o `vostok task adjust validate` e o `vostok plan approve validate` avisam a falha que já aparece no baseline, sem recusar. (SPEC-057, issue #16)
- As skills de ajuste e de aprovação do plano descrevem o que um ajuste mantém e a regra da busca no Trecho. (SPEC-057, issue #16)

## [0.6.3] - 2026-11-16

### Melhorias

- O agente segue uma regra de escrita para pessoas e um glossário dos termos do harness: specs, tarefas, evidências e respostas abrem pelo resultado, com frases curtas e sem siglas no texto corrido. A resposta de conclusão começa pelo efeito para quem pediu. (SPEC-055)
- A spec refinada traz a razão de cada decisão, com a origem numa coluna própria, e o estado atual começa pelo que o usuário vê hoje. Os critérios das tarefas dizem em palavras o que fica comprovado, e o resumo de cada tarefa abre pelo resultado. (SPEC-055)
- As evidências aceitam os campos opcionais Mostra, Cobre, Onde olhar e Reproduzir; as tarefas no formato atual continuam válidas, e o `vostok update` acrescenta os campos aos projetos instalados. (SPEC-055)
- A janela de conferência do painel abre pelo que a evidência mostra, onde olhar e o que seria falha, sem blocos "Não se aplica"; o log mostra o trecho esperado em verde e a falha em vermelho, e os tempos citados num vídeo levam ao momento com um clique. (SPEC-055)
- A finalização calcula as métricas da spec (ciclo com hora, tarefas, retrabalho, critérios, evidências e volume) e a situação em verde, âmbar ou vermelho. O executivo abre por essa situação, uma frase de resultado, a decisão pedida, quatro cartões e as barras do ciclo e das evidências. (SPEC-055)
- No documento de evidências, cada peça abre pelo título dado na tarefa, com o que mostra, onde olhar, o que seria falha e o comando real que a gerou. (SPEC-055)

## [0.6.2] - 2026-11-13

### Recursos

- O painel ganhou a página Configurações, aberta pelo botão com engrenagem logo abaixo da troca de tema. Ela traz de volta, de forma controlada, só o grupo das evidências: quais tipos pedem conferência, os limites de gravação, a cópia das evidências para o projeto, as extensões aceitas nos documentos e os trechos da regressão. (SPEC-052)
- Cada configuração tem um controle que evita erro de digitação: caixas de seleção, números com unidade, interruptor e etiquetas com sugestões; texto livre só na pasta e no nome do guia. As mudanças ficam pendentes até Salvar, podem ser descartadas, e sair da página com elas pede confirmação. (SPEC-052)
- A gravação passa pela validação da CLI: valor inválido volta com o erro ao lado do campo e nada é gravado, só as linhas das configurações alteradas mudam nos arquivos, com os comentários mantidos, e uma edição feita por fora depois da leitura não é sobrescrita. A gravação só é aceita da página aberta, com a chave da sessão. (SPEC-052)

## [0.6.1] - 2026-11-13

### Melhorias

- A aba Evidências do painel separa as evidências em A conferir, Recusadas e Conferidas, com um resumo das contagens que também filtra, e alterna entre lista e cards, lembrando a escolha. (SPEC-051)
- Clicar numa evidência abre uma janela de conferência com o que ela prova, como foi feita e como reproduzir ao lado do arquivo; cada texto do trecho e da falha mostra o resultado em verde ou vermelho e destaca a linha no log. (SPEC-051)
- A conferência, a recusa e a retirada podem ser feitas no próprio painel, sem o agente. A gravação só é aceita da página aberta, com uma chave da sessão, e o resto do painel continua só de leitura. (SPEC-051)
- As conferências ficam num arquivo próprio de cada tarefa, com a origem (chat ou painel), e o histórico da tarefa guarda só uma linha curta por decisão. As tarefas antigas mantêm o estado, sem migração. (SPEC-051)
- As skills de execução e de finalização respeitam o que já foi decidido no painel e perguntam só pelo que falta. As evidências aceitam o subitem opcional `Como:`, de uma frase. (SPEC-051)

### Correções

- A busca do trecho e da falha esperados não acha mais falsos positivos, como `0 passed` dentro de `10 passed`, e a contagem e o destaque usam a mesma regra. (SPEC-051)

## [0.6.0] - 2026-11-11

### Recursos

- O `vostok init` e o `vostok update` gravam no Claude Code (`.claude/settings.json`) e no Codex (`.codex/hooks.json`) um hook de início de sessão. Ele entrega ao agente as regras de limites e de segurança e a ordem de rodar `vostok context load`, no início, na retomada, na limpeza e depois de cada compactação da conversa. Os hooks e as chaves do usuário são mantidos, sem duplicar. No Cursor, no Gemini CLI e no Copilot, o harness avisa que a garantia automática ainda não existe e que o agente depende do `AGENTS.md`. (SPEC-050, issue #13)
- Um hook antes de cada comando de shell recusa o `vostok context load` com a saída redirecionada, num pipe ou capturada numa variável, e explica como carregar o contexto. (SPEC-050, issue #13)
- `vostok task evidence --undo <EV-NN|arquivo> --motivo "..."` retira a conferência ou a recusa de uma evidência dada por engano, sem mexer nas outras. O `--reviewed` aceita `--motivo` com as palavras do usuário. (SPEC-050, issue #14)
- A aba Evidências do painel mostra a data de cada conferência e, quando houver, o aval do usuário. (SPEC-050, issue #14)
- O quadro de tarefas ganhou o seletor de visualização, com a lista e a visualização em blocos: Agora, A seguir e Concluídas. (SPEC-050)
- As evidências do painel ganharam visualizador de imagem com zoom, player de vídeo e botão de copiar. As evidências de interação podem ser vídeos gravados com o Playwright. (SPEC-049)

### Melhorias

- As evidências são numeradas como `EV-NN`, e a conferência e a recusa aceitam o ID. Os documentos finais citam o ID de cada evidência. (SPEC-049)
- Na retomada ou num ajuste, a conferência de uma evidência com o mesmo conteúdo é mantida, e recusar uma evidência não bloqueia mais a tarefa: ela volta para execução. (SPEC-049, issue #12)
- A aba Evidências ganhou filtro por estado e destaque no log do trecho e da falha esperados; clicar no trecho o copia. (SPEC-049)
- O menu Tarefas tem um quadro único com filtro de etapas, ordem do fluxo invertível e faixa de contagem. A página da tarefa ganhou a navegação pelas tarefas da onda e "Próxima a conferir". (SPEC-049)
- As skills de execução e de finalização perguntam a conferência das evidências por tarefa, citando os IDs, e confirmam com o usuário um aval que não cita a tarefa antes de registrar. (SPEC-049, SPEC-050, issue #14)

## [0.5.4] - 2026-11-11

### Correções

- O diff das evidências compara com o commit gravado no baseline, e não mais com o HEAD. Assim, uma mudança commitada no meio da tarefa continua aparecendo. Se o commit do baseline não existir mais, o diff usa o HEAD e mostra um aviso. (SPEC-048, issue #10)
- A identidade escura dos documentos finais deriva a superfície e as sombras da cor da marca, mantendo o contraste. (SPEC-048, issue #11)
- O `vostok update` acrescenta às listas de configuração já existentes os itens obrigatórios novos, como `Título` e `Espera` nos campos de evidência. (SPEC-048)
- A recusa de validação cita o status `executed` entre os aceitos. (SPEC-048)

## [0.5.3] - 2026-11-10

### Melhorias

- Novo status `executed`, exibido como "Pronta para finalizar". A tarefa passa a ele quando as evidências antecipadas são geradas no fim da execução, e o quadro do painel ganha uma coluna para essas tarefas. Recusar uma evidência devolve a tarefa para "em execução". (SPEC-047)

## [0.5.2] - 2026-11-09

### Correções

- Conferir uma evidência com `--reviewed` só registra a conferência: as evidências não são mais geradas de novo e os prints não são mais apagados. (SPEC-046)

## [0.5.1] - 2026-11-09

### Melhorias

- O usuário confere e recusa pelo chat qualquer tipo de evidência, com motivo. A conferência vale até um ajuste ou retomada, e cada evidência ganha um título. (SPEC-043)
- Planos e tarefas travados têm uma saída pelo chat. O agente orienta o fechamento de esperas, as dependências de fechamento e as mudanças na spec. (SPEC-044)
- No painel:
  - specs e tarefas são lidas em abas;
  - o quadro agrupa, ordena e filtra, e mostra as esperas nos cards;
  - páginas longas ganham um botão de voltar ao topo;
  - cada evidência mostra se já foi conferida;
  - o painel abre na porta configurada em `panel_port`.

  (SPEC-045)
- Os prints do painel são feitos com Playwright. (SPEC-045)

## [0.5.0] - 2026-11-08

### Recursos

- Painel local somente leitura. O trabalho volta a ser feito só pelo chat, e o painel acompanha specs, tarefas, ondas e documentos. (SPEC-042)
- O histórico de status de cada spec é registrado, e o vostok avisa quando um plano está desatualizado. (SPEC-042)

### Melhorias

- O `vostok update` migra os projetos instalados na 0.4.0. (SPEC-042)
- O projeto passa a ter a licença AGPL-3.0-only.
