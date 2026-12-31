# Evidências

Define como o agente escreve as provas das evidências e quem as confere.

[agent/evidence-01]: Cada texto entre crases da `Falha:` é algo que só aparece no log quando a tarefa falhou, como `FAILED` ou `rm_na_referencia=1`.
[agent/evidence-02]: Nunca cite na `Falha:` um texto que o `Trecho:` exige, nem parte dele: com o `Trecho:` `mp4_referencia=152`, a `Falha:` `mp4_referencia` sempre aparece. A ausência de um texto do `Trecho:` já é falha do `Trecho:`.
[agent/evidence-03]: Condição sobre o valor ("diferente de", "maior que", "menor que", "outra versão") ou ausência ("sem") fica fora das crases. Entre crases vai o valor errado por extenso: "se aparecer `rm_na_referencia=1`", e não "se `rm_na_referencia` for maior que 0".
[agent/evidence-04]: Antes da aprovação, corrija a `Falha:` que o `vostok plan approve validate` ou o `vostok task adjust validate` apontar. Na execução da tarefa com `oracle: 1`, `Trecho:` ausente ou `Falha:` presente reprova a evidência: corrija a entrega. Prova escrita errada (`Trecho:`, `Falha:` ou comando): pare, e ela vira ajuste pela skill `adjust-task`, sem mudar a entrega para agradar ao texto. Sem a marca, o `vostok task evidence --antecipada` só avisa: corrija a `Falha:` apontada antes de pedir a conferência.
[agent/evidence-05]: A evidência com `Testes:` leva `Título:` e `Mostra:`, em linguagem simples, e dispensa `Trecho:` e `Falha:`: vale o resultado de cada teste citado, então o comando lista os testes (Vitest com `--reporter=verbose`, pytest com `-v`).
[agent/evidence-06]: Na tarefa com `oracle: 1` no `estado.yml`, o agente nunca julga a evidência: a CLI compara (`vostok task oracle check`) e grava o que aprova quando o aval está ativo com `evidence_review: coordenador`; o que ela não decide espera o usuário.
[agent/evidence-07]: No teste manual, o agente prepara o ambiente, acompanha os logs enquanto o usuário testa e anexa só o que ele mesmo coletou, com `vostok task manual <SPEC_ID> <TASK_ID> <EV-NN> --attach <arquivo> --from-agent`. Só o usuário marca e decide, no painel ou no chat: o agente nunca marca um item por ele, nem sob o aval, e nunca muda nem remove um anexo dele.
