//! Finalização da tarefa avulsa: os documentos, o arquivo e as recusas (SPEC-108, TASK-06).

mod common;

use common::detail_fixture::write_file;
use common::finalize_light::{passes, read, run, set_light_limit, write_task};
use common::Project;

const FOLDER: &str = "vostok/work/tasks/QT-001";
const ARCHIVE: &str = "vostok/work/.archive/QT-001";
const README: &str =
    "# QT-001\n\n## Pedido\n\ntrocar o rótulo\n\n## Pronto quando\n\no rótulo novo aparece\n";

fn quick(status: &str) -> Project {
    let project = Project::new();
    write_task(&project, "QT-001", "QT-001", status, "");
    let state_path = format!("{FOLDER}/estado.yml");
    let state = read(&project, &state_path)
        .replace("title: \"Tarefa QT-001\"", "title: \"Avulsa\"")
        + "kind: quick\napproved_at: 2026-12-01T10:00:00Z\n";
    write_file(&project, &state_path, &state);
    write_file(&project, &format!("{FOLDER}/README.md"), README);
    project
}

fn finalize(project: &Project, step: &str) -> String {
    passes(project, &["finalize", step, "QT-001"])
}

fn archive(project: &Project) {
    for step in ["create", "validate", "build", "archive"] {
        finalize(project, step);
    }
}

#[track_caller]
fn assert_line(text: &str, expected: &str) {
    assert!(
        text.lines().any(|line| line == expected),
        "falta a linha {expected:?} em:\n{text}"
    );
}

#[track_caller]
fn assert_has(text: &str, expected: &str) {
    assert!(text.contains(expected), "falta {expected:?} em:\n{text}");
}

/// Confere se o caminho existe e o imprime na evidência.
#[track_caller]
fn assert_path(project: &Project, relative: &str, expected: bool) {
    let found = project.root().join(relative).exists();
    let label = if found { "existe" } else { "não existe" };
    println!("{label}: {relative}");
    assert_eq!(found, expected, "{relative}");
}

/// A criação é recusada e nada é gravado.
#[track_caller]
fn refused(project: &Project) -> String {
    let (code, stdout, stderr) = run(project, &["finalize", "create", "QT-001"]);
    assert_eq!(code, 1, "{stdout}\n{stderr}");
    assert!(!project.harness().join("work/finalize").exists());
    stderr
}

#[test]
fn quick_task_is_finalized_end_to_end() {
    let project = quick("done");
    let created = finalize(&project, "create");
    assert_line(
        &created,
        "Finalização leve: QT-001 (1 tarefas). content.md montado pela CLI, sem síntese.",
    );
    assert_line(&created, "Próximo: vostok finalize validate QT-001");
    finalize(&project, "validate");
    finalize(&project, "build");
    assert_has(
        &read(&project, "vostok/work/finalize/QT-001/executivo.html"),
        "QT-001 · Resumo executivo · Avulsa",
    );
    let archived = finalize(&project, "archive");
    assert_line(
        &archived,
        "Tarefa avulsa QT-001 arquivada em vostok/work/.archive/QT-001.",
    );
    assert_line(
        &archived,
        "Executivo e técnico publicados em docs/tasks/QT-001.",
    );
    assert!(!archived.contains("## Troca de sessão"), "{archived}");

    for relative in [
        "tasks/QT-001/estado.yml",
        "content.md",
        "docs/evidencias.html",
    ] {
        assert_path(&project, &format!("{ARCHIVE}/{relative}"), true);
    }
    assert_path(&project, "docs/tasks/QT-001/executivo.html", true);
    assert_path(&project, "docs/tasks/QT-001/tecnico.html", true);
    for relative in [
        FOLDER,
        "vostok/work/finalize/QT-001",
        "vostok/work/.archive/QT-001/spec.md",
        "docs/specs/QT-001",
    ] {
        assert_path(&project, relative, false);
    }
    assert_has(
        &read(&project, "docs/tasks/QT-001/executivo.html"),
        "Resumo da QT-001.",
    );
    assert_has(
        &read(&project, "docs/tasks/QT-001/tecnico.html"),
        "Técnico da QT-001.",
    );
}

#[test]
fn quick_task_ignores_the_limit() {
    let project = quick("done");
    set_light_limit(&project, "0");
    assert_has(&finalize(&project, "create"), "Finalização leve: QT-001");
}

#[test]
fn quick_archive_is_found_by_the_changes_report() {
    let project = quick("done");
    write_file(
        &project,
        &format!("{FOLDER}/mudancas.json"),
        "{\"marca\":\"congelada\"}",
    );
    archive(&project);
    let harness = vostok::harness::Harness::locate(project.root()).unwrap();
    let report = vostok::changes::report(&harness, "QT-001", "QT-001").unwrap();
    println!("mudanças da QT-001 arquivada: {report}");
    assert_eq!(report["marca"], "congelada");
}

#[test]
fn quick_archive_is_not_a_loops_sample() {
    let project = quick("done");
    archive(&project);
    assert_has(
        &passes(&project, &["loops", "suggest"]),
        "Sem histórico: nenhuma spec arquivada em work/.archive.",
    );
}

#[test]
fn refuses_quick_task_not_done() {
    let project = quick("in_progress");
    assert_eq!(
        refused(&project),
        "Erro: a tarefa avulsa QT-001 não pode ser finalizada:\n  - QT-001: status 'in_progress', não 'done'\n"
    );
}

#[test]
fn refuses_quick_task_without_text() {
    let project = quick("done");
    std::fs::remove_file(project.root().join(FOLDER).join("executivo.md")).unwrap();
    assert_has(
        &refused(&project),
        "QT-001: executivo.md não preenchido em vostok/work/tasks/QT-001/executivo.md; escreva-o a partir de vostok task describe QT-001",
    );
}
