---
name: suggest-harness
description: "Sugere uma melhoria de algo que o próprio harness Vostok já faz ou um recurso novo que ele ainda não tem (CLI vostok, skills, regras, templates e configuração distribuídos), nunca do projeto do usuário, com o tipo improvement ou feature como parâmetro: cria a sugestão em work/suggestions/ com vostok suggest new, troca dados do projeto por exemplos neutros, mascara segredos, confere com vostok suggest check, mostra a sugestão inteira e, só com a autorização do usuário, publica a versão mostrada com vostok suggest publish, que cria a issue [harness-improvement] ou [harness-feature] no repositório do harness ou entrega o link para abrir no navegador. Use quando o usuário pedir /suggest-harness ou para sugerir uma melhoria ou um recurso novo do harness ou do vostok. Não use para defeitos (report-harness-bug) nem para pedidos sobre o projeto do usuário."
allowed-tools: Read Write Edit Bash(vostok *)
metadata:
  version: "1.0.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok suggest new, vostok suggest check, vostok suggest publish"
  templates: "templates/responses/question.md templates/responses/blocker.md templates/responses/completion.md"
---

# Sugerir melhoria ou recurso do harness

Transforma uma melhoria de algo que o próprio harness Vostok já faz, ou um recurso novo que ele ainda não tem, numa sugestão estruturada e neutra e, com a autorização do usuário, numa issue do repositório do harness.

## Termos

- **Harness:** o que o Vostok distribui: a CLI `vostok`, as skills padrão (`skills/default/`), as regras do agente (`rules/agent/`), os templates e a configuração. As regras em `rules/project/`, as skills em `skills/custom/` e o código do projeto são do usuário, não do harness.
- **Tipo:** `improvement` para a melhoria de algo que o harness já faz, com o título `[harness-improvement]`; `feature` para um recurso que ele ainda não tem, com o título `[harness-feature]`.
- **Sugestão:** o arquivo `vostok/work/suggestions/<AAAA-MM-DD>-<slug>.md` criado pelo `vostok suggest new`, com o título, a data, a versão e o sistema já preenchidos.
- **Neutralizar:** trocar dados do projeto do usuário (caminhos, nomes, trechos de código, saídas, IDs e títulos de specs) por exemplos neutros que ilustram a sugestão, e mascarar segredos com `***`.
- **Versão:** o hash curto que o `vostok suggest check` imprime na linha `Versão:` quando aceita a sugestão. A publicação vale só para ela.
- **Autorização:** a resposta do usuário, numa mensagem dele, liberando o envio da versão da sugestão que acabou de ver.

## Regras

[suggest-harness-01]: Sugira só melhorias e recursos do harness. Pedido sobre o projeto do usuário (código, regras de `rules/project/`, skills de `skills/custom/`, ferramentas de terceiros): **PARE**, explique que a skill trata só do harness Vostok e não crie sugestão.
[suggest-harness-02]: A sugestão leva só dados do harness. Antes de mostrá-la, troque caminhos, nomes, trechos de código e saídas do projeto por exemplos neutros (`/caminho/do/projeto`, `src/exemplo.rs`, `SPEC-001`, `minha-feature`), troque o diretório pessoal por `~` e mascare segredos, tokens, senhas, e-mails, IPs e nomes de máquinas com `***`. Nunca leia `.env`, chaves ou credenciais para montar a sugestão.
[suggest-harness-03]: Nada vai para o GitHub sem autorização: mostre a sugestão inteira com a versão e **PARE** até o usuário autorizar. Publique só com `--versao` igual à versão mostrada; qualquer mudança na sugestão exige conferir, mostrar e pedir de novo.
[suggest-harness-04]: Esta skill só cria a issue da sugestão. Nunca comente, edite, rotule nem feche issues por ela.
[suggest-harness-05]: A sugestão fica em `vostok/work/suggestions/` mesmo se o usuário recusar o envio; nesse caso nada é publicado.
[suggest-harness-06]: O `vostok suggest check` confere a forma e recusa dado pessoal e segredo, mas não substitui a neutralização nem a revisão do usuário.
[suggest-harness-07]: Siga a linha `Próximo:` de cada comando e pare na `Parar:`. Quem decide entre criar a issue e entregar o link é o `vostok suggest publish`. Os códigos 3 (trabalho do agente) e 4 (decisão do usuário) não são erro; o 1 é erro, e a linha `Próximo:` diz o que corrigir.
[suggest-harness-08]: Não faça commit nem stage da sugestão ([agent/boundaries-01], [agent/boundaries-02]).
[suggest-harness-09]: Toda pergunta ao usuário usa o template `question`: opções identificadas por letras a partir de A, a recomendada em primeiro lugar e marcada com "(recomendada)" no fim da descrição, e resposta livre aceita. Mesmo um pedido de dado (como o número de uma issue) usa o template, com as opções do que fazer a seguir.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Definir o tipo
- [ ] 3. Criar a sugestão
- [ ] 4. Conferir a sugestão
- [ ] 5. Pedir a autorização
- [ ] 6. Publicar a sugestão
- [ ] 7. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill suggest-harness
```

### 2. Definir o tipo

Reúna o que se sabe do pedido: o comando ou a skill envolvida, como funciona hoje e o que faltaria. Confira a que ele se refere:

| Pedido | Caminho |
|---|---|
| Melhoria de algo que o harness já faz | Esta skill, tipo `improvement` |
| Recurso que o harness não tem | Esta skill, tipo `feature` |
| Defeito: o harness faz algo diferente do esperado | Skill `report-harness-bug` |
| Algo do projeto do usuário (código, regras de `rules/project/`, skills de `skills/custom/`) | Nenhum: **PARE** e explique que a skill trata só do harness Vostok ([suggest-harness-01]) |

O tipo veio no pedido ou a tabela o define sem dúvida: siga para o passo 3. Na dúvida, pergunte com o template `question` antes de criar a sugestão ([suggest-harness-09]), marcando com "(recomendada)" a opção que a tabela indicar:

| Opção | Descrição |
|---|---|
| A | Sugerir como melhoria do harness, tipo `improvement` (recomendada) |
| B | Sugerir como recurso novo do harness, tipo `feature` |
| C | Relatar como defeito, com a skill `report-harness-bug` |
| D | Encerrar sem sugestão |

### 3. Criar a sugestão

Execute, com um resumo curto da sugestão:

```bash
vostok suggest new --tipo <improvement|feature> "<resumo>"
```

O comando cria o arquivo, imprime o caminho e as seções a preencher e para com o `Próximo:` de preencher e conferir. Preencha cada seção listada, sem deixar variável de template:

| Tipo | Seção | Conteúdo |
|---|---|---|
| `improvement` | Situação atual | Como o harness faz hoje, com o comando ou a skill envolvida. |
| `improvement` | Melhoria proposta | O que mudaria e como ficaria. |
| `improvement` | Benefício | Quem ganha e o que melhora. |
| `feature` | Problema ou necessidade | O que o usuário não consegue fazer hoje e por que importa. |
| `feature` | Recurso proposto | O que o harness passaria a fazer. |
| `feature` | Exemplo de uso | Um exemplo neutro do recurso em uso, como o comando ou o fluxo esperado. |
| Os dois | Alternativas consideradas | Outras formas avaliadas e contornos usados hoje, ou "Nenhuma". |

Depois neutralize a sugestão inteira ([suggest-harness-02]): releia cada seção e troque todo dado do projeto, mantendo só o mínimo que ilustra a sugestão.

### 4. Conferir a sugestão

Execute:

```bash
vostok suggest check <arquivo>
```

Siga o `Próximo:` ([suggest-harness-07]):

- **Dado pessoal ou segredo (código 3):** troque cada achado listado, pela linha e pelo tipo, por um exemplo neutro e execute de novo.
- **Problema de forma (código 1):** corrija cada item listado e execute de novo.
- **Aceita (código 4):** guarde o hash da linha `Versão:` e siga para o passo 5.

### 5. Pedir a autorização

Mostre a sugestão inteira, como está no arquivo, o repositório de destino (`harness.repository` em `vostok/config/main.yml`) e a versão. **PARE** e pergunte com o template `question` ([suggest-harness-03], [suggest-harness-09]):

| Opção | Descrição |
|---|---|
| A | Enviar a sugestão como está para `<harness.repository>` (recomendada) |
| B | Ajustar a sugestão antes (diga o que mudar) |
| C | Não enviar; a sugestão fica só em `vostok/work/suggestions/` |

- **A:** siga para o passo 6.
- **B:** aplique as mudanças, neutralize de novo, volte ao passo 4 e mostre a sugestão outra vez, com a versão nova.
- **C:** não publique nada ([suggest-harness-05]) e vá para o passo 7.

### 6. Publicar a sugestão

Só com a autorização do passo 5, com a versão mostrada:

```bash
vostok suggest publish <arquivo> --versao <hash>
```

Siga o `Próximo:` ([suggest-harness-07]):

- **Issue criada (código 0):** o comando imprime o endereço e grava o número em `issue:`; siga para o passo 7.
- **Sem `gh` autenticado (código 4):** o comando imprime o link de nova issue e para pedindo o número. Mostre o link ao usuário, e também o corpo quando o comando avisar que ele não cabe no link. **PARE** e pergunte com o template `question` ([suggest-harness-09]):

  | Opção | Descrição |
  |---|---|
  | A | Informar o número da issue criada (recomendada) |
  | B | Deixar o número para depois; a sugestão fica com issue: null |

  Com o número, execute `vostok suggest publish <arquivo> --versao <hash> --numero <N>`, que confere o prefixo do título da issue e grava o número.
- **Versão recusada ou dado pessoal (código 3):** a sugestão mudou depois de mostrada; volte ao passo 4 e mostre de novo.
- **Erro (código 1):** siga o `Próximo:` do comando (corrigir a sugestão e voltar ao passo 4, conferir o número com o usuário, instalar o `gh` ou responder que a sugestão já tem issue); quando o `Próximo:` não for um passo desta skill, responda com o template `blocker`, com a mensagem e o `Próximo:`.

### 7. Responder ao usuário

Responda com o template `completion`:

- **O que foi feito:** o caminho da sugestão e, quando houver, o número e o endereço da issue (`https://github.com/<harness.repository>/issues/<N>`). Na recusa, diga que nada foi publicado.
- **Verificação:** o resultado do `vostok suggest check` (com a versão) e do `vostok suggest publish`.
- **Pendências:** o número da issue, quando o usuário ainda não o informou.

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. A sugestão é mostrada no passo 5 como está no arquivo, dentro de um bloco `markdown`, seguida da versão e da pergunta do template `question`.
