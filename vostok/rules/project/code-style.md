# Estilo de código

Define como o código deve ser escrito para ser legível por pessoas.

[project/code-style-01]: Clean code em todas as camadas: nomes que dizem o que a coisa é e funções pequenas com uma responsabilidade.
[project/code-style-02]: O código deve ser legível sem comentários. Comentário, em `pt-br` ([project/language-05]), só explica o porquê, nunca o como nem o que o código já diz.
[project/code-style-03]: Sem código morto nem código comentado.
[project/code-style-04]: Formatação e lint automáticos: `rustfmt` e `clippy` no Rust; ESLint e Prettier no TypeScript.
[project/code-style-05]: Arquivo de código ou de teste tem no máximo 400 linhas, com tolerância de 5% (420 linhas). Arquivo que já passa do limite não cresce: o código novo vai para um módulo novo até a refatoração.
[project/code-style-06]: Função com no máximo cerca de 40 linhas e 4 parâmetros; acima disso, extraia uma função ou agrupe os parâmetros numa struct ou objeto.
[project/code-style-07]: Sem duplicação nem número mágico: lógica repetida vira função, e valor fixo vira constante ou configuração com nome.
[project/code-style-08]: Retorno antecipado e no máximo 3 níveis de aninhamento, com as condições de saída primeiro.
[project/code-style-09]: Erros explícitos, sem engolir falha: sem `unwrap` nem `expect` fora de teste no Rust e sem `catch` vazio no TypeScript, e a mensagem de erro diz o que fazer.
