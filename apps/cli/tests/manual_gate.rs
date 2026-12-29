//! O início da tarefa para até haver o resultado de antes de cada caso que compara (SPEC-135, RF-04,
//! CT-04).

mod common;
mod quick_fixture;

use common::cancel_fixture::{set_state, snapshot};
use common::closing::{add, approve, state, PASSING, SPEC};
use common::manual_fixture::{
    broken, has, lacks, replace, shown, written, PLAIN, SCRIPT, TASK, TASK_DIR,
};
use common::Project;
use quick_fixture::{approve_by_hand, exits, quick_project, read_quick, write_quick};
use vostok::commands::manual_progress::DISCARDED;

const STOPPED: &str = r#"### Teste de antes: SPEC-001 TASK-01

Estes casos comparam o antes e o depois. O teste de antes é feito agora, sem a mudança no código.

#### EV-02: A ferramenta não se conecta

O que se espera ver antes da mudança:
A1. A ferramenta se conecta.
A2. O aplicativo abre.

- Ver os passos do teste: `vostok task manual SPEC-001 TASK-01 EV-02`
- Gravar o resultado: `vostok task manual SPEC-001 TASK-01 EV-02 --before "A1:<marca>,A2:<marca>"`
- Se não há como comparar: `vostok task manual SPEC-001 TASK-01 EV-02 --no-before "<motivo do usuário>"`

Marcas: ok se aconteceu, falhou se não aconteceu, na se não se aplica.

Parar: falta o teste de antes de EV-02; a TASK-01 não começou e nada foi alterado
Próximo: pedir ao usuário o teste de antes e, com a resposta dele, gravar cada caso com um dos comandos acima; depois, repetir vostok task start SPEC-001 TASK-01 com as mesmas opções
"#;
const BOTH_OK: [&str; 3] = ["EV-02", "--before", "A1:ok,A2:ok"];
const NOT_STARTED: &str = "a tarefa TASK-01 não pode ser iniciada; nada foi alterado:";

#[track_caller]
fn start(p: &Project, extra: &[&str], code: i32) -> (String, String) {
    exits(
        p,
        &[&["task", "start", SPEC, TASK][..], extra].concat(),
        code,
    )
}

fn has_baseline(p: &Project) -> bool {
    p.root().join(TASK_DIR).join("evidencias/baseline").exists()
}

/// Exige a parada pelo usuário, sem nada mudado, e devolve o que ela imprimiu.
#[track_caller]
fn stopped(p: &Project, extra: &[&str]) -> String {
    let before = snapshot(p);
    let (stdout, stderr) = start(p, extra, 4);
    assert_eq!(stderr, "");
    assert!(snapshot(p) == before, "a parada mudou arquivos");
    has(&state(p, TASK), "status: approved");
    assert!(!has_baseline(p));
    stdout
}

#[track_caller]
fn refused(p: &Project, message: &str) -> String {
    let before = snapshot(p);
    let (stdout, stderr) = start(p, &[], 1);
    assert_eq!(stdout, "");
    has(&stderr, message);
    assert!(snapshot(p) == before, "a recusa mudou arquivos");
    stderr
}

fn named(name: &str) -> String {
    SCRIPT.replace("protecao.png", name)
}

fn approved(kinds: &str, evidences: &[&str]) -> Project {
    let p = written(kinds, evidences);
    approve(&p, TASK);
    p
}

#[test]
fn ct04_start_stops_until_the_before_is_recorded() {
    for (extra, status) in [(&[][..], "in_progress"), (&["--fila"][..], "queued")] {
        let p = approved("[manual]", &[SCRIPT]);
        assert_eq!(stopped(&p, extra), STOPPED);
        shown(&p, &["EV-02", "--before", "A1:ok,A2:falhou"]);
        start(&p, extra, 0);
        assert!(has_baseline(&p));
        has(&state(&p, TASK), &format!("status: {status}"));
        if status == "queued" {
            exits(&p, &["task", "begin", SPEC, TASK], 0);
            has(&state(&p, TASK), "status: in_progress");
        }
    }
}

#[test]
fn ct04_stop_lists_only_the_cases_still_waiting() {
    let p = approved("[manual]", &[SCRIPT, PLAIN, &named("segundo.png")]);
    let text = stopped(&p, &[]);
    let first = text.find("#### EV-02").unwrap();
    assert!(first < text.find("#### EV-04").unwrap(), "{text}");
    has(&text, "falta o teste de antes de EV-02, EV-04;");
    lacks(&text, "EV-03");
    shown(&p, &BOTH_OK);
    let text = stopped(&p, &[]);
    has(&text, "#### EV-04");
    has(&text, "falta o teste de antes de EV-04;");
    lacks(&text, "EV-02");
    shown(&p, &["EV-04", "--no-before", "sem aparelho"]);
    start(&p, &[], 0);
}

#[test]
fn ct04_refused_start_does_not_ask_for_the_test() {
    let p = written("[manual]", &[SCRIPT]);
    refused(&p, "está com status 'pending'");
    let p = written("[manual]", &[SCRIPT]);
    add(&p, "TASK-02", PASSING);
    set_state(&p, TASK, "depends_on", "[TASK-02]");
    approve(&p, TASK);
    refused(&p, "a dependência TASK-02 está com status 'pending'");
}

#[test]
fn ct04_changed_script_asks_for_the_test_again() {
    let p = approved("[manual]", &[SCRIPT]);
    shown(&p, &BOTH_OK);
    replace(&p, "Tentar conectar a ferramenta.", "Conectar pelo cabo.");
    refused(&p, "mudou depois da aprovação");
    approve(&p, TASK);
    let notice = format!("#### EV-02: A ferramenta não se conecta\n\nAviso: {DISCARDED}.\n\nO que");
    has(&stopped(&p, &[]), &notice);
    shown(&p, &BOTH_OK);
    start(&p, &[], 0);
}

#[test]
fn ct04_reason_survives_a_changed_script() {
    let p = approved("[manual]", &[SCRIPT]);
    shown(&p, &["EV-02", "--no-before", "sem aparelho"]);
    replace(&p, "Tentar conectar a ferramenta.", "Conectar pelo cabo.");
    approve(&p, TASK);
    start(&p, &[], 0);
}

#[test]
fn ct04_unreadable_progress_refuses_the_start() {
    let (second, third) = (named("segundo.png"), named("terceiro.png"));
    let p = approved("[manual]", &[SCRIPT, &second, &third]);
    broken(&p, "protecao.png");
    broken(&p, "segundo.png");
    let text = refused(&p, NOT_STARTED);
    has(&text, "EV-02 protecao.png: ");
    has(&text, "EV-03 segundo.png: ");
    assert_eq!(text.matches("andamento.yml ilegível").count(), 2, "{text}");
    lacks(&text, "EV-04");
}

#[test]
fn ct04_unreadable_progress_without_before_does_not_stop() {
    let p = approved("[manual]", &[PLAIN]);
    broken(&p, "tela.png");
    start(&p, &[], 0);
}

#[test]
fn ct04_unreadable_reviews_only_refuse_the_case_with_before() {
    let break_reviews = |p: &Project| {
        let path = p.root().join(TASK_DIR).join("conferencias.md");
        std::fs::write(path, [0xff, 0xfe, b'\n']).unwrap();
    };
    for evidences in [&[][..], &[PLAIN][..]] {
        let p = approved("[manual]", evidences);
        break_reviews(&p);
        start(&p, &[], 0);
    }
    let p = approved("[manual]", &[SCRIPT]);
    break_reviews(&p);
    has(&refused(&p, NOT_STARTED), "conferencias.md");
}

#[test]
fn ct04_stop_does_not_depend_on_the_review_kinds() {
    for kinds in ["[print]", "[]"] {
        has(&stopped(&approved(kinds, &[SCRIPT]), &[]), "#### EV-02");
    }
}

#[test]
fn ct04_quick_task_is_asked_by_its_only_id() {
    let p = quick_project("pending");
    let text = read_quick(&p, "verificacao.md");
    let (head, _) = text.split_once("### Evidências").unwrap();
    let text = format!("{head}### Evidências\n\n{SCRIPT}\n");
    write_quick(&p, "verificacao.md", &text);
    approve_by_hand(&p);
    let begin = ["task", "start", "QT-001"];
    let (stdout, _) = exits(&p, &begin, 4);
    has(&stdout, "### Teste de antes: QT-001\n");
    has(&stdout, "vostok task manual QT-001 EV-01 --before");
    has(&stdout, "a QT-001 não começou");
    has(&stdout, "repetir vostok task start QT-001 com");
    lacks(&stdout, "QT-001 QT-001");
    let reason = ["EV-01", "--no-before", "sem aparelho"];
    exits(
        &p,
        &[&["task", "manual", "QT-001"][..], &reason].concat(),
        0,
    );
    exits(&p, &begin, 0);
}
