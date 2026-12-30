//! Estados dos casos manuais, fila de conferência e linha de contagem vistos pelo painel
//! (SPEC-135, RF-09, RF-10, RF-13, CT-13).
#![cfg(all(feature = "painel", painel_bundle))]

mod common;

use common::detail_fixture::write_file;
use common::manual_fixture::{ahead, decide, running, shown, state, PLAIN, SCRIPT};
use common::painel_http::{answered, get_raw, json_of, CasePanel};
use common::Project;
use serde_json::{json, Value};

const TASK: &str = "/api/tarefas/SPEC-001/TASK-01";
const QUEUE: &str = "/api/conferencia";
/// A fila só percorre as tarefas das specs que existem.
const SPEC_FILE: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";
const SPEC_TEXT: &str =
    "---\nid: SPEC-001\ntitle: \"Exemplo\"\ntype: feature\nstatus: planned\n---\n\n# Exemplo\n";
const BLOCK: [&str; 4] = ["--blocked", "EV-02", "--motivo", "sem o aparelho"];

fn get(panel: &CasePanel, target: &str) -> Value {
    let raw = get_raw(panel.painel.address, target, None);
    answered(200, "", &raw);
    json_of(&raw)
}

fn waiting(evidences: &[&str]) -> (Project, CasePanel) {
    let p = running("[manual]", evidences);
    write_file(&p, SPEC_FILE, SPEC_TEXT);
    ahead(&p);
    let panel = CasePanel::open(&p);
    (p, panel)
}

/// Estado da evidência `name` no detalhe da tarefa.
fn status_of(panel: &CasePanel, name: &str) -> String {
    let task = get(panel, TASK);
    let reviews = task["reviews"].as_array().unwrap();
    let found = reviews.iter().find(|review| review["name"] == name);
    found.unwrap()["status"].as_str().unwrap().to_string()
}

fn queued(panel: &CasePanel) -> Vec<String> {
    let queue = get(panel, QUEUE);
    let tasks = queue["tasks"].as_array().unwrap();
    let evidences = tasks.iter().flat_map(|task| {
        let list = task["evidences"].as_array().unwrap();
        list.iter().map(|item| item["id"].as_str().unwrap())
    });
    evidences.map(str::to_string).collect()
}

fn count(panel: &CasePanel, key: &str) -> Value {
    get(panel, TASK)["evidence_counts"][key].clone()
}

#[test]
fn ct13_summary_matches_the_manual_command() {
    let named = |name: &str| PLAIN.replace("tela.png", name);
    let (passed, failed, blocked) = (named("a.png"), named("b.png"), named("c.png"));
    let evidences = [SCRIPT, &passed, &failed, &blocked];
    let (p, panel) = waiting(&evidences);
    decide(&p, &["--reviewed", "EV-03", "--marcas", "1:ok"]);
    let because = |action, id, marks| [action, id, "--motivo", "visto", "--marcas", marks];
    decide(&p, &because("--rejected", "EV-04", "1:falhou"));
    decide(&p, &because("--blocked", "EV-05", "1:bloqueado"));

    let printed = shown(&p, &[]);
    let line = printed.lines().last().unwrap();
    assert_eq!(line, "Casos: 1 passou, 1 falhou, 1 bloqueado, 1 falta");
    assert_eq!(get(&panel, TASK)["manual_cases"], line);
}

#[test]
fn ct13_task_without_manual_case_has_no_summary() {
    let (_p, panel) = waiting(&[]);
    let task = get(&panel, TASK);
    assert!(task["evidence_counts"].is_object());
    assert_eq!(task.get("manual_cases"), Some(&Value::Null));
}

#[test]
fn rf09_blocked_case_has_its_own_state_and_count() {
    let (p, panel) = waiting(&[SCRIPT]);
    assert_eq!(count(&panel, "bloqueadas"), 0);
    decide(&p, &BLOCK);
    assert_eq!(status_of(&panel, "protecao.png"), "bloqueada");
    assert_eq!(count(&panel, "bloqueadas"), 1);
    assert_eq!(count(&panel, "a_conferir"), 0);
}

#[test]
fn rf09_blocked_case_leaves_the_queue_and_comes_back() {
    let (p, panel) = waiting(&[SCRIPT]);
    assert_eq!(queued(&panel), ["EV-02"]);
    decide(&p, &BLOCK);
    assert!(queued(&panel).is_empty());
    decide(&p, &["--undo", "EV-02", "--motivo", "o aparelho chegou"]);
    assert_eq!(queued(&panel), ["EV-02"]);
}

#[test]
fn rf10_case_without_result_enters_the_queue() {
    let (_p, panel) = waiting(&[SCRIPT]);
    assert_eq!(status_of(&panel, "protecao.png"), "falta testar");
    assert_eq!(count(&panel, "a_conferir"), 1);
    assert_eq!(queued(&panel), ["EV-02"]);
}

#[test]
fn rf10_case_without_attachment_is_accepted_with_all_marks() {
    let (p, panel) = waiting(&[SCRIPT]);
    assert_eq!(status_of(&panel, "protecao.png"), "falta testar");
    let body = json!({
        "sha256": panel.state()["sha256"],
        "texto": "",
        "marcas": {"1": "ok", "B1": "ok"},
    });
    let reply = panel.posted("aceitar", &body.to_string());
    assert_eq!(reply["status"], "conferida");
    assert_eq!(state(&p, "EV-02"), "conferida");
}
