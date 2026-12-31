//! Spec e plano de N tarefas com o mapa de histórias (SPEC-115).

use super::approval::approve_shown;
use super::detail_fixture::{
    extension_components, extension_facts, extension_plan, extension_row, score, spec_and_plan,
    spec_with_status, write_file, FACTS_HEADER,
};
use super::Project;

pub const PLAN: &str = "vostok/work/plans/SPEC-001.md";
pub const STORIES_DIR: &str = "vostok/work/tasks/SPEC-001/historias";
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

/// Três histórias para as tarefas de `six_tasks`.
pub const STORIES: [&str; 3] = [
    "Exportar | Baixa a planilha | TASK-01, TASK-02",
    "Agendar | Chega sozinha | TASK-03, TASK-04",
    "Enviar | Vai por e-mail | TASK-05, TASK-06",
];

/// Seis tarefas em que a terceira história depende das duas primeiras.
pub fn six_tasks() -> Vec<Task> {
    let mut tasks = chain(6);
    tasks[1].depends = "TASK-01";
    tasks[4].depends = "TASK-02";
    tasks[5].depends = "TASK-04";
    tasks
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
    let rows: Vec<String> = (1..)
        .zip(stories)
        .map(|(n, story)| format!("STO-{n:02} | {story}"))
        .collect();
    set_rows(project, &rows, criteria);
}

/// Como `set_map`, com o ID em cada linha: `STO-NN | Título | Valor | Tarefas`.
pub fn set_rows(project: &Project, rows: &[String], criteria: &[String]) {
    let rows: String = rows.iter().map(|row| format!("| {row} | - |\n")).collect();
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

/// Conteúdo do arquivo da história, vazio se não existir.
pub fn story_file(project: &Project, id: &str) -> String {
    std::fs::read_to_string(project.root().join(STORIES_DIR).join(format!("{id}.yml")))
        .unwrap_or_default()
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

/// Quatro tarefas criadas com duas histórias, a `STO-01` e a `STO-02`.
pub fn created_with_stories() -> Project {
    created(&[])
}

/// As mesmas tarefas de `created_with_stories`, criadas com `--no-stories`.
pub fn created_without_stories() -> Project {
    created(&["--no-stories"])
}

/// Aprova o plano mostrado e devolve a saída do comando.
pub fn create_tasks(project: &Project, options: &[&str]) -> String {
    let create = [&["plan", "approve", "create-tasks", "SPEC-001"], options].concat();
    let result = approve_shown(project, &["plan", "validate", "SPEC-001"], &create).success();
    String::from_utf8(result.get_output().stdout.clone()).unwrap()
}

fn created(options: &[&str]) -> Project {
    let project = project(&chain(4));
    let stories = [
        "Exportar | Baixa | TASK-01, TASK-02",
        "Agendar | Chega | TASK-03, TASK-04",
    ];
    set_map(&project, &stories, &valid_criteria(&["CT-01", "CT-03"]));
    score(&project);
    create_tasks(&project, options);
    project
}

/// A spec planejada com `count` requisitos e sem plano aberto.
pub fn replan(project: &Project, count: usize) {
    let plan = project.root().join(PLAN);
    if plan.exists() {
        std::fs::remove_file(plan).unwrap();
    }
    spec_with_status(project, "planned", &spec_body(count), &[]);
}

/// Plano de extensão com a TASK-05, que depende da TASK-01, e a TASK-06.
pub fn extend(project: &Project) {
    replan(project, 6);
    let rows = [
        extension_row("TASK-05", "TASK-01", "RF-05, CT-05"),
        extension_row("TASK-06", "-", "RF-06, CT-06"),
    ]
    .join("\n");
    let ids = ["TASK-05", "TASK-06"];
    extension_plan(
        project,
        &rows,
        &extension_facts(&ids),
        &extension_components(&ids),
    );
}

pub fn write_story(project: &Project, id: &str, content: &str) {
    write_file(project, &format!("{STORIES_DIR}/{id}.yml"), content);
}

/// Grava no arquivo da história uma decisão com o resultado.
pub fn decide(project: &Project, id: &str, result: &str) {
    let decision = format!("decisions:\n  - result: {result}\n    at: 2027-01-10T12:00:00Z\n    version: 4be1c09a\n    origin: chat\n    words: \"ok\"\n    tasks: []");
    let content = story_file(project, id);
    assert!(content.contains("decisions: []"), "{content}");
    write_story(project, id, &content.replace("decisions: []", &decision));
}

fn task_part(task: &str, name: &str) -> String {
    format!("vostok/work/tasks/SPEC-001/{task}/{name}")
}

/// Troca a verificação da tarefa por uma só com as evidências de `items`.
pub fn evidences(project: &Project, task: &str, items: &str) {
    let content = format!("### Evidências\n\n{items}\n");
    write_file(project, &task_part(task, "verificacao.md"), &content);
}

pub fn evidence_file(project: &Project, task: &str, name: &str, content: &str) {
    let path = task_part(task, &format!("evidencias/{name}"));
    write_file(project, &path, content);
}

/// Grava as conferências da tarefa. Cada linha é `(ID, arquivo, estado, origem, conteúdo conferido)`.
pub fn reviews(project: &Project, task: &str, rows: &[(&str, &str, &str, &str, &str)]) {
    let mut text = "| ID | Arquivo | Estado | sha256 | Data | Origem | Texto | Marcas |\n|---|---|---|---|---|---|---|---|\n".to_string();
    for (id, file, state, origin, content) in rows {
        let hash = vostok::support::sha256_hex(content.as_bytes());
        text.push_str(&format!(
            "| {id} | {file} | {state} | {hash} | 2027-01-10T12:00:00Z | {origin} | ok |  |\n"
        ));
    }
    write_file(project, &task_part(task, "conferencias.md"), &text);
}
