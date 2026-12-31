//! Spec e plano de N tarefas com o mapa de histórias (SPEC-115).

use super::detail_fixture::{spec_and_plan, write_file, FACTS_HEADER};
use super::Project;

pub const PLAN: &str = "vostok/work/plans/SPEC-001.md";
const MAP_START: &str = "## Histórias\n";
const FACTS_START: &str = "## Fatos de esforço\n";

/// Colunas da tarefa; o ID vem da posição na lista.
pub struct Task {
    pub depends: &'static str,
    pub closes: &'static str,
    pub covers: &'static str,
}

const COVERS: [&str; 7] = [
    "RF-01, CT-01",
    "RF-02, CT-02",
    "RF-03, CT-03",
    "RF-04, CT-04",
    "RF-05, CT-05",
    "RF-06, CT-06",
    "RF-07, CT-07",
];

/// `count` tarefas sem dependência, cada uma com o próprio requisito e caso de teste.
pub fn chain(count: usize) -> Vec<Task> {
    let task = |covers: &&'static str| Task {
        depends: "-",
        closes: "-",
        covers,
    };
    COVERS[..count].iter().map(task).collect()
}

fn numbered(count: usize, row: impl Fn(usize) -> String) -> String {
    (1..=count).map(row).collect()
}

pub fn spec_body(count: usize) -> String {
    let requirements = numbered(count, |n| format!("| RF-{n:02} | Requisito {n}. |\n"));
    let tests = numbered(count, |n| {
        format!("| CT-{n:02} | Caso. | Rodar. | Ok. | RF-{n:02} |\n")
    });
    format!("\n# Exemplo\n\n## Requisitos funcionais\n\n| ID | Requisito |\n|---|---|\n{requirements}\n## Casos de teste\n\n| ID | Cenário | Passos | Resultado esperado | Requisitos |\n|---|---|---|---|---|\n{tests}")
}

pub fn plan_body(tasks: &[Task]) -> String {
    let rows = numbered(tasks.len(), |n| {
        let task = &tasks[n - 1];
        format!(
            "| TASK-{n:02} | Tarefa {n} | Faz. | tarefa | desenvolvedor | - | {} | {} | - | {} |\n",
            task.depends, task.closes, task.covers
        )
    });
    let facts = numbered(tasks.len(), |n| {
        format!("| TASK-{n:02} | 0 | 1 | não | não | não |\n")
    });
    format!("\n# Plano\n\n## Visão geral\n\nUm plano.\n\n## Tarefas\n\n| ID | Título | Descrição | Tipo | Persona | Perfil | Dependências | Fecha depois de | Onda | Cobre |\n|---|---|---|---|---|---|---|---|---|---|\n{rows}\n{FACTS_START}\n{FACTS_HEADER}\n{facts}")
}

/// Spec `feature` aprovada com o plano das tarefas, sem pontuação nem mapa.
pub fn project(tasks: &[Task]) -> Project {
    let project = Project::new();
    spec_and_plan(
        &project,
        "feature",
        &spec_body(tasks.len()),
        &plan_body(tasks),
    );
    project
}

pub fn plan_text(project: &Project) -> String {
    std::fs::read_to_string(project.root().join(PLAN)).unwrap()
}

/// Grava o mapa, no lugar do que houver. Cada história é `Título | Valor | Tarefas`.
pub fn set_map(project: &Project, stories: &[&str], criteria: &[String]) {
    let rows = numbered(stories.len(), |n| {
        format!("| STO-{n:02} | {} | - |\n", stories[n - 1])
    });
    let criteria: String = criteria.iter().map(|row| format!("| {row} |\n")).collect();
    let map = format!("{MAP_START}\nA ordem das linhas é a ordem de valor.\n\n| ID | Título | Valor | Tarefas | Depende de |\n|---|---|---|---|---|\n{rows}\n### Critérios das histórias\n\n| História | Dado | Quando | Então | Testes |\n|---|---|---|---|---|\n{criteria}\n");
    let text = plan_text(project);
    let facts = text.find(FACTS_START).expect("o plano tem os fatos");
    let start = text.find(MAP_START).unwrap_or(facts);
    write_file(
        project,
        PLAN,
        &format!("{}{map}{}", &text[..start], &text[facts..]),
    );
}

/// Um critério completo por história, na ordem, com o teste de `tests`.
pub fn valid_criteria(tests: &[&str]) -> Vec<String> {
    (1..)
        .zip(tests)
        .map(|(n, test)| format!("STO-{n:02} | um dado | uma ação | um resultado | {test}"))
        .collect()
}

/// Célula `cell`, a partir de 1, da linha que começa com o ID.
pub fn column(plan: &str, id: &str, cell: usize) -> String {
    let start = format!("| {id} |");
    let row = plan
        .lines()
        .find(|line| line.starts_with(&start))
        .unwrap_or_else(|| panic!("linha ausente: {id}\n{plan}"));
    row.split('|').nth(cell).unwrap().trim().to_string()
}

/// Troca um trecho do plano, que precisa estar nele uma vez.
pub fn edit_plan(project: &Project, from: &str, to: &str) {
    let text = plan_text(project);
    assert_eq!(text.matches(from).count(), 1, "{from}\n{text}");
    write_file(project, PLAN, &text.replace(from, to));
}
