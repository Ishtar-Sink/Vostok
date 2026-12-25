//! Testes da onda do projeto gravada no front-matter das specs filhas (SPEC-117, RF-17 a RF-22, CB-02 a CB-04).

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use common::vostok_at;
use tempfile::TempDir;
use vostok::support::frontmatter_get;

const DECOMPOSITION: &str = "vostok/work/projects/PRJ-001/decomposicao.md";
const EMPTY_ROW: &str = "| - | - | - | - | - | - | - | - | - |";

struct Workspace {
    dir: TempDir,
}

impl Workspace {
    fn new() -> Self {
        let dir = TempDir::new().expect("criar pasta temporária");
        vostok_at(dir.path())
            .args(["init", "--yes", "--tools", "codex"])
            .assert()
            .success();
        Self { dir }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = vostok_at(self.dir.path());
        command.args(args);
        command
    }

    fn run(&self, args: &[&str]) -> String {
        let output = self.command(args).assert().success().get_output().clone();
        String::from_utf8(output.stdout).expect("stdout em UTF-8")
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.dir.path().join(relative)
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).expect("ler arquivo")
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().expect("pasta pai")).expect("criar pasta");
        fs::write(path, content).expect("gravar arquivo");
    }

    fn new_project(&self) {
        self.run(&["project", "new", "Loja"]);
    }

    fn requirements(&self) {
        let path = "vostok/work/projects/PRJ-001/projeto.md";
        let rows: Vec<String> = ["RP-01", "RP-02", "RP-03"]
            .iter()
            .map(|rp| format!("| {rp} | Requisito {rp} |"))
            .collect();
        let content = self.read(path).replacen("| - | - |", &rows.join("\n"), 1);
        self.write(path, &content);
    }

    /// Cada tupla é (ID P-NN, onda, coluna Spec); `-` deixa a célula vazia.
    fn decomposition(&self, rows: &[(&str, &str, &str)]) {
        self.requirements();
        let lines: Vec<String> = rows
            .iter()
            .map(|(id, wave, spec)| {
                format!("| {id} | Spec {id} | feature | objetivo de {id} | fronteira de {id} | RP-01, RP-02, RP-03 | - | {wave} | {spec} |")
            })
            .collect();
        let content = self
            .read(DECOMPOSITION)
            .replacen(EMPTY_ROW, &lines.join("\n"), 1);
        self.write(DECOMPOSITION, &content);
    }

    fn change_wave_cell(&self, from: &str, to: &str) {
        let content = self.read(DECOMPOSITION);
        let from_cell = format!("| {from} | SPEC-001 |");
        assert!(content.contains(&from_cell), "célula ausente: {from_cell}");
        self.write(
            DECOMPOSITION,
            &content.replacen(&from_cell, &format!("| {to} | SPEC-001 |"), 1),
        );
    }

    fn approve(&self) {
        let shown = self.run(&["project", "mark-proposed", "PRJ-001"]);
        let version = common::approval::version_in(&shown);
        self.run(&["project", "approve", "PRJ-001", "--version", &version]);
    }

    fn spec_file(&self, id: &str) -> PathBuf {
        let dir = self.path("vostok/work/specs/draft");
        let prefix = format!("{id}-");
        fs::read_dir(dir)
            .expect("pasta dos rascunhos")
            .flatten()
            .map(|entry| entry.path())
            .find(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(&prefix))
            })
            .unwrap_or_else(|| panic!("rascunho de {id} ausente"))
    }

    fn wave_of(&self, id: &str) -> String {
        wave_in(&self.spec_file(id))
    }
}

fn wave_in(path: &Path) -> String {
    frontmatter_get(path, "project_wave").unwrap_or_default()
}

fn has_wave_line(path: &Path) -> bool {
    fs::read_to_string(path)
        .expect("ler a spec")
        .lines()
        .any(|line| line.starts_with("project_wave:"))
}

/// Projeto aprovado com a SPEC-001 na onda `wave` e o `decomposicao.md` com a célula dela.
fn approved_with_wave(wave: &str) -> Workspace {
    let workspace = Workspace::new();
    workspace.new_project();
    workspace.decomposition(&[("P-01", wave, "-")]);
    workspace.approve();
    let content = workspace.read(DECOMPOSITION);
    assert!(
        content.contains(&format!("| {wave} | SPEC-001 |")),
        "{content}"
    );
    workspace
}

#[test]
fn ct16_approve_writes_the_wave_of_each_row() {
    let workspace = Workspace::new();
    workspace.new_project();
    workspace.decomposition(&[("P-01", "1", "-"), ("P-02", "2", "-")]);
    workspace.approve();
    assert_eq!(workspace.wave_of("SPEC-001"), "1");
    assert_eq!(workspace.wave_of("SPEC-002"), "2");
}

#[test]
fn cb02_approve_skips_a_row_without_wave() {
    let workspace = Workspace::new();
    workspace.new_project();
    workspace.decomposition(&[("P-01", "-", "-")]);
    workspace.approve();
    let file = workspace.spec_file("SPEC-001");
    assert_eq!(wave_in(&file), "");
    assert!(!has_wave_line(&file));
}

#[test]
fn ct17_adjust_record_updates_a_moved_spec() {
    let workspace = approved_with_wave("2");
    workspace.change_wave_cell("2", "3");
    workspace.run(&[
        "project",
        "adjust",
        "record",
        "PRJ-001",
        "P-01 foi para a onda 3",
    ]);
    assert_eq!(workspace.wave_of("SPEC-001"), "3");
}

#[test]
fn cb03_adjust_record_drops_the_field_when_the_wave_is_emptied() {
    let workspace = approved_with_wave("2");
    assert!(has_wave_line(&workspace.spec_file("SPEC-001")));
    workspace.change_wave_cell("2", "-");
    workspace.run(&[
        "project",
        "adjust",
        "record",
        "PRJ-001",
        "P-01 ficou sem onda",
    ]);
    assert!(!has_wave_line(&workspace.spec_file("SPEC-001")));
}

#[test]
fn ct17_adjust_record_manual_syncs_the_wave() {
    let workspace = approved_with_wave("2");
    workspace.change_wave_cell("2", "3");
    workspace.run(&["project", "adjust", "record-manual", "PRJ-001"]);
    assert_eq!(workspace.wave_of("SPEC-001"), "3");
}

#[test]
fn ct17_adjust_record_leaves_a_foreign_spec_alone() {
    let workspace = Workspace::new();
    workspace.run(&["spec", "new", "Avulsa"]);
    workspace.new_project();
    workspace.decomposition(&[("P-01", "2", "SPEC-001")]);
    workspace.approve();
    workspace.change_wave_cell("2", "3");
    workspace.run(&[
        "project",
        "adjust",
        "record",
        "PRJ-001",
        "P-01 foi para a onda 3",
    ]);
    let file = workspace.spec_file("SPEC-001");
    assert!(!has_wave_line(&file));
    assert_eq!(frontmatter_get(&file, "parent").unwrap_or_default(), "");
}

#[test]
fn ct18_attach_writes_the_wave_of_the_row() {
    let workspace = Workspace::new();
    workspace.run(&["spec", "new", "Avulsa"]);
    workspace.new_project();
    workspace.decomposition(&[("P-01", "2", "SPEC-001")]);
    workspace.approve();
    workspace.run(&["project", "attach", "PRJ-001", "SPEC-001"]);
    assert_eq!(workspace.wave_of("SPEC-001"), "2");
}

#[test]
fn ct18_attach_of_a_spec_outside_the_decomposition_writes_nothing() {
    let workspace = Workspace::new();
    workspace.new_project();
    workspace.decomposition(&[("P-01", "2", "-")]);
    workspace.approve();
    workspace.run(&["spec", "new", "Avulsa"]);
    workspace.run(&["project", "attach", "PRJ-001", "SPEC-002"]);
    let file = workspace.spec_file("SPEC-002");
    assert_eq!(
        frontmatter_get(&file, "parent").unwrap_or_default(),
        "PRJ-001"
    );
    assert!(!has_wave_line(&file));
}

#[test]
fn ct18_detach_removes_the_field() {
    let workspace = Workspace::new();
    workspace.run(&["spec", "new", "Avulsa"]);
    workspace.new_project();
    workspace.decomposition(&[("P-01", "2", "SPEC-001")]);
    workspace.approve();
    workspace.run(&["project", "attach", "PRJ-001", "SPEC-001"]);
    assert_eq!(wave_in(&workspace.spec_file("SPEC-001")), "2");
    workspace.run(&[
        "project", "detach", "PRJ-001", "SPEC-001", "--motivo", "saiu",
    ]);
    let file = workspace.spec_file("SPEC-001");
    assert_eq!(frontmatter_get(&file, "parent").unwrap_or_default(), "");
    assert!(!has_wave_line(&file));
}

#[test]
fn ct19_update_fills_the_missing_wave() {
    let workspace = approved_with_wave("1");
    let file = workspace.spec_file("SPEC-001");
    let content = fs::read_to_string(&file).expect("ler a spec");
    let without: Vec<&str> = content
        .lines()
        .filter(|line| !line.starts_with("project_wave:"))
        .collect();
    fs::write(&file, format!("{}\n", without.join("\n"))).expect("gravar a spec");
    let output = workspace.run(&["update"]);
    assert_eq!(wave_in(&file), "1");
    assert!(
        output.contains("project_wave gravado: SPEC-001 (PRJ-001)"),
        "{output}"
    );
}

#[test]
fn ct19_update_keeps_an_existing_wave() {
    let workspace = approved_with_wave("1");
    let file = workspace.spec_file("SPEC-001");
    let content = fs::read_to_string(&file).expect("ler a spec");
    fs::write(
        &file,
        content.replacen("project_wave: 1", "project_wave: 9", 1),
    )
    .expect("gravar a spec");
    let output = workspace.run(&["update"]);
    assert_eq!(wave_in(&file), "9");
    assert!(!output.contains("project_wave gravado"), "{output}");
}

#[test]
fn ct19_second_update_writes_no_wave() {
    let workspace = approved_with_wave("1");
    let file = workspace.spec_file("SPEC-001");
    let content = fs::read_to_string(&file).expect("ler a spec");
    let without: Vec<&str> = content
        .lines()
        .filter(|line| !line.starts_with("project_wave:"))
        .collect();
    fs::write(&file, format!("{}\n", without.join("\n"))).expect("gravar a spec");
    let first = workspace.run(&["update"]);
    assert!(first.contains("project_wave gravado"), "{first}");
    let second = workspace.run(&["update"]);
    assert!(!second.contains("project_wave gravado"), "{second}");
}

#[cfg(feature = "painel")]
mod painel_read {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{SocketAddr, TcpStream};
    use std::process::{Child, Command, Stdio};
    use std::time::Duration;

    use super::Workspace;

    struct Running {
        child: Child,
        address: SocketAddr,
    }

    impl Drop for Running {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    fn start(folder: &std::path::Path) -> Running {
        let mut child = Command::new(env!("CARGO_BIN_EXE_vostok"))
            .args(["painel", "--sem-navegador", "--porta", "0", "--pasta"])
            .arg(folder)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        std::thread::spawn(move || std::io::copy(&mut output, &mut std::io::sink()));
        let address = line
            .split_whitespace()
            .last()
            .and_then(|url| url.strip_prefix("http://"))
            .and_then(|rest| rest.strip_suffix('/'))
            .unwrap_or_else(|| panic!("sem URL na saída: {line:?}"))
            .parse()
            .unwrap();
        Running { child, address }
    }

    fn get(address: SocketAddr, target: &str) -> String {
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        let raw = format!(
            "GET {target} HTTP/1.1\r\nHost: x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(raw.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    fn body(response: &str) -> serde_json::Value {
        let (_, text) = response.split_once("\r\n\r\n").unwrap();
        serde_json::from_str(text).unwrap_or_else(|error| panic!("{error}: {response}"))
    }

    fn child_spec(workspace: &Workspace, id: &str, extra: &str) {
        workspace.write(
            &format!("vostok/work/specs/refined/{id}-filha.md"),
            &format!("---\nid: {id}\ntitle: \"Filha\"\nstatus: refined\nparent: PRJ-001\n{extra}type: feature\n---\n\n# Spec\n"),
        );
    }

    #[test]
    fn ct20_painel_spec_carries_project_wave() {
        let workspace = Workspace::new();
        child_spec(&workspace, "SPEC-101", "project_wave: 2\n");
        child_spec(&workspace, "SPEC-102", "");
        let running = start(workspace.dir.path());
        let with_wave = body(&get(running.address, "/api/specs/SPEC-101"));
        let without = body(&get(running.address, "/api/specs/SPEC-102"));
        assert_eq!(with_wave["meta"]["project_wave"], "2");
        assert_eq!(without["meta"]["project_wave"], "");
    }
}
