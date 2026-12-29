//! Casos manuais nos documentos finais: o resultado, os anexos e as rodadas (SPEC-135, RF-19, CT-18).

mod common;

use std::fs;

use common::cancel_fixture::set_state;
use common::finalize_light::{passes, read, run, write_spec};
use common::manual_fixture::{
    attach, broken, case, corrected, decide, has, inside, lacks, note, replace, running, OLD,
    PLAIN, SCRIPT, TASK, TASK_DIR,
};
use common::Project;
use vostok::commands::evidence_marks::Marks;
use vostok::commands::manual_attachment::{receive, store};
use vostok::commands::manual_progress::{Origin, Stage};

const WORK: &str = "vostok/work/finalize/SPEC-001";
const LIMIT: u64 = 1_048_576;
/// `antes`, `depois`, `falhou` e `passou` em base64.
const BEFORE_64: &str = "base64,YW50ZXM=";
const AFTER_64: &str = "base64,ZGVwb2lz";
const FAILED_64: &str = "base64,ZmFsaG91";
const PASSED_64: &str = "base64,cGFzc291";

fn finished(evidences: &[&str]) -> Project {
    let p = running("[manual]", evidences);
    write_spec(&p);
    p
}

fn close(p: &Project) {
    set_state(p, TASK, "status", "done");
}

fn with_before(p: &Project) {
    let case = case(p, "protecao.png");
    case.update(|progress| {
        progress.before.marks = Marks::parse_option("A1:ok,A2:ok").unwrap();
        Ok(())
    })
    .unwrap();
    let incoming = receive(&case, "antes.png", &mut &b"antes"[..], LIMIT).unwrap();
    store(&case, incoming, Stage::Before, Origin::User).unwrap();
}

fn after(p: &Project, name: &str, file: &str, bytes: &[u8]) {
    attach(&case(p, name), file, bytes, Origin::User);
}

fn accepted(p: &Project, id: &str, marks: &str) {
    decide(p, &["--reviewed", id, "--marcas", marks]);
}

fn evidence_doc(p: &Project) -> String {
    for step in ["create", "validate", "build"] {
        passes(p, &["finalize", step, "SPEC-001"]);
    }
    read(p, &format!("{WORK}/evidencias.html"))
}

fn sources(p: &Project) -> String {
    passes(p, &["finalize", "sources", "SPEC-001"])
}

#[track_caller]
fn refused_build(p: &Project) -> String {
    passes(p, &["finalize", "create", "SPEC-001"]);
    let problem = |stderr: &str| {
        let found = stderr.lines().find(|line| line.contains("TASK-01: "));
        found.unwrap_or_default().trim().to_string()
    };
    let (code, stdout, stderr) = run(p, &["finalize", "validate", "SPEC-001"]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    let (build, _, at_build) = run(p, &["finalize", "build", "SPEC-001"]);
    assert_eq!(build, 1, "{at_build}");
    assert_ne!(problem(&stderr), "", "{stderr}");
    assert_eq!(problem(&stderr), problem(&at_build));
    stderr
}

#[track_caller]
fn in_order(text: &str, parts: &[&str]) {
    let mut rest = text;
    for part in parts {
        let found = rest.find(part);
        let start = found.unwrap_or_else(|| panic!("faltou {part:?}, nesta ordem, em:\n{text}"));
        rest = &rest[start + part.len()..];
    }
}

#[test]
fn ct18_document_shows_result_and_attachments() {
    let p = finished(&[SCRIPT]);
    with_before(&p);
    after(&p, "protecao.png", "tela.png", b"depois");
    note(&p, "B1", "abriu em dois aparelhos");
    accepted(&p, "EV-02", "1:ok,B1:ok");
    close(&p);
    has(
        &sources(&p),
        "passou; anexos: antes/01-antes.png, depois/01-tela.png",
    );
    let doc = evidence_doc(&p);
    let parts = [
        "Resultado: passou",
        "Deve acontecer:",
        "Nota: abriu em dois aparelhos",
        "antes/01-antes.png (usuario)",
        BEFORE_64,
        "depois/01-tela.png (usuario)",
        AFTER_64,
    ];
    in_order(&doc, &parts);
    assert_eq!(doc.matches("<img ").count(), 2, "{doc}");
}

#[test]
fn ct18_case_without_attachment_says_so() {
    let p = finished(&[PLAIN]);
    accepted(&p, "EV-02", "1:ok");
    close(&p);
    has(&sources(&p), "passou; sem anexo");
    let doc = evidence_doc(&p);
    has(&doc, "Resultado: passou: sem anexo");
    has(&doc, "Sem anexo.");
}

#[test]
fn ct18_earlier_rounds_are_listed_without_the_files() {
    let p = finished(&[PLAIN]);
    after(&p, "tela.png", "falhou.png", b"falhou");
    let refusal = ["--rejected", "EV-02", "--motivo", "não abriu"];
    decide(&p, &[&refusal[..], &["--marcas", "1:falhou"]].concat());
    corrected(&p);
    after(&p, "tela.png", "passou.png", b"passou");
    accepted(&p, "EV-02", "1:ok");
    close(&p);
    let doc = evidence_doc(&p);
    let parts = [
        PASSED_64,
        "Rodada 1: recusada em",
        "não abriu",
        "Marcas: 1:falhou",
        "Anexos: depois/01-falhou.png",
    ];
    in_order(&doc, &parts);
    lacks(&doc, FAILED_64);
}

#[test]
fn ct18_text_of_the_user_is_not_markup() {
    let p = finished(&[SCRIPT]);
    with_before(&p);
    note(&p, "B1", "<b>x</b> 1. y");
    accepted(&p, "EV-02", "1:ok,B1:ok");
    close(&p);
    let doc = evidence_doc(&p);
    has(&doc, "Nota: &lt;b&gt;x&lt;/b&gt; 1. y");
    lacks(&doc, "<b>x</b>");
}

#[test]
fn ct18_files_kept_out_of_the_document_do_not_collide() {
    let second = PLAIN.replace("tela.png", "segunda.png");
    let p = finished(&[PLAIN, &second]);
    after(&p, "tela.png", "a.mov", b"um");
    after(&p, "segunda.png", "a.mov", b"dois");
    accepted(&p, "EV-02", "1:ok");
    accepted(&p, "EV-03", "1:ok");
    close(&p);
    let doc = evidence_doc(&p);
    for (name, bytes) in [("tela.png", b"um".as_slice()), ("segunda.png", b"dois")] {
        let link = format!("assets/TASK-01/manual/{name}/depois/01-a.mov");
        has(&doc, &format!("href=\"{link}\""));
        let copied = p.root().join(WORK).join(&link);
        assert_eq!(fs::read(copied).unwrap(), bytes);
    }
}

#[test]
fn ct18_case_counts_once() {
    let p = finished(&[PLAIN]);
    for file in ["a.png", "b.mov", "c.mov"] {
        after(&p, "tela.png", file, file.as_bytes());
    }
    accepted(&p, "EV-02", "1:ok");
    close(&p);
    passes(&p, &["finalize", "create", "SPEC-001"]);
    let built = passes(&p, &["finalize", "build", "SPEC-001"]);
    has(&built, "assets/ (1 evidência(s) fora do documento)");
}

#[test]
fn ct18_missing_attachment_file_does_not_block() {
    let p = finished(&[PLAIN]);
    after(&p, "tela.png", "tela.png", b"depois");
    accepted(&p, "EV-02", "1:ok");
    close(&p);
    fs::remove_file(inside(&p, "tela.png", "depois/01-tela.png")).unwrap();
    let doc = evidence_doc(&p);
    in_order(&doc, &["01-tela.png", "arquivo ausente"]);
}

#[test]
fn ct18_untested_case_refuses_the_documents() {
    let p = finished(&[PLAIN]);
    close(&p);
    let problem = refused_build(&p);
    has(&problem, "caso manual sem resultado que valha: tela.png");
    has(&problem, "vostok task manual SPEC-001 TASK-01");
    lacks(&problem, "evidência ausente");
}

#[test]
fn ct18_changed_script_refuses_the_documents() {
    let p = finished(&[PLAIN]);
    accepted(&p, "EV-02", "1:ok");
    replace(&p, "Abrir a tela.", "Abrir a tela inicial.");
    close(&p);
    has(
        &refused_build(&p),
        "caso manual sem resultado que valha: tela.png",
    );
}

#[test]
fn ct18_unreadable_case_refuses_the_documents() {
    let p = finished(&[PLAIN]);
    broken(&p, "tela.png");
    close(&p);
    has(&refused_build(&p), "caso manual ilegível: tela.png: ");
}

#[test]
fn ct18_old_evidence_file_stays_as_it_was() {
    let p = finished(&[OLD]);
    let photo = p.root().join(TASK_DIR).join("evidencias/foto.png");
    fs::write(photo, "depois").unwrap();
    accepted(&p, "EV-02", "1:ok");
    close(&p);
    has(&sources(&p), "foto.png` (manual): existe");
    let doc = evidence_doc(&p);
    has(&doc, AFTER_64);
    lacks(&doc, "Resultado:");
    lacks(&doc, "Sem anexo.");
}

#[test]
fn ct18_sources_cite_the_file_kept_in_the_old_place() {
    let p = finished(&[PLAIN]);
    let photo = p.root().join(TASK_DIR).join("evidencias/tela.png");
    fs::write(photo, "depois").unwrap();
    accepted(&p, "EV-02", "1:ok");
    close(&p);
    has(&sources(&p), "passou; anexos: tela.png");
    has(&evidence_doc(&p), AFTER_64);
}

#[test]
fn ct18_missing_automatic_evidence_is_still_refused() {
    let p = finished(&[PLAIN]);
    accepted(&p, "EV-02", "1:ok");
    close(&p);
    let log = p.root().join(TASK_DIR).join("evidencias/saida.txt");
    fs::remove_file(log).unwrap();
    let problem = refused_build(&p);
    let line = problem.lines().find(|line| line.contains("saida.txt"));
    has(line.unwrap_or_default(), "evidência ausente:");
}
