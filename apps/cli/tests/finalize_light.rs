//! Finalização leve da spec: a CLI monta os documentos com os textos das tarefas (SPEC-108, TASK-06).

mod common;

use common::detail_fixture::write_file;
use common::finalize_light::{
    drop_light_limit, passes, read, run, set_light_limit, spec_with, write_spec,
};
use common::Project;

const CONTENT: &str = "vostok/work/finalize/SPEC-001/content.md";
const FULL: &str = "Conteúdo de SPEC-001 criado em";

fn create(project: &Project) -> String {
    passes(project, &["finalize", "create", "SPEC-001"])
}

fn finalize(project: &Project, steps: &[&str]) {
    for step in steps {
        passes(project, &["finalize", step, "SPEC-001"]);
    }
}

#[track_caller]
fn assert_has(text: &str, expected: &str) {
    assert!(text.contains(expected), "falta {expected:?} em:\n{text}");
}

#[track_caller]
fn assert_lacks(text: &str, unexpected: &str) {
    assert!(
        !text.contains(unexpected),
        "sobra {unexpected:?} em:\n{text}"
    );
}

#[track_caller]
fn assert_line(text: &str, expected: &str) {
    assert!(
        text.lines().any(|line| line == expected),
        "falta a linha {expected:?} em:\n{text}"
    );
}

/// A criação é recusada e nada é gravado.
#[track_caller]
fn refused(project: &Project) -> String {
    let (code, stdout, stderr) = run(project, &["finalize", "create", "SPEC-001"]);
    assert_eq!(code, 1, "{stdout}\n{stderr}");
    assert!(!project.harness().join("work/finalize").exists());
    stderr
}

#[test]
fn light_create_fills_the_content_with_the_task_texts() {
    let project = spec_with(&["done", "done"]);
    assert_eq!(
        create(&project),
        "Finalização leve: SPEC-001 (2 tarefas). content.md montado pela CLI, sem síntese.\nPróximo: vostok finalize validate SPEC-001\n"
    );
    let content = read(&project, CONTENT);
    println!("--- {CONTENT}\n{content}");
    assert_lacks(&content, "#{");
    for expected in [
        "Finalização leve: SPEC-001 (2 tarefas)",
        "**Tarefa TASK-01.**",
        "Resumo da TASK-01.",
        "Resumo da TASK-02.",
        "### TASK-02: Tarefa TASK-02",
        "Técnico da TASK-02.",
        "## TASK-01 / EV-01 / saida.txt",
        "- **Como chegar:** `echo TASK-01`",
        "| `src/TASK-01.rs` | criar | - |",
    ] {
        assert_has(&content, expected);
    }
}

#[test]
fn light_documents_validate_build_and_archive() {
    let project = spec_with(&["done", "done"]);
    finalize(&project, &["create", "validate", "build"]);
    let technical = read(&project, "vostok/work/finalize/SPEC-001/tecnico.html");
    assert_eq!(technical.matches("Técnico da TASK-01.").count(), 1);
    finalize(&project, &["archive"]);
    let executive = read(&project, "docs/specs/SPEC-001/executivo.html");
    assert_has(&executive, "Resumo da TASK-02.");
    assert!(project
        .harness()
        .join("work/.archive/SPEC-001/spec.md")
        .is_file());
}

#[test]
fn light_limit_counts_only_done_tasks() {
    let project = spec_with(&["done", "done", "done"]);
    let stdout = create(&project);
    assert!(stdout.starts_with(FULL), "{stdout}");
    assert_has(&read(&project, CONTENT), "#{EXEC_RESULT}");

    let project = spec_with(&["done", "done", "cancelled"]);
    assert_has(&create(&project), "Finalização leve: SPEC-001 (2 tarefas)");
    assert_lacks(&read(&project, CONTENT), "Resumo da TASK-03.");
}

#[test]
fn light_limit_comes_from_the_config() {
    let project = spec_with(&["done", "done", "done"]);
    set_light_limit(&project, "3");
    assert_has(&create(&project), "Finalização leve: SPEC-001 (3 tarefas)");
    for limit in ["1", "0"] {
        let project = spec_with(&["done", "done"]);
        set_light_limit(&project, limit);
        assert_has(&create(&project), FULL);
    }

    let project = Project::new();
    write_spec(&project);
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-01.md",
        "---\nid: TASK-01\ntitle: Tarefa\nstatus: done\n---\n",
    );
    assert_has(&create(&project), FULL);
}

#[test]
fn light_missing_key_uses_two() {
    let project = spec_with(&["done", "done"]);
    drop_light_limit(&project);
    assert_has(&create(&project), "Finalização leve: SPEC-001 (2 tarefas)");
}

#[test]
fn light_coverage_map_marks_the_criteria() {
    let project = spec_with(&["done", "done"]);
    create(&project);
    let content = read(&project, CONTENT);
    for line in [
        "| RF-01 | entregue pela TASK-01 | TASK-01 / saida.txt |",
        "| CA-01 | atendido: requisitos entregues pelas tarefas concluídas | TASK-01 / saida.txt |",
        "| CA-02 | parcial: sem conferência na finalização leve | - |",
    ] {
        assert_line(&content, line);
    }
}

#[test]
fn light_task_headings_stay_inside_their_section() {
    let project = spec_with(&["done"]);
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-01/tecnico.md",
        "## Desenho\n\nTexto do desenho.\n\n```bash\n# rodar\ntrue\n```\n",
    );
    finalize(&project, &["create", "validate", "build"]);
    let technical = read(&project, "vostok/work/finalize/SPEC-001/tecnico.html");
    assert_has(&technical, "Desenho");
    assert_has(&technical, "# rodar");
}

#[test]
fn refuses_unfilled_task_text() {
    let project = spec_with(&["done", "done"]);
    let folder = "vostok/work/tasks/SPEC-001/TASK-02";
    std::fs::remove_file(project.root().join(folder).join("tecnico.md")).unwrap();
    assert_eq!(
        refused(&project),
        "Erro: a spec SPEC-001 não pode ter a finalização leve; escreva o texto que falta:\n  - TASK-02: tecnico.md não preenchido em vostok/work/tasks/SPEC-001/TASK-02/tecnico.md; escreva-o a partir de vostok task describe SPEC-001 TASK-02\n"
    );
    for text in ["<!-- nota -->\n\n#{TASK_EXECUTIVE}\n", "<!-- nota -->\n"] {
        write_file(&project, &format!("{folder}/executivo.md"), text);
        assert_has(&refused(&project), "TASK-02: executivo.md não preenchido");
    }
}

#[test]
fn refuses_invalid_limit() {
    let project = spec_with(&["done", "done"]);
    set_light_limit(&project, "x");
    assert_has(
        &refused(&project),
        "'finalize_light_max_tasks' em config/specs.yml precisa ser um número inteiro, não 'x'",
    );
}
