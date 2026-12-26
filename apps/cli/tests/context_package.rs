//! Contexto obrigatório e mapas do pacote enxutos (SPEC-106: CT-01, CT-17, RF-17, RNF-03).

mod common;

use common::Project;
use vostok::embedded;

const LIMIT: usize = vostok::output_budget::OUTPUT_LIMIT;
/// Tamanho de caminho parecido com o das pastas temporárias do macOS e de projetos aninhados.
const LONG_PATH: usize = 200;
const FORMATS: &str = "skills/default/approve-plan/references/formatos.md";
const PLAN_FORMATS: &str = "skills/default/plan-tasks/references/formatos.md";
const TRIMMED_SKILLS: [&str; 13] = [
    "adjust-plan",
    "adjust-project",
    "adjust-spec",
    "adjust-task",
    "approve-plan",
    "create-project",
    "decompose-project",
    "finalize-spec",
    "finish-task",
    "plan-tasks",
    "refine-project",
    "refine-spec",
    "review-evidence",
];

fn stdout_of(project: &Project, args: &[&str]) -> String {
    let out = project
        .vostok()
        .args(args)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(out).expect("stdout em UTF-8")
}

fn embedded_text(path: &str) -> String {
    String::from_utf8(
        embedded::file(path)
            .unwrap_or_else(|| panic!("{path} não embutido"))
            .to_vec(),
    )
    .expect("UTF-8")
}

#[test]
fn ct01_required_context_has_the_glossary_and_not_the_catalog() {
    let project = Project::new();
    let out = stdout_of(&project, &["context", "load"]);
    assert!(out.contains("--- arquivo: context/glossario.md ---"));
    assert!(!out.contains("--- arquivo: context/skill-catalog.md ---"));
    let count = out.chars().count();
    assert!(count < LIMIT, "contexto obrigatório com {count} caracteres");
    let catalog = stdout_of(&project, &["context", "load", "context/skill-catalog.md"]);
    assert!(catalog.contains("--- arquivo: context/skill-catalog.md ---"));
    assert!(catalog.contains("| approve-plan |"));
}

#[test]
fn rf17_skill_maps_leave_out_the_required_items() {
    let project = Project::new();
    for skill in TRIMMED_SKILLS {
        let out = stdout_of(&project, &["context", "load", "--skill", skill]);
        assert!(out.contains("# Contexto adicional"), "{skill}");
        assert!(
            !out.contains("--- arquivo: rules/agent/writing.md ---"),
            "{skill}"
        );
        assert!(
            !out.contains("--- arquivo: context/glossario.md ---"),
            "{skill}"
        );
    }
}

#[test]
fn ct17_adjust_task_and_approve_plan_load_the_formats() {
    let project = Project::new();
    for skill in ["adjust-task", "approve-plan"] {
        let out = stdout_of(&project, &["context", "load", "--skill", skill]);
        assert!(
            out.contains(&format!("--- arquivo: {FORMATS} ---")),
            "{skill}"
        );
        assert!(out.contains("`#{TASK_BASELINE}`"), "{skill}");
        if skill == "adjust-task" {
            assert!(!out.contains("--- arquivo: skills/default/approve-plan/SKILL.md ---"));
        }
    }
}

#[test]
fn ct17_step_four_points_to_the_formats() {
    let plan = embedded_text("skills/default/approve-plan/SKILL.md");
    assert!(plan.contains("references/formatos.md"));
    assert!(!plan.contains("**`#{TASK_EVIDENCE}`:**"));
    let adjust = embedded_text("skills/default/adjust-task/SKILL.md");
    assert!(adjust.contains("approve-plan/references/formatos.md"));
    assert!(!adjust.contains("passo 4 da skill [approve-plan]"));
    let formats = embedded_text(FORMATS);
    for item in [
        "`#{TASK_READ}`",
        "`#{TASK_CHANGE}`",
        "`#{TASK_STEPS}`",
        "`#{TASK_BASELINE}`",
        "`#{TASK_VERIFY}`",
        "`#{TASK_EVIDENCE}`",
        "`#{TASK_DONE}`",
        "**Forma do técnico:**",
    ] {
        assert!(formats.contains(item), "{item}");
    }
}

#[test]
fn formats_fit_the_maps_that_load_them() {
    let project = Project::new();
    for skill in ["adjust-task", "approve-plan"] {
        let out = stdout_of(&project, &["context", "load", "--skill", skill]);
        let count = out.chars().count();
        assert!(count < LIMIT, "{skill} com {count} caracteres");
    }
}

#[test]
fn ct27_plan_tasks_formats_live_in_references() {
    let formats = embedded_text(PLAN_FORMATS);
    for item in [
        "## Tabela de tarefas",
        "## Tabela de personas",
        "## Tabela de componentes",
        "## Tabela de fatos",
        "## Resumo do plano",
        "| TASK-01 | Título curto | O que a tarefa entrega, em uma frase. |",
    ] {
        assert!(formats.contains(item), "{item}");
    }
    let plan = embedded_text("skills/default/plan-tasks/SKILL.md");
    for gone in ["### Tabela de", "](#tabela-de-", "](#resumo-do-plano)"] {
        assert!(!plan.contains(gone), "{gone}");
    }
    for anchor in [
        "tabela-de-tarefas",
        "tabela-de-personas",
        "tabela-de-componentes",
        "tabela-de-fatos",
        "resumo-do-plano",
    ] {
        let link = format!("(references/formatos.md#{anchor})");
        assert!(plan.contains(&link), "{link}");
    }
    let adjust = embedded_text("skills/default/adjust-plan/SKILL.md");
    assert!(adjust.contains("(../plan-tasks/references/formatos.md)"));
    assert!(!adjust.contains("\"Formatos de resposta\" da skill [plan-tasks]"));
    assert!(!adjust.contains("formato \"Resumo do plano\" da skill"));
}

#[test]
fn ct27_adjust_plan_map_loads_the_plan_tasks_formats() {
    let project = Project::new();
    let out = stdout_of(&project, &["context", "load", "--skill", "adjust-plan"]);
    assert!(out.contains(&format!("--- arquivo: {PLAN_FORMATS} ---")));
    assert!(out.contains("## Tabela de fatos"));
    assert!(!out.contains("--- arquivo: skills/default/plan-tasks/SKILL.md ---"));
    assert!(!out.contains("(parte "));
    let count = out.chars().count();
    assert!(count < LIMIT, "adjust-plan com {count} caracteres");
}

#[test]
fn package_maps_fit_in_one_part_on_a_long_project_path() {
    let base = tempfile::TempDir::new().expect("criar pasta temporária");
    let missing = LONG_PATH.saturating_sub(base.path().as_os_str().len());
    let root = base.path().join("p".repeat(missing));
    embedded::extract_to(&root.join("vostok")).expect("extrair o harness");
    for skill in TRIMMED_SKILLS {
        let out = common::vostok_at(&root)
            .args(["context", "load", "--skill", skill])
            .output()
            .expect("executar o vostok");
        let text = String::from_utf8(out.stdout).expect("stdout em UTF-8");
        assert!(out.status.success(), "{skill}");
        assert!(!text.contains("(parte "), "{skill} saiu em partes");
    }
}
