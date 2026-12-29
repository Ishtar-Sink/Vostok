# Caso de teste manual

Formato do roteiro de um teste feito por uma pessoa. Leia só ao escrever ou ajustar uma evidência `(manual)`.

## Quando usar

- O roteiro é opcional: nenhuma tarefa é recusada por não ter um.
- Escreva-o só para o que não pode ser automatizado, como um aparelho físico, uma conta de terceiros ou o que só uma pessoa percebe. O que um comando ou um print comprova vira evidência automática.
- Um caso de teste é uma evidência, sem arquivo de roteiro à parte.
- O anexo é opcional: sem arquivo, o que comprova é a resposta do usuário.

## Subitens

| Subitem | Itens | O que escrever |
|---|---|---|
| `Preparar:` | 1 a 10 | O que precisa estar pronto antes do teste. O agente deixa pronto o que puder. |
| `Passos:` | 1 a 20 | O que o usuário faz, uma ação por item. |
| `Antes:` | 1 a 10 | Só para comparar o antes e o depois: o que se vê hoje, sem a mudança. O `vostok task start` espera esse teste. |
| `Deve:` | 1 a 10 | O que precisa acontecer. Cada item recebe uma marca. |
| `Bordas:` | uma frase ou 1 a 10 | Em lista, cada item recebe uma marca; em frase, nenhum. |

`Preparar:`, `Passos:` e `Antes:` só valem em evidência `(manual)`. Marcas: `1` é o item 1 do `Deve:`, `A1` o do `Antes:` e `B1` o de `Bordas:`, com `ok`, `falhou`, `na` (não se aplica) ou `bloqueado`.

## Exemplo

```markdown
- `leitura-do-cartao.txt` (manual): leitura do cartão no aparelho
  - Título: O aparelho lê o cartão novo
  - Cobre: CT-01
  - Preparar:
    1. Instalar a versão de teste no aparelho.
  - Passos:
    1. Encostar o cartão no leitor.
  - Antes:
    1. O aparelho recusa o cartão novo.
  - Deve:
    1. O aparelho mostra o nome do titular.
  - Falha se: o aparelho mostra erro de leitura.
  - Bordas:
    1. O cartão antigo continua sendo lido.
```
