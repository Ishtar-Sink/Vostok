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

// --- Insumos e decomposição (TASK-03) ---

fn project_file(project: &Project, id: &str, file: &str) -> String {
    fs::read_to_string(project_dir(project, id).join(file)).expect("ler o arquivo do projeto")
}

fn edit_project_file(project: &Project, id: &str, file: &str, from: &str, to: &str) {
    let path = project_dir(project, id).join(file);
    let content = fs::read_to_string(&path).expect("ler o arquivo do projeto");
    assert!(content.contains(from), "trecho ausente em {file}: {from}");
    fs::write(&path, content.replacen(from, to, 1)).expect("gravar o arquivo do projeto");
}

fn write_requirements(project: &Project, id: &str, requirements: &[&str]) {
    let rows: Vec<String> = requirements
        .iter()
        .map(|rp| format!("| {rp} | Requisito {rp} |"))
        .collect();
    edit_project_file(project, id, "projeto.md", "| - | - |", &rows.join("\n"));
}

fn proposed_row(id: &str, kind: &str, covers: &str, depends: &str) -> String {
    format!("| {id} | Spec {id} | {kind} | objetivo de {id} | fronteira de {id} | {covers} | {depends} | 1 | - |")
}

fn write_decomposition(project: &Project, id: &str, rows: &[String]) {
    edit_project_file(
        project,
        id,
        "decomposicao.md",
        "| - | - | - | - | - | - | - | - | - |",
        &rows.join("\n"),
    );
}

fn valid_decomposition(project: &Project, id: &str) {
    write_requirements(project, id, &["RP-01", "RP-02", "RP-03"]);
    write_decomposition(
        project,
        id,
        &[
            proposed_row("P-01", "feature", "RP-01", "-"),
            proposed_row("P-02", "feature", "RP-02", "P-01"),
            proposed_row("P-03", "improvement", "RP-03", "-"),
        ],
    );
}

fn state_of(project: &Project, id: &str) -> project::ProjectState {
    project::ProjectState::load(
        &vostok::harness::Harness::locate(project.root()).unwrap(),
        id,
    )
    .unwrap()
}

fn proposed_valid(project: &Project) {
    new_project(project, "Loja");
    valid_decomposition(project, "PRJ-001");
    stdout_of(
        project
            .vostok()
            .args(["project", "mark-proposed", "PRJ-001"]),
    );
}

#[test]
fn decomp_research_defaults_to_informed_and_needs_a_reason() {
    let p = Project::new();
    new_project(&p, "Loja");
    edit_project_file(
        &p,
        "PRJ-001",
        "insumos.md",
        "| - | - | - | - |",
        "| 1 | docs/estudo.md | documento | base da decomposição |",
    );
    let state = state_of(&p, "PRJ-001");
    assert_eq!(state.research, "informados");
    assert_eq!(state.research_reason, None);
    let err = failure_stderr(
        p.vostok()
            .args(["project", "research", "PRJ-001", "ampliar"]),
    );
    assert!(err.contains("o modo ampliar exige --motivo com a frase do usuário"));
    assert_eq!(state_of(&p, "PRJ-001").research, "informados");
    let out = stdout_of(p.vostok().args([
        "project",
        "research",
        "PRJ-001",
        "ampliar",
        "--motivo",
        "pode buscar outras opções",
    ]));
    assert!(out.contains("PRJ-001: modo de pesquisa ampliar, motivo: pode buscar outras opções"));
    let state = state_of(&p, "PRJ-001");
    assert_eq!(state.research, "ampliar");
    assert_eq!(
        state.research_reason.as_deref(),
        Some("pode buscar outras opções")
    );
}

#[test]
fn decomp_research_refuses_other_modes_and_a_blank_reason() {
    let p = Project::new();
    new_project(&p, "Loja");
    let err = failure_stderr(p.vostok().args([
        "project",
        "research",
        "PRJ-001",
        "informados",
        "--motivo",
        "x",
    ]));
    assert!(err.contains("modo de pesquisa inválido: 'informados'"));
    let err = failure_stderr(p.vostok().args([
        "project", "research", "PRJ-001", "ampliar", "--motivo", "   ",
    ]));
    assert!(err.contains("o modo ampliar exige --motivo"));
    let err = failure_stderr(
        p.vostok()
            .args(["project", "research", "PRJ-009", "ampliar", "--motivo", "x"]),
    );
    assert!(err.contains("projeto PRJ-009 não encontrado"));
}

#[test]
fn decomp_validate_lists_every_problem_without_changing_files() {
    let p = Project::new();
    new_project(&p, "Loja");
    write_requirements(&p, "PRJ-001", &["RP-01", "RP-02", "RP-03"]);
    write_decomposition(
        &p,
        "PRJ-001",
        &[
            proposed_row("P-01", "feature", "RP-01", "P-02"),
            proposed_row("P-02", "feature", "RP-02", "P-01"),
            proposed_row("P-03", "fix", "RP-02", "-"),
            proposed_row("P-03", "fix", "RP-02", "-"),
        ],
    );
    let files = ["estado.yml", "projeto.md", "decomposicao.md"];
    let before: Vec<String> = files
        .iter()
        .map(|f| project_file(&p, "PRJ-001", f))
        .collect();
    let err = failure_stderr(p.vostok().args(["project", "validate", "PRJ-001"]));
    assert!(err.contains("P-03 aparece mais de uma vez em decomposicao.md"));
    assert!(err.contains("dependência circular entre as specs propostas: P-01, P-02"));
    assert!(err.contains("RP-03 não é coberto por nenhuma spec proposta"));
    let after: Vec<String> = files
        .iter()
        .map(|f| project_file(&p, "PRJ-001", f))
        .collect();
    assert_eq!(before, after);
}

#[test]
fn decomp_validate_refuses_bad_ids_types_and_dependencies() {
    let p = Project::new();
    new_project(&p, "Loja");
    write_requirements(&p, "PRJ-001", &["RP-01"]);
    write_decomposition(
        &p,
        "PRJ-001",
        &[
            proposed_row("X-1", "feature", "RP-01", "-"),
            proposed_row("P-02", "epico", "RP-01", "P-09"),
        ],
    );
    let err = failure_stderr(p.vostok().args(["project", "validate", "PRJ-001"]));
    assert!(err.contains("ID de spec proposta inválido: 'X-1'; use P-NN"));
    assert!(
        err.contains("P-02: tipo 'epico' inválido; use feature, improvement, fix, study, analysis")
    );
    assert!(err.contains("P-02 depende de P-09, que não está na decomposição"));
    new_project(&p, "Outro");
    let err = failure_stderr(p.vostok().args(["project", "validate", "PRJ-002"]));
    assert!(err.contains("decomposicao.md não tem specs propostas"));
}

#[test]
fn decomp_validate_accepts_a_valid_decomposition() {
    let p = Project::new();
    new_project(&p, "Loja");
    valid_decomposition(&p, "PRJ-001");
    let out = stdout_of(p.vostok().args(["project", "validate", "PRJ-001"]));
    assert!(out.contains("Decomposição de PRJ-001 válida: 3 specs propostas."));
}

#[test]
fn decomp_mark_proposed_refuses_an_invalid_decomposition() {
    let p = Project::new();
    new_project(&p, "Loja");
    write_requirements(&p, "PRJ-001", &["RP-01", "RP-02"]);
    write_decomposition(
        &p,
        "PRJ-001",
        &[
            proposed_row("P-01", "feature", "RP-01", "P-02"),
            proposed_row("P-02", "feature", "RP-02", "P-01"),
        ],
    );
    let err = failure_stderr(p.vostok().args(["project", "mark-proposed", "PRJ-001"]));
    assert!(err.contains("o projeto continua em draft"));
    assert!(err.contains("dependência circular entre as specs propostas: P-01, P-02"));
    let state = state_of(&p, "PRJ-001");
    assert_eq!(state.status, "draft");
    assert_eq!(state.decomposition_hash, None);
}

#[test]
fn decomp_mark_proposed_records_the_hash() {
    let p = Project::new();
    new_project(&p, "Loja");
    valid_decomposition(&p, "PRJ-001");
    let out = stdout_of(p.vostok().args(["project", "mark-proposed", "PRJ-001"]));
    assert!(out.contains("PRJ-001 proposto: 3 specs propostas; hash de decomposicao.md gravado."));
    let harness = vostok::harness::Harness::locate(p.root()).unwrap();
    let state = state_of(&p, "PRJ-001");
    assert_eq!(state.status, "proposed");
    assert_eq!(
        state.decomposition_hash,
        Some(project::decomposition_hash(&harness, "PRJ-001").unwrap())
    );
    assert!(project_file(&p, "PRJ-001", "projeto.md").contains(
        "| proposta | Decomposição proposta com 3 specs (specs propostas: P-01, P-02, P-03) |"
    ));
    let err = failure_stderr(p.vostok().args(["project", "mark-proposed", "PRJ-001"]));
    assert!(err.contains("só um projeto em draft é proposto"));
}

#[test]
fn decomp_adjust_record_keeps_the_uncited_ids() {
    let p = Project::new();
    proposed_valid(&p);
    edit_project_file(
        &p,
        "PRJ-001",
        "decomposicao.md",
        "| Spec P-02 |",
        "| Spec P-02 revista |",
    );
    let out = stdout_of(p.vostok().args([
        "project",
        "adjust",
        "record",
        "PRJ-001",
        "P-02: título revisto",
    ]));
    assert!(out.contains("Ajuste 2 registrado em PRJ-001: P-02: título revisto"));
    let ids: Vec<String> = project::proposed_specs(&project_file(&p, "PRJ-001", "decomposicao.md"))
        .into_iter()
        .map(|spec| spec.id)
        .collect();
    assert_eq!(ids, ["P-01", "P-02", "P-03"]);
    assert!(project_file(&p, "PRJ-001", "projeto.md")
        .contains("| ajuste | P-02: título revisto (specs propostas: P-01, P-02, P-03) |"));
    let harness = vostok::harness::Harness::locate(p.root()).unwrap();
    assert_eq!(
        state_of(&p, "PRJ-001").decomposition_hash,
        Some(project::decomposition_hash(&harness, "PRJ-001").unwrap())
    );
}

#[test]
fn decomp_adjust_record_refuses_an_uncited_renumbering() {
    let p = Project::new();
    proposed_valid(&p);
    edit_project_file(&p, "PRJ-001", "decomposicao.md", "| P-03 |", "| P-04 |");
    let hash = state_of(&p, "PRJ-001").decomposition_hash;
    let err =
        failure_stderr(
            p.vostok()
                .args(["project", "adjust", "record", "PRJ-001", "P-02: ajuste"]),
        );
    assert!(err.contains("o ajuste muda IDs de specs propostas não citados no resumo: P-03"));
    assert_eq!(state_of(&p, "PRJ-001").decomposition_hash, hash);
    stdout_of(
        p.vostok()
            .args(["project", "adjust", "record", "PRJ-001", "P-03 virou P-04"]),
    );
    assert!(
        project_file(&p, "PRJ-001", "projeto.md").contains("(specs propostas: P-01, P-02, P-04)")
    );
}

#[test]
fn decomp_adjust_record_manual_records_the_hand_edit() {
    let p = Project::new();
    proposed_valid(&p);
    edit_project_file(
        &p,
        "PRJ-001",
        "decomposicao.md",
        "| Spec P-01 |",
        "| Spec P-01 editada |",
    );
    let out = stdout_of(
        p.vostok()
            .args(["project", "adjust", "record-manual", "PRJ-001"]),
    );
    assert!(out.contains("Ajuste manual 2 registrado em PRJ-001."));
    assert!(project_file(&p, "PRJ-001", "projeto.md").contains(
        "| manual | Edição manual de decomposicao.md (specs propostas: P-01, P-02, P-03) |"
    ));
    let harness = vostok::harness::Harness::locate(p.root()).unwrap();
    assert_eq!(
        state_of(&p, "PRJ-001").decomposition_hash,
        Some(project::decomposition_hash(&harness, "PRJ-001").unwrap())
    );
    let out = stdout_of(
        p.vostok()
            .args(["project", "adjust", "record-manual", "PRJ-001"]),
    );
    assert!(out.contains("Nenhuma edição manual."));
}

#[test]
fn decomp_adjust_outside_proposed_or_approved_is_refused() {
    let p = Project::new();
    new_project(&p, "Loja");
    let refused = "só a decomposição de um projeto em proposed ou approved tem ajuste registrado";
    let err = failure_stderr(
        p.vostok()
            .args(["project", "adjust", "record", "PRJ-001", "x"]),
    );
    assert!(err.contains(refused));
    let err = failure_stderr(
        p.vostok()
            .args(["project", "adjust", "record-manual", "PRJ-001"]),
    );
    assert!(err.contains(refused));
    let err = failure_stderr(p.vostok().args(["project", "adjust", "record", "PRJ-001"]));
    assert!(err.contains(
        "informe o resumo do ajuste. Uso: vostok project adjust record PRJ-NNN \"<resumo>\""
    ));
}

// --- Aprovação e vínculo das specs (TASK-04) ---

fn draft_of(project: &Project, spec_id: &str) -> std::path::PathBuf {
    let dir = project.harness().join("work/specs/draft");
    let prefix = format!("{spec_id}-");
    fs::read_dir(&dir)
        .expect("pasta dos rascunhos")
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&prefix))
        })
        .unwrap_or_else(|| panic!("rascunho de {spec_id} ausente"))
}

fn harness_of(project: &Project) -> vostok::harness::Harness {
    vostok::harness::Harness::locate(project.root()).unwrap()
}

fn draft_count(project: &Project) -> usize {
    fs::read_dir(project.harness().join("work/specs/draft"))
        .map(|dir| dir.flatten().count())
        .unwrap_or(0)
}

#[test]
fn approve_creates_the_child_drafts_and_keeps_the_decomposition() {
    let p = Project::new();
    proposed_valid(&p);
    let out = stdout_of(p.vostok().args(["project", "approve", "PRJ-001"]));
    assert!(out.contains("P-01 → SPEC-001 criada em"));
    assert!(out.contains("P-02 → SPEC-002 criada em"));
    assert!(out.contains("P-03 → SPEC-003 criada em"));
    assert!(out.contains("PRJ-001 aprovado: 3 specs criadas em draft; decomposicao.md mantido."));
    let decomposition = project_file(&p, "PRJ-001", "decomposicao.md");
    assert!(decomposition.contains(
        "| P-01 | Spec P-01 | feature | objetivo de P-01 | fronteira de P-01 | RP-01 | - | 1 | SPEC-001 |"
    ));
    assert!(decomposition.contains(
        "| P-02 | Spec P-02 | feature | objetivo de P-02 | fronteira de P-02 | RP-02 | P-01 | 1 | SPEC-002 |"
    ));
    let draft = read(draft_of(&p, "SPEC-002"));
    for expected in [
        "\nstatus: draft\n",
        "\nparent: PRJ-001\n",
        "# Spec P-02",
        "Spec do projeto PRJ-001 (P-02), criada na aprovação da decomposição.",
        "- Tipo proposto: feature",
        "- Objetivo: objetivo de P-02",
        "- Fora do escopo: fronteira de P-02",
        "- Requisitos do projeto cobertos: RP-02 (Requisito RP-02)",
        "- Depende de: P-01 (SPEC-001)",
    ] {
        assert!(draft.contains(expected), "ausente: {expected}\n{draft}");
    }
    assert!(read(draft_of(&p, "SPEC-001")).contains("- Depende de: nenhuma"));
    let harness = harness_of(&p);
    let state = state_of(&p, "PRJ-001");
    let hash = Some(project::decomposition_hash(&harness, "PRJ-001").unwrap());
    assert_eq!(state.status, "approved");
    assert_eq!(state.approved_hash, hash);
    assert_eq!(state.decomposition_hash, hash);
    let ids: Vec<String> = project::children(&harness, "PRJ-001")
        .unwrap()
        .into_iter()
        .map(|child| child.id)
        .collect();
    assert_eq!(ids, vec!["SPEC-001", "SPEC-002", "SPEC-003"]);
    assert!(project_file(&p, "PRJ-001", "projeto.md").contains(
        "| aprovação | Decomposição aprovada: P-01 → SPEC-001, P-02 → SPEC-002, P-03 → SPEC-003 |"
    ));
    let status = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    assert!(status.contains("| draft | 3 |"));
}

#[test]
fn approve_twice_is_refused() {
    let p = Project::new();
    proposed_valid(&p);
    stdout_of(p.vostok().args(["project", "approve", "PRJ-001"]));
    let before = project_file(&p, "PRJ-001", "decomposicao.md");
    let err = failure_stderr(p.vostok().args(["project", "approve", "PRJ-001"]));
    assert!(err.contains(
        "o projeto PRJ-001 está com status 'approved'; só um projeto em proposed é aprovado"
    ));
    assert_eq!(draft_count(&p), 3);
    assert_eq!(project_file(&p, "PRJ-001", "decomposicao.md"), before);
}

#[test]
fn approve_refuses_a_hand_edited_decomposition() {
    let p = Project::new();
    proposed_valid(&p);
    edit_project_file(
        &p,
        "PRJ-001",
        "decomposicao.md",
        "| Spec P-01 |",
        "| Spec P-01 editada |",
    );
    let err = failure_stderr(p.vostok().args(["project", "approve", "PRJ-001"]));
    assert!(err.contains(
        "decomposicao.md de PRJ-001 tem edição manual sem registro; registre com vostok project adjust record-manual PRJ-001"
    ));
    assert_eq!(draft_count(&p), 0);
    assert_eq!(state_of(&p, "PRJ-001").status, "proposed");
    stdout_of(
        p.vostok()
            .args(["project", "adjust", "record-manual", "PRJ-001"]),
    );
    stdout_of(p.vostok().args(["project", "approve", "PRJ-001"]));
    assert!(read(draft_of(&p, "SPEC-001")).contains("# Spec P-01 editada"));
}

#[test]
fn approve_refuses_a_project_outside_proposed() {
    let p = Project::new();
    new_project(&p, "Loja");
    valid_decomposition(&p, "PRJ-001");
    let err = failure_stderr(p.vostok().args(["project", "approve", "PRJ-001"]));
    assert!(err.contains(
        "o projeto PRJ-001 está com status 'draft'; só um projeto em proposed é aprovado"
    ));
    let err = failure_stderr(p.vostok().args(["project", "approve", "PRJ-009"]));
    assert!(err.contains("projeto PRJ-009 não encontrado"));
}

#[test]
fn approve_attach_accepts_draft_refined_and_approved_specs() {
    let p = Project::new();
    new_project(&p, "Loja");
    stdout_of(p.vostok().args(["spec", "new", "Avulsa"]));
    let out = stdout_of(
        p.vostok()
            .args(["project", "attach", "PRJ-001", "SPEC-001"]),
    );
    assert!(out.contains("SPEC-001 vinculada a PRJ-001."));
    let harness = harness_of(&p);
    assert_eq!(
        project::parent_of(&harness, "SPEC-001"),
        Some("PRJ-001".to_string())
    );
    assert!(project_file(&p, "PRJ-001", "projeto.md")
        .contains("| vínculo | SPEC-001 entrou no projeto |"));
    for (title, status) in [("Refinada", "refined"), ("Aprovada", "approved")] {
        stdout_of(p.vostok().args(["spec", "new", title]));
        let id = if status == "refined" {
            "SPEC-002"
        } else {
            "SPEC-003"
        };
        let path = draft_of(&p, id);
        let content = read(path.clone());
        fs::write(
            &path,
            content.replacen("\nstatus: draft\n", &format!("\nstatus: {status}\n"), 1),
        )
        .unwrap();
        stdout_of(p.vostok().args(["project", "attach", "PRJ-001", id]));
    }
    let status = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    assert!(status.contains("| draft | 1 |"));
    assert!(status.contains("| refined | 1 |"));
    assert!(status.contains("| approved | 1 |"));
}

#[test]
fn approve_attach_refuses_planned_missing_and_foreign_specs() {
    let p = Project::new();
    new_project(&p, "Loja");
    stdout_of(p.vostok().args(["spec", "new", "Planejada"]));
    let path = draft_of(&p, "SPEC-001");
    let content = read(path.clone());
    fs::write(
        &path,
        content.replacen("\nstatus: draft\n", "\nstatus: planned\n", 1),
    )
    .unwrap();
    let err = failure_stderr(
        p.vostok()
            .args(["project", "attach", "PRJ-001", "SPEC-001"]),
    );
    assert!(err.contains(
        "a spec SPEC-001 está com status 'planned'; só specs em draft, refined ou approved entram num projeto"
    ));
    assert_eq!(project::parent_of(&harness_of(&p), "SPEC-001"), None);
    let err = failure_stderr(
        p.vostok()
            .args(["project", "attach", "PRJ-001", "SPEC-009"]),
    );
    assert!(err.contains("spec SPEC-009 não encontrada"));
    assert_eq!(new_project(&p, "Blog"), "PRJ-002");
    assert_eq!(child_spec(&p, "Filha", "PRJ-002", "draft"), "SPEC-002");
    let err = failure_stderr(
        p.vostok()
            .args(["project", "attach", "PRJ-001", "SPEC-002"]),
    );
    assert!(err.contains(
        "SPEC-002 já pertence a PRJ-002; retire-a com vostok project detach PRJ-002 SPEC-002"
    ));
    let err = failure_stderr(
        p.vostok()
            .args(["project", "attach", "PRJ-002", "SPEC-002"]),
    );
    assert!(err.contains("SPEC-002 já pertence a PRJ-002"));
}

#[test]
fn approve_detach_removes_the_parent_and_records_the_reason() {
    let p = Project::new();
    new_project(&p, "Loja");
    assert_eq!(child_spec(&p, "Filha", "PRJ-001", "draft"), "SPEC-001");
    let out = stdout_of(p.vostok().args([
        "project",
        "detach",
        "PRJ-001",
        "SPEC-001",
        "--motivo",
        "fora do recorte",
    ]));
    assert!(out.contains("SPEC-001 retirada de PRJ-001: fora do recorte"));
    assert!(!read(draft_of(&p, "SPEC-001")).contains("parent:"));
    assert_eq!(project::parent_of(&harness_of(&p), "SPEC-001"), None);
    let brief = project_file(&p, "PRJ-001", "projeto.md");
    assert!(brief.contains("| retirada | SPEC-001 saiu do projeto: fora do recorte |"));
    assert_eq!(project::detached_specs(&brief), vec!["SPEC-001"]);
    let status = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    assert!(status.contains("Nenhuma spec filha."));
}

#[test]
fn approve_detach_refuses_a_foreign_spec_and_a_blank_reason() {
    let p = Project::new();
    new_project(&p, "Loja");
    stdout_of(p.vostok().args(["spec", "new", "Avulsa"]));
    let err = failure_stderr(
        p.vostok()
            .args(["project", "detach", "PRJ-001", "SPEC-001", "--motivo", "x"]),
    );
    assert!(err.contains("SPEC-001 não pertence a PRJ-001"));
    stdout_of(
        p.vostok()
            .args(["project", "attach", "PRJ-001", "SPEC-001"]),
    );
    let err = failure_stderr(p.vostok().args([
        "project", "detach", "PRJ-001", "SPEC-001", "--motivo", "   ",
    ]));
    assert!(err.contains("informe o motivo da retirada com --motivo"));
    assert_eq!(
        project::parent_of(&harness_of(&p), "SPEC-001"),
        Some("PRJ-001".to_string())
    );
}

// --- Rodadas e ordem das specs (TASK-06) ---

fn round(project: &Project, args: &[&str]) -> String {
    let mut full = vec!["project", "round"];
    full.extend_from_slice(args);
    stdout_of(project.vostok().args(full))
}

fn round_error(project: &Project, args: &[&str]) -> String {
    let mut full = vec!["project", "round"];
    full.extend_from_slice(args);
    failure_stderr(project.vostok().args(full))
}

#[test]
fn round_refine_stops_at_the_ceiling() {
    let p = Project::new();
    new_project(&p, "Loja");
    assert!(round(&p, &["PRJ-001", "refine"])
        .contains("Rodada 1 de refine registrada em PRJ-001 (teto 2)."));
    assert!(round(&p, &["PRJ-001", "refine"])
        .contains("Rodada 2 de refine registrada em PRJ-001 (teto 2)."));
    let err = round_error(&p, &["PRJ-001", "refine"]);
    assert!(
        err.contains(
            "a rodada 3 de refine passa do teto de 2 (project_rounds.refine); registre o que sobrou como pendência do projeto em projeto.md"
        ),
        "{err}"
    );
    assert_eq!(state_of(&p, "PRJ-001").rounds.refine, 2);
}

#[test]
fn round_ceiling_follows_the_config() {
    let p = Project::new();
    new_project(&p, "Loja");
    let path = config_path(&p, "main.yml");
    let content = fs::read_to_string(&path).expect("ler a configuração");
    assert!(content.contains("  refine: 2\n"));
    fs::write(&path, content.replacen("  refine: 2\n", "  refine: 1\n", 1))
        .expect("gravar a configuração");
    round(&p, &["PRJ-001", "refine"]);
    let err = round_error(&p, &["PRJ-001", "refine"]);
    assert!(err.contains("passa do teto de 1"), "{err}");

    let other = Project::new();
    new_project(&other, "Loja");
    remove_block(&other, "main.yml", "project_rounds:");
    round(&other, &["PRJ-001", "refine"]);
    round(&other, &["PRJ-001", "refine"]);
    let err = round_error(&other, &["PRJ-001", "refine"]);
    assert!(err.contains("passa do teto de 2"), "{err}");
}

#[test]
fn round_refine_needs_fewer_open_questions() {
    let p = Project::new();
    new_project(&p, "Loja");
    assert!(round(&p, &["PRJ-001", "refine", "--abertas", "4"])
        .contains("Rodada 1 de refine registrada em PRJ-001 (teto 2, 4 perguntas abertas)."));
    let err = round_error(&p, &["PRJ-001", "refine", "--abertas", "4"]);
    assert!(
        err.contains(
            "a rodada 2 de refine não reduz as perguntas abertas (4, antes 4); registre as que sobram como pendências do projeto em projeto.md"
        ),
        "{err}"
    );
    let state = state_of(&p, "PRJ-001");
    assert_eq!(state.rounds.refine, 1);
    assert_eq!(state.rounds.refine_open, Some(4));
    round(&p, &["PRJ-001", "refine", "--abertas", "2"]);
    let state = state_of(&p, "PRJ-001");
    assert_eq!(state.rounds.refine, 2);
    assert_eq!(state.rounds.refine_open, Some(2));
}

#[test]
fn round_rejects_unknown_steps_and_open_count_outside_refine() {
    let p = Project::new();
    new_project(&p, "Loja");
    let err = round_error(&p, &["PRJ-001", "finalize"]);
    assert!(
        err.contains("etapa inválida: 'finalize'. Use: decompose, refine, analyze"),
        "{err}"
    );
    let err = round_error(&p, &["PRJ-001", "decompose", "--abertas", "3"]);
    assert!(
        err.contains("--abertas só vale para a etapa refine"),
        "{err}"
    );
    round(&p, &["PRJ-001", "decompose"]);
    round(&p, &["PRJ-001", "analyze"]);
    let state = state_of(&p, "PRJ-001");
    assert_eq!(state.rounds.decompose, 1);
    assert_eq!(state.rounds.analyze, 1);
    assert_eq!(state.rounds.refine, 0);
    let err = round_error(&p, &["PRJ-009", "refine"]);
    assert!(err.contains("projeto PRJ-009 não encontrado"), "{err}");
}

#[test]
fn round_plan_orders_specs_in_waves() {
    let p = Project::new();
    new_project(&p, "Loja");
    valid_decomposition(&p, "PRJ-001");
    let plan = stdout_of(p.vostok().args(["project", "plan", "PRJ-001"]));
    for line in [
        "# Ordem das specs: PRJ-001",
        "| Onda | Specs |",
        "| 1 | P-01, P-03 |",
        "| 2 | P-02 |",
    ] {
        assert!(plan.contains(line), "{line} ausente: {plan}");
    }
    let status = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    for line in ["## Ordem das specs", "| 1 | P-01, P-03 |", "| 2 | P-02 |"] {
        assert!(status.contains(line), "{line} ausente: {status}");
    }
    let order = status.find("## Ordem das specs").expect("seção da ordem");
    let pending = status.find("## Pendências").expect("seção das pendências");
    assert!(order < pending, "{status}");
}

#[test]
fn round_plan_shows_child_specs_and_wave_divergence() {
    let p = Project::new();
    new_project(&p, "Loja");
    assert_eq!(child_spec(&p, "Filha", "PRJ-001", "refined"), "SPEC-001");
    assert_eq!(child_spec(&p, "Avulsa", "PRJ-001", "draft"), "SPEC-002");
    write_requirements(&p, "PRJ-001", &["RP-01"]);
    write_decomposition(
        &p,
        "PRJ-001",
        &[
            "| P-01 | Spec P-01 | feature | objetivo | fronteira | RP-01 | - | 2 | SPEC-001 |"
                .to_string(),
        ],
    );
    let plan = stdout_of(p.vostok().args(["project", "plan", "PRJ-001"]));
    for line in [
        "| 1 | P-01 (SPEC-001: refined) |",
        "Fora da decomposição: SPEC-002.",
        "Aviso: P-01 está na onda 2 em decomposicao.md; a ordem calculada é 1.",
    ] {
        assert!(plan.contains(line), "{line} ausente: {plan}");
    }
}

#[test]
fn round_plan_with_a_cycle_is_refused_and_status_still_works() {
    let p = Project::new();
    new_project(&p, "Loja");
    write_requirements(&p, "PRJ-001", &["RP-01", "RP-02"]);
    write_decomposition(
        &p,
        "PRJ-001",
        &[
            proposed_row("P-01", "feature", "RP-01", "P-02"),
            proposed_row("P-02", "feature", "RP-02", "P-01"),
        ],
    );
    let err = failure_stderr(p.vostok().args(["project", "plan", "PRJ-001"]));
    assert!(
        err.contains(
            "a ordem das specs não pôde ser calculada: dependência circular entre as specs propostas: P-01, P-02"
        ),
        "{err}"
    );
    let status = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    assert!(
        status.contains(
            "A ordem não pôde ser calculada: dependência circular entre as specs propostas: P-01, P-02."
        ),
        "{status}"
    );
}

#[test]
fn round_plan_without_proposed_specs() {
    let p = Project::new();
    new_project(&p, "Loja");
    let plan = stdout_of(p.vostok().args(["project", "plan", "PRJ-001"]));
    assert!(
        plan.contains("Nenhuma spec proposta em decomposicao.md."),
        "{plan}"
    );
    let status = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    assert!(status.contains("## Ordem das specs"), "{status}");
    assert!(status.contains("Nenhuma spec proposta."), "{status}");
}

// --- Análise entre specs (TASK-07) ---

fn set_project_line(project: &Project, id: &str, prefix: &str, line: &str) {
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

fn add_row(project: &Project, id: &str, file: &str, section: &str, row: &str) {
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

fn refined_child(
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

fn snapshot(project: &Project) -> Vec<(PathBuf, String)> {
    fn walk(dir: &std::path::Path, out: &mut Vec<(PathBuf, String)>) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.file_name().is_some_and(|name| name != "estado.yml") {
                let content = fs::read_to_string(&path).unwrap_or_default();
                out.push((path, content));
            }
        }
    }
    let mut out = Vec::new();
    for sub in ["work/projects", "work/specs"] {
        walk(&project.harness().join(sub), &mut out);
    }
    out.sort();
    out
}

fn finding_id(output: &str, kind: &str) -> String {
    let marker = format!("| {kind} |");
    let line = output
        .lines()
        .find(|line| line.contains(&marker))
        .unwrap_or_else(|| panic!("achado {kind} ausente: {output}"));
    line.split('|')
        .nth(1)
        .expect("célula do ID")
        .trim()
        .to_string()
}

fn analyze(project: &Project, id: &str) -> String {
    stdout_of(project.vostok().args(["project", "analyze", id]))
}

fn two_duplicate_children(p: &Project) {
    new_project(p, "Loja");
    set_project_line(p, "PRJ-001", "status:", "status: approved");
    for number in [1, 2] {
        refined_child(
            p,
            number,
            "PRJ-001",
            "refined",
            "O sistema deve exportar o relatório em CSV.",
            "apps/cli/src/commands/report.rs",
        );
    }
}

#[test]
fn analyze_without_refined_children_reports_nothing_to_cross() {
    let p = Project::new();
    new_project(&p, "Loja");
    child_spec(&p, "Rascunho", "PRJ-001", "draft");
    let before = snapshot(&p);
    let out = analyze(&p, "PRJ-001");
    assert!(
        out.contains("Nenhuma spec filha refinada no PRJ-001: não há o que cruzar."),
        "{out}"
    );
    assert_eq!(snapshot(&p), before);
    assert_eq!(state_of(&p, "PRJ-001").rounds.analyze, 0);
}

#[test]
fn analyze_lists_findings_with_stable_ids_and_severity() {
    let p = Project::new();
    two_duplicate_children(&p);
    let before = snapshot(&p);
    let out = analyze(&p, "PRJ-001");
    assert!(out.contains("# Análise do PRJ-001: rodada 1 de 2"), "{out}");
    assert!(
        out.contains("| bloqueia | requisito-duplicado | SPEC-001, SPEC-002 |"),
        "{out}"
    );
    assert!(
        out.contains("| recomenda | caminho-em-comum | SPEC-001, SPEC-002 |"),
        "{out}"
    );
    assert!(
        out.contains("Achados: 2 (1 bloqueia, 1 recomenda, 0 observa)."),
        "{out}"
    );
    for kind in ["requisito-duplicado", "caminho-em-comum"] {
        let id = finding_id(&out, kind);
        let hex = id.strip_prefix("AN-").unwrap_or_else(|| panic!("ID: {id}"));
        assert_eq!(hex.len(), 8, "{id}");
        assert!(hex.chars().all(|c| c.is_ascii_hexdigit()), "{id}");
    }
    assert_eq!(snapshot(&p), before);
    assert_eq!(state_of(&p, "PRJ-001").rounds.analyze, 1);
}

#[test]
fn analyze_marks_the_finding_repeated_in_the_next_round() {
    let p = Project::new();
    two_duplicate_children(&p);
    let first = analyze(&p, "PRJ-001");
    let duplicate = first
        .lines()
        .find(|line| line.contains("| requisito-duplicado |"))
        .expect("linha do duplicado");
    assert!(duplicate.ends_with("| não |"), "{duplicate}");
    let second = analyze(&p, "PRJ-001");
    assert!(
        second.contains("# Análise do PRJ-001: rodada 2 de 2"),
        "{second}"
    );
    let ids = [
        finding_id(&first, "requisito-duplicado"),
        finding_id(&first, "caminho-em-comum"),
    ];
    assert_eq!(finding_id(&second, "requisito-duplicado"), ids[0]);
    assert_eq!(finding_id(&second, "caminho-em-comum"), ids[1]);
    let duplicate = second
        .lines()
        .find(|line| line.contains("| requisito-duplicado |"))
        .expect("linha do duplicado");
    assert!(duplicate.ends_with("| sim |"), "{duplicate}");
    assert!(
        second.contains(&format!(
            "Achados repetidos depois de uma correção, para o usuário decidir: {}, {}",
            ids[0], ids[1]
        )),
        "{second}"
    );
}

#[test]
fn analyze_refuses_a_round_beyond_the_limit() {
    let p = Project::new();
    new_project(&p, "Loja");
    refined_child(&p, 1, "PRJ-001", "refined", "Requisito único.", "apps/a.rs");
    analyze(&p, "PRJ-001");
    analyze(&p, "PRJ-001");
    let err = failure_stderr(p.vostok().args(["project", "analyze", "PRJ-001"]));
    assert!(
        err.contains("a rodada 3 de analyze passa do teto de 2 (project_rounds.analyze)"),
        "{err}"
    );
    assert_eq!(state_of(&p, "PRJ-001").rounds.analyze, 2);
    let path = config_path(&p, "main.yml");
    let content = fs::read_to_string(&path).expect("ler a configuração");
    assert!(content.contains("  analyze: 2\n"));
    fs::write(
        &path,
        content.replacen("  analyze: 2\n", "  analyze: 3\n", 1),
    )
    .expect("gravar a configuração");
    assert!(analyze(&p, "PRJ-001").contains("rodada 3 de 3"));
}

#[test]
fn analyze_checks_contracts_and_project_requirements() {
    let p = Project::new();
    new_project(&p, "Loja");
    set_project_line(&p, "PRJ-001", "status:", "status: approved");
    refined_child(&p, 1, "PRJ-001", "refined", "Exporta CSV.", "apps/a.rs");
    refined_child(&p, 2, "PRJ-001", "refined", "Envia e-mail.", "apps/b.rs");
    write_requirements(&p, "PRJ-001", &["RP-01", "RP-02"]);
    add_row(
        &p,
        "PRJ-001",
        "decomposicao.md",
        "Specs propostas",
        "| P-01 | Filha 1 | feature | objetivo | fronteira | RP-01 | - | 1 | SPEC-001 |",
    );
    for row in [
        "| 1 | API de relatório | SPEC-001 | - | sem consumidor |",
        "| 2 | Fila de envio | - | SPEC-002 | sem produtor |",
        "| 3 | Token de acesso | SPEC-001, SPEC-002 | SPEC-001 | dois produtores |",
    ] {
        add_row(&p, "PRJ-001", "correlacao.md", "Contratos entre specs", row);
    }
    let out = analyze(&p, "PRJ-001");
    for expected in [
        "| bloqueia | contrato-sem-consumidor | SPEC-001 |",
        "| bloqueia | contrato-sem-produtor | SPEC-002 |",
        "| bloqueia | requisito-em-conflito | SPEC-001, SPEC-002 |",
        "| bloqueia | rp-sem-spec | - | RP-02 não é coberto por nenhuma spec filha |",
    ] {
        assert!(out.contains(expected), "{expected}\n{out}");
    }
    assert!(!out.contains("RP-01 não é coberto"), "{out}");
}

#[test]
fn analyze_flags_divergent_terms_between_specs() {
    let p = Project::new();
    new_project(&p, "Loja");
    refined_child(
        &p,
        1,
        "PRJ-001",
        "refined",
        "O campo `parent_id` guarda o pai.",
        "apps/a.rs",
    );
    refined_child(
        &p,
        2,
        "PRJ-001",
        "refined",
        "O campo `parentId` guarda o pai.",
        "apps/b.rs",
    );
    let out = analyze(&p, "PRJ-001");
    assert!(
        out.contains("| recomenda | termo-divergente | SPEC-001, SPEC-002 |"),
        "{out}"
    );
    assert!(!out.contains("requisito-duplicado"), "{out}");
}

#[test]
fn analyze_of_an_unknown_project_is_refused() {
    let p = Project::new();
    let err = failure_stderr(p.vostok().args(["project", "analyze", "PRJ-999"]));
    assert!(err.contains("projeto PRJ-999 não encontrado"), "{err}");
}

// --- Clear e fechamento (TASK-08) ---

fn archived_child(project: &Project, number: u32, parent: &str) -> String {
    let id = format!("SPEC-{number:03}");
    let dir = project.harness().join("work/.archive").join(&id);
    fs::create_dir_all(&dir).expect("pasta do arquivo");
    let content = format!(
        "---\nid: {id}\ntitle: \"Arquivada {number}\"\nstatus: archived\nparent: {parent}\n---\n\n# Arquivada\n"
    );
    fs::write(dir.join("spec.md"), content).expect("gravar a arquivada");
    id
}

// --- Filha cancelada (SPEC-100, TASK-03) ---

fn cancelled_child(project: &Project, number: u32, parent: Option<&str>, reason: &str) -> String {
    let id = format!("SPEC-{number:03}");
    let dir = project.harness().join("work/.archive").join(&id);
    fs::create_dir_all(dir.join("tasks/TASK-01")).expect("pasta da cancelada");
    let parent_line = parent.map(|p| format!("parent: {p}\n")).unwrap_or_default();
    let content = format!(
        "---\nid: {id}\ntitle: \"Cancelada {number}\"\nstatus: cancelled\n{parent_line}cancelled_at: 2026-12-06T18:00:00Z\ncancel_reason: \"{reason}\"\n---\n\n# Cancelada\n"
    );
    fs::write(dir.join("spec.md"), content).expect("gravar a cancelada");
    fs::write(
        dir.join("tasks/TASK-01/estado.yml"),
        format!("id: TASK-01\nspec: {id}\nstatus: done\n"),
    )
    .expect("gravar a tarefa da cancelada");
    id
}

#[test]
fn cancelled_child_is_left_out_of_the_progress_and_listed_with_the_reason() {
    let p = Project::new();
    project_with_children(&p);
    cancelled_child(&p, 4, Some("PRJ-001"), "sem verba");
    let out = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    for line in [
        "| draft | 1 |",
        "| refined | 1 |",
        "| approved | 1 |",
        "Tarefas: 1 de 2 done",
        "## Canceladas",
        "| ID | Título | Motivo |",
        "| SPEC-004 | Cancelada 4 | sem verba |",
    ] {
        assert!(out.contains(line), "{line} ausente em {out}");
    }
    assert!(!out.contains("| cancelled |"), "{out}");
    assert!(!out.contains("SPEC-004 citada"), "{out}");
    let listed = stdout_of(p.vostok().args(["project", "list"]));
    assert!(
        listed.contains("| PRJ-001 | Loja | draft | 3 | 1 draft, 1 refined, 1 approved | 1 de 2 |"),
        "{listed}"
    );
}

#[test]
fn cancelled_child_reopens_its_part_of_the_decomposition() {
    let p = Project::new();
    new_project(&p, "Loja");
    child_spec(&p, "Filha", "PRJ-001", "draft");
    cancelled_child(&p, 4, Some("PRJ-001"), "sem verba");
    let file = project_dir(&p, "PRJ-001").join("decomposicao.md");
    let content = read(file.clone());
    let empty = "| - | - | - | - | - | - | - | - | - |";
    let rows = "| P-01 | Filha | feature | objetivo | fronteira | RP-01 | - | 1 | SPEC-001 |\n\
                | P-02 | Cancelada | feature | objetivo | fronteira | RP-02 | - | 1 | SPEC-004 |";
    assert!(content.contains(empty), "{content}");
    fs::write(&file, content.replacen(empty, rows, 1)).expect("gravar a decomposição");
    let out = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    assert!(
        out.contains("P-02 volta a ficar pendente: SPEC-004 foi cancelada"),
        "{out}"
    );
    assert!(
        !out.contains("SPEC-004 citada em decomposicao.md não foi encontrada"),
        "{out}"
    );
}

#[test]
fn cancelled_child_does_not_block_the_close() {
    let p = Project::new();
    new_project(&p, "Loja");
    set_project_line(&p, "PRJ-001", "status:", "status: approved");
    archived_child(&p, 1, "PRJ-001");
    cancelled_child(&p, 2, Some("PRJ-001"), "fora do recorte");
    let out = stdout_of(p.vostok().args(["project", "close", "PRJ-001"]));
    assert!(
        out.contains("PRJ-001 fechado: arquivadas 1, retiradas 0, canceladas 1."),
        "{out}"
    );
    assert_eq!(state_of(&p, "PRJ-001").status, "closed");
}

#[test]
fn cancelled_only_appear_in_their_own_project() {
    let p = Project::new();
    project_with_children(&p);
    cancelled_child(&p, 5, None, "sem projeto");
    cancelled_child(&p, 6, Some("PRJ-002"), "outro projeto");
    let first = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    assert!(!first.contains("## Canceladas"), "{first}");
    assert!(!first.contains("SPEC-005"), "{first}");
    assert!(!first.contains("SPEC-006"), "{first}");
    let second = stdout_of(p.vostok().args(["project", "status", "PRJ-002"]));
    assert!(
        second.contains("| SPEC-006 | Cancelada 6 | outro projeto |"),
        "{second}"
    );
    assert!(!second.contains("SPEC-005"), "{second}");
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

#[test]
fn clear_refuses_and_lists_what_is_missing() {
    let p = Project::new();
    new_project(&p, "Loja");
    set_project_line(&p, "PRJ-001", "status:", "status: approved");
    child_spec(&p, "Rascunho", "PRJ-001", "draft");
    refined_child(
        &p,
        2,
        "PRJ-001",
        "refined",
        "O sistema deve exportar em CSV.",
        "apps/cli/src/report.rs",
    );
    let err = failure_stderr(p.vostok().args(["project", "mark-clear", "PRJ-001"]));
    assert!(
        err.contains("o PRJ-001 continua em approved; falta para o clear:"),
        "{err}"
    );
    assert!(
        err.contains("- SPEC-001 está em draft; o clear pede refined ou approved"),
        "{err}"
    );
    assert_eq!(state_of(&p, "PRJ-001").status, "approved");
    let draft = draft_of(&p, "SPEC-001");
    let content = read(draft.clone());
    fs::write(
        &draft,
        content.replacen("\nstatus: draft\n", "\nstatus: refined\n", 1),
    )
    .expect("gravar a spec");
    let out = stdout_of(p.vostok().args(["project", "mark-clear", "PRJ-001"]));
    assert!(
        out.contains("PRJ-001 marcado como clear: 2 specs filhas prontas."),
        "{out}"
    );
    assert_eq!(state_of(&p, "PRJ-001").status, "clear");
    assert!(project_file(&p, "PRJ-001", "projeto.md")
        .contains("| clear | Projeto marcado como clear (contratos: "));
}

#[test]
fn clear_refuses_pendencies_and_blocking_findings() {
    let p = Project::new();
    ready_project(&p);
    let child = p.harness().join("work/specs/refined/SPEC-001-filha-1.md");
    let content = read(child.clone());
    fs::write(
        &child,
        content.replacen(
            "| - | Nenhuma | - |",
            "| 1 | Qual o formato? | CSV ou JSON |",
            1,
        ),
    )
    .expect("gravar a filha");
    add_row(
        &p,
        "PRJ-001",
        "projeto.md",
        "Pendências",
        "| 1 | Prazo da entrega | - |",
    );
    add_row(
        &p,
        "PRJ-001",
        "correlacao.md",
        "Contratos entre specs",
        "| 2 | Fila de envio | SPEC-002 | - | sem consumidor |",
    );
    let err = failure_stderr(p.vostok().args(["project", "mark-clear", "PRJ-001"]));
    assert!(
        err.contains("- PRJ-001: pendência aberta: Prazo da entrega"),
        "{err}"
    );
    assert!(
        err.contains("- SPEC-001: pendência aberta: Qual o formato?"),
        "{err}"
    );
    assert!(err.contains("contrato-sem-consumidor"), "{err}");
    assert_eq!(state_of(&p, "PRJ-001").status, "approved");
}

#[test]
fn clear_refuses_a_project_outside_approved() {
    let p = Project::new();
    new_project(&p, "Loja");
    let err = failure_stderr(p.vostok().args(["project", "mark-clear", "PRJ-001"]));
    assert!(
        err.contains("o PRJ-001 está com status 'draft'; só um projeto approved vai a clear"),
        "{err}"
    );
    let q = Project::new();
    ready_project(&q);
    mark_clear(&q);
    let err = failure_stderr(q.vostok().args(["project", "mark-clear", "PRJ-001"]));
    assert!(err.contains("o PRJ-001 já está clear"), "{err}");
}

#[test]
fn clear_returns_to_approved_when_a_contract_changes() {
    let p = Project::new();
    ready_project(&p);
    mark_clear(&p);
    add_row(
        &p,
        "PRJ-001",
        "correlacao.md",
        "Contratos entre specs",
        "| 2 | Fila de envio | SPEC-002 | SPEC-001 | envio |",
    );
    let out = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    assert!(
        out.contains("O PRJ-001 voltou de clear a approved: um contrato de correlacao.md mudou."),
        "{out}"
    );
    assert!(out.contains("Status: approved"), "{out}");
    let loops = read(p.harness().join("work/voltas/PRJ-001.md"));
    assert!(loops.contains("| ciclo-reaberto | PRJ-001 |"), "{loops}");
    assert!(project_file(&p, "PRJ-001", "projeto.md").contains(
        "| reabertura | Projeto voltou de clear a approved: um contrato de correlacao.md mudou |"
    ));
    let again = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    assert!(!again.contains("voltou de clear"), "{again}");
}

#[test]
fn clear_returns_to_approved_when_a_spec_enters_or_leaves() {
    let p = Project::new();
    new_project(&p, "Loja");
    stdout_of(p.vostok().args(["spec", "new", "Avulsa"]));
    refined_child(
        &p,
        2,
        "PRJ-001",
        "refined",
        "O sistema deve exportar em CSV.",
        "apps/cli/src/report.rs",
    );
    refined_child(
        &p,
        3,
        "PRJ-001",
        "refined",
        "O sistema deve importar em CSV.",
        "apps/cli/src/import.rs",
    );
    set_project_line(&p, "PRJ-001", "status:", "status: approved");
    mark_clear(&p);
    let out = stdout_of(
        p.vostok()
            .args(["project", "attach", "PRJ-001", "SPEC-001"]),
    );
    assert!(out.contains("SPEC-001 vinculada a PRJ-001."), "{out}");
    assert!(
        out.contains("O PRJ-001 voltou de clear a approved: o conjunto de specs filhas mudou."),
        "{out}"
    );
    assert_eq!(state_of(&p, "PRJ-001").status, "approved");

    let q = Project::new();
    ready_project(&q);
    mark_clear(&q);
    let out = stdout_of(q.vostok().args([
        "project",
        "detach",
        "PRJ-001",
        "SPEC-002",
        "--motivo",
        "fora do recorte",
    ]));
    assert!(
        out.contains("O PRJ-001 voltou de clear a approved: o conjunto de specs filhas mudou."),
        "{out}"
    );
}

#[test]
fn clear_close_and_archive_with_archived_children() {
    let p = Project::new();
    new_project(&p, "Loja");
    set_project_line(&p, "PRJ-001", "status:", "status: approved");
    archived_child(&p, 1, "PRJ-001");
    archived_child(&p, 2, "PRJ-001");
    let out = stdout_of(p.vostok().args(["project", "close", "PRJ-001"]));
    assert!(
        out.contains("PRJ-001 fechado: arquivadas 2, retiradas 0."),
        "{out}"
    );
    assert_eq!(state_of(&p, "PRJ-001").status, "closed");
    let out = stdout_of(p.vostok().args(["project", "archive", "PRJ-001"]));
    assert!(out.contains("PRJ-001 arquivado em"), "{out}");
    assert!(!project_dir(&p, "PRJ-001").exists());
    let archived = p.harness().join("work/.archive/PRJ-001");
    assert!(read(archived.join("estado.yml")).contains("status: archived"));
    assert!(archived.join("decomposicao.md").is_file());
    let listed = stdout_of(p.vostok().args(["project", "list", "archived"]));
    assert!(listed.contains("| PRJ-001 | Loja | archived |"), "{listed}");
    let all = stdout_of(p.vostok().args(["project", "list"]));
    assert!(all.contains("| PRJ-001 | Loja | archived |"), "{all}");
}

#[test]
fn clear_close_refuses_an_unfinished_child() {
    let p = Project::new();
    new_project(&p, "Loja");
    set_project_line(&p, "PRJ-001", "status:", "status: approved");
    archived_child(&p, 1, "PRJ-001");
    refined_child(
        &p,
        2,
        "PRJ-001",
        "implemented",
        "O sistema deve importar.",
        "apps/cli/src/import.rs",
    );
    let err = failure_stderr(p.vostok().args(["project", "close", "PRJ-001"]));
    assert!(
        err.contains("o PRJ-001 não pode ser fechado; falta:"),
        "{err}"
    );
    assert!(
        err.contains("- SPEC-002 está em implemented; o fechamento pede archived"),
        "{err}"
    );
    assert_eq!(state_of(&p, "PRJ-001").status, "approved");
    stdout_of(p.vostok().args([
        "project",
        "detach",
        "PRJ-001",
        "SPEC-002",
        "--motivo",
        "vai para outro projeto",
    ]));
    let out = stdout_of(p.vostok().args(["project", "close", "PRJ-001"]));
    assert!(
        out.contains("PRJ-001 fechado: arquivadas 1, retiradas 1."),
        "{out}"
    );
}

#[test]
fn clear_archive_refuses_a_project_not_closed() {
    let p = Project::new();
    new_project(&p, "Loja");
    set_project_line(&p, "PRJ-001", "status:", "status: approved");
    let err = failure_stderr(p.vostok().args(["project", "archive", "PRJ-001"]));
    assert!(
        err.contains("o PRJ-001 está com status 'approved'; só um projeto closed é arquivado"),
        "{err}"
    );
    let q = Project::new();
    new_project(&q, "Loja");
    let err = failure_stderr(q.vostok().args(["project", "close", "PRJ-001"]));
    assert!(
        err.contains(
            "o PRJ-001 está com status 'draft'; só um projeto approved ou clear é fechado"
        ),
        "{err}"
    );
}

// --- Aval do projeto (TASK-09) ---

fn clear_project(project: &Project) {
    ready_project(project);
    mark_clear(project);
}

fn failure_stdout(command: &mut assert_cmd::Command) -> String {
    let output = command.assert().failure().get_output().stdout.clone();
    String::from_utf8(output).expect("stdout em UTF-8")
}

fn grant_project(project: &Project, motivo: &str) -> String {
    stdout_of(project.vostok().args([
        "project",
        "autonomy",
        "grant",
        "PRJ-001",
        "--ate",
        "implemented",
        "--motivo",
        motivo,
    ]))
}

fn spec_autonomy_status(project: &Project, spec_id: &str) -> assert_cmd::Command {
    let mut command = project.vostok();
    command.args(["spec", "autonomy", "status", spec_id]);
    command
}

fn child_file(project: &Project, number: u32) -> String {
    read(project.harness().join(format!(
        "work/specs/refined/SPEC-{number:03}-filha-{number}.md"
    )))
}

#[test]
fn autonomy_child_spec_refused_outside_clear() {
    let p = Project::new();
    ready_project(&p);
    set_project_line(&p, "PRJ-001", "status:", "status: proposed");
    let err = failure_stderr(p.vostok().args([
        "spec",
        "autonomy",
        "grant",
        "SPEC-001",
        "--ate",
        "implemented",
        "--motivo",
        "pode seguir",
    ]));
    assert!(
        err.contains(
            "aval recusado para a SPEC-001: o projeto PRJ-001 está em proposed e a spec em refined"
        ),
        "{err}"
    );
    assert!(err.contains("pede o projeto approved ou clear"), "{err}");
    assert!(!child_file(&p, 1).contains("\nautonomy:\n"));

    set_project_line(&p, "PRJ-001", "status:", "status: clear");
    let out = stdout_of(p.vostok().args([
        "spec",
        "autonomy",
        "grant",
        "SPEC-001",
        "--ate",
        "implemented",
        "--motivo",
        "pode seguir",
    ]));
    assert!(
        out.contains("Aval de condução autônoma gravado na SPEC-001"),
        "{out}"
    );

    let q = Project::new();
    stdout_of(q.vostok().args(["spec", "new", "Avulsa"]));
    let out = stdout_of(q.vostok().args([
        "spec",
        "autonomy",
        "grant",
        "SPEC-001",
        "--ate",
        "refined",
        "--motivo",
        "pode seguir",
    ]));
    assert!(
        out.contains("Aval de condução autônoma gravado na SPEC-001"),
        "{out}"
    );
}

#[test]
fn autonomy_project_grant_refused_outside_clear() {
    let p = Project::new();
    ready_project(&p);
    add_row(
        &p,
        "PRJ-001",
        "projeto.md",
        "Pendências",
        "| 1 | Prazo da entrega | - |",
    );
    let err = failure_stderr(p.vostok().args([
        "project",
        "autonomy",
        "grant",
        "PRJ-001",
        "--ate",
        "implemented",
        "--motivo",
        "segue",
    ]));
    assert!(
        err.contains("o PRJ-001 não está clear (status approved); falta para o clear:"),
        "{err}"
    );
    assert!(
        err.contains("- PRJ-001: pendência aberta: Prazo da entrega"),
        "{err}"
    );
    assert!(project_file(&p, "PRJ-001", "estado.yml").contains("\nautonomy: null\n"));
    assert!(!child_file(&p, 1).contains("\nautonomy:\n"));
    assert!(!child_file(&p, 2).contains("\nautonomy:\n"));

    let err = failure_stderr(p.vostok().args([
        "project",
        "autonomy",
        "grant",
        "PRJ-001",
        "--ate",
        "implemented",
        "--motivo",
        "  ",
    ]));
    assert!(
        err.contains("o aval precisa das palavras do usuário em --motivo"),
        "{err}"
    );
}

#[test]
fn autonomy_project_grant_gives_each_child_the_same_limit() {
    let p = Project::new();
    clear_project(&p);
    let out = grant_project(&p, "conduza o projeto");
    assert!(
        out.contains(
            "Aval do projeto gravado no PRJ-001: até implemented, para 2 specs filhas: SPEC-001, SPEC-002."
        ),
        "{out}"
    );
    let state = project_file(&p, "PRJ-001", "estado.yml");
    assert!(
        state.contains(
            "\nautonomy:\n  desde: clear\n  ate: implemented\n  motivo: \"conduza o projeto\"\n"
        ),
        "{state}"
    );
    assert!(state.contains("\n  correlation_hash: "), "{state}");
    assert!(state.contains("\n  children_hash: "), "{state}");
    assert!(state.contains("\n  revogado: null\n"), "{state}");
    for (number, id) in [(1, "SPEC-001"), (2, "SPEC-002")] {
        let out = stdout_of(&mut spec_autonomy_status(&p, id));
        assert!(out.contains("até implemented"), "{out}");
        assert!(
            out.contains("Aval dado pelo projeto PRJ-001 (vostok project autonomy grant PRJ-001)."),
            "{out}"
        );
        assert!(child_file(&p, number).contains("\n  projeto: PRJ-001\n"));
    }
    let out = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    assert!(out.contains("## Aval"), "{out}");
    assert!(
        out.contains("Aval ativo: desde clear, até implemented"),
        "{out}"
    );
    assert!(
        out.contains("Specs filhas sob o aval: SPEC-001, SPEC-002."),
        "{out}"
    );
    let err = failure_stderr(p.vostok().args([
        "project",
        "autonomy",
        "grant",
        "PRJ-001",
        "--ate",
        "implemented",
        "--motivo",
        "de novo",
    ]));
    assert!(
        err.contains(
            "o PRJ-001 já está sob o aval até implemented; revogue antes com vostok project autonomy revoke PRJ-001"
        ),
        "{err}"
    );
}

#[test]
fn autonomy_project_revoke_revokes_every_child() {
    let p = Project::new();
    clear_project(&p);
    grant_project(&p, "conduza o projeto");
    let out = stdout_of(p.vostok().args([
        "project", "autonomy", "revoke", "PRJ-001", "--motivo", "pare",
    ]));
    assert!(
        out.contains("Aval do PRJ-001 revogado; specs filhas revogadas: SPEC-001, SPEC-002."),
        "{out}"
    );
    let out = failure_stdout(&mut spec_autonomy_status(&p, "SPEC-001"));
    assert!(out.contains("foi revogado"), "{out}");
    let out = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    assert!(out.contains("Aval revogado em"), "{out}");
    let err = failure_stderr(p.vostok().args([
        "project", "autonomy", "revoke", "PRJ-001", "--motivo", "pare",
    ]));
    assert!(err.contains("o PRJ-001 não está sob o aval"), "{err}");
    grant_project(&p, "retome");
    stdout_of(&mut spec_autonomy_status(&p, "SPEC-002"));
}

#[test]
fn autonomy_correlation_change_ends_project_and_children() {
    let p = Project::new();
    clear_project(&p);
    grant_project(&p, "conduza o projeto");
    let path = project_dir(&p, "PRJ-001").join("correlacao.md");
    let content = read(path.clone());
    fs::write(path, format!("{content}\nNota: revisar o glossário.\n"))
        .expect("gravar a correlação");
    for id in ["SPEC-001", "SPEC-002"] {
        let out = failure_stdout(&mut spec_autonomy_status(&p, id));
        assert!(
            out.contains(
                "terminou com o projeto: correlacao.md mudou desde o aval; pergunte ao usuário antes de seguir."
            ),
            "{out}"
        );
    }
    let out = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    assert!(out.contains("Aval encerrado: "), "{out}");
}

#[test]
fn autonomy_detach_ends_the_project_aval() {
    let p = Project::new();
    clear_project(&p);
    grant_project(&p, "conduza o projeto");
    stdout_of(p.vostok().args([
        "project",
        "detach",
        "PRJ-001",
        "SPEC-002",
        "--motivo",
        "fora do recorte",
    ]));
    for id in ["SPEC-001", "SPEC-002"] {
        let out = failure_stdout(&mut spec_autonomy_status(&p, id));
        assert!(out.contains("terminou com o projeto: "), "{out}");
    }
    let out = stdout_of(p.vostok().args(["project", "status", "PRJ-001"]));
    assert!(
        out.contains("Aval encerrado: o projeto saiu de clear e está em approved."),
        "{out}"
    );
}

// --- Voltas do projeto (TASK-10) ---

fn set_config(project: &Project, file: &str, from: &str, to: &str) {
    let path = config_path(project, file);
    let content = fs::read_to_string(&path).expect("ler a configuração");
    assert!(content.contains(from), "trecho ausente em {file}: {from}");
    fs::write(&path, content.replacen(from, to, 1)).expect("gravar a configuração");
}

fn voltas(project: &Project) -> String {
    fs::read_to_string(project.harness().join("work/voltas/PRJ-001.md")).unwrap_or_default()
}

fn validate_fails(project: &Project) -> String {
    failure_stderr(project.vostok().args(["project", "validate", "PRJ-001"]))
}

#[test]
fn loops_rejected_validation_recorded_above_the_limit() {
    let p = Project::new();
    new_project(&p, "Loja");
    set_config(
        &p,
        "loops.yml",
        "validacao-recusada: 3",
        "validacao-recusada: 2",
    );
    for _ in 0..2 {
        validate_fails(&p);
    }
    assert!(!voltas(&p).contains("validacao-recusada"), "{}", voltas(&p));
    let err = validate_fails(&p);
    assert!(
        err.contains("- validacao-recusada em PRJ-001: 3 de 2"),
        "{err}"
    );
    let registry = voltas(&p);
    assert!(
        registry.contains("| validacao-recusada | PRJ-001 |"),
        "{registry}"
    );
    assert!(registry.contains("| 3 | 2 |"), "{registry}");

    valid_decomposition(&p, "PRJ-001");
    stdout_of(p.vostok().args(["project", "validate", "PRJ-001"]));
    edit_project_file(
        &p,
        "PRJ-001",
        "decomposicao.md",
        &proposed_row("P-03", "improvement", "RP-03", "-"),
        &proposed_row("P-03", "epico", "RP-03", "-"),
    );
    for _ in 0..2 {
        validate_fails(&p);
    }
    assert_eq!(
        voltas(&p).matches("| validacao-recusada |").count(),
        1,
        "{}",
        voltas(&p)
    );
}

#[test]
fn loops_repeated_approve_counts_reopened_cycle() {
    let p = Project::new();
    new_project(&p, "Loja");
    valid_decomposition(&p, "PRJ-001");
    stdout_of(p.vostok().args(["project", "mark-proposed", "PRJ-001"]));
    stdout_of(p.vostok().args(["project", "approve", "PRJ-001"]));
    assert!(!voltas(&p).contains("ciclo-reaberto"), "{}", voltas(&p));

    let err = failure_stderr(p.vostok().args(["project", "approve", "PRJ-001"]));
    assert!(
        err.contains(
            "o projeto PRJ-001 está com status 'approved'; só um projeto em proposed é aprovado"
        ),
        "{err}"
    );
    assert!(
        err.contains("- ciclo-reaberto em portão project-approve: 2 de 2"),
        "{err}"
    );
    assert!(!err.contains("Freio:"), "{err}");
    let registry = voltas(&p);
    assert!(
        registry.contains("| ciclo-reaberto | portão project-approve |"),
        "{registry}"
    );
    assert!(registry.contains("| 2 | 2 |"), "{registry}");
}

#[test]
fn loops_analyze_without_fewer_blockers_counts_a_stalled_round() {
    let p = Project::new();
    stalled_round_scenario(&p);
    analyze(&p, "PRJ-001");
    assert!(
        !voltas(&p).contains("rodada-sem-progresso"),
        "{}",
        voltas(&p)
    );
    let out = analyze(&p, "PRJ-001");
    assert!(
        out.contains("- rodada-sem-progresso em PRJ-001: 2 de 1"),
        "{out}"
    );
    let registry = voltas(&p);
    assert!(
        registry.contains("| rodada-sem-progresso | PRJ-001 |"),
        "{registry}"
    );
    assert!(registry.contains("| 2 | 1 |"), "{registry}");

    let q = Project::new();
    stalled_round_scenario(&q);
    analyze(&q, "PRJ-001");
    let path = q.harness().join("work/specs/refined/SPEC-002-filha-2.md");
    let content = read(path.clone());
    assert!(content.contains("exportar o relatório"));
    fs::write(
        path,
        content.replacen("exportar o relatório", "importar o relatório", 1),
    )
    .expect("gravar a filha");
    let out = analyze(&q, "PRJ-001");
    assert!(!out.contains("rodada-sem-progresso"), "{out}");
    assert!(
        !voltas(&q).contains("rodada-sem-progresso"),
        "{}",
        voltas(&q)
    );
}

fn stalled_round_scenario(project: &Project) {
    new_project(project, "Loja");
    set_project_line(project, "PRJ-001", "status:", "status: approved");
    refined_child(
        project,
        1,
        "PRJ-001",
        "refined",
        "O sistema deve exportar o relatório em CSV.",
        "apps/cli/src/commands/report.rs",
    );
    refined_child(
        project,
        2,
        "PRJ-001",
        "refined",
        "O sistema deve exportar o relatório em CSV.",
        "apps/cli/src/commands/import.rs",
    );
}

/// O freio só aparece com a contagem no teto vezes o multiplicador, que não desce de 2.
fn repeat_approve_until_brake(project: &Project) -> String {
    set_config(
        project,
        "loops.yml",
        "brake_multiplier: 3",
        "brake_multiplier: 2",
    );
    let mut err = String::new();
    for _ in 0..3 {
        err = failure_stderr(project.vostok().args(["project", "approve", "PRJ-001"]));
    }
    err
}

#[test]
fn loops_project_brake_hidden_under_the_project_aval() {
    let p = Project::new();
    new_project(&p, "Loja");
    valid_decomposition(&p, "PRJ-001");
    stdout_of(p.vostok().args(["project", "mark-proposed", "PRJ-001"]));
    stdout_of(p.vostok().args(["project", "approve", "PRJ-001"]));
    let err = repeat_approve_until_brake(&p);
    assert!(
        err.contains("- ciclo-reaberto em portão project-approve: 4 de 2"),
        "{err}"
    );
    assert!(
        err.contains("Freio: pergunte ao usuário antes de seguir."),
        "{err}"
    );

    let q = Project::new();
    clear_project(&q);
    stdout_of(q.vostok().args([
        "project",
        "autonomy",
        "grant",
        "PRJ-001",
        "--ate",
        "implemented",
        "--motivo",
        "conduza",
    ]));
    let err = repeat_approve_until_brake(&q);
    assert!(
        err.contains("- ciclo-reaberto em portão project-approve: 4 de 2"),
        "{err}"
    );
    assert!(!err.contains("Freio:"), "{err}");
}

#[test]
fn loops_suggest_ignores_archived_projects() {
    let p = Project::new();
    let archived = p.harness().join("work/.archive/PRJ-001");
    fs::create_dir_all(&archived).expect("pasta do projeto arquivado");
    fs::write(
        archived.join("estado.yml"),
        "id: PRJ-001\nstatus: archived\n",
    )
    .expect("gravar o estado");
    let out = stdout_of(p.vostok().args(["loops", "suggest"]));
    assert!(
        out.contains("Sem histórico: nenhuma spec arquivada em work/.archive."),
        "{out}"
    );
}
