//! Nível história entre a spec e a tarefa e os limites que decidem quando há histórias (SPEC-115,
//! RF-01 a RF-03, CT-01, CB-02 e CB-31).

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{vostok_at, Project};
use serde_json::json;
use tempfile::TempDir;
use vostok::commands::project::{self, Hierarchy};
use vostok::commands::story;
use vostok::harness::Harness;
use vostok::settings::*;
use vostok::settings_catalog::{self, EntryKind};

const HIERARCHY: &str = "vostok/config/hierarchy.yml";
const STORY: &str = "  - kind: story\n    prefix: STO\n    dir: tasks\n    scope: parent\n";
const SUBTASK: &str = "  - kind: subtask\n    prefix: SUB\n    dir: tasks\n    scope: parent\n";
const STORY_ADDED: &str = "Configuração: hierarchy.yml: nível story acrescentado";
const SUBTASK_ADDED: &str = "Configuração: hierarchy.yml: nível subtask acrescentado";
const KINDS: [&str; 5] = ["project", "spec", "story", "task", "subtask"];
const OLD: &str = "levels:
  - kind: project
    prefix: PRJ
    dir: projects
    scope: global
  - kind: spec
    prefix: SPEC
    dir: specs
    scope: global
  - kind: task
    prefix: TASK
    dir: tasks
    scope: parent
  - kind: subtask
    prefix: SUB
    dir: tasks
    scope: parent
max_depth: 5
";

fn locate(project: &Project) -> Harness {
    Harness::locate(project.root()).expect("localizar o harness")
}

fn kinds(hierarchy: &Hierarchy) -> Vec<&str> {
    let levels = hierarchy.levels.iter();
    levels.map(|level| level.kind.as_str()).collect()
}

#[test]
fn ct01_hierarchy_without_story_is_recognized() {
    let project = Project::new();
    fs::write(project.root().join(HIERARCHY), OLD).unwrap();
    let hierarchy = project::hierarchy(&locate(&project));
    assert_eq!(kinds(&hierarchy), KINDS);
    assert_eq!(hierarchy.max_depth, 5);
    let story = hierarchy.level_of_id("STO-01").expect("nível da STO-01");
    assert_eq!(
        [&story.kind, &story.dir, &story.scope],
        ["story", "tasks", "parent"]
    );
    let parent = hierarchy.parent_level("task").expect("pai da tarefa");
    assert_eq!(parent.kind, "story");
}

#[test]
fn ct01_hierarchy_fallback_has_story() {
    let project = Project::new();
    fs::remove_file(project.root().join(HIERARCHY)).unwrap();
    assert_eq!(kinds(&project::hierarchy(&locate(&project))), KINDS);
}

#[test]
fn ct01_hierarchy_with_story_is_not_duplicated() {
    let project = Project::new();
    let installed = fs::read_to_string(project.root().join(HIERARCHY)).unwrap();
    assert!(installed.contains(STORY), "{installed}");
    assert_eq!(kinds(&project::hierarchy(&locate(&project))), KINDS);
}

/// Roda o comando com o harness instalado em `root` e devolve a saída.
fn installed(root: &Path, args: &[&str]) -> String {
    let output = vostok_at(root).args(args).output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    println!("\n$ vostok {}\n{text}", args.join(" "));
    assert!(output.status.success(), "{args:?}");
    text
}

/// Tira o trecho do arquivo, que precisa estar nele.
fn without(content: &str, part: &str) -> String {
    assert_eq!(content.matches(part).count(), 1, "{part}\n{content}");
    content.replace(part, "")
}

/// Projeto novo com o harness instalado em pasta temporária e o `hierarchy.yml` do pacote.
fn installation() -> (TempDir, PathBuf, String) {
    let folder = TempDir::new().unwrap();
    installed(folder.path(), &["init", "--yes", "--tools", "codex"]);
    let path = folder.path().join(HIERARCHY);
    let packaged = fs::read_to_string(&path).unwrap();
    (folder, path, packaged)
}

fn has_line(text: &str, line: &str) -> bool {
    text.lines().any(|found| found == line)
}

#[test]
fn ct01_update_adds_the_story_between_spec_and_task_once() {
    let (folder, path, packaged) = installation();
    let old = without(&packaged, STORY)
        .replace("  - kind: task\n", "  # a tarefa\n  - kind: task\n")
        .replace("max_depth: 5", "# nosso\nmax_depth: 4");
    fs::write(&path, &old).unwrap();
    let text = installed(folder.path(), &["update"]);
    assert!(has_line(&text, STORY_ADDED), "{text}");
    let expected = old.replace("  # a tarefa\n", &format!("{STORY}  # a tarefa\n"));
    assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    let again = installed(folder.path(), &["update"]);
    assert!(!has_line(&again, STORY_ADDED), "{again}");
    assert_eq!(fs::read_to_string(&path).unwrap(), expected);
}

#[test]
fn cb31_update_adds_story_and_subtask() {
    let (folder, path, packaged) = installation();
    let old = without(&without(&packaged, STORY), SUBTASK);
    fs::write(&path, &old).unwrap();
    let text = installed(folder.path(), &["update"]);
    for line in [STORY_ADDED, SUBTASK_ADDED] {
        assert!(has_line(&text, line), "{line}\n{text}");
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), packaged);
    let again = installed(folder.path(), &["update"]);
    for line in [STORY_ADDED, SUBTASK_ADDED] {
        assert!(!has_line(&again, line), "{line}\n{again}");
    }
}

const THRESHOLD: &str = "tasks.story_threshold";
const MAX_TASKS: &str = "tasks.story_max_tasks";

/// Troca as linhas dos dois limites por `lines` no `tasks.yml` do projeto.
fn write_limits(harness: &Harness, lines: &str) {
    let path = harness.config_file("tasks.yml");
    let content = fs::read_to_string(&path).unwrap();
    let kept = content.lines().filter(|line| !line.starts_with("story_"));
    let kept: Vec<&str> = kept.collect();
    fs::write(&path, format!("{}\n{lines}", kept.join("\n"))).unwrap();
}

fn save(harness: &Harness, key: &str, value: u32) -> Result<CatalogReading, SettingsError> {
    let values = [(key.to_string(), json!(value))].into_iter().collect();
    let files = read_all_settings(harness).unwrap().files;
    write_all_settings(harness, &GeneralRequest { values, files })
}

#[test]
fn rf03_limits_come_from_the_task_config() {
    let project = Project::new();
    let harness = locate(&project);
    let packaged = fs::read_to_string(harness.config_file("tasks.yml")).unwrap();
    for line in ["story_threshold: 3 ", "story_max_tasks: 3 "] {
        assert!(packaged.contains(line), "{line}");
    }
    let limits = story::limits(&harness);
    assert_eq!((limits.threshold, limits.max_tasks), (3, 3));
    assert_eq!(limits.warnings, Vec::<String>::new());
    write_limits(&harness, "story_threshold: 0\nstory_max_tasks: 5\n");
    let limits = story::limits(&harness);
    assert_eq!((limits.threshold, limits.max_tasks), (0, 5));
    assert_eq!(limits.warnings, Vec::<String>::new());
}

#[test]
fn cb02_limits_missing_or_invalid_use_three() {
    let project = Project::new();
    let harness = locate(&project);
    write_limits(&harness, "");
    let limits = story::limits(&harness);
    assert_eq!((limits.threshold, limits.max_tasks), (3, 3));
    assert_eq!(limits.warnings, Vec::<String>::new());
    write_limits(&harness, "story_threshold: muitos\nstory_max_tasks: 0\n");
    let limits = story::limits(&harness);
    assert_eq!((limits.threshold, limits.max_tasks), (3, 3));
    assert_eq!(
        limits.warnings,
        [
            "story_threshold em config/tasks.yml vale 'muitos', que não é um número inteiro a partir de 0; usando 3",
            "story_max_tasks em config/tasks.yml vale '0', que não é um número inteiro a partir de 1; usando 3",
        ]
    );
}

#[test]
fn rf03_limits_show_in_panel_settings() {
    let project = Project::new();
    let harness = locate(&project);
    let reading = read_all_settings(&harness).unwrap();
    for key in [THRESHOLD, MAX_TASKS] {
        let entry = settings_catalog::find(key).unwrap_or_else(|| panic!("sem entrada: {key}"));
        assert_eq!(entry.kind, EntryKind::Number, "{key}");
        assert_eq!(entry.file, "tasks.yml", "{key}");
        assert_eq!(entry.category, "Condução", "{key}");
        let shown = reading.keys.iter().find(|item| item.key == key);
        assert_eq!(shown.map(|item| &item.value), Some(&json!(3)), "{key}");
    }
    let json = reading.to_json();
    let keys = json["chaves"].as_array().expect("lista de chaves");
    let level = |key: &str| keys.iter().find(|item| item["chave"] == key).unwrap()["nivel"].clone();
    assert_eq!(
        [level(THRESHOLD), level(MAX_TASKS)],
        ["essencial", "essencial"]
    );
    save(&harness, THRESHOLD, 0).expect("0 desliga as histórias");
    assert_eq!(story::limits(&harness).threshold, 0);
    let Err(SettingsError::Invalid(errors)) = save(&harness, MAX_TASKS, 0) else {
        panic!("a história de tamanho 0 foi aceita");
    };
    let expected = "o valor deve ser um número inteiro maior ou igual a 1";
    assert_eq!(errors.get(MAX_TASKS).map(String::as_str), Some(expected));
}
