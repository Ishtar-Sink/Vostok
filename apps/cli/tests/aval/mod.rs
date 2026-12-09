//! Fixtures comuns dos testes do `vostok conduct`: spec, tarefas em pasta, projeto clear e git.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common::Project;

const TO_DETAIL: &str = concat!("#", "{TASK_STEPS}");

pub fn stdout_of(command: &mut assert_cmd::Command) -> String {
    let output = command.assert().success().get_output().stdout.clone();
    String::from_utf8(output).expect("stdout em UTF-8")
}

pub fn project_dir(project: &Project, id: &str) -> PathBuf {
    project.harness().join("work/projects").join(id)
}

pub fn write_spec(project: &Project, id: &str, status: &str) -> PathBuf {
    let folder = project.harness().join("work/specs/refined");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{id}-x.md"));
    fs::write(
        &file,
        format!("---\nid: {id}\ntitle: \"X\"\nstatus: {status}\n---\n\n# X\n"),
    )
    .unwrap();
    file
}

pub fn write_task(project: &Project, spec: &str, task: &str, status: &str, detailed: bool) {
    let folder = project.harness().join("work/tasks").join(spec).join(task);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("estado.yml"),
        format!(
            "id: {task}\nspec: {spec}\ntitle: \"Tarefa\"\ndepends_on: []\ncloses_after: []\nstatus: {status}\nwave: 1\n"
        ),
    )
    .unwrap();
    let steps = if detailed { "1. Faça.\n" } else { TO_DETAIL };
    let text = format!("### Mudar\n\n- `src/a.rs` (criar): x\n\n### Passos\n\n{steps}\n");
    fs::write(folder.join("execucao.md"), text).unwrap();
}

pub fn new_project(project: &Project, title: &str) -> String {
    let out = stdout_of(project.vostok().args(["project", "new", title]));
    out.split_whitespace()
        .next()
        .expect("ID na saída")
        .to_string()
}

pub fn set_project_line(project: &Project, id: &str, prefix: &str, line: &str) {
    let path = project_dir(project, id).join("estado.yml");
    let content = fs::read_to_string(&path).expect("ler o estado");
    let mut found = false;
    let lines: Vec<String> = content
        .lines()
        .map(|current| {
            if !found && current.starts_with(prefix) {
                found = true;
                line.to_string()
            } else {
                current.to_string()
            }
        })
        .collect();
    assert!(found, "linha ausente: {prefix}");
    fs::write(&path, format!("{}\n", lines.join("\n"))).expect("gravar o estado");
}

pub fn add_row(project: &Project, id: &str, file: &str, section: &str, row: &str) {
    let path = project_dir(project, id).join(file);
    let content = fs::read_to_string(&path).expect("ler o arquivo do projeto");
    let heading = format!("## {section}");
    let mut out: Vec<String> = Vec::new();
    let mut in_section = false;
    let mut inserted = false;
    for line in content.lines() {
        out.push(line.to_string());
        if line == heading {
            in_section = true;
        } else if in_section && !inserted && line.starts_with("|---") {
            out.push(row.to_string());
            inserted = true;
        }
    }
    assert!(inserted, "seção ausente em {file}: {section}");
    fs::write(&path, format!("{}\n", out.join("\n"))).expect("gravar o arquivo do projeto");
}

pub fn refined_child(
    project: &Project,
    number: u32,
    parent: &str,
    status: &str,
    requirement: &str,
    component: &str,
) -> String {
    let dir = project.harness().join("work/specs/refined");
    fs::create_dir_all(&dir).expect("pasta das specs refinadas");
    let id = format!("SPEC-{number:03}");
    let content = format!(
        "---\nid: {id}\ntitle: \"Filha {number}\"\nstatus: {status}\nparent: {parent}\n---\n\n# Filha {number}\n\n## Requisitos funcionais\n\n| ID | Requisito |\n|---|---|\n| RF-01 | {requirement} |\n\n## Componentes afetados\n\n| Caminho | Ação | Motivo |\n|---|---|---|\n| `{component}` | alterar | motivo |\n\n## Pendências\n\n| # | Pendência | Opções em aberto |\n|---|---|---|\n| - | Nenhuma | - |\n"
    );
    fs::write(dir.join(format!("{id}-filha-{number}.md")), content).expect("gravar a filha");
    id
}

fn ready_project(project: &Project) {
    new_project(project, "Loja");
    set_project_line(project, "PRJ-001", "status:", "status: approved");
    refined_child(
        project,
        1,
        "PRJ-001",
        "refined",
        "O sistema deve exportar em CSV.",
        "apps/cli/src/report.rs",
    );
    refined_child(
        project,
        2,
        "PRJ-001",
        "approved",
        "O sistema deve importar em CSV.",
        "apps/cli/src/import.rs",
    );
    add_row(
        project,
        "PRJ-001",
        "correlacao.md",
        "Contratos entre specs",
        "| 1 | API de relatório | SPEC-001 | SPEC-002 | leitura |",
    );
}

fn mark_clear(project: &Project) {
    stdout_of(project.vostok().args(["project", "mark-clear", "PRJ-001"]));
}

/// Projeto `PRJ-001` em clear, com as specs filhas `SPEC-001` (refined, onda 1) e `SPEC-002`
/// (approved, onda 2).
pub fn clear_project(project: &Project) {
    ready_project(project);
    for row in [
        "| P2 | Importar | x | x | x | - | P1 | - | SPEC-002 |",
        "| P1 | Exportar | x | x | x | - | - | - | SPEC-001 |",
    ] {
        add_row(
            project,
            "PRJ-001",
            "decomposicao.md",
            "Specs propostas",
            row,
        );
    }
    mark_clear(project);
}

/// Roda `vostok conduct <args>` e devolve o código, a saída padrão e a de erro.
pub fn conduct(project: &Project, args: &[&str]) -> (i32, String, String) {
    let output = project.vostok().arg("conduct").args(args).output().unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// O texto depois de `Versão: ` na saída do `propose`.
pub fn version_of(stdout: &str) -> String {
    stdout
        .lines()
        .find_map(|line| line.strip_prefix("Versão: "))
        .expect("linha Versão: na saída")
        .trim()
        .to_string()
}

pub fn state_text(project: &Project, spec: &str, task: &str) -> String {
    let path = project
        .harness()
        .join("work/tasks")
        .join(spec)
        .join(task)
        .join("estado.yml");
    fs::read_to_string(path).unwrap()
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
    commit_all(project);
}

pub fn commit_all(project: &Project) {
    git(project, &["add", "-A"]);
    git(project, &["commit", "-qm", "x"]);
}

fn walk(dir: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, files);
        } else {
            files.insert(path.clone(), fs::read(&path).unwrap());
        }
    }
}

/// Todos os arquivos de `vostok/work`, para conferir que uma recusa não gravou nada.
pub fn snapshot(project: &Project) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    walk(&project.harness().join("work"), &mut files);
    files
}

pub fn spec_grant(project: &Project, id: &str, ate: &str) {
    project
        .vostok()
        .args([
            "spec", "autonomy", "grant", id, "--ate", ate, "--motivo", "conduza",
        ])
        .assert()
        .success();
}

/// Propõe e dá o aval pelo `conduct`, com a versão da proposta.
pub fn conduct_grant(project: &Project, id: &str, ate: &str) {
    let (_, out, _) = conduct(project, &["propose", id, "--ate", ate]);
    let version = version_of(&out);
    let args = [
        "grant", id, "--ate", ate, "--versao", &version, "--motivo", "conduza",
    ];
    let (code, out, err) = conduct(project, &args);
    assert_eq!(code, 0, "{out}{err}");
}

/// Spec `SPEC-001` em planned com a tarefa `TASK-02` em pending, detalhada.
pub fn task_project() -> Project {
    let project = Project::new();
    write_spec(&project, "SPEC-001", "planned");
    write_task(&project, "SPEC-001", "TASK-02", "pending", true);
    project
}

/// Propõe a `TASK-02` e devolve a versão do plano.
pub fn propose_version(project: &Project) -> String {
    version_of(&conduct(project, &["propose", "SPEC-001/TASK-02"]).1)
}

/// Dá o aval da `TASK-02` até `done` com a versão e o motivo dados.
pub fn grant_task(project: &Project, version: &str, motivo: &str) -> (i32, String, String) {
    let args = [
        "grant",
        "SPEC-001/TASK-02",
        "--ate",
        "done",
        "--versao",
        version,
        "--motivo",
        motivo,
    ];
    conduct(project, &args)
}

/// Troca só a linha `status:` do `estado.yml` da tarefa, sem tocar no bloco do aval.
pub fn set_task_status(project: &Project, spec: &str, task: &str, status: &str) {
    let path = project
        .harness()
        .join("work/tasks")
        .join(spec)
        .join(task)
        .join("estado.yml");
    let text = fs::read_to_string(&path).unwrap();
    let lines: Vec<String> = text
        .lines()
        .map(|line| match line.starts_with("status: ") {
            true => format!("status: {status}"),
            false => line.to_string(),
        })
        .collect();
    fs::write(path, format!("{}\n", lines.join("\n"))).unwrap();
}
