<!-- Escrito no planejamento com o que a tarefa vai fazer e enriquecido na conclusão com o que foi feito. -->

**Em uma frase**

Acrescenta a opção `--caracteres` ao contador e o teste dela.

**Como funciona**

O contador escolhe a contagem num `case`. A tarefa acrescenta um ramo que usa `wc -m` e remove os espaços do resultado, como as outras opções, e um teste que compara a saída com o valor conhecido do arquivo de exemplo.

A saída da opção é usada depois pela saída em JSON.

**O que muda**

| Onde | O que muda | Por quê |
|---|---|---|
| `bin/contar.sh`, `case` | Ramo `--caracteres` | Entrega a contagem (RF-01) |
| `tests/rodar.sh` | Função `teste_caracteres` | Comprova a contagem (CT-01) |

**Decisões**

| Decisão | Descartado | Motivo |
|---|---|---|
| `wc -m` | Contar com `awk` | Segue as outras opções e é simples |

**Riscos**

- Locale que conte bytes em vez de caracteres: o arquivo de exemplo usa só ASCII.

**Referências**

- RF-01, CT-01.
- Arquivos em comum com a onda: nenhum.
