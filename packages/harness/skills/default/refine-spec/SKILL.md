---
name: refine-spec
description: Refina uma especificação (spec) em rascunho. Investiga o projeto e a memória, identifica ambiguidades, conflitos e lacunas, resolve com o usuário em rodadas de perguntas e gera em `refined/` uma spec detalhada, com seções conforme o tipo (feature, improvement, fix, study, analysis). Use quando o usuário pedir para refinar, detalhar ou esclarecer uma spec em rascunho (status draft), ou perguntar quais specs em draft estão prontas para refinamento. Não use para specs já refinadas: ajustes nelas são feitos pela skill adjust-spec.
allowed-tools: Read Edit Bash(vostok *)
metadata:
  version: "2.8.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok spec list, vostok memory search, vostok spec refine, vostok spec validate, vostok spec mark-refined, vostok decision answer, vostok review brief, vostok project status, vostok question enabled, vostok question write, vostok question list, vostok question show, vostok question answer"
  templates: "templates/spec/refined.md templates/spec/sections"
---

# Refinar spec

Transforma uma spec com status `draft` em uma spec refinada: concreta, sem ambiguidades conhecidas, com requisitos, testes e critérios de aceite rastreáveis e com cada decisão registrada.

## Persona

Esta skill atua como Planejador, carregada(s) no passo 1 pelo `vostok context load`. Ao terminar, inclusive numa parada, o chat volta à persona Coordenador; nenhum estado de persona ativa é gravado.

## Termos

- **Rascunho:** a spec original, em `draft/`. Não é editada por esta skill.
- **Refinada:** a spec gerada em `refined/` pelo comando `vostok spec refine`.
- **Ambiguidade:** trecho com mais de uma interpretação válida.
- **Conflito:** trechos da spec que se contradizem.
- **Lacuna:** informação necessária que não está na spec.
- **Inferência:** decisão tomada pelo agente sem perguntar ao usuário.
- **Tipo:** a natureza da spec (`feature`, `improvement`, `fix`, `study` ou `analysis`), que define as seções da refinada.
- **Referência:** arquivo, entrada da memória ou documento consultado na investigação.
- **Rodada:** uma mensagem com todas as perguntas abertas, seguida da resposta do usuário.

## Regras

[refine-spec-01]: Nunca edite o rascunho. Só o comando muda o status dele, no passo 8. Não edite o "Histórico de ajustes": ele é do comando da skill `adjust-spec`.
[refine-spec-02]: Não pergunte durante a análise. Junte todas as perguntas e envie-as numa única mensagem por rodada.
[refine-spec-03]: No máximo 2 rodadas. O que continuar em aberto vai para a seção "Pendências" da refinada.
[refine-spec-04]: Não crie requisitos. Tudo o que não está no rascunho e não veio de uma resposta do usuário é inferência: aparece na tabela de inferências e no "Registro de decisões".
[refine-spec-05]: Tabelas trazem só texto relevante para a decisão, sem links, imagens ou formatação que dificulte a leitura.
[refine-spec-06]: Todo critério de aceite da refinada precisa ser verificável.
[refine-spec-07]: Nenhuma seção fica genérica. Cada seção traz informação concreta do projeto (caminhos, comandos, campos, IDs), vinda do rascunho, das respostas do usuário ou da investigação (com referência), ou registrada como inferência.
[refine-spec-08]: Uma lacuna é também uma seção do tipo que não pode ser preenchida com essa informação. Ela vira pergunta ou inferência, pelo critério do passo 4.
[refine-spec-09]: Nunca aplique sem o usuário a correção do revisor que cria requisito, muda o escopo ou muda um critério de aceite.
[refine-spec-10]: Grave cada resposta do usuário com `vostok decision answer <SPEC_ID> --pergunta "<pergunta>" --resposta "<resposta>"` e nunca repita uma pergunta que já tem resposta vigente sem um fato novo; com o fato novo, a nova resposta é gravada com `--substitui <N>`, com N o número da resposta substituída.
[refine-spec-11]: Antes de montar a rodada, rode `vostok question enabled refine-spec`. Com a saída 0, a rodada e as respostas vão pelo arquivo de perguntas do escopo (`vostok question write`, `show` e `answer`), e a resposta nunca é gravada também com `vostok decision answer`, porque o `question answer` já a grava em `work/decisoes/<SPEC_ID>.md`. Com a saída 1, a rodada segue como em [refine-spec-02] e [refine-spec-10].

## Sob o aval

Vale só com o aval da condução autônoma dado pelo usuário. As instruções ficam no bloco "# Sob o aval" que o `vostok context load --skill refine-spec` imprime quando há aval ativo, com os itens numerados que as regras desta skill citam. Sem o aval, a skill segue como nas regras acima.

Na spec com `parent`, esta seção só vale com o projeto em `clear`: com o projeto em outro status (`vostok project status <PRJ_ID>`), a spec filha de projeto que não está `clear` segue sem o aval e pergunta como hoje.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Identificar a spec
- [ ] 3. Investigar o projeto
- [ ] 4. Analisar a spec
- [ ] 5. Rodada de perguntas (máx. 2)
- [ ] 6. Criar a refinada
- [ ] 7. Preencher a refinada
- [ ] 8. Validar e marcar como refinada
- [ ] 9. Revisar a refinada
- [ ] 10. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill refine-spec --persona planejador
```

### 2. Identificar a spec

**O usuário indicou uma spec** (ID, título ou arquivo):

1. Execute `vostok spec list` e encontre o ID correspondente.
2. Não encontrou: **PARE** e informe que a spec não existe.
3. Status diferente de `draft`: **PARE** e informe o status atual. Só rascunhos são refinados.

**O usuário não indicou nenhuma spec:**

1. Execute `vostok spec list draft`.
2. Nenhuma spec: **PARE** e informe que não há specs em draft.
3. Uma spec: use-a.
4. Mais de uma: **PARE** e pergunte qual refinar, com o template `question`, com uma opção por spec (ID e título).

### 3. Investigar o projeto

Leia o rascunho inteiro. Depois, antes de qualquer pergunta:

1. Busque decisões e conhecimentos com os termos do assunto, incluindo sinônimos:
   `vostok memory search all <termos>`
2. Leia os arquivos que o rascunho cita e os que ele envolve: os componentes que serão criados ou alterados, os scripts e configurações de que eles dependem e exemplos do mesmo tipo que já existam no projeto.
3. Anote cada item consultado e o uso dele. Eles vão para a seção "Referências".
4. Spec com `parent` no front-matter (spec filha de um projeto): antes de qualquer pergunta, execute `vostok project status <PRJ_ID>` e leia `vostok/work/projects/<PRJ_ID>/projeto.md`, `correlacao.md` e `decomposicao.md` e as specs irmãs, as da coluna "Spec" de `decomposicao.md`. Os contratos, os termos do glossário e os `RP` cobertos pela spec vêm de lá.

Leia só o necessário para preencher as seções do tipo. Não altere nenhum arquivo neste passo.

### 4. Analisar a spec

1. Defina o tipo pela tabela de [references/sections.md](references/sections.md). Se o rascunho servir para mais de um tipo, pergunte.
2. Para cada seção do tipo (`sections_<tipo>` em `config/specs.yml`), verifique se o rascunho, a investigação e as inferências possíveis bastam para preenchê-la ([refine-spec-08]).
3. Classifique cada problema encontrado e decida como tratá-lo:

| Situação | Ação |
|---|---|
| Afeta escopo, arquitetura, critérios de aceite, custo ou prazo | Pergunta |
| Há uma interpretação claramente dominante e de baixo impacto | Inferência |
| Um componente de "Componentes afetados" agrupa partes que a spec descreve como independentes | Inferência: detalhe os caminhos no lugar do componente, a partir da investigação do passo 3; só pergunte se a divisão muda o escopo da spec |
| Conflito entre trechos da spec | Pergunta, sempre |
| O rascunho contradiz uma decisão ativa da memória | Pergunta, sempre, citando o ID da decisão |

### 5. Rodada de perguntas

Sem perguntas: vá para o passo 6 e mostre as inferências na resposta final.

Antes de montar a rodada, tire dela as perguntas que já têm resposta vigente em `work/decisoes/<SPEC_ID>.md`, gravadas pelo `vostok decision answer`, e use a resposta vigente. Só volte a uma delas com um fato novo, citado na pergunta ([refine-spec-10]).

Na spec filha, tire da rodada também as perguntas com resposta vigente em `work/decisoes/<PRJ_ID>.md`, as respostas do projeto.

Com perguntas, execute `vostok question enabled refine-spec` ([refine-spec-11]). A saída do comando escolhe o caminho; a saída 1 não é erro.

**Com a saída 0 de `vostok question enabled refine-spec`**, a rodada vai pelo arquivo de perguntas do escopo:

1. Grave a rodada com `vostok question write <SPEC_ID>`, com o YAML na entrada padrão (`<<'EOF'`), no formato: `rodada: <N>` e, em `perguntas:`, uma lista de itens com `titulo`, `decide`, `hoje`, `spec_preve`, `opcoes` (lista de `{ id: A, rotulo: "...", consequencia: "..." }`, de A a E), `recomendada` e `porque`, e, só quando houver, `sugerido_em`, `codigo` (`{ antes, depois, linguagem }`), `exemplo` e `depende` (`{ pergunta: Q-NN, opcao: B }`). O comando imprime os `Q-NN` criados, recusa a rodada com dependência inválida sem gravar e avisa a pergunta repetida e a resposta vigente dela, sem criar outra: siga com a vigente ([agent/anti-loop-04]).
2. Rode `vostok question list <SPEC_ID>`. Ele mostra o estado de cada pergunta, as herdadas do projeto (com o ID `PRJ-001/Q-01`) e a próxima pendente da própria spec, inclusive depois de o usuário responder no painel. A `próxima` não conta as herdadas nem as que estão em `rever`: percorra todas as linhas.
3. Rode `vostok question show <SPEC_ID> <Q-NN>` para a primeira linha em `pendente` ou `rever`, própria ou herdada (nas herdadas, com o ID `PRJ-001/Q-01`), mesmo com `próxima: nenhuma`. A pergunta em `rever` já tem resposta, mas a da origem mudou: mostre a anterior e pergunte de novo. Mostre a saída inteira no chat, com todos os campos, e pergunte com o template `question`, com as opções, a recomendada e o "outro". Pergunte uma pergunta por vez, sem limite de perguntas por rodada: o prompt de pergunta não cabe a rodada inteira (RN-06). **PARE** e aguarde a resposta.
4. Grave a resposta antes de seguir, com `vostok question answer <SPEC_ID> <Q-NN> --opcao <A a E>`, com `--recomendada` quando o usuário aceita a recomendação ou com `--outro "<texto>"` para a resposta livre, e com `--comentario "<comentário>"` quando ele comentou. Uma resposta nova a uma pergunta já respondida vira a vigente, e a anterior fica no histórico.
5. Volte ao item 2 até nenhuma linha do `question list`, própria ou herdada, estar em `pendente` ou `rever`. Depois, mostre a [tabela de inferências](#tabela-de-inferências). Sob o aval, a pergunta que passa em todas as checagens de [Sob o aval](#sob-o-aval) vira decisão registrada e não entra no YAML; só as que vão ao usuário são gravadas no arquivo.

**Com a saída 1 de `vostok question enabled refine-spec`**, pergunte como hoje: Com perguntas: envie numa única mensagem todas as perguntas, com o template `question`, seguidas da [tabela de inferências](#tabela-de-inferências). **PARE** e aguarde a resposta. Sob o aval, cada pergunta segue a seção [Sob o aval](#sob-o-aval): a que passa em todas as checagens vira decisão registrada; as demais vão para o usuário nesta rodada.

Ao receber as respostas:

- Com a saída 1, grave cada resposta, antes de seguir, com `vostok decision answer <SPEC_ID> --pergunta "<pergunta>" --resposta "<resposta>"`; a resposta a uma pergunta refeita por fato novo leva `--substitui <N>`. Se o comando imprimir o bloco `## Voltas detectadas` com a resposta vigente, a pergunta já tinha resposta: siga com a vigente e com [agent/anti-loop-04].
- Se surgirem ambiguidades novas e esta for a 1ª rodada, faça a 2ª rodada. Na saída 0, a 2ª rodada é um novo `vostok question write <SPEC_ID>` com `rodada: 2`.
- O que continuar sem resposta depois da 2ª rodada vira pendência ([refine-spec-03]).
- Uma inferência corrigida pelo usuário vira decisão.

### 6. Criar a refinada

Execute:

```bash
vostok spec refine <SPEC_ID> <tipo>
```

O comando monta a refinada com as seções do tipo e imprime o caminho do arquivo criado. Se ele falhar, **PARE** e responda com o template `blocker`.

### 7. Preencher a refinada

Leia [references/sections.md](references/sections.md) e preencha cada seção do arquivo criado, substituindo as variáveis `#{...}`. Mantenha os títulos e os cabeçalhos das tabelas como estão. Não deixe nenhuma variável `#{...}` no arquivo.

Na spec filha, registre em `correlacao.md` os contratos que a spec produz ou consome, uma linha por contrato na tabela "Contratos entre specs" (`| # | Contrato | Produz | Consome | Descrição |`), e os `RP` cobertos na "Matriz RP → spec", sem apagar as linhas das specs irmãs.

### 8. Validar e marcar como refinada

Execute:

```bash
vostok spec validate <SPEC_ID>
```

O comando lista todos os problemas, sem alterar nada: variáveis sem preencher, seções ausentes ou vazias, requisitos (`RF`) sem caso de teste ou critério de aceite, argumentos da tese ou da antítese fora da síntese e componentes afetados com ação ou caminho inconsistentes. Corrija os problemas e execute de novo. Se continuar falhando, **PARE** e responda com o template `blocker`.

Componente recusado porque a pasta contém caminhos citados na spec ou porque é uma pasta existente com a ação `alterar`: troque a linha pelos caminhos específicos, os citados na mensagem ou os que a investigação do passo 3 mostrou, mantendo a ação e o motivo, e execute o comando de novo. Faça isso sem perguntar ao usuário; só pergunte se a divisão muda o escopo da spec.

Com a refinada válida, execute:

```bash
vostok spec mark-refined <SPEC_ID>
```

O comando grava o hash do conteúdo da refinada e muda o status do rascunho para `refined`.

### 9. Revisar a refinada

Execute:

```bash
vostok review brief spec <SPEC_ID>
```

Com a saída `Revisão desligada para spec.`, siga para o passo 10 e diga na resposta que a revisão está desligada.

Senão, dispare o subagente `vostok-revisor` com a mensagem "Rode `vostok review brief spec <SPEC_ID>` e siga o que ele imprime.", sem a conversa. Sem subagentes na ferramenta, faça a revisão na própria sessão, pelo roteiro impresso, e avise na resposta que ela não foi feita sem contexto.

Com a tabela de achados do revisor:

1. Descarte o achado que não causaria retrabalho, como estilo ou preferência, sem registrar.
2. Aplique na refinada as correções com "Muda o escopo" igual a `não`.
3. Valide com `vostok spec adjust validate <SPEC_ID>` e registre com `vostok spec adjust record <SPEC_ID> "<resumo>" --revisor`. A correção que deixa a spec inválida e não se acerta pela mensagem da validação é desfeita e vai para o usuário.
4. Num achado com uma parte que muda o escopo e outra que não, aplique só a segunda.
5. As correções com `sim` não são aplicadas: vão para o usuário numa única pergunta, com o template `question`. Sob o aval, o achado que muda o escopo segue o item 6 da seção [Sob o aval](#sob-o-aval).
6. Se aplicou alguma correção, rode `vostok review brief spec <SPEC_ID> --rodada <N+1>`, com N a rodada que terminou (o roteiro mostra `- Rodada: N de M`). Com o roteiro, dispare o revisor de novo, com a mesma mensagem e a opção `--rodada`, e repita os itens 1 a 6. Com `Limite de M rodada(s) de revisão para spec atingido.`, não há nova rodada: o que a última rodada apontou e não foi aplicado vai para o usuário na resposta. Com `Nenhum achado.`, a revisão termina.

### 10. Responder ao usuário

Responda com o template `completion`:

- **O que foi feito:** o caminho e o tipo da refinada, um resumo de 1 a 3 frases do que mudou e a contagem de itens por seção (ex.: 8 RF, 12 CT, 6 CA).
- **Pendências:** o número de pendências registradas na refinada.
- **Revisão:** depois de "O que foi feito", as correções aplicadas pelo revisor, uma por linha, ou "Nenhum achado" ou "Revisão desligada"; e a pergunta das correções que mudam o escopo, se houver.
- Acrescente a [tabela de inferências](#tabela-de-inferências) com o cabeçalho "Inferências" depois de "O que foi feito", se ela ainda não foi mostrada numa rodada.
- **Versão:** Termine a resposta com a linha `Versão: <hash>` impressa pelo último `vostok spec mark-refined` ou `vostok spec adjust record` da revisão, copiada sem mudar nem recalcular. Ela é a última linha, depois de qualquer pergunta.

Esta resposta encerra a persona da skill: o chat volta à persona Coordenador.

## Formatos de resposta

Perguntas usam o template `question`. Nas rodadas do passo 5, o contexto de cada pergunta cita o trecho da spec, e o fechamento ganha a frase: `Para corrigir uma inferência, cite a letra dela.`

### Tabela de inferências

Identifique as inferências por letras, a partir de A.

```markdown
| # | Inferência |
|---|---|
| A | O que foi inferido e com base em qual trecho da spec. |
```
