//! Testes do aviso de troca de sessão no `conduct run` e no `finalize archive`
//! (SPEC-112 RF-15 a RF-18, CT-14 a CT-17, CB-12 a CB-14 e CB-19).

mod aval;
mod commit_fixture;
mod common;
mod session_fixture;

use std::fs;

use common::detail_fixture::write_file;
use common::finalize_light::{passes, write_task};
use common::Project;
use serde_json::{json, Value};
use session_fixture::{call, pre_bash};

const BEFORE: &str = "2020-01-01T00:00:00Z";
const AFTER: &str = "2099-01-01T00:00:00Z";
const SPEC_FILE: &str = "work/specs/refined/SPEC-001-x.md";
const PHRASE: &str = "Continue a condução da SPEC-001 de onde parou.";
const PROJECT_PHRASE: &str = "Continue a condução do PRJ-001 de onde parou.";
const GENERIC_PHRASE: &str = "Continue o trabalho de onde parou.";
const UNMEASURED: &str = "tamanho não medido";
const HEAD: &str = "## Troca de sessão";
const PLAN: &str = "Plano da SPEC-001 aprovado.";
const WAVE_1: &str = "Onda 1 da SPEC-001 fechada.";
const PLANNED_SPEC: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";

fn spec(project: &Project, planned_at: &str) {
    let path = project.harness().join(SPEC_FILE);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = format!(
        "---\nid: SPEC-001\ntitle: \"X\"\nstatus: planned\nstatus_history: {planned_at} planned\n---\n\n# X\n"
    );
    fs::write(path, text).unwrap();
}

fn task(project: &Project, id: &str, wave: u32, status: &str) {
    aval::write_task(project, "SPEC-001", id, status, true);
    let path = project
        .harness()
        .join(format!("work/tasks/SPEC-001/{id}/estado.yml"));
    let text = fs::read_to_string(&path).unwrap();
    fs::write(path, text.replace("wave: 1", &format!("wave: {wave}"))).unwrap();
}

fn conclude(project: &Project, id: &str, at: &str) {
    aval::set_task_status(project, "SPEC-001", id, "done");
    let path = project
        .harness()
        .join(format!("work/tasks/SPEC-001/{id}/registro.md"));
    let text = format!(
        "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n| 1 | {at} | conclusão | done | x |\n"
    );
    fs::write(path, text).unwrap();
}

fn scene(planned_at: &str) -> Project {
    let project = Project::new();
    spec(&project, planned_at);
    task(&project, "TASK-01", 1, "approved");
    task(&project, "TASK-02", 2, "approved");
    aval::spec_grant(&project, "SPEC-001", "implemented");
    project
}

#[track_caller]
fn run(project: &Project, expected: i32, extra: &[&str]) -> String {
    let args = [&["run", "SPEC-001"][..], extra].concat();
    let (code, stdout, stderr) = aval::conduct(project, &args);
    assert_eq!(code, expected, "{stdout}\n{stderr}");
    stdout
}

fn block(headline: &str, size: &str, phrase: &str) -> String {
    format!(
        "{HEAD}\n{headline} Contexto: {size} (teto: 150 mil).\nPara continuar numa sessão nova, cole: \"{phrase}\"\n"
    )
}

#[track_caller]
fn assert_block(stdout: &str, expected: &str) {
    assert!(
        stdout.contains(expected),
        "falta {expected:?} em:\n{stdout}"
    );
}

#[track_caller]
fn assert_silent(stdout: &str) {
    assert!(!stdout.contains(HEAD), "{stdout}");
}

#[test]
fn ct14_plan_then_wave_warn_once_each() {
    let project = scene(AFTER);
    assert_block(&run(&project, 3, &[]), &block(PLAN, UNMEASURED, PHRASE));
    assert_silent(&run(&project, 3, &[]));
    conclude(&project, "TASK-01", AFTER);
    assert_block(&run(&project, 3, &[]), &block(WAVE_1, UNMEASURED, PHRASE));
    assert_silent(&run(&project, 3, &[]));
}

#[test]
fn ct14_measured_context_shows_the_size() {
    let project = scene(AFTER);
    fs::write(project.root().join("main.jsonl"), call(182_000)).unwrap();
    pre_bash(&project, "vostok conduct run SPEC-001", None);
    assert_block(
        &run(&project, 3, &[]),
        &block(PLAN, "182 mil tokens", PHRASE),
    );
}

#[test]
fn ct17_unreadable_transcript_warns_without_the_size() {
    let project = scene(AFTER);
    pre_bash(&project, "vostok conduct run SPEC-001", None);
    assert_block(&run(&project, 3, &[]), &block(PLAN, UNMEASURED, PHRASE));
}

#[test]
fn ct14_json_carries_the_switch() {
    let project = scene(AFTER);
    let first: Value = serde_json::from_str(&run(&project, 3, &["--json"])).unwrap();
    assert_eq!(
        first["troca_de_sessao"],
        json!({"ponto": "plano", "contexto": null, "teto": 150000, "frase": PHRASE})
    );
    let second: Value = serde_json::from_str(&run(&project, 3, &["--json"])).unwrap();
    assert_eq!(second["troca_de_sessao"], Value::Null);
}

#[test]
fn ct15_cb13_points_before_the_aval_are_silent() {
    let project = Project::new();
    spec(&project, BEFORE);
    task(&project, "TASK-01", 1, "approved");
    conclude(&project, "TASK-01", BEFORE);
    task(&project, "TASK-02", 2, "approved");
    aval::spec_grant(&project, "SPEC-001", "implemented");
    assert_silent(&run(&project, 3, &[]));
    conclude(&project, "TASK-02", AFTER);
    task(&project, "TASK-03", 3, "approved");
    let out = run(&project, 3, &[]);
    assert_block(
        &out,
        &block("Onda 2 da SPEC-001 fechada.", UNMEASURED, PHRASE),
    );
    assert!(!out.contains("Onda 1"), "{out}");
}

#[test]
fn cb14_two_points_in_one_call_warn_only_the_latest() {
    let project = scene(AFTER);
    conclude(&project, "TASK-01", AFTER);
    let out = run(&project, 3, &[]);
    assert_eq!(out.matches(HEAD).count(), 1, "{out}");
    assert_block(&out, &block(WAVE_1, UNMEASURED, PHRASE));
    assert!(!out.contains(PLAN), "{out}");
    assert_silent(&run(&project, 3, &[]));
}

#[test]
fn last_wave_warns_with_the_generic_phrase() {
    let project = Project::new();
    spec(&project, BEFORE);
    task(&project, "TASK-01", 1, "approved");
    aval::spec_grant(&project, "SPEC-001", "implemented");
    conclude(&project, "TASK-01", AFTER);
    let path = project.harness().join(SPEC_FILE);
    let text = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        text.replace("status: planned", "status: implemented"),
    )
    .unwrap();
    assert_block(
        &run(&project, 0, &[]),
        &block(WAVE_1, UNMEASURED, GENERIC_PHRASE),
    );
}

#[test]
fn project_aval_warns_with_the_project_phrase() {
    let project = Project::new();
    aval::clear_project(&project);
    aval::conduct_grant(&project, "PRJ-001", "implemented");
    let path = project
        .harness()
        .join("work/specs/refined/SPEC-002-filha-2.md");
    let text = fs::read_to_string(&path).unwrap();
    let history = format!("\nstatus_history: {AFTER} planned\nparent:");
    fs::write(&path, text.replacen("\nparent:", &history, 1)).unwrap();
    let (code, out, err) = aval::conduct(&project, &["run", "PRJ-001"]);
    assert_eq!(code, 3, "{out}\n{err}");
    assert_block(
        &out,
        &block("Plano da SPEC-002 aprovado.", UNMEASURED, PROJECT_PHRASE),
    );
}

#[test]
fn last_wave_without_message_warns_only_after_the_commit() {
    let project = commit_fixture::scene(&["TASK-01", "TASK-02"]);
    commit_fixture::message(&project, "TASK-01", "feat: a");
    aval::conduct_grant(&project, "SPEC-001", "implemented");
    assert_silent(&commit_fixture::run(&project, "SPEC-001", 3));
    commit_fixture::message(&project, "TASK-02", "feat: b");
    let out = commit_fixture::run(&project, "SPEC-001", 0);
    assert_eq!(out.matches(HEAD).count(), 1, "{out}");
    assert!(out.contains(WAVE_1), "{out}");
    assert_eq!(commit_fixture::commits(&project), ["feat: a", "feat: b"]);
    assert_silent(&commit_fixture::run(&project, "SPEC-001", 0));
}

#[test]
fn a_plan_approved_again_after_the_aval_warns() {
    let again = format!("{BEFORE} planned; {BEFORE} refined; {AFTER}");
    let project = scene(&again);
    assert_block(&run(&project, 3, &[]), &block(PLAN, UNMEASURED, PHRASE));
}

#[test]
fn a_wave_with_an_open_task_is_silent() {
    let project = Project::new();
    spec(&project, BEFORE);
    task(&project, "TASK-01", 1, "approved");
    task(&project, "TASK-02", 1, "approved");
    aval::spec_grant(&project, "SPEC-001", "implemented");
    conclude(&project, "TASK-01", AFTER);
    assert_silent(&run(&project, 3, &[]));
}

#[test]
fn a_new_aval_warns_the_reopened_wave_again() {
    let project = Project::new();
    spec(&project, BEFORE);
    task(&project, "TASK-01", 1, "approved");
    task(&project, "TASK-02", 2, "approved");
    aval::spec_grant(&project, "SPEC-001", "implemented");
    date_the_aval(&project, "2021-01-01T00:00:00Z");
    conclude(&project, "TASK-01", AFTER);
    assert_block(&run(&project, 3, &[]), &block(WAVE_1, UNMEASURED, PHRASE));
    aval::conduct(&project, &["revoke", "SPEC-001", "--motivo", "pare"]);
    aval::set_task_status(&project, "SPEC-001", "TASK-01", "approved");
    aval::spec_grant(&project, "SPEC-001", "implemented");
    conclude(&project, "TASK-01", AFTER);
    assert_block(&run(&project, 3, &[]), &block(WAVE_1, UNMEASURED, PHRASE));
}

/// Dois avais no mesmo segundo teriam a mesma data; o primeiro é levado ao passado.
fn date_the_aval(project: &Project, date: &str) {
    let path = project.harness().join(SPEC_FILE);
    let text = fs::read_to_string(&path).unwrap();
    let line = text
        .lines()
        .find(|line| line.trim_start().starts_with("data:"))
        .unwrap();
    let key = &line[..line.find("data:").unwrap()];
    let dated = text.replace(line, &format!("{key}data: \"{date}\""));
    fs::write(path, dated).unwrap();
}

fn plan_after_the_aval(project: &Project) {
    let history = format!("\nstatus_history: {AFTER} planned\nstatus: ");
    commit_fixture::edit(project, PLANNED_SPEC, "\nstatus: ", &history);
}

fn granted(ids: &[&str], messages: &[&str]) -> Project {
    let project = commit_fixture::scene(ids);
    for (id, text) in ids.iter().zip(messages) {
        commit_fixture::message(&project, id, text);
    }
    aval::conduct_grant(&project, "SPEC-001", "implemented");
    project
}

#[cfg(unix)]
#[test]
fn a_user_revoke_during_the_commit_is_silent() {
    let project = granted(&["TASK-01", "TASK-02"], &["feat: a", "feat: b"]);
    plan_after_the_aval(&project);
    let bin = env!("CARGO_BIN_EXE_vostok");
    let hook = format!(
        "#!/bin/sh\nif git diff --cached --name-only | grep -qx a.txt; then env -u GIT_DIR -u GIT_INDEX_FILE \"{bin}\" conduct revoke SPEC-001 --motivo pare >&2; fi\n"
    );
    commit_fixture::pre_commit(&project, &hook);
    let out = commit_fixture::run(&project, "SPEC-001", 4);
    assert_eq!(commit_fixture::commits(&project), ["feat: a"]);
    assert_silent(&out);
}

#[test]
fn a_revoke_after_the_recorded_end_is_silent() {
    let project = granted(&["TASK-01", "TASK-02"], &["feat: a"]);
    commit_fixture::run(&project, "SPEC-001", 3);
    plan_after_the_aval(&project);
    aval::conduct(&project, &["next", "SPEC-001"]);
    aval::conduct(&project, &["revoke", "SPEC-001", "--motivo", "pare"]);
    assert_silent(&commit_fixture::run(&project, "SPEC-001", 1));
}

#[test]
fn a_refused_call_is_silent() {
    let project = scene(AFTER);
    commit_fixture::edit_autonomy(&project, "max_decisions: 0", "max_decisions: 9");
    assert_silent(&run(&project, 1, &[]));
}

#[test]
fn a_wave_with_a_blocked_commit_is_silent() {
    let project = commit_fixture::scene(&["TASK-01"]);
    aval::conduct_grant(&project, "SPEC-001", "implemented");
    assert_silent(&commit_fixture::run(&project, "SPEC-001", 3));
    commit_fixture::next_wave(&project);
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-04/execucao.md",
        "### Mudar\n\n- `a.txt` (alterar): muda.\n",
    );
    aval::set_task_status(&project, "SPEC-001", "TASK-04", "in_progress");
    passes(&project, &["task", "baseline", "SPEC-001", "TASK-04"]);
    write_file(&project, "a.txt", "tres\n");
    commit_fixture::message(&project, "TASK-01", "feat: a");
    let (_, out, err) = aval::conduct(&project, &["run", "SPEC-001"]);
    assert!(commit_fixture::commits(&project).is_empty(), "{out}{err}");
    assert_silent(&out);
}

fn archive(project: &Project, extra_line: &str) -> String {
    let text = format!(
        "---\nid: SPEC-001\ntitle: Exemplo\nstatus: implemented\n{extra_line}---\n\n# Exemplo\n"
    );
    write_file(
        project,
        "vostok/work/specs/refined/SPEC-001-exemplo.md",
        &text,
    );
    write_task(project, "SPEC-001/TASK-01", "TASK-01", "done", "RF-01");
    for step in ["create", "build"] {
        passes(project, &["finalize", step, "SPEC-001"]);
    }
    passes(project, &["finalize", "archive", "SPEC-001"])
}

#[test]
fn ct16_archive_in_a_project_brings_the_project_phrase() {
    let project = Project::new();
    aval::clear_project(&project);
    aval::conduct_grant(&project, "PRJ-001", "implemented");
    let child = "work/specs/refined/SPEC-001-filha-1.md";
    fs::remove_file(project.harness().join(child)).unwrap();
    let out = archive(&project, "parent: PRJ-001\n");
    assert_block(
        &out,
        &block("SPEC-001 arquivada.", UNMEASURED, PROJECT_PHRASE),
    );
}

#[test]
fn ct16_archive_without_project_aval_brings_the_generic_phrase() {
    let project = Project::new();
    aval::new_project(&project, "Loja");
    let out = archive(&project, "parent: PRJ-001\n");
    assert_block(
        &out,
        &block("SPEC-001 arquivada.", UNMEASURED, GENERIC_PHRASE),
    );
}

#[test]
fn cb19_archive_without_project_has_no_phrase() {
    let project = Project::new();
    let out = archive(&project, "");
    assert_block(
        &out,
        &format!("{HEAD}\nSPEC-001 arquivada. Contexto: {UNMEASURED} (teto: 150 mil).\nO próximo trabalho pode começar numa sessão nova.\n"),
    );
    assert!(!out.contains("cole:"), "{out}");
}
