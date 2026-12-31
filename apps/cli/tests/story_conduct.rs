//! A condução passa à próxima história liberada e para quando só falta o aceite (SPEC-115, RF-16,
//! RF-18, RF-24, CT-11, CT-17, CB-18 e CB-19).

mod aval;
mod commit_fixture;
mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use aval::{conduct, conduct_grant, snapshot};
use commit_fixture::{assert_line, commits, edit, message, run, scene, status};
use common::cancel_fixture::{set_state, spec_text};
use common::closing::approve;
use common::detail_fixture::{task_file, write_file};
use common::finalize_light;
use common::story_fixture::{attach, decide, planned_stories, remove_story, set_statuses};
use common::Project;

const ALL: [usize; 6] = [1, 2, 3, 4, 5, 6];
const FIRST_STORY: [&str; 2] = ["TASK-01", "TASK-02"];
const FIRST_AND_THIRD: [&str; 4] = ["TASK-01", "TASK-02", "TASK-05", "TASK-06"];
const APPROVE_THIRD: &str = "Próximo: approve-task SPEC-001 TASK-05 TASK-06";
const TWO_READY: &str = "Parar: aguardando o aceite de SPEC-001/STO-01, SPEC-001/STO-03";
const FIRST_READY: &str = "Parar: aguardando o aceite de SPEC-001/STO-01";
const SHOW_FIRST: &str = "Próximo: vostok story show SPEC-001 STO-01";
const TO_DETAIL: &str = concat!("#", "{TASK_STEPS}");

fn grant_spec(project: &Project) {
    conduct_grant(project, "SPEC-001", "implemented");
}

#[track_caller]
fn next(project: &Project, id: &str, expected: i32) -> String {
    let (code, stdout, stderr) = conduct(project, &["next", id]);
    assert_eq!(code, expected, "{id}\n{stdout}\n{stderr}");
    stdout
}

fn record_manual(project: &Project, id: &str) {
    let args = ["task", "adjust", "record-manual", "SPEC-001", id];
    finalize_light::passes(project, &args);
}

fn task_folders(project: &Project, ids: &[&str]) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = snapshot(project);
    let folders = ids.iter().map(|id| format!("SPEC-001/{id}/"));
    let folders: Vec<String> = folders.collect();
    files.retain(|path, _| {
        let path = path.to_string_lossy();
        folders.iter().any(|folder| path.contains(folder.as_str()))
    });
    files
}

fn drop_line(project: &Project, prefix: &str) {
    for number in ALL {
        let id = format!("TASK-{number:02}");
        let text = task_file(project, &id, "estado.yml");
        let kept: Vec<&str> = text
            .lines()
            .filter(|line| !line.starts_with(prefix))
            .collect();
        assert_ne!(kept.len(), text.lines().count(), "sem {prefix} em {id}");
        let path = format!("vostok/work/tasks/SPEC-001/{id}/estado.yml");
        write_file(project, &path, &format!("{}\n", kept.join("\n")));
    }
}

/// A primeira história concluída, com o aval da spec.
fn first_story_done(detailed: &[usize]) -> Project {
    let project = planned_stories(detailed);
    set_statuses(&project, &FIRST_STORY, "done");
    grant_spec(&project);
    project
}

#[test]
fn ct11_conduct_goes_to_the_independent_story() {
    let project = first_story_done(&ALL);
    record_manual(&project, "TASK-05");
    record_manual(&project, "TASK-06");
    let stdout = next(&project, "SPEC-001", 0);
    assert_line(&stdout, APPROVE_THIRD);
    assert_line(
        &stdout,
        "Motivo: a onda 3 tem tarefas pendentes de aprovação",
    );
    let before = task_folders(&project, &["TASK-03", "TASK-04"]);
    assert!(!before.is_empty());
    run(&project, "SPEC-001", 3);
    assert_eq!(status(&project, "TASK-05"), "approved");
    assert_eq!(status(&project, "TASK-06"), "approved");
    assert_eq!(task_folders(&project, &["TASK-03", "TASK-04"]), before);
}

#[test]
fn ct11_old_flow_and_missing_wave_give_the_same_answer() {
    for prefix in ["flow:", "wave:"] {
        let project = first_story_done(&ALL);
        drop_line(&project, prefix);
        assert_line(&next(&project, "SPEC-001", 0), APPROVE_THIRD);
    }
}

#[test]
fn ct11_conduct_details_only_the_story_of_the_turn() {
    let project = first_story_done(&[1, 2]);
    let stdout = next(&project, "SPEC-001", 0);
    assert_line(&stdout, "Próximo: adjust-task SPEC-001 TASK-05 TASK-06");
}

#[test]
fn rf16_task_to_detail_outside_the_turn_holds_no_file() {
    let project = planned_stories(&ALL);
    set_statuses(&project, &FIRST_STORY, "done");
    approve(&project, "TASK-05");
    let text = task_file(&project, "TASK-04", "execucao.md").replace("novo-04.txt", "novo-05.txt");
    let (changes, _) = text.split_once("### Passos").unwrap();
    let path = "vostok/work/tasks/SPEC-001/TASK-04/execucao.md";
    write_file(
        &project,
        path,
        &format!("{changes}### Passos\n\n{TO_DETAIL}\n"),
    );
    let args = ["task", "wave", "show", "SPEC-001", "3"];
    let stdout = finalize_light::passes(&project, &args);
    assert!(
        stdout.contains("vostok task start SPEC-001 TASK-05"),
        "{stdout}"
    );
}

#[test]
fn ct17_only_acceptances_left_stop_with_code_four() {
    let project = planned_stories(&ALL);
    set_statuses(&project, &FIRST_AND_THIRD, "done");
    grant_spec(&project);
    let stdout = next(&project, "SPEC-001", 4);
    assert_line(&stdout, TWO_READY);
    assert_line(&stdout, SHOW_FIRST);
    let shortcut = ["spec", "autonomy", "next", "SPEC-001"];
    let (code, same, _) = finalize_light::run(&project, &shortcut);
    assert_eq!((code, same), (4, stdout));
    let stdout = run(&project, "SPEC-001", 4);
    assert_line(&stdout, TWO_READY);
    assert_line(
        &stdout,
        "Próximo: vostok story show SPEC-001 STO-01; depois, vostok conduct run SPEC-001",
    );
    decide(&project, "STO-01", "accepted");
    let stdout = next(&project, "SPEC-001", 0);
    assert_line(&stdout, "Próximo: approve-task SPEC-001 TASK-03 TASK-04");
}

#[test]
fn ct17_other_stops_keep_their_code() {
    let project = first_story_done(&ALL);
    set_statuses(&project, &["TASK-05"], "blocked");
    let stdout = next(&project, "SPEC-001", 1);
    let stop = "Parar: a TASK-05 está bloqueada; a decisão é do usuário\n";
    assert_eq!(stdout, stop);
}

#[test]
fn cb19_last_wave_is_committed_before_the_stop() {
    let project = scene(&FIRST_STORY);
    attach(&project, &[("STO-01", &FIRST_STORY)]);
    message(&project, "TASK-01", "feat: a");
    message(&project, "TASK-02", "feat: b");
    grant_spec(&project);
    for _ in 0..2 {
        let stdout = run(&project, "SPEC-001", 4);
        assert_line(&stdout, FIRST_READY);
        assert_eq!(commits(&project), ["feat: a", "feat: b"]);
        assert!(spec_text(&project).contains("\nstatus: planned\n"));
    }
}

#[test]
fn cb19_project_aval_stops_at_the_acceptance() {
    let project = Project::new();
    aval::clear_project(&project);
    for (number, from) in [(1, "refined"), (2, "approved")] {
        let path = format!("vostok/work/specs/refined/SPEC-{number:03}-filha-{number}.md");
        edit(
            &project,
            &path,
            &format!("status: {from}"),
            "status: planned",
        );
    }
    aval::write_task(&project, "SPEC-001", "TASK-01", "done", true);
    attach(&project, &[("STO-01", &["TASK-01"])]);
    conduct_grant(&project, "PRJ-001", "implemented");
    let stdout = next(&project, "PRJ-001", 4);
    assert_line(&stdout, FIRST_READY);
    assert_line(&stdout, SHOW_FIRST);
}

#[test]
fn rf18_task_aval_outside_the_turn_stops_with_the_reason() {
    let project = planned_stories(&ALL);
    conduct_grant(&project, "SPEC-001/TASK-05", "done");
    let stdout = next(&project, "SPEC-001/TASK-05", 1);
    let stop =
        "Parar: a TASK-05 não começa agora: a história STO-03 não é a da vez; a vez é da STO-01\n";
    assert_eq!(stdout, stop);

    let project = planned_stories(&ALL);
    set_statuses(&project, &FIRST_AND_THIRD, "done");
    conduct_grant(&project, "SPEC-001/TASK-03", "done");
    let stdout = next(&project, "SPEC-001/TASK-03", 1);
    let stop = "Parar: a TASK-03 não começa agora: a história STO-02 espera o aceite de STO-01\n";
    assert_eq!(stdout, stop);
}

#[test]
fn rf13_story_held_by_another_also_asks_the_acceptance() {
    let project = planned_stories(&ALL);
    set_statuses(&project, &["TASK-01", "TASK-02", "TASK-06"], "done");
    set_state(&project, "TASK-05", "depends_on", "[TASK-03]");
    grant_spec(&project);
    for status in ["pending", "approved"] {
        set_statuses(&project, &["TASK-05"], status);
        assert_line(&next(&project, "SPEC-001", 4), FIRST_READY);
    }
}

#[test]
fn rf13_task_held_by_another_story_is_not_offered() {
    let project = planned_stories(&ALL);
    set_statuses(&project, &FIRST_STORY, "done");
    set_statuses(&project, &["TASK-05"], "in_progress");
    set_statuses(&project, &["TASK-06"], "approved");
    set_state(&project, "TASK-06", "depends_on", "[TASK-03]");
    grant_spec(&project);
    let stdout = next(&project, "SPEC-001", 1);
    assert!(stdout.starts_with("Parar: "), "{stdout}");
    assert!(!stdout.contains("TASK-06"), "{stdout}");
}

#[test]
fn cb18_missing_story_file_stops_the_conduct() {
    let project = planned_stories(&ALL);
    grant_spec(&project);
    remove_story(&project, "STO-03");
    let stdout = next(&project, "SPEC-001", 1);
    assert!(stdout.contains("arquivo de história ausente:"), "{stdout}");
    assert!(stdout.contains("historias/STO-03.yml"), "{stdout}");
}
