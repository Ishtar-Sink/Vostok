//! Reabrir uma tarefa anula o aceite da história, e a recusa reabre as tarefas indicadas (SPEC-115,
//! RF-21, RF-22, RNF-03, RN-11, CT-14, CT-15, CB-13, CB-16, CB-18 e CB-26).

mod aval;
mod common;

use std::fs;

use aval::conduct_grant;
use common::cancel_fixture::{git_init, head, record, set_state, snapshot, spec_text, state};
use common::finalize_light::run;
use common::story_fixture::{
    accept_story, accepted_story, archive_spec, decide, ready_story, remove_story, set_statuses,
    spec_status, story_depends, story_file, story_version, write_story,
};
use common::Project;

const SECOND_STORY: [&str; 2] = ["TASK-03", "TASK-04"];
const REFUSE_PRINT: [&str; 8] = [
    "task",
    "evidence",
    "SPEC-001",
    "TASK-02",
    "--rejected",
    "EV-01",
    "--motivo",
    "cor",
];
const REASON: [&str; 2] = ["--reason", "falta o total"];
const BOTH: &str = "TASK-01,TASK-02";
const SPEC: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";
const TASKS: &str = "vostok/work/tasks/SPEC-001";
const VOIDED: &str = "Aceite de SPEC-001/STO-01 anulado: a história pede um novo aceite.";
const DEPENDENTS: &str = "Histórias dependentes já começadas: ";
const KEPT: &str = "terminam as tarefas em curso e não começam outras até o novo aceite.";

#[track_caller]
fn passes(project: &Project, args: &[&str]) -> String {
    let (code, stdout, stderr) = run(project, args);
    assert_eq!(code, 0, "{stdout}{stderr}");
    stdout
}

/// O comando sai com 1, a mensagem é a esperada e nada muda.
#[track_caller]
fn refused(project: &Project, args: &[&str], message: &str) {
    let before = snapshot(project);
    let (code, stdout, stderr) = run(project, args);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert!(stderr.contains(message), "{message}\n{stderr}");
    assert_eq!(snapshot(project), before);
}

#[track_caller]
fn assert_status(project: &Project, task: &str, status: &str) {
    let text = state(project, task);
    assert!(text.contains(&format!("\nstatus: {status}\n")), "{text}");
}

#[track_caller]
fn assert_spec(project: &Project, status: &str) {
    let text = spec_text(project);
    assert!(text.contains(&format!("\nstatus: {status}\n")), "{text}");
}

/// As linhas aparecem todas, nesta ordem.
#[track_caller]
fn in_order(text: &str, lines: &[&str]) {
    let found: Vec<Option<usize>> = lines
        .iter()
        .map(|line| text.lines().position(|own| own == *line))
        .collect();
    assert!(found.iter().all(Option::is_some), "{found:?}\n{text}");
    assert!(found.is_sorted(), "{found:?}\n{text}");
}

/// O texto da última decisão do arquivo da história.
fn last_decision(project: &Project, id: &str) -> String {
    let content = story_file(project, id);
    let (_, last) = content.rsplit_once("  - result: ").expect("há decisão");
    last.to_string()
}

/// O arquivo da história sem a decisão mais nova.
fn without_last(project: &Project, id: &str) -> String {
    let content = story_file(project, id);
    content.rsplit_once("  - result: ").unwrap().0.to_string()
}

#[test]
fn ct15_refused_print_voids_the_accept() {
    let project = accepted_story();
    set_statuses(&project, &SECOND_STORY, "done");
    decide(&project, "STO-02", "accepted");
    spec_status(&project, "implemented");
    let (first, second) = (
        story_file(&project, "STO-01"),
        story_file(&project, "STO-02"),
    );
    let stdout = passes(&project, &REFUSE_PRINT);
    let dependents = format!("{DEPENDENTS}STO-02 (aceita); {KEPT}");
    in_order(
        &stdout,
        &[
            "TASK-02 reaberta: 'done' passou a 'in_progress'.",
            "SPEC-001 voltou de 'implemented' a 'planned'.",
            VOIDED,
            &dependents,
        ],
    );
    assert_spec(&project, "planned");
    assert_status(&project, "TASK-02", "in_progress");
    assert_status(&project, "TASK-01", "done");
    let last = last_decision(&project, "STO-01");
    assert!(last.starts_with("voided\n    at: "), "{last}");
    let end = "\n    version: 4be1c09a\n    words: \"EV-01 recusada: cor\"\n    tasks: [TASK-02]\n";
    assert!(last.ends_with(end), "{last}");
    assert!(!last.contains("origin"), "{last}");
    assert_eq!(without_last(&project, "STO-01"), first);
    assert_eq!(story_file(&project, "STO-02"), second);
}

#[test]
fn ct15_started_dependent_is_named_and_kept() {
    let project = accepted_story();
    set_statuses(&project, &["TASK-03"], "in_progress");
    let before = state(&project, "TASK-03");
    let stdout = passes(&project, &REFUSE_PRINT);
    let line = format!("{DEPENDENTS}STO-02 (em execução); {KEPT}");
    assert!(stdout.lines().any(|own| own == line), "{stdout}");
    assert_eq!(state(&project, "TASK-03"), before);

    let stdout = passes(&accepted_story(), &REFUSE_PRINT);
    assert!(stdout.contains(VOIDED), "{stdout}");
    assert!(!stdout.contains(DEPENDENTS), "{stdout}");
}

#[test]
fn ct15_story_without_accept_records_nothing() {
    let project = ready_story();
    story_depends(&project, "STO-02", "STO-01");
    set_statuses(&project, &["TASK-03"], "in_progress");
    let before = story_file(&project, "STO-01");
    let stdout = passes(&project, &REFUSE_PRINT);
    assert_status(&project, "TASK-02", "in_progress");
    assert_eq!(story_file(&project, "STO-01"), before);
    assert!(!stdout.contains("Aceite de"), "{stdout}");
    assert!(!stdout.contains(DEPENDENTS), "{stdout}");
}

#[test]
fn ct15_repeated_refusal_voids_once() {
    let project = accepted_story();
    let path = "vostok/work/tasks/SPEC-001/TASK-02/estado.yml";
    let before = state(&project, "TASK-02");
    passes(&project, &REFUSE_PRINT);
    fs::write(project.root().join(path), before).unwrap();
    passes(&project, &REFUSE_PRINT);
    assert_status(&project, "TASK-02", "in_progress");
    let content = story_file(&project, "STO-01");
    assert_eq!(content.matches("result: voided").count(), 1, "{content}");
}

#[test]
fn ct15_failed_void_changes_nothing() {
    let project = accepted_story();
    let blocker = "vostok/work/tasks/SPEC-001/historias/STO-01.yml.aval.tmp";
    let blocker = project.root().join(blocker);
    fs::create_dir(&blocker).unwrap();
    refused(&project, &REFUSE_PRINT, "nada foi gravado");
    fs::remove_dir(&blocker).unwrap();
    passes(&project, &REFUSE_PRINT);
}

#[test]
fn cb18_missing_story_file_stops_the_reopening() {
    let project = accepted_story();
    remove_story(&project, "STO-02");
    refused(&project, &REFUSE_PRINT, "arquivo de história ausente:");
}

#[test]
fn rnf03_task_without_story_does_not_read_the_stories() {
    let project = ready_story();
    set_state(&project, "TASK-02", "story", "");
    write_story(&project, "STO-02", "x");
    let stdout = passes(&project, &REFUSE_PRINT);
    assert_status(&project, "TASK-02", "in_progress");
    assert!(!stdout.contains("STO-"), "{stdout}");
}

fn reject<'a>(reason: [&'a str; 2], tasks: &'a str) -> Vec<&'a str> {
    let [option, words] = reason;
    let target = ["story", "reject", "SPEC-001", "STO-01"];
    [&target[..], &[option, words, "--tasks", tasks]].concat()
}

#[track_caller]
fn replace_in(project: &Project, path: &str, from: &str, to: &str) {
    let path = project.root().join(path);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{from}\n{text}");
    fs::write(path, text.replace(from, to)).unwrap();
}

#[test]
fn ct14_reject_reopens_the_tasks() {
    let project = accepted_story();
    set_statuses(&project, &["TASK-03"], "in_progress");
    spec_status(&project, "implemented");
    git_init(&project);
    let commit = head(&project);
    let version = story_version(&project, "STO-01");
    let first = story_file(&project, "STO-01");
    let expected = format!(
        "Recusa gravada: SPEC-001/STO-01 (Exportar), origem chat.\n\
         TASK-01 reaberta: 'done' passou a 'in_progress'.\n\
         TASK-02 reaberta: 'done' passou a 'in_progress'.\n\
         SPEC-001 voltou de 'implemented' a 'planned'.\n\
         {VOIDED}\n{DEPENDENTS}STO-02 (em execução); {KEPT}\n\
         Próximo: vostok spec next SPEC-001\n"
    );
    assert_eq!(passes(&project, &reject(REASON, BOTH)), expected);
    let row = "| reabertura | in_progress | STO-01 recusada: falta o total |";
    for task in ["TASK-01", "TASK-02"] {
        assert!(record(&project, task).contains(row), "{task}");
    }
    let last = last_decision(&project, "STO-01");
    assert!(last.starts_with("rejected\n    at: "), "{last}");
    let end = format!("\n    version: {version}\n    origin: chat\n    words: \"falta o total\"\n    tasks: [TASK-01, TASK-02]\n");
    assert!(last.ends_with(&end), "{last}");
    assert_eq!(without_last(&project, "STO-01"), first);
    assert_eq!(head(&project), commit);
}

#[test]
fn ct14_ready_story_is_rejected() {
    let project = ready_story();
    let stdout = passes(&project, &reject(["--motivo", "-x"], "TASK-02,TASK-02"));
    assert!(!stdout.contains("Aceite de"), "{stdout}");
    assert_status(&project, "TASK-01", "done");
    assert_status(&project, "TASK-02", "in_progress");
    let last = last_decision(&project, "STO-01");
    let end = "words: \"-x\"\n    tasks: [TASK-02]\n";
    assert!(last.ends_with(end), "{last}");
    let shown = passes(&project, &["story", "show", "SPEC-001", "STO-01"]);
    in_order(&shown, &["Estado: em correção", "Motivo da recusa: -x"]);
}

#[test]
fn ct14_tasks_reopened_together_are_not_dependents() {
    let project = ready_story();
    for task in ["TASK-02", "TASK-03"] {
        set_state(&project, task, "depends_on", "[TASK-01]");
    }
    set_statuses(&project, &["TASK-03"], "in_progress");
    let stdout = passes(&project, &reject(REASON, BOTH));
    let line = "Dependentes já começadas, sem mudança: TASK-03 (in_progress).";
    assert!(stdout.lines().any(|own| own == line), "{stdout}");
}

#[test]
fn ct14_failed_rejection_changes_nothing() {
    let project = accepted_story();
    spec_status(&project, "implemented");
    let targets = [
        format!("{TASKS}/historias/STO-01.yml"),
        SPEC.to_string(),
        format!("{TASKS}/TASK-01/registro.md"),
        format!("{TASKS}/TASK-01/estado.yml"),
        format!("{TASKS}/TASK-02/estado.yml"),
    ];
    for target in targets {
        let blocker = project.root().join(format!("{target}.aval.tmp"));
        fs::create_dir(&blocker).unwrap();
        refused(&project, &reject(REASON, BOTH), "nada foi gravado");
        fs::remove_dir(&blocker).unwrap();
    }
    passes(&project, &reject(REASON, BOTH));
}

#[test]
fn ct14_ended_aval_is_valid_again() {
    let project = ready_story();
    conduct_grant(&project, "SPEC-001", "implemented");
    spec_status(&project, "implemented");
    let ended = "revogado: 2026-01-01T00:00:00Z";
    replace_in(&project, SPEC, "revogado: null", ended);
    let reason = "revogado_motivo: \"fim no ate: a SPEC-001 chegou a implemented\"";
    replace_in(&project, SPEC, "revogado_motivo: null", reason);
    passes(&project, &reject(REASON, BOTH));
    assert_spec(&project, "planned");
    let text = spec_text(&project);
    assert!(text.contains("revogado: null"), "{text}");
}

#[test]
fn cb13_tasks_that_cannot_reopen_are_listed() {
    let project = ready_story();
    set_statuses(&project, &["TASK-02"], "cancelled");
    set_state(&project, "TASK-04", "story", "");
    let tasks = "TASK-01,TASK-03,TASK-02,TASK-04,TASK-09";
    let message = "a recusa da STO-01 não pode reabrir: TASK-03 (de STO-02), TASK-02 (cancelada), TASK-04 (sem história), TASK-09 (não existe); indique tarefas concluídas da STO-01: TASK-01; nada foi gravado";
    refused(&project, &reject(REASON, tasks), message);
}

#[test]
fn cb13_open_story_is_not_rejected() {
    let project = ready_story();
    set_statuses(&project, &["TASK-01"], "in_progress");
    let message = "a SPEC-001/STO-01 está em execução; só história pronta ou aceita é recusada; nada foi gravado";
    refused(&project, &reject(REASON, "TASK-02"), message);
}

#[test]
fn ct14_reject_needs_reason_and_tasks() {
    let project = ready_story();
    let reason =
        "a recusa precisa do motivo em --reason \"<palavras do usuário>\"; nada foi gravado";
    refused(&project, &reject(["--reason", " "], BOTH), reason);
    let tasks = "a recusa precisa das tarefas a reabrir em --tasks; nada foi gravado";
    refused(&project, &reject(REASON, ""), tasks);
    let all = reject(REASON, BOTH);
    let without_reason = [&all[..4], &all[6..]].concat();
    for args in [&all[..6], &without_reason[..]] {
        assert_eq!(run(&project, args).0, 2, "{args:?}");
    }
}

#[test]
fn cb16_archived_story_is_not_rejected() {
    let project = ready_story();
    archive_spec(&project);
    let message = "a SPEC-001 está arquivada; a história só pode ser lida; nada foi gravado";
    refused(&project, &reject(REASON, BOTH), message);
}

#[test]
fn rn11_decisions_are_kept_in_order() {
    let project = ready_story();
    assert_eq!(accept_story(&project, "STO-01").0, 0);
    let first = story_file(&project, "STO-01");
    passes(&project, &reject(REASON, BOTH));
    set_statuses(&project, &["TASK-01", "TASK-02"], "done");
    assert_eq!(accept_story(&project, "STO-01").0, 0);
    let shown = passes(&project, &["story", "show", "SPEC-001", "STO-01", "--json"]);
    let shown: serde_json::Value = serde_json::from_str(&shown).unwrap();
    let decisions = shown["decisoes"].as_array().unwrap().iter();
    let results: Vec<&str> = decisions
        .map(|decision| decision["resultado"].as_str().unwrap())
        .collect();
    assert_eq!(results, ["accepted", "rejected", "accepted"]);
    assert!(story_file(&project, "STO-01").starts_with(&first));
}

#[test]
fn cb26_second_decision_is_refused() {
    let project = ready_story();
    let version = story_version(&project, "STO-01");
    passes(&project, &reject(REASON, "TASK-01"));
    let mut args = vec!["story", "accept", "SPEC-001", "STO-01"];
    args.extend(["--version", &version, "--pedido", "ok"]);
    refused(&project, &args, "- TASK-01 (in_progress): tarefa aberta\n");
}

#[test]
fn cb26_busy_lock_refuses_before_reading() {
    let project = accepted_story();
    let lock = project.root().join("vostok/.state/autonomy/aval.lock");
    fs::create_dir_all(lock.parent().unwrap()).unwrap();
    fs::write(&lock, "").unwrap();
    let mut accept = vec!["story", "accept", "SPEC-001", "STO-01"];
    accept.extend(["--version", "000000000000", "--pedido", "ok"]);
    let message = "outro comando grava um aval agora; nada foi gravado";
    refused(&project, &accept, message);
    refused(&project, &reject(REASON, BOTH), message);
}
