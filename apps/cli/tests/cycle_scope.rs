//! Arquivos mudados fora de "Mudar": aviso no `check`, recusa no `finish` e aceite (SPEC-111).

mod aval;
mod common;

use std::process::Command;

use aval::{conduct_grant, snapshot};
use common::detail_fixture::{run, set_config, set_state, task_file, write_file};
use common::Project;

const SPEC_FILE: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";
const SPEC_TEXT: &str = "---\nid: SPEC-001\nstatus: planned\ntype: feature\n---\n\n# Exemplo\n";
const NO_GIT_BASE: &str = "0123456789abcdef0123456789abcdef01234567";
const VERIFY: &str = "### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\nNão se aplica.\n";
const CRITERIA: &str = "### Concluída quando\n\n- [x] Feito (RF-01).\n\n  > Como comprovar: ver.\n";
const RECORD: &str = "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n";
const REFUSAL: &str = "1. arquivos: 1 fora de \"Mudar\", sem aceite -> vostok task accept-path SPEC-001 TASK-01 <CAMINHO> --motivo \"<palavras do usuário>\", ou o ajuste da tarefa\n   - b.txt\n";
const SKIPPED_NO_BASE: &str = "Aviso: a conferência de arquivos fora de \"Mudar\" não foi feita em TASK-01: a tarefa não tem commit base gravado ou o projeto não usa git";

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

/// Tarefa em pasta pronta para o `finish`, como a `finishable_task` de `tests/review.rs`.
fn write_task(project: &Project, id: &str, base: &str, changes: &str) {
    let state = format!(
        "id: {id}\nspec: SPEC-001\nstatus: validating\ndepends_on: []\ncloses_after: []\ntests_result: passed\nregression_result: passed\nevidence_result: passed\nbaseline_commit: {base}\nbaseline_dirty: []\n"
    );
    let execution = format!("### Mudar\n\n- `{changes}` (alterar): muda.\n");
    let parts = [
        ("estado.yml", state.as_str()),
        ("execucao.md", execution.as_str()),
        ("verificacao.md", VERIFY),
        ("criterios.md", CRITERIA),
        ("executivo.md", "Texto executivo.\n"),
        ("tecnico.md", "Texto técnico.\n"),
        ("registro.md", RECORD),
    ];
    for (name, text) in parts {
        write_file(
            project,
            &format!("vostok/work/tasks/SPEC-001/{id}/{name}"),
            text,
        );
    }
}

fn base_files(project: &Project) {
    write_file(project, SPEC_FILE, SPEC_TEXT);
    for name in ["a.txt", "b.txt", "c.txt", "d.txt"] {
        write_file(project, name, "um\n");
    }
}

/// SPEC-001 com a TASK-01 e a TASK-02, cujo "Mudar" é `changes`, criadas depois do commit base.
fn scene_with(changes: [&str; 2]) -> Project {
    let project = Project::new();
    base_files(&project);
    git(&project, &["init", "-q"]);
    git(&project, &["add", "-A"]);
    git(&project, &["commit", "-qm", "base"]);
    let base = git(&project, &["rev-parse", "HEAD"]);
    write_task(&project, "TASK-01", &base, changes[0]);
    write_task(&project, "TASK-02", &base, changes[1]);
    project
}

fn scene() -> Project {
    scene_with(["a.txt", "c.txt"])
}

/// A cena com `a.txt` (de "Mudar") e `b.txt` (fora dele) mudados.
fn scene_with_outside_path() -> Project {
    let project = scene();
    write_file(&project, "a.txt", "dois\n");
    write_file(&project, "b.txt", "dois\n");
    project
}

fn accept(project: &Project, task: &str, path: &str, motivo: &str) -> (bool, String, String) {
    let args = [
        "task",
        "accept-path",
        "SPEC-001",
        task,
        path,
        "--motivo",
        motivo,
    ];
    run(project, &args)
}

fn check(project: &Project, task: &str) -> (bool, String, String) {
    run(project, &["task", "check", "SPEC-001", task])
}

fn finish(project: &Project) -> (bool, String, String) {
    run(project, &["task", "finish", "SPEC-001", "TASK-01"])
}

fn warnings(stderr: &str) -> Vec<String> {
    stderr
        .lines()
        .filter(|line| line.starts_with("Aviso: "))
        .map(str::to_string)
        .collect()
}

fn outside(task: &str, path: &str) -> String {
    format!("Aviso: {task} mudou um arquivo fora de \"Mudar\": {path}")
}

fn has_line(text: &str, line: &str) -> bool {
    text.lines().any(|current| current == line)
}

#[test]
fn check_warns_each_outside_path_and_passes() {
    let project = scene_with_outside_path();
    write_file(&project, "novo.txt", "novo\n");
    let (ok, stdout, stderr) = check(&project, "TASK-01");
    assert!(ok, "{stdout}{stderr}");
    assert_eq!(
        warnings(&stderr),
        [outside("TASK-01", "b.txt"), outside("TASK-01", "novo.txt")]
    );
    assert_eq!(
        stdout.lines().last(),
        Some("Próximo: vostok task evidence SPEC-001 TASK-01 --antecipada")
    );
}

#[test]
fn check_warns_even_when_the_verification_fails() {
    let project = scene_with_outside_path();
    let failing = VERIFY.replace("```bash\ntrue\n```", "```bash\nfalse\n```");
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-01/verificacao.md",
        &failing,
    );
    let (ok, stdout, stderr) = check(&project, "TASK-01");
    assert!(!ok, "{stdout}{stderr}");
    assert_eq!(warnings(&stderr), [outside("TASK-01", "b.txt")]);
    assert_eq!(
        stderr.lines().last(),
        Some("Erro: a verificação de TASK-01 falhou; corrija e rode de novo")
    );
}

#[test]
fn finish_refuses_outside_path_without_accept() {
    let project = scene_with_outside_path();
    let before = snapshot(&project);
    let (ok, stdout, stderr) = finish(&project);
    assert!(!ok, "{stdout}{stderr}");
    assert!(stderr.contains(REFUSAL), "{stderr}");
    assert!(!stderr.contains("   - a.txt"), "{stderr}");
    assert!(warnings(&stderr).is_empty(), "{stderr}");
    assert_eq!(snapshot(&project), before);
}

#[test]
fn accepted_path_lets_finish_pass_and_keeps_the_reason() {
    let project = scene_with_outside_path();
    let (ok, stdout, stderr) = accept(&project, "TASK-01", "./b.txt", "pode levar o b");
    assert!(ok, "{stderr}");
    assert_eq!(
        stdout,
        "Arquivo aceito em TASK-01: b.txt\nPróximo: repetir vostok task check SPEC-001 TASK-01 ou vostok task finish SPEC-001 TASK-01\n"
    );
    let state = task_file(&project, "TASK-01", "estado.yml");
    assert!(has_line(&state, "accepted_paths: [b.txt]"), "{state}");
    let record = task_file(&project, "TASK-01", "registro.md");
    assert!(
        record.contains("| aceite de arquivo | aceito | b.txt: pode levar o b |"),
        "{record}"
    );
    let (ok, stdout, stderr) = check(&project, "TASK-01");
    assert!(ok, "{stdout}{stderr}");
    assert!(warnings(&stderr).is_empty(), "{stderr}");
    let (ok, stdout, stderr) = finish(&project);
    assert!(ok, "{stdout}{stderr}");
    assert!(
        has_line(&stdout, "Tarefa TASK-01 concluída: status 'done'."),
        "{stdout}"
    );
}

#[test]
fn second_accepted_path_is_added_to_the_list() {
    let project = scene_with_outside_path();
    write_file(&project, "d.txt", "dois\n");
    for path in ["b.txt", "d.txt"] {
        let (ok, _, stderr) = accept(&project, "TASK-01", path, "pode levar");
        assert!(ok, "{stderr}");
    }
    let state = task_file(&project, "TASK-01", "estado.yml");
    assert!(
        has_line(&state, "accepted_paths: [b.txt, d.txt]"),
        "{state}"
    );
}

#[test]
fn check_ignores_previous_changes_and_paths_of_other_tasks() {
    let project = scene();
    write_file(&project, "b.txt", "dois\n");
    write_file(&project, "c.txt", "dois\n");
    let hash = vostok::support::sha256_hex(b"dois\n");
    set_state(
        &project,
        "TASK-01",
        "baseline_dirty",
        &format!("[b.txt={hash}]"),
    );
    let (ok, stdout, stderr) = check(&project, "TASK-01");
    assert!(ok, "{stdout}{stderr}");
    assert!(warnings(&stderr).is_empty(), "{stderr}");
    write_file(&project, "b.txt", "tres\n");
    let (ok, stdout, stderr) = check(&project, "TASK-01");
    assert!(ok, "{stdout}{stderr}");
    assert_eq!(warnings(&stderr), [outside("TASK-01", "b.txt")]);
}

#[test]
fn folder_in_mudar_covers_the_files_inside_it() {
    let project = scene_with(["src", "lib/"]);
    write_file(&project, "src/novo.rs", "fn a() {}\n");
    write_file(&project, "lib/novo.rs", "fn b() {}\n");
    write_file(&project, "src2.rs", "fn c() {}\n");
    let (ok, stdout, stderr) = check(&project, "TASK-01");
    assert!(ok, "{stdout}{stderr}");
    assert_eq!(warnings(&stderr), [outside("TASK-01", "src2.rs")]);
}

#[test]
fn persisted_evidence_is_not_outside_mudar() {
    let project = scene();
    set_config(&project, "persist_dir", "docs/evidencias/<SPEC>/<TASK>");
    write_file(&project, "docs/evidencias/SPEC-001/TASK-01/a.txt", "x\n");
    write_file(&project, "docs/evidencias/SPEC-001/TASK-02/b.txt", "x\n");
    write_file(&project, "docs/outro.txt", "x\n");
    let (ok, stdout, stderr) = check(&project, "TASK-01");
    assert!(ok, "{stdout}{stderr}");
    assert_eq!(warnings(&stderr), [outside("TASK-01", "docs/outro.txt")]);
}

fn assert_skipped_check_and_finish(project: &Project) {
    let (ok, stdout, stderr) = check(project, "TASK-01");
    assert!(ok, "{stdout}{stderr}");
    assert_eq!(warnings(&stderr), [SKIPPED_NO_BASE]);
    let (ok, stdout, stderr) = finish(project);
    assert!(ok, "{stdout}{stderr}");
    assert_eq!(warnings(&stderr), [SKIPPED_NO_BASE]);
}

#[test]
fn without_base_commit_check_and_finish_warn_and_pass() {
    let project = scene_with_outside_path();
    set_state(&project, "TASK-01", "baseline_commit", "null");
    assert_skipped_check_and_finish(&project);
}

#[test]
fn without_git_check_and_finish_warn_and_pass() {
    let project = Project::new();
    base_files(&project);
    write_task(&project, "TASK-01", NO_GIT_BASE, "a.txt");
    write_file(&project, "b.txt", "dois\n");
    assert_skipped_check_and_finish(&project);
}

fn assert_refused(project: &Project, path: &str, motivo: &str, message: &str) {
    let before = snapshot(project);
    let (ok, _, stderr) = accept(project, "TASK-01", path, motivo);
    assert!(!ok, "{path}: {stderr}");
    assert_eq!(stderr, format!("Erro: {message}\n"));
    assert_eq!(snapshot(project), before, "{path}");
}

#[test]
fn accept_refuses_without_writing_anything() {
    let project = scene_with_outside_path();
    let listed = |path: &str| {
        format!("{path} já está em \"Mudar\" de uma tarefa da SPEC-001; nada foi gravado")
    };
    let cases = [
        (
            "d.txt",
            "m",
            "d.txt não está entre os arquivos mudados por TASK-01; nada foi gravado".to_string(),
        ),
        ("a.txt", "m", listed("a.txt")),
        ("c.txt", "m", listed("c.txt")),
        (
            "x,y.txt",
            "m",
            "x,y.txt tem vírgula, colchete ou quebra de linha, que o aceite não grava; ponha o arquivo em \"Mudar\" com o ajuste da tarefa; nada foi gravado".to_string(),
        ),
        (
            "b.txt",
            "   ",
            "--motivo precisa das palavras do usuário, numa linha só; nada foi gravado".to_string(),
        ),
    ];
    for (path, motivo, message) in &cases {
        assert_refused(&project, path, motivo, message);
    }
    let (ok, _, stderr) = accept(&project, "TASK-01", "b.txt", "pode levar");
    assert!(ok, "{stderr}");
    let again = "b.txt já foi aceito em TASK-01; nada foi gravado";
    assert_refused(&project, "b.txt", "de novo", again);
}

#[test]
fn accept_is_valid_only_for_the_task_and_the_path() {
    let project = scene_with_outside_path();
    write_file(&project, "d.txt", "dois\n");
    let (ok, _, stderr) = accept(&project, "TASK-01", "b.txt", "pode levar");
    assert!(ok, "{stderr}");
    let (ok, stdout, stderr) = check(&project, "TASK-01");
    assert!(ok, "{stdout}{stderr}");
    assert_eq!(warnings(&stderr), [outside("TASK-01", "d.txt")]);
    let (ok, stdout, stderr) = check(&project, "TASK-02");
    assert!(ok, "{stdout}{stderr}");
    assert_eq!(
        warnings(&stderr),
        [outside("TASK-02", "b.txt"), outside("TASK-02", "d.txt")]
    );
}

#[test]
fn accept_outside_the_task_aval_needs_pedido() {
    let project = scene_with_outside_path();
    conduct_grant(&project, "SPEC-001/TASK-02", "done");
    let before = snapshot(&project);
    let (ok, _, stderr) = accept(&project, "TASK-01", "b.txt", "pode levar");
    assert!(!ok, "{stderr}");
    assert!(
        stderr.contains("a TASK-01 está fora do aval ativo da TASK-02 (SPEC-001)"),
        "{stderr}"
    );
    assert_eq!(snapshot(&project), before);
    let args = [
        "task",
        "accept-path",
        "SPEC-001",
        "TASK-01",
        "b.txt",
        "--motivo",
        "pode levar",
        "--pedido",
        "aceite o b",
    ];
    let (ok, _, stderr) = run(&project, &args);
    assert!(ok, "{stderr}");
    let record = task_file(&project, "TASK-01", "registro.md");
    assert!(
        record.contains("| pedido | liberado | task accept-path: aceite o b |"),
        "{record}"
    );
}
