//! Fixture do `vostok task cancel` (SPEC-119): spec planejada, tarefas em pasta ou em arquivo único,
//! repositório git e a foto da árvore para conferir que uma recusa não muda nada.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use super::Project;

const SPEC_FILE: &str = "work/specs/refined/SPEC-001-exemplo.md";
const REGISTRO_TEMPLATE: &str =
    include_str!("../../../../packages/harness/templates/task/registro.md");

/// Campos do estado de uma tarefa da fixture.
pub struct TaskSpec<'a> {
    pub id: &'a str,
    pub status: &'a str,
    pub depends_on: &'a [&'a str],
    pub closes_after: &'a [&'a str],
    pub covers: &'a [&'a str],
}

pub fn write_spec(project: &Project, status: &str) {
    let file = project.harness().join(SPEC_FILE);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(
        file,
        format!("---\nid: SPEC-001\ntitle: \"Exemplo\"\nstatus: {status}\nupdated_at: null\n---\n\n# Exemplo\n"),
    )
    .unwrap();
}

fn tasks_dir(project: &Project) -> PathBuf {
    project.harness().join("work/tasks/SPEC-001")
}

fn state_text(task: &TaskSpec) -> String {
    format!(
        "id: {}\nspec: SPEC-001\ntitle: \"Tarefa\"\ndepends_on: [{}]\ncloses_after: [{}]\nwave: 1\ncovers: [{}]\nstatus: {}\nwaiting_on: []\nwaiting_reason: null\n",
        task.id,
        task.depends_on.join(", "),
        task.closes_after.join(", "),
        task.covers.join(", "),
        task.status
    )
}

pub fn write_task(project: &Project, task: &TaskSpec) {
    let folder = tasks_dir(project).join(task.id);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("estado.yml"), state_text(task)).unwrap();
    fs::write(
        folder.join("execucao.md"),
        format!(
            "### Ler\n\n- x\n\n### Mudar\n\n- `src/{}.txt` (alterar): motivo\n\n### Passos\n\n1. x\n",
            task.id.to_lowercase()
        ),
    )
    .unwrap();
    fs::write(folder.join("verificacao.md"), "### Baseline\n\n- `true`\n").unwrap();
    fs::write(
        folder.join("criterios.md"),
        "### Concluída quando\n\n- [ ] Pronto (RF-01).\n",
    )
    .unwrap();
    fs::write(folder.join("registro.md"), REGISTRO_TEMPLATE).unwrap();
}

pub fn write_single_task(project: &Project, task: &TaskSpec) {
    let dir = tasks_dir(project);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join(format!("{}.md", task.id)),
        format!(
            "---\n{}---\n\n# {}: Tarefa\n\n## Execução\n\n### Mudar\n\n- `src/x.txt` (alterar): motivo\n\n## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n",
            state_text(task),
            task.id
        ),
    )
    .unwrap();
}

fn state_file(project: &Project, id: &str) -> PathBuf {
    tasks_dir(project).join(id).join("estado.yml")
}

/// Troca a linha `<key>: ...` do estado da tarefa, ou a acrescenta.
pub fn set_state(project: &Project, id: &str, key: &str, value: &str) {
    let file = state_file(project, id);
    let prefix = format!("{key}:");
    let mut lines: Vec<String> = fs::read_to_string(&file)
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with(&prefix))
        .map(str::to_string)
        .collect();
    lines.push(format!("{key}: {value}"));
    fs::write(file, format!("{}\n", lines.join("\n"))).unwrap();
}

/// Regrava a seção Mudar com um item por par (caminho, ação).
pub fn set_mudar(project: &Project, id: &str, mudar: &[(&str, &str)]) {
    let items: Vec<String> = mudar
        .iter()
        .map(|(path, action)| format!("- `{path}` ({action}): motivo"))
        .collect();
    fs::write(
        tasks_dir(project).join(id).join("execucao.md"),
        format!(
            "### Ler\n\n- x\n\n### Mudar\n\n{}\n\n### Passos\n\n1. x\n",
            items.join("\n")
        ),
    )
    .unwrap();
}

pub fn cancel(project: &Project, ids: &[&str], reason: &str) -> assert_cmd::assert::Assert {
    project
        .vostok()
        .args(["task", "cancel", "SPEC-001"])
        .args(ids)
        .args(["--motivo", reason])
        .assert()
}

pub fn state(project: &Project, id: &str) -> String {
    fs::read_to_string(state_file(project, id)).unwrap()
}

pub fn record(project: &Project, id: &str) -> String {
    fs::read_to_string(tasks_dir(project).join(id).join("registro.md")).unwrap()
}

pub fn spec_text(project: &Project) -> String {
    fs::read_to_string(project.harness().join(SPEC_FILE)).unwrap()
}

/// Conteúdo de todos os arquivos de `vostok/work` e `src/`, em ordem.
pub fn snapshot(project: &Project) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut pending = vec![project.harness().join("work"), project.root().join("src")];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let content = fs::read(&path).unwrap_or_default();
                files.push((path, content));
            }
        }
    }
    files.sort();
    files
}

fn git(project: &Project, args: &[&str]) {
    let status = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(project.root())
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

pub fn git_init(project: &Project) {
    git(project, &["init", "-q"]);
    git(project, &["add", "-A"]);
    git(project, &["commit", "-qm", "base"]);
}

pub fn head(project: &Project) -> String {
    let output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(project.root())
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

pub fn write_source(project: &Project, path: &str, content: &str) {
    let file = project.root().join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, content).unwrap();
}

pub fn read_source(project: &Project, path: &str) -> String {
    fs::read_to_string(project.root().join(path)).unwrap()
}
