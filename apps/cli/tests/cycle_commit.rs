//! `vostok task commit propose` e `apply`: os commits calculados pelas tarefas concluídas e a versão
//! conferida na aplicação (SPEC-111, RF-10, RF-18 e RF-19).

mod aval;
mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

use aval::{conduct_grant, set_task_status, spec_grant, version_of, write_spec, write_task};
use common::detail_fixture::write_file;
use common::Project;

const BASE_DATE: &str = "2026-01-01T00:00:00Z";
const DONE_DATE: &str = "2026-01-02T00:00:00Z";
const LATER_DATE: &str = "2026-01-03T00:00:00Z";
const PROPOSE: [&str; 4] = ["task", "commit", "propose", "SPEC-001"];
const APPLY: [&str; 4] = ["task", "commit", "apply", "SPEC-001"];
const MESSAGE: &str = "feat: muda\n";
const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "T"),
    ("GIT_AUTHOR_EMAIL", "t@t"),
    ("GIT_COMMITTER_NAME", "T"),
    ("GIT_COMMITTER_EMAIL", "t@t"),
];
const OTHER_FILES: &str = "verificacao.md criterios.md executivo.md tecnico.md";
const RECORD_HEAD: &str =
    "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n";

fn git(project: &Project, date: &str, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(project.root())
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .envs(IDENTITY)
        .env("GIT_AUTHOR_DATE", date)
        .env("GIT_COMMITTER_DATE", date)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

fn vostok(project: &Project, args: &[&str], message: &str) -> (i32, String, String) {
    let output = project
        .vostok()
        .args(args)
        .envs(IDENTITY)
        .write_stdin(message)
        .output()
        .unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn task_dir(project: &Project, task: &str) -> PathBuf {
    project.harness().join("work/tasks/SPEC-001").join(task)
}

fn mudar(files: &[&str]) -> String {
    let items: String = files
        .iter()
        .map(|file| format!("- `{file}` (alterar): x\n"))
        .collect();
    format!("### Mudar\n\n{items}\n### Passos\n\n1. Faça.\n")
}

fn put_changes(project: &Project, task: &str, files: &[&str]) {
    let files: Vec<Value> = files.iter().map(|path| json!({ "path": path })).collect();
    let changes = json!({ "base": "abc", "reason": null, "files": files });
    let path = task_dir(project, task).join("mudancas.json");
    fs::write(path, changes.to_string()).unwrap();
}

fn add_state(project: &Project, task: &str, line: &str) {
    let path = task_dir(project, task).join("estado.yml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(path, format!("{text}{line}\n")).unwrap();
}

fn done_task(project: &Project, task: &str, wave: u32, files: &[&str]) {
    write_task(project, "SPEC-001", task, "done", true);
    let dir = task_dir(project, task);
    let state = fs::read_to_string(dir.join("estado.yml")).unwrap();
    let state = state.replace("wave: 1", &format!("wave: {wave}"));
    fs::write(dir.join("estado.yml"), state).unwrap();
    fs::write(dir.join("execucao.md"), mudar(files)).unwrap();
    put_changes(project, task, files);
    for name in OTHER_FILES.split(' ') {
        fs::write(dir.join(name), "x\n").unwrap();
    }
    let row = format!("| 1 | {DONE_DATE} | conclusão | done | x |\n");
    fs::write(dir.join("registro.md"), format!("{RECORD_HEAD}{row}")).unwrap();
}

fn open_task(project: &Project, task: &str, files: &[&str]) {
    write_task(project, "SPEC-001", task, "in_progress", true);
    let head = git(project, LATER_DATE, &["rev-parse", "HEAD"]);
    add_state(project, task, &format!("baseline_commit: {head}"));
    fs::write(task_dir(project, task).join("execucao.md"), mudar(files)).unwrap();
}

fn base(names: &[&str]) -> Project {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    for name in names {
        write_file(&project, name, "um\n");
    }
    git(&project, BASE_DATE, &["init", "-q", "-b", "main"]);
    git(&project, BASE_DATE, &["add", "-A"]);
    git(&project, BASE_DATE, &["commit", "-qm", "base"]);
    project
}

fn check(project: &Project) {
    let (code, out, err) = vostok(project, &["commit", "check"], "");
    assert_eq!(code, 0, "{out}{err}");
}

fn scene() -> Project {
    let project = base(&["a.txt", "b.txt", "c.txt"]);
    for name in ["a.txt", "b.txt", "c.txt"] {
        write_file(&project, name, "dois\n");
    }
    done_task(&project, "TASK-01", 1, &["a.txt", "b.txt"]);
    done_task(&project, "TASK-02", 1, &["b.txt"]);
    done_task(&project, "TASK-03", 2, &["c.txt"]);
    check(&project);
    project
}

fn propose(project: &Project, extra: &[&str]) -> (i32, String, String) {
    vostok(project, &[&PROPOSE[..], extra].concat(), "")
}

fn propose_json(project: &Project, extra: &[&str]) -> (i32, Value) {
    let (code, out, err) = propose(project, &[extra, &["--json"]].concat());
    assert!(!err.contains("Erro:"), "{err}");
    let value: Value = serde_json::from_str(&out).expect("um JSON só no stdout");
    assert_eq!(value["codigo"], json!(code));
    (code, value)
}

fn apply(project: &Project, number: &str, version: &str, extra: &[&str]) -> (i32, String, String) {
    let options = ["--commit", number, "--versao", version];
    vostok(project, &[&APPLY[..], &options, extra].concat(), MESSAGE)
}

fn head(project: &Project) -> String {
    git(project, LATER_DATE, &["rev-parse", "HEAD"])
}

fn head_files(project: &Project) -> String {
    let args = ["show", "--name-only", "--format=", "HEAD"];
    git(project, LATER_DATE, &args)
}

fn proposed_version(project: &Project) -> String {
    version_of(&propose(project, &[]).1)
}

#[test]
fn propose_groups_tasks_by_common_file_and_asks_the_user() {
    let project = scene();
    let (code, out, err) = propose(&project, &[]);
    let version = version_of(&out);
    assert_eq!(version.len(), 12, "{out}");
    assert_eq!((code, err.as_str()), (4, ""), "{out}");
    let expected = format!(
        "Versão: {version}\nCommit 1: TASK-01, TASK-02\n- a.txt\n- b.txt\nCommit 2: TASK-03\n- c.txt\nParar: a proposta espera o ok do usuário\nPróximo: mostrar a proposta ao usuário e, com o ok, vostok task commit apply SPEC-001 --commit 1 --versao {version} < mensagem\n"
    );
    assert_eq!(out, expected);
}

#[test]
fn propose_json_has_the_same_data_and_the_process_code() {
    let project = scene();
    let (code, out, err) = propose(&project, &[]);
    let lines: Vec<&str> = out.lines().collect();
    let stop = lines[lines.len() - 2].strip_prefix("Parar: ");
    assert!(lines[lines.len() - 1].starts_with("Próximo: "), "{out}");
    assert_eq!(code, 4);
    assert!(!err.contains("Erro:"), "{err}");
    let (code, value) = propose_json(&project, &[]);
    assert_eq!(code, 4);
    assert_eq!(value["parar"], json!(stop.expect("Parar:")));
    assert_eq!(value["versao"].as_str().map(str::len), Some(12));
    let commits = json!([
        {"numero": 1, "tarefas": ["TASK-01", "TASK-02"], "arquivos": ["a.txt", "b.txt"]},
        {"numero": 2, "tarefas": ["TASK-03"], "arquivos": ["c.txt"]}
    ]);
    assert_eq!(value["commits"], commits);
    assert_eq!(value["tarefas"][0]["resultado"], json!("proposta"));
    assert_eq!(value["fora"], json!([]));
}

#[test]
fn selection_brings_the_task_that_shares_a_file() {
    let project = scene();
    let (code, value) = propose_json(&project, &["TASK-02"]);
    assert_eq!(code, 4);
    let commits =
        json!([{"numero": 1, "tarefas": ["TASK-01", "TASK-02"], "arquivos": ["a.txt", "b.txt"]}]);
    assert_eq!(value["commits"], commits);
    assert_eq!(value["fora"], json!(["c.txt: fora dos commits propostos"]));
    let (_, value) = propose_json(&project, &["--onda", "2"]);
    let commits = json!([{"numero": 1, "tarefas": ["TASK-03"], "arquivos": ["c.txt"]}]);
    assert_eq!(value["commits"], commits);
    let fora = json!([
        "a.txt: fora dos commits propostos",
        "b.txt: fora dos commits propostos"
    ]);
    assert_eq!(value["fora"], fora);
}

#[test]
fn propose_refuses_unknown_or_open_task_and_empty_wave() {
    let project = scene();
    write_task(&project, "SPEC-001", "TASK-04", "approved", true);
    let open = "a TASK-04 está em approved; só tarefa concluída entra na proposta";
    let unknown = "a tarefa TASK-09 não existe na SPEC-001";
    let empty = "a onda 7 não tem tarefa na SPEC-001";
    let cases: [(&[&str], &str); 3] = [
        (&["TASK-04"], open),
        (&["TASK-09"], unknown),
        (&["--onda", "7"], empty),
    ];
    for (extra, message) in cases {
        let (code, out, err) = propose(&project, extra);
        assert_eq!((code, out.as_str()), (1, ""), "{extra:?}");
        assert_eq!(err, format!("Erro: {message}; nada foi proposto\n"));
    }
    assert_eq!(propose(&project, &["TASK-01", "--onda", "1"]).0, 2);
}

#[test]
fn without_files_there_is_nothing_to_propose() {
    let project = base(&["a.txt"]);
    done_task(&project, "TASK-01", 1, &["a.txt"]);
    check(&project);
    let (code, out, err) = propose(&project, &[]);
    assert_eq!(code, 0, "{err}");
    let nothing = "Nada a propor na SPEC-001.\nPróximo: nenhum commit a fazer\n";
    assert_eq!(out, nothing);
    let (code, value) = propose_json(&project, &[]);
    assert_eq!(code, 0);
    assert_eq!(value["versao"], Value::Null);
    assert_eq!(value["commits"], json!([]));
}

#[test]
fn file_changed_by_an_open_task_blocks_its_commit() {
    let project = scene();
    open_task(&project, "TASK-04", &["b.txt"]);
    let (code, out, _) = propose(&project, &[]);
    assert_eq!(code, 4, "{out}");
    assert!(out.contains("Commit 1: TASK-03\n- c.txt\n"), "{out}");
    let blocked = "Bloqueado: TASK-01, TASK-02: b.txt também mudado pela TASK-04, ainda aberta\n";
    assert!(out.contains(blocked), "{out}");
    let (code, value) = propose_json(&project, &["TASK-01"]);
    assert_eq!(code, 3);
    assert_eq!(value["parar"], json!("os commits esperam a TASK-04"));
    let next = "concluir a TASK-04 e repetir vostok task commit propose SPEC-001 TASK-01";
    assert_eq!(value["proximo"], json!(next));
    let (_, value) = propose_json(&project, &["--onda", "1"]);
    let fora = json!([
        "TASK-04: a tarefa ainda está em in_progress",
        "c.txt: fora dos commits propostos"
    ]);
    assert_eq!(value["fora"], fora);
}

#[test]
fn left_out_files_have_a_reason_and_accepted_ones_enter() {
    let project = base(&["a.txt", "b.txt", "c.txt", "d.txt"]);
    for name in ["a.txt", "b.txt", "c.txt", "d.txt"] {
        write_file(&project, name, "dois\n");
    }
    git(&project, LATER_DATE, &["commit", "-qm", "d", "--", "d.txt"]);
    write_file(&project, "d.txt", "tres\n");
    done_task(&project, "TASK-01", 1, &["a.txt"]);
    put_changes(&project, "TASK-01", &["a.txt", "b.txt", "c.txt"]);
    add_state(&project, "TASK-01", "accepted_paths: [b.txt]");
    done_task(&project, "TASK-02", 1, &["d.txt"]);
    done_task(&project, "TASK-03", 2, &[]);
    fs::remove_file(task_dir(&project, "TASK-03").join("mudancas.json")).unwrap();
    check(&project);
    let (_, value) = propose_json(&project, &[]);
    let commits = json!([{"numero": 1, "tarefas": ["TASK-01"], "arquivos": ["a.txt", "b.txt"]}]);
    assert_eq!(value["commits"], commits);
    let fora = json!([
        "c.txt: mudado pela TASK-01 fora de \"Mudar\"",
        "d.txt: já teve commit depois da conclusão da TASK-02",
        "TASK-03: a tarefa não tem diff gravada na conclusão"
    ]);
    assert_eq!(value["fora"], fora);
}

#[test]
fn apply_makes_both_commits_with_the_same_version() {
    let project = scene();
    write_file(&project, "solto.txt", "x\n");
    let version = proposed_version(&project);
    let (code, out, err) = apply(&project, "1", &version, &[]);
    assert_eq!(code, 0, "{out}{err}");
    let hash = git(&project, LATER_DATE, &["log", "-1", "--format=%h"]);
    let expected = format!("Commit feito e liberado: {hash} feat: muda\nPróximo: vostok task commit apply SPEC-001 --commit 2 --versao {version} < mensagem\n");
    assert_eq!(out, expected);
    assert_eq!(head_files(&project), "a.txt\nb.txt");
    let (code, out, err) = apply(&project, "2", &version, &["--json"]);
    assert_eq!(code, 0, "{err}");
    let value: Value = serde_json::from_str(&out).expect("um JSON só no stdout");
    assert_eq!((&value["codigo"], &value["commit"]), (&json!(0), &json!(2)));
    assert_eq!(value["proximo"], json!("vostok commit check"));
    assert_eq!(head_files(&project), "c.txt");
    let (code, out, _) = vostok(&project, &["commit", "check"], "");
    assert_eq!((code, out.as_str()), (0, "Nenhum commit sem liberação.\n"));
}

#[test]
fn apply_takes_new_removed_and_pattern_named_files() {
    let project = base(&["velho.txt", "a1.txt"]);
    git(&project, LATER_DATE, &["rm", "-q", "velho.txt"]);
    write_file(&project, "novo.txt", "novo\n");
    write_file(&project, "a[1].txt", "colchete\n");
    write_file(&project, "a1.txt", "dois\n");
    let files = ["velho.txt", "novo.txt", "a[1].txt"];
    done_task(&project, "TASK-01", 1, &files);
    check(&project);
    let version = proposed_version(&project);
    let (code, out, err) = apply(&project, "1", &version, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(head_files(&project), "a[1].txt\nnovo.txt\nvelho.txt");
    let args = ["status", "--porcelain", "--", "a1.txt"];
    let status = git(&project, LATER_DATE, &args);
    assert_eq!(status, "M a1.txt");
}

fn assert_refused(project: &Project, run: (i32, String, String), message: &str, before: &str) {
    assert_eq!((run.0, run.1.as_str()), (1, ""), "{}", run.2);
    assert_eq!(run.2, format!("Erro: {message}; nada foi commitado\n"));
    assert_eq!(head(project), before);
}

#[test]
fn apply_refuses_a_stale_or_unknown_request() {
    let project = scene();
    let version = proposed_version(&project);
    let before = head(&project);
    let again = "rode vostok task commit propose SPEC-001";
    let wrong = format!("a versão outra não é a da proposta guardada; {again}");
    let run = apply(&project, "1", "outra", &[]);
    assert_refused(&project, run, &wrong, &before);
    let missing = format!("a proposta {version} não tem o commit 3");
    let run = apply(&project, "3", &version, &[]);
    assert_refused(&project, run, &missing, &before);
    let other = format!("as tarefas ou a onda pedidas não são as da proposta {version}");
    let run = apply(&project, "1", &version, &["--onda", "2"]);
    assert_refused(&project, run, &other, &before);
    write_file(&project, "c.txt", "tres\n");
    let stale = format!("os arquivos ou as tarefas mudaram desde a proposta {version}; {again}");
    let run = apply(&project, "1", &version, &[]);
    assert_refused(&project, run, &stale, &before);
}

#[test]
fn apply_refuses_the_same_commit_twice_and_a_missing_proposal() {
    let project = scene();
    let before = head(&project);
    let none = "não há proposta guardada da SPEC-001; rode vostok task commit propose SPEC-001";
    assert_refused(&project, apply(&project, "1", "abc", &[]), none, &before);
    let version = proposed_version(&project);
    assert_eq!(apply(&project, "1", &version, &[]).0, 0);
    let after = head(&project);
    let twice = format!("o commit 1 da proposta {version} já foi aplicado");
    let run = apply(&project, "1", &version, &[]);
    assert_refused(&project, run, &twice, &after);
}

#[test]
fn aval_that_covers_every_task_dispenses_the_question() {
    let project = scene();
    spec_grant(&project, "SPEC-001", "implemented");
    let (code, out, err) = propose(&project, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("Parar:"), "{out}");
    let last = out.lines().last().unwrap_or_default();
    let next = "Próximo: vostok task commit apply SPEC-001 --commit 1 --versao ";
    assert!(last.starts_with(next), "{out}");
}

#[test]
fn task_aval_covers_only_its_own_commit() {
    let project = scene();
    set_task_status(&project, "SPEC-001", "TASK-03", "approved");
    conduct_grant(&project, "SPEC-001/TASK-03", "done");
    set_task_status(&project, "SPEC-001", "TASK-03", "done");
    assert_eq!(propose(&project, &["TASK-03"]).0, 0);
    let version = proposed_version(&project);
    assert_eq!(propose(&project, &[]).0, 4);
    let before = head(&project);
    let (code, _, err) = apply(&project, "1", &version, &[]);
    assert_eq!(code, 1);
    let outside = "a TASK-01 está fora do aval ativo da TASK-03 (SPEC-001)";
    assert!(err.contains(outside), "{err}");
    assert_eq!(head(&project), before);
    let (code, out, err) = apply(&project, "1", &version, &["--pedido", "commite tudo"]);
    assert_eq!(code, 0, "{out}{err}");
    let record = fs::read_to_string(task_dir(&project, "TASK-01").join("registro.md")).unwrap();
    let row = "| pedido | liberado | task commit apply: commite tudo |";
    assert!(record.contains(row), "{record}");
}
