---
name: conduct-spec
description: "Atalho da skill conduct para uma spec: conduz uma spec sozinha até um status pelo aval do usuário, seguindo a skill conduct com o ID da spec. Use quando o usuário pedir para conduzir uma spec sozinho, como \"conduza a SPEC-NNN até implemented\", para parar a condução ou perguntar como ela está."
allowed-tools: Read Bash
metadata:
  version: "2.0.0"
  author: "Victor Batalha"
  scripts: "vostok context load"
  templates: "templates/responses/question.md"
---

# Conduzir spec

A condução inteira está na skill `conduct`. Esta skill só traduz o pedido da spec.

Execute:

```bash
vostok context load --skill conduct-spec
```

- O pedido "conduza a SPEC-NNN até implemented" vira a skill `conduct` com o ID da spec e o destino dito.
- Sem destino, use `implemented`.
- Sem o ID da spec no pedido, **PARE** e pergunte qual spec conduzir com o template `question`; nunca escolha a spec.
- O pedido de parar e a pergunta de andamento seguem o passo 5 da skill `conduct`.
