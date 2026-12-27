//! Specs `approved` e `planned`, com o plano e as tarefas em cada estado do `plan next` (SPEC-113).

use super::detail_fixture::{
    create_tasks, extension_components, extension_facts, extension_plan, extension_row, fill_task,
    profile_plan, score, spec_and_plan, spec_with_status, write_file, SHORT_SPEC,
};
use super::finalize_light::{passes, read};
use super::next_steps::edit;
use super::Project;

pub const SPEC: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";
pub const PLAN: &str = "vostok/work/plans/SPEC-001.md";
pub const STATE: &str = "vostok/work/tasks/SPEC-001/TASK-01/estado.yml";
pub const FIRST_IDS: &str = "RF-01, CT-01";
pub const ALL_IDS: &str = "RF-01, RF-02, CT-01";
const CONFIG: &str = "vostok/config/main.yml";
/// O `record-manual` da spec e o do plano recusam o arquivo sem esta seção.
const HISTORY: &str =
    "\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n";
/// A TASK-02 espera a TASK-01 para ser detalhada.
const ROWS: &str = "| TASK-01 | Um | Faz. | tarefa | desenvolvedor | - | - | RF-01, CT-01 |\n| TASK-02 | Dois | Faz. | tarefa | desenvolvedor | - | TASK-01 | RF-02 |";
const FACTS: &str = "| TASK-01 | 1 | 0 | não | não | não |\n| TASK-02 | 1 | 0 | não | não | não |";

/// Spec `approved` com o plano preenchido e ainda sem o `plan score`.
pub fn unscored(project: &Project) {
    let spec = format!("{SHORT_SPEC}{HISTORY}");
    let plan = profile_plan(ROWS, FACTS) + HISTORY;
    spec_and_plan(project, "improvement", &spec, &plan);
}

/// Spec `approved` com o plano válido e calculado.
pub fn ready(project: &Project) {
    unscored(project);
    score(project);
}

pub fn created(project: &Project) {
    ready(project);
    create_tasks(project);
}

pub fn detailed(project: &Project) {
    created(project);
    fill_task(project, "TASK-01", FIRST_IDS);
}

/// A execução da TASK-01 está completa, e só o resumo dela falta.
pub fn without_summary(project: &Project) {
    detailed(project);
    let summary = "vostok/work/tasks/SPEC-001/TASK-01/executivo.md";
    edit(project, summary, "Resumo.", "#{TASK_EXECUTIVE}");
}

/// Spec `planned` sem plano, com a TASK-01 no status e na cobertura dados.
pub fn planned(project: &Project, status: &str, covers: &str) {
    let spec = format!("{SHORT_SPEC}{HISTORY}");
    let tasks = [("TASK-01", status, covers, "1")];
    spec_with_status(project, "planned", &spec, &tasks);
}

/// Spec `planned` com o plano de extensão preenchido, sem o `plan score`: a TASK-03 espera a TASK-02.
pub fn extended(project: &Project) {
    planned(project, "done", FIRST_IDS);
    let rows = [
        extension_row("TASK-02", "-", "RF-02"),
        extension_row("TASK-03", "TASK-02", "RF-02"),
    ];
    let ids = ["TASK-02", "TASK-03"];
    let (facts, components) = (extension_facts(&ids), extension_components(&ids));
    extension_plan(project, &rows.join("\n"), &facts, &components);
}

pub fn extension_created(project: &Project) {
    extended(project);
    score(project);
    create_tasks(project);
}

pub fn edit_spec(project: &Project) {
    edit(
        project,
        SPEC,
        "| RF-02 | Dois. |",
        "| RF-02 | Dois e meio. |",
    );
}

pub fn edit_plan(project: &Project) {
    edit(project, PLAN, "| tarefa |", "| tarefas |");
}

/// O plano passa a ser de outra versão da spec.
pub fn outdate(project: &Project) {
    edit(project, PLAN, "spec_hash: ", "spec_hash: 0");
}

pub fn set_spec_status(project: &Project, status: &str) {
    edit(
        project,
        SPEC,
        "status: approved",
        &format!("status: {status}"),
    );
}

pub fn with_status(project: &Project, status: &str) {
    ready(project);
    set_spec_status(project, status);
}

pub fn without_plan(project: &Project) {
    unscored(project);
    let plan = project.root().join(PLAN);
    std::fs::remove_file(plan).expect("apagar o plano");
}

pub fn record_plan(project: &Project) {
    passes(project, &["plan", "adjust", "record-manual", "SPEC-001"]);
}

/// Plano pronto, com a revisão ligada e uma rodada gravada na versão atual.
pub fn reviewed(project: &Project) {
    ready(project);
    set_plan_review(project, "true");
    let mut record = project.vostok();
    record.args(["review", "record", "plan", "SPEC-001"]);
    record.write_stdin("Nenhum achado.\n").assert().success();
}

pub fn archived(project: &Project, status: &str) {
    let spec =
        format!("---\nid: SPEC-001\ntitle: \"Exemplo\"\nstatus: {status}\n---\n\n# Exemplo\n");
    write_file(project, "vostok/work/.archive/SPEC-001/spec.md", &spec);
}

/// Troca o valor de `review.plan`, a primeira linha `  plan:` da configuração.
pub fn set_plan_review(project: &Project, value: &str) {
    let config = read(project, CONFIG);
    let current = config.lines().find(|line| line.starts_with("  plan: "));
    let current = current.expect("review.plan em main.yml");
    edit(project, CONFIG, current, &format!("  plan: {value}"));
}
