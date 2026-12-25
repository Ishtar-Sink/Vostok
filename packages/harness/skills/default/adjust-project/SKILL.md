---
name: adjust-project
description: "Ajusta a decomposição de um projeto em specs propostas, em decomposicao.md: aplica um ou vários ajustes pedidos numa mesma mensagem mantendo os IDs P-NN estáveis, registra o ajuste e as edições feitas à mão e, só a pedido do usuário, vincula ou retira specs do projeto e pausa ou retoma o projeto. Use quando o usuário pedir para ajustar, corrigir, mudar, dividir, juntar ou remover algo da decomposição de um projeto PRJ-NNN, vincular uma spec ao projeto ou retirá-la dele, ou pausar ou retomar o projeto. Não use para decompor um projeto em rascunho (skill decompose-project)."
allowed-tools: Read Edit Bash(vostok *)
metadata:
  version: "1.2.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok project list, vostok project status, vostok project validate, vostok project adjust record, vostok project adjust record-manual, vostok project attach, vostok project detach, vostok project pause, vostok project resume"
  templates: "templates/project/decomposicao.md templates/responses/question.md templates/responses/completion.md templates/responses/blocker.md"
---

# Ajustar projeto

Aplica à decomposição do projeto certo todos os ajustes que o usuário pediu, mantendo os IDs das specs propostas, deixando a decomposição válida e cada ajuste registrado no histórico do projeto.

## Persona

Esta skill atua como Planejador, carregada(s) no passo 1 pelo `vostok context load`. Ao terminar, inclusive numa parada, o chat volta à persona Coordenador; nenhum estado de persona ativa é gravado.

## Termos

- **Decomposição:** o `decomposicao.md` do projeto, com as specs propostas `P-NN` e as perguntas do projeto. Nunca é apagado.
- **Ajuste:** uma mudança pedida, com um único alvo e uma única ação. Um pedido pode ter vários ajustes.
- **ID estável:** o `P-NN` de uma spec proposta, que não muda entre ajustes.
- **Edição manual:** mudança feita à mão em `decomposicao.md`, fora desta skill. O comando a detecta pelo hash.
- **Histórico:** a seção `## Histórico de ajustes` de `projeto.md`, escrita só pelo comando.
- **Vincular e retirar:** pôr uma spec existente no projeto (`attach`) ou tirar uma spec filha dele (`detach`).

## Regras

[adjust-project-01]: Mantenha o `P-NN` de toda spec proposta que o pedido não cita e nunca renumere: uma spec nova recebe o próximo número livre, e um número retirado não volta a ser usado.
[adjust-project-02]: Nunca apague `decomposicao.md`, nem depois da aprovação: o arquivo fica no projeto para consulta.
[adjust-project-03]: Dividir, juntar ou retirar spec, e vincular ou retirar spec do projeto, só a pedido do usuário. Você apenas sugere.
[adjust-project-04]: Todo ajuste do pedido é aplicado ou vira pergunta. Nenhum é descartado sem aviso. No máximo 1 rodada de perguntas, antes de qualquer edição.
[adjust-project-05]: Todos os ajustes de um pedido são registrados juntos, com um único `vostok project adjust record`.
[adjust-project-06]: Não edite `estado.yml` nem o `## Histórico de ajustes`: só os comandos os alteram.
[adjust-project-07]: Numa spec proposta que já tem ID na coluna `Spec`, não mude a linha sem avisar que a spec criada não muda junto: a mudança nela é feita pela skill adjust-spec.
[adjust-project-08]: Pause e retome o projeto só a pedido do usuário, com as palavras dele como motivo. Você apenas sugere.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Identificar o projeto
- [ ] 3. Registrar edições manuais
- [ ] 4. Decompor o pedido em ajustes
- [ ] 5. Rodada de perguntas (máx. 1)
- [ ] 6. Editar a decomposição
- [ ] 7. Vincular ou retirar specs
- [ ] 8. Pausar ou retomar o projeto
- [ ] 9. Validar e registrar
- [ ] 10. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill adjust-project --persona planejador
```

### 2. Identificar o projeto

Use o projeto citado pelo usuário ou o que acabou de ser decomposto ou ajustado nesta conversa. Senão, execute `vostok project list proposed`: com um único projeto, use-o; com nenhum ou mais de um, **PARE** e pergunte com o template `question`. Para pausar ou retomar, procure com `vostok project list approved` e `vostok project list clear` (na retomada, só as linhas com `(pausado)`), com a mesma pergunta. Confira o status com `vostok project status <PRJ_ID>`.

### 3. Registrar edições manuais

Se o usuário editou `decomposicao.md` à mão, ou se um comando recusar por edição manual sem registro, execute:

```bash
vostok project adjust record-manual <PRJ_ID>
```

O `record-manual` não imprime a versão: quando o pedido é só registrar a edição manual, execute `vostok project validate <PRJ_ID>` antes de mostrar a decomposição.

### 4. Decompor o pedido em ajustes

Separe o pedido em ajustes, cada um com o alvo (`P-NN`, coluna ou pergunta do projeto) e a ação. Ajuste ambíguo ou que muda a cobertura de um `RP` sem o usuário dizer como vira pergunta.

### 5. Rodada de perguntas

Sem perguntas, siga para o passo 6. Com perguntas, envie todas numa única mensagem, com o template `question`, e **PARE** até a resposta ([adjust-project-04]).

### 6. Editar a decomposição

Aplique cada ajuste em `decomposicao.md`, mantendo os cabeçalhos das tabelas:

- Mudança numa spec proposta: edite só as colunas citadas da linha `P-NN`.
- Spec nova: uma linha com o próximo `P-NN` livre e `-` na coluna `Spec`.
- Spec retirada da proposta: remova a linha, sem renumerar as outras ([adjust-project-01]).
- Divisão ou junção, a pedido do usuário: as specs resultantes recebem números novos, e as dependências que citavam as antigas passam a citar as novas.

### 7. Vincular ou retirar specs

Só a pedido do usuário ([adjust-project-03]):

- Vincular uma spec existente (`draft`, `refined` ou `approved`): `vostok project attach <PRJ_ID> <SPEC_ID>`.
- Retirar uma spec filha do projeto, com as palavras do usuário como motivo: `vostok project detach <PRJ_ID> <SPEC_ID> --motivo "<palavras do usuário>"`.

Se o comando recusar, **PARE** e responda com o template `blocker`, com a mensagem dele. Num projeto `clear`, avise que vincular ou retirar uma spec o devolve a `approved` e encerra o aval.

### 8. Pausar ou retomar o projeto

Só a pedido do usuário ([adjust-project-08]):

- Pausar, com as palavras do usuário como motivo: `vostok project pause <PRJ_ID> --motivo "<palavras do usuário>"`.
- Retomar: `vostok project resume <PRJ_ID>`.

Se o comando recusar, **PARE** e responda com o template `blocker`, com a mensagem dele. Pausar ou retomar não muda a decomposição: se for o único pedido, siga direto para o passo 10.

### 9. Validar e registrar

Execute:

```bash
vostok project validate <PRJ_ID>
```

Corrija os problemas listados e execute de novo até passar. Se continuar falhando, **PARE** e responda com o template `blocker`. Com a decomposição válida, registre todos os ajustes do pedido de uma vez ([adjust-project-05]):

```bash
vostok project adjust record <PRJ_ID> "<resumo>"
```

### 10. Responder ao usuário

Responda com o template `completion`:

- **O que foi feito:** cada ajuste aplicado, com o `P-NN` afetado, e as specs vinculadas ou retiradas e a pausa ou a retomada do projeto.
- **Verificação:** os comandos executados e o resultado.
- **Pendências:** as perguntas sem resposta e, se a decomposição estiver pronta, "para aprovar, peça para aprovar o PRJ-NNN (skill approve-project)".
- **Versão:** Termine a resposta com a linha `Versão: <hash>` impressa pelo último `vostok project adjust record` (ou `vostok project validate`), copiada sem mudar nem recalcular. Ela é a última linha. Se o único pedido foi pausar ou retomar, a resposta não mostra a decomposição e não leva a linha.

Esta resposta encerra a persona da skill: o chat volta à persona Coordenador.

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. Formatos próprios desta skill:

Esta skill não tem formatos próprios.
