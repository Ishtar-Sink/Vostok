//! Casos manuais nas evidências guardadas no projeto pelo `vostok task persist` (SPEC-135, RF-19, CT-18).

mod common;

use std::fs;
use std::path::PathBuf;

use common::closing::SPEC;
use common::detail_fixture::{run, set_config, set_status};
use common::manual_fixture::{
    attach, broken, case, decide, has, lacks, note, running, shown, OLD, PLAIN, SCRIPT, TASK,
    TASK_DIR,
};
use common::Project;
use vostok::commands::evidence_marks::Marks;
use vostok::commands::manual_attachment::{receive, store};
use vostok::commands::manual_progress::{Origin, Stage};

const LIMIT: u64 = 1_048_576;
const ACCEPT: [&str; 4] = ["--reviewed", "EV-02", "--marcas", "1:ok"];
const PHOTO: &str = "manual/tela.png/depois/01-foto.png";

fn ready(evidences: &[&str]) -> Project {
    let p = running("[manual]", evidences);
    set_config(&p, "persist_dir", "docs/evidencias/<SPEC>/<TASK>");
    set_status(&p, TASK, "validating");
    p
}

fn persist(p: &Project, args: &[&str]) -> (bool, String, String) {
    run(p, &[&["task", "persist", SPEC, TASK], args].concat())
}

#[track_caller]
fn persisted(p: &Project, args: &[&str]) -> String {
    let (ok, stdout, stderr) = persist(p, args);
    assert!(ok, "{args:?}: {stdout}{stderr}");
    stdout
}

#[track_caller]
fn refusal(p: &Project, args: &[&str]) -> String {
    let (ok, stdout, stderr) = persist(p, args);
    assert!(!ok, "{args:?} foi aceito: {stdout}");
    stderr
}

fn kept(p: &Project, relative: &str) -> PathBuf {
    let folder = p.root().join("docs/evidencias/SPEC-001/TASK-01");
    folder.join(relative)
}

fn guide(p: &Project) -> String {
    fs::read_to_string(kept(p, "README.md")).unwrap()
}

/// Entrada `## <name>` do guia.
fn entry(p: &Project, name: &str) -> String {
    let text = guide(p);
    let (_, rest) = text.split_once(&format!("\n## {name}\n")).unwrap();
    rest.split("\n## ").next().unwrap().to_string()
}

fn finish_problems(p: &Project) -> String {
    let (ok, stdout, stderr) = run(p, &["task", "finish", SPEC, TASK]);
    assert!(!ok, "{stdout}");
    stderr
}

fn after(p: &Project, name: &str, file: &str, bytes: &[u8]) {
    attach(&case(p, name), file, bytes, Origin::User);
}

/// PLAIN com uma foto e aceito.
fn with_photo() -> Project {
    let p = ready(&[PLAIN]);
    after(&p, "tela.png", "foto.png", b"foto\0um");
    decide(&p, &ACCEPT);
    p
}

fn tested_again(p: &Project, file: &str, bytes: &[u8]) {
    shown(p, &["EV-02", "--retest", "outro aparelho"]);
    after(p, "tela.png", file, bytes);
    decide(p, &ACCEPT);
}

#[test]
fn ct18_persist_copies_the_attachments_and_the_result() {
    let p = ready(&[SCRIPT]);
    let script = case(&p, "protecao.png");
    script
        .update(|progress| {
            progress.before.marks = Marks::parse_option("A1:ok,A2:ok").unwrap();
            Ok(())
        })
        .unwrap();
    let incoming = receive(&script, "antes.png", &mut &b"a\0"[..], LIMIT).unwrap();
    store(&script, incoming, Stage::Before, Origin::User).unwrap();
    after(&p, "protecao.png", "tela.png", b"d\0");
    decide(&p, &["--reviewed", "EV-02", "--marcas", "1:ok,B1:ok"]);
    persisted(&p, &[]);
    let folder = "manual/protecao.png";
    for (file, bytes) in [
        ("antes/01-antes.png", b"a\0"),
        ("depois/01-tela.png", b"d\0"),
    ] {
        let copied = fs::read(kept(&p, &format!("{folder}/{file}"))).unwrap();
        assert_eq!(copied, bytes, "{file}");
    }
    let result = fs::read_to_string(kept(&p, &format!("{folder}/resultado.txt"))).unwrap();
    for part in [
        "Resultado: passou",
        "2. Tentar conectar a ferramenta.",
        "A1. A ferramenta se conecta. [ok]",
        "1. A ferramenta não se conecta. [ok]",
        "- depois/01-tela.png (usuario)",
    ] {
        has(&result, part);
    }
    assert!(!kept(&p, &format!("{folder}/andamento.yml")).exists());
    let entry = entry(&p, "protecao.png");
    has(&entry, "- **Resultado:** passou em 20");
    has(
        &entry,
        "([roteiro, marcas e rodadas](<manual/protecao.png/resultado.txt>))",
    );
    has(&entry, "- **Anexos:**\n  - [antes/01-antes.png](<manual/protecao.png/antes/01-antes.png>) (usuario, SHA-256 `");
    has(
        &entry,
        "  - [depois/01-tela.png](<manual/protecao.png/depois/01-tela.png>) (usuario, SHA-256 `",
    );
    lacks(&guide(&p), "- [manual/");
}

#[test]
fn ct18_persist_accepts_a_case_without_attachment() {
    let p = ready(&[PLAIN]);
    decide(&p, &ACCEPT);
    persisted(&p, &[]);
    let entry = entry(&p, "tela.png");
    has(&entry, "- **Anexos:** nenhum.");
    has(&entry, "sem arquivo próprio; veja Anexos");
    lacks(&entry, "#{");
}

#[test]
fn ct18_persist_refuses_an_untested_or_unreadable_case() {
    let p = ready(&[PLAIN]);
    let untested = refusal(&p, &[]);
    has(&untested, "nada foi copiado");
    has(
        &untested,
        "- tela.png: caso manual sem resultado que valha; peça o teste ao usuário: vostok task manual SPEC-001 TASK-01",
    );
    broken(&p, "tela.png");
    let unreadable = refusal(&p, &[]);
    has(&unreadable, "nada foi copiado");
    has(&unreadable, "andamento.yml");
    lacks(&unreadable, "sem resultado que valha");
    assert!(!kept(&p, "").exists());
}

#[test]
fn ct18_sensitive_note_stops_the_copy() {
    let p = ready(&[SCRIPT]);
    note(&p, "B1", "avisar fulano@exemplo.com");
    let marks = ["--reviewed", "EV-02", "--marcas", "1:ok,B1:ok"];
    shown(&p, &["EV-02", "--no-before", "sem comparação"]);
    decide(&p, &marks);
    let result = "manual/protecao.png/resultado.txt";
    let refused = refusal(&p, &[]);
    has(&refused, &format!("{result}:"));
    lacks(&refused, "fulano@");
    persisted(&p, &["--redact", result]);
    let copied = fs::read_to_string(kept(&p, result)).unwrap();
    has(&copied, "Nota: avisar");
    lacks(&copied, "fulano@");
    persisted(&p, &["--exclude", result]);
    assert!(!kept(&p, result).exists());
    let entry = entry(&p, "protecao.png");
    has(&entry, "- **Resultado:** passou em 20");
    lacks(&entry, "resultado.txt>");
}

#[test]
fn ct18_sensitive_text_attachment_stops_the_copy() {
    let p = ready(&[PLAIN]);
    after(&p, "tela.png", "log.txt", b"fulano@exemplo.com\n");
    decide(&p, &ACCEPT);
    let refused = refusal(&p, &[]);
    has(&refused, "- manual/tela.png/depois/01-log.txt:1: e-mail");
    assert!(!kept(&p, "").exists());
}

#[test]
fn ct18_image_attachment_needs_a_review() {
    let p = with_photo();
    let output = persisted(&p, &[]);
    let (_, pending) = output.split_once("Binários sem revisão").unwrap();
    has(pending, &format!("- {PHOTO}"));
    has(&finish_problems(&p), "campo a preencher");
    persisted(&p, &["--reviewed", &format!("{PHOTO}=agente")]);
    let line = |p: &Project| {
        let entry = entry(p, "tela.png");
        let found = entry.lines().find(|line| line.contains(PHOTO));
        found.unwrap_or_default().to_string()
    };
    let reviewed = line(&p);
    has(&reviewed, "Revisão: revisado pelo agente em 20");
    lacks(&persisted(&p, &[]), "Binários sem revisão");
    assert_eq!(line(&p), reviewed);
}

#[test]
fn ct18_review_is_not_kept_for_another_file() {
    let p = with_photo();
    persisted(&p, &["--reviewed", &format!("{PHOTO}=agente")]);
    tested_again(&p, "foto.png", b"foto\0dois");
    let output = persisted(&p, &[]);
    let (_, pending) = output.split_once("Binários sem revisão").unwrap();
    has(pending, &format!("- {PHOTO}"));
    lacks(&entry(&p, "tela.png"), "revisado pelo agente");
    assert_eq!(fs::read(kept(&p, PHOTO)).unwrap(), b"foto\0dois");
}

#[test]
fn ct18_outdated_guide_is_refused_and_redone() {
    let p = with_photo();
    let old = "o guia README.md não traz o teste atual de tela.png; execute vostok task persist SPEC-001 TASK-01 de novo";
    persisted(&p, &["--reviewed", &format!("{PHOTO}=agente")]);
    lacks(&finish_problems(&p), old);
    tested_again(&p, "nova.png", b"nova\0");
    has(&finish_problems(&p), old);
    persisted(&p, &[]);
    assert!(!kept(&p, PHOTO).exists());
    assert!(kept(&p, "manual/tela.png/depois/01-nova.png").is_file());
    lacks(&finish_problems(&p), old);
    fs::write(kept(&p, "manual/tela.png/alheio.txt"), "x").unwrap();
    let refused = refusal(&p, &[]);
    has(&refused, "arquivos que não vieram do vostok task persist");
    has(&refused, "- manual/tela.png/alheio.txt");
}

#[test]
fn ct18_attachment_over_the_limit_is_only_registered() {
    let p = ready(&[PLAIN]);
    set_config(&p, "persist_max_mb", "0.001");
    after(&p, "tela.png", "foto.png", &[0; 2048]);
    decide(&p, &ACCEPT);
    persisted(&p, &[]);
    let entry = entry(&p, "tela.png");
    let line = entry.lines().find(|line| line.contains("01-foto.png"));
    let line = line.unwrap();
    has(line, "- depois/01-foto.png (usuario, SHA-256 `");
    has(line, "(não copiado: ");
    has(line, "Revisão: não copiado.");
    assert!(!kept(&p, PHOTO).exists());
}

#[test]
fn ct18_attachment_name_with_equals_sign_is_reviewed() {
    let p = ready(&[PLAIN]);
    after(&p, "tela.png", "a=b.png", b"a\0");
    decide(&p, &ACCEPT);
    let review = "manual/tela.png/depois/01-a=b.png=agente";
    lacks(
        &persisted(&p, &["--reviewed", review]),
        "Binários sem revisão",
    );
    has(&entry(&p, "tela.png"), "revisado pelo agente");
}

#[test]
fn ct18_old_evidence_file_is_persisted_as_before() {
    let p = ready(&[OLD]);
    let photo = p.root().join(TASK_DIR).join("evidencias/foto.png");
    fs::write(photo, b"foto\0").unwrap();
    decide(&p, &ACCEPT);
    persisted(&p, &["--reviewed", "foto.png=agente"]);
    assert_eq!(fs::read(kept(&p, "foto.png")).unwrap(), b"foto\0");
    assert!(!kept(&p, "manual").exists());
    lacks(&guide(&p), "**Resultado:**");
}

#[test]
fn ct18_old_evidence_copy_does_not_hold_the_new_test() {
    let p = ready(&[OLD]);
    let photo = p.root().join(TASK_DIR).join("evidencias/foto.png");
    fs::write(photo, b"foto\0").unwrap();
    decide(&p, &ACCEPT);
    persisted(&p, &["--reviewed", "foto.png=agente"]);
    let ids = ["task", "manual", "SPEC-001", "TASK-01", "EV-02"];
    let (ok, _, stderr) = run(&p, &[&ids[..], &["--retest", "mudou o texto"]].concat());
    assert!(ok, "{stderr}");
    after(&p, "foto.png", "nova.png", b"nova\0");
    decide(&p, &ACCEPT);
    let new = "manual/foto.png/depois/01-nova.png";
    persisted(&p, &["--reviewed", &format!("{new}=agente")]);
    assert!(kept(&p, new).is_file());
    assert!(!kept(&p, "foto.png").exists());
}

#[test]
fn ct18_missing_automatic_evidence_still_refuses() {
    let p = ready(&[PLAIN]);
    decide(&p, &ACCEPT);
    let log = p.root().join(TASK_DIR).join("evidencias/saida.txt");
    fs::remove_file(log).unwrap();
    has(&refusal(&p, &[]), "evidência saida.txt não encontrada em");
}
