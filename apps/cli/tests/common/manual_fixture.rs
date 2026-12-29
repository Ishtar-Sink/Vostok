//! Projeto com casos de teste manual e a chamada do `vostok task manual` (SPEC-135).

use std::path::PathBuf;

use vostok::commands::evidence_fields::evidence_lines;
use vostok::commands::manual_attachment::{receive, store};
use vostok::commands::manual_progress::{Attachment, Case, Origin, Stage};

use super::cancel_fixture::snapshot;
use super::closing::{self, PASSING, SPEC};
use super::detail_fixture::{run, task_file, write_file};
use super::Project;

pub const TASK: &str = "TASK-01";
pub const TASK_DIR: &str = "vostok/work/tasks/SPEC-001/TASK-01";
/// Caso de antes e depois, com todas as partes do roteiro.
pub const SCRIPT: &str = "- `protecao.png` (manual): resultado da ferramenta no aparelho\n  - Título: A ferramenta não se conecta\n  - Prova: a proteção impede a depuração.\n  - Trecho: o aviso de recusa.\n  - Falha: a ferramenta conecta.\n  - Objetivo: provar que a proteção impede a depuração.\n  - Preparar:\n    1. Instalar a versão de teste no aparelho.\n  - Passos:\n    1. Abrir o aplicativo.\n    2. Tentar conectar a ferramenta.\n  - Antes:\n    1. A ferramenta se conecta.\n    2. O aplicativo abre.\n  - Deve:\n    1. A ferramenta não se conecta.\n  - Falha se: a ferramenta se conecta.\n  - Bordas:\n    1. O aplicativo segue abrindo.";
/// Caso só de depois.
pub const PLAIN: &str = "- `tela.png` (manual): foto da tela\n  - Título: A tela abre\n  - Prova: a tela abre no aparelho.\n  - Trecho: a tela inicial.\n  - Falha: a tela não abre.\n  - Passos:\n    1. Abrir a tela.\n  - Deve:\n    1. A tela abre.";
/// Evidência manual do formato antigo, sem roteiro.
pub const OLD: &str = "- `foto.png` (manual): foto do aparelho\n  - Título: O aviso aparece\n  - Prova: o aviso aparece.\n  - Trecho: o aviso.\n  - Falha: sem aviso.\n  - Deve:\n    1. A foto mostra o aviso.";
const LIMIT: u64 = 1_048_576;

/// TASK-01 pendente, com a `saida.txt` automática como EV-01 e os casos a partir da EV-02.
pub fn written(kinds: &str, evidences: &[&str]) -> Project {
    let p = closing::project(kinds);
    closing::add(&p, TASK, PASSING);
    let verification = task_file(&p, TASK, "verificacao.md");
    let text = format!("{verification}{}\n", evidences.join("\n"));
    write_file(&p, &format!("{TASK_DIR}/verificacao.md"), &text);
    p
}

/// TASK-01 em execução, com as evidências já pedidas.
pub fn running(kinds: &str, evidences: &[&str]) -> Project {
    let p = written(kinds, evidences);
    start_without_comparison(&p);
    decide(&p, &[]);
    p
}

/// Inicia a TASK-01 com o motivo de não haver o antes e apaga o andamento, para os casos ficarem sem
/// nada gravado.
pub fn start_without_comparison(p: &Project) {
    case(p, "protecao.png")
        .update(|progress| {
            progress.before.missing_reason = "sem comparação".to_string();
            Ok(())
        })
        .unwrap();
    closing::start(p, TASK);
    std::fs::remove_dir_all(manual_dir(p)).unwrap();
}

fn manual_dir(p: &Project) -> PathBuf {
    p.root().join(TASK_DIR).join("evidencias/manual")
}

/// Acrescenta a evidência no fim da `verificacao.md` da TASK-01.
pub fn append(p: &Project, evidence: &str) {
    let text = task_file(p, TASK, "verificacao.md");
    let text = format!("{text}{evidence}\n");
    write_file(p, &format!("{TASK_DIR}/verificacao.md"), &text);
}

#[track_caller]
pub fn replace(p: &Project, from: &str, to: &str) {
    let text = task_file(p, TASK, "verificacao.md");
    let changed = text.replace(from, to);
    assert_ne!(text, changed, "{from:?} não está na verificacao.md");
    write_file(p, &format!("{TASK_DIR}/verificacao.md"), &changed);
}

/// Deixa ilegível o andamento do caso.
pub fn broken(p: &Project, name: &str) {
    let dir = manual_dir(p).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("andamento.yml"), "marks: 3\n").unwrap();
}

/// Código, saída padrão e saída de erro do `vostok task manual` da TASK-01.
pub fn manual(p: &Project, args: &[&str]) -> (i32, String, String) {
    let command = ["task", "manual", SPEC, TASK];
    let output = p.vostok().args(command).args(args).output().unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[track_caller]
pub fn shown(p: &Project, args: &[&str]) -> String {
    let (code, stdout, stderr) = manual(p, args);
    assert_eq!(code, 0, "{args:?}: {stdout}{stderr}");
    stdout
}

/// Exige o código e a mensagem, com todos os arquivos do trabalho como estavam.
#[track_caller]
pub fn refused(p: &Project, args: &[&str], code: i32, message: &str) {
    let before = snapshot(p);
    let (found, stdout, stderr) = manual(p, args);
    assert_eq!(found, code, "{args:?}: {stdout}{stderr}");
    assert!(stderr.contains(message), "faltou {message:?} em {stderr}");
    assert!(snapshot(p) == before, "{args:?} mudou arquivos");
}

pub fn evidence(p: &Project, args: &[&str]) -> (bool, String, String) {
    let command = ["task", "evidence", SPEC, TASK];
    run(p, &[command.as_slice(), args].concat())
}

/// Registra a decisão e devolve a saída padrão.
#[track_caller]
pub fn decide(p: &Project, args: &[&str]) -> String {
    let (ok, stdout, stderr) = evidence(p, args);
    assert!(ok, "{args:?}: {stdout}{stderr}");
    stdout
}

/// Exige a recusa do `task evidence` com `message`, sem mudar nenhum arquivo do trabalho.
#[track_caller]
pub fn not_decided(p: &Project, args: &[&str], message: &str) {
    let before = snapshot(p);
    let (ok, stdout, stderr) = evidence(p, args);
    assert!(!ok, "{args:?} foi aceito: {stdout}");
    assert!(stderr.contains(message), "faltou {message:?} em {stderr}");
    assert!(snapshot(p) == before, "{args:?} mudou arquivos");
}

pub fn check(p: &Project) -> (bool, String, String) {
    run(p, &["task", "check", SPEC, TASK])
}

/// Muda o arquivo de "Mudar", como a correção do código faria.
pub fn fix(p: &Project, text: &str) {
    write_file(p, "novo.txt", text);
}

/// Linha mais nova da evidência `id` no `conferencias.md`.
pub fn row(p: &Project, id: &str) -> String {
    let text = task_file(p, TASK, "conferencias.md");
    let start = format!("| {id} |");
    let found = text.lines().rfind(|line| line.starts_with(&start));
    found.unwrap_or_default().to_string()
}

/// Valor de `key` no `estado.yml`.
pub fn field(p: &Project, key: &str) -> String {
    let text = task_file(p, TASK, "estado.yml");
    let prefix = format!("{key}: ");
    let found = text.lines().find_map(|line| line.strip_prefix(&prefix));
    found.unwrap_or_default().to_string()
}

pub fn status(p: &Project) -> String {
    field(p, "status")
}

/// Gera as evidências antecipadas, que levam a tarefa a `awaiting_review` ou a `executed`.
pub fn ahead(p: &Project) {
    closing::checked_ahead(p, SPEC, TASK).assert().success();
}

pub fn reviews(p: &Project) -> String {
    let (ok, stdout, stderr) = run(p, &["task", "reviews", SPEC]);
    assert!(ok, "{stdout}{stderr}");
    assert!(!stderr.contains("Aviso"), "{stderr}");
    stdout
}

pub fn case(p: &Project, name: &str) -> Case {
    let text = task_file(p, TASK, "verificacao.md");
    let dir = p.root().join(TASK_DIR).join("evidencias");
    let locks = p.root().join("travas");
    Case::new(&dir, name, &evidence_lines(&text, name), &locks)
}

pub fn attach(case: &Case, name: &str, bytes: &[u8], origin: Origin) -> Attachment {
    let incoming = receive(case, name, &mut &bytes[..], LIMIT).unwrap();
    store(case, incoming, Stage::After, origin).unwrap().0
}

/// Arquivo a anexar, numa pasta própria fora do trabalho.
pub fn file(p: &Project, relative: &str, bytes: &[u8]) -> PathBuf {
    let path = p.root().join("anexar").join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, bytes).unwrap();
    path
}

#[track_caller]
pub fn has(text: &str, expected: &str) {
    assert!(text.contains(expected), "faltou {expected:?} em:\n{text}");
}

#[track_caller]
pub fn lacks(text: &str, unexpected: &str) {
    assert!(!text.contains(unexpected), "{unexpected:?} em:\n{text}");
}

/// Arquivo da pasta do caso `name`.
pub fn inside(p: &Project, name: &str, relative: &str) -> PathBuf {
    let folder = p.root().join(TASK_DIR).join("evidencias/manual");
    folder.join(name).join(relative)
}

/// O `resultado.yml` da rodada `number`; vazio sem ela.
pub fn round(p: &Project, name: &str, number: u32) -> String {
    let path = inside(p, name, &format!("rodadas/{number}/resultado.yml"));
    std::fs::read_to_string(path).unwrap_or_default()
}

#[track_caller]
pub fn checked(p: &Project) -> String {
    let (ok, stdout, stderr) = check(p);
    assert!(ok, "{stdout}{stderr}");
    stdout
}

#[track_caller]
pub fn corrected(p: &Project) -> String {
    fix(p, "novo\n");
    checked(p)
}

/// Coluna "Estado" da linha mais nova da evidência.
pub fn state(p: &Project, id: &str) -> String {
    let line = row(p, id);
    line.split('|')
        .nth(3)
        .unwrap_or_default()
        .trim()
        .to_string()
}

pub fn note(p: &Project, item: &str, text: &str) {
    case(p, "protecao.png")
        .update(|progress| {
            progress.notes.insert(item.to_string(), text.to_string());
            Ok(())
        })
        .unwrap();
}
