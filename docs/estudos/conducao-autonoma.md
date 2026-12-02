# Estudo da condução autônoma

Data do estudo: 2026-12-02. Versão: `vostok` 0.9.5.

A recomendação é manter o desenho da issue #26: um aval explícito, por spec e até um status, com a regra de confiança de checagens booleanas (6/6) no lugar de qualquer número de confiança declarado pelo agente. A literatura não oferece uma técnica consolidada que dê ao agente de código uma confiança calibrada para decidir sozinho; o que ela consolida é perguntar diante do irreversível, restringir o espaço de ações e registrar o que foi decidido. O estudo reforça três pontos que a spec já tem (aval preso ao ID da spec, efeitos externos desligados por padrão e registro só de acréscimo) e deixa ao usuário quatro escolhas, listadas em "Opções em aberto".

## Escopo e método

O estudo responde às cinco questões do RF-01 da SPEC-082:

1. Quais são os níveis de autonomia de agentes e de sistemas automatizados, e onde o modo pedido se encaixa?
2. Quais técnicas de consulta ao humano por confiança ou incerteza existem (limiar, checagens booleanas, autoavaliação, calibração) e onde cada uma funciona?
3. Como as ferramentas de agentes de código tratam os portões de aprovação e a trilha das decisões?
4. Como a reversibilidade e os efeitos externos são tratados?
5. Como cada técnica se compara à regra 6/6 e ao fluxo da issue #26?

Base consultada: a issue #26, que descreve o fluxo usado "na mão" em duas specs; os estudos `revisao-com-confianca.md` (calibração e confiança operacional) e `multiagentes.md` (método e fontes oficiais); a documentação oficial do Claude Code, do Codex e do Cursor; e a literatura de automação, de veículos autônomos, de agentes de LLM e de calibração.

Convenção: cada técnica leva a marca `consolidado` quando tem fonte publicada (artigo, norma ou documentação oficial) e `proposta` quando vem deste estudo ou da issue. O que não tem fonte fica marcado "sem fonte". As fontes são citadas pelo número da seção "Fontes", como [3].

## Níveis de autonomia

| Escala | Níveis | Fonte | Marca |
|---|---|---|---|
| Níveis de automação (Sheridan e Verplank) | 10 níveis, do computador que não ajuda ao computador que decide e age sem informar o humano; o nível 5 "executa a sugestão se o humano aprovar" e o nível 6 "dá ao humano um tempo para vetar antes de executar" | [1] | consolidado |
| Tipos e níveis de interação com a automação (Parasuraman, Sheridan e Wickens) | a mesma escala aplicada a quatro funções: coletar informação, analisar, decidir e agir; o nível pode ser diferente em cada função | [2] | consolidado |
| Automação de direção (SAE J3016) | níveis 0 a 5; no nível 3 o sistema dirige e pede ao humano que assuma quando sai do seu domínio de operação; no nível 4 resolve sozinho dentro do domínio | [3] | consolidado |
| Níveis de autonomia de agentes de IA (Feng, McDonald e Zhang) | L1 operador, L2 colaborador, L3 consultor, L4 aprovador ("o agente só chama o usuário em situações de risco ou pré-definidas") e L5 observador | [4] | consolidado |

Hoje o harness opera entre o nível 5 de Sheridan e o L2 colaborador: o agente propõe e só age a cada aprovação. O modo pedido pela spec corresponde ao **L4 aprovador** de Feng et al. [4]: o agente conduz e chama o usuário só quando uma checagem falha ou diante de um efeito externo. Pela leitura de Parasuraman et al. [2], o aval não sobe a autonomia de todas as funções igualmente: a coleta e a análise já são automáticas; o aval sobe a decisão (aprovar spec, plano, tarefas) e a ação local (commit), e mantém a ação externa (push, release, issue) no nível de aprovação explícita. O "até um status" lembra o domínio de operação do SAE J3016 [3]: dentro dele o agente decide; na fronteira (o status `ate`, outra spec, efeito externo) ele devolve o controle.

## Consulta por confiança

### Limiar numérico

O que é: o agente produz um escore de confiança e pergunta quando ele fica abaixo de um limiar. A forma mais madura é a predição seletiva (abster-se quando a confiança é baixa) [8] e, para agentes, a predição conformal do KnowNo, que calibra o limiar num conjunto de exemplos e pede ajuda quando mais de uma opção passa do quantil [7]. Onde funciona: escolhas entre opções enumeráveis, com um conjunto de calibração do mesmo domínio; o KnowNo garante estatisticamente o nível de sucesso e reduz os pedidos de ajuda em 10 a 24% [7]. Onde falha: decisões abertas do harness (aprovar um plano, aceitar um achado) não têm opções enumeradas nem conjunto de calibração; sem eles, o limiar é arbitrário. Marca: `consolidado` para a técnica; sem aplicação direta ao harness hoje.

### Checagens booleanas

O que é: uma lista de condições objetivas, todas verdadeiras para seguir, como a regra 6/6 da issue (C1 a C6). É o mesmo princípio das listas de verificação de segurança e da aprovação condicionada por política nas ferramentas de agentes: o Codex pede aprovação quando a ação sai da fronteira do sandbox [10]; o Claude Code aplica as regras de negação em todos os modos [9]. Onde funciona: quando cada condição pode ser conferida por um fato (um arquivo, um código de saída, uma lista configurada). Onde falha: condições que dependem do julgamento do próprio agente (C1 "vem de uma fonte", C2 "não conflita com regra") voltam a ser autoavaliação. Marca: `consolidado` como princípio (listas de condição e política de aprovação [9][10][11]); a regra 6/6 é `proposta` da issue.

### Autoavaliação do modelo

O que é: pedir ao modelo que declare quão confiante está. Os modelos mostram algum sinal útil quando avaliam se sabem a resposta [5], mas a confiança verbalizada é sistematicamente alta demais, e métodos por consistência entre amostras calibram melhor [6]. O estudo `revisao-com-confianca.md` chegou ao mesmo achado para revisão de código: uma linha "confiança: 95%" seria um número sem lastro e viraria o critério de parada. Onde funciona: como sinal auxiliar, nunca como critério. Onde falha: como portão; o agente que decide também se avalia. Marca: `consolidado` (o resultado negativo).

### Calibração

O que é: ajustar o escore para que a confiança declarada corresponda à taxa de acerto observada [12], ou medir a taxa de escape e recalibrar. O estudo `revisao-com-confianca.md` propõe a versão operacional: uma regra de parada calculada pela CLI (ensaio passou, sem achado alto novo, restante estimado pela sobreposição de dois revisores abaixo de um limite). Onde funciona: quando há histórico de decisões e de erros para medir. Onde falha: no início, sem histórico; o harness ainda não registra as decisões autônomas, e é justamente isso que o `vostok decision log` passa a fazer. Marca: `consolidado` para a técnica [12]; a regra de parada do harness é `proposta`.

## Portões e trilhas de decisão

| Ferramenta | Portão de aprovação | Trilha de decisão | Fonte |
|---|---|---|---|
| Claude Code | Modos de permissão da sessão (`default`, `acceptEdits`, `plan` e, se habilitados, `bypassPermissions` e `auto`); regras de permissão por ferramenta e comando; as regras de negação valem em todos os modos | Não documentada como registro de decisões; o histórico fica na conversa e os ganchos podem registrar | [9] |
| Codex | Política de aprovação (`on-request` pede ao sair do sandbox; `never` não pede) combinada com o modo do sandbox; revisão automática das aprovações só em modo interativo | Não documentada como registro de decisões | [10] |
| Cursor | Modos de execução do agente: revisão automática (padrão), lista de permissão de comandos ou executar tudo; comandos fora da lista rodam no sandbox ou pedem aprovação | Não documentada | [11] |

As três ferramentas aplicam o portão **por sessão, projeto ou espaço de trabalho**, e pelo tipo de ação (editar, rodar comando, sair do sandbox). Nenhuma delas prende a autorização a uma unidade de trabalho como uma spec, nem guarda um registro das decisões que o agente tomou sozinho. O princípio comum é o do OpenAI [13]: restringir o espaço de ações e exigir aprovação para o que é de alto custo ou irreversível. O aval por spec e o arquivo de decisões são, portanto, `proposta` da issue, sem equivalente nas ferramentas.

## Reversibilidade e efeitos externos

Ação reversível é a que se desfaz sem perda e sem ninguém de fora notar: editar arquivos locais, criar tarefas, gravar o front-matter da spec e fazer commit local, que o `vostok commit check` aponta e a `approve-commit` pode desfazer. Efeito externo é a que sai da máquina ou do repositório local e não se desfaz sem rastro: `push`, `tag`, `release`, comentário em issue (`issue_comment`) e fechamento de issue (`issue_close`), os cinco da lista do RF-06.

A literatura e as ferramentas convergem: o humano fica no caminho das ações irreversíveis ou de alto custo [13]; o Codex separa o que roda dentro do sandbox do que precisa de aprovação [10]; o Claude Code mantém as negações mesmo no modo mais permissivo [9]; a escala de Parasuraman et al. [2] recomenda níveis de automação mais baixos para a ação quando o custo do erro é alto. Isso apoia a C3 (reversível sem perda) e a C5 (sem efeito externo além do autorizado) e a lista `external_effects` com todos os efeitos desligados por padrão, como a spec já define. Marca: `consolidado`.

Um ponto que o estudo acrescenta: a C3 e a C5 podem ser conferidas pela CLI, e não só declaradas pelo agente. O comando que causa o efeito (o `git push`, o `gh issue comment`) é conhecido; a lista ligada está em `config/autonomy.yml`. Marca: `proposta`.

## Comparação com a regra 6/6 e a issue #26

| Técnica | Como se compara à regra 6/6 | Ganho | Custo |
|---|---|---|---|
| Níveis de autonomia [1][2][3][4] | A 6/6 é o mecanismo que realiza o L4 aprovador: as checagens definem as "situações pré-definidas" em que o agente chama o usuário | Vocabulário para dizer até onde vai o aval e por função | Nenhum; é classificação |
| Limiar numérico e predição conformal [7][8] | Substituiria a 6/6 por um escore calibrado | Garantia estatística onde há opções e calibração | Não aplicável às decisões abertas do harness; exige dados que ainda não existem |
| Checagens booleanas [9][10][11] | É a própria 6/6 | Cada checagem objetiva é conferível por fato | C1 e C2 dependem do julgamento do agente |
| Autoavaliação [5][6] | A 6/6 a evita de propósito | Nenhum como portão | Excesso de confiança sistemático |
| Calibração [12] | Complementa a 6/6 com o tempo, medindo as decisões registradas | Ajustar a regra pelo que deu errado | Precisa de histórico; o `decision log` é o começo |
| Portões das ferramentas [9][10][11] | Equivalem à C5 aplicada a comandos; não conhecem spec | Prática consolidada de aprovação por tipo de ação | O escopo é a sessão, não a spec |
| Reversibilidade e efeitos externos [13] | São a C3 e a C5 | Fronteira clara entre o que o agente faz e o que o usuário autoriza | Lista a manter |

O fluxo da issue, passo a passo:

1. **Aval explícito, por spec.** Confirmado. Nenhuma ferramenta estudada prende a autorização a uma unidade de trabalho; a issue e a spec vão além do consolidado. O ajuste 1 da spec (RF-17 a RF-20, RN-07, RN-08) torna isso verificável: o `vostok spec autonomy status <SPEC_ID>` termina com código 0 só para a própria spec com aval ativo, e cada portão confere o código pelo ID da spec que toca. Nenhuma técnica estudada faz isso; é `proposta`, e o estudo a recomenda como a principal salvaguarda contra o agente reaproveitar um aval para outra spec.
2. **Registro do aval na spec.** Confirmado, com mudança: o aval sai das "Premissas" (texto livre) e vai para o bloco `autonomy` do front-matter, fora do hash do conteúdo, para não derrubar a aprovação da spec.
3. **Regra 6/6.** Confirmada como o portão. Muda: a C3, a C5 e a C6 passam a ser conferidas pela CLI sempre que possível (ver "Recomendação"); a C1 e a C2 continuam declaradas e por isso precisam de uma fonte registrada (ver "Opções em aberto").
4. **Portões respondidos pelo Coordenador.** Confirmado, com o limite do status `ate`: a finalização da spec só entra se o aval a cobrir.
5. **Orquestração enxuta.** Confirmada pelo RF-16 (onda de uma tarefa em subagente sob o aval). Os subagentes que param no limite de turnos, apontados na issue, apareceram de novo no detalhamento desta spec; não há técnica nas fontes, e fica como observação.
6. **Contrato comum entre tarefas paralelas.** Confirmado pela prática desta spec (o arquivo de briefing do detalhamento); sem fonte externa.
7. **Achados que mudam o escopo.** Muda: sob o aval, um achado "muda o escopo: sim" falha a C1 (não vem de uma fonte) e para com pergunta; o agente não ajusta a spec sozinho.
8. **Relatório das decisões.** Confirmado: vem do arquivo de decisões, não da memória da conversa.

## Recomendação

### Regra de confiança

Manter a 6/6 como portão, com todas as checagens verdadeiras para seguir e qualquer falsa para perguntar (RN-02). Nunca usar confiança declarada pelo agente como critério [5][6]. Separar as checagens pelo modo de conferência:

- **Conferidas pela CLI:** C5 (o efeito está na lista ligada de `config/autonomy.yml`), C6 (a validação do harness passou, pelo código de saída do comando de validação da etapa) e o aval (código 0 do `status` da própria spec).
- **Declaradas pelo agente, com fonte:** C1 (a decisão cita a fonte: mensagem do usuário, ID da spec, ID da regra ou da memória), C2 (não conflita com regra) e C4 (a checagem objetiva que a comprova).
- **C3 (reversível):** declarada, com o commit local e o `vostok commit check` como garantia de que nada saiu do repositório.

### Onde o aval fica

No bloco `autonomy` do front-matter da spec, como no contrato da spec, com o `regra` igual ao hash do `config/autonomy.yml` inteiro (decisão do usuário: qualquer mudança da configuração encerra a condução até um novo aval). O aval vale **só para a spec que o recebeu**: nunca passa a outra spec, seja uma spec nova criada durante a condução, a próxima da fila ou uma dependência (RN-07, RN-08). O `context load` cita o aval pelo ID e diz que ele vale só para ela (RF-20). As decisões ficam em `work/decisoes/<SPEC_ID>.md`, só de acréscimo, e vão para o arquivo morto com a spec. Nenhuma divergência do contrato.

### O que cada portão faz

Cada portão roda `vostok spec autonomy status <SPEC_ID>` com o ID da spec que toca; só o código 0 libera. Com 6/6, segue e registra com `vostok decision log`; com qualquer checagem falsa, sem aval, depois do `ate` ou diante de outra spec, para e pergunta.

| Skill | Sob o aval |
|---|---|
| `refine-spec` | Responde às perguntas do refinamento como inferências com fonte; uma pergunta sem fonte falha a C1 e vai ao usuário |
| `approve-spec` | Aprova a spec com 6/6; na reaprovação de spec ajustada, segue o mesmo portão |
| `plan-tasks` | Cria e valida o plano; segue para a aprovação |
| `approve-plan` | Aprova o plano, detalha e revisa; achado "muda o escopo: sim" para e pergunta |
| `approve-task` | Aprova as tarefas da própria spec |
| `execute-task` | Executa as ondas; a onda de uma tarefa pode ir para subagente (RF-16) |
| `finish-task` | Finaliza com o QA; a conferência das evidências segue `evidence_review` (com `coordenador`, `--origem autonoma`) |
| `approve-commit` | Commita só os arquivos da própria spec; push só com `push: true` |
| `finalize-spec` | Só se o `ate` for `archived`; leva as decisões ao documento técnico e ao relatório |

### O que fica com o usuário

- Dar, revogar e renovar o aval, sempre por mensagem que cite o ID da spec (RN-01, RN-04, RN-08).
- Qualquer decisão com checagem falsa, inclusive achado que muda o escopo.
- Qualquer efeito externo fora da lista ligada, e ligar itens da lista.
- Qualquer ação em outra spec.
- A conferência das evidências, quando `evidence_review` é `usuario` (o padrão).
- Regressão a aceitar no `vostok task resume`, que muda o critério de "passou".

## Opções em aberto

| # | Questão | Opção | Prós | Contras |
|---|---|---|---|---|
| 1 | Como tornar a C1 verificável | A: `decision log` exige `--fonte` (ID de spec, regra, memória ou "mensagem do usuário" com a citação) | A decisão sem fonte é recusada pela CLI; o relatório mostra de onde veio cada decisão | Mais um campo em cada registro |
| 1 | Como tornar a C1 verificável | B: manter a C1 declarada, como na issue | Mais simples; já funcionou nas duas specs | A C1 continua autoavaliação |
| 2 | A C5 e a C6 conferidas pela CLI | A: o `decision log` confere a C5 pela lista e a C6 pelo último resultado de validação gravado | Tira duas checagens do julgamento do agente | Exige gravar o último resultado de validação por spec |
| 2 | A C5 e a C6 conferidas pela CLI | B: só o agente declara, como hoje no contrato | Sem mudança nas tarefas | Checagens objetivas ficam declaradas |
| 3 | Achado que "muda o escopo" sob o aval | A: sempre para e pergunta | Nunca muda a spec sem o usuário | Para mais vezes em specs longas |
| 3 | Achado que "muda o escopo" sob o aval | B: tenta cumprir o critério ajustando só as tarefas e para só se precisar ajustar a spec (fluxo da issue, passo 7) | Menos paradas | O agente decide o que é "cumprir o critério" |
| 4 | Limite de decisões por aval | A: sem limite, até o `ate` | Simples | Uma condução longa acumula decisões sem revisão intermediária |
| 4 | Limite de decisões por aval | B: `max_decisions` em `config/autonomy.yml`, que encerra o aval ao chegar ao número | Ponto de revisão garantido | Mais uma configuração; pode parar no meio de uma onda |

## Impacto nas tarefas

| Tarefa | O que segue do estudo |
|---|---|
| TASK-02 | Segue o contrato: bloco `autonomy` no front-matter, `regra` com o hash do arquivo inteiro e o `status` com código 0 só para a própria spec. Se o usuário escolher a opção 4B, ajustar a spec pela adjust-spec antes do detalhamento (`max_decisions` em `config/autonomy.yml` e no `status`) |
| TASK-03 | Segue o contrato do `decision log`. Se o usuário escolher a opção 1A ou 2A, ajustar a spec pela adjust-spec antes do detalhamento (RF-08: `--fonte` obrigatório; conferência da C5 e da C6 pela CLI) |
| TASK-04 | Segue o RF-07 e o aviso de que salvar encerra a condução (CB-12); com a opção 4B, o grupo ganha o campo `max_decisions`, e a spec é ajustada pela adjust-spec antes do detalhamento |
| TASK-05 | Segue o RF-15; com a opção 1A, a lista das decisões mostra a fonte de cada uma, e a spec é ajustada pela adjust-spec antes do detalhamento |
| TASK-06 | Segue o RF-14; com a opção 1A, a tabela das decisões no técnico ganha a coluna da fonte |
| TASK-07 | Segue a tabela "O que cada portão faz" para as cinco skills; com a opção 3A ou 3B, o texto do achado que muda o escopo segue a escolha |
| TASK-08 | Segue a tabela para as quatro skills e a regra de limites; a conferência autônoma usa `--origem autonoma`; com a opção 3A ou 3B, idem |

## Fontes

1. Sheridan, T. B.; Verplank, W. L. Human and Computer Control of Undersea Teleoperators. MIT Man-Machine Systems Laboratory, 1978. https://apps.dtic.mil/sti/citations/ADA057655
2. Parasuraman, R.; Sheridan, T. B.; Wickens, C. D. A model for types and levels of human interaction with automation. IEEE Transactions on Systems, Man, and Cybernetics, Part A, 30(3), 2000. https://doi.org/10.1109/3468.844354
3. SAE International. J3016: Taxonomy and Definitions for Terms Related to Driving Automation Systems for On-Road Motor Vehicles, 2021. https://www.sae.org/standards/content/j3016_202104/
4. Feng, K. J. K.; McDonald, D. W.; Zhang, A. X. Levels of Autonomy for AI Agents. arXiv:2506.12469, 2025; Knight First Amendment Institute. https://arxiv.org/abs/2506.12469
5. Kadavath, S. et al. Language Models (Mostly) Know What They Know. arXiv:2207.05221, 2022. https://arxiv.org/abs/2207.05221
6. Xiong, M. et al. Can LLMs Express Their Uncertainty? An Empirical Evaluation of Confidence Elicitation in LLMs. ICLR 2024; arXiv:2306.13063. https://arxiv.org/abs/2306.13063
7. Ren, A. Z. et al. Robots That Ask For Help: Uncertainty Alignment for Large Language Model Planners. CoRL 2023, PMLR 229; arXiv:2307.01928. https://arxiv.org/abs/2307.01928
8. Geifman, Y.; El-Yaniv, R. Selective Classification for Deep Neural Networks. NeurIPS 2017; arXiv:1705.08500. https://arxiv.org/abs/1705.08500
9. Anthropic. Claude Code: permission modes, 2026. https://code.claude.com/docs/en/permission-modes
10. OpenAI. Codex: agent approvals and security; sandboxing, 2026. https://developers.openai.com/codex/agent-approvals-security
11. Cursor. Agent run modes, 2026. https://cursor.com/docs/agent/security/run-modes
12. Guo, C.; Pleiss, G.; Sun, Y.; Weinberger, K. Q. On Calibration of Modern Neural Networks. ICML 2017; arXiv:1706.04599. https://arxiv.org/abs/1706.04599
13. Shavit, Y. et al. (OpenAI). Practices for Governing Agentic AI Systems, 2023. https://cdn.openai.com/papers/practices-for-governing-agentic-ai-systems.pdf
