//! Fila de conferência da leitura do painel: as evidências a conferir das specs abertas, num pedido só,
//! na ordem das linhas do Início (SPEC-117, RF-82).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::read::{estado_pairs, pair_value, task_dirs, yaml_group};
use super::{json_string, query_value};
use crate::commands::evidence_fields::{
    evidence_lines, must_items, DONE_FIELD, EDGES_FIELD, FAILS_IF_FIELD, OBJECTIVE_FIELD,
};
use crate::commands::manual_pending::TO_TEST;
use crate::commands::oracle::{verdict, watch_list};
use crate::commands::task::{
    evidence_id, evidence_review_states, EvidenceEntry, ReviewState, Tasks,
};
use crate::harness::Harness;
use crate::support::{config_get, evidence_subitem};

const REVIEW_PENDING: &str = "a conferir";
const AWAITING_KEY: &str = "awaiting_review";
const LIST_KEY: &str = "lista";
const LATER_LIST: &str = "depois";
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

/// A fila de conferência; com `lista=depois`, os prints que só a máquina aprovou.
pub fn answer(harness: &Harness, specs: &[QueueSpec], query: &str) -> String {
    if query_value(query, LIST_KEY) == LATER_LIST {
        later_json(harness, specs)
    } else {
        queue_json(harness, specs)
    }
}

/// Uma tarefa da resposta, com as evidências já em JSON.
struct TaskItem<'a> {
    spec: &'a str,
    spec_title: &'a str,
    task: &'a str,
    task_title: &'a str,
    evidences: Vec<String>,
}

impl TaskItem<'_> {
    fn json(&self) -> String {
        format!(
            "{{\"spec\":{},\"spec_title\":{},\"task\":{},\"task_title\":{},\"evidences\":[{}]}}",
            json_string(self.spec),
            json_string(self.spec_title),
            json_string(self.task),
            json_string(self.task_title),
            self.evidences.join(",")
        )
    }
}

fn answer_json(total: usize, tasks: &[String]) -> String {
    format!("{{\"total\":{total},\"tasks\":[{}]}}", tasks.join(","))
}

/// Os prints para olhar depois, em qualquer status, com as avulsas no fim. A tarefa ilegível fica fora,
/// como em `para_olhar`.
fn later_json(harness: &Harness, specs: &[QueueSpec]) -> String {
    let Ok(tasks) = Tasks::new(harness.clone()) else {
        return answer_json(0, &[]);
    };
    let kinds = Kinds::of(harness);
    let mut total = 0;
    let mut found = Vec::new();
    for dir in watch_list::folders(&tasks, None).unwrap_or_default() {
        let items = watch_list::unseen(&tasks, &dir).unwrap_or_default();
        let Some(first) = items.first() else {
            continue;
        };
        let scene = Scene::of(harness, &dir, &kinds);
        let listed = |index: usize| items.iter().any(|item| item.evidence == evidence_id(index));
        let evidences = scene.evidences(|index, _| listed(index));
        total += evidences.len();
        let spec = specs.iter().find(|spec| spec.id == first.spec);
        found.push(
            TaskItem {
                spec: &first.spec,
                spec_title: spec.map_or("", |spec| spec.title.as_str()),
                task: &first.task,
                task_title: &pair_value(&estado_pairs(&dir.join("estado.yml")), "title"),
                evidences,
            }
            .json(),
        );
    }
    answer_json(total, &found)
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
            let evidences = Scene::of(harness, &dir, &kinds)
                .evidences(|_, review| [REVIEW_PENDING, TO_TEST].contains(&review.status));
            if evidences.is_empty() {
                continue;
            }
            total += evidences.len();
            tasks.push(
                TaskItem {
                    spec: &spec.id,
                    spec_title: &spec.title,
                    task: &dir.file_name().unwrap_or_default().to_string_lossy(),
                    task_title: &pair_value(&estado, "title"),
                    evidences,
                }
                .json(),
            );
        }
    }
    answer_json(total, &tasks)
}

/// O que se lê uma vez por tarefa para montar as evidências dela.
struct Scene<'a> {
    kinds: &'a Kinds,
    verification: String,
    reviews: Vec<ReviewState>,
    /// Veredicto gravado de cada evidência, em JSON, pelo nome do arquivo.
    verdicts: BTreeMap<String, String>,
}

/// Os veredictos gravados que ainda valem; a tarefa ilegível fica sem nenhum.
fn verdicts_of(harness: &Harness, dir: &Path) -> Result<BTreeMap<String, String>> {
    let tasks = Tasks::new(harness.clone())?;
    let entries = tasks.evidence_entries(&tasks.review_content(dir)?)?;
    let folder = tasks.evidence_dir(dir)?;
    let shown = |(index, entry): (usize, &EvidenceEntry)| {
        let verdict = verdict::shown(&tasks, &folder, &evidence_id(index), entry)?;
        Some((entry.name.clone(), verdict.to_string()))
    };
    Ok(entries.iter().enumerate().filter_map(shown).collect())
}

impl<'a> Scene<'a> {
    fn of(harness: &Harness, dir: &Path, kinds: &'a Kinds) -> Self {
        Self {
            kinds,
            verification: fs::read_to_string(dir.join("verificacao.md")).unwrap_or_default(),
            reviews: evidence_review_states(&harness.root, dir),
            verdicts: verdicts_of(harness, dir).unwrap_or_default(),
        }
    }

    fn evidences(&self, wanted: impl Fn(usize, &ReviewState) -> bool) -> Vec<String> {
        self.reviews
            .iter()
            .enumerate()
            .filter(|(index, review)| wanted(*index, review))
            .map(|(index, review)| evidence_json(index, review, self))
            .collect()
    }
}

/// Uma evidência da fila: o ID `EV-NN` pela posição entre todas as da tarefa (o mesmo de `/api/tarefas`), o título,
/// o tipo, as notas escritas na Verificação, os itens do `Deve:`, o hash atual e o veredicto da máquina.
fn evidence_json(index: usize, review: &ReviewState, scene: &Scene) -> String {
    let lines = evidence_lines(&scene.verification, &review.name);
    let verdict = scene.verdicts.get(&review.name);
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
        "{{\"id\":{},\"title\":{},\"type\":{},\"notes\":{{{}}},\"must\":[{}],\"hash\":{},\"verdict\":{}}}",
        json_string(&evidence_id(index)),
        json_string(&title),
        json_string(type_of(review, scene.kinds)),
        notes.join(","),
        must.join(","),
        json_string(&review.sha256),
        verdict.map_or("null", String::as_str)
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
