# Formatos das subseções da tarefa

Formatos das variáveis dos arquivos da tarefa, usados pela approve-plan (passo 4) e pela adjust-task.

**Execução** (para o agente):

- **`#{TASK_READ}`:** lista de `` - `caminho` `` com o que ler antes de mudar: arquivos afetados, vizinhos de exemplo e a spec. Para arquivo com mais de 400 linhas, cite a função, o teste ou a faixa de linhas que importam (`` - `caminho` (fn nome, teste nome) ``): lê-se por busca e trecho, nunca o arquivo inteiro.
- **`#{TASK_CHANGE}`:** lista no formato `` - `caminho` (ação): motivo ``, com caminhos relativos à raiz do projeto e ação `criar`, `alterar` ou `remover`. `criar` só para caminhos que ainda não existem; as demais, só para existentes ou criados por tarefa de que esta depende, direta ou não.
- **`#{TASK_STEPS}`:** passos numerados, na ordem, em formato fixo: cada passo com caminho, ação e conferência, para um modelo simples seguir sem decidir. Decisões de desenho vão para os "Detalhes técnicos" do plano.

  ```markdown
  1. `apps/cli/src/commands/task.rs` (alterar): em `fn start`, marque `in_progress`. Confira: `cargo test --test task -- start_`.
  ```
- **`### Subtarefas`** (opcional, depois de "Passos"): divida só a tarefa com mais de um ciclo de teste, em duas ou mais. Sem teste possível, use `Prova:` (comando) e `Motivo:`. `Falha esperada:` é opcional, cada passo fica em uma só e os comandos não se repetem. Por subtarefa: teste, `vostok task subtask red`, código, `vostok task subtask green --delivery "<frase>"`. Campos `SUB-NN: título`, `Descrição:` (obrigatória, logo depois do título, uma linha que diz o que muda para quem usa), `Teste:`, `Passos:` e os do exemplo:

  ```markdown
  - SUB-01: Recusa o ID vazio
    - Descrição: O comando avisa quando o ID vem vazio, em vez de criar um arquivo sem nome.
    - Teste: `cargo test --test task -- id_vazio`
    - Arquivos do teste: `tests/task.rs`
    - Falha esperada: `cannot find function`
    - Passos: 1, 2
  ```
- **`#{TASK_BASELINE}`:** lista de `` - `comando` ``, ao menos um, rodados antes e depois da mudança. Para cada `alterar` de "Mudar", inclua os testes, o lint, a checagem de tipos e as saídas atuais desses arquivos. Para cada `remover`, inclua o que referencia o caminho (build, imports, links). Nunca meça a entrega: nem os caminhos `criar` (o `vostok plan approve validate` recusa), nem o texto ou os testes que a tarefa acrescenta; se a saída lista testes, filtre os nomes novos e tire o resumo de contagem (`grep -v '^test result'`), que muda com eles. Prefira comandos focados no que a tarefa toca à suíte inteira; ordene saídas que mudam de ordem e use só comandos estáveis: sem data, caminho temporário ou nada que mude entre execuções. Um comando que a tarefa muda de propósito, ou que mede algo que os passos renomeiam ou removem (teste, função, arquivo, linha da saída), leva `(muda): motivo`, citando o que muda: `` - `cargo test --test task -- start_` (muda): o teste start_antigo vira start_novo ``. Nunca use `(muda)` para esconder uma regressão.
- **`#{TASK_VERIFY}`:** bloco `bash` com os comandos que comprovam a tarefa (testes, validações) e o resultado esperado. Os comandos são focados nos caminhos de "Mudar" (a suíte inteira fica para a tarefa de integração); rode cada um no planejamento e confira que seleciona só esse escopo e que filtros e reporter fazem efeito. Um comando cuja saída é evidência leva antes a linha `# evidência: <arquivo>`; a evidência `(automática, da verificação)` reaproveita essa saída em vez de repetir o comando. O bloco roda com `set -e` e `pipefail` e o primeiro erro o para; `grep` sem ocorrência sai com 1, inclusive em `a=$(grep ... | wc -l)`: use `grep -c` ou `|| true`; o `vostok plan approve validate` avisa desses casos.

  ```bash
  # evidência: brief-tests.txt
  cargo test --manifest-path apps/cli/Cargo.toml --test task -- brief_
  ```
- **`#{TASK_EVIDENCE}`:** lista com um item por evidência: `` - `arquivo` (automática): `comando` `` ou `` - `arquivo` (manual): o que o teste comprova ``. `arquivo` é só o nome, sem caminho, sem começar por `.` e diferente de `baseline`, `validation` e `manual`: a evidência é gravada com ele na pasta de evidências da tarefa. Prefira a automática; a manual é opcional, só para o que não pode ser automatizado, com o roteiro de `approve-plan/references/caso-manual.md`, que você lê antes de escrevê-lo. A evidência mostra o comportamento entregue: o produto executando o caso do CT, em log com comando, data, commit e código de saída, nunca a leitura do texto escrito (`grep`, `sed` ou `cat` de um caminho de "Mudar" é recusado). Formatos: `(automática)`, com o comando; `(automática, da verificação)`, para a saída de um comando rotulado da Verificação; `(diff): caminho`, para texto entregue; `(print): comando`, para tela (grava a imagem em `$VOSTOK_EVIDENCE/<arquivo>`); e `(manual)`. Subitem opcional `Espera:`, texto curto que o `vostok task evidence` procura na saída. Subitem opcional `` Requer: `caminho` ``, com os caminhos `criar` de que depende, por vírgula: sem eles, ela não roda no baseline e grava `não executada: <caminho> ainda não existe`. Subitem `` Depende: `caminho` ``, obrigatório em toda evidência `(print)` e em vídeo e opcional nas `(automática)`, com os arquivos ou pastas que determinam a saída, por vírgula: a chave de reaproveitamento vem do comando exato e do conteúdo desses caminhos, e a evidência já gravada com a mesma chave é copiada sem rodar o comando; sem o subitem, a chave usa a árvore inteira. Incompleto, reaproveita imagem que mudaria. Os caminhos existem, ficam no projeto e fora de `vostok/work/`, senão o `vostok plan approve validate` e o `vostok task adjust validate` recusam; para um arquivo que a tarefa cria, cite a pasta existente que o conterá. As evidências `(diff)`, `(manual)` e `(automática, da verificação)` não levam `Depende:`, porque não são reaproveitadas pela chave. Subitem opcional `Tempo-limite: <segundos>` (0 sem limite), só para evidência lenta: exceção aprovada pelo usuário com a tarefa. Antes de escrever uma evidência automática, rode o comando e confira que a saída de hoje não é a esperada. Sem evidência, escreva `Não se aplica.` Sob cada evidência, recuados com dois espaços, os subitens que a explicam a quem não executou a tarefa:
  - `Título:` o resultado, em frase afirmativa e linguagem simples, com até 60 caracteres (`evidence_title_max` em `config/tasks.yml`): "Valor inválido é recusado e nada é gravado", não "Testes de validação".
  - `Mostra:` opcional, o que ela mostra numa frase de usuário, sem IDs, com até 200 caracteres. Com `Mostra:`, o `Prova:` é opcional; com os dois, vale o `Mostra:`.
  - `Prova:` o que ela prova e os critérios ou IDs que cobre, com os IDs só no fim. Obrigatório quando não há `Mostra:`.
  - `Cobre:` opcional, os IDs cobertos (`RF-01, CT-01`); com ele, os IDs saem do texto de `Mostra:`.
  - `Onde olhar:` opcional: no log, a linha e a posição; no print, a região da tela; no vídeo, o tempo `m:ss` e o que acontece (`0:05 aparece "Configurações salvas"`).
  - `Trecho:` o que procurar na saída (a linha, o valor ou a mensagem que comprova), que só aparece com o resultado certo; cada texto entre crases aparece igual na saída, sem crase dentro e sem símbolo solto, como `+`, que acha quase qualquer linha. A linha igual ao texto vence; sem ela, a que o contém como palavra inteira (`exit=` não acha `exit=0`). Por isso o texto não termina em `=` nem em `:` (o `vostok plan approve validate` e o `vostok task adjust validate` recusam): escreva `ms=...` para aceitar qualquer valor ou o texto com o valor, como `fail=0`; `...` separa partes da mesma linha, na ordem. Texto ausente reprova (`oracle: 1`) ou avisa.
  - `Falha:` o que apareceria se a tarefa falhasse, como "se aparecer `X`, então Y quebrou". Os textos entre crases seguem `rules/agent/evidence.md`. Não terminam em `=` nem em `:`, que nunca acusariam: leve o valor errado literal, como `fail=1`.
  - `Reproduzir:` opcional, comando curto entre crases, pronto para copiar, se o da evidência for longo ou montar ambiente.
  - `Artefato:` opcional, o artefato medido (versão, build type, SHA-256).
  - `Como:` opcional, até 160 caracteres sobre o que o comando faz, só se ele não se explica sozinho (script do projeto, fixture montada no comando, variáveis de ambiente).
  - `Objetivo:` opcional, o que a evidência prova, numa frase de usuário; vale para a que cobre um caso de teste.
  - `Feito:` opcional, o que o agente fez para gerá-la, numa frase.
  - `Deve:` opcional, de 1 a 10 itens numerados, um por linha recuada com quatro espaços (`    1. A saída traz o valor.`), sem texto na linha `Deve:`. Saem dos resultados esperados dos casos de teste (CT) cobertos, cada um conferível olhando a evidência, nunca o `Trecho:` repetido. O usuário marca cada item (ok, falhou ou não se aplica); o aceite pede todos marcados e nenhum com falha. O `vostok plan approve validate` e o `vostok task adjust validate` recusam sem itens ou com mais de 10. A evidência sem `Deve:` segue válida, sem marcas.
  - `Falha se:` opcional, o que conta como falha para quem confere, numa frase; não confunda com `Falha:`, o texto que a CLI procura na saída.
  - `Bordas:` opcional, os casos de borda cobertos, numa frase.
  - `Oráculo:` opcional, quase nunca preciso. Sem ele: `Testes:` decide pelos testes; log e diff, por `Trecho:` e `Falha:` (no diff, só as linhas acrescentadas); print, por eles no texto da página; vídeo, manual e print sem esse texto vão ao usuário. Use `Oráculo: humano` no que a máquina não julga e `Oráculo: estrutura` para exigir o texto do print. Nunca junto de `Testes:`.
- **`#{TASK_DONE}`:** checklist dos critérios objetivos de conclusão. Cada critério diz o que fica comprovado, como quem usa o resultado o descreveria, sem sigla no meio; os IDs cobertos vão só no parêntese final. Cada critério é um item `- [ ] critério (IDs).`, uma linha em branco e a comprovação numa citação recuada com dois espaços, `  > Como comprovar: ...`, com linha em branco entre critérios. "Como comprovar" é para uma pessoa: diz em linguagem simples o que conferir e o resultado esperado, com o comando ou o lugar exato. A linha seguinte, opcional, é `  > Prova: verificação:<rótulo>` ou `EV-NN` (posição na lista), com vírgula entre várias: a CLI marca o critério quando todas valem. Use-a só se comprova o critério inteiro e reveja os números ao mudar a lista. Sem ela, o agente marca `[x]` só depois de conferir a comprovação. Critério que só se comprova na finalização da spec é recusado.

**Tarefa com `flow: 2`** (no `estado.yml`), o que muda:

- **`#{TASK_DECISIONS}`:** tabela `| Decisão | Motivo |` com o desenho, as assinaturas e as regras que o executor segue. Dúvida tirada por um teste curto é citada aqui. Não monte a solução, não rode teste em laço nem de carga; bloco de código até `detail_code_max_lines`.
- **`entrega.md`:** não é escrito no detalhamento; é da execução.
- **Evidência de teste:** `(automática, da verificação)` com `Título:` e `Mostra:` (o que ela comprova, em linguagem simples), `Testes:` (nomes entre crases, por vírgula) e `Cobre:`, sem Prova, Onde olhar, Trecho e Falha (com `Testes:`, o `Trecho:` deixa de ser conferido). Passa só com código 0 e todos os testes citados aprovados. O comando precisa listar cada teste: Vitest com `--reporter=verbose`, pytest com `-v`.
- **Outra evidência automática:** `Título:`, `Mostra:` e `Trecho:`, além do comando e dos IDs.
- **Print e vídeo:** `Título`, `Mostra`, `Onde olhar` e os itens `Deve:`. O comando do print grava, depois da imagem, `$VOSTOK_EVIDENCE/<nome sem extensão>.estrutura.yml`, com `arvore: |` e `texto: |` da página, e o print leva `Trecho:` do que fotografa.

**Descrição** (para pessoas; `executivo.md` e `tecnico.md` na tarefa em pasta e as variáveis abaixo no arquivo único):

- **`#{TASK_EXECUTIVE_SUMMARY}`:** até 5 linhas, em linguagem de negócio: o resultado na primeira frase, depois o benefício, o risco e o que a tarefa bloqueia ou desbloqueia. Sem perfil de execução, termos do harness (onda, baseline, Coordenador), arquivos ou comandos.

**Forma do técnico:** abre com a frase e o panorama em prosa e detalha o resto em tabelas; use este modelo:

```markdown
**Em uma frase**

Uma frase com o que a tarefa faz.

**Como funciona**

Dois ou três parágrafos curtos, sem código: o que acontece, em que ordem e por quê.

**O que muda**

| Onde | O que muda | Por quê |
|---|---|---|
| `caminho`, função | O que muda ali | Motivo, com os IDs da spec |

**Decisões**

| Decisão | Descartado | Motivo |
|---|---|---|
| O que foi escolhido | A alternativa descartada | Por que foi descartada |

**Riscos**

- Um risco por item, com o que o cobre.

**Referências**

Os IDs da spec cobertos e os arquivos em comum com tarefas da onda.
```

Sem passos encadeados por ponto e vírgula nem blocos de código no meio da abordagem.
