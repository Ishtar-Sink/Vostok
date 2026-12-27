//! Decisões no roteiro, limite de código e limites do detalhamento no brief (SPEC-130, TASK-05).

mod common;
mod quick_fixture;

use common::detail_fixture::{
    create_current_tasks, fill_task, set_config, set_status, six_task_project, task_file,
    two_roots_plan, two_roots_project, write_file,
};
use common::task_format::set_format;
use common::Project;
use quick_fixture::{assert_has, assert_line, exits, run};

const FIRST: &str = "SPEC-001/TASK-01";
const DECISIONS: &str = "| Decisão | Motivo |\n|---|---|\n| Um arquivo | Basta |";
const LIMITS_TITLE: &str = "## Limites do detalhamento";
const LIMITS: [&str; 4] = [
    "- Não monte a solução: escreva decisões, assinaturas, regras e casos de teste, sem o código completo.",
    "- Não repita testes em laço.",
    "- Não faça teste de carga.",
    "- Rode um teste curto só para tirar uma dúvida citada em `Decisões`.",
];
const VALIDATE_TASK: [&str; 5] = ["task", "detail", "validate", "SPEC-001", "TASK-01"];
const VALIDATE_PLAN: [&str; 4] = ["plan", "approve", "validate", "SPEC-001"];

/// Grava o roteiro; com `Decisões` de cabeçalho, separador e uma linha, `after_step` começa na 19.
fn execution(project: &Project, id: &str, decisions: Option<&str>, after_step: &str) {
    let decisions = decisions
        .map(|text| format!("### Decisões\n\n{text}\n\n"))
        .unwrap_or_default();
    let text = format!("### Ler\n\n- `README.md`\n\n### Mudar\n\n- `novo.txt` (criar): arquivo novo.\n\n{decisions}### Passos\n\n1. Crie o arquivo.\n\n{after_step}\n");
    write_file(
        project,
        &format!("vostok/work/tasks/SPEC-001/{id}/execucao.md"),
        &text,
    );
}

fn block(lines: usize) -> String {
    format!("```rust\n{}```", "let a = 1;\n".repeat(lines))
}

/// Duas tarefas preenchidas; a TASK-01 fica no formato pedido.
fn detailed(lean: bool) -> Project {
    let project = two_roots_project();
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    fill_task(&project, "TASK-02", "RF-02");
    set_format(&project, FIRST, lean);
    project
}

#[track_caller]
fn passes(project: &Project) {
    exits(project, &VALIDATE_TASK, 0);
    exits(project, &VALIDATE_PLAN, 0);
}

#[track_caller]
fn refused(project: &Project, expected: &str) {
    for args in [&VALIDATE_TASK[..], &VALIDATE_PLAN[..]] {
        let (code, _, stderr) = run(project, args, "");
        assert_ne!(code, 0, "{args:?}");
        assert_has(&stderr, expected);
    }
}

fn brief(project: &Project, task: &str) -> String {
    exits(project, &["task", "detail", "brief", "SPEC-001", task], 0).0
}

/// A TASK-01 concluída, de quem a TASK-03 depende.
fn dependency(lean: bool) -> Project {
    let project = six_task_project();
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    set_format(&project, FIRST, lean);
    set_status(&project, "TASK-01", "done");
    project
}

#[test]
fn decisions_template_brings_the_subsection_before_steps() {
    let project = two_roots_plan();
    create_current_tasks(&project);
    let text = task_file(&project, "TASK-01", "execucao.md");
    println!("{text}");
    let title = text.find("### Decisões").expect("sem a subseção");
    let variable = text.find("#{TASK_DECISIONS}").expect("sem a variável");
    let steps = text.find("### Passos").expect("sem os passos");
    assert!(title < variable && variable < steps, "{text}");
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    assert_has(&task_file(&project, "TASK-01", "execucao.md"), DECISIONS);
    exits(&project, &VALIDATE_TASK, 0);
}

#[test]
fn decisions_are_required_only_in_flow_2() {
    let old = detailed(false);
    execution(&old, "TASK-01", None, "");
    passes(&old);
    let new = detailed(true);
    execution(&new, "TASK-01", None, "");
    refused(&new, "TASK-01: subseção ausente: '### Decisões'");
}

#[test]
fn decisions_empty_is_refused() {
    let project = detailed(true);
    execution(&project, "TASK-01", Some(""), "");
    refused(&project, "a subseção 'Decisões' está vazia");
}

#[test]
fn code_block_of_16_lines_is_refused_and_15_passes() {
    let project = detailed(true);
    execution(&project, "TASK-01", Some(DECISIONS), &block(16));
    refused(&project, "o bloco de código da linha 19 do execucao.md tem 16 linhas (máximo: 15); deixe a regra ou a assinatura em 'Decisões' e tire o código");
    execution(&project, "TASK-01", Some(DECISIONS), &block(15));
    passes(&project);
    let old = detailed(false);
    execution(&old, "TASK-01", None, &block(16));
    passes(&old);
}

#[test]
fn code_block_left_open_is_refused() {
    let project = detailed(true);
    let open = format!("```rust{}", "\nlet a = 1;".repeat(16));
    execution(&project, "TASK-01", Some(DECISIONS), &open);
    refused(
        &project,
        "o bloco de código da linha 19 do execucao.md tem 16 linhas",
    );
}

#[test]
fn code_block_limit_comes_from_the_config() {
    let project = detailed(true);
    execution(&project, "TASK-01", Some(DECISIONS), &block(16));
    set_config(&project, "detail_code_max_lines", "0");
    passes(&project);
    set_config(&project, "detail_code_max_lines", "3");
    execution(&project, "TASK-01", Some(DECISIONS), &block(4));
    refused(&project, "tem 4 linhas (máximo: 3)");
    set_config(&project, "detail_code_max_lines", "abc");
    refused(&project, "valor inválido de detail_code_max_lines");
}

#[test]
fn brief_of_flow_2_brings_the_four_limits() {
    let project = detailed(true);
    let text = brief(&project, "TASK-01");
    assert_line(&text, LIMITS_TITLE);
    for limit in LIMITS {
        assert_line(&text, limit);
    }
    let old = brief(&project, "TASK-02");
    assert!(!old.contains(LIMITS_TITLE), "{old}");
}

#[test]
fn brief_of_quick_task_brings_the_limits() {
    let project = Project::new();
    exits(
        &project,
        &["task", "new", "--request", "Fazer.", "Avulsa"],
        0,
    );
    let (text, _) = exits(&project, &["task", "detail", "brief", "QT-001"], 0);
    assert_line(&text, LIMITS_TITLE);
    assert_line(&text, LIMITS[0]);
}

#[test]
fn brief_of_flow_2_dependency_brings_the_decisions() {
    let project = dependency(true);
    execution(&project, "TASK-01", Some(DECISIONS), "");
    let text = brief(&project, "TASK-03");
    assert_line(&text, "Decisões:");
    assert_line(&text, "| Um arquivo | Basta |");
    assert_line(&text, "Mudar:");
    assert_has(&text, "novo.txt");
}

#[test]
fn brief_of_flow_2_dependency_without_decisions_brings_the_changes() {
    let project = dependency(true);
    execution(&project, "TASK-01", None, "");
    let text = brief(&project, "TASK-03");
    assert_line(&text, "Mudar:");
    assert_has(&text, "novo.txt");
    assert!(!text.contains("Decisões:"), "{text}");
}

#[test]
fn brief_of_old_dependency_keeps_the_technical_text() {
    let project = dependency(false);
    write_file(
        &project,
        "vostok/work/tasks/SPEC-001/TASK-01/tecnico.md",
        "Texto antigo.\n",
    );
    let text = brief(&project, "TASK-03");
    assert_line(&text, "Texto antigo.");
    assert!(!text.contains("Mudar:"), "{text}");
}
