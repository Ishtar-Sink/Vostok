# Formatos das subseções da tarefa

Formatos de cada variável dos arquivos da tarefa, usados pela skill approve-plan (passo 4) e pela adjust-task.

**Execução** (para o agente):

- **`#{TASK_READ}`:** lista de `` - `caminho` `` com o que ler antes de mudar: arquivos afetados, vizinhos que servem de exemplo e a spec. Para arquivo com mais de 400 linhas, o item cita a função, o teste ou a faixa de linhas que importam (`` - `caminho` (fn nome, teste nome) ``): quem executa lê por busca e trecho, nunca o arquivo inteiro.
- **`#{TASK_CHANGE}`:** lista no formato `` - `caminho` (ação): motivo ``, com caminhos relativos à raiz do projeto e ação `criar`, `alterar` ou `remover`. `criar` só para caminhos que ainda não existem; as demais, só para caminhos existentes ou criados por uma tarefa de que esta depende, direta ou indiretamente.
- **`#{TASK_STEPS}`:** passos numerados, na ordem, em formato fixo: cada passo com o caminho, a ação e a conferência, para que um modelo mais simples siga sem decidir nada. Decisões de desenho vão para os "Detalhes técnicos" do plano, não para os passos.

  ```markdown
  1. `apps/cli/src/commands/task.rs` (alterar): em `fn start`, marque `in_progress` antes do baseline. Confira: `cargo test --test task -- start_progress_`.
  ```
- **`#{TASK_BASELINE}`:** lista de `` - `comando` ``, ao menos um, com os comandos rodados antes da mudança e de novo depois, para comparar o resultado. Para cada `alterar` de "Mudar", inclua os testes, o lint e a checagem de tipos que cobrem esses arquivos, e as saídas atuais que eles produzem. Para cada `remover`, inclua o que referencia o caminho (build, imports, links). Meça isso e nunca a entrega da tarefa: nem os caminhos `criar` (o `vostok plan approve validate` recusa), nem o texto ou os testes que a tarefa acrescenta; quando a saída lista testes, filtre os nomes novos da tarefa e tire o resumo de contagem (`grep -v '^test result'` ou equivalente), que muda com os testes novos. Prefira comandos focados no que a tarefa toca à suíte inteira, e ordene saídas que mudam de ordem entre execuções. Só comandos estáveis: sem data, sem caminho temporário e sem nada que mude entre execuções. Um comando que a tarefa muda de propósito leva o motivo: `(muda): motivo`. Todo comando que mede algo que os passos renomeiam ou removem (um teste, uma função, um arquivo, uma linha da saída) também leva `(muda): motivo`, citando o que é renomeado ou removido: `` - `cargo test --test task -- start_ 2>&1 | grep '^test ' | sort` (muda): o teste start_antigo é renomeado para start_novo ``. Nunca use `(muda)` para esconder uma regressão.
- **`#{TASK_VERIFY}`:** bloco `bash` com os comandos que comprovam a tarefa (testes, validações) e o resultado esperado. Os comandos são focados nos caminhos de "Mudar": a suíte inteira fica para a tarefa de integração. Rode cada comando de teste uma vez no planejamento e confira que ele seleciona só esse escopo e que os filtros e o reporter fazem efeito. Um comando cuja saída é evidência leva antes a linha `# evidência: <arquivo>`; o item de evidência `(automática, da verificação)` reaproveita essa saída em vez de repetir o comando. O bloco roda com `set -e` e `pipefail`, e o primeiro comando com erro para o bloco; um `grep` sem ocorrência sai com código 1, inclusive em `a=$(grep ... | wc -l)`: use `grep -c` ou `|| true`; o `vostok plan approve validate` avisa desses casos.

  ```bash
  # evidência: brief-tests.txt
  cargo test --manifest-path apps/cli/Cargo.toml --test task -- brief_
  cargo clippy --manifest-path apps/cli/Cargo.toml -- -D warnings
  ```
- **`#{TASK_EVIDENCE}`:** lista com um item por evidência: `` - `arquivo` (automática): `comando` `` ou `` - `arquivo` (manual): o que o usuário deve anexar ``. `arquivo` é só o nome do arquivo, sem caminho, sem começar por `.` e diferente de `baseline` e `validation`: a evidência é gravada com esse nome na pasta de evidências da tarefa. Prefira a automática; use a manual só quando não houver comando que a produza. A evidência mostra o comportamento entregue: o produto executando o caso do CT, gravado como log com comando, data, commit e código de saída, nunca a leitura do texto que a tarefa escreveu (`grep`, `sed` ou `cat` de um caminho de "Mudar" é recusado). Formatos: `(automática)`, com o comando; `(automática, da verificação)`, para a saída de um comando rotulado da Verificação; `(diff): caminho`, para entrega de texto; `(print): comando`, para tela (o comando grava a imagem em `$VOSTOK_EVIDENCE/<arquivo>`); e `(manual)`. Subitem opcional `Espera:`, com um texto curto que o `vostok task evidence` procura na saída. Subitem opcional `` Requer: `caminho` ``, com os caminhos `criar` da tarefa de que a evidência depende, separados por vírgula: sem eles, ela não roda no baseline e grava `não executada: <caminho> ainda não existe`. Subitem `` Depende: `caminho` ``, obrigatório em toda evidência `(print)` e em vídeo e opcional nas `(automática)`, com os arquivos ou pastas que determinam a saída, separados por vírgula: a CLI calcula a chave de reaproveitamento pelo comando exato e pelo conteúdo desses caminhos e copia a evidência já gravada com a mesma chave, em vez de rodar o comando; sem o subitem, a chave usa a árvore inteira do projeto. Diferente do `Requer:`, que lista o que a tarefa cria, o `Depende:` lista tudo o que a captura lê (assets, código da tela, dados e configuração): um `Depende:` incompleto faz reaproveitar uma imagem que mudaria. Os caminhos existem, ficam dentro do projeto e fora de `vostok/work/`, e o `vostok plan approve validate` e o `vostok task adjust validate` recusam os demais; para um arquivo que a tarefa cria, cite a pasta existente que vai contê-lo. As evidências `(diff)`, `(manual)` e `(automática, da verificação)` não levam `Depende:`, porque não são reaproveitadas pela chave. Subitem opcional `Tempo-limite: <segundos>` (0 sem limite) só para evidência legitimamente lenta: vira exceção aprovada pelo usuário com a tarefa. Antes de escrever uma evidência automática, rode o comando e confira que a saída de hoje não é a esperada. Sem evidência, escreva `Não se aplica.` Sob cada evidência, recuados com dois espaços, escreva os subitens que explicam como interpretá-la para quem não executou a tarefa:
  - `Título:` o resultado, em frase afirmativa e em linguagem simples, com até 60 caracteres (`evidence_title_max` em `config/tasks.yml`): "Valor inválido é recusado e nada é gravado", não "Testes de validação".
  - `Mostra:` opcional, o que a evidência mostra numa frase em linguagem de usuário, sem IDs, com até 200 caracteres. Com `Mostra:`, o `Prova:` fica opcional; com os dois, vale o `Mostra:`.
  - `Prova:` o que a evidência prova e os critérios ou IDs que ela cobre, com os IDs só no fim. Obrigatório quando não há `Mostra:`.
  - `Cobre:` opcional, os IDs cobertos separados por vírgula (`RF-01, CT-01`); com ele, os IDs saem do texto de `Mostra:`.
  - `Onde olhar:` opcional, texto livre sobre onde olhar: no log, a linha e a posição; no print, a região da tela; no vídeo, o tempo no formato `m:ss` e o que acontece nele (`0:05 aparece "Configurações salvas"`).
  - `Trecho:` o que procurar na saída (a linha, o valor ou a mensagem que comprova); cada texto entre crases aparece igual na saída, sem crase dentro dele e sem símbolo solto, como `+`, que acha quase qualquer linha. A linha igual ao texto vence; sem ela, vale a que contém o texto como palavra inteira (`exit=` não acha `exit=0`). Por isso, o texto não termina em `=` nem em `:`: escreva `ms=...` para aceitar qualquer valor ou o texto com o valor, como `fail=0`; o `vostok plan approve validate` e o `vostok task adjust validate` recusam o texto terminado em `=` ou `:`; `...` separa partes da mesma linha, na ordem. O `vostok task evidence --antecipada` lista o texto que não apareceu, e o agente corrige o texto antes de pedir a conferência.
  - `Falha:` o que apareceria se a tarefa tivesse falhado, no formato "se aparecer `X`, então Y quebrou". Os textos entre crases seguem a regra do `Trecho:` e as regras de `rules/agent/evidence.md`: nunca um texto do `Trecho:` nem parte dele, e o valor errado por extenso, com a condição fora das crases. O texto também não termina em `=` nem em `:`, porque nunca acusaria: a Falha leva o valor errado literal, como `fail=1`.
  - `Reproduzir:` opcional, um comando entre crases, curto e pronto para copiar, quando o comando da evidência for longo ou montar um ambiente.
  - `Artefato:` opcional, o artefato medido (versão, build type, SHA-256).
  - `Como:` opcional, até 160 caracteres sobre o que o comando faz, só quando ele não se explica sozinho (script do projeto, fixture montada no comando, variáveis de ambiente).

  ```markdown
  - `cargo-test.txt` (automática): `cargo test`
    - Título: Aceite válido é gravado e inválido é recusado
    - Mostra: o aceite com dados válidos é gravado, e o inválido é recusado com a mensagem do campo.
    - Cobre: RF-01, CT-01
    - Onde olhar: no fim do log, `test result: ok` sem testes ignorados.
    - Trecho: as linhas `test accepted_valid ... ok` e `test result: ok`.
    - Falha: se aparecer `FAILED`, o aceite quebrou; se aparecer `running 0 tests`, o filtro não achou os testes.
  ```
- **`#{TASK_DONE}`:** checklist dos critérios objetivos de conclusão. Cada critério diz em palavras o que fica comprovado, como quem usa o resultado o descreveria, sem sigla no meio da frase; os IDs cobertos vão só no parêntese final. Cada critério é um item `- [ ] critério (IDs).`, seguido de uma linha em branco e da comprovação numa citação recuada com dois espaços, `  > Como comprovar: ...`, com uma linha em branco entre os critérios. "Como comprovar" é escrito para uma pessoa entender: diz em linguagem simples o que conferir e qual o resultado esperado, com o comando exato para rodar ou o lugar exato para olhar. A linha seguinte, opcional, é `  > Prova: verificação:<rótulo>` ou `EV-NN` (posição na lista), com vírgula entre várias: a CLI marca o critério quando todas valem. Use-a só se comprova o critério inteiro e reveja os números ao mudar a lista. Sem ela, o agente marca `[x]` só depois de conferir a comprovação. Critério que só se comprova na finalização da spec é recusado.

**Descrição** (para pessoas; `executivo.md` e `tecnico.md` na tarefa em pasta e as variáveis abaixo no arquivo único):

- **`#{TASK_EXECUTIVE_SUMMARY}`:** até 5 linhas, em linguagem de negócio: o resultado na primeira frase, depois o benefício, o risco e o que a tarefa bloqueia ou desbloqueia. Não cite o perfil de execução nem termos do harness (onda, baseline, Coordenador), nem arquivos ou comandos.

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
