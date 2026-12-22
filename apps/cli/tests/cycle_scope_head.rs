//! Arquivos fora de "Mudar" com o HEAD que anda depois do início da tarefa (SPEC-128).

mod common;

use std::process::Command;

use common::detail_fixture::{run, set_status, task_file, write_file};
#[cfg(feature = "painel")]
use common::painel_http::{body_text, get_raw, start};
use common::Project;

const SPEC_FILE: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";
const SPEC_TEXT: &str = "---\nid: SPEC-001\nstatus: planned\ntype: feature\n---\n\n# Exemplo\n";
const VERIFY: &str = "### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\nNão se aplica.\n";
const CRITERIA: &str = "### Concluída quando\n\n- [x] Feito (RF-01).\n\n  > Como comprovar: ver.\n";
const RECORD: &str = "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n";
#[cfg(feature = "painel")]
const CHANGES: &str = "/api/tarefas/SPEC-001/TASK-01/mudancas";
const REFUSAL: &str = "1. arquivos: 1 fora de \"Mudar\", sem aceite -> vostok task accept-path SPEC-001 TASK-01 <CAMINHO> --motivo \"<palavras do usuário>\", ou o ajuste da tarefa\n   - b.txt\n";

fn git(project: &Project, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@t"])
        .args(args)
        .current_dir(project.root())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// TASK-01 em pasta pronta para o `finish`, com o "Mudar" só em `a.txt`.
fn write_task(project: &Project, base: &str) {
    let state = format!(
        "id: TASK-01\nspec: SPEC-001\nstatus: validating\ndepends_on: []\ncloses_after: []\ntests_result: passed\nregression_result: passed\nevidence_result: passed\nbaseline_commit: {base}\nbaseline_dirty: []\n"
    );
    let parts = [
        ("estado.yml", state.as_str()),
        ("execucao.md", "### Mudar\n\n- `a.txt` (alterar): muda.\n"),
        ("verificacao.md", VERIFY),
        ("criterios.md", CRITERIA),
        ("executivo.md", "Texto executivo.\n"),
        ("tecnico.md", "Texto técnico.\n"),
        ("registro.md", RECORD),
    ];
    for (name, text) in parts {
        write_file(
            project,
            &format!("vostok/work/tasks/SPEC-001/TASK-01/{name}"),
            text,
        );
    }
}

fn numbered(count: usize) -> Vec<String> {
    (1..=count).map(|n| format!("lote/f{n:03}.txt")).collect()
}

fn names(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

/// Commit base com `a.txt`, `b.txt` e `extra`, e a TASK-01 criada depois dele.
fn scene(extra: &[String]) -> Project {
    let project = Project::new();
    write_file(&project, SPEC_FILE, SPEC_TEXT);
    for name in ["a.txt", "b.txt"] {
        write_file(&project, name, "um\n");
    }
    for name in extra {
        write_file(&project, name, "um\n");
    }
    git(&project, &["init", "-q"]);
    git(&project, &["add", "-A"]);
    git(&project, &["commit", "-qm", "base"]);
    let base = git(&project, &["rev-parse", "HEAD"]);
    write_task(&project, &base);
    project
}

/// Commit de outra origem depois do início, sem levar a pasta `vostok/work/`.
fn commit_outside(project: &Project, changed: &[String], removed: &[String]) {
    for name in changed {
        write_file(project, name, "fora\n");
    }
    if !changed.is_empty() {
        let mut args = vec!["add", "--"];
        args.extend(changed.iter().map(String::as_str));
        git(project, &args);
    }
    if !removed.is_empty() {
        let mut args = vec!["rm", "-q", "--"];
        args.extend(removed.iter().map(String::as_str));
        git(project, &args);
    }
    git(project, &["commit", "-qm", "fora"]);
}

/// 50 arquivos commitados de fora depois do início e o `a.txt` da tarefa mudado.
fn moved_head() -> Project {
    let project = scene(&numbered(50));
    commit_outside(&project, &numbered(50), &[]);
    write_file(&project, "a.txt", "dois\n");
    project
}

fn check(project: &Project) -> (bool, String, String) {
    run(project, &["task", "check", "SPEC-001", "TASK-01"])
}

fn warnings(stderr: &str) -> Vec<String> {
    stderr
        .lines()
        .filter(|line| line.starts_with("Aviso: "))
        .map(str::to_string)
        .collect()
}

fn outside(path: &str) -> String {
    format!("Aviso: TASK-01 mudou um arquivo fora de \"Mudar\": {path}")
}

fn advance(project: &Project) -> (i32, String, String) {
    let output = project
        .vostok()
        .args(["task", "advance", "SPEC-001", "TASK-01"])
        .output()
        .unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[cfg(feature = "painel")]
fn route(project: &Project) -> serde_json::Value {
    let running = start(project.root());
    let response = get_raw(running.address, CHANGES, None);
    assert!(response.status().contains(" 200 "), "{}", response.status());
    serde_json::from_str(&body_text(&response)).unwrap()
}

#[cfg(feature = "painel")]
fn route_paths(value: &serde_json::Value) -> Vec<String> {
    value["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn check_ignores_files_committed_after_the_start() {
    let project = moved_head();
    let (ok, stdout, stderr) = check(&project);
    assert!(ok, "{stdout}{stderr}");
    assert!(warnings(&stderr).is_empty(), "{stderr}");
}

#[test]
fn advance_does_not_stop_on_files_committed_after_the_start() {
    let project = moved_head();
    set_status(&project, "TASK-01", "executed");
    let (code, stdout, stderr) = advance(&project);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert!(
        !stdout.contains("fora de \"Mudar\", sem aceite"),
        "{stdout}"
    );
    let state = task_file(&project, "TASK-01", "estado.yml");
    assert!(state.contains("status: done"), "{state}");
}

#[test]
fn check_ignores_files_removed_after_the_start() {
    let removed = names(&["c.txt", "d.txt", "e.txt"]);
    let project = scene(&removed);
    commit_outside(&project, &[], &removed);
    write_file(&project, "a.txt", "dois\n");
    let (ok, stdout, stderr) = check(&project);
    assert!(ok, "{stdout}{stderr}");
    assert!(warnings(&stderr).is_empty(), "{stderr}");
}

#[cfg(feature = "painel")]
#[test]
fn route_lists_only_the_task_file_after_the_head_moves() {
    let removed = names(&["c.txt", "d.txt", "e.txt"]);
    let mut extra = numbered(50);
    extra.extend(removed.iter().cloned());
    let project = scene(&extra);
    commit_outside(&project, &numbered(50), &removed);
    write_file(&project, "a.txt", "dois\n");
    assert_eq!(route_paths(&route(&project)), ["a.txt"]);
}

#[test]
fn advance_still_stops_on_an_uncommitted_file_outside_mudar() {
    let project = moved_head();
    write_file(&project, "b.txt", "dois\n");
    set_status(&project, "TASK-01", "executed");
    let (code, stdout, stderr) = advance(&project);
    assert_eq!(code, 4, "{stdout}\n{stderr}");
    assert!(
        stdout
            .lines()
            .any(|line| line == "Parar: arquivos: 1 fora de \"Mudar\", sem aceite"),
        "{stdout}"
    );
    let (ok, stdout, stderr) = run(&project, &["task", "finish", "SPEC-001", "TASK-01"]);
    assert!(!ok, "{stdout}{stderr}");
    assert!(stderr.contains(REFUSAL), "{stderr}");
}

#[test]
fn check_warns_a_file_committed_and_changed_again() {
    let project = scene(&names(&["c.txt"]));
    commit_outside(&project, &names(&["b.txt", "c.txt"]), &[]);
    write_file(&project, "b.txt", "de novo\n");
    write_file(&project, "novo.txt", "novo\n");
    write_file(&project, "a.txt", "dois\n");
    let (ok, stdout, stderr) = check(&project);
    assert!(ok, "{stdout}{stderr}");
    assert_eq!(warnings(&stderr), [outside("b.txt"), outside("novo.txt")]);
}

#[cfg(feature = "painel")]
#[test]
fn route_drops_a_task_file_committed_in_the_middle() {
    let project = scene(&[]);
    commit_outside(&project, &names(&["a.txt"]), &[]);
    let changes = route(&project);
    assert_eq!(changes["reason"], "sem_mudancas", "{changes}");
    assert_eq!(changes["files"], serde_json::json!([]), "{changes}");
}

#[cfg(unix)]
#[test]
fn accept_path_reads_the_paths_without_a_patch_per_file() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    const ACCEPT_LIMIT: Duration = Duration::from_secs(5);
    let project = scene(&numbered(500));
    commit_outside(&project, &numbered(500), &[]);
    write_file(&project, "a.txt", "dois\n");
    write_file(&project, "b.txt", "dois\n");
    let path = std::env::var_os("PATH").unwrap();
    let real_git = std::env::split_paths(&path)
        .map(|folder| folder.join("git"))
        .find(|candidate| candidate.is_file())
        .unwrap();
    let shim = tempfile::TempDir::new().unwrap();
    let log = shim.path().join("calls.log");
    let script = shim.path().join("git");
    let body = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
        log.display(),
        real_git.display()
    );
    std::fs::write(&script, body).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut folders = vec![shim.path().to_path_buf()];
    folders.extend(std::env::split_paths(&path));
    let started = Instant::now();
    let output = project
        .vostok()
        .env("PATH", std::env::join_paths(folders).unwrap())
        .args(["task", "accept-path", "SPEC-001", "TASK-01", "b.txt"])
        .args(["--motivo", "pode levar"])
        .output()
        .unwrap();
    let elapsed = started.elapsed();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{stdout}{stderr}");
    assert!(
        stdout.starts_with("Arquivo aceito em TASK-01: b.txt"),
        "{stdout}"
    );
    let state = task_file(&project, "TASK-01", "estado.yml");
    assert!(
        state.lines().any(|line| line == "accepted_paths: [b.txt]"),
        "{state}"
    );
    let calls = std::fs::read_to_string(&log).unwrap();
    assert!(
        calls
            .lines()
            .any(|line| line.contains("diff --name-status")),
        "{calls}"
    );
    let patches = calls
        .lines()
        .filter(|line| line.contains("diff --no-color"))
        .count();
    assert_eq!(patches, 0, "{calls}");
    assert!(elapsed < ACCEPT_LIMIT, "{elapsed:?}");
}
