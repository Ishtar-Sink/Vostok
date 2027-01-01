//! Aceite e recusa da história pelo painel (SPEC-115, RF-37, CT-24, CB-22 a CB-26 e CB-28).
#![cfg(feature = "painel")]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use common::cancel_fixture::{record, set_state, snapshot};
use common::finalize_light::passes;
use common::story_fixture::{
    accept_story, accepted_story, archive_spec, created_without_stories, decide, ready_story,
    set_statuses, spec_status, story_depends, story_file, story_version, write_story, STORIES_DIR,
};
use common::story_panel::{
    accept_body, action, decided, get, post, refused, reject_body, story, trusted,
};
use common::Project;
use serde_json::{json, Value};
use vostok::painel::server::PostHeaders;

const OLD_VERSION: &str = "000000000000";
const SECOND_STORY: [&str; 2] = ["TASK-03", "TASK-04"];
const REASON: &str = "falta o total";
const RESUME: &str = "continue a condução da SPEC-001";
const ACCEPT_HINT: &str = "corpo inválido; envie {\"versao\": \"...\"}; nada foi gravado";
const REJECT_HINT: &str = "corpo inválido; envie {\"versao\": \"...\", \"motivo\": \"...\", \"tarefas\": [\"TASK-01\"]}; nada foi gravado";
const DATE_SHAPE: &[u8] = b"0000-00-00T00:00:00Z";

fn accept_path() -> String {
    action("STO-01", "aceitar")
}

fn reject_path() -> String {
    action("STO-01", "recusar")
}

fn current(project: &Project) -> String {
    story_version(project, "STO-01")
}

fn is_date(window: &[u8]) -> bool {
    let fits = |(byte, shape): (&u8, &u8)| match shape {
        b'0' => byte.is_ascii_digit(),
        _ => byte == shape,
    };
    window.iter().zip(DATE_SHAPE).all(fits)
}

/// O texto com as datas trocadas por um texto fixo.
fn undated(content: &[u8]) -> String {
    let mut text = String::from_utf8_lossy(content).into_owned();
    let size = DATE_SHAPE.len();
    while let Some(at) = text.as_bytes().windows(size).position(is_date) {
        text.replace_range(at..at + size, "DATA");
    }
    text
}

fn files(project: &Project) -> BTreeMap<PathBuf, String> {
    let files = snapshot(project).into_iter();
    files
        .map(|(path, content)| (path, undated(&content)))
        .collect()
}

/// Volta os arquivos ao que eram, sem o que foi criado depois.
fn restore(project: &Project, before: &[(PathBuf, Vec<u8>)]) {
    for (path, _) in snapshot(project) {
        if !before.iter().any(|(known, _)| *known == path) {
            fs::remove_file(path).unwrap();
        }
    }
    for (path, content) in before {
        fs::write(path, content).unwrap();
    }
}

/// Os arquivos depois do comando do chat e, na mesma cena, depois do pedido ao painel.
fn both_ways(
    project: &Project,
    args: &[&str],
    (path, body): (&str, &str),
) -> [BTreeMap<PathBuf, String>; 2] {
    let before = snapshot(project);
    passes(project, args);
    let by_chat = files(project);
    restore(project, &before);
    decided(project, path, body);
    let by_panel = files(project);
    [by_chat, by_panel]
}

/// O arquivo da `STO-01` no conjunto, tirado dele.
fn take_story(files: &mut BTreeMap<PathBuf, String>, project: &Project) -> String {
    let path = project.root().join(STORIES_DIR).join("STO-01.yml");
    files.remove(&path).expect("o arquivo da história")
}

/// A resposta sem os campos que só a gravação traz.
fn without_extras(reply: &Value) -> Value {
    let mut item = reply.clone();
    let fields = item.as_object_mut().unwrap();
    for key in ["spec_status", "released", "reopened"] {
        assert!(fields.remove(key).is_some(), "falta {key}");
    }
    item
}

#[test]
fn ct24_accept_is_the_same_as_the_command() {
    let project = ready_story();
    let version = current(&project);
    let args = [
        "story",
        "accept",
        "SPEC-001",
        "STO-01",
        "--version",
        &version,
        "--pedido",
        "ok",
    ];
    let sent = (accept_path(), accept_body(&version));
    let [mut by_chat, mut by_panel] = both_ways(&project, &args, (&sent.0, &sent.1));
    let chat = take_story(&mut by_chat, &project);
    let panel = take_story(&mut by_panel, &project);
    assert!(chat.contains("origin: chat") && chat.contains("words: \"ok\""));
    let expected = chat
        .replace("origin: chat", "origin: painel")
        .replace("words: \"ok\"", "words: \"\"");
    assert_eq!(panel, expected);
    assert_eq!(by_panel, by_chat);
}

#[test]
fn ct24_reject_is_the_same_as_the_command() {
    let project = ready_story();
    let version = current(&project);
    let args = [
        "story", "reject", "SPEC-001", "STO-01", "--reason", REASON, "--tasks", "TASK-02",
    ];
    let sent = (reject_path(), reject_body(&version, REASON, &["TASK-02"]));
    let [mut by_chat, mut by_panel] = both_ways(&project, &args, (&sent.0, &sent.1));
    let chat = take_story(&mut by_chat, &project);
    let panel = take_story(&mut by_panel, &project);
    assert!(chat.contains("origin: chat"));
    assert_eq!(panel, chat.replace("origin: chat", "origin: painel"));
    assert_eq!(by_panel, by_chat);
    let record = record(&project, "TASK-02");
    assert!(
        record.contains("STO-01 recusada: falta o total"),
        "{record}"
    );
}

#[test]
fn ct24_accept_answers_with_the_updated_story() {
    let project = ready_story();
    story_depends(&project, "STO-02", "STO-01");
    let reply = decided(&project, &accept_path(), &accept_body(&current(&project)));
    assert_eq!(reply["state"], "accepted");
    assert_eq!(reply["spec_status"], "planned");
    assert_eq!(reply["released"], json!(["STO-02"]));
    assert_eq!(reply["reopened"], json!([]));
    assert_eq!(reply["resume_phrase"], RESUME);
    assert_eq!(reply["decisions"].as_array().map(Vec::len), Some(1));
    assert_eq!(reply["decisions"][0]["origin"], "painel");
    assert_eq!(without_extras(&reply), story(&project, "STO-01"));
    assert_eq!(story(&project, "STO-02")["current"], true);
}

#[test]
fn ct24_reject_answers_with_the_reopened_tasks() {
    let project = ready_story();
    let body = reject_body(&current(&project), REASON, &["TASK-02"]);
    let reply = decided(&project, &reject_path(), &body);
    assert_eq!(reply["state"], "rejected");
    assert_eq!((&reply["done"], &reply["total"]), (&json!(1), &json!(2)));
    assert_eq!(reply["current"], true);
    assert_eq!(reply["reopened"], json!(["TASK-02"]));
    assert_eq!(reply["released"], json!([]));
    assert_eq!(reply["spec_status"], "planned");
    let last = reply["decisions"].as_array().unwrap().last().unwrap();
    assert_eq!(last["words"], REASON);
    assert_eq!(last["tasks"], json!(["TASK-02"]));
    assert_eq!(without_extras(&reply), story(&project, "STO-01"));
}

#[test]
fn ct24_accepted_story_is_not_recorded_again() {
    let project = accepted_story();
    let before = snapshot(&project);
    let reply = decided(&project, &accept_path(), &accept_body(OLD_VERSION));
    assert_eq!(reply["state"], "accepted");
    assert_eq!(reply["released"], json!([]));
    assert_eq!(reply["decisions"].as_array().map(Vec::len), Some(1));
    assert_eq!(reply["decisions"][0]["origin"], "chat");
    assert!(snapshot(&project) == before);
}

#[test]
fn cb22_repeated_accept_completes_the_mark() {
    let project = ready_story();
    set_statuses(&project, &SECOND_STORY, "done");
    decide(&project, "STO-01", "accepted");
    decide(&project, "STO-02", "accepted");
    spec_status(&project, "planned");
    let stories = || ["STO-01", "STO-02"].map(|id| story_file(&project, id));
    let before = stories();
    let reply = decided(&project, &accept_path(), &accept_body(OLD_VERSION));
    assert_eq!(reply["spec_status"], "implemented");
    assert_eq!(stories(), before);
}

#[cfg(unix)]
fn set_mode(project: &Project, path: &str, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let file = project.root().join(path);
    fs::set_permissions(file, fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(unix)]
#[test]
fn cb22_failed_mark_can_be_repeated() {
    const SPEC: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";
    let project = ready_story();
    set_statuses(&project, &SECOND_STORY, "done");
    decide(&project, "STO-02", "accepted");
    let body = accept_body(&current(&project));
    set_mode(&project, SPEC, 0o444);
    let (status, text) = post(&project, &accept_path(), &trusted(), &body);
    assert_eq!(status, 500, "{text}");
    let message = "aceite de SPEC-001/STO-01 gravado, mas a spec não foi marcada: ";
    assert!(text.contains(message), "{text}");
    set_mode(&project, SPEC, 0o644);
    let reply = decided(&project, &accept_path(), &body);
    assert_eq!(reply["spec_status"], "implemented");
    let file = story_file(&project, "STO-01");
    assert_eq!(file.matches("result: accepted").count(), 1, "{file}");
}

#[test]
fn ct24_invalid_body_is_refused() {
    let project = ready_story();
    for body in ["x", "[]", "{}", r#"{"versao":1}"#, r#"{"versao":" "}"#] {
        refused(&project, &accept_path(), body, (400, ACCEPT_HINT));
    }
    let version = current(&project);
    let bodies = [
        json!({ "motivo": "m", "tarefas": ["TASK-02"] }),
        json!({ "versao": version, "motivo": 1, "tarefas": ["TASK-02"] }),
        json!({ "versao": version, "motivo": "m", "tarefas": "TASK-02" }),
        json!({ "versao": version, "motivo": "m", "tarefas": [1] }),
    ];
    for body in bodies {
        let body = body.to_string();
        refused(&project, &reject_path(), &body, (400, REJECT_HINT));
    }
}

#[test]
fn cb25_reject_needs_reason_and_own_tasks() {
    let project = ready_story();
    let version = current(&project);
    let no_reason = "a recusa precisa do motivo";
    let no_tasks = "a recusa precisa das tarefas a reabrir";
    let other_story = "a recusa da STO-01 não pode reabrir: TASK-03 (de STO-02)";
    let cases = [
        (reject_body(&version, " ", &["TASK-02"]), no_reason),
        (
            json!({ "versao": version, "tarefas": ["TASK-02"] }).to_string(),
            no_reason,
        ),
        (reject_body(&version, REASON, &[]), no_tasks),
        (
            json!({ "versao": version, "motivo": REASON }).to_string(),
            no_tasks,
        ),
        (reject_body(&version, REASON, &["TASK-03"]), other_story),
    ];
    for (body, message) in cases {
        refused(&project, &reject_path(), &body, (400, message));
    }
}

#[test]
fn ct24_untrusted_request_is_refused() {
    let project = ready_story();
    let version = current(&project);
    let bodies = [
        (accept_path(), accept_body(&version)),
        (reject_path(), reject_body(&version, REASON, &["TASK-02"])),
    ];
    let without_token = || PostHeaders {
        token: None,
        ..trusted()
    };
    let other_host = || PostHeaders {
        host: Some("outro:4177".to_string()),
        ..trusted()
    };
    let other_origin = || PostHeaders {
        origin: Some("http://outro:4177".to_string()),
        ..trusted()
    };
    let before = snapshot(&project);
    for (path, body) in bodies {
        for headers in [without_token(), other_host(), other_origin()] {
            let (status, text) = post(&project, &path, &headers, &body);
            assert_eq!(status, 403);
            assert_eq!(text, "token ou origem recusados; nada foi gravado");
        }
    }
    assert!(snapshot(&project) == before);
}

#[test]
fn ct24_unknown_story_is_not_found() {
    let project = ready_story();
    let body = accept_body(OLD_VERSION);
    let missing = (404, "história STO-09 não encontrada em SPEC-001");
    refused(&project, &action("STO-09", "aceitar"), &body, missing);
    let other_spec = "/api/specs/SPEC-009/historias/STO-01/aceitar";
    let missing = (404, "spec SPEC-009 não encontrada");
    refused(&project, other_spec, &body, missing);
    let unsafe_id = action("STO.01", "aceitar");
    refused(&project, &unsafe_id, &body, (404, "nao encontrado"));
    let project = created_without_stories();
    let missing = (404, "a spec SPEC-001 não tem histórias");
    refused(&project, &accept_path(), &body, missing);
}

#[test]
fn ct24_other_method_or_action_is_refused() {
    const REFUSAL: &str = "método não permitido";
    let project = ready_story();
    let before = snapshot(&project);
    for path in [accept_path(), reject_path()] {
        assert_eq!(get(&project, &path), (405, REFUSAL.to_string()));
    }
    assert!(snapshot(&project) == before);
    let body = accept_body(&current(&project));
    refused(&project, &action("STO-01", "apagar"), &body, (405, REFUSAL));
}

#[test]
fn cb23_old_version_is_refused() {
    let project = ready_story();
    let old = (
        409,
        "a versão 000000000000 não é a atual da SPEC-001/STO-01",
    );
    refused(&project, &accept_path(), &accept_body(OLD_VERSION), old);
    let body = reject_body(OLD_VERSION, REASON, &["TASK-02"]);
    refused(&project, &reject_path(), &body, old);
}

#[test]
fn cb26_decision_from_the_chat_wins() {
    let project = ready_story();
    let body = reject_body(&current(&project), REASON, &["TASK-02"]);
    let (code, _, stderr) = accept_story(&project, "STO-01");
    assert_eq!(code, 0, "{stderr}");
    let message = "a SPEC-001/STO-01 já foi aceita; para recusá-la, peça no chat";
    refused(&project, &reject_path(), &body, (409, message));
}

#[test]
fn cb24_story_that_cannot_be_decided_is_a_conflict() {
    let body = accept_body(OLD_VERSION);
    let project = ready_story();
    set_state(&project, "TASK-02", "status", "in_progress");
    for message in [
        "ainda não pode ser aceita",
        "- TASK-02 (in_progress): tarefa aberta",
    ] {
        refused(&project, &accept_path(), &body, (409, message));
    }
    let project = ready_story();
    archive_spec(&project);
    let message = "a SPEC-001 está arquivada; a história só pode ser lida";
    refused(&project, &accept_path(), &body, (409, message));
}

#[cfg(unix)]
#[test]
fn cb28_failed_write_changes_nothing() {
    let project = ready_story();
    let version = current(&project);
    let accept = accept_body(&version);
    let file = format!("{STORIES_DIR}/STO-01.yml");
    set_mode(&project, &file, 0o444);
    let message = (500, "não foi possível gravar");
    refused(&project, &accept_path(), &accept, message);
    set_mode(&project, &file, 0o644);

    let blocked = project.root().join(format!("{file}.aval.tmp"));
    fs::create_dir(&blocked).unwrap();
    let reject = reject_body(&version, REASON, &["TASK-02"]);
    refused(&project, &reject_path(), &reject, (500, "nada foi gravado"));
    fs::remove_dir(&blocked).unwrap();

    write_story(&project, "STO-02", "x");
    let message = (500, "arquivo de história ilegível: ");
    refused(&project, &accept_path(), &accept, message);
}
