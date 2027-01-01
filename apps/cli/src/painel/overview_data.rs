//! Dados que o painel soma ao resumo de cada tarefa: a contagem de evidências por estado e a data da
//! entrada no status atual (SPEC-117, RF-81, RF-83).

use std::fs;
use std::path::{Path, PathBuf};

use super::read::{estado_pairs, pair_value, task_dirs, yaml_group};
use super::{json_string, stories};
use crate::commands::manual_pending::{BLOCKED, TO_TEST};
use crate::commands::manual_report;
use crate::commands::oracle::watch_list;
use crate::commands::subtask::status::TaskStage;
use crate::commands::subtask::store::{self, Progress};
use crate::commands::task::{evidence_review_states, ReviewState, Tasks};
use crate::harness::Harness;
use crate::support::{markdown_cell, markdown_table_rows};

const REVIEW_PENDING: &str = "a conferir";
const REVIEW_NOT_GENERATED: &str = "não gerada";
const REVIEW_REJECTED: &str = "recusada";
const REVIEW_ACCEPTED: &str = "conferida";
const RECORD_DATE_COLUMN: usize = 2;
const RECORD_RESULT_COLUMN: usize = 4;
const SECOND_SECTION: &str = "\n## ";
const SUMMARY_HEADING: &str = "## Objetivo";
const SUMMARY_LIMIT: usize = 240;

/// Quantas evidências da tarefa estão em cada estado de conferência; `sem aval` não entra.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct EvidenceCounts {
    pub a_conferir: usize,
    pub nao_geradas: usize,
    pub recusadas: usize,
    pub conferidas: usize,
    /// Prints que só a máquina aprovou; a conferência deles já conta em `conferidas`.
    pub para_olhar: usize,
    /// Casos de teste manual que o usuário não conseguiu testar.
    pub bloqueadas: usize,
}

impl EvidenceCounts {
    fn of(reviews: &[ReviewState], para_olhar: usize) -> Self {
        let count = |state: &str| {
            reviews
                .iter()
                .filter(|review| review.status == state)
                .count()
        };
        Self {
            a_conferir: count(REVIEW_PENDING) + count(TO_TEST),
            nao_geradas: count(REVIEW_NOT_GENERATED),
            recusadas: count(REVIEW_REJECTED),
            conferidas: count(REVIEW_ACCEPTED),
            para_olhar,
            bloqueadas: count(BLOCKED),
        }
    }

    fn json(&self) -> String {
        format!(
            "{{\"a_conferir\":{},\"nao_geradas\":{},\"recusadas\":{},\"conferidas\":{},\"para_olhar\":{},\"bloqueadas\":{}}}",
            self.a_conferir,
            self.nao_geradas,
            self.recusadas,
            self.conferidas,
            self.para_olhar,
            self.bloqueadas
        )
    }
}

/// Os campos novos do resumo da tarefa.
pub struct TaskFacts {
    pub counts: EvidenceCounts,
    pub status_since: String,
    /// Subtarefas na ordem da lista; vazia sem a lista ou quando ela ou o estado não podem ser lidos.
    pub subtasks: Vec<Progress>,
    /// O que o status da tarefa muda nas subtarefas dela.
    pub(super) stage: TaskStage,
    /// ID da história da tarefa; vazia sem história.
    pub story: String,
}

impl TaskFacts {
    /// Lê a tarefa em pasta: as conferências pelo `ReviewState` e a entrada no status pelo `registro.md`.
    pub fn read(harness: &Harness, dir: &Path) -> Self {
        let counts = EvidenceCounts::of(
            &evidence_review_states(&harness.root, dir),
            unseen_count(harness, dir),
        );
        let registro = fs::read_to_string(dir.join("registro.md")).unwrap_or_default();
        let status_since = status_since(&registro, &current_status(dir), &status_names(harness));
        let subtasks = store::load(dir).unwrap_or_default();
        let stage = stage_of(harness, dir, &subtasks);
        Self {
            counts,
            status_since,
            subtasks,
            stage,
            story: stories::story_of(dir),
        }
    }

    /// `"pending_reviews":N`, `json_fields`, o progresso das subtarefas e a história: o fim do resumo de
    /// cada tarefa.
    pub fn summary_fields(&self) -> String {
        let story = match self.story.as_str() {
            "" => String::new(),
            id => format!(",\"story\":{}", json_string(id)),
        };
        format!(
            "\"pending_reviews\":{},{}{}{story}",
            self.counts.a_conferir,
            self.json_fields(),
            super::subtasks::summary_field(&self.subtasks, self.stage)
        )
    }

    /// `"evidence_counts":{...},"status_since":"..."`, sem chaves em volta, para entrar num objeto.
    pub fn json_fields(&self) -> String {
        format!(
            "\"evidence_counts\":{},\"status_since\":{}",
            self.counts.json(),
            json_string(&self.status_since)
        )
    }
}

/// Quantas tarefas da pasta estão concluídas e quantas não foram canceladas.
pub(super) fn archived_counts(tasks_dir: &Path) -> (usize, usize) {
    let status = |dir: &PathBuf| pair_value(&estado_pairs(&dir.join("estado.yml")), "status");
    let statuses: Vec<String> = task_dirs(tasks_dir).iter().map(status).collect();
    let done = statuses.iter().filter(|status| *status == "done").count();
    let total = statuses
        .iter()
        .filter(|status| *status != "cancelled")
        .count();
    (done, total)
}

/// Os campos do resumo, a linha de contagem dos casos manuais e a lista de subtarefas. Só o detalhe traz
/// a linha, porque ela lê o andamento de cada caso.
pub fn detail_fields(harness: &Harness, dir: &Path) -> String {
    let line = manual_line(harness, dir);
    let facts = TaskFacts::read(harness, dir);
    format!(
        "{},\"manual_cases\":{}{}",
        facts.json_fields(),
        line.map_or_else(|| "null".to_string(), |line| json_string(&line)),
        super::subtasks::detail_field(&facts.subtasks, facts.stage)
    )
}

/// A mesma linha do `vostok task manual`; sem caso manual ou com a tarefa ilegível, nenhuma.
fn manual_line(harness: &Harness, dir: &Path) -> Option<String> {
    let tasks = Tasks::new(harness.clone()).ok()?;
    let cases = manual_report::cases(&tasks, dir).ok()?;
    (!cases.is_empty()).then(|| manual_report::tally(&cases).line())
}

/// Lido só com subtarefas; sem conseguir ler os status do harness, a tarefa não muda nada nelas.
fn stage_of(harness: &Harness, dir: &Path, subtasks: &[Progress]) -> TaskStage {
    if subtasks.is_empty() {
        return TaskStage::Other;
    }
    Tasks::new(harness.clone()).map_or(TaskStage::Other, |tasks| TaskStage::read(&tasks, dir))
}

/// Prints da tarefa para olhar depois; a arquivada não aceita mais decisão e conta 0.
fn unseen_count(harness: &Harness, dir: &Path) -> usize {
    Tasks::new(harness.clone())
        .ok()
        .filter(|tasks| dir.starts_with(&tasks.tasks_root))
        .and_then(|tasks| watch_list::unseen(&tasks, dir).ok())
        .map_or(0, |items| items.len())
}

fn current_status(dir: &Path) -> String {
    fs::read_to_string(dir.join("estado.yml"))
        .unwrap_or_default()
        .lines()
        .find_map(|line| line.strip_prefix("status:"))
        .map(|value| value.trim().trim_matches('"').to_string())
        .unwrap_or_default()
}

/// Os nomes dos status do grupo `status` de `config/tasks.yml`.
fn status_names(harness: &Harness) -> Vec<String> {
    let content = fs::read_to_string(harness.config_file("tasks.yml")).unwrap_or_default();
    yaml_group(&content, "status")
        .into_iter()
        .map(|(_, name)| name)
        .collect()
}

/// Data da linha do registro em que a tarefa entrou no status atual: a primeira da última
/// sequência de linhas cujo Resultado é um status. Vazia sem registro ou quando a última
/// linha de status não é a do status atual.
fn status_since(registro: &str, current: &str, statuses: &[String]) -> String {
    let log = registro.split(SECOND_SECTION).next().unwrap_or("");
    let mut since = String::new();
    let mut last = String::new();
    for row in markdown_table_rows(log) {
        let result = markdown_cell(&row, RECORD_RESULT_COLUMN);
        if !statuses.contains(&result) || result == last {
            continue;
        }
        since = markdown_cell(&row, RECORD_DATE_COLUMN);
        last = result;
    }
    if last == current {
        since
    } else {
        String::new()
    }
}

/// O `meta` da spec (objeto JSON já montado) com a chave `summary` no fim: o resumo curto do Objetivo
/// do arquivo da spec, vazio quando o arquivo não existe ou não tem a seção.
pub fn with_summary(meta: &str, file: &Path) -> String {
    let markdown = fs::read_to_string(file).unwrap_or_default();
    let object = meta.strip_suffix('}').unwrap_or(meta);
    format!(
        "{object},\"summary\":{}}}",
        json_string(&spec_summary(&markdown))
    )
}

/// Primeiro parágrafo da seção "Objetivo", em uma linha só e com no máximo `SUMMARY_LIMIT` caracteres
/// (mais a reticência): o corte cai numa palavra inteira. Vazio sem a seção ou com a seção vazia.
fn spec_summary(markdown: &str) -> String {
    let paragraph: Vec<&str> = markdown
        .lines()
        .skip_while(|line| line.trim_end() != SUMMARY_HEADING)
        .skip(1)
        .skip_while(|line| line.trim().is_empty())
        .take_while(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(str::trim)
        .collect();
    shorten(&paragraph.join(" "))
}

fn shorten(text: &str) -> String {
    if text.chars().count() <= SUMMARY_LIMIT {
        return text.to_string();
    }
    let cut: String = text.chars().take(SUMMARY_LIMIT).collect();
    let whole = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
    format!("{}…", whole.trim_end())
}
