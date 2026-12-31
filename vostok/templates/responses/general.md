---
name: general
description: Resposta a perguntas e pedidos que não se encaixam em nenhum outro template de resposta.
usage: |
  DIRECT_ANSWER: a resposta em prosa, em 1 a 3 frases, sem preâmbulo.
  DETAILS: opcional. Tabela para itens com três ou mais atributos; lista para itens com um ou dois; seções `##` curtas só quando houver mais de um assunto ([agent/responses-06]).
  NEEDS_USER: opcional. Só o que depende do usuário, uma ação por item ([agent/responses-08]). É a última seção. Sem item, omita a seção inteira.
---

#{DIRECT_ANSWER}

#{DETAILS}

## Preciso de você

#{NEEDS_USER}
