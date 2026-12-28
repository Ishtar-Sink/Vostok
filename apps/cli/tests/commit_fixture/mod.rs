//! Cena e auxiliares dos testes do commit pelo `vostok conduct run` (SPEC-112, TASK-03).

#![allow(dead_code)]

use std::fs;
use std::process::Command;

use crate::aval::{self, conduct};
use crate::common::advancing::{
    add_ready, change_file, criteria, ok, project_for, state_with, verification, write_task_folder,
    Links, BASE, RECORD,
};
use crate::common::detail_fixture::{task_file, write_file};
use crate::common::Project;

/// Data do commit inicial, anterior a qualquer conclusão para o `--since` não o contar.
const OLD_DATE: &str = "2020-01-01T00:00:00Z";
const AUTONOMY: &str = "vostok/config/autonomy.yml";
pub const HOOK: &str = "#!/bin/sh\nif git diff --cached --name-only | grep -qx b.txt && [ ! -f liberar ]; then echo hook recusou >&2; exit 1; fi\n";

pub fn on_wave(wave: u32) -> Links<'static> {
    Links {
        wave: Some(wave),
        depends_on: &[],
        closes_after: &[],
    }
}

pub fn git_dated(project: &Project, date: &str, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(project.root())
        .args(args)
        .env("GIT_COMMITTER_DATE", date)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

pub fn git(project: &Project, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(project.root())
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// Repositório com a identidade dos commits dos filhos e o commit inicial no passado.
pub fn repository(project: &Project) {
    aval::git_init(project);
    for (key, value) in [
        ("user.name", "t"),
        ("user.email", "t@t"),
        ("commit.gpgsign", "false"),
    ] {
        git(project, &["config", key, value]);
    }
    let date = format!("--date={OLD_DATE}");
    git_dated(
        project,
        OLD_DATE,
        &["commit", "-q", "--amend", "--no-edit", &date],
    );
}

pub fn change(project: &Project, id: &str) {
    write_file(project, &change_file(id), "dois\n");
}

/// Tarefas da onda 1 prontas para finalizar, cada uma com o seu arquivo mudado.
pub fn scene(ids: &[&str]) -> Project {
    let project = project_for("[]");
    for file in ["a.txt", "b.txt", "c.txt", "d.txt"] {
        write_file(&project, file, "um\n");
    }
    repository(&project);
    for id in ids {
        add_ready(&project, id, &on_wave(1), &BASE);
    }
    for id in ids {
        change(&project, id);
    }
    ok(&project, &["commit", "check"]);
    project
}

/// Tarefa aberta da SPEC-002 com o baseline de agora; depois dele, muda `file`.
pub fn foreign_task(project: &Project, file: &str) {
    foreign_baseline(project, file);
    write_file(project, file, "tres\n");
}

/// Tarefa aberta da SPEC-002 com `file` em Mudar e o baseline de agora.
pub fn foreign_baseline(project: &Project, file: &str) {
    aval::write_spec(project, "SPEC-002", "planned");
    let state = state_with("TASK-01", "in_progress", &on_wave(1)).replace("SPEC-001", "SPEC-002");
    open_folder(project, "SPEC-002/TASK-01", &state, file);
    ok(project, &["task", "baseline", "SPEC-002", "TASK-01"]);
}

/// Tarefa avulsa aberta, com o baseline de agora; depois dele, muda `file`.
pub fn foreign_quick(project: &Project, file: &str) {
    let state = state_with("QT-001", "in_progress", &on_wave(1)).replace("spec: SPEC-001\n", "");
    open_folder(project, "QT-001", &state, file);
    ok(project, &["task", "baseline", "QT-001"]);
    write_file(project, file, "tres\n");
}

fn open_folder(project: &Project, folder: &str, state: &str, file: &str) {
    let changes = format!("### Mudar\n\n- `{file}` (alterar): muda.\n");
    for (name, text) in [
        ("estado.yml", state),
        ("execucao.md", &changes),
        ("verificacao.md", &verification(BASE.command, BASE.echo)),
        ("criterios.md", &criteria(BASE.proofs)),
        ("executivo.md", "Texto executivo.\n"),
        ("tecnico.md", "Texto técnico.\n"),
        ("registro.md", RECORD),
    ] {
        write_file(project, &format!("vostok/work/tasks/{folder}/{name}"), text);
    }
}

/// Sem a TASK-04 na onda 2, a onda 1 é a última da spec.
pub fn next_wave(project: &Project) {
    let state = state_with("TASK-04", "approved", &on_wave(2));
    write_task_folder(project, "TASK-04", &state, &BASE);
}

pub fn message(project: &Project, id: &str, text: &str) {
    project
        .vostok()
        .args(["task", "commit", "message", "SPEC-001", id])
        .write_stdin(text)
        .assert()
        .success();
}

#[track_caller]
pub fn run(project: &Project, target: &str, expected: i32) -> String {
    let (code, stdout, stderr) = conduct(project, &["run", target]);
    assert_eq!(code, expected, "{target}\n{stdout}\n{stderr}");
    stdout
}

/// Títulos dos commits depois do inicial, do mais antigo ao mais novo.
pub fn commits(project: &Project) -> Vec<String> {
    git(project, &["log", "--reverse", "--format=%s"])
        .lines()
        .skip(1)
        .map(str::to_string)
        .collect()
}

pub fn decisions(project: &Project) -> Vec<String> {
    let path = project.harness().join("work/decisoes/SPEC-001.md");
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("| #"))
        .map(str::to_string)
        .collect()
}

pub fn commit_rows(project: &Project) -> Vec<String> {
    let mut rows = decisions(project);
    rows.retain(|row| row.contains("| approve-commit |"));
    rows
}

pub fn status(project: &Project, id: &str) -> String {
    let state = task_file(project, id, "estado.yml");
    let line = state.lines().find_map(|line| line.strip_prefix("status: "));
    line.unwrap_or_default().to_string()
}

#[track_caller]
pub fn field<'a>(stdout: &'a str, prefix: &str) -> &'a str {
    stdout
        .lines()
        .find_map(|line| line.strip_prefix(prefix))
        .unwrap_or_else(|| panic!("sem {prefix:?} em:\n{stdout}"))
}

#[track_caller]
pub fn assert_field(stdout: &str, prefix: &str, expected: &str) {
    let text = field(stdout, prefix);
    assert!(text.contains(expected), "falta {expected:?} em {text:?}");
}

#[track_caller]
pub fn assert_line(stdout: &str, expected: &str) {
    let found = stdout.lines().any(|line| line == expected);
    assert!(found, "falta a linha {expected:?} em:\n{stdout}");
}

pub fn edit(project: &Project, relative: &str, from: &str, to: &str) {
    let text = fs::read_to_string(project.root().join(relative)).unwrap();
    assert!(text.contains(from), "sem {from:?} em {relative}");
    write_file(project, relative, &text.replacen(from, to, 1));
}

pub fn edit_autonomy(project: &Project, from: &str, to: &str) {
    edit(project, AUTONOMY, from, to);
}

#[cfg(unix)]
pub fn refuse_b_until_released(project: &Project) {
    pre_commit(project, HOOK);
}

#[cfg(unix)]
pub fn pre_commit(project: &Project, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    let hook = ".git/hooks/pre-commit";
    write_file(project, hook, script);
    let path = project.root().join(hook);
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}
