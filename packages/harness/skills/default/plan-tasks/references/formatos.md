# Formatos de resposta da plan-tasks

Formatos das tabelas e do resumo do plano, usados pela skill plan-tasks (passos 4 e 8) e pela adjust-plan.

## Tabela de tarefas

`Tipo` é `tarefa`, `historia` ou `bug`. Em "Persona", o nome da persona que executa a tarefa (como `desenvolvedor`) ou `-`. Sem dependências, use `-` em "Dependências"; sem espera de fechamento, `-` em "Fecha depois de", que vem logo depois de "Dependências". Deixe `-` em "Perfil" e em "Onda": o `vostok plan score` os preenche.

```markdown
| TASK-01 | Título curto | O que a tarefa entrega, em uma frase. | tarefa | desenvolvedor | - | - | - | - | - | RF-01, CT-01 |
| TASK-02 | Título curto | O que a tarefa entrega, em uma frase. | historia | desenvolvedor | - | TASK-01 | - | - | - | RF-02, CT-02 |
```

Exemplo: a TASK-07 muda uma skill e a evidência dela usa a tela que a TASK-12 entrega; a TASK-07 pode começar e ser validada antes, então fica com "Dependências" `-` e "Fecha depois de" `TASK-12`, e roda na mesma onda que a TASK-12.

Num plano sem a coluna, um ajuste que pede espera de fechamento acrescenta a coluna logo depois de "Dependências", com `-` nas demais tarefas.

## Tabela de personas

```markdown
| Persona | Quando usar |
|---|---|
| desenvolvedor | Implementação de código, configuração e testes. Padrão. |
| ui-ux-designer | Tarefa com interface: telas, componentes visuais ou textos de interface. |
| arquiteto | Estudo, desenho ou documento técnico, sem código de produção. |
| qa | Tarefa só de testes, validação ou evidências. |
```

## Tabela de componentes

Uma linha por tarefa, com os caminhos separados por vírgula, ou `-` quando a tarefa não assume componente da spec.

```markdown
| TASK-01 | `src/a.rs`, `src/b.rs` |
| TASK-02 | - |
```

## Tabela de fatos

Deixe `-` em "Arquivos a criar" e "Arquivos a alterar": o `vostok plan score` os calcula pelos componentes da tarefa. Informe só os demais campos, `sim` ou `não`.

```markdown
| TASK-01 | - | - | não | não | não |
| TASK-02 | - | - | sim | não | sim |
```

## Mapa de histórias

A seção "Histórias" fica depois de "Tarefas". O `vostok plan stories propose <SPEC_ID>` a escreve quando o plano passa de `story_threshold` tarefas (`config/tasks.yml`); abaixo disso, o plano segue sem ela. O comando não propõe num plano de extensão. Numa spec com histórias, escreva a seção à mão: ponha as tarefas novas numa história aberta ou crie outra, com `-` no título e no valor das histórias já criadas. Numa spec sem histórias, o plano de extensão não leva a seção. Uma história já aceita não recebe tarefa.

```markdown
## Histórias

A ordem das linhas é a ordem de valor.

| ID | Título | Valor | Tarefas | Depende de |
|---|---|---|---|---|
| STO-01 | Exportar o relatório | O usuário baixa o relatório do mês em planilha | TASK-01, TASK-02 | - |
| STO-02 | Agendar a exportação | O relatório chega sozinho toda segunda | TASK-03, TASK-04 | STO-01 |

### Critérios das histórias

| História | Dado | Quando | Então | Testes |
|---|---|---|---|---|
| STO-01 | um mês com lançamentos | o usuário pede a exportação | a planilha traz uma linha por lançamento | CT-01 |
| STO-02 | um relatório agendado | chega a segunda-feira | o usuário recebe o relatório sem pedir | CT-03 |
```

- A CLI escreve os IDs, as tarefas e "Depende de". O agente escreve o título, o valor e ao menos um critério por história, com um teste da spec coberto por tarefa da mesma história.
- Cada história é uma fatia vertical: ao fim dela, o usuário consegue usar e conferir algo. O título e o valor dizem isso em palavras dele, sem nomes de arquivo nem termos do harness.
- O agente pode mover tarefas entre histórias e trocar a ordem antes de mostrar o plano; nenhuma tarefa depende de história posterior.
- O `vostok plan validate` recusa o mapa incompleto e só avisa sobre a história maior que `story_max_tasks`.

## Resumo do plano

A visão geral em prosa, a tabela de tarefas com os perfis e as ondas gravados, o mapa de histórias, quando houver, a lista dos arquivos em comum por onda (ou a informação de que não há nenhum) e a descrição de cada perfil usado, lida da seção "Perfis de execução" do plano.

```markdown
Visão geral do plano.

| ID | Título | Persona | Perfil | Dependências | Fecha depois de | Onda | Cobre |
|---|---|---|---|---|---|---|
| TASK-01 | Título curto | desenvolvedor | mecanica | - | - | 1 | RF-01, CT-01 |

Arquivos em comum por onda (executar em sequência):

- onda 1: `caminho` (TASK-01, TASK-02)

- **mecanica:** descrição do perfil.
```
