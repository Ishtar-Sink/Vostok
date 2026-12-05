//! Testes de integração do comando vostok project (SPEC-098).

mod common;

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{failure_stderr, Project};
use vostok::commands::project;

fn stdout_of(command: &mut assert_cmd::Command) -> String {
    let output = command.assert().success().get_output().stdout.clone();
    String::from_utf8(output).expect("stdout em UTF-8")
}

/// Cria um projeto pela CLI e devolve o ID lido do início da saída.
fn new_project(project: &Project, title: &str) -> String {
    let out = stdout_of(project.vostok().args(["project", "new", title]));
    out.split_whitespace()
        .next()
        .expect("ID na saída")
        .to_string()
}

fn project_dir(project: &Project, id: &str) -> PathBuf {
    project.harness().join("work/projects").join(id)
}

/// Cria uma spec pela CLI e troca o status pelo pedido, com o `parent`.
fn child_spec(project: &Project, title: &str, parent: &str, status: &str) -> String {
    let out = stdout_of(project.vostok().args(["spec", "new", title]));
    let id = out.split_whitespace().next().expect("ID").to_string();
    let path = out
        .trim_end()
        .split(" criada em ")
        .nth(1)
        .expect("caminho da spec");
    let content = fs::read_to_string(path).expect("ler a spec");
    let changed = content.replacen(
        "\nstatus: draft\n",
        &format!("\nstatus: {status}\nparent: {parent}\n"),
        1,
    );
    fs::write(path, changed).expect("gravar a spec");
    id
}

/// Grava uma spec filha direto no disco, sem passar pela CLI.
fn write_child(project: &Project, number: u32, parent: &str, status: &str) {
    let dir = project.harness().join("work/specs/draft");
    fs::create_dir_all(&dir).expect("pasta das specs");
    let content = format!(
        "---\nid: SPEC-{number:03}\ntitle: \"Filha {number}\"\nstatus: {status}\nparent: {parent}\n---\n\n# Filha\n"
    );
    fs::write(dir.join(format!("SPEC-{number:03}-filha.md")), content).expect("gravar a filha");
}

fn add_task(project: &Project, spec_id: &str, task_id: &str, status: &str) {
    let dir = project
        .harness()
        .join("work/tasks")
        .join(spec_id)
        .join(task_id);
    fs::create_dir_all(&dir).expect("pasta da tarefa");
    fs::write(
        dir.join("estado.yml"),
        format!("id: {task_id}\nspec: {spec_id}\nstatus: {status}\n"),
    )
    .expect("gravar o estado da tarefa");
}

fn config_path(project: &Project, file: &str) -> PathBuf {
    project.harness().join("config").join(file)
}

fn remove_key(project: &Project, file: &str, key_line: &str) {
    let path = config_path(project, file);
    let content = fs::read_to_string(&path).expect("ler a configuração");
    let target = format!("{key_line}\n");
    assert!(content.contains(&target), "linha ausente: {key_line}");
    fs::write(&path, content.replacen(&target, "", 1)).expect("gravar a configuração");
}

fn remove_block(project: &Project, file: &str, header: &str) {
    let path = config_path(project, file);
    let content = fs::read_to_string(&path).expect("ler a configuração");
    let mut out = Vec::new();
    let mut skipping = false;
    let mut found = false;
    for line in content.lines() {
        if line == header {
            skipping = true;
            found = true;
            continue;
        }
        if skipping && line.starts_with(' ') {
            continue;
        }
        skipping = false;
        out.push(line);
    }
    assert!(found, "bloco ausente: {header}");
    fs::write(&path, format!("{}\n", out.join("\n"))).expect("gravar a configuração");
}

fn read(path: PathBuf) -> String {
    fs::read_to_string(&path).unwrap_or_else(|_| panic!("ler {}", path.display()))
}

/// Dois projetos e três filhas do primeiro, em draft, refined e approved, com tarefas na terceira.
fn project_with_children(p: &Project) {
    assert_eq!(new_project(p, "Loja"), "PRJ-001");
    assert_eq!(new_project(p, "Blog"), "PRJ-002");
    child_spec(p, "Primeira", "PRJ-001", "draft");
    child_spec(p, "Segunda", "PRJ-001", "refined");
    let third = child_spec(p, "Terceira", "PRJ-001", "approved");
    add_task(p, &third, "TASK-01", "done");
    add_task(p, &third, "TASK-02", "pending");
}

#[test]
fn core_new_creates_the_five_files_in_draft() {
    let p = Project::new();
    assert_eq!(new_project(&p, "Loja"), "PRJ-001");
    let dir = project_dir(&p, "PRJ-001");
    for file in [
        "projeto.md",
        "estado.yml",
        "insumos.md",
        "decomposicao.md",
        "correlacao.md",
    ] {
        let content = read(dir.join(file));
        assert!(!content.contains("#{"), "{file} com variável: {content}");
    }
    let state = read(dir.join("estado.yml"));
    for line in [
        "id: PRJ-001",
        "title: \"Loja\"",
        "status: draft",
        "research: informados",
    ] {
        assert!(state.contains(line), "{line} ausente em {state}");
    }
    assert!(read(config_path(&p, "sequences.yml")).contains("projects: 2"));
    assert_eq!(new_project(&p, "Blog"), "PRJ-002");
}

#[test]
fn core_new_with_blank_title_is_refused() {
    let p = Project::new();
    let err = failure_stderr(p.vostok().args(["project", "new", "   "]));
    assert!(err.contains("título inválido"), "{err}");
    assert!(!p.harness().join("work/projects").exists());
}

#[test]
fn core_list_shows_projects_with_the_children_progress() {
    let p = Project::new();
    project_with_children(&p);
    let out = stdout_of(p.vostok().args(["project", "list"]));
    assert!(
        out.contains("| PRJ-001 | Loja | draft | 3 | 1 draft, 1 refined, 1 approved | 1 de 2 |"),
        "{out}"
    );
    assert!(
        out.contains("| PRJ-002 | Blog | draft | 0 | - | 0 de 0 |"),
        "{out}"
    );
    let drafts = stdout_of(p.vostok().args(["project", "list", "draft"]));
    assert!(
        drafts.contains("PRJ-001") && drafts.contains("PRJ-002"),
        "{drafts}"
    );
    let closed = stdout_of(p.vostok().args(["project", "list", "closed"]));
    assert!(closed.contains("Nenhum projeto encontrado."), "{closed}");
}

#[test]
fn core_list_with_an_unknown_status_is_refused() {
    let p = Project::new();
    let err = failure_stderr(p.vostok().args(["project", "list", "pronto"]));
    assert!(err.contains("status inválido: 'pronto'"), "{err}");
}

#[test]
fn core_status_counts_children_by_status() {
    let p = Project::new();
    project_with_children(&p);
    stdout_of(p.vostok().args(["spec", "new", "Avulsa"]));
    let out = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    for line in [
        "Status: draft",
        "| draft | 1 |",
        "| refined | 1 |",
        "| approved | 1 |",
        "Tarefas: 1 de 2 done",
        "Nenhuma pendência aberta.",
    ] {
        assert!(out.contains(line), "{line} ausente em {out}");
    }
}

#[test]
fn core_status_lists_a_missing_child_as_pending() {
    let p = Project::new();
    new_project(&p, "Loja");
    child_spec(&p, "Filha", "PRJ-001", "draft");
    let file = project_dir(&p, "PRJ-001").join("decomposicao.md");
    let content = read(file.clone());
    let empty = "| - | - | - | - | - | - | - | - | - |";
    let rows = "| P-01 | Filha | feature | objetivo | fronteira | RP-01 | - | 1 | SPEC-001 |\n\
                | P-02 | Sumida | feature | objetivo | fronteira | RP-02 | - | 1 | SPEC-050 |";
    assert!(content.contains(empty), "{content}");
    fs::write(&file, content.replacen(empty, rows, 1)).expect("gravar a decomposição");
    let out = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    assert!(
        out.contains("SPEC-050 citada em decomposicao.md não foi encontrada"),
        "{out}"
    );
}

#[test]
fn core_status_of_an_unknown_project_is_refused() {
    let p = Project::new();
    let err = failure_stderr(p.vostok().args(["project", "status", "PRJ-999"]));
    assert!(err.contains("projeto PRJ-999 não encontrado"), "{err}");
    let err = failure_stderr(p.vostok().args(["project", "status", "SPEC-001"]));
    assert!(err.contains("ID de projeto inválido: 'SPEC-001'"), "{err}");
}

#[test]
fn core_defaults_without_hierarchy_sequence_and_rounds() {
    let p = Project::new();
    fs::remove_file(config_path(&p, "hierarchy.yml")).expect("apagar hierarchy.yml");
    remove_key(&p, "sequences.yml", "projects: 1");
    remove_block(&p, "main.yml", "project_rounds:");
    remove_key(
        &p,
        "main.yml",
        "  projects: ./work/projects  # projetos acima da spec (vostok project)",
    );
    assert_eq!(new_project(&p, "Loja"), "PRJ-001");
    assert!(project_dir(&p, "PRJ-001").join("estado.yml").is_file());
    assert!(read(config_path(&p, "sequences.yml")).contains("projects: 2"));
    stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
}

#[test]
fn core_status_with_one_hundred_children_is_fast() {
    let p = Project::new();
    new_project(&p, "Loja");
    for number in 1..=100 {
        write_child(&p, number, "PRJ-001", "draft");
    }
    let started = Instant::now();
    let out = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    let elapsed = started.elapsed();
    assert!(out.contains("| draft | 100 |"), "{out}");
    assert!(elapsed < Duration::from_millis(200), "levou {elapsed:?}");
}

#[test]
fn core_parent_of_reads_the_spec_front_matter() {
    let p = Project::new();
    new_project(&p, "Loja");
    child_spec(&p, "Filha", "PRJ-001", "draft");
    stdout_of(p.vostok().args(["spec", "new", "Avulsa"]));
    let harness = vostok::harness::Harness::locate(p.root()).unwrap();
    assert_eq!(
        project::parent_of(&harness, "SPEC-001").as_deref(),
        Some("PRJ-001")
    );
    assert_eq!(project::parent_of(&harness, "SPEC-002"), None);
    assert_eq!(project::parent_of(&harness, "SPEC-999"), None);
}

#[test]
fn core_hierarchy_reads_the_levels_and_falls_back() {
    let p = Project::new();
    let harness = vostok::harness::Harness::locate(p.root()).unwrap();
    let check = |hierarchy: project::Hierarchy| {
        let kinds: Vec<&str> = hierarchy.levels.iter().map(|l| l.kind.as_str()).collect();
        assert_eq!(kinds, ["project", "spec", "task"]);
        assert_eq!(hierarchy.max_depth, 5);
        assert_eq!(hierarchy.level_of_id("PRJ-001").unwrap().kind, "project");
        assert_eq!(hierarchy.level_of_id("SPEC-010").unwrap().kind, "spec");
        assert_eq!(hierarchy.parent_level("spec").unwrap().kind, "project");
        assert!(hierarchy.parent_level("project").is_none());
    };
    check(project::hierarchy(&harness));
    fs::remove_file(config_path(&p, "hierarchy.yml")).expect("apagar hierarchy.yml");
    check(project::hierarchy(&harness));
}
