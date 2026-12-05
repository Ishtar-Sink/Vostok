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
