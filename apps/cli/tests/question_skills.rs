//! Skills de refinamento com o arquivo de perguntas (SPEC-105, RF-30, RF-31, CT-26).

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

fn scripts(content: &str) -> &str {
    content
        .lines()
        .find(|line| line.starts_with("  scripts: "))
        .expect("a skill precisa da linha `scripts`")
}

const QUESTION_SCRIPTS: [&str; 5] = [
    "vostok question enabled",
    "vostok question write",
    "vostok question list",
    "vostok question show",
    "vostok question answer",
];

#[test]
fn refine_spec_writes_and_shows_the_rounds_when_the_questions_are_enabled() {
    let content = skill("refine-spec");
    assert_contains("refine-spec", scripts(&content), &QUESTION_SCRIPTS);
    assert_contains(
        "refine-spec",
        &content,
        &[
            "vostok question enabled refine-spec",
            "Com a saída 0 de `vostok question enabled refine-spec`",
            "vostok question write <SPEC_ID>",
            "vostok question list <SPEC_ID>",
            "vostok question show <SPEC_ID> <Q-NN>",
            "vostok question answer <SPEC_ID> <Q-NN> --opcao <A a E>",
            "--recomendada",
            "--outro \"<texto>\"",
            "--comentario \"<comentário>\"",
            "PRJ-001/Q-01",
            "própria ou herdada, estar em `pendente` ou `rever`",
            "mesmo com `próxima: nenhuma`",
            "uma pergunta por vez",
            "version: \"2.7.0\"",
        ],
    );
}

#[test]
fn refine_spec_keeps_the_decision_answer_path_when_the_questions_are_disabled() {
    let content = skill("refine-spec");
    assert_contains(
        "refine-spec",
        &content,
        &[
            "Com a saída 1 de `vostok question enabled refine-spec`",
            "vostok decision answer <SPEC_ID> --pergunta \"<pergunta>\" --resposta \"<resposta>\"",
            "--substitui <N>",
            "[refine-spec-11]",
        ],
    );
}

#[test]
fn refine_project_writes_and_shows_the_rounds_when_the_questions_are_enabled() {
    let content = skill("refine-project");
    assert_contains("refine-project", scripts(&content), &QUESTION_SCRIPTS);
    assert_contains(
        "refine-project",
        &content,
        &[
            "vostok question enabled refine-project",
            "Com a saída 0 de `vostok question enabled refine-project`",
            "vostok question write <PRJ_ID>",
            "vostok question list <PRJ_ID>",
            "vostok question show <PRJ_ID> <Q-NN>",
            "vostok question answer <PRJ_ID> <Q-NN> --opcao <A a E>",
            "specs: [SPEC-NNN",
            "estar em `pendente` ou `rever`",
            "version: \"1.1.0\"",
        ],
    );
}

#[test]
fn refine_project_keeps_the_decision_answer_path_when_the_questions_are_disabled() {
    let content = skill("refine-project");
    assert_contains(
        "refine-project",
        &content,
        &[
            "Com a saída 1 de `vostok question enabled refine-project`",
            "vostok decision answer <PRJ_ID> --pergunta \"<pergunta>\" --resposta \"<resposta>\"",
            "vostok project round <PRJ_ID> refine --abertas <N>",
            "[refine-project-09]",
        ],
    );
}
