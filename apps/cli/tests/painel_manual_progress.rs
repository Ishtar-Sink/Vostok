//! Andamento do caso manual salvo pelo painel e o bloqueio (SPEC-135, RF-09, RF-10, CB-05, CB-06).
#![cfg(all(feature = "painel", painel_bundle))]

mod common;

use common::cancel_fixture::snapshot;
use common::manual_fixture::{
    attach, broken, case, decide, has, replace, round, row, running, shown, state, status, SCRIPT,
};
use common::painel_http::{answered, body_text, post, route, CasePanel, Raw};
use common::Project;
use serde_json::{json, Value};
use vostok::commands::manual_progress::{Origin, Progress};

const REJECT: [&str; 6] = [
    "--rejected",
    "EV-02",
    "--motivo",
    "conectou",
    "--marcas",
    "1:falhou",
];

fn project() -> Project {
    running("[manual]", &[SCRIPT])
}

fn save(panel: &CasePanel, marks: Value, notes: Value) -> Value {
    let body = json!({"marcas": marks, "notas": notes}).to_string();
    panel.posted("andamento", &body)
}

fn on_disk(p: &Project) -> Progress {
    case(p, "protecao.png").load().unwrap().progress
}

/// Pedido recusado sem mudar nenhum arquivo do trabalho.
#[track_caller]
fn refuses(p: &Project, status: u16, text: &str, send: impl FnOnce() -> Raw) {
    let before = snapshot(p);
    let raw = send();
    answered(status, text, &raw);
    assert!(snapshot(p) == before, "mudou arquivos: {}", body_text(&raw));
}

#[test]
fn rf10_progress_survives_a_new_panel() {
    let p = project();
    let before = status(&p);
    let marks = json!({"1": "ok", "A1": "ok", "A2": "falhou", "B1": "bloqueado"});
    let notes = json!({"B1": " sem o\nsegundo aparelho "});
    save(&CasePanel::open(&p), marks.clone(), notes);
    let now = CasePanel::open(&p).state();
    assert_eq!(now["marcas"], marks);
    assert_eq!(now["notas"], json!({"B1": "sem o segundo aparelho"}));
    let progress = on_disk(&p);
    assert_eq!(progress.before.marks.cell(), "A1:ok A2:falhou");
    assert_eq!(progress.marks.cell(), "1:ok B1:bloqueado");
    assert_eq!(row(&p, "EV-02"), "");
    assert_eq!(status(&p), before);
}

#[test]
fn cb06_last_write_wins_between_two_tabs() {
    let p = project();
    let (one, other) = (CasePanel::open(&p), CasePanel::open(&p));
    save(&one, json!({"1": "ok"}), json!({"1": "abriu"}));
    save(&other, json!({"B1": "ok"}), json!({}));
    let now = one.state();
    assert_eq!(now["marcas"], json!({"B1": "ok"}));
    assert_eq!(now["notas"], json!({}));
}

#[test]
fn rf10_blank_note_is_dropped() {
    let p = project();
    let panel = CasePanel::open(&p);
    save(&panel, json!({}), json!({"B1": "abriu"}));
    assert_eq!(panel.state()["notas"], json!({"B1": "abriu"}));
    save(&panel, json!({}), json!({"B1": "  "}));
    assert_eq!(panel.state()["notas"], json!({}));
}

#[test]
fn rf10_before_marks_are_not_lost() {
    let p = project();
    shown(&p, &["EV-02", "--no-before", "sem aparelho"]);
    let panel = CasePanel::open(&p);
    let reply = save(&panel, json!({"A1": "ok"}), json!({}));
    assert_eq!(reply["motivo_sem_antes"], "sem aparelho");
    let both = json!({"A1": "ok", "A2": "ok"});
    let reply = save(&panel, both, json!({}));
    assert_eq!(reply["motivo_sem_antes"], "");
    let reply = save(&panel, json!({"1": "ok"}), json!({}));
    assert_eq!(reply["marcas"], json!({"1": "ok", "A1": "ok", "A2": "ok"}));
    let blocked = json!({"A1": "bloqueado", "A2": "ok"});
    let reply = save(&panel, blocked.clone(), json!({}));
    assert_eq!(reply["marcas"], blocked);
    let progress = on_disk(&p);
    assert_eq!(progress.before.marks.cell(), "A2:ok");
    assert_eq!(progress.marks.cell(), "A1:bloqueado");
}

#[test]
fn rf10_invalid_progress_is_refused() {
    let p = project();
    let panel = CasePanel::open(&p);
    save(&panel, json!({"1": "ok"}), json!({"1": "abriu"}));
    let long = json!({"marcas": {}, "notas": {"1": "a".repeat(17 * 1024)}}).to_string();
    for body in [
        "marcas",
        r#"{"notas":{}}"#,
        r#"{"marcas":{}}"#,
        r#"{"marcas":[],"notas":{}}"#,
        r#"{"marcas":{},"notas":[]}"#,
        r#"{"marcas":{},"notas":{"1":2}}"#,
        r#"{"marcas":{"1":"talvez"},"notas":{}}"#,
        r#"{"marcas":{"9":"ok"},"notas":{}}"#,
        r#"{"marcas":{},"notas":{"9":"nota"}}"#,
        r#"{"marcas":{},"notas":{"x":"nota"}}"#,
        r#"{"marcas":{},"notas":{"01":"nota"}}"#,
        long.as_str(),
    ] {
        refuses(&p, 400, "nada foi", || panel.post("andamento", body));
    }
}

#[test]
fn cb05_new_script_drops_the_marks_with_a_notice() {
    let p = project();
    let panel = CasePanel::open(&p);
    save(&panel, json!({"1": "ok"}), json!({"1": "abriu"}));
    replace(&p, "Tentar conectar", "Conectar pelo cabo");
    let now = panel.state();
    has(now["avisos"][0].as_str().unwrap(), "o roteiro mudou");
    assert_eq!(now["marcas"], json!({}));
    let first = save(&panel, json!({"B1": "ok"}), json!({}));
    has(first["avisos"][0].as_str().unwrap(), "o roteiro mudou");
    let second = save(&panel, json!({"B1": "ok"}), json!({}));
    assert_eq!(second["avisos"], json!([]));
}

#[test]
fn rf10_progress_after_a_new_script_keeps_the_old_round() {
    let p = project();
    let panel = CasePanel::open(&p);
    save(&panel, json!({}), json!({"1": "a tela piscou"}));
    decide(&p, &REJECT);
    replace(&p, "Tentar conectar", "Conectar pelo cabo");
    let reply = save(&panel, json!({"1": "ok"}), json!({}));
    has(reply["avisos"][0].as_str().unwrap(), "guardado na rodada 1");
    has(&round(&p, "protecao.png", 1), "a tela piscou");
    assert_eq!(reply["sha256"], panel.state()["sha256"]);
}

#[test]
fn rf10_unreadable_progress_is_an_error() {
    let p = project();
    broken(&p, "protecao.png");
    let panel = CasePanel::open(&p);
    refuses(&p, 500, "ilegível", || panel.get());
    refuses(&p, 500, "ilegível", || {
        panel.post("andamento", r#"{"marcas":{"1":"ok"},"notas":{}}"#)
    });
}

#[test]
fn rf09_block_is_recorded_from_the_panel() {
    let p = project();
    let panel = CasePanel::open(&p);
    let body = json!({
        "sha256": panel.state()["sha256"],
        "texto": "sem o aparelho",
        "marcas": {"1": "bloqueado"},
    });
    let reply = panel.posted("bloquear", &body.to_string());
    assert_eq!(reply["status"], "a conferir");
    assert_eq!(reply["reason"], "Item 1 bloqueado: sem o aparelho");
    assert_eq!(state(&p, "EV-02"), "bloqueada");
    has(&row(&p, "EV-02"), "| painel |");
}

#[test]
fn rf09_invalid_block_is_refused() {
    let p = project();
    let panel = CasePanel::open(&p);
    refuses(&p, 400, "", || panel.post("bloquear", "{}"));
    let failed = r#"{"texto":"sem o aparelho","marcas":{"1":"falhou"}}"#;
    refuses(&p, 400, "", || panel.post("bloquear", failed));
    let stale = json!({"texto": "sem o aparelho", "sha256": "0".repeat(64)}).to_string();
    refuses(&p, 409, "", || panel.post("bloquear", &stale));
    let automatic = route("bloquear").replace("EV-02", "EV-01");
    let body = r#"{"texto":"sem o aparelho"}"#;
    refuses(&p, 409, "", || {
        post(panel.painel.address, &automatic, &panel.headers, body)
    });
}

#[test]
fn rf09_block_after_a_new_script_keeps_the_hash_of_the_screen() {
    let p = project();
    attach(&case(&p, "protecao.png"), "foto.png", b"um", Origin::User);
    decide(&p, &REJECT);
    replace(&p, "Tentar conectar", "Conectar pelo cabo");
    let panel = CasePanel::open(&p);
    let body = json!({"sha256": panel.state()["sha256"], "texto": "sem o aparelho"});
    panel.posted("bloquear", &body.to_string());
    assert_eq!(state(&p, "EV-02"), "bloqueada");
    assert_eq!(round(&p, "protecao.png", 1), "");
}

#[test]
fn rf09_every_decision_returns_the_hash() {
    let p = project();
    let panel = CasePanel::open(&p);
    let mut hash = panel.state()["sha256"].clone();
    for action in ["bloquear", "retirar", "aceitar", "retirar", "recusar"] {
        let mut body = json!({"sha256": hash, "texto": "nas palavras do usuário"});
        if action == "aceitar" {
            body["marcas"] = json!({"1": "ok", "B1": "ok"});
        }
        hash = panel.posted(action, &body.to_string())["sha256"].clone();
        assert_eq!(hash, panel.state()["sha256"], "{action}");
    }
}
