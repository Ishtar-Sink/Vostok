//! Quando o mapa de histórias é exigido e as regras dele no `plan validate` (SPEC-115, RF-05, RF-06, CT-02,
//! CT-04, CT-05, CB-01 e CB-04 a CB-07).

mod common;

use common::detail_fixture::{run, score, set_config, spec_and_plan, FACTS_HEADER};
use common::story_fixture::{
    chain, edit_plan, plan_body, project, set_map, spec_body, valid_criteria, Task,
};
use common::Project;

const VALIDATE: [&str; 3] = ["plan", "validate", "SPEC-001"];
const MISSING: &str = "o plano tem 4 tarefas, acima de 3, e não tem a seção \"Histórias\"; crie-a com: vostok plan stories propose SPEC-001";

fn scored(tasks: &[Task]) -> Project {
    let project = project(tasks);
    score(&project);
    project
}

#[track_caller]
fn refusal(project: &Project) -> (String, String) {
    let (ok, stdout, stderr) = run(project, &VALIDATE);
    assert!(!ok, "o plano foi aceito: {stdout}");
    (stdout, stderr)
}

#[track_caller]
fn refuses(project: &Project, problems: &[&str]) {
    let (_, stderr) = refusal(project);
    for problem in problems {
        let found = stderr.lines().any(|line| line == *problem);
        assert!(found, "sem a recusa: {problem}\n{stderr}");
    }
}

#[track_caller]
fn accepts(project: &Project) -> String {
    let (ok, stdout, stderr) = run(project, &VALIDATE);
    assert!(ok, "{stderr}");
    stdout
}

#[test]
fn required_map_is_asked_above_the_limit() {
    let project = scored(&chain(4));
    refuses(&project, &[MISSING]);
}

#[test]
fn required_follows_the_configured_limit() {
    let project = scored(&chain(4));
    refuses(&project, &[MISSING]);
    for limit in ["5", "0"] {
        set_config(&project, "story_threshold", limit);
        accepts(&project);
    }
    set_config(&project, "story_threshold", "muitos");
    let (stdout, stderr) = refusal(&project);
    assert!(stderr.lines().any(|line| line == MISSING), "{stderr}");
    let warning = "Aviso: story_threshold em config/tasks.yml vale 'muitos'";
    assert!(stdout.contains(warning), "{stdout}");
}

#[test]
fn required_is_skipped_for_created_tasks() {
    let project = scored(&chain(4));
    refuses(&project, &[MISSING]);
    let tasks = project.root().join("vostok/work/tasks/SPEC-001");
    std::fs::create_dir_all(tasks).unwrap();
    accepts(&project);
}

#[test]
fn required_is_skipped_for_legacy_and_extension_plans() {
    let project = scored(&chain(4));
    refuses(&project, &[MISSING]);
    edit_plan(
        &project,
        "spec: SPEC-001\n",
        "spec: SPEC-001\nextends: true\n",
    );
    accepts(&project);
    let rows: String = (1..=4)
        .map(|n| {
            format!("| TASK-{n:02} | Tarefa | Faz. | tarefa | - | - | RF-{n:02}, CT-{n:02} |\n")
        })
        .collect();
    let facts: String = (1..=4)
        .map(|n| format!("| TASK-{n:02} | 0 | 1 | não | não | não |\n"))
        .collect();
    let plan = format!("\n# Plano\n\n## Visão geral\n\nUm plano.\n\n## Tarefas\n\n| ID | Título | Descrição | Tipo | Nível | Dependências | Cobre |\n|---|---|---|---|---|---|---|\n{rows}\n## Fatos de esforço\n\n{FACTS_HEADER}\n{facts}");
    spec_and_plan(&project, "feature", &spec_body(4), &plan);
    score(&project);
    accepts(&project);
}

const FIRST: &str = "Exportar | Baixa a planilha | TASK-01, TASK-02";
const SECOND: &str = "Agendar | Chega sozinha | TASK-03, TASK-04";

/// Plano de `tasks` com o mapa e as colunas calculadas.
fn mapped(tasks: &[Task], stories: &[&str], criteria: &[String]) -> Project {
    let project = project(tasks);
    set_map(&project, stories, criteria);
    score(&project);
    project
}

fn four_tasks(stories: &[&str]) -> Project {
    mapped(&chain(4), stories, &valid_criteria(&["CT-01", "CT-03"]))
}

#[test]
fn rules_every_task_in_one_story() {
    let project = four_tasks(&[FIRST, "Agendar | Chega sozinha | TASK-02, TASK-03, TASK-09"]);
    let problems = [
        "TASK-04: fora das histórias",
        "TASK-02: em mais de uma história (STO-01, STO-02)",
        "STO-02: cita TASK-09, que não existe no plano",
    ];
    refuses(&project, &problems);
}

#[test]
fn rules_ids_titles_and_values() {
    let project = four_tasks(&[
        "- | Baixa a planilha | TASK-01, TASK-02",
        "Agendar | - | TASK-03, TASK-04",
    ]);
    let problems = [
        "STO-01: título sem preencher",
        "STO-02: valor sem preencher",
    ];
    refuses(&project, &problems);
    edit_plan(&project, "| STO-02 | Agendar |", "| STO-03 | Agendar |");
    let sequence =
        "IDs das histórias fora de sequência: a linha 2 tem \"STO-03\" (esperado STO-02)";
    refuses(&project, &[sequence]);
}

#[test]
fn rules_criteria_and_tests() {
    let row = |story: &str, tests: &str| format!("{story} | um dado | uma ação | um fim | {tests}");
    let criteria = [
        row("STO-01", "CT-09"),
        row("STO-01", "CT-03"),
        row("STO-01", "RF-01"),
        "STO-02 | um dado | - | um fim | CT-03".to_string(),
        row("STO-09", "CT-01"),
    ];
    let project = mapped(&chain(4), &[FIRST, SECOND], &criteria);
    let problems = [
        "STO-02: sem critério completo (Dado, Quando, Então e Testes) em \"Critérios das histórias\"",
        "STO-01: o teste CT-09 do critério não existe na spec",
        "STO-01: o teste CT-03 do critério não é coberto por tarefa da história",
        "STO-01: \"RF-01\" não é um teste; cite CT, PQ ou S da spec",
        "o critério cita a história STO-09, que não está no mapa",
    ];
    refuses(&project, &problems);
}

#[test]
fn rules_no_wait_on_a_later_story() {
    let mut tasks = chain(4);
    tasks[0].depends = "TASK-04";
    tasks[1].closes = "TASK-03";
    let criteria = valid_criteria(&["CT-01", "CT-03"]);
    let project = mapped(&tasks, &[FIRST, SECOND], &criteria);
    let problems = [
        "TASK-01 (STO-01) depende de TASK-04 (STO-02), de uma história posterior",
        "TASK-02 (STO-01) fecha depois de TASK-03 (STO-02), de uma história posterior",
    ];
    refuses(&project, &problems);
}

#[test]
fn rules_big_story_is_only_a_warning() {
    let story = "Exportar | Baixa a planilha | TASK-01, TASK-02, TASK-03, TASK-04";
    let project = mapped(&chain(4), &[story], &valid_criteria(&["CT-01"]));
    let stdout = accepts(&project);
    let warning = "Aviso: STO-01: 4 tarefas, acima do tamanho sugerido de 3";
    assert!(stdout.lines().any(|line| line == warning), "{stdout}");
}

#[test]
fn rules_apply_to_a_present_map_with_stories_off() {
    let project = four_tasks(&["- | Baixa a planilha | TASK-01, TASK-02", SECOND]);
    set_config(&project, "story_threshold", "0");
    refuses(&project, &["STO-01: título sem preencher"]);
}

/// O critério só aceita os IDs que a spec do tipo tem.
#[track_caller]
fn criteria_cite(kind: &str, section: &str, ids: [&'static str; 4], unknown: &str) {
    let project = Project::new();
    let rows: String = ids
        .iter()
        .map(|id| format!("| {id} | Um texto. | Outro texto. |\n"))
        .collect();
    let spec = format!("\n# Exemplo\n\n{section}\n|---|---|---|\n{rows}");
    let mut tasks = chain(4);
    for (task, id) in tasks.iter_mut().zip(ids) {
        task.covers = id;
    }
    spec_and_plan(&project, kind, &spec, &plan_body(&tasks));
    let criteria = valid_criteria(&[ids[0], unknown]);
    set_map(&project, &[FIRST, SECOND], &criteria);
    score(&project);
    let refusal = format!("STO-02: o teste {unknown} do critério não existe na spec");
    refuses(&project, &[&refusal]);
    edit_plan(&project, unknown, ids[2]);
    accepts(&project);
}

#[test]
fn rules_study_criteria_cite_the_question() {
    let section = "## Perguntas da investigação\n\n| ID | Pergunta | Como será respondida |";
    let ids = ["PQ-01", "PQ-02", "PQ-03", "PQ-04"];
    criteria_cite("study", section, ids, "PQ-09");
}

#[test]
fn rules_analysis_criteria_cite_the_conclusion() {
    let section = "## Síntese\n\nResumo.\n\n| ID | Conclusão | Baseada em |";
    criteria_cite(
        "analysis",
        section,
        ["S-01", "S-02", "S-03", "S-04"],
        "S-09",
    );
}
