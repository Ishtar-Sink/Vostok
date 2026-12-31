//! A spec com histórias só fica pronta com todas aceitas ou canceladas (SPEC-115, RF-23, CT-16 e
//! CB-18).

mod common;

use common::advancing::{add_ready, project_for, Links, BASE};
use common::cancel_fixture::{snapshot, spec_text};
use common::detail_fixture::set_status;
use common::finalize_light::{passes, run};
use common::story_fixture::{attach, decide, remove_story};
use common::Project;

const ADVANCE: [&str; 4] = ["task", "advance", "SPEC-001", "TASK-01"];
const CANCEL: [&str; 6] = ["task", "cancel", "SPEC-001", "TASK-02", "--reason", "fora"];
const DELIVERED: &str = "Todas as tarefas de SPEC-001 concluídas: spec marcada como 'implemented'.";

/// A `TASK-01` pronta para finalizar e a `TASK-02`, na onda seguinte, com o status pedido.
fn two_tasks(second: &str) -> Project {
    let project = project_for("[]");
    for (number, id) in (1..).zip(["TASK-01", "TASK-02"]) {
        let links = Links {
            wave: Some(number),
            depends_on: &[],
            closes_after: &[],
        };
        add_ready(&project, id, &links, &BASE);
    }
    set_status(&project, "TASK-02", second);
    project
}

/// `two_tasks` com uma história para cada tarefa.
fn two_stories(second: &str) -> Project {
    let project = two_tasks(second);
    attach(
        &project,
        &[("STO-01", &["TASK-01"]), ("STO-02", &["TASK-02"])],
    );
    project
}

/// A `TASK-01` já concluída e a `TASK-02` aprovada, pronta para o cancelamento.
fn cancellable(project: Project) -> Project {
    set_status(&project, "TASK-01", "done");
    project
}

#[track_caller]
fn assert_spec(project: &Project, status: &str) {
    let text = spec_text(project);
    assert!(text.contains(&format!("\nstatus: {status}\n")), "{text}");
}

#[test]
fn ct16_finish_waits_for_the_acceptances() {
    let project = two_stories("done");
    let text = passes(&project, &ADVANCE);
    let waiting = "Todas as tarefas de SPEC-001 concluídas; faltam aceites: STO-01, STO-02.\n";
    assert!(text.contains(waiting), "{text}");
    assert_spec(&project, "planned");
}

#[test]
fn ct16_cancel_waits_for_the_acceptances() {
    let project = cancellable(two_stories("approved"));
    let text = passes(&project, &CANCEL);
    let end = "Tarefas não canceladas e não concluídas: nenhuma. Faltam aceites: STO-01.\n";
    assert!(text.ends_with(end), "{text}");
    assert_spec(&project, "planned");
}

#[test]
fn ct16_accepted_stories_mark_the_spec() {
    let project = two_stories("done");
    decide(&project, "STO-01", "accepted");
    decide(&project, "STO-02", "accepted");
    let text = passes(&project, &ADVANCE);
    assert!(text.contains(DELIVERED), "{text}");
    assert_spec(&project, "implemented");

    let project = cancellable(two_stories("approved"));
    decide(&project, "STO-01", "accepted");
    let text = passes(&project, &CANCEL);
    let end = "nenhuma. Spec marcada como 'implemented'.\n";
    assert!(text.ends_with(end), "{text}");
    assert_spec(&project, "implemented");
}

#[test]
fn ct16_open_task_keeps_the_text_of_today() {
    let project = two_stories("approved");
    let text = passes(&project, &ADVANCE);
    let open = "Tarefas de SPEC-001 ainda não concluídas: TASK-02\n";
    assert!(text.contains(open), "{text}");
    assert_spec(&project, "planned");
}

#[test]
fn ct16_without_stories_the_last_task_marks_the_spec() {
    let project = two_tasks("done");
    let text = passes(&project, &ADVANCE);
    assert!(text.contains(DELIVERED), "{text}");
    assert_spec(&project, "implemented");

    let project = cancellable(two_tasks("approved"));
    let text = passes(&project, &CANCEL);
    let end = "nenhuma. Spec marcada como 'implemented'.\n";
    assert!(text.ends_with(end), "{text}");
    assert_spec(&project, "implemented");
}

#[test]
fn cb18_missing_story_file_stops_finish_and_cancel() {
    let finishing = two_stories("done");
    set_status(&finishing, "TASK-01", "validating");
    let cancelling = cancellable(two_stories("approved"));
    let finish = ["task", "finish", "SPEC-001", "TASK-01"];
    for (project, args) in [(finishing, &finish[..]), (cancelling, &CANCEL[..])] {
        remove_story(&project, "STO-02");
        let before = snapshot(&project);
        let (code, stdout, stderr) = run(&project, args);
        assert_eq!(code, 1, "{stdout}");
        assert!(stderr.contains("arquivo de história ausente:"), "{stderr}");
        assert_eq!(snapshot(&project), before);
    }
}
