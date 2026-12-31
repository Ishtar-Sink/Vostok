//! O plano de extensão leva cada tarefa nova a uma história nova ou ainda não aceita (SPEC-115, RF-25,
//! RN-12, CT-18, CB-17 e CB-18).

mod common;

use common::approval::shown_version;
use common::detail_fixture::{create_current_tasks, run, score, task_file};
use common::story_fixture::{
    create_tasks, created_with_stories, created_without_stories, decide, edit_plan, extend,
    plan_text, replan, set_rows, story_file, write_story, PLAN, STORIES_DIR,
};
use common::Project;

const VALIDATE: [&str; 3] = ["plan", "validate", "SPEC-001"];
const NEW_STORY: &str = "STO-03 | Enviar | Vai | TASK-05, TASK-06";
const NEW_CRITERION: &str = "STO-03 | um dado | uma ação | um fim | CT-05";
const OPEN_CRITERION: &str = "STO-02 | um dado | uma ação | um fim | CT-05";

fn owned(rows: &[&str]) -> Vec<String> {
    rows.iter().map(|row| row.to_string()).collect()
}

/// Põe o mapa no plano de extensão e calcula as colunas.
fn map(project: &Project, rows: &[&str], criteria: &[&str]) {
    set_rows(project, &owned(rows), &owned(criteria));
    score(project);
}

fn extended(rows: &[&str], criteria: &[&str]) -> Project {
    let project = created_with_stories();
    extend(&project);
    map(&project, rows, criteria);
    project
}

#[track_caller]
fn refuses(project: &Project, args: &[&str], problem: &str) {
    let (ok, stdout, stderr) = run(project, args);
    assert!(!ok, "aceito: {stdout}");
    let found = stderr.lines().any(|line| line.ends_with(problem));
    assert!(found, "sem a recusa: {problem}\n{stderr}");
}

#[track_caller]
fn has_line(text: &str, expected: &str) {
    assert!(text.lines().any(|line| line == expected), "{text}");
}

fn state(project: &Project, id: &str) -> String {
    task_file(project, id, "estado.yml")
}

#[test]
fn ct18_new_story_takes_the_next_id() {
    let project = extended(&[NEW_STORY], &[NEW_CRITERION]);
    has_line(&plan_text(&project), "first_story: STO-03");
    let first = story_file(&project, "STO-01");
    create_current_tasks(&project);
    let story = story_file(&project, "STO-03");
    has_line(&story, "order: 3");
    has_line(&story, "depends_on: [STO-01]");
    has_line(&state(&project, "TASK-05"), "story: STO-03");
    has_line(&state(&project, "TASK-05"), "wave: 3");
    assert_eq!(story_file(&project, "STO-01"), first);
    let (ok, _, stderr) = run(&project, &VALIDATE);
    assert!(ok, "{stderr}");
}

#[test]
fn ct18_open_story_receives_the_tasks() {
    let project = created_with_stories();
    decide(&project, "STO-02", "voided");
    let before = story_file(&project, "STO-02");
    extend(&project);
    map(
        &project,
        &["STO-02 | - | - | TASK-05, TASK-06"],
        &[OPEN_CRITERION],
    );
    let stdout = create_tasks(&project, &[]);
    has_line(&stdout, "Histórias atualizadas: STO-02");
    let after = story_file(&project, "STO-02");
    has_line(&after, "depends_on: [STO-01]");
    let tests: Vec<&str> = after
        .lines()
        .filter(|line| line.contains(" tests: "))
        .collect();
    assert_eq!(tests, ["    tests: [CT-03]", "    tests: [CT-05]"]);
    let decisions = |text: &str| text[text.find("decisions:").unwrap()..].to_string();
    assert_eq!(decisions(&after), decisions(&before));
    has_line(&state(&project, "TASK-06"), "story: STO-02");
}

#[test]
fn cb17_accepted_story_is_refused() {
    let project = created_with_stories();
    decide(&project, "STO-01", "accepted");
    let before = story_file(&project, "STO-01");
    extend(&project);
    map(&project, &["STO-01 | - | - | TASK-05, TASK-06"], &[]);
    let refusal =
        "STO-01: já aceita; leve TASK-05, TASK-06 a uma história nova (a partir de STO-03)";
    let create = ["plan", "approve", "create-tasks", "SPEC-001"];
    refuses(&project, &VALIDATE, refusal);
    refuses(&project, &create, refusal);
    assert!(state(&project, "TASK-05").is_empty());
    assert_eq!(story_file(&project, "STO-01"), before);
}

#[test]
fn rf25_extension_without_the_map_is_refused() {
    let project = created_with_stories();
    extend(&project);
    score(&project);
    let missing = "o plano de extensão de uma spec com histórias precisa da seção \"Histórias\": leve cada tarefa nova a uma história nova (a partir de STO-03) ou ainda não aceita";
    refuses(&project, &VALIDATE, missing);
    map(&project, &[NEW_STORY], &[NEW_CRITERION]);
    let version = shown_version(&project, &VALIDATE);
    let create = [
        "plan",
        "approve",
        "create-tasks",
        "SPEC-001",
        "--no-stories",
        "--version",
        &version,
    ];
    let refusal = "o plano estende uma spec com histórias; aprove-o sem --no-stories";
    refuses(&project, &create, refusal);
    assert!(state(&project, "TASK-05").is_empty());
}

#[test]
fn rf25_wrong_rows_are_refused() {
    let cases: [(&[&str], &[&str], &str); 5] = [
        (
            &["STO-05 | Enviar | Vai | TASK-05, TASK-06"],
            &["STO-05 | um dado | uma ação | um fim | CT-05"],
            "IDs das histórias fora de sequência: a linha 1 tem \"STO-05\" (esperado STO-03)",
        ),
        (
            &[
                "STO-03 | Enviar | Vai | TASK-05",
                "STO-02 | - | - | TASK-06",
            ],
            &[NEW_CRITERION],
            "STO-02: história já criada vem antes das novas, na ordem dos IDs",
        ),
        (
            &["STO-02 | Outro | - | TASK-05, TASK-06"],
            &[],
            "STO-02: título de história já criada não muda na extensão; deixe -",
        ),
        (
            &["STO-02 | - | - | TASK-05, TASK-06"],
            &["STO-02 | um dado | - | - | CT-05"],
            "STO-02: critério incompleto na extensão; complete-o ou apague a linha",
        ),
        (
            &[NEW_STORY],
            &[
                NEW_CRITERION,
                "STO-01 | um dado | uma ação | um fim | CT-05",
            ],
            "o critério cita a história STO-01, que não está no mapa",
        ),
    ];
    for (rows, criteria, refusal) in cases {
        refuses(&extended(rows, criteria), &VALIDATE, refusal);
    }
}

#[test]
fn rf25_new_task_does_not_wait_on_a_later_story() {
    let project = created_with_stories();
    extend(&project);
    edit_plan(&project, "| - | TASK-01 |", "| - | TASK-03 |");
    map(&project, &["STO-01 | - | - | TASK-05, TASK-06"], &[]);
    let refusal = "TASK-05 (STO-01) depende de TASK-03 (STO-02), de uma história posterior";
    refuses(&project, &VALIDATE, refusal);
}

#[test]
fn rn12_spec_without_stories_stays_without() {
    let project = created_without_stories();
    extend(&project);
    assert!(!plan_text(&project).contains("first_story"));
    map(&project, &[NEW_STORY], &[NEW_CRITERION]);
    let refusal =
        "a spec SPEC-001 não tem histórias; o plano de extensão não recebe a seção \"Histórias\"";
    refuses(&project, &VALIDATE, refusal);
    extend(&project);
    score(&project);
    create_current_tasks(&project);
    assert!(!project.root().join(STORIES_DIR).exists());
    let created = state(&project, "TASK-05");
    assert!(created.contains("wave: 2\n"), "{created}");
    assert!(!created.contains("story:"), "{created}");
}

#[test]
fn cb18_missing_or_broken_story_file_stops() {
    let project = created_with_stories();
    let first = story_file(&project, "STO-01");
    let second = story_file(&project, "STO-02");
    let path = project.root().join(STORIES_DIR).join("STO-02.yml");
    let missing = |args: &[&str]| {
        let (ok, _, stderr) = run(&project, args);
        assert!(!ok);
        assert!(stderr.contains("arquivo de história ausente:"), "{stderr}");
        assert!(stderr.contains("historias/STO-02.yml"), "{stderr}");
        assert_eq!(story_file(&project, "STO-01"), first);
    };
    replan(&project, 6);
    std::fs::remove_file(&path).unwrap();
    missing(&["plan", "extend", "SPEC-001"]);
    assert!(!project.root().join(PLAN).exists());

    write_story(&project, "STO-02", &second.replace("decisions: []\n", ""));
    let (ok, _, stderr) = run(&project, &["plan", "extend", "SPEC-001"]);
    assert!(!ok);
    assert!(stderr.contains("arquivo de história ilegível:"), "{stderr}");
    assert!(stderr.contains("(falta \"decisions\")"), "{stderr}");

    write_story(&project, "STO-02", &second);
    extend(&project);
    std::fs::remove_file(&path).unwrap();
    missing(&VALIDATE);
}

#[test]
fn rf25_repeated_approval_changes_nothing_else() {
    let rows = [
        "STO-02 | - | - | TASK-05",
        "STO-03 | Enviar | Vai | TASK-06",
    ];
    let last = "STO-03 | um dado | uma ação | um fim | CT-06";
    let project = extended(&rows, &[OPEN_CRITERION, last]);
    create_current_tasks(&project);
    let open = story_file(&project, "STO-02");
    let new = story_file(&project, "STO-03");
    for id in ["TASK-05", "TASK-06"] {
        let folder = project.root().join("vostok/work/tasks/SPEC-001").join(id);
        std::fs::remove_dir_all(folder).unwrap();
    }
    edit_plan(&project, "| Enviar |", "| Entregar |");
    score(&project);
    create_current_tasks(&project);
    assert_eq!(story_file(&project, "STO-02"), open);
    let renamed = new.replace("title: \"Enviar\"", "title: \"Entregar\"");
    assert_ne!(renamed, new);
    assert_eq!(story_file(&project, "STO-03"), renamed);
}

#[test]
fn rf25_size_warning_counts_the_created_tasks() {
    let project = extended(&["STO-02 | - | - | TASK-05, TASK-06"], &[OPEN_CRITERION]);
    let (ok, stdout, stderr) = run(&project, &VALIDATE);
    assert!(ok, "{stderr}");
    let warning = "Aviso: STO-02: 4 tarefas, acima do tamanho sugerido de 3";
    has_line(&stdout, warning);
}
