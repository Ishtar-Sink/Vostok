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
            "version: \"1.9.0\"",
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
            "version: \"1.6.0\"",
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
