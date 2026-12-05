<!-- Escrito no planejamento com o que a tarefa vai fazer e enriquecido na conclusão com o que foi feito. -->

**Em uma frase**

Cria o documento das opções e faz o guia de uso apontar para ele.

**Como funciona**

O documento lista cada opção numa seção. O guia de uso mantém o texto atual e ganha uma linha com o apontamento.

**O que muda**

| Onde | O que muda | Por quê |
|---|---|---|
| `docs/opcoes.md` | Arquivo novo com uma seção por opção | Documenta as opções (RF-02) |
| `docs/uso.md` | Linha com o apontamento | Liga os dois documentos (RF-02) |

**Decisões**

| Decisão | Descartado | Motivo |
|---|---|---|
| Um documento separado | Crescer o `uso.md` | O `uso.md` fica curto, como a spec pede |

**Riscos**

- Documento desatualizado quando a saída em JSON chegar: a tarefa da saída em JSON não o altera, e a spec trata isso.

**Referências**

- RF-02, CT-02.
- Arquivos em comum com a onda: nenhum.
