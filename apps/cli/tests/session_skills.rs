//! Skills, regra de commit e bloco do aval que seguem o vostok conduct run (SPEC-112, CT-22).

mod aval;
mod common;

use common::Project;
use vostok::commands::autonomy::context_block;
use vostok::embedded;
use vostok::harness::Harness;

const RULE_PREFIX: &str = "[agent/boundaries-01]:";
const REFUSED_COMMIT: &str =
    "Commit que o `conduct run` recusou ou bloqueou só sai com o pedido do usuário";

fn text(path: &str) -> String {
    String::from_utf8(embedded::file(path).unwrap().to_vec()).unwrap()
}

fn assert_contains(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(content.contains(snippet), "{owner}: falta `{snippet}`");
    }
}

fn line_starting(path: &str, prefix: &str) -> String {
    text(path)
        .lines()
        .find(|line| line.starts_with(prefix))
        .unwrap_or_else(|| panic!("{path}: falta a linha `{prefix}`"))
        .to_string()
}

#[test]
fn ct22_conduct_skill_runs_the_loop_by_conduct_run() {
    let content = text("skills/default/conduct/SKILL.md");
    assert_contains(
        "conduct",
        &content,
        &[
            "vostok conduct run <ID>",
            "## Troca de sessão",
            "continue sem parar nem esperar resposta",
            "registre antes cada decisão do usuário",
            "vostok task commit message <SPEC_ID> <TASK_ID>",
            "inclusive o da última onda",
            "não pergunte por ele",
            "também mudado pela <SPEC_ID>/<TASK_ID>, ainda aberta",
            "enquanto o commit da última onda não saiu",
        ],
    );
    for gone in ["vostok conduct next", "a pergunta do commit com o template"] {
        assert!(!content.contains(gone), "conduct: ainda cita `{gone}`");
    }
}

#[test]
fn ct22_finish_task_writes_the_commit_message() {
    assert_contains(
        "finish-task",
        &text("skills/default/finish-task/SKILL.md"),
        &[
            "**Mensagem de commit:**",
            "vostok task commit message <SPEC_ID> <TASK_ID> <<'MSG'",
            "A CLI nunca inventa a mensagem",
        ],
    );
}

#[test]
fn ct22_rule_and_approve_commit_cite_conduct_run() {
    assert_contains(
        "boundaries",
        &line_starting("rules/agent/boundaries.md", RULE_PREFIX),
        &["vostok conduct run", "registra a decisão", REFUSED_COMMIT],
    );
    assert_contains(
        "approve-commit",
        &text("skills/default/approve-commit/SKILL.md"),
        &[
            "vostok conduct run <ID>",
            "nem o `vostok commit commit` à parte",
            REFUSED_COMMIT,
        ],
    );
    assert_contains(
        "skill-catalog",
        &line_starting("context/skill-catalog.md", "| conduct |"),
        &["vostok conduct run"],
    );
}

#[test]
fn ct22_aval_block_cites_conduct_run() {
    let project = Project::new();
    aval::write_spec(&project, "SPEC-001", "planned");
    aval::spec_grant(&project, "SPEC-001", "implemented");

    let harness = Harness::locate(project.root()).unwrap();
    let block = context_block::render(&harness, Some("finish-task")).expect("bloco do aval");

    assert_contains(
        "bloco do aval",
        &block,
        &["8. Na condução, aprovar, finalizar e commitar são do `vostok conduct run <ID>`"],
    );
}

#[test]
fn ct22_conduct_skill_handles_nothing_to_propose_and_short_destinations() {
    let content = text("skills/default/conduct/SKILL.md");
    for owner in ["[conduct-08]:", "- O `approve-commit` é do `conduct run`"] {
        assert_contains(
            owner,
            &line_starting("skills/default/conduct/SKILL.md", owner),
            &[
                "Com `Nada a propor`, **PARE**",
                "`vostok commit commit <caminhos>`",
            ],
        );
    }
    assert_contains(
        "conduct",
        &content,
        &[
            "Só com o destino `done` na tarefa, ou `implemented` ou além na spec e no projeto",
            "Nos demais destinos, a resposta diz que os arquivos seguem sem commit, e o agente não commita",
        ],
    );
}

#[test]
fn ct22_commit_rules_leave_the_conduct_commit_to_conduct_run() {
    let approve = "skills/default/approve-commit/SKILL.md";
    for rule in ["[approve-commit-01]:", "[approve-commit-05]:"] {
        assert_contains(
            rule,
            &line_starting(approve, rule),
            &["na condução, quem commita é o `vostok conduct run`"],
        );
    }
    assert_contains(
        "[finish-task-12]",
        &line_starting("skills/default/finish-task/SKILL.md", "[finish-task-12]:"),
        &["na condução sob o aval, o commit é do `vostok conduct run`"],
    );
}
