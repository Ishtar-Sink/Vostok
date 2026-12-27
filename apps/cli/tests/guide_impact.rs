//! Impacto de um ajuste da spec nas tarefas e validação do ajuste (SPEC-113, RF-06 a RF-09).

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::approval::approve_spec;
use common::cancel_fixture::snapshot;
use common::finalize_light::{passes, run};
use common::Project;
use serde_json::{json, Value};

const ID: &str = "SPEC-001";
const BLOCK: &str = "\
A detalhar de novo (voltam a 'pending'; skill adjust-task): TASK-01, TASK-04
Tarefas em execução que recebem o ajuste: TASK-02
Concluídas que cobrem os IDs, sem mudança: TASK-03
IDs que pedem tarefa nova: CT-01, RF-02; depois da reaprovação: vostok plan extend SPEC-001
";
const OUTDATED_PLAN: &str = "O plano fica desatualizado; refaça-o depois da reaprovação.\n";

fn replace_in(file: &Path, from: &str, to: &str) {
    let content = fs::read_to_string(file).expect("ler o arquivo");
    assert!(content.contains(from), "'{from}' ausente em:\n{content}");
    fs::write(file, content.replacen(from, to, 1)).expect("gravar o arquivo");
}

fn approved_spec(project: &Project) -> PathBuf {
    passes(project, &["spec", "new", "Exemplo"]);
    passes(project, &["spec", "refine", ID, "improvement"]);
    let file = project
        .harness()
        .join("work/specs/refined/SPEC-001-exemplo.md");
    let filler = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fill-refined.py"
    );
    let filled = Command::new("python3").arg(filler).arg(&file).status();
    assert!(filled.expect("rodar o fill-refined.py").success());
    fs::write(project.root().join("AGENTS.md"), "").expect("gravar o AGENTS.md");
    passes(project, &["spec", "adjust", "record-manual", ID]);
    approve_spec(project, ID).success();
    file
}

fn planned_spec(project: &Project) -> PathBuf {
    let file = approved_spec(project);
    replace_in(&file, "\nstatus: approved\n", "\nstatus: planned\n");
    file
}

fn task_file(project: &Project, id: &str) -> PathBuf {
    project
        .harness()
        .join(format!("work/tasks/SPEC-001/{id}.md"))
}

fn task(project: &Project, id: &str, status: &str, covers: &str) {
    let file = task_file(project, id);
    fs::create_dir_all(file.parent().expect("pasta da tarefa")).expect("criar a pasta");
    let content = format!(
        "---\nid: {id}\nspec: SPEC-001\ntitle: \"Tarefa\"\ndepends_on: []\ncovers: [{covers}]\nstatus: {status}\ncontent_hash: null\nadjustments: 0\nadjusted_at: null\napproved_at: 2026-01-01T00:00:00Z\napproved_hash: abc\nattempts: 1\ntests_result: passed\nregression_result: null\nevidence_result: null\n---\n\n# {id}: Tarefa\n\n## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n"
    );
    fs::write(file, content).expect("gravar a tarefa");
}

fn task_status(project: &Project, id: &str) -> String {
    let content = fs::read_to_string(task_file(project, id)).expect("ler a tarefa");
    let status = content
        .lines()
        .find_map(|line| line.strip_prefix("status: "));
    status.expect("a tarefa tem status").to_string()
}

fn four_tasks(project: &Project) {
    task(project, "TASK-01", "approved", "RF-01");
    task(project, "TASK-02", "in_progress", "RF-01");
    task(project, "TASK-03", "done", "RF-01, RF-02");
    task(project, "TASK-04", "pending", "RF-01");
}

fn plan(project: &Project) {
    let dir = project.harness().join("work/plans");
    fs::create_dir_all(&dir).expect("criar a pasta dos planos");
    fs::write(dir.join("SPEC-001.md"), "---\nspec: SPEC-001\n---\n").expect("gravar o plano");
}

fn reapproval(project: &Project) -> String {
    let output = approve_spec(project, ID).success();
    let stdout = String::from_utf8(output.get_output().stdout.clone()).expect("stdout em UTF-8");
    println!("\n$ vostok spec approve approve {ID}\n{stdout}");
    stdout
}

#[test]
fn impact_igual_nos_tres_momentos() {
    let project = Project::new();
    planned_spec(&project);
    four_tasks(&project);
    let ids = "RF-01,RF-02,CT-01";

    let before = snapshot(&project);
    let forecast = passes(&project, &["spec", "impact", ID, "--ids", ids]);
    assert_eq!(
        forecast,
        format!("{BLOCK}Próximo: registrar o ajuste com: vostok spec adjust record SPEC-001 \"<resumo>\" --ids {ids}\n")
    );
    assert_eq!(snapshot(&project), before);

    let recorded = passes(
        &project,
        &["spec", "adjust", "record", ID, "Ajuste", "--ids", ids],
    );
    assert!(recorded.contains(&format!("\n{BLOCK}")), "{recorded}");
    let last = recorded.lines().last().unwrap_or_default();
    assert!(last.starts_with("Versão: "), "{recorded}");

    assert_eq!(
        passes(&project, &["spec", "impact", ID]),
        format!("{BLOCK}Próximo: pedir a reaprovação (skill approve-spec)\n")
    );

    let applied = BLOCK
        .replace("(voltam a", "(voltaram a")
        .replace(
            "Tarefas em execução que recebem o ajuste",
            "Ajuste registrado nas tarefas em execução",
        )
        .replace("; depois da reaprovação: vostok plan extend SPEC-001", "");
    let approved = reapproval(&project);
    assert!(approved.contains(&format!("\n{applied}")), "{approved}");
    let status = ["TASK-01", "TASK-02", "TASK-03", "TASK-04"].map(|id| task_status(&project, id));
    assert_eq!(status, ["pending", "in_progress", "done", "pending"]);

    plan_line_only_in_the_forecast();
}

fn plan_line_only_in_the_forecast() {
    let project = Project::new();
    planned_spec(&project);
    four_tasks(&project);
    plan(&project);
    let recorded = passes(
        &project,
        &["spec", "adjust", "record", ID, "Ajuste", "--ids", "RF-01"],
    );
    assert!(recorded.contains(OUTDATED_PLAN), "{recorded}");
    let approved = reapproval(&project);
    assert!(approved.contains("(voltaram a 'pending'"), "{approved}");
    assert!(!approved.contains("O plano fica"), "{approved}");
}

#[test]
fn impact_json_separa_as_tarefas_por_tratamento() {
    let project = Project::new();
    planned_spec(&project);
    four_tasks(&project);
    let stdout = passes(
        &project,
        &["spec", "impact", ID, "--ids", "RF-01,RF-02", "--json"],
    );
    let value: Value = serde_json::from_str(&stdout).expect("JSON válido");
    assert_eq!(
        value,
        json!({
            "ids": ["RF-01", "RF-02"],
            "refazer": ["TASK-01", "TASK-04"],
            "ajustar": ["TASK-02"],
            "concluidas": ["TASK-03"],
            "sem_tarefa": ["RF-02"],
            "plano_desatualizado": false,
            "parar": null,
            "proximo": "registrar o ajuste com: vostok spec adjust record SPEC-001 \"<resumo>\" --ids RF-01,RF-02",
            "codigo": 0
        })
    );
}

#[test]
fn impact_spec_approved_sem_tarefas_desatualiza_o_plano() {
    let project = Project::new();
    approved_spec(&project);
    plan(&project);
    let expected = format!("Nenhuma tarefa existe.\n{OUTDATED_PLAN}");
    let forecast = passes(&project, &["spec", "impact", ID, "--ids", "RF-01"]);
    assert!(
        forecast.starts_with(&format!("{expected}Próximo: ")),
        "{forecast}"
    );
    let recorded = passes(
        &project,
        &["spec", "adjust", "record", ID, "Ajuste", "--ids", "RF-01"],
    );
    assert!(recorded.contains(&format!("\n{expected}")), "{recorded}");
}

#[test]
fn impact_spec_approved_com_tarefas_nao_as_reabre() {
    let project = Project::new();
    approved_spec(&project);
    task(&project, "TASK-01", "approved", "RF-01");
    let forecast = passes(&project, &["spec", "impact", ID, "--ids", "RF-01"]);
    assert!(
        forecast.starts_with(
            "A reaprovação não muda as tarefas já criadas: só uma spec planned as reabre.\nPróximo: "
        ),
        "{forecast}"
    );
}

#[test]
fn impact_id_inexistente_e_recusado_sem_gravar() {
    let project = Project::new();
    planned_spec(&project);
    let before = snapshot(&project);
    let (code, stdout, stderr) = run(&project, &["spec", "impact", ID, "--ids", "RF-01,RF-99"]);
    assert_eq!((code, stdout.as_str()), (1, ""), "{stderr}");
    assert!(
        stderr.contains("IDs inexistentes na spec SPEC-001: RF-99; nenhum ajuste registrado"),
        "{stderr}"
    );
    assert_eq!(snapshot(&project), before);
}

#[test]
fn impact_sem_ids_mudados_pede_os_ids() {
    let project = Project::new();
    planned_spec(&project);
    let (code, _, stderr) = run(&project, &["spec", "impact", ID]);
    assert_eq!(code, 1, "{stderr}");
    assert!(
        stderr.contains(
            "a spec SPEC-001 não tem IDs mudados à espera da reaprovação; informe-os em --ids"
        ),
        "{stderr}"
    );
}

#[test]
fn adjust_validate_aceita_planned_e_diz_o_proximo_ajuste() {
    let project = Project::new();
    let file = planned_spec(&project);
    replace_in(&file, "O sistema deve A.", "O sistema deve A, ajustado.");
    let before = snapshot(&project);
    let stdout = passes(&project, &["spec", "adjust", "validate", ID]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 2, "{stdout}");
    assert!(
        lines[0].starts_with("Spec refinada SPEC-001 válida: "),
        "{stdout}"
    );
    assert_eq!(lines[1], "Próximo ajuste: 2");
    assert_eq!(snapshot(&project), before);
    let recorded = passes(
        &project,
        &["spec", "adjust", "record", ID, "Ajuste", "--ids", "RF-01"],
    );
    assert!(recorded.contains("Ajuste 2 registrado"), "{recorded}");
}

#[test]
fn adjust_validate_recusa_planned_com_problema() {
    let project = Project::new();
    let file = planned_spec(&project);
    replace_in(&file, "O sistema deve A.", "#{PENDENTE}");
    let (code, stdout, stderr) = run(&project, &["spec", "adjust", "validate", ID]);
    assert_eq!((code, stdout.as_str()), (1, ""), "{stderr}");
    assert!(
        stderr.contains("a spec refinada SPEC-001 tem problemas:\nvariável sem preencher:"),
        "{stderr}"
    );
}
