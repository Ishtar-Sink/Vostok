//! Comando impedido de gravar diz qual arquivo falhou e não muda nada.

#![cfg(unix)]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use common::{closing, Project};

const SPEC_FILE: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";
// O sinal ignorado é herdado, e a escrita devolve erro em vez de encerrar o processo.
const LIMIT_SCRIPT: &str = "trap '' XFSZ; ulimit -f 0; exec \"$0\" \"$@\"";

fn succeed(project: &Project, args: &[&str]) {
    project.vostok().args(args).assert().success();
}

fn prepared() -> Project {
    let project = Project::new();
    closing::add(&project, "TASK-01", closing::PASSING);
    succeed(&project, &["spec", "new", "Exemplo"]);
    succeed(&project, &["spec", "refine", closing::SPEC, "improvement"]);
    let filler = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fill-refined.py"
    );
    let filled = Command::new("python3")
        .arg(filler)
        .arg(project.root().join(SPEC_FILE))
        .status();
    assert!(filled.expect("rodar o fill-refined.py").success());
    project
}

fn limited(project: &Project, args: &[&str]) -> Output {
    let mut child = Command::new("sh")
        .args(["-c", LIMIT_SCRIPT, env!("CARGO_BIN_EXE_vostok")])
        .args(args)
        .current_dir(project.root())
        .env("PWD", project.root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // O comando que não lê a entrada pode encerrar antes da escrita.
    let _ = child.stdin.take().unwrap().write_all(b"msg\n");
    child.wait_with_output().unwrap()
}

fn collect(dir: &Path, found: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, found);
        } else {
            let content = fs::read(&path).unwrap();
            found.insert(path, content);
        }
    }
}

fn everything(project: &Project) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    collect(project.root(), &mut found);
    found
}

fn assert_blocked(args: &[&str], file: &str) {
    let project = prepared();
    let before = everything(&project);
    let output = limited(&project, args);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert!(
        stderr.contains("não foi possível gravar") && stderr.contains(file),
        "{stderr}"
    );
    let after = everything(&project);
    let changed: Vec<&PathBuf> = before
        .keys()
        .chain(after.keys())
        .filter(|path| before.get(*path) != after.get(*path))
        .collect();
    assert!(changed.is_empty(), "{changed:?}");
}

#[test]
fn ct01_ajuste_da_tarefa_impedido_nao_muda_arquivo() {
    assert_blocked(
        &["task", "adjust", "record", "SPEC-001", "TASK-01", "teste"],
        "registro.md",
    );
}

#[test]
fn ct01_mensagem_de_commit_impedida_nao_cria_arquivo() {
    assert_blocked(
        &["task", "commit", "message", "SPEC-001", "TASK-01"],
        "commit.txt",
    );
}

#[test]
fn ct01_ajuste_da_spec_impedido_nao_muda_arquivo() {
    assert_blocked(
        &["spec", "adjust", "record", "SPEC-001", "teste"],
        "SPEC-001-exemplo.md",
    );
}
