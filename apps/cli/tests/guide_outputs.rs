//! O `Próximo:` no fim dos comandos que mudam o estado e o tamanho das saídas novas (SPEC-113,
//! RF-22, CT-23, RNF-03).

mod common;

use common::approval::shown_version;
use common::detail_fixture::{profile_plan, score, spec_and_plan, write_file};
use common::finalize_light::{passes, run};
use common::plan_fixture::{detailed, planned, ready, without_plan, FIRST_IDS};
use common::project_steps::{child, drafted, enter, running};
use common::spec_fixture::{full_content, implemented, light_content, refined, set_spec_review};
use common::Project;

const NEXT: &str = "Próximo: ";
const OUTPUT_LIMIT: usize = vostok::output_budget::OUTPUT_LIMIT;

/// A última linha é a única `Próximo:` e é igual à do `next` do nível.
#[track_caller]
fn assert_next_of(project: &Project, output: &str, level: &str, id: &str) {
    let (_, next, stderr) = run(project, &[level, "next", id]);
    let expected = next.lines().last().unwrap_or_default();
    assert!(expected.starts_with(NEXT), "{next}{stderr}");
    assert_eq!(output.lines().last(), Some(expected), "{output}");
    assert_eq!(output.matches(NEXT).count(), 1, "{output}");
}

#[track_caller]
fn ends_with_next(project: &Project, args: &[&str], level: &str, id: &str) -> String {
    let output = passes(project, args);
    assert_next_of(project, &output, level, id);
    output
}

#[track_caller]
fn review_ends_with_next(project: &Project, level: &str) {
    let args = ["review", "record", level, "SPEC-001"];
    let output = project
        .vostok()
        .args(args)
        .write_stdin("Nenhum achado.\n")
        .output()
        .expect("rodar o review record");
    let stdout = String::from_utf8(output.stdout).expect("stdout em UTF-8");
    println!("\n$ vostok {}\n{stdout}", args.join(" "));
    assert!(output.status.success(), "{stdout}");
    assert_next_of(project, &stdout, level, "SPEC-001");
}

/// O comando que aprova recebe a versão impressa por `show`, que não volta na linha nova.
#[track_caller]
fn approves_with_next(project: &Project, show: &[&str], approve: &[&str], level: &str, id: &str) {
    let version = shown_version(project, show);
    let mut args = approve.to_vec();
    args.extend(["--version", &version]);
    let output = ends_with_next(project, &args, level, id);
    let last = output.lines().last().unwrap_or_default();
    assert!(!last.contains(&version), "{output}");
}

#[test]
fn ct23_spec_new_e_refine_terminam_com_o_proximo_da_spec() {
    let p = Project::new();
    ends_with_next(&p, &["spec", "new", "Exemplo"], "spec", "SPEC-001");
    let refine = ["spec", "refine", "SPEC-001", "improvement"];
    ends_with_next(&p, &refine, "spec", "SPEC-001");
}

#[test]
fn ct23_spec_new_com_issue_tem_um_proximo_so() {
    let p = Project::new();
    let args = ["spec", "new", "Exemplo", "--issue", "7"];
    ends_with_next(&p, &args, "spec", "SPEC-001");
}

#[test]
fn ct23_spec_approve_termina_com_o_proximo_da_spec() {
    let p = Project::new();
    refined(&p);
    let show = ["spec", "approve", "validate", "SPEC-001"];
    let approve = ["spec", "approve", "approve", "SPEC-001"];
    approves_with_next(&p, &show, &approve, "spec", "SPEC-001");
}

#[test]
fn ct23_plan_create_e_extend_terminam_com_o_proximo_do_plano() {
    let p = Project::new();
    without_plan(&p);
    ends_with_next(&p, &["plan", "create", "SPEC-001"], "plan", "SPEC-001");
    let p = Project::new();
    planned(&p, "done", FIRST_IDS);
    ends_with_next(&p, &["plan", "extend", "SPEC-001"], "plan", "SPEC-001");
}

#[test]
fn ct23_create_tasks_e_mark_planned_terminam_com_o_proximo_do_plano() {
    let p = Project::new();
    ready(&p);
    let show = ["plan", "validate", "SPEC-001"];
    let approve = ["plan", "approve", "create-tasks", "SPEC-001"];
    approves_with_next(&p, &show, &approve, "plan", "SPEC-001");
    let p = Project::new();
    detailed(&p);
    let args = ["plan", "approve", "mark-planned", "SPEC-001"];
    ends_with_next(&p, &args, "plan", "SPEC-001");
}

#[test]
fn ct23_review_record_de_spec_e_de_plano_terminam_com_o_proximo_do_nivel() {
    let p = Project::new();
    refined(&p);
    set_spec_review(&p, "true");
    review_ends_with_next(&p, "spec");
    let p = Project::new();
    ready(&p);
    review_ends_with_next(&p, "plan");
}

#[test]
fn ct23_project_new_e_approve_terminam_com_o_proximo_do_projeto() {
    let p = Project::new();
    ends_with_next(&p, &["project", "new", "Loja"], "project", "PRJ-001");
    let p = Project::new();
    drafted(&p, &[("P-01", "-", "-")]);
    passes(&p, &["project", "mark-proposed", "PRJ-001"]);
    let show = ["project", "validate", "PRJ-001"];
    let approve = ["project", "approve", "PRJ-001"];
    approves_with_next(&p, &show, &approve, "project", "PRJ-001");
}

#[test]
fn ct23_mark_clear_attach_e_detach_terminam_com_o_proximo_do_projeto() {
    let p = Project::new();
    running(&p, "approved", "refined", "approved");
    let clear = ["project", "mark-clear", "PRJ-001"];
    ends_with_next(&p, &clear, "project", "PRJ-001");
    let p = Project::new();
    passes(&p, &["project", "new", "Loja"]);
    passes(&p, &["spec", "new", "Exemplo"]);
    let attach = ["project", "attach", "PRJ-001", "SPEC-001"];
    ends_with_next(&p, &attach, "project", "PRJ-001");
    let detach = [
        "project", "detach", "PRJ-001", "SPEC-001", "--motivo", "saiu",
    ];
    ends_with_next(&p, &detach, "project", "PRJ-001");
}

#[test]
fn ct23_finalize_create_tem_um_proximo_so() {
    let p = Project::new();
    implemented(&p);
    let create = ["finalize", "create", "SPEC-001"];
    let output = ends_with_next(&p, &create, "spec", "SPEC-001");
    assert!(output.contains("Finalização leve"), "{output}");
}

#[test]
fn ct23_finalize_build_e_archive_terminam_com_o_proximo_da_spec() {
    let p = Project::new();
    full_content(&p);
    let build = ["finalize", "build", "SPEC-001"];
    ends_with_next(&p, &build, "spec", "SPEC-001");
    let archive = ["finalize", "archive", "SPEC-001"];
    let output = ends_with_next(&p, &archive, "spec", "SPEC-001");
    assert!(output.ends_with("Próximo: nada a fazer\n"), "{output}");
    let p = Project::new();
    light_content(&p);
    ends_with_next(&p, &build, "spec", "SPEC-001");
}

#[test]
fn ct23_calculo_que_falha_vira_aviso_e_nao_erro() {
    let p = Project::new();
    let broken = "vostok/work/specs/refined/SPEC-001-exemplo.md";
    write_file(&p, broken, "sem front-matter\n");
    let (code, stdout, stderr) = run(&p, &["spec", "new", "Exemplo"]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.starts_with("SPEC-001 criada em "), "{stdout}");
    assert!(
        stdout
            .ends_with("Próximo: resolver o que o aviso diz e rodar `vostok spec next SPEC-001`\n"),
        "{stdout}"
    );
    let warning = "Aviso: a ação foi concluída, mas o próximo passo não pôde ser calculado: ";
    assert!(stderr.contains(warning), "{stderr}");
    let cause = "não pôde ser lido como a refinada de SPEC-001";
    assert!(stderr.contains(cause), "{stderr}");
}

#[test]
fn ct23_comando_com_versao_no_fim_ou_recusado_fica_sem_proximo() {
    let p = Project::new();
    refined(&p);
    let record = ["spec", "adjust", "record", "SPEC-001", "Resumo."];
    let output = passes(&p, &record);
    let last = output.lines().last().unwrap_or_default();
    assert!(last.starts_with("Versão: "), "{output}");
    assert!(!output.contains(NEXT), "{output}");
    let (code, stdout, _) = run(&p, &["spec", "refine", "SPEC-001", "improvement"]);
    assert_eq!(code, 1);
    assert!(!stdout.contains(NEXT), "{stdout}");
}

/// Três famílias de 20 IDs, cada tarefa cobrindo um de cada.
fn large_spec(project: &Project) {
    let rows = |row: fn(u32) -> String| (1..=20).map(row).collect::<Vec<_>>().join("\n");
    let spec = format!(
        "\n# Exemplo\n\n## Requisitos funcionais\n\n| ID | Requisito |\n|---|---|\n{}\n\n## Casos de borda\n\n| ID | Situação |\n|---|---|\n{}\n\n## Casos de teste\n\n| ID | Cenário | Passos | Resultado esperado | Requisitos |\n|---|---|---|---|---|\n{}\n",
        rows(|n| format!("| RF-{n:02} | Um requisito. |")),
        rows(|n| format!("| CB-{n:02} | Um caso. |")),
        rows(|n| format!("| CT-{n:02} | Caso. | Rodar. | Ok. | RF-{n:02} |")),
    );
    let tasks = rows(|n| {
        format!("| TASK-{n:02} | Tarefa {n} | Faz. | tarefa | desenvolvedor | - | - | RF-{n:02}, CB-{n:02}, CT-{n:02} |")
    });
    let facts = rows(|n| format!("| TASK-{n:02} | 1 | 0 | não | não | não |"));
    spec_and_plan(project, "improvement", &spec, &profile_plan(&tasks, &facts));
    score(project);
}

fn large_project(project: &Project) {
    let names: Vec<(String, String)> = (1..=20)
        .map(|n| (format!("P-{n:02}"), format!("SPEC-{n:03}")))
        .collect();
    let rows: Vec<(&str, &str, &str)> = names
        .iter()
        .map(|(id, spec)| (id.as_str(), "-", spec.as_str()))
        .collect();
    drafted(project, &rows);
    for (_, spec) in &names {
        child(project, spec, "draft");
    }
    enter(project, "approved");
}

/// Cada saída cabe no teto sem corte, e a de `--json` é um documento válido.
#[track_caller]
fn assert_fits(project: &Project, args: &[&str]) {
    let (_, stdout, stderr) = run(project, args);
    let size = stdout.chars().count();
    assert!(size > 0 && size <= OUTPUT_LIMIT, "{size}: {stderr}");
    assert!(!stdout.contains("Saída cortada"), "{args:?}");
    if args.contains(&"--json") {
        serde_json::from_str::<serde_json::Value>(&stdout).expect("JSON válido");
    }
}

#[test]
fn rnf03_saidas_de_spec_com_60_ids_cabem_no_teto() {
    let p = Project::new();
    large_spec(&p);
    for args in [
        &["spec", "next", "SPEC-001"][..],
        &["plan", "next", "SPEC-001"],
        &["spec", "ids", "SPEC-001"],
        &["spec", "ids", "SPEC-001", "--json"],
        &["spec", "impact", "SPEC-001", "--ids", "RF-01", "--json"],
        &["plan", "graph", "SPEC-001"],
        &["plan", "graph", "SPEC-001", "--json"],
    ] {
        assert_fits(&p, args);
    }
    let ids = passes(&p, &["spec", "ids", "SPEC-001", "--json"]);
    let value: serde_json::Value = serde_json::from_str(&ids).expect("JSON válido");
    assert_eq!(value["ids"].as_array().map(Vec::len), Some(60));
}

#[test]
fn rnf03_saidas_de_projeto_com_20_specs_cabem_no_teto() {
    let p = Project::new();
    large_project(&p);
    for args in [
        &["project", "next", "PRJ-001"][..],
        &["project", "next", "PRJ-001", "--json"],
        &["project", "candidates", "refine-project"],
        &["project", "candidates", "refine-project", "--json"],
        &["spec", "candidates", "refine-spec"],
        &["spec", "candidates", "refine-spec", "--json"],
    ] {
        assert_fits(&p, args);
    }
    let next = passes_json(&p, &["project", "next", "PRJ-001", "--json"]);
    assert_eq!(next["falta"].as_array().map(Vec::len), Some(20));
}

fn passes_json(project: &Project, args: &[&str]) -> serde_json::Value {
    let (_, stdout, stderr) = run(project, args);
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stderr}"))
}
