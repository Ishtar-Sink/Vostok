//! A skill conduct-spec, que dá o aval e conduz a spec pelo vostok spec autonomy next (SPEC-087).

use vostok::embedded;

fn text(path: &str) -> String {
    String::from_utf8(embedded::file(path).unwrap().to_vec()).unwrap()
}

fn skill() -> String {
    text("skills/default/conduct-spec/SKILL.md")
}

fn assert_contains(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(content.contains(snippet), "{owner}: falta `{snippet}`");
    }
}

#[test]
fn conduct_spec_grants_and_loops_on_next() {
    let content = skill();
    assert_contains(
        "conduct-spec",
        &content,
        &[
            "vostok context load --skill conduct-spec",
            "vostok spec autonomy grant <SPEC_ID> --ate <status> --motivo \"<palavras do usuário>\"",
            "vostok spec autonomy next <SPEC_ID>",
            "Próximo:",
            "Parar:",
            "conduza a SPEC-NNN até implemented",
        ],
    );
    assert!(
        !content.contains("--persona"),
        "a skill não carrega persona"
    );
    let catalog = text("context/skill-catalog.md");
    let line = catalog
        .lines()
        .find(|line| line.starts_with("| conduct-spec |"))
        .expect("catálogo sem a linha da conduct-spec");
    assert!(line.contains("`../skills/default/conduct-spec`"));
}

#[test]
fn conduct_spec_asks_for_the_spec_and_defaults_to_implemented() {
    assert_contains(
        "conduct-spec",
        &skill(),
        &[
            "Sem o ID da spec no pedido",
            "template `question`",
            "nunca escolha a spec",
            "Sem o status de destino, use `implemented`",
        ],
    );
}

#[test]
fn conduct_spec_commits_each_wave_through_approve_commit() {
    assert_contains(
        "conduct-spec",
        &skill(),
        &["approve-commit", "só os arquivos das tarefas da onda"],
    );
}

#[test]
fn conduct_spec_stops_and_reports_progress() {
    assert_contains(
        "conduct-spec",
        &skill(),
        &[
            "vostok spec autonomy revoke <SPEC_ID> --motivo \"<palavras do usuário>\"",
            "vostok spec autonomy status <SPEC_ID>",
            "sem nenhuma ação na spec",
            "não há condução em andamento",
        ],
    );
}

#[test]
fn conduct_spec_routes_stop_and_progress_past_the_grant() {
    assert_contains(
        "conduct-spec",
        &skill(),
        &[
            "No pedido de parar ou na pergunta de andamento, vá direto para o passo 5, sem os passos 3 e 4.",
            "Só o pedido de condução passa por este passo.",
        ],
    );
}

#[test]
fn conduct_spec_resumes_without_a_new_grant() {
    assert_contains(
        "conduct-spec",
        &skill(),
        &["Com o aval ativo, não rode o `grant` de novo"],
    );
}

#[test]
fn conduct_spec_never_skips_gates() {
    assert_contains(
        "conduct-spec",
        &skill(),
        &["O próximo portão vem só do `next`", "seção \"Sob o aval\""],
    );
}

#[test]
fn conduct_spec_grants_own_aval_to_a_child_of_an_approved_project() {
    let content = skill();
    assert_contains(
        "conduct-spec",
        &content,
        &[
            "spec filha (com `parent` no front-matter) de um projeto `approved`",
            "dê o aval próprio da spec com o `vostok spec autonomy grant`",
            "o aval vale só para essa spec, não para as specs irmãs nem para o projeto",
            "Com o projeto em `draft` ou `proposed`, ou com a spec em `draft`, a recusa do `grant` é mostrada ao usuário, sem contorno.",
        ],
    );
    assert!(
        !content.contains("porque o projeto não está `clear`"),
        "a recusa da filha não depende mais do clear"
    );
}
