//! Fila de conferência da leitura do painel: as evidências a conferir das specs abertas, num pedido só,
//! na ordem das linhas do Início (SPEC-117, RF-82).

use std::fs;
use std::path::PathBuf;

use super::json_string;
use super::read::{estado_pairs, pair_value, task_dirs, yaml_group};
use crate::commands::evidence_fields::{
    evidence_lines, must_items, DONE_FIELD, EDGES_FIELD, FAILS_IF_FIELD, OBJECTIVE_FIELD,
};
use crate::commands::task::{evidence_review_states, ReviewState};
use crate::harness::Harness;
use crate::support::{config_get, evidence_subitem};

const REVIEW_PENDING: &str = "a conferir";
const AWAITING_KEY: &str = "awaiting_review";
const TITLE_FIELD: &str = "Título";
const VIDEO_EXTENSIONS: &[&str] = &[".webm", ".mp4", ".mov"];
const IMAGE_EXTENSIONS: &[&str] = &[".png", ".jpg", ".jpeg", ".gif", ".webp"];
/// Subitens da evidência que viram `notes`, com a chave que o painel lê (`EvidenceNotes`, no painel).
const NOTE_FIELDS: &[(&str, &str)] = &[
    ("Prova", "proof"),
    ("Espera", "expect"),
    ("Trecho", "excerpt"),
    ("Falha", "failure"),
    ("Mostra", "shows"),
    ("Cobre", "covers"),
    ("Onde olhar", "whereToLook"),
    ("Reproduzir", "reproduce"),
    (OBJECTIVE_FIELD, "objective"),
    (DONE_FIELD, "done"),
    (FAILS_IF_FIELD, "failsIf"),
    (EDGES_FIELD, "edges"),
];

/// Uma spec aberta: o ID, o título e a pasta das tarefas dela.
pub struct QueueSpec {
    pub id: String,
    pub title: String,
    pub tasks_dir: PathBuf,
}

/// Os nomes dos tipos `diff` e `print` em `config/tasks.yml`.
struct Kinds {
    diff: String,
    print: String,
}

impl Kinds {
    fn of(harness: &Harness) -> Self {
        let config = harness.config_file("tasks.yml");
        let get = |key: &str, fallback: &str| {
            config_get(&config, key).unwrap_or_else(|_| fallback.to_string())
        };
        Self {
            diff: get("evidence_diff", "diff"),
            print: get("evidence_print", "print"),
        }
    }
}

/// O nome do status `awaiting_review` em `config/tasks.yml`.
fn awaiting_status(harness: &Harness) -> String {
    let content = fs::read_to_string(harness.config_file("tasks.yml")).unwrap_or_default();
    yaml_group(&content, "status")
        .into_iter()
        .find(|(key, _)| key == AWAITING_KEY)
        .map(|(_, name)| name)
        .unwrap_or_else(|| AWAITING_KEY.to_string())
}

/// `{"total":N,"tasks":[...]}`: as tarefas aguardando conferência com ao menos uma evidência a conferir,
/// por spec na ordem de `specs` e por tarefa na ordem da pasta, como o Início as lista; `total` conta as evidências.
pub fn queue_json(harness: &Harness, specs: &[QueueSpec]) -> String {
    let kinds = Kinds::of(harness);
    let awaiting = awaiting_status(harness);
    let mut total = 0;
    let mut tasks = Vec::new();
    for spec in specs {
        for dir in task_dirs(&spec.tasks_dir) {
            let estado = estado_pairs(&dir.join("estado.yml"));
            if pair_value(&estado, "status") != awaiting {
                continue;
            }
            let verification = fs::read_to_string(dir.join("verificacao.md")).unwrap_or_default();
            let evidences: Vec<String> = evidence_review_states(&harness.root, &dir)
                .iter()
                .enumerate()
                .filter(|(_, review)| review.status == REVIEW_PENDING)
                .map(|(index, review)| evidence_json(index, review, &verification, &kinds))
                .collect();
            if evidences.is_empty() {
                continue;
            }
            total += evidences.len();
            tasks.push(format!(
                "{{\"spec\":{},\"spec_title\":{},\"task\":{},\"task_title\":{},\"evidences\":[{}]}}",
                json_string(&spec.id),
                json_string(&spec.title),
                json_string(&dir.file_name().unwrap_or_default().to_string_lossy()),
                json_string(&pair_value(&estado, "title")),
                evidences.join(",")
            ));
        }
    }
    format!("{{\"total\":{total},\"tasks\":[{}]}}", tasks.join(","))
}

/// Uma evidência da fila: o ID `EV-NN` pela posição entre todas as da tarefa (o mesmo de `/api/tarefas`), o título,
/// o tipo, as notas escritas na Verificação, os itens do `Deve:` e o hash atual.
fn evidence_json(index: usize, review: &ReviewState, verification: &str, kinds: &Kinds) -> String {
    let lines = evidence_lines(verification, &review.name);
    let note = |field: &str| {
        lines
            .iter()
            .skip(1)
            .filter_map(|line| evidence_subitem(line))
            .find(|(name, _)| *name == field)
            .map(|(_, text)| text.trim().to_string())
    };
    let title = note(TITLE_FIELD)
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| review.name.clone());
    let notes: Vec<String> = NOTE_FIELDS
        .iter()
        .filter_map(|(field, key)| {
            note(field).map(|text| format!("{}:{}", json_string(key), json_string(&text)))
        })
        .collect();
    let must: Vec<String> = must_items(&lines)
        .iter()
        .map(|item| json_string(item))
        .collect();
    format!(
        "{{\"id\":{},\"title\":{},\"type\":{},\"notes\":{{{}}},\"must\":[{}],\"hash\":{}}}",
        json_string(&format!("EV-{:02}", index + 1)),
        json_string(&title),
        json_string(type_of(review, kinds)),
        notes.join(","),
        must.join(","),
        json_string(&review.sha256)
    )
}

/// `video` e `print` pela extensão do arquivo, `diff` e `print` pelo tipo declarado; o resto é `log`.
fn type_of(review: &ReviewState, kinds: &Kinds) -> &'static str {
    let name = review.name.to_lowercase();
    let ends = |extensions: &[&str]| extensions.iter().any(|extension| name.ends_with(extension));
    if ends(VIDEO_EXTENSIONS) {
        "video"
    } else if review.kind == kinds.diff {
        "diff"
    } else if review.kind == kinds.print || ends(IMAGE_EXTENSIONS) {
        "print"
    } else {
        "log"
    }
}
