//! Anexo e resultado de antes gravados pelo `vostok task manual` (SPEC-135, RF-05, CT-05, CT-08).

mod common;
mod quick_fixture;

use std::fs;

use common::closing::{approve, state, SPEC};
use common::detail_fixture::{run, set_config, set_status, task_file};
use common::manual_fixture::{
    case, decide, file, has, lacks, refused, running, shown, written, PLAIN, SCRIPT, TASK,
};
use common::Project;
use quick_fixture::{quick_project, read_quick, write_quick};
use vostok::commands::evidence_marks::Marks;
use vostok::commands::manual_progress::{Origin, Progress};

const NOT_MANUAL: &str = "não é um caso de teste manual";
const MB: usize = 1_048_576;

fn progress(p: &Project) -> Progress {
    case(p, "protecao.png").load().unwrap().progress
}

fn reviews(p: &Project) -> String {
    task_file(p, TASK, "conferencias.md")
}

#[test]
fn ct05_task_without_comparison_starts_and_asks_only_the_after() {
    let p = written("[manual]", &[SCRIPT]);
    approve(&p, TASK);
    let reason = "  o aparelho\nsó chegou agora ";
    shown(&p, &["EV-02", "--no-before", reason]);
    let (ok, stdout, stderr) = run(&p, &["task", "start", SPEC, TASK]);
    assert!(ok, "{stdout}{stderr}");
    has(&state(&p, TASK), "status: in_progress");
    let text = shown(&p, &[]);
    has(
        &text,
        "Antes: sem comparação possível: o aparelho só chegou agora\n",
    );
    has(&text, "1. A ferramenta não se conecta. [sem marca]");
    assert!(!text.lines().any(|line| line.starts_with("A1.")), "{text}");
}

#[test]
fn ct05_reason_and_before_list_are_required() {
    let p = running("[manual]", &[SCRIPT, PLAIN]);
    let png = file(&p, "foto.png", b"foto");
    let png = png.to_str().unwrap();
    refused(
        &p,
        &["EV-02", "--no-before", "  "],
        1,
        "exige o motivo do usuário",
    );
    for args in [
        &["EV-03", "--no-before", "x"][..],
        &["EV-03", "--before", "A1:ok"],
        &["EV-03", "--attach", png, "--stage", "before"],
    ] {
        refused(&p, args, 1, "não tem 'Antes:'");
    }
}

#[test]
fn ct05_the_last_answer_replaces_the_other() {
    let p = running("[manual]", &[SCRIPT]);
    shown(&p, &["EV-02", "--no-before", "sem aparelho"]);
    shown(&p, &["EV-02", "--before", "A1:falhou,A2:ok"]);
    let before = progress(&p).before;
    assert_eq!(before.marks.cell(), "A1:falhou A2:ok");
    assert_eq!(before.missing_reason, "");
    let text = shown(&p, &[]);
    has(
        &text,
        "Antes:\nA1. A ferramenta se conecta. [falhou]\nA2. O aplicativo abre. [ok]",
    );
    shown(&p, &["EV-02", "--no-before", "sem aparelho"]);
    let before = progress(&p).before;
    assert_eq!(before.marks, Marks::default());
    assert_eq!(before.missing_reason, "sem aparelho");
}

#[test]
fn broken_before_result_is_refused() {
    let p = running("[manual]", &[SCRIPT]);
    for (marks, message) in [
        ("1:ok", "só os itens do 'Antes:'"),
        ("A3:ok", "itens de A1 a A2"),
        ("A1:ok", "sem marca: A2"),
        ("A1:bloqueado,A2:ok", "--no-before"),
        ("A1", "fora do formato"),
    ] {
        refused(&p, &["EV-02", "--before", marks], 1, message);
    }
}

#[test]
fn ct08_agent_attachment_leaves_the_one_of_the_user() {
    let p = running("[manual]", &[SCRIPT]);
    let mine = file(&p, "usuario/foto.png", b"minha");
    let other = file(&p, "agente/foto.png", b"do agente");
    shown(&p, &["EV-02", "--attach", mine.to_str().unwrap()]);
    let agent = ["EV-02", "--attach", other.to_str().unwrap(), "--from-agent"];
    let text = shown(&p, &agent);
    has(&text, "depois/02-foto.png gravado, com a origem agente");
    let attachments = progress(&p).attachments;
    let found: Vec<(&str, Origin)> = attachments
        .iter()
        .map(|item| (item.file.as_str(), item.origin))
        .collect();
    let expected = [
        ("01-foto.png", Origin::User),
        ("02-foto.png", Origin::Agent),
    ];
    assert_eq!(found, expected);
    let folder = case(&p, "protecao.png").folder().join("depois");
    assert_eq!(fs::read(folder.join("01-foto.png")).unwrap(), b"minha");
    assert_eq!(fs::read(folder.join("02-foto.png")).unwrap(), b"do agente");
    refused(
        &p,
        &["EV-02", "--from-agent", "--remove", "01-foto.png"],
        2,
        "--remove",
    );
    let text = shown(&p, &[]);
    has(&text, "- depois/01-foto.png (usuario)\n");
    has(&text, "- depois/02-foto.png (agente)\n");
}

#[test]
fn attachment_goes_to_the_given_stage() {
    let p = running("[manual]", &[SCRIPT]);
    let png = file(&p, "foto.png", b"foto");
    let attach = ["EV-02", "--attach", png.to_str().unwrap()];
    shown(&p, &[&attach[..], &["--stage", "before"]].concat());
    shown(&p, &attach);
    let folder = case(&p, "protecao.png").folder();
    assert!(folder.join("antes/01-foto.png").is_file());
    assert!(folder.join("depois/01-foto.png").is_file());
    let wrong = [&attach[..], &["--stage", "meio"]].concat();
    refused(&p, &wrong, 2, "use before ou after");
}

#[test]
fn invalid_attachment_writes_nothing() {
    let p = running("[manual]", &[SCRIPT]);
    set_config(&p, "evidence_attachment_max_mb", "1");
    let folder = p.root().join("anexar");
    let page = file(&p, "pagina.html", b"<p>");
    let big = file(&p, "grande.log", &vec![b'x'; MB + 1]);
    for (path, message) in [
        (folder.join("nada.png"), "anexo não encontrado"),
        (folder, "anexo não encontrado"),
        (page, "tipo de anexo não aceito"),
        (big, "passa do limite de 1 MB"),
    ] {
        let args = ["EV-02", "--attach", path.to_str().unwrap()];
        refused(&p, &args, 1, message);
    }
}

#[test]
fn decided_case_takes_no_attachment() {
    let accept = ["--reviewed", "EV-02", "--marcas", "1:ok,B1:ok"];
    let reject = ["--rejected", "EV-02", "--motivo", "conectou"];
    for decision in [accept, reject] {
        let p = running("[manual]", &[SCRIPT]);
        let png = file(&p, "foto.png", b"foto");
        let attach = ["EV-02", "--attach", png.to_str().unwrap()];
        decide(&p, &decision);
        let before = reviews(&p);
        refused(&p, &attach, 1, "--undo EV-02");
        assert_eq!(reviews(&p), before);
        decide(&p, &["--undo", "EV-02", "--motivo", "x"]);
        shown(&p, &attach);
        assert_eq!(progress(&p).attachments.len(), 1);
    }
}

#[test]
fn closed_task_is_only_read() {
    let p = running("[manual]", &[SCRIPT]);
    let png = file(&p, "foto.png", b"foto");
    set_status(&p, TASK, "done");
    for args in [
        &["EV-02", "--before", "A1:ok,A2:ok"][..],
        &["EV-02", "--no-before", "x"],
        &["EV-02", "--attach", png.to_str().unwrap()],
    ] {
        refused(&p, args, 1, "status 'done'");
    }
    has(&shown(&p, &[]), "2. Tentar conectar a ferramenta.");
}

#[test]
fn options_need_the_case_and_exclude_each_other() {
    let p = running("[manual]", &[SCRIPT]);
    let png = file(&p, "foto.png", b"foto");
    let png = png.to_str().unwrap();
    for (args, message) in [
        (&["--attach", png][..], "required"),
        (
            &["EV-02", "--before", "A1:ok", "--no-before", "x"],
            "cannot be used with",
        ),
        (&["EV-02", "--stage", "before"], "--attach"),
        (&["EV-02", "--from-agent"], "--attach"),
    ] {
        refused(&p, args, 2, message);
    }
    refused(&p, &["EV-01", "--attach", png], 1, NOT_MANUAL);
}

#[test]
fn quick_task_takes_only_its_id() {
    let p = quick_project("in_progress");
    let text = read_quick(&p, "verificacao.md");
    let (head, _) = text.split_once("### Evidências").unwrap();
    let text = format!("{head}### Evidências\n\n{SCRIPT}\n");
    write_quick(&p, "verificacao.md", &text);
    let reason = ["EV-01", "--no-before", "sem aparelho"];
    let command = ["task", "manual", "QT-001"];
    let (ok, stdout, stderr) = run(&p, &[&command[..], &reason].concat());
    assert!(ok, "{stdout}{stderr}");
    let (ok, stdout, stderr) = run(&p, &command);
    assert!(ok, "{stdout}{stderr}");
    has(&stdout, "### Teste manual: QT-001\n");
    has(&stdout, "sem comparação possível: sem aparelho");
    lacks(&stdout, "falta registrar");
}
