//! Skills do ciclo da tarefa nos comandos novos, sem validação repetida (SPEC-111: RF-22, CT-21).

use vostok::embedded;

fn skill(name: &str) -> String {
    let path = format!("skills/default/{name}/SKILL.md");
    let bytes = embedded::file(&path).unwrap_or_else(|| panic!("{path} não embutido"));
    String::from_utf8(bytes.to_vec()).expect("UTF-8")
}

fn assert_contains(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(content.contains(snippet), "{owner}: falta `{snippet}`");
    }
}

fn assert_lacks(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(!content.contains(snippet), "{owner}: sobra `{snippet}`");
    }
}

#[test]
fn ct21_approve_task_approves_without_a_separate_validation() {
    let content = skill("approve-task");
    assert_contains(
        "approve-task",
        &content,
        &[
            "vostok task approve approve <SPEC_ID> <TASK_ID ...>",
            "O comando valida cada tarefa antes de gravar a aprovação",
            "Siga a linha `Próximo:` que o comando imprime",
            "procure `Tempo-limite:` no `verificacao.md` de cada tarefa",
            "- [ ] 5. Responder ao usuário",
            "version: \"1.1.0\"",
        ],
    );
    assert_lacks(
        "approve-task",
        &content,
        &[
            "vostok task approve validate",
            "Conferir os impedimentos",
            "- [ ] 6. Responder ao usuário",
        ],
    );
}

#[test]
fn ct21_adjust_task_registers_without_validating_first() {
    let content = skill("adjust-task");
    assert_contains(
        "adjust-task",
        &content,
        &[
            "vostok task adjust record <SPEC_ID> <TASK_ID> \"Passo de teste acrescentado; AGENTS.md removido de Mudar\"",
            "o `vostok task adjust record-manual` já lista os `Problemas de validação:`",
            "O comando valida a tarefa e, com problemas, recusa com a lista deles",
            "Siga a linha `Próximo:` que o comando imprime",
            "- [ ] 10. Responder ao usuário",
            "version: \"1.11.0\"",
        ],
    );
    assert_lacks(
        "adjust-task",
        &content,
        &[
            "vostok task adjust validate",
            "### 8. Validar",
            "- [ ] 11. Responder ao usuário",
            "vostok task detail validate <SPEC_ID> <TASK_ID>...",
        ],
    );
}

#[test]
fn ct21_adjust_task_detail_path_records_without_validating_first() {
    let content = skill("adjust-task");
    assert_contains(
        "adjust-task",
        &content,
        &["`vostok task detail record <SPEC_ID> <TASK_ID>...`: o comando valida e, com problemas, recusa com a lista deles"],
    );
}

#[test]
fn ct21_execute_task_plans_and_closes_the_wave_with_the_new_commands() {
    let content = skill("execute-task");
    assert_contains(
        "execute-task",
        &content,
        &[
            "vostok task wave show <SPEC_ID> [N]",
            "tabela `Grupos em sequência`",
            "o comando da coluna `Comando`",
            "vostok task wave close <SPEC_ID> <N>",
            "vostok task accept-path <SPEC_ID> <TASK_ID> <CAMINHO> --motivo \"<palavras do usuário>\"",
            "Siga a linha `Próximo:` que o comando imprime",
            "vostok task wave show, vostok task wave close, vostok task accept-path",
            "version: \"1.8.0\"",
        ],
    );
    assert_lacks(
        "execute-task",
        &content,
        &[
            "Compare as listas \"Mudar\" das tarefas a executar e monte grupos",
            "execute para cada uma, na ordem dos IDs",
        ],
    );
}

#[test]
fn ct21_the_three_skills_do_not_ask_for_validation_before_the_action() {
    for name in ["approve-task", "adjust-task", "execute-task"] {
        assert_lacks(
            name,
            &skill(name),
            &[
                "vostok task approve validate",
                "vostok task adjust validate",
            ],
        );
    }
}

#[test]
fn ct21_finish_task_advances_the_task_and_the_wave_with_the_new_commands() {
    let content = skill("finish-task");
    assert_contains(
        "finish-task",
        &content,
        &[
            "vostok task advance <SPEC_ID> <TASK_ID> --pedido \"<palavras do usuário>\"",
            "vostok task wave advance <SPEC_ID> <N> --pedido \"<palavras do usuário>\"",
            "Siga a linha `Próximo:` que o comando imprime",
            "a lista `Decisões do usuário`",
            "vostok task commit propose <SPEC_ID> --onda <N>",
            "`vostok task detail record` (que valida e recusa com a lista de problemas",
            "vostok task finish, vostok task advance, vostok task wave advance",
            "version: \"1.8.0\"",
        ],
    );
    assert_lacks(
        "finish-task",
        &content,
        &["brief, escrita, `vostok task detail validate`"],
    );
}

#[test]
fn ct21_review_evidence_follows_the_batch_plan_and_advances_the_accepted() {
    let content = skill("review-evidence");
    assert_contains(
        "review-evidence",
        &content,
        &[
            "O fim da saída é o `Plano do lote`",
            "A ação de cada tarefa vem do `Plano do lote` do passo 2",
            "vostok task advance <SPEC_ID> <TASK_ID> --pedido \"<palavras do usuário>\"",
            "vostok task wave advance <SPEC_ID> <N> --pedido \"<palavras do usuário>\"",
            "Siga a linha `Próximo:` que o comando imprime",
            "vostok task evidence, vostok task advance, vostok task wave advance",
            "version: \"1.2.0\"",
        ],
    );
    assert_lacks(
        "review-evidence",
        &content,
        &["uma por vez, na ordem dos IDs, pelos passos 3 a 8"],
    );
}

#[test]
fn ct21_approve_commit_commits_the_proposal_of_the_finished_tasks() {
    let content = skill("approve-commit");
    assert_contains(
        "approve-commit",
        &content,
        &[
            "vostok task commit propose <SPEC_ID> [TASK_ID...] [--onda N]",
            "vostok task commit apply <SPEC_ID> [TASK_ID...] [--onda N] --commit <K> --versao <hash> --pedido \"<palavras do usuário>\"",
            "Só aplica a proposta que o usuário viu",
            "Siga a linha `Próximo:` que o comando imprime",
            "ou, com a proposta de tarefas concluídas, pelo `vostok task commit apply`",
            "vostok commit commit, vostok task commit propose, vostok task commit apply",
            "version: \"1.2.0\"",
        ],
    );
}

#[test]
fn ct21_conduct_follows_the_cycle_commands_of_each_gate() {
    assert_contains(
        "conduct",
        &skill("conduct"),
        &[
            "vostok task advance <SPEC_ID> <TASK_ID>",
            "vostok task wave advance <SPEC_ID> <N>",
            "vostok task commit propose <SPEC_ID> --onda <N>",
            "sai com 3 (trabalho do agente) ou 4 (decisão do usuário)",
            "dispensam o `--pedido`",
            "version: \"1.4.0\"",
        ],
    );
}

#[test]
fn ct21_the_finishing_skills_do_not_ask_for_validation_before_the_action() {
    for name in [
        "finish-task",
        "review-evidence",
        "approve-commit",
        "conduct",
    ] {
        assert_lacks(
            name,
            &skill(name),
            &[
                "vostok task approve validate",
                "vostok task adjust validate",
                "`vostok task detail validate`",
            ],
        );
    }
}
