//! Aval próprio da spec filha de um projeto approved (SPEC-120).

mod common;

use std::fs;
use std::path::PathBuf;

use common::{failure_stderr, Project};

fn stdout_of(command: &mut assert_cmd::Command) -> String {
    let output = command.assert().success().get_output().stdout.clone();
    String::from_utf8(output).expect("stdout em UTF-8")
}

fn failure_stdout(command: &mut assert_cmd::Command) -> String {
    let output = command.assert().failure().get_output().stdout.clone();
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

fn mark_clear(project: &Project) {
    stdout_of(project.vostok().args(["project", "mark-clear", "PRJ-001"]));
}

/// Projeto PRJ-001 no status pedido, com a SPEC-001 refined, a SPEC-002 approved e a correlação.
fn ready(p: &Project, status: &str) {
    new_project(p, "Loja");
    set_project_line(p, "PRJ-001", "status:", &format!("status: {status}"));
    refined_child(
        p,
        1,
        "PRJ-001",
        "refined",
        "O sistema deve exportar em CSV.",
        "apps/cli/src/report.rs",
    );
    refined_child(
        p,
        2,
        "PRJ-001",
        "approved",
        "O sistema deve importar em CSV.",
        "apps/cli/src/import.rs",
    );
    add_row(
        p,
        "PRJ-001",
        "correlacao.md",
        "Contratos entre specs",
        "| 1 | API de relatório | SPEC-001 | SPEC-002 | leitura |",
    );
}

fn spec_path(p: &Project, number: u32) -> PathBuf {
    p.harness().join(format!(
        "work/specs/refined/SPEC-{number:03}-filha-{number}.md"
    ))
}

fn spec_file(p: &Project, number: u32) -> String {
    fs::read_to_string(spec_path(p, number)).expect("ler a spec filha")
}

fn set_spec_status(p: &Project, number: u32, status: &str) {
    let content = spec_file(p, number);
    let current = content
        .lines()
        .find_map(|line| line.strip_prefix("status: "))
        .expect("status da spec")
        .to_string();
    let updated = content.replacen(
        &format!("\nstatus: {current}\n"),
        &format!("\nstatus: {status}\n"),
        1,
    );
    fs::write(spec_path(p, number), updated).expect("gravar a spec filha");
}

fn grant(p: &Project, spec_id: &str, ate: &str) -> assert_cmd::Command {
    let mut command = p.vostok();
    command.args([
        "spec",
        "autonomy",
        "grant",
        spec_id,
        "--ate",
        ate,
        "--motivo",
        "conduza esta spec",
    ]);
    command
}

fn status(p: &Project, spec_id: &str) -> assert_cmd::Command {
    let mut command = p.vostok();
    command.args(["spec", "autonomy", "status", spec_id]);
    command
}

fn grant_project(p: &Project) -> String {
    stdout_of(p.vostok().args([
        "project",
        "autonomy",
        "grant",
        "PRJ-001",
        "--ate",
        "implemented",
        "--motivo",
        "conduza o projeto",
    ]))
}

/// Cenário do CT-05: a SPEC-002 com aval próprio até planned e o projeto com aval.
fn own_grant_then_project_grant(p: &Project) -> String {
    ready(p, "approved");
    stdout_of(&mut grant(p, "SPEC-002", "planned"));
    mark_clear(p);
    grant_project(p)
}

#[test]
fn filha_aval_proprio_com_projeto_approved() {
    let p = Project::new();
    ready(&p, "approved");
    set_spec_status(&p, 2, "planned");
    let out = stdout_of(&mut grant(&p, "SPEC-002", "implemented"));
    assert!(
        out.contains(
            "Aval de condução autônoma gravado na SPEC-002: desde planned, até implemented."
        ),
        "{out}"
    );
    let file = spec_file(&p, 2);
    assert!(file.contains("\nautonomy:\n  desde: planned\n"), "{file}");
    assert!(!file.contains("\n  projeto: "), "{file}");
    let out = stdout_of(&mut status(&p, "SPEC-002"));
    assert!(
        out.contains("A SPEC-002 está sob o aval de condução autônoma"),
        "{out}"
    );
}

#[test]
fn filha_recusada_com_projeto_proposed_ou_draft() {
    for project_status in ["proposed", "draft"] {
        let p = Project::new();
        ready(&p, project_status);
        set_spec_status(&p, 2, "planned");
        let err = failure_stderr(&mut grant(&p, "SPEC-002", "implemented"));
        assert!(
            err.contains(&format!(
                "aval recusado para a SPEC-002: o projeto PRJ-001 está em {project_status} e a spec em planned"
            )),
            "{err}"
        );
        assert!(
            err.contains("o aval próprio de uma spec filha pede o projeto approved ou clear"),
            "{err}"
        );
        assert!(!spec_file(&p, 2).contains("\nautonomy:\n"));
    }
}

#[test]
fn filha_recusada_em_draft() {
    let p = Project::new();
    ready(&p, "approved");
    set_spec_status(&p, 1, "draft");
    let err = failure_stderr(&mut grant(&p, "SPEC-001", "implemented"));
    assert!(
        err.contains(
            "aval recusado para a SPEC-001: a spec está em draft e o projeto PRJ-001 em approved"
        ),
        "{err}"
    );
    assert!(
        err.contains("o aval próprio de uma spec filha pede a spec refined, approved ou planned"),
        "{err}"
    );
    assert!(!spec_file(&p, 1).contains("\nautonomy:\n"));
}

#[test]
fn filha_aval_proprio_com_projeto_clear() {
    let p = Project::new();
    ready(&p, "approved");
    mark_clear(&p);
    grant(&p, "SPEC-001", "implemented").assert().success();
    let file = spec_file(&p, 1);
    assert!(file.contains("\nautonomy:\n"), "{file}");
    assert!(!file.contains("\n  projeto: "), "{file}");
    let out = stdout_of(&mut status(&p, "SPEC-001"));
    assert!(
        out.contains("Aval próprio da SPEC-001, não dado pelo projeto PRJ-001."),
        "{out}"
    );
}

#[test]
fn filha_aval_termina_fora_de_approved_e_clear() {
    let p = Project::new();
    ready(&p, "approved");
    grant(&p, "SPEC-002", "implemented").assert().success();
    set_project_line(&p, "PRJ-001", "status:", "status: clear");
    status(&p, "SPEC-002").assert().success();
    set_project_line(&p, "PRJ-001", "status:", "status: closed");
    let out = failure_stdout(&mut status(&p, "SPEC-002"));
    assert!(
        out.contains("O aval da SPEC-002 terminou com o projeto: o projeto PRJ-001 saiu de approved e clear e está em closed; pergunte ao usuário antes de seguir."),
        "{out}"
    );
}

#[test]
fn filha_projeto_pula_a_filha_com_aval_proprio() {
    let p = Project::new();
    let out = own_grant_then_project_grant(&p);
    assert!(
        out.contains(
            "Aval do projeto gravado no PRJ-001: até implemented, para 1 specs filhas: SPEC-001."
        ),
        "{out}"
    );
    assert!(
        out.contains("Specs filhas puladas, com aval próprio: SPEC-002 (até planned)."),
        "{out}"
    );
    let second = spec_file(&p, 2);
    assert!(second.contains("\n  ate: planned\n"), "{second}");
    assert!(!second.contains("\n  projeto: "), "{second}");
    let first = spec_file(&p, 1);
    assert!(first.contains("\n  projeto: PRJ-001\n"), "{first}");
}

#[test]
fn filha_revogar_o_projeto_mantem_o_aval_proprio() {
    let p = Project::new();
    own_grant_then_project_grant(&p);
    let out = stdout_of(p.vostok().args([
        "project", "autonomy", "revoke", "PRJ-001", "--motivo", "pare",
    ]));
    assert!(out.contains("specs filhas revogadas: SPEC-001."), "{out}");
    let out = stdout_of(&mut status(&p, "SPEC-002"));
    assert!(out.contains("até planned"), "{out}");
    let second = spec_file(&p, 2);
    assert!(second.contains("\n  revogado: null\n"), "{second}");
}

#[test]
fn filha_fim_do_aval_do_projeto_mantem_o_aval_proprio() {
    let p = Project::new();
    own_grant_then_project_grant(&p);
    let correlation = project_dir(&p, "PRJ-001").join("correlacao.md");
    let content = fs::read_to_string(&correlation).expect("ler a correlação");
    fs::write(
        &correlation,
        format!("{content}\nNota: revisar o glossário.\n"),
    )
    .expect("gravar a correlação");
    let out = failure_stdout(&mut status(&p, "SPEC-001"));
    assert!(
        out.contains("terminou com o projeto: correlacao.md mudou desde o aval"),
        "{out}"
    );
    status(&p, "SPEC-002").assert().success();
}

#[test]
fn filha_status_diz_a_origem_do_aval() {
    let p = Project::new();
    own_grant_then_project_grant(&p);
    let own = stdout_of(&mut status(&p, "SPEC-002"));
    assert!(
        own.contains("Aval próprio da SPEC-002, não dado pelo projeto PRJ-001."),
        "{own}"
    );
    assert!(!own.contains("Aval dado pelo projeto"), "{own}");
    let from_project = stdout_of(&mut status(&p, "SPEC-001"));
    assert!(
        from_project
            .contains("Aval dado pelo projeto PRJ-001 (vostok project autonomy grant PRJ-001)."),
        "{from_project}"
    );
    assert!(!from_project.contains("Aval próprio"), "{from_project}");
}

#[test]
fn filha_aval_antigo_do_projeto_encerra_como_hoje() {
    let p = Project::new();
    ready(&p, "approved");
    let content = spec_file(&p, 1).replacen(
        "\nparent: PRJ-001\n",
        "\nparent: PRJ-001\nautonomy:\n  desde: refined\n  ate: implemented\n  motivo: \"conduza o projeto\"\n  data: 2026-12-01T10:00:00Z\n  regra: antiga\n  projeto: PRJ-001\n  revogado: null\n",
        1,
    );
    fs::write(spec_path(&p, 1), content).expect("gravar a spec filha");
    let out = failure_stdout(&mut status(&p, "SPEC-001"));
    assert!(
        out.contains("O aval da SPEC-001 terminou com o projeto: o projeto PRJ-001 não tem aval; pergunte ao usuário antes de seguir."),
        "{out}"
    );
}
