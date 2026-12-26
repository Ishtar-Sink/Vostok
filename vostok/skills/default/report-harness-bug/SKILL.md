---
name: report-harness-bug
description: "Relata um defeito do próprio harness Vostok (CLI vostok, skills, regras, templates e configuração distribuídos), nunca do projeto do usuário: cria o relato em work/bugs/ com vostok bug new, troca dados do projeto por exemplos neutros, mascara segredos, confere com vostok bug check, mostra o relato inteiro e, só com a autorização do usuário, publica a versão mostrada com vostok bug publish, que cria a issue no repositório do harness ou entrega o link preenchido para abrir no navegador. Use quando o usuário pedir para reportar, relatar ou abrir uma issue de um bug do harness ou do vostok, como 'reporta esse bug do harness' ou /report-harness-bug. Não use para defeitos do código, das regras ou das skills customizadas do projeto do usuário."
allowed-tools: Read Write Edit Bash(vostok *)
metadata:
  version: "2.0.0"
  author: "Victor Batalha"
  scripts: "vostok context load, vostok bug new, vostok bug check, vostok bug publish"
  templates: "templates/bug/report.md templates/responses/question.md templates/responses/blocker.md templates/responses/completion.md"
---

# Relatar defeito do harness

Transforma um defeito do próprio harness Vostok, encontrado no uso, num relato estruturado e neutro e, com a autorização do usuário, numa issue do repositório do harness.

## Termos

- **Harness:** o que o Vostok distribui: a CLI `vostok`, as skills padrão (`skills/default/`), as regras do agente (`rules/agent/`), os templates e a configuração. As regras em `rules/project/`, as skills em `skills/custom/` e o código do projeto são do usuário, não do harness.
- **Relato:** o arquivo `vostok/work/bugs/<AAAA-MM-DD>-<slug>.md` criado pelo `vostok bug new` a partir de `templates/bug/report.md`, com o título, a data, a versão e o sistema já preenchidos e as seções Comportamento atual, Comportamento esperado, Como reproduzir, Causa provável e O que já foi tentado a preencher.
- **Repositório do harness:** o valor de `harness.repository` em `vostok/config/main.yml` (por exemplo, `Ishtar-Sink/Vostok`).
- **Neutralizar:** trocar dados do projeto do usuário (caminhos, nomes, trechos de código, saídas, IDs e títulos de specs) por exemplos neutros que reproduzem o mesmo defeito, e mascarar segredos com `***`.
- **Versão:** o hash curto que o `vostok bug check` imprime na linha `Versão:` quando aceita o relato. A publicação vale só para ela.
- **Autorização:** a resposta do usuário, numa mensagem dele, liberando o envio da versão do relato que acabou de ver.

## Regras

[report-harness-bug-01]: Relate só defeitos do harness. Defeito do projeto do usuário (código, regras de `rules/project/`, skills de `skills/custom/`, ferramentas de terceiros): **PARE**, explique que a skill trata só do harness Vostok e não crie relato.
[report-harness-bug-02]: O relato leva só dados do harness. Antes de mostrá-lo, troque caminhos, nomes, trechos de código e saídas do projeto por exemplos neutros (`/caminho/do/projeto`, `src/exemplo.rs`, `SPEC-001`, `minha-feature`), troque o diretório pessoal por `~` e mascare segredos, tokens, senhas, e-mails, IPs e nomes de máquinas com `***`. Nunca leia `.env`, chaves ou credenciais para montar o relato.
[report-harness-bug-03]: Nada vai para o GitHub sem autorização: mostre o relato inteiro com a versão e **PARE** até o usuário autorizar. Publique só com `--versao` igual à versão mostrada; qualquer mudança no relato exige conferir, mostrar e pedir de novo.
[report-harness-bug-04]: Esta skill só cria a issue do relato. Nunca comente, edite, rotule nem feche issues por ela.
[report-harness-bug-05]: O relato fica em `vostok/work/bugs/` mesmo se o usuário recusar o envio; nesse caso nada é publicado.
[report-harness-bug-06]: O `vostok bug check` confere a forma e recusa dado pessoal e segredo, mas não substitui a neutralização nem a revisão do usuário.
[report-harness-bug-07]: Siga a linha `Próximo:` de cada comando e pare na `Parar:`. Quem decide entre criar a issue e entregar o link é o `vostok bug publish`. Os códigos 3 (trabalho do agente) e 4 (decisão do usuário) não são erro; o 1 é erro, e a linha `Próximo:` diz o que corrigir.
[report-harness-bug-08]: Não faça commit nem stage do relato ([agent/boundaries-01], [agent/boundaries-02]).
[report-harness-bug-09]: Toda pergunta ao usuário usa o template `question`: opções identificadas por letras a partir de A, a recomendada em primeiro lugar e marcada com "(recomendada)" no fim da descrição, e resposta livre aceita. Mesmo um pedido de dado (como o número de uma issue) usa o template, com as opções do que fazer a seguir.

## Checklist

Copie e marque o progresso:

```
- [ ] 1. Carregar o contexto
- [ ] 2. Confirmar que o defeito é do harness
- [ ] 3. Criar o relato
- [ ] 4. Conferir o relato
- [ ] 5. Pedir a autorização
- [ ] 6. Publicar o relato
- [ ] 7. Informar o número da issue
- [ ] 8. Responder ao usuário
```

## Passos

### 1. Carregar o contexto

Execute:

```bash
vostok context load --skill report-harness-bug
```

### 2. Confirmar que o defeito é do harness

Reúna o que se sabe do defeito: o comando ou a skill usada, o que aconteceu, o que era esperado e a mensagem de erro. Confira onde ele nasce:

| Origem | É do harness? |
|---|---|
| Saída ou comportamento da CLI `vostok` | Sim |
| Skill de `skills/default/`, regra de `rules/agent/`, template ou configuração distribuída | Sim |
| Regra de `rules/project/` ou skill de `skills/custom/` do usuário | Não |
| Código, testes, dependências ou ferramentas do projeto | Não |

Defeito do projeto: **PARE** e responda que a skill trata só de defeitos do harness Vostok, dizendo por que este não é ([report-harness-bug-01]). Na dúvida, pergunte com o template `question` antes de montar o relato ([report-harness-bug-09]), marcando como recomendada a opção que a tabela acima indicar:

| Opção | Descrição |
|---|---|
| A | Tratar como defeito do harness e montar o relato |
| B | Tratar como defeito do projeto e encerrar sem relato |

### 3. Criar o relato

Execute, com um resumo curto do defeito:

```bash
vostok bug new "<resumo>"
```

O comando cria o relato, imprime o caminho e as seções a preencher e para com o `Próximo:` de preencher e conferir. Preencha cada seção listada, sem deixar variável de template:

| Seção | Conteúdo |
|---|---|
| Comportamento atual | O comando ou a skill usada e o que aconteceu, com a mensagem de erro do harness. |
| Comportamento esperado | O que deveria acontecer. |
| Como reproduzir | Passos numerados, num projeto de exemplo, do zero até o defeito. |
| Causa provável | Onde o defeito parece nascer no harness (comando, skill, regra ou template), ou "Não identificada". |
| O que já foi tentado | Contornos e tentativas, com o resultado de cada um, ou "Nada". |

A seção Versão já vem preenchida; acrescente a ferramenta do agente só quando importar. Depois neutralize o relato inteiro ([report-harness-bug-02]): releia cada seção e troque todo dado do projeto. Mantenha só o que o harness produziu ou recebeu, reduzido ao mínimo que reproduz o defeito.

### 4. Conferir o relato

Execute:

```bash
vostok bug check <arquivo>
```

Siga o `Próximo:` ([report-harness-bug-07]):

- **Dado pessoal ou segredo (código 3):** troque cada achado listado, pela linha e pelo tipo, por um exemplo neutro e execute de novo.
- **Problema de forma (código 1):** corrija cada item listado e execute de novo.
- **Aceito (código 4):** guarde o hash da linha `Versão:` e siga para o passo 5.

### 5. Pedir a autorização

Mostre o relato inteiro, como está no arquivo, o repositório de destino (`harness.repository` em `vostok/config/main.yml`) e a versão. **PARE** e pergunte com o template `question` ([report-harness-bug-03], [report-harness-bug-09]):

| Opção | Descrição |
|---|---|
| A | Enviar o relato como está para `<harness.repository>` (recomendada) |
| B | Ajustar o relato antes (diga o que mudar) |
| C | Não enviar; o relato fica só em `vostok/work/bugs/` |

- **A:** siga para o passo 6.
- **B:** aplique as mudanças, neutralize de novo, volte ao passo 4 e mostre o relato outra vez, com a versão nova.
- **C:** não publique nada ([report-harness-bug-05]) e vá para o passo 8.

### 6. Publicar o relato

Só com a autorização do passo 5, com a versão mostrada:

```bash
vostok bug publish <arquivo> --versao <hash>
```

Siga o `Próximo:` ([report-harness-bug-07]):

- **Issue criada (código 0):** o comando imprime o endereço e grava o número em `issue:`; vá para o passo 8.
- **Sem `gh` autenticado (código 4):** o comando imprime o link de nova issue e para pedindo o número; siga para o passo 7.
- **Versão recusada ou dado pessoal (código 3):** o relato mudou depois de mostrado; volte ao passo 4 e mostre de novo.
- **Erro (código 1):** siga o `Próximo:` do comando (corrigir o relato e voltar ao passo 4, conferir o número com o usuário, instalar o `gh` ou responder que o relato já tem issue); quando o `Próximo:` não for um passo desta skill, responda com o template `blocker`, com a mensagem e o `Próximo:`.

### 7. Informar o número da issue

Mostre o link ao usuário para ele abrir no navegador e criar a issue, e também o corpo quando o comando avisar que ele não cabe no link. **PARE** e pergunte com o template `question` ([report-harness-bug-09]):

| Opção | Descrição |
|---|---|
| A | Informar o número da issue criada (recomendada) |
| B | Deixar o número para depois; o relato fica com issue: null |

Com o número, execute:

```bash
vostok bug publish <arquivo> --versao <hash> --numero <N>
```

O comando confere o prefixo `[harness-bug]` do título da issue e grava o número. Sem o número, deixe `issue: null` e registre a pendência na resposta.

### 8. Responder ao usuário

Responda com o template `completion`:

- **O que foi feito:** o caminho do relato e, quando houver, o número e o endereço da issue (`https://github.com/<harness.repository>/issues/<N>`). Na recusa, diga que nada foi publicado.
- **Verificação:** o resultado do `vostok bug check` (com a versão) e do `vostok bug publish`.
- **Pendências:** o número da issue, quando o usuário ainda não o informou.

## Formatos de resposta

Respostas ao usuário usam os templates de `templates/responses/`. O relato é mostrado no passo 5 como está no arquivo, dentro de um bloco `markdown`, seguido da versão e da pergunta do template `question`.
