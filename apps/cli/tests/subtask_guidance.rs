//! Orientação para dividir a tarefa em subtarefas e executar cada uma (SPEC-116: RF-16, CT-24).

mod common;
mod quick_fixture;

use common::detail_fixture::{create_tasks, profile_plan, score, spec_and_plan, write_file};
use common::Project;
use quick_fixture::{assert_has, exits};
use vostok::embedded;

const SPLIT_CONDITION: &str = "mais de um ciclo de teste";
const SPLIT_TITLE: &str = "## Divisão em subtarefas";
const CHECK_FIRST: &str = "antes de mudar qualquer arquivo";
const RED: &str = "vostok task subtask red";
const GREEN: &str = "vostok task subtask green";
const DELIVERY_FLAG: &str = "--delivery \"<frase>\"";
const RULE: [&str; 7] = [
    SPLIT_CONDITION,
    "### Subtarefas",
    "SUB-",
    "`Teste:`",
    "`Prova:`",
    "`Passos:`",
    RED,
];
const SKILLS: [&str; 4] = ["approve-plan", "adjust-task", "create-task", "execute-task"];
const FORMATS: &str = "skills/default/approve-plan/references/formatos.md";
const SPEC_BRIEF: [&str; 5] = ["task", "detail", "brief", "SPEC-001", "TASK-01"];
const SPEC_BODY: &str = "\n# Exemplo\n\n## Requisitos funcionais\n\n| ID | Requisito |\n|---|---|\n| RF-01 | O comando soma. |\n";

#[track_caller]
fn assert_teaches(owner: &str, text: &str) {
    for snippet in RULE.into_iter().chain([GREEN]) {
        assert!(text.contains(snippet), "{owner}: falta `{snippet}`");
    }
    let rule = &text[text.find(SPLIT_CONDITION).unwrap()..];
    let red = rule.find(RED);
    let green = rule.find(GREEN);
    assert!(
        red.is_some() && red < green,
        "{owner}: `{RED}` deve vir antes de `{GREEN}` depois da regra"
    );
}

fn embedded_text(path: &str) -> String {
    let bytes = embedded::file(path).unwrap_or_else(|| panic!("{path} não embutido"));
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn skill(name: &str) -> String {
    embedded_text(&format!("skills/default/{name}/SKILL.md"))
}

fn spec_project() -> Project {
    let project = Project::new();
    let plan = profile_plan(
        "| TASK-01 | Tarefa TASK-01 | Faz. | tarefa | desenvolvedor | - | - | RF-01 |",
        "| TASK-01 | 0 | 2 | sim | não | não |",
    );
    spec_and_plan(&project, "improvement", SPEC_BODY, &plan);
    score(&project);
    create_tasks(&project);
    project
}

#[test]
fn ct24_spec_brief_teaches_the_split() {
    let project = spec_project();
    let (stdout, _) = exits(&project, &SPEC_BRIEF, 0);
    assert_teaches("brief da tarefa de spec", &stdout);
    for snippet in [
        SPLIT_TITLE,
        CHECK_FIRST,
        "menos os de `Descrição:`, `Motivo:`",
        "`Descrição:` (obrigatória",
        "--delivery \"<frase>\"",
    ] {
        assert_has(&stdout, snippet);
    }
}

#[test]
fn ct24_quick_brief_teaches_the_split() {
    let project = Project::new();
    exits(
        &project,
        &["task", "new", "Titulo", "--request", "Pedido"],
        0,
    );
    let (stdout, _) = exits(&project, &["task", "detail", "brief", "QT-001"], 0);
    assert_teaches("brief da avulsa", &stdout);
}

#[test]
fn ct24_single_file_brief_omits_the_split() {
    let project = spec_project();
    let folder = "vostok/work/tasks/SPEC-001/TASK-01";
    std::fs::remove_dir_all(project.root().join(folder)).unwrap();
    write_file(
        &project,
        &format!("{folder}.md"),
        "---\nid: TASK-01\nspec: SPEC-001\ncovers: [RF-01]\nstatus: pending\n---\n",
    );
    let (stdout, _) = exits(&project, &SPEC_BRIEF, 0);
    assert_has(&stdout, "| RF-01 | O comando soma. |");
    assert!(
        !stdout.contains(SPLIT_TITLE),
        "o arquivo único não aceita subtarefas:\n{stdout}"
    );
}

#[test]
fn ct24_the_four_skills_teach_the_split() {
    for name in SKILLS {
        assert_teaches(name, &skill(name));
    }
}

#[test]
fn ct24_execute_task_skill_orders_one_subtask_at_a_time() {
    let content = skill("execute-task");
    assert_has(&content, "no lugar de implementar primeiro todos os testes");
    assert_has(&content, CHECK_FIRST);
}

#[test]
fn ct24_adjust_task_says_what_the_adjustment_keeps() {
    let content = skill("adjust-task");
    assert_has(&content, "a subtarefa com a mesma prova segue pronta");
    assert_has(&content, "a devolve ao início");
}

#[test]
fn ct24_formats_show_the_list() {
    let content = embedded_text(FORMATS);
    assert_teaches(FORMATS, &content);
    assert_has(&content, "`Motivo:`");
    assert_has(&content, "Arquivos do teste:");
}

#[test]
fn ct24_glossary_has_the_term() {
    let project = Project::new();
    let (stdout, _) = exits(&project, &["context", "load"], 0);
    assert!(
        stdout.lines().any(|line| line.starts_with("| Subtarefa |")),
        "falta o termo no glossário:\n{stdout}"
    );
}

#[test]
fn ct16_subtask_description_is_required() {
    for name in ["approve-plan", "adjust-task", "create-task"] {
        assert_has(&skill(name), "`Descrição:` (obrigatória");
    }
    let formats = embedded_text(FORMATS);
    assert_has(&formats, "`Descrição:` (obrigatória");
    assert_has(&formats, "- Descrição: ");
}

#[test]
fn ct16_subtask_green_passes_the_delivery() {
    for name in SKILLS {
        assert_has(&skill(name), DELIVERY_FLAG);
    }
    assert_has(&embedded_text(FORMATS), DELIVERY_FLAG);
    assert_has(&skill("adjust-task"), "a nova entra pendente");
}

#[test]
fn ct16_subtask_delivery_text_reuses_the_phrases() {
    for name in ["execute-task", "finish-task"] {
        let content = skill(name);
        let line = content
            .lines()
            .find(|line| line.contains("frases de entrega das subtarefas"))
            .unwrap_or_else(|| panic!("{name}: falta o uso das frases de entrega"));
        assert_has(line, "--json`, campo `entrega`");
    }
}

#[test]
fn ct16_subtask_glossary_describes_it() {
    let glossary = embedded_text("context/glossario.md");
    let term = glossary
        .lines()
        .find(|line| line.starts_with("| Subtarefa |"))
        .unwrap_or_else(|| panic!("falta o termo no glossário"));
    assert_has(term, "descrição");
    assert_has(term, "frase do que entregou");
}
