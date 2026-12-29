//! A recusa parada depois de cada arquivo fica gravada, na lista, e se completa ao ser repetida
//! (SPEC-134, RF-07 a RF-09).
#![cfg(feature = "painel")]

mod aval;
mod common;
mod oracle_fixture;
mod reopen_fixture;

use std::fs;

use aval::snapshot;
use common::painel_http::{get_raw, start};
use common::Project;
use oracle_fixture::*;
use reopen_fixture::*;
use serde_json::Value;

const EMPTY: &str = "Nenhum print para olhar depois.";
const TASKS_CONFIG: &str = "vostok/config/tasks.yml";

/// Os arquivos que a reabertura grava, na ordem de gravação.
fn order(dir: &str, spec: Option<&str>) -> Vec<String> {
    let mut paths = vec![format!("{dir}/conferencias.md")];
    paths.extend(spec.map(str::to_string));
    paths.extend(["README.md", "registro.md", "estado.yml"].map(|name| format!("{dir}/{name}")));
    paths
}

/// A TASK-01 concluída, com o aval da spec terminado por ter chegado ao destino.
fn ended() -> Project {
    let project = finished(&approved_print(), "implemented");
    replace_in(
        &project,
        SPEC_FILE,
        "revogado: null",
        "revogado: 2026-01-01T00:00:00Z",
    );
    replace_in(
        &project,
        SPEC_FILE,
        "revogado_motivo: null",
        "revogado_motivo: \"fim no ate: a SPEC-001 chegou a implemented\"",
    );
    project
}

/// Antes e depois de cada arquivo que uma recusa completa muda.
struct Cut {
    files: Vec<(String, Option<Vec<u8>>, Vec<u8>)>,
}

impl Cut {
    fn of(project: &Project, args: &[&str], order: &[String]) -> Cut {
        let before = snapshot(project);
        expect(project, args, 0);
        let after = snapshot(project);
        let relative = |path: &std::path::Path| {
            let path = path.strip_prefix(project.root()).unwrap_or(path);
            path.to_string_lossy().into_owned()
        };
        for (path, content) in &after {
            if before.get(path) != Some(content) {
                let name = relative(path);
                assert!(order.contains(&name), "fora da ordem: {name}");
            }
        }
        let files = order
            .iter()
            .filter_map(|name| {
                let find = |files: &std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>| {
                    let found = files.iter().find(|(path, _)| relative(path) == *name);
                    found.map(|(_, content)| content.clone())
                };
                let (old, new) = (find(&before), find(&after)?);
                (old.as_ref() != Some(&new)).then(|| (name.clone(), old, new))
            })
            .collect();
        Cut { files }
    }

    /// Como uma queda depois de `done` arquivos gravados.
    fn stop_after(&self, project: &Project, done: usize) {
        for (at, (name, old, new)) in self.files.iter().enumerate() {
            let path = project.root().join(name);
            match if at < done { Some(new) } else { old.as_ref() } {
                Some(content) => fs::write(path, content).unwrap(),
                None => fs::remove_file(path).unwrap_or_default(),
            }
        }
    }

    /// Paradas com a recusa gravada e a reabertura incompleta.
    fn stops(&self) -> std::ops::Range<usize> {
        1..self.files.len()
    }
}

/// Projeto já recusado uma vez, com o que a recusa mudou.
fn cut() -> (Project, Cut) {
    let project = ended();
    let order = order(&folder(TASK), Some(SPEC_FILE));
    let cut = Cut::of(&project, &REFUSE, &order);
    let changed: Vec<&str> = cut.files.iter().map(|(name, ..)| name.as_str()).collect();
    for required in [
        "conferencias.md",
        "SPEC-001-x.md",
        "registro.md",
        "estado.yml",
    ] {
        assert!(
            changed.iter().any(|name| name.ends_with(required)),
            "{required}"
        );
    }
    (project, cut)
}

fn list(project: &Project) -> String {
    expect(project, &["task", "oracle", "list"], 0)
}

fn items(project: &Project) -> Vec<Value> {
    let out = expect(project, &["task", "oracle", "list", "--json"], 0);
    let value: Value = serde_json::from_str(&out).unwrap();
    value["itens"].as_array().unwrap().clone()
}

#[track_caller]
fn assert_one_item(project: &Project, refusal: Option<&str>) {
    let items = items(project);
    assert_eq!(items.len(), 1, "{items:?}");
    let ids = ["spec", "tarefa", "evidencia"].map(|key| items[0][key].as_str().unwrap());
    assert_eq!(ids, ["SPEC-001", "TASK-01", "EV-01"]);
    assert_eq!(items[0].get("recusa").and_then(Value::as_str), refusal);
}

#[track_caller]
fn assert_reopened(project: &Project) {
    assert_eq!(status(project, TASK), "in_progress");
    let spec = spec_text(project);
    assert_eq!(line_of(&spec, "status: "), "status: planned");
    assert_has(&spec, "revogado: null");
    assert_eq!(rows(project, TASK).pop().unwrap().mark, "recusada");
    assert_eq!(field(project, TASK, "rejected_evidences"), "[tela.png]");
    assert_has(&list(project), EMPTY);
}

fn last_origin(project: &Project) -> String {
    rows(project, TASK).pop().unwrap().origin
}

#[test]
fn ct08_every_stop_keeps_the_refusal_and_the_list() {
    let (project, cut) = cut();
    cut.stop_after(&project, 0);
    assert_one_item(&project, None);
    for done in cut.stops() {
        cut.stop_after(&project, done);
        assert_eq!(status(&project, TASK), "done", "{done}");
        assert_eq!(
            rows(&project, TASK).pop().unwrap().mark,
            "recusada",
            "{done}"
        );
        assert_one_item(&project, Some("cor"));
    }
    cut.stop_after(&project, cut.files.len());
    assert_reopened(&project);
}

#[test]
fn cb07_stop_after_the_refusal_shows_the_reason_and_repeats() {
    let (project, cut) = cut();
    cut.stop_after(&project, 1);
    assert_eq!(
        line_of(&spec_text(&project), "status: "),
        "status: implemented"
    );
    let line = line_of(&list(&project), "SPEC-001 TASK-01 EV-01 ");
    assert_has(
        &line,
        "[recusado, tarefa não reaberta: cor; repita a recusa]",
    );
    expect(&project, &REFUSE, 0);
    assert_reopened(&project);
}

#[test]
fn cb08_stop_after_the_spec_is_planned_completes() {
    let (project, cut) = cut();
    cut.stop_after(&project, 2);
    assert_eq!(status(&project, TASK), "done");
    assert_eq!(line_of(&spec_text(&project), "status: "), "status: planned");
    let out = expect(&project, &REFUSE, 0);
    assert_lacks(&out, "voltou de");
    assert_reopened(&project);
}

#[test]
fn ct09_repeating_by_command_completes_after_each_stop() {
    let (project, cut) = cut();
    for done in cut.stops() {
        cut.stop_after(&project, done);
        expect(&project, &REFUSE, 0);
        assert_reopened(&project);
        assert_eq!(last_origin(&project), "chat", "{done}");
    }
}

#[test]
fn ct09_repeating_by_api_completes_after_each_stop() {
    let (project, cut) = cut();
    for done in cut.stops() {
        cut.stop_after(&project, done);
        let (code, body) = send(&project, "SPEC-001/TASK-01", "recusar", None);
        assert_eq!(code, 200, "{done}: {body}");
        assert_has(&body, "\"task_status\":\"in_progress\"");
        assert_reopened(&project);
        assert_eq!(last_origin(&project), "painel", "{done}");
    }
}

#[test]
fn rf05_leftover_temporaries_stay_out_of_the_reopening() {
    let (project, cut) = cut();
    cut.stop_after(&project, 1);
    let dir = project.root().join(folder(TASK));
    let leftovers = [".estado.yml.123-1.tmp", "criterios.md.aval.tmp"];
    for name in leftovers {
        fs::write(dir.join(name), [0xC3]).unwrap();
    }
    expect(&project, &REFUSE, 0);
    assert_reopened(&project);
    for name in leftovers {
        assert_eq!(fs::read(dir.join(name)).unwrap(), [0xC3], "{name}");
    }
}

#[test]
fn accepting_the_refused_print_keeps_the_task_done() {
    let (project, cut) = cut();
    cut.stop_after(&project, 2);
    let line = line_of(&list(&project), "Para aceitar em ");
    let (_, command) = line.split_once(": vostok ").unwrap();
    let args: Vec<&str> = command.split_whitespace().collect();
    expect(&project, &args, 0);
    assert_eq!(status(&project, TASK), "done");
    assert_eq!(line_of(&spec_text(&project), "status: "), "status: planned");
    let last = rows(&project, TASK).pop().unwrap();
    assert_eq!([last.mark, last.origin], ["conferida", "chat"]);
    assert_has(&list(&project), EMPTY);
}

#[test]
fn quick_task_interrupted_refusal_completes() {
    let project = finished(&approved_print(), "implemented");
    clone_to_quick(&project);
    let refuse = [
        "task",
        "evidence",
        QUICK,
        "--rejected",
        "EV-01",
        "--motivo",
        "cor",
    ];
    let cut = Cut::of(&project, &refuse, &order(QUICK_DIR, None));
    let spec = spec_text(&project);
    cut.stop_after(&project, 1);
    let items = items(&project);
    let quick: Vec<&Value> = items.iter().filter(|item| item["spec"] == QUICK).collect();
    assert_eq!(quick.len(), 1, "{items:?}");
    assert_eq!(quick[0]["tarefa"], QUICK);
    assert_eq!(quick[0]["evidencia"], "EV-01");
    assert_eq!(quick[0]["recusa"], "cor");
    expect(&project, &refuse, 0);
    let state = read(&project, &format!("{QUICK_DIR}/estado.yml"));
    assert_eq!(line_of(&state, "status: "), "status: in_progress");
    assert_eq!(spec_text(&project), spec);
}

#[test]
fn finalize_warns_about_the_unfinished_refusal() {
    let (project, cut) = cut();
    cut.stop_after(&project, 1);
    let out = expect(&project, &["finalize", "create", "SPEC-001"], 0);
    assert_eq!(
        line_of(&out, "Aviso: "),
        "Aviso: recusa gravada sem reabrir a tarefa: TASK-01 (EV-01). Repita a recusa antes de arquivar. Veja com vostok task oracle list SPEC-001."
    );
    assert_lacks(&out, "aprovado só pela máquina");
}

#[test]
fn refusal_of_a_print_not_asked_is_listed_only_for_the_same_file() {
    let (project, cut) = cut();
    cut.stop_after(&project, 1);
    replace_in(
        &project,
        TASKS_CONFIG,
        "evidence_review_kinds: [automática, print]",
        "evidence_review_kinds: []",
    );
    assert_one_item(&project, Some("cor"));
    let panel = start(project.root());
    let reply = get_raw(panel.address, "/api/tarefas/SPEC-001/TASK-01", None);
    let body = String::from_utf8(reply.body).unwrap();
    let detail: Value = serde_json::from_str(&body).unwrap();
    let review = find_review(&detail).unwrap_or_else(|| panic!("sem conferência em {body}"));
    assert_eq!(review["status"], "recusada");
    assert_eq!(review["reason"], "cor");
    assert_eq!(review["origin"], "chat");
    put_evidence(&project, TASK, "tela.png", "PNG9");
    assert_has(&list(&project), EMPTY);
}

/// A conferência da EV-01 no detalhe da tarefa, onde quer que ele a coloque.
fn find_review(value: &Value) -> Option<&Value> {
    match value {
        Value::Object(map) if map.contains_key("status") && map.contains_key("reason") => {
            Some(value)
        }
        Value::Object(map) => map.values().find_map(find_review),
        Value::Array(items) => items.iter().find_map(find_review),
        _ => None,
    }
}
