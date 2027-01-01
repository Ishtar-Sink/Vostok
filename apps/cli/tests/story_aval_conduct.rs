//! A condução sob o aval da história: só as tarefas dela, a parada no aceite e o escopo dos portões
//! (SPEC-115, RF-26 e CT-19).

mod aval;
mod commit_fixture;
mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use aval::{conduct, conduct_grant, snapshot};
use commit_fixture::{assert_line, commits, decisions, message, run, scene, status};
use common::closing::{self, PASSING};
use common::detail_fixture::write_file;
use common::finalize_light;
use common::story_fixture::{attach, planned_stories, story_file};
use common::task_format::set_format;
use common::Project;

const FIRST: &str = "SPEC-001/STO-01";
const FIRST_TASKS: [&str; 2] = ["TASK-01", "TASK-02"];
const READY: &str = "Parar: aguardando o aceite de SPEC-001/STO-01";
const STRONG: &str = "`soma pronta` e `total 3`";
const WEAK: &str = "`soma pronta`";

#[track_caller]
fn next(project: &Project, id: &str, expected: i32) -> String {
    let (code, stdout, stderr) = conduct(project, &["next", id]);
    assert_eq!(code, expected, "{id}\n{stdout}\n{stderr}");
    stdout
}

/// Seis tarefas detalhadas em três histórias, as da primeira com a edição registrada.
fn stories() -> Project {
    let project = planned_stories(&[1, 2, 3, 4, 5, 6]);
    for id in FIRST_TASKS {
        let args = ["task", "adjust", "record-manual", "SPEC-001", id];
        finalize_light::passes(&project, &args);
    }
    project
}

/// Os arquivos das tarefas de fora da primeira história.
fn other_tasks(project: &Project) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = snapshot(project);
    files.retain(|path, _| {
        let path = path.to_string_lossy();
        (3..=6).any(|number| path.contains(&format!("SPEC-001/TASK-{number:02}/")))
    });
    files
}

fn log_decision(project: &Project, item: &str) -> (i32, String, String) {
    let args = [
        "decision",
        "log",
        "SPEC-001",
        "texto",
        "--checks",
        "C1,C2,C3,C4,C5,C6",
        "--etapa",
        "execute-task",
        "--fonte",
        "SPEC-001",
        "--item",
        item,
    ];
    finalize_light::run(project, &args)
}

fn verification(excerpt: &str) -> String {
    format!("### Baseline\n\n- `true`\n\n### Verificação\n\n{PASSING}\n\n### Evidências\n\n- `log.txt` (automática): `cat saida.txt`\n  - Título: A soma passa\n  - Prova: a soma dá certo.\n  - Cobre: RF-01\n  - Trecho: {excerpt}\n  - Falha: se aparecer `quebrou`.\n")
}

#[test]
fn ct19_conduct_approves_only_the_story_tasks() {
    let project = stories();
    conduct_grant(&project, FIRST, "done");
    let stdout = next(&project, FIRST, 0);
    assert_line(&stdout, "Próximo: approve-task SPEC-001 TASK-01 TASK-02");
    let before = other_tasks(&project);
    assert!(!before.is_empty());
    run(&project, FIRST, 3);
    for id in FIRST_TASKS {
        assert_eq!(status(&project, id), "approved");
    }
    assert_eq!(other_tasks(&project), before);
    let rows = decisions(&project);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(
        rows[0].contains("STO-01: Aprovação: TASK-01, TASK-02"),
        "{rows:?}"
    );
    assert!(rows[0].contains("aval da SPEC-001/STO-01"), "{rows:?}");
}

#[test]
fn ct19_story_outside_the_turn_stops_with_the_reason() {
    for (story, reason) in [
        (
            "STO-03",
            "a TASK-05 não começa agora: a história STO-03 não é a da vez; a vez é da STO-01",
        ),
        (
            "STO-02",
            "a TASK-03 não começa agora: a história STO-02 espera o aceite de STO-01",
        ),
    ] {
        let project = stories();
        let id = format!("SPEC-001/{story}");
        conduct_grant(&project, &id, "done");
        let stdout = next(&project, &id, 1);
        assert_eq!(stdout, format!("Parar: {reason}\n"));
        run(&project, &id, 4);
        assert_eq!(status(&project, "TASK-01"), "pending");
    }
}

#[test]
fn ct19_story_stops_ready_without_accepting() {
    let project = scene(&FIRST_TASKS);
    attach(&project, &[("STO-01", &FIRST_TASKS)]);
    message(&project, "TASK-01", "feat: a");
    message(&project, "TASK-02", "feat: b");
    conduct_grant(&project, FIRST, "done");
    for _ in 0..2 {
        assert_line(&run(&project, FIRST, 4), READY);
        assert_eq!(commits(&project), ["feat: a", "feat: b"]);
        let stdout = next(&project, FIRST, 4);
        assert_line(&stdout, READY);
        assert_line(&stdout, "Próximo: vostok story show SPEC-001 STO-01");
    }
    let file = story_file(&project, "STO-01");
    assert!(file.contains("\ndecisions: []\n"), "{file}");
}

#[test]
fn ct19_revoked_aval_does_not_wait_for_the_acceptance() {
    let project = scene(&FIRST_TASKS);
    attach(&project, &[("STO-01", &FIRST_TASKS)]);
    conduct_grant(&project, FIRST, "done");
    let (code, _, stderr) = conduct(&project, &["revoke", FIRST, "--motivo", "pare"]);
    assert_eq!(code, 0, "{stderr}");
    let stdout = next(&project, FIRST, 1);
    assert_eq!(stdout, "Parar: o aval de SPEC-001/STO-01 foi revogado\n");
}

#[test]
fn rf26_task_outside_the_story_needs_pedido() {
    let project = stories();
    conduct_grant(&project, FIRST, "done");
    let args = ["task", "begin", "SPEC-001", "TASK-05"];
    let (code, _, stderr) = finalize_light::run(&project, &args);
    assert_eq!(code, 1);
    let outside = "a TASK-05 está fora do aval ativo da TASK-01, TASK-02 (SPEC-001)";
    assert!(stderr.contains(outside), "{stderr}");
}

#[test]
fn rf26_decision_scope_of_the_story_aval() {
    let project = stories();
    conduct_grant(&project, FIRST, "done");
    for item in ["TASK-01", "STO-01"] {
        let (code, stdout, stderr) = log_decision(&project, item);
        assert_eq!(code, 0, "{item}\n{stdout}\n{stderr}");
    }
    for item in ["TASK-05", "STO-03"] {
        let (code, _, stderr) = log_decision(&project, item);
        assert_eq!(code, 1, "{item}");
        let refused = format!("o item {item} está fora do escopo do aval ativo");
        assert!(stderr.contains(&refused), "{stderr}");
    }
}

#[test]
fn rf26_story_aval_counts_for_the_oracle_guard() {
    let folder = "vostok/work/tasks/SPEC-001/TASK-01";
    let project = closing::project("[manual]");
    closing::add(&project, "TASK-01", PASSING);
    set_format(&project, "SPEC-001/TASK-01", true);
    let state = format!("{}oracle: 1\n", closing::state(&project, "TASK-01"));
    write_file(&project, &format!("{folder}/estado.yml"), &state);
    let definition = format!("{folder}/verificacao.md");
    write_file(&project, &definition, &verification(STRONG));
    write_file(&project, "saida.txt", "soma pronta\ntotal 3\n");
    closing::approve(&project, "TASK-01");
    finalize_light::passes(&project, &["task", "start", "SPEC-001", "TASK-01"]);
    attach(&project, &[("STO-01", &["TASK-01"])]);
    aval::write_spec(&project, "SPEC-001", "planned");
    conduct_grant(&project, FIRST, "done");
    write_file(&project, &definition, &verification(WEAK));
    let args = ["task", "adjust", "record", "SPEC-001", "TASK-01", "troca"];
    let (code, _, stderr) = finalize_light::run(&project, &args);
    assert_eq!(code, 1);
    assert!(stderr.contains("--weaken-oracle"), "{stderr}");
}
