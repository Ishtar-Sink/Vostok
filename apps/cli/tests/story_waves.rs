//! "Depende de" e ondas calculadas história por história (SPEC-115, RF-07, RF-08 e CT-06).

mod common;

use common::detail_fixture::{create_current_tasks, run, score, spec_and_plan, task_file};
use common::story_fixture::{
    chain, column, edit_plan, plan_body, plan_text, project, set_map, spec_body, valid_criteria,
    Task,
};
use common::Project;

const WAVE: usize = 9;
const DEPENDS: usize = 5;
const STORIES: [&str; 3] = [
    "Exportar | Baixa a planilha | TASK-01, TASK-02",
    "Agendar | Chega sozinha | TASK-03, TASK-04",
    "Enviar | Vai por e-mail | TASK-05, TASK-06",
];
const VALIDATE: [&str; 3] = ["plan", "validate", "SPEC-001"];

fn six_tasks() -> Vec<Task> {
    let mut tasks = chain(6);
    tasks[1].depends = "TASK-01";
    tasks[4].depends = "TASK-02";
    tasks[5].depends = "TASK-04";
    tasks
}

/// Põe as três histórias no plano e calcula as colunas.
fn map_and_score(project: &Project) {
    let criteria = valid_criteria(&["CT-01", "CT-03", "CT-05"]);
    set_map(project, &STORIES, &criteria);
    score(project);
}

fn mapped() -> Project {
    let project = project(&six_tasks());
    map_and_score(&project);
    project
}

#[test]
fn ct06_score_fills_depends_and_numbers_by_story() {
    let project = mapped();
    let plan = plan_text(&project);
    let waves = (1..=6).map(|n| column(&plan, &format!("TASK-{n:02}"), WAVE));
    assert_eq!(waves.collect::<Vec<_>>(), ["1", "2", "3", "3", "4", "4"]);
    let depends = (1..=3).map(|n| column(&plan, &format!("STO-{n:02}"), DEPENDS));
    let expected = ["-", "-", "STO-01, STO-02"];
    assert_eq!(depends.collect::<Vec<_>>(), expected);
    let criterion = "| STO-03 | um dado | uma ação | um resultado | CT-05 |";
    assert!(plan.contains(criterion), "{plan}");
    let (ok, _, stderr) = run(&project, &VALIDATE);
    assert!(ok, "{stderr}");
}

#[test]
fn ct06_shared_files_follow_the_story_waves() {
    let project = Project::new();
    let spec = format!("{}\n## Componentes afetados\n\n| Componente | Ação | Motivo |\n|---|---|---|\n| `src/a.rs` | alterar | Muda. |\n| `src/b.rs` | alterar | Muda. |\n", spec_body(6));
    let files = ["a", "b", "a", "b", "b", "b"];
    let rows: String = (1..)
        .zip(files)
        .map(|(n, file)| format!("| TASK-{n:02} | `src/{file}.rs` |\n"))
        .collect();
    let plan = format!("{}\n## Componentes por tarefa\n\n| ID | Componentes |\n|---|---|\n{rows}\n## Arquivos em comum por onda\n\n| Onda | Arquivo | Tarefas |\n|---|---|---|\n| - | - | - |\n", plan_body(&six_tasks()));
    spec_and_plan(&project, "feature", &spec, &plan);
    map_and_score(&project);
    let plan = plan_text(&project);
    let (_, table) = plan
        .split_once("## Arquivos em comum por onda\n")
        .expect("a seção existe");
    let shared: Vec<&str> = table
        .lines()
        .filter(|line| line.starts_with("| "))
        .collect();
    let expected = [
        "| Onda | Arquivo | Tarefas |",
        "| 4 | `src/b.rs` | TASK-05, TASK-06 |",
    ];
    assert_eq!(shared, expected);
}

#[test]
fn ct06_created_tasks_take_the_story_wave() {
    let project = mapped();
    create_current_tasks(&project);
    let state = task_file(&project, "TASK-03", "estado.yml");
    assert!(state.lines().any(|line| line == "wave: 3"), "{state}");
}

#[test]
fn rf07_validate_refuses_a_stale_depends_column() {
    let project = mapped();
    edit_plan(&project, "| STO-01, STO-02 |", "| - |");
    let (ok, _, stderr) = run(&project, &VALIDATE);
    assert!(!ok);
    let refusal = "\"Depende de\" da STO-03 está desatualizado (execute vostok plan score)";
    assert!(stderr.lines().any(|line| line == refusal), "{stderr}");
}

#[test]
fn rf07_score_refuses_a_map_row_with_an_extra_column() {
    let project = mapped();
    edit_plan(&project, "| Exportar |", "| CSV \\| XLSX |");
    let before = plan_text(&project);
    let refusal = "linha da seção \"Histórias\" com 6 colunas (esperado 5): | STO-01 | CSV \\| XLSX | Baixa a planilha | TASK-01, TASK-02 | - |";
    for args in [["plan", "score", "SPEC-001"], VALIDATE] {
        let (ok, _, stderr) = run(&project, &args);
        assert!(!ok, "{args:?}");
        assert!(stderr.lines().any(|line| line == refusal), "{stderr}");
        assert!(!stderr.contains("não existe no plano"), "{stderr}");
    }
    assert_eq!(plan_text(&project), before);
}
