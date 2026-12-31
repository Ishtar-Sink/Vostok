//! Proposta do mapa de histórias pela CLI (SPEC-115, RF-04, CT-03, CB-03, CB-04 e RN-12).

mod common;

use common::detail_fixture::{run, set_config};
use common::story_fixture::{chain, column, edit_plan, plan_text, project, Task};
use common::Project;

const PROPOSE: [&str; 4] = ["plan", "stories", "propose", "SPEC-001"];
const REPLACE: [&str; 5] = ["plan", "stories", "propose", "SPEC-001", "--replace"];
const TITLE: usize = 2;
const VALUE: usize = 3;
const TASKS: usize = 4;
const DEPENDS: usize = 5;

#[track_caller]
fn proposed(project: &Project, args: &[&str]) -> String {
    let (ok, stdout, stderr) = run(project, args);
    assert!(ok, "{stderr}");
    stdout
}

/// A seção "Histórias" inteira, do título até a próxima seção.
fn section(plan: &str) -> &str {
    let start = plan.find("## Histórias\n").expect("a seção existe");
    let length = plan[start + 3..].find("\n## ").expect("há outra seção");
    &plan[start..start + 3 + length]
}

fn seven_tasks() -> Vec<Task> {
    let mut tasks = chain(7);
    tasks[1].depends = "TASK-01";
    tasks[2].depends = "TASK-01";
    tasks[4].depends = "TASK-04";
    tasks[5].covers = "RF-06, CT-04, CT-06";
    tasks[6].depends = "TASK-06";
    tasks
}

#[test]
fn ct03_propose_dismisses_three_tasks() {
    let project = project(&chain(3));
    let before = plan_text(&project);
    let stdout = proposed(&project, &PROPOSE);
    let reason = "3 tarefas, até o limite de 3: o plano dispensa histórias e não mudou";
    assert!(stdout.contains(reason), "{stdout}");
    assert_eq!(plan_text(&project), before);
}

#[test]
fn ct03_propose_groups_seven_tasks_the_same_way() {
    let project = project(&seven_tasks());
    proposed(&project, &PROPOSE);
    let first = plan_text(&project);
    proposed(&project, &REPLACE);
    let second = plan_text(&project);
    assert_eq!(section(&first), section(&second));
    let expected = [
        ("STO-01", "TASK-01, TASK-02, TASK-03", "-"),
        ("STO-02", "TASK-04, TASK-05, TASK-06", "-"),
        ("STO-03", "TASK-07", "STO-02"),
    ];
    for (id, tasks, depends) in expected {
        assert_eq!(column(&second, id, TASKS), tasks, "{id}");
        assert_eq!(column(&second, id, DEPENDS), depends, "{id}");
        assert_eq!(column(&second, id, TITLE), "-", "{id}");
        assert_eq!(column(&second, id, VALUE), "-", "{id}");
        let criterion = format!("| {id} | - | - | - | - |\n");
        assert_eq!(section(&second).matches(&criterion).count(), 1, "{id}");
    }
    let order = ["## Tarefas", "## Histórias", "## Fatos de esforço"];
    let places = order.map(|title| second.find(title).expect(title));
    assert!(places.is_sorted(), "{places:?}");
}

#[test]
fn cb03_propose_again_asks_replace() {
    let project = project(&chain(4));
    proposed(&project, &PROPOSE);
    edit_plan(
        &project,
        "| STO-01 | - | - | TASK-01 |",
        "| STO-01 | Meu título | - | TASK-01 |",
    );
    let edited = plan_text(&project);
    let output = project.vostok().args(PROPOSE).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    let refusal = "já tem a seção \"Histórias\"; para refazê-la: vostok plan stories propose SPEC-001 --replace";
    assert!(stderr.contains(refusal), "{stderr}");
    assert_eq!(plan_text(&project), edited);
    proposed(&project, &REPLACE);
    assert!(!plan_text(&project).contains("Meu título"));
}

#[test]
fn cb04_propose_keeps_waiting_tasks_together() {
    let mut tasks = chain(4);
    tasks[0].closes = "TASK-04";
    tasks[1].depends = "TASK-01";
    tasks[2].depends = "TASK-02";
    tasks[3].depends = "TASK-03";
    let project = project(&tasks);
    let stdout = proposed(&project, &PROPOSE);
    let all = "TASK-01, TASK-02, TASK-03, TASK-04";
    assert_eq!(column(&plan_text(&project), "STO-01", TASKS), all);
    let warning = "Aviso: STO-01: 4 tarefas, acima do tamanho sugerido de 3";
    assert!(stdout.lines().any(|line| line == warning), "{stdout}");
}

#[test]
fn rn12_propose_leaves_the_extension_plan() {
    let project = project(&chain(4));
    edit_plan(
        &project,
        "spec: SPEC-001\n",
        "spec: SPEC-001\nextends: true\n",
    );
    let before = plan_text(&project);
    let stdout = proposed(&project, &PROPOSE);
    let reason = "o plano de extensão não recebe proposta de histórias; nada foi alterado";
    assert!(stdout.contains(reason), "{stdout}");
    assert_eq!(plan_text(&project), before);
}

#[test]
fn rn12_propose_leaves_the_plan_of_created_tasks() {
    let project = project(&chain(4));
    let tasks = project.root().join("vostok/work/tasks/SPEC-001");
    std::fs::create_dir_all(tasks).unwrap();
    let before = plan_text(&project);
    let stdout = proposed(&project, &PROPOSE);
    let reason = "as tarefas já foram criadas; o plano não recebe histórias e não mudou";
    assert!(stdout.contains(reason), "{stdout}");
    assert_eq!(plan_text(&project), before);
}

#[test]
fn cb01_propose_does_nothing_with_stories_off() {
    let project = project(&chain(4));
    proposed(&project, &PROPOSE);
    set_config(&project, "story_threshold", "0");
    let before = plan_text(&project);
    for args in [&PROPOSE[..], &REPLACE[..]] {
        let stdout = proposed(&project, args);
        let reason = "histórias desligadas (story_threshold 0); o plano não mudou";
        assert!(stdout.contains(reason), "{stdout}");
        assert_eq!(plan_text(&project), before);
    }
}
