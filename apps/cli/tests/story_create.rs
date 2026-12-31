//! A aprovação do plano cria as histórias com as tarefas, ou as dispensa (SPEC-115, RF-09, RF-10, CT-07,
//! CT-08 e CB-08).

mod common;

use common::detail_fixture::{score, task_file};
use common::story_fixture::{
    chain, create_tasks, project, set_map, six_tasks, story_file, valid_criteria, STORIES,
    STORIES_DIR,
};
use common::Project;

const FIRST_STORY: &str = r#"id: STO-01
order: 1
title: "Exportar"
value: "Baixa a planilha"
depends_on: []
criteria:
  - given: "um dado"
    when: "uma ação"
    then: "um resultado"
    tests: [CT-01]
decisions: []
"#;
const WITHOUT_STORIES: &str = "Criadas sem histórias";

fn mapped() -> Project {
    let project = project(&six_tasks());
    let criteria = valid_criteria(&["CT-01", "CT-03", "CT-05"]);
    set_map(&project, &STORIES, &criteria);
    score(&project);
    project
}

/// Valor de `key` no estado de cada tarefa; vazio quando a chave não existe.
fn states(project: &Project, count: usize, key: &str) -> Vec<String> {
    let prefix = format!("{key}: ");
    (1..=count)
        .map(|n| {
            let state = task_file(project, &format!("TASK-{n:02}"), "estado.yml");
            assert!(!state.is_empty(), "TASK-{n:02} não foi criada");
            let line = state.lines().find_map(|line| line.strip_prefix(&prefix));
            line.unwrap_or_default().to_string()
        })
        .collect()
}

#[track_caller]
fn has_no_stories(project: &Project, count: usize) {
    assert!(!project.root().join(STORIES_DIR).exists());
    assert_eq!(states(project, count, "story"), vec![""; count]);
}

#[test]
fn ct07_create_writes_one_file_per_story() {
    let project = mapped();
    let stdout = create_tasks(&project, &[]);
    let created = "Histórias criadas: STO-01, STO-02, STO-03";
    assert!(stdout.lines().any(|line| line == created), "{stdout}");
    assert_eq!(story_file(&project, "STO-01"), FIRST_STORY);
    assert!(!story_file(&project, "STO-02").is_empty());
    let last = story_file(&project, "STO-03");
    let depends = "depends_on: [STO-01, STO-02]";
    assert!(last.lines().any(|line| line == depends), "{last}");
    let expected = ["STO-01", "STO-01", "STO-02", "STO-02", "STO-03", "STO-03"];
    assert_eq!(states(&project, 6, "story"), expected);
}

#[test]
fn ct08_create_without_stories_numbers_by_dependencies() {
    let project = mapped();
    let stdout = create_tasks(&project, &["--no-stories"]);
    assert_eq!(states(&project, 6, "wave"), ["1", "2", "1", "1", "3", "2"]);
    assert_eq!(states(&project, 6, "covers")[4], "[RF-05, CT-05]");
    has_no_stories(&project, 6);
    let waves = "Criadas sem histórias; ondas: TASK-01 1, TASK-02 2, TASK-03 1, TASK-04 1, TASK-05 3, TASK-06 2";
    assert!(stdout.lines().any(|line| line == waves), "{stdout}");
}

#[test]
fn cb08_no_stories_is_accepted_without_a_map() {
    let project = project(&chain(3));
    score(&project);
    let stdout = create_tasks(&project, &["--no-stories"]);
    has_no_stories(&project, 3);
    assert!(!stdout.contains(WITHOUT_STORIES), "{stdout}");
}

#[test]
fn rf09_blank_criterion_row_is_not_written() {
    let project = project(&six_tasks());
    let mut criteria = valid_criteria(&["CT-01", "CT-03", "CT-05"]);
    criteria.push("STO-01 | - | - | - | -".to_string());
    set_map(&project, &STORIES, &criteria);
    score(&project);
    create_tasks(&project, &[]);
    assert_eq!(story_file(&project, "STO-01"), FIRST_STORY);
}
