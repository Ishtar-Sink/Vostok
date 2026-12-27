//! Detalhar, aprovar e cancelar a tarefa avulsa (SPEC-108, TASK-03).

mod common;

use common::advancing::{criteria, verification, PASSING, TESTS_PROOF};
use common::approval::approve_shown;
use common::cancel_fixture::{git_init, read_source, write_source};
use common::detail_fixture::{set_config, write_file};
use common::task_format::legacy_templates;
use common::Project;

const QUICK: &str = "vostok/work/tasks/QT-001";
const NO_DONE_WHEN: &str = "#{TASK_DONE_WHEN}";
const DONE_WHEN: &str = "O rótulo mostra Y.";
const VALIDATE: [&str; 4] = ["task", "detail", "validate", "QT-001"];
const APPROVE: [&str; 4] = ["task", "approve", "approve", "QT-001"];
const CANCEL: [&str; 5] = ["task", "cancel", "QT-001", "--motivo", "x"];

/// Imprime o comando, a saída e o código: é o que vira a evidência da tarefa.
fn run_vostok(project: &Project, args: &[&str]) -> (i32, String, String) {
    let output = project.vostok().args(args).output().unwrap();
    let code = output.status.code().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    println!(
        "\n$ vostok {}\n{stdout}{stderr}código: {code}",
        args.join(" ")
    );
    (code, stdout, stderr)
}

fn passes(project: &Project, args: &[&str]) -> String {
    let (code, stdout, stderr) = run_vostok(project, args);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    stdout
}

#[track_caller]
fn assert_has(text: &str, expected: &str) {
    assert!(text.contains(expected), "falta {expected:?} em:\n{text}");
}

#[track_caller]
fn assert_line(text: &str, expected: &str) {
    assert!(
        text.lines().any(|line| line == expected),
        "falta a linha {expected:?} em:\n{text}"
    );
}

/// Exige o código 1 e o trecho no stderr; devolve o stdout.
#[track_caller]
fn refused(project: &Project, args: &[&str], expected: &str) -> String {
    let (code, stdout, stderr) = run_vostok(project, args);
    assert_eq!(code, 1, "{args:?}\n{stdout}\n{stderr}");
    assert_has(&stderr, expected);
    stdout
}

fn read(project: &Project, name: &str) -> String {
    read_source(project, &format!("{QUICK}/{name}"))
}

#[track_caller]
fn edit(project: &Project, name: &str, from: &str, to: &str) {
    let text = read(project, name);
    assert_has(&text, from);
    write_file(project, &format!("{QUICK}/{name}"), &text.replace(from, to));
}

fn field(project: &Project, key: &str) -> String {
    read(project, "estado.yml")
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key}: ")))
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn detailed() -> Project {
    let project = Project::new();
    legacy_templates(&project);
    set_config(&project, "evidence_review_kinds", "[]");
    write_file(&project, "a.txt", "um\n");
    passes(
        &project,
        &[
            "task",
            "new",
            "Corrigir rótulo",
            "--request",
            "trocar o rótulo X",
        ],
    );
    let execution = "### Ler\n\n- `a.txt`\n\n### Mudar\n\n- `a.txt` (alterar): muda.\n\n### Passos\n\n1. `a.txt` (alterar): escreva dois.\n";
    let parts = [
        ("execucao.md", execution.to_string()),
        ("verificacao.md", verification(PASSING, "")),
        ("criterios.md", criteria(&[TESTS_PROOF])),
        ("executivo.md", "Resumo.\n".to_string()),
        ("tecnico.md", "Detalhe.\n".to_string()),
    ];
    for (name, text) in parts {
        write_file(&project, &format!("{QUICK}/{name}"), &text);
    }
    edit(&project, "README.md", NO_DONE_WHEN, DONE_WHEN);
    project
}

fn approved() -> Project {
    let project = detailed();
    passes(&project, &VALIDATE);
    passes(&project, &APPROVE);
    project
}

fn change_done_when(project: &Project) {
    edit(project, "README.md", "mostra Y.", "mostra Z.");
}

fn detail_rows(project: &Project) -> usize {
    read(project, "registro.md")
        .lines()
        .filter(|line| line.contains("| detalhamento |"))
        .count()
}

#[test]
fn detail_validate_accepts_the_complete_quick_task() {
    let project = detailed();
    let stdout = passes(&project, &VALIDATE);
    for line in [
        "Tarefas válidas: QT-001",
        "Sinais de promoção de QT-001 (confira cada um com o usuário):",
        "- mais de um dia de trabalho",
        "- mais de um grupo de arquivos",
        "- decisão de produto em aberto",
    ] {
        assert_line(&stdout, line);
    }
    assert_has(&stdout, "vostok task approve approve QT-001");
    assert_eq!(field(&project, "status"), "pending");
    assert_eq!(field(&project, "content_hash").len(), 64);
    assert_has(&read(&project, "registro.md"), "| detalhamento | pending |");
}

#[test]
fn detail_validate_refuses_missing_done_when() {
    let whole = format!("## Pronto quando\n\n{DONE_WHEN}\n\n");
    let missing = "QT-001: seção ausente no README.md: '## Pronto quando'";
    let empty = "QT-001: a seção 'Pronto quando' está vazia";
    for (from, to, message) in [
        (whole.as_str(), "", missing),
        (DONE_WHEN, NO_DONE_WHEN, empty),
        (DONE_WHEN, "<!-- depois -->", empty),
    ] {
        let project = detailed();
        edit(&project, "README.md", from, to);
        let stdout = refused(&project, &VALIDATE, message);
        assert!(!stdout.contains("Sinais de promoção"), "{stdout}");
    }
}

#[test]
fn detail_validate_keeps_the_hash_of_the_approved_task() {
    let project = approved();
    let hash = field(&project, "content_hash");
    assert_eq!(hash.len(), 64);
    change_done_when(&project);
    passes(&project, &VALIDATE);
    assert_eq!(field(&project, "content_hash"), hash);
    assert_eq!(detail_rows(&project), 1);
}

#[test]
fn approve_quick_task_without_plan_or_spec() {
    let project = detailed();
    passes(&project, &VALIDATE);
    let stdout = passes(&project, &APPROVE);
    assert_line(&stdout, "Tarefas de QT-001 aprovadas: 1 (QT-001).");
    assert_eq!(field(&project, "status"), "approved");
    let approved_hash = field(&project, "approved_hash");
    assert_eq!(approved_hash.len(), 64);
    assert_eq!(approved_hash, field(&project, "content_hash"));
    let work = project.harness().join("work");
    assert!(!work.join("plans/QT-001.md").exists());
    assert!(!has_file_named(&work.join("specs"), "QT-001"));
}

fn has_file_named(dir: &std::path::Path, part: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.map(|entry| entry.unwrap().path()).any(|path| {
        path.file_name()
            .is_some_and(|name| name.to_string_lossy().contains(part))
            || has_file_named(&path, part)
    })
}

#[test]
fn approve_refuses_incomplete_detail() {
    let project = detailed();
    edit(
        &project,
        "execucao.md",
        "### Passos\n\n1. `a.txt` (alterar): escreva dois.\n",
        "### Passos\n",
    );
    edit(&project, "README.md", DONE_WHEN, NO_DONE_WHEN);
    let args = [&APPROVE[..], &["--detalhe"]].concat();
    let (code, _, stderr) = run_vostok(&project, &args);
    assert_eq!(code, 1);
    assert_has(&stderr, "a subseção 'Passos' está vazia");
    assert_has(&stderr, "a seção 'Pronto quando' está vazia");
    assert_eq!(field(&project, "status"), "pending");
}

#[test]
fn approve_refuses_done_when_changed_after_validate() {
    let project = detailed();
    passes(&project, &VALIDATE);
    change_done_when(&project);
    let args = [&APPROVE[..], &["--detalhe"]].concat();
    refused(&project, &args, "edição manual sem registro");
    assert_eq!(field(&project, "status"), "pending");
}

#[test]
fn approve_done_when_change_blocks_the_start() {
    let project = approved();
    change_done_when(&project);
    refused(
        &project,
        &["task", "start", "QT-001"],
        "mudou depois da aprovação",
    );
    assert_eq!(field(&project, "status"), "approved");
}

#[test]
fn cancel_quick_task_and_never_reuse_the_id() {
    let project = detailed();
    let stdout = passes(&project, &CANCEL);
    assert_line(
        &stdout,
        "Tarefa avulsa QT-001 cancelada (status 'cancelled').",
    );
    assert_eq!(field(&project, "status"), "cancelled");
    assert_eq!(field(&project, "cancel_reason"), "\"x\"");
    let created = passes(&project, &["task", "new", "Outra", "--request", "outra"]);
    assert_has(&created, "Tarefa avulsa QT-002 criada em ");
    assert!(project.root().join(QUICK).is_dir());
}

#[test]
fn cancel_refuses_closed_quick_task() {
    for status in ["done", "cancelled", "promoted"] {
        let project = detailed();
        edit(
            &project,
            "estado.yml",
            "status: pending",
            &format!("status: {status}"),
        );
        refused(
            &project,
            &CANCEL,
            &format!("a QT-001 está {status}; tarefa concluída, cancelada ou promovida não é cancelada; nada foi alterado"),
        );
        assert_eq!(field(&project, "status"), status);
    }
    let project = detailed();
    refused(
        &project,
        &["task", "cancel", "QT-001"],
        "o cancelamento precisa do motivo em --motivo",
    );
    assert_eq!(field(&project, "status"), "pending");
}

#[test]
fn cancel_rollback_restores_the_quick_task_files() {
    let project = detailed();
    git_init(&project);
    passes(&project, &VALIDATE);
    passes(&project, &APPROVE);
    passes(&project, &["task", "start", "QT-001"]);
    write_source(&project, "a.txt", "dois\n");
    let (code, _, stderr) = run_vostok(&project, &CANCEL);
    assert_eq!(code, 1);
    assert_has(&stderr, "QT-001 (in_progress)");
    assert_has(
        &stderr,
        "vostok task cancel QT-001 --rollback, ou faça o commit",
    );
    let show = ["task", "cancel", "QT-001", "--rollback"];
    let stdout = passes(&project, &show);
    assert_line(
        &stdout,
        "Rollback da QT-001: 1 arquivo(s) com mudança sem commit.",
    );
    assert_has(&stdout, "- `a.txt` (restaurar de ");
    assert_has(
        &stdout,
        "Para aplicar: vostok task cancel QT-001 --rollback --confirm --version ",
    );
    let apply = [&show[..], &["--confirm"]].concat();
    let applied = approve_shown(&project, &show, &apply).success();
    let stdout = String::from_utf8(applied.get_output().stdout.clone()).unwrap();
    println!(
        "\n$ vostok {} --version <versão>\n{stdout}",
        apply.join(" ")
    );
    assert_has(&stdout, "Rollback aplicado na QT-001: 1 arquivo(s).");
    assert_eq!(read_source(&project, "a.txt"), "um\n");
    passes(&project, &CANCEL);
    assert_eq!(field(&project, "status"), "cancelled");
}
