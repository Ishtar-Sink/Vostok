//! Só a história da vez é detalhada, iniciada e aberta em onda (SPEC-115, RF-14, RF-15, RF-16, RF-18,
//! RF-24, CT-10, CT-12, CB-14, CB-18 e RN-06).

mod common;

use common::cancel_fixture::{set_state, state};
use common::closing::{approve, start};
use common::detail_fixture::{set_config, task_file, write_file};
use common::finalize_light::{passes, run};
use common::story_fixture::{
    created_without_stories, decide, detail, planned_stories, remove_story, set_statuses,
    stories_to_detail,
};
use common::Project;

const ALL: [usize; 6] = [1, 2, 3, 4, 5, 6];
const FIRST_STORY: [&str; 2] = ["TASK-01", "TASK-02"];
const MISSING: &str = "arquivo de história ausente:";

/// O comando falha com o código e devolve a saída de erro.
#[track_caller]
fn fails(project: &Project, args: &[&str], expected: i32) -> String {
    let (code, stdout, stderr) = run(project, args);
    assert_eq!(code, expected, "{args:?}\n{stdout}\n{stderr}");
    stderr
}

fn ready(project: &Project) -> String {
    passes(project, &["task", "detail", "ready", "SPEC-001"])
}

#[test]
fn ct10_detail_follows_the_turn() {
    let project = stories_to_detail();
    detail(&project, 1);
    detail(&project, 2);
    assert_eq!(
        ready(&project),
        "Nenhuma tarefa pronta para detalhar.\n\
         A detalhar, fora da história da vez:\n\
         - TASK-03: a história STO-02 espera o aceite de STO-01\n\
         - TASK-04: a história STO-02 espera o aceite de STO-01\n\
         - TASK-05: a história STO-03 não é a da vez; a vez é da STO-01\n\
         - TASK-06: a história STO-03 não é a da vez; a vez é da STO-01\n"
    );
    passes(&project, &["plan", "approve", "mark-planned", "SPEC-001"]);
    set_statuses(&project, &FIRST_STORY, "done");
    assert_eq!(
        ready(&project),
        "Prontas para detalhar em SPEC-001:\n\
         - TASK-05 (mecanica): sem dependências\n\
         - TASK-06 (mecanica): sem dependências\n\
         A detalhar, fora da história da vez:\n\
         - TASK-03: a história STO-02 espera o aceite de STO-01\n\
         - TASK-04: a história STO-02 espera o aceite de STO-01\n"
    );
    decide(&project, "STO-01", "accepted");
    assert_eq!(
        ready(&project),
        "Prontas para detalhar em SPEC-001:\n\
         - TASK-03 (mecanica): depende de TASK-01 (done)\n\
         - TASK-04 (mecanica): sem dependências\n\
         A detalhar, fora da história da vez:\n\
         - TASK-05: a história STO-03 não é a da vez; a vez é da STO-02\n\
         - TASK-06: a história STO-03 não é a da vez; a vez é da STO-02\n"
    );
}

#[test]
fn rf14_detail_by_dependency_off_still_follows_the_turn() {
    let project = stories_to_detail();
    detail(&project, 1);
    detail(&project, 2);
    set_config(&project, "detail_by_dependency", "false");
    passes(&project, &["plan", "approve", "mark-planned", "SPEC-001"]);
    let text = ready(&project);
    assert!(
        text.starts_with("Nenhuma tarefa pronta para detalhar.\nA detalhar, fora da história da vez:\n- TASK-03:"),
        "{text}"
    );
}

#[test]
fn rf15_detail_brief_shows_the_story() {
    let project = stories_to_detail();
    let text = passes(
        &project,
        &["task", "detail", "brief", "SPEC-001", "TASK-03"],
    );
    let block = "## História\n\nSTO-02: Agendar\nValor: Chega sozinha\nCritério 1: Dado um dado, quando uma ação, então um resultado (CT-03)\n\n## IDs cobertos";
    assert!(text.contains(block), "{text}");
}

#[test]
fn rf15_task_brief_shows_the_story() {
    let project = planned_stories(&ALL);
    start(&project, "TASK-01");
    let text = passes(&project, &["task", "brief", "SPEC-001", "TASK-01"]);
    let block = "\n# História\n\nSTO-01: Exportar\nValor: Baixa a planilha\nCritério 1: Dado um dado, quando uma ação, então um resultado (CT-01)\n\n# Tarefa\n";
    let position = text.find(block).unwrap_or_else(|| panic!("{text}"));
    assert!(text.find("# Roteiro").unwrap() < position, "{text}");
}

#[test]
fn rf15_briefs_without_story_are_the_same() {
    let project = created_without_stories();
    let text = passes(
        &project,
        &["task", "detail", "brief", "SPEC-001", "TASK-01"],
    );
    assert!(text.contains("## IDs cobertos"), "{text}");
    assert!(!text.contains("# História"), "{text}");
}

#[test]
fn ct12_start_outside_the_turn_is_refused() {
    let project = planned_stories(&ALL);
    let refusals = [
        ("TASK-04", "a tarefa TASK-04 não começa agora: a história STO-02 espera o aceite de STO-01; veja: vostok story show SPEC-001 STO-01"),
        ("TASK-05", "a tarefa TASK-05 não começa agora: a história STO-03 não é a da vez; a vez é da STO-01; veja: vostok story show SPEC-001 STO-01"),
    ];
    for (task, message) in refusals {
        approve(&project, task);
        let before = state(&project, task);
        for option in [&[][..], &["--fila"]] {
            let args = [&["task", "start", "SPEC-001", task], option].concat();
            let stderr = fails(&project, &args, 1);
            assert!(stderr.contains(message), "{stderr}");
        }
        assert_eq!(state(&project, task), before);
    }
    set_statuses(&project, &FIRST_STORY, "done");
    passes(&project, &["task", "start", "SPEC-001", "TASK-05"]);
}

#[test]
fn rf18_restart_waits_for_the_turn() {
    let project = planned_stories(&ALL);
    set_statuses(&project, &FIRST_STORY, "done");
    start(&project, "TASK-05");
    set_statuses(&project, &["TASK-05"], "approved");
    set_statuses(&project, &["TASK-01"], "pending");
    let stderr = fails(&project, &["task", "start", "SPEC-001", "TASK-05"], 1);
    let phrase =
        "a tarefa TASK-05 não começa agora: a história STO-03 não é a da vez; a vez é da STO-01";
    assert!(stderr.contains(phrase), "{stderr}");
    let folder = "work/tasks/SPEC-001/TASK-05/evidencias/baseline";
    assert!(project.harness().join(folder).is_dir());
}

#[test]
fn rf18_queued_task_still_begins() {
    let project = planned_stories(&ALL);
    set_statuses(&project, &["TASK-04"], "queued");
    passes(&project, &["task", "begin", "SPEC-001", "TASK-04"]);
    assert!(state(&project, "TASK-04").contains("status: in_progress"));
}

#[test]
fn cb18_missing_story_file_stops_detail_and_start() {
    let project = planned_stories(&ALL);
    approve(&project, "TASK-01");
    let before = state(&project, "TASK-01");
    remove_story(&project, "STO-03");
    let commands: [&[&str]; 3] = [
        &["task", "detail", "ready", "SPEC-001"],
        &["task", "detail", "brief", "SPEC-001", "TASK-05"],
        &["task", "start", "SPEC-001", "TASK-01"],
    ];
    for args in commands {
        let stderr = fails(&project, args, 1);
        assert!(stderr.contains(MISSING), "{stderr}");
        assert!(stderr.contains("historias/STO-03.yml"), "{stderr}");
    }
    assert_eq!(state(&project, "TASK-01"), before);
}

/// `task wave show` com o código esperado.
#[track_caller]
fn wave(project: &Project, number: &[&str], expected: i32) -> String {
    let args = [&["task", "wave", "show", "SPEC-001"], number].concat();
    let (code, stdout, stderr) = run(project, &args);
    assert_eq!(code, expected, "{stdout}\n{stderr}");
    stdout
}

fn waves(project: &Project) -> Vec<String> {
    let wave_of = |number| {
        let text = state(project, &format!("TASK-{number:02}"));
        let line = text.lines().find_map(|line| line.strip_prefix("wave: "));
        line.unwrap_or_default().to_string()
    };
    (1..=6).map(wave_of).collect()
}

fn add_dependency(project: &Project, task: &str, dependency: &str) {
    passes(
        project,
        &["task", "adjust", "record-manual", "SPEC-001", task],
    );
    let args = [
        "task", "depends", "add", "SPEC-001", task, dependency, "--motivo", "ordem",
    ];
    passes(project, &args);
}

#[test]
fn rf16_wave_show_opens_the_wave_of_the_turn() {
    let project = planned_stories(&ALL);
    set_statuses(&project, &FIRST_STORY, "done");
    let text = wave(&project, &[], 4);
    assert!(text.starts_with("### Onda 3 da SPEC-001"), "{text}");
    let stop = "Parar: nenhuma tarefa executável na onda 3: aguardam aprovação TASK-05, TASK-06\n";
    assert!(text.contains(stop), "{text}");
}

#[test]
fn rf16_asked_wave_outside_the_turn_says_why() {
    let project = planned_stories(&ALL);
    set_statuses(&project, &FIRST_STORY, "done");
    let text = wave(&project, &["2"], 3);
    let row = "| TASK-03 | pending | a história STO-02 espera o aceite de STO-01 |";
    assert!(text.contains(row), "{text}");
    let end = "Parar: nenhuma tarefa executável na onda 2: a história não é a da vez\nPróximo: vostok task wave show SPEC-001\n";
    assert!(text.ends_with(end), "{text}");
}

#[test]
fn rf16_next_wave_follows_the_turn() {
    let project = planned_stories(&ALL);
    set_statuses(&project, &["TASK-05", "TASK-06"], "done");
    let text = wave(&project, &["3"], 0);
    let end = "Próximo: onda 3 concluída; vostok task wave show SPEC-001 1\n";
    assert!(text.ends_with(end), "{text}");
}

#[test]
fn rf16_wave_show_names_the_missing_story_file() {
    let project = planned_stories(&ALL);
    remove_story(&project, "STO-03");
    let stderr = fails(&project, &["task", "wave", "show", "SPEC-001"], 1);
    assert!(stderr.contains(MISSING), "{stderr}");
}

#[test]
fn rf24_wave_show_stops_at_the_acceptance() {
    let project = planned_stories(&ALL);
    set_statuses(
        &project,
        &["TASK-01", "TASK-02", "TASK-05", "TASK-06"],
        "done",
    );
    let end = "Parar: aguardando o aceite de SPEC-001/STO-01, SPEC-001/STO-03\nPróximo: vostok story show SPEC-001 STO-01\n";
    let text = wave(&project, &[], 4);
    assert!(text.ends_with(end), "{text}");
    set_statuses(&project, &["TASK-03", "TASK-04"], "done");
    let text = wave(&project, &[], 4);
    let all = "Parar: aguardando o aceite de SPEC-001/STO-01, SPEC-001/STO-02, SPEC-001/STO-03\n";
    assert!(text.contains(all), "{text}");
}

#[test]
fn rf24_story_held_by_another_also_asks_the_acceptance() {
    let project = planned_stories(&ALL);
    set_statuses(&project, &["TASK-01", "TASK-02", "TASK-06"], "done");
    set_state(&project, "TASK-05", "depends_on", "[TASK-03]");
    let text = wave(&project, &[], 4);
    let stop = "Parar: aguardando o aceite de SPEC-001/STO-01\n";
    assert!(text.contains(stop), "{text}");
    set_statuses(&project, &["TASK-05"], "approved");
    let text = wave(&project, &["3"], 4);
    let held = "| TASK-05 | approved | espera TASK-03 (pending) |";
    assert!(text.contains(held), "{text}");
}

#[test]
fn cb14_started_dependent_ends_and_no_other_starts() {
    let project = planned_stories(&ALL);
    approve(&project, "TASK-04");
    set_statuses(&project, &["TASK-02"], "done");
    set_statuses(&project, &["TASK-01", "TASK-03"], "in_progress");
    fails(&project, &["task", "start", "SPEC-001", "TASK-04"], 1);
    let text = wave(&project, &["2"], 0);
    let started =
        "| TASK-03 | in_progress | já iniciada; a história STO-02 espera o aceite de STO-01 |";
    assert!(text.contains(started), "{text}");
    let parked = "| TASK-04 | approved | a história STO-02 espera o aceite de STO-01 |";
    assert!(text.contains(parked), "{text}");
    let next =
        "Próximo: seguir a execução das tarefas já iniciadas (vostok task brief SPEC-001 TASK-03)";
    assert!(text.contains(next), "{text}");
}

#[test]
fn rn06_new_dependency_keeps_the_story_waves() {
    let project = planned_stories(&ALL);
    assert_eq!(waves(&project), ["1", "1", "2", "2", "3", "3"]);
    add_dependency(&project, "TASK-06", "TASK-05");
    assert_eq!(waves(&project), ["1", "1", "2", "2", "3", "4"]);
}

#[test]
fn rn06_wave_taken_by_a_started_task_moves_the_story() {
    let project = planned_stories(&ALL);
    set_statuses(&project, &["TASK-03"], "in_progress");
    add_dependency(&project, "TASK-02", "TASK-01");
    assert_eq!(waves(&project), ["5", "6", "2", "3", "4", "4"]);
}

#[test]
fn rn06_status_counts_by_story_without_the_field() {
    let project = planned_stories(&ALL);
    for number in ALL {
        let id = format!("TASK-{number:02}");
        let text = task_file(&project, &id, "estado.yml");
        let kept: Vec<&str> = text
            .lines()
            .filter(|line| !line.starts_with("wave:"))
            .collect();
        let path = format!("vostok/work/tasks/SPEC-001/{id}/estado.yml");
        write_file(&project, &path, &format!("{}\n", kept.join("\n")));
    }
    let text = passes(&project, &["task", "status", "SPEC-001"]);
    for row in [
        "| 1 | TASK-01, TASK-02 | pending |",
        "| 2 | TASK-03, TASK-04 | pending |",
        "| 3 | TASK-05, TASK-06 | pending |",
    ] {
        assert!(text.contains(row), "{text}");
    }
}

#[test]
fn rf18_running_task_blocked_by_another_story_gives_the_turn() {
    let project = planned_stories(&ALL);
    set_statuses(&project, &["TASK-01"], "in_progress");
    set_statuses(&project, &["TASK-02"], "done");
    approve(&project, "TASK-05");
    let refused = fails(&project, &["task", "start", "SPEC-001", "TASK-05"], 1);
    assert!(refused.contains("a vez é da STO-01"), "{refused}");
    add_dependency(&project, "TASK-01", "TASK-05");
    let started = state(&project, "TASK-01");
    assert!(started.contains("status: blocked"), "{started}");
    let text = wave(&project, &["3"], 0);
    assert!(
        text.contains("vostok task start SPEC-001 TASK-05"),
        "{text}"
    );
}

#[test]
fn rf24_running_task_blocked_by_another_story_also_asks_the_acceptance() {
    let project = planned_stories(&ALL);
    set_statuses(&project, &["TASK-01", "TASK-02", "TASK-06"], "done");
    set_statuses(&project, &["TASK-05"], "in_progress");
    add_dependency(&project, "TASK-05", "TASK-03");
    let text = wave(&project, &[], 4);
    let stop = "Parar: aguardando o aceite de SPEC-001/STO-01\n";
    assert!(text.contains(stop), "{text}");
}
