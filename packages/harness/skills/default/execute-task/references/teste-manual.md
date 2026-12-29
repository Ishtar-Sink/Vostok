# Teste manual

Como conduzir com o usuário o teste de uma evidência `(manual)`. Leia só quando a tarefa tem um caso manual. Na tarefa avulsa, use só `QT-NNN` onde aparece `<SPEC_ID> <TASK_ID>`.

## Quem faz o quê

- **Agente:** prepara o ambiente do `Preparar:`, diz ao usuário o que está pronto, acompanha os logs durante o teste e anexa só o que ele mesmo coletou: `vostok task manual <SPEC_ID> <TASK_ID> <EV-NN> --attach <arquivo> --from-agent` (com `--stage before` no teste de antes).
- **Usuário:** testa, marca cada item e decide, no painel ou no chat. No chat, o agente grava as marcas e as palavras dele. Arquivo que ele entrega no chat entra com `--attach <arquivo>`, sem `--from-agent`.
- O agente nunca marca por conta própria, nem sob o aval nem por um aval genérico, e nunca muda nem remove um anexo do usuário.

## Teste de antes

O `vostok task start` sai com o código 4 quando falta o resultado do `Antes:`. A tarefa não começou e nada mudou.

1. Rode o `start` das outras tarefas da onda e junte os pedidos. Até a resposta, não edite arquivo, não rode `vostok task brief` nem `vostok task begin` e não dispare subagente, nem para as que já começaram.
2. Prepare o ambiente, mostre os casos como o comando os imprimiu e pergunte com o template `question`, numa única pergunta.
3. Grave cada resposta: `--before "A1:ok,A2:falhou"` ou, se não há como comparar, `--no-before "<palavras do usuário>"`, no `vostok task manual <SPEC_ID> <TASK_ID> <EV-NN>`. `falhou` no `Antes:` não reprova o caso.
4. Repita o `start` com as mesmas opções. Só com todas iniciadas comece a implementar.

`Aviso:` do teste de antes em tarefa já começada: ela não volta. Pergunte ao usuário e grave `--no-before`, ou `--before` se ele testou antes da mudança.

## Pedir o teste

1. Com o código pronto, rode `vostok task manual <SPEC_ID> <TASK_ID>`, que mostra o roteiro e o andamento de cada caso.
2. Prepare o ambiente e peça o teste, com os passos e os itens numerados. O anexo é opcional.
3. Anexe o que coletou antes de perguntar a decisão: o anexo muda a versão do caso, e caso decidido não recebe anexo.
4. Grave a resposta com `vostok task evidence <SPEC_ID> <TASK_ID>` e a opção da tabela. Sob o aval, o `--reviewed` leva também `--version <hash>`, com a `Versão:` que o `vostok task reviews` mostra depois do último anexo.

| Resposta do usuário | Opção |
|---|---|
| Passou | `--reviewed <EV-NN> --marcas "1:ok,B1:na" --motivo "<palavras do usuário>"` |
| Algo falhou | `--rejected <EV-NN> --marcas "1:falhou" --motivo "<palavras do usuário>"`, mesmo com outro item bloqueado |
| Não conseguiu testar | `--blocked <EV-NN> --marcas "1:bloqueado" --motivo "<palavras do usuário>"` |
| O impedimento não vai ser resolvido e ele aceita assim | `--reviewed`, com `na` no item e o porquê no `--motivo` |

O aceite pede marca em todos os itens do `Deve:` e das `Bordas:` em lista. Faltou alguma: pergunte, sem registrar nada.

## Testar de novo

- **Falhou:** corrija o que o motivo aponta. O `vostok task check` e o `vostok task wave close` devolvem para teste os casos que falharam e os bloqueados e guardam o resultado anterior. O `check` os lista em `Voltaram para teste:`; o `wave close`, como `falta testar` na tabela. Peça o novo teste só deles.
- **Bloqueado:** não é defeito e não pede correção. Quando o usuário resolver o impedimento, peça o novo teste e grave a resposta por cima do bloqueio.
- **Correção só fora de "Mudar"** (ambiente, configuração): o caso não volta sozinho. Peça o novo teste e grave a resposta por cima. Para anexar um arquivo antes, retire a decisão com `vostok task evidence <SPEC_ID> <TASK_ID> --undo <EV-NN> --motivo "<palavras do usuário>"`.
- **Aprovado que a correção pode ter afetado:** devolva com `vostok task manual <SPEC_ID> <TASK_ID> <EV-NN> --retest "<motivo>"`, diga ao usuário por quê e peça o novo teste.
- **Aceito depois de uma recusa:** rode `vostok task evidence <SPEC_ID> <TASK_ID> --antecipada`. Sem isso, a tarefa segue em execução e não avança.
