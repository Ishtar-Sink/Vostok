# Formatos de resposta da plan-tasks

Formatos das tabelas e do resumo do plano, usados pela skill plan-tasks (passos 4 e 8) e pela adjust-plan.

## Tabela de tarefas

`Tipo` é `tarefa`, `historia` ou `bug`. Em "Persona", o nome da persona que executa a tarefa (como `desenvolvedor`) ou `-`. Sem dependências, use `-` em "Dependências"; sem espera de fechamento, `-` em "Fecha depois de", que vem logo depois de "Dependências". Deixe `-` em "Perfil" e em "Onda": o `vostok plan score` os preenche.

```markdown
| TASK-01 | Título curto | O que a tarefa entrega, em uma frase. | tarefa | desenvolvedor | - | - | - | - | - | RF-01, CT-01 |
| TASK-02 | Título curto | O que a tarefa entrega, em uma frase. | historia | desenvolvedor | - | TASK-01 | - | - | - | RF-02, CT-02 |
```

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

## Resumo do plano

A visão geral em prosa, a tabela de tarefas com os perfis e as ondas gravados, a lista dos arquivos em comum por onda (ou a informação de que não há nenhum) e a descrição de cada perfil usado, lida da seção "Perfis de execução" do plano.

```markdown
Visão geral do plano.

| ID | Título | Persona | Perfil | Dependências | Fecha depois de | Onda | Cobre |
|---|---|---|---|---|---|---|
| TASK-01 | Título curto | desenvolvedor | mecanica | - | - | 1 | RF-01, CT-01 |

Arquivos em comum por onda (executar em sequência):

- onda 1: `caminho` (TASK-01, TASK-02)

- **mecanica:** descrição do perfil.
```
