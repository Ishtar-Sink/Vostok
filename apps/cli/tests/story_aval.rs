//! O aval de uma história: dar, recusar, conter e listar (SPEC-115, RF-26, CT-19 e CB-20).

mod aval;
mod common;

use aval::{conduct, conduct_grant, snapshot, stdout_of, version_of};
use common::story_fixture::{planned_stories, set_statuses, story_file, story_version};
use common::Project;

const FIRST: &str = "SPEC-001/STO-01";
const FIRST_TASK: &str = "SPEC-001/TASK-01";
const ALL: [usize; 6] = [1, 2, 3, 4, 5, 6];

#[track_caller]
fn propose(project: &Project, id: &str) -> String {
    let (code, stdout, stderr) = conduct(project, &["propose", id]);
    assert_eq!(code, 0, "{id}\n{stdout}\n{stderr}");
    stdout
}

/// A proposta é recusada com o texto, sem gravar nada.
#[track_caller]
fn refused(project: &Project, id: &str, expected: &str) {
    let before = snapshot(project);
    let (code, stdout, stderr) = conduct(project, &["propose", id]);
    assert_eq!(code, 1, "{id}\n{stdout}\n{stderr}");
    assert!(stderr.contains(expected), "{stderr}");
    assert_eq!(snapshot(project), before);
}

#[track_caller]
fn has_line(text: &str, expected: &str) {
    assert!(text.lines().any(|line| line == expected), "{text}");
}

#[track_caller]
fn revoke(project: &Project, id: &str) -> String {
    let (code, stdout, stderr) = conduct(project, &["revoke", id, "--motivo", "pare"]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    stdout
}

fn is_revoked(project: &Project, id: &str) -> bool {
    let (code, stdout, _) = conduct(project, &["status", id]);
    code == 1 && stdout.contains(&format!("o aval de {id} foi revogado"))
}

#[test]
fn ct19_story_aval_is_proposed_and_granted() {
    let project = planned_stories(&ALL);
    let plan = propose(&project, FIRST);
    for line in [
        "- Nível: story",
        "- ID: SPEC-001/STO-01",
        "- Desde: planned",
        "- Até: done",
        "- Portões: approve-task, execute-task, finish-task, approve-commit",
        "- Pai: nenhum",
    ] {
        has_line(&plan, line);
    }
    let version = story_version(&project, "STO-01");
    conduct_grant(&project, FIRST, "done");
    let file = story_file(&project, "STO-01");
    for line in ["autonomy:", "  nivel: story", "  ate: done"] {
        has_line(&file, line);
    }
    let (code, stdout, _) = conduct(&project, &["status", FIRST]);
    assert_eq!(code, 0, "{stdout}");
    assert!(
        stdout.starts_with("Aval ativo: story SPEC-001/STO-01"),
        "{stdout}"
    );
    assert_eq!(story_version(&project, "STO-01"), version);
}

#[test]
fn ct19_story_aval_does_not_accept() {
    let project = planned_stories(&ALL);
    let version = version_of(&propose(&project, FIRST));
    let words = "ok\ndecisions:\n  - result: accepted";
    let args = [
        "grant", FIRST, "--ate", "done", "--versao", &version, "--motivo", words,
    ];
    let (code, stdout, stderr) = conduct(&project, &args);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let file = story_file(&project, "STO-01");
    has_line(&file, "decisions: []");
    has_line(&file, "  motivo: \"ok decisions: - result: accepted\"");
}

#[test]
fn cb20_story_without_spec_is_refused() {
    let project = planned_stories(&ALL);
    refused(&project, "STO-01", "use SPEC-NNN/STO-01");
}

#[test]
fn ct19_unknown_or_finished_story_is_refused() {
    let project = planned_stories(&ALL);
    refused(&project, "SPEC-001/STO-09", "não foi encontrada");
    set_statuses(&project, &["TASK-01", "TASK-02"], "done");
    refused(&project, FIRST, "não há destino à frente");
}

#[test]
fn ct19_only_done_is_a_destination() {
    let project = planned_stories(&ALL);
    let (code, _, stderr) = conduct(&project, &["propose", FIRST, "--ate", "executed"]);
    assert_eq!(code, 1);
    assert!(stderr.contains("use um de: done"), "{stderr}");
}

#[test]
fn rf26_spec_aval_contains_the_story_aval() {
    let project = planned_stories(&ALL);
    conduct_grant(&project, "SPEC-001", "implemented");
    let plan = propose(&project, FIRST);
    has_line(&plan, "- Pai: SPEC-001 (até implemented)");
    conduct_grant(&project, FIRST, "done");
    conduct_grant(&project, FIRST_TASK, "done");
    let stdout = revoke(&project, "SPEC-001");
    assert!(stdout.contains(FIRST), "{stdout}");
    assert!(stdout.contains(FIRST_TASK), "{stdout}");
    assert!(is_revoked(&project, FIRST));
    assert!(is_revoked(&project, FIRST_TASK));
}

#[test]
fn rf26_task_aval_stays_inside_the_story_aval() {
    let project = planned_stories(&ALL);
    conduct_grant(&project, FIRST, "done");
    let inside = propose(&project, FIRST_TASK);
    has_line(&inside, "- Pai: SPEC-001/STO-01 (até done)");
    let outside = propose(&project, "SPEC-001/TASK-05");
    has_line(&outside, "- Pai: nenhum");
    conduct_grant(&project, FIRST_TASK, "done");
    let stdout = revoke(&project, FIRST);
    assert!(stdout.contains(FIRST_TASK), "{stdout}");
    assert!(is_revoked(&project, FIRST_TASK));
}

#[test]
fn ct19_story_aval_ends_with_its_tasks() {
    let project = planned_stories(&ALL);
    aval::git_init(&project);
    conduct_grant(&project, FIRST, "done");
    set_statuses(&project, &["TASK-01", "TASK-02"], "done");
    let (code, stdout, _) = conduct(&project, &["status", FIRST]);
    assert_eq!(code, 1, "{stdout}");
    assert!(stdout.contains("a STO-01 chegou a done"), "{stdout}");
    set_statuses(&project, &["TASK-01", "TASK-02"], "cancelled");
    let (_, stdout, _) = conduct(&project, &["status", FIRST]);
    assert!(stdout.contains("a STO-01 foi cancelada"), "{stdout}");
}

#[test]
fn rf26_context_lists_the_story_aval() {
    let project = planned_stories(&ALL);
    conduct_grant(&project, FIRST, "done");
    let context = stdout_of(project.vostok().args(["context", "load"]));
    assert!(
        context.contains("- SPEC-001/STO-01: nível história"),
        "{context}"
    );
    assert!(
        context.contains("`vostok conduct status SPEC-001/STO-01`"),
        "{context}"
    );
}
