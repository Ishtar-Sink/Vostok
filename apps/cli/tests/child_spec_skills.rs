//! Skills que leem o projeto de uma spec filha, instaladas pelo vostok init (SPEC-098).

mod common;

use common::vostok_at;
use tempfile::TempDir;

fn installed_skill(name: &str) -> String {
    let dir = TempDir::new().unwrap();
    vostok_at(dir.path())
        .args(["init", "--yes"])
        .assert()
        .success();
    let redirect =
        std::fs::read_to_string(dir.path().join(format!(".claude/skills/{name}/SKILL.md")))
            .unwrap();
    assert!(
        redirect.contains(&format!("`vostok/skills/default/{name}/SKILL.md`")),
        "{name}: redirecionamento sem o caminho instalado"
    );
    std::fs::read_to_string(
        dir.path()
            .join(format!("vostok/skills/default/{name}/SKILL.md")),
    )
    .unwrap()
}

fn assert_contains(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(content.contains(snippet), "{owner}: falta `{snippet}`");
    }
}

#[test]
fn refine_spec_reads_the_project_before_the_questions() {
    assert_contains(
        "refine-spec",
        &installed_skill("refine-spec"),
        &[
            "Spec com `parent` no front-matter",
            "vostok project status <PRJ_ID>",
            "vostok/work/projects/<PRJ_ID>/projeto.md",
            "correlacao.md",
            "as specs irmãs",
            "work/decisoes/<PRJ_ID>.md",
        ],
    );
}

#[test]
fn refine_spec_records_the_contracts_in_the_correlation() {
    assert_contains(
        "refine-spec",
        &installed_skill("refine-spec"),
        &[
            "registre em `correlacao.md` os contratos que a spec produz ou consome",
            "Contratos entre specs",
            "Matriz RP → spec",
        ],
    );
}

#[test]
fn refine_spec_aval_does_not_apply_outside_clear() {
    assert_contains(
        "refine-spec",
        &installed_skill("refine-spec"),
        &["spec filha de projeto que não está `clear` segue sem o aval"],
    );
}

#[test]
fn plan_tasks_reads_the_project_of_a_child_spec() {
    assert_contains(
        "plan-tasks",
        &installed_skill("plan-tasks"),
        &[
            "Spec com `parent` no front-matter",
            "vostok project status <PRJ_ID>",
            "correlacao.md",
            "nenhuma tarefa depende de tarefa de outra spec",
        ],
    );
}

#[test]
fn conduct_spec_conducts_a_project_child_by_child() {
    assert_contains(
        "conduct-spec",
        &installed_skill("conduct-spec"),
        &[
            "vostok project autonomy grant <PRJ_ID> --ate <status> --motivo \"<palavras do usuário>\"",
            "vostok project plan <PRJ_ID>",
            "uma spec filha por vez",
            "vostok project autonomy revoke <PRJ_ID> --motivo \"<palavras do usuário>\"",
            "sem contorno",
        ],
    );
}
