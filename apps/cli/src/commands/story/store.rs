//! Arquivo de cada história em `historias/STO-NN.yml`: leitura, escrita e complemento na extensão
//! (SPEC-115, RF-09, RF-25 e CB-18).

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};

use crate::commands::autonomy::store::Pending;
use crate::commands::plan::id_list;
use crate::commands::task::{is_task_folder, read, task_id_of, utc_now, TaskDoc};
use crate::support::{yaml_escape, yaml_unescape};

use super::content::{self, Decision, DecisionResult};
use super::plan_map::{self, Criterion, Story};
use super::validate::{front_value, is_blank};
use super::waves::depends_of;

/// Chave do plano de extensão com o ID da primeira história nova.
pub(super) const FIRST_STORY: &str = "first_story";
const DIR: &str = "historias";
const EXTENSION: &str = "yml";
const RESTORE: &str = "restaure-o antes de continuar";

/// Uma história já criada, com as tarefas que a citam.
pub(crate) struct Record {
    pub(crate) id: String,
    pub(crate) order: usize,
    pub(crate) title: String,
    pub(crate) value: String,
    pub(crate) depends: Vec<String>,
    /// Se a última decisão é um aceite.
    pub(crate) accepted: bool,
    pub(crate) tasks: Vec<String>,
    pub(crate) criteria: Vec<Criterion>,
    pub(crate) decisions: Vec<Decision>,
    path: PathBuf,
    content: String,
}

impl Record {
    pub(crate) fn last_result(&self) -> Option<DecisionResult> {
        self.decisions.last().map(|decision| decision.result)
    }

    /// Quantas vezes o usuário recusou a história.
    pub(crate) fn rejections(&self) -> usize {
        let results = self.decisions.iter().map(|decision| decision.result);
        results
            .filter(|result| *result == DecisionResult::Rejected)
            .count()
    }

    /// O arquivo como foi lido, para entrar numa gravação que não o muda.
    pub(crate) fn unchanged(&self) -> Pending {
        Pending {
            path: self.path.clone(),
            original: self.content.clone(),
            updated: self.content.clone(),
        }
    }

    /// O arquivo com a decisão a mais, sem gravar.
    pub(crate) fn decided(&self, decision: &Decision) -> Pending {
        Pending {
            updated: content::appended(&self.content, decision),
            ..self.unchanged()
        }
    }

    /// O arquivo com o aceite anulado; sem um aceite valendo, fica como está.
    pub(crate) fn voided(&self, tasks: &[String], reason: &str) -> Pending {
        match self.decisions.last() {
            Some(last) if last.result == DecisionResult::Accepted => self.decided(&Decision {
                result: DecisionResult::Voided,
                at: utc_now(),
                version: last.version.clone(),
                origin: String::new(),
                words: content::plain_words(reason),
                tasks: tasks.to_vec(),
            }),
            _ => self.unchanged(),
        }
    }
}

/// O que a aprovação do plano grava das histórias.
#[derive(Default)]
pub(crate) struct Planned {
    pub(crate) files: Vec<(PathBuf, String)>,
    /// História de cada tarefa do plano.
    pub(crate) of_task: HashMap<String, String>,
    pub(crate) created: Vec<String>,
    pub(crate) updated: Vec<String>,
}

/// O `NN` de `STO-NN`.
pub(crate) fn number(id: &str) -> Option<usize> {
    let digits = id.strip_prefix(plan_map::ID_PREFIX)?.strip_prefix('-')?;
    digits.parse().ok()
}

pub(super) fn next_number(records: &[Record]) -> usize {
    let numbers = records.iter().filter_map(|record| number(&record.id));
    numbers.max().unwrap_or(0) + 1
}

/// Número da primeira história nova do plano.
pub(super) fn first_new(plan: &str, records: &[Record]) -> usize {
    let first = number(&front_value(plan, FIRST_STORY));
    first.unwrap_or_else(|| next_number(records))
}

/// As histórias que já existiam quando o plano foi aberto. As que ele mesmo criou não contam: o plano
/// pode ser validado e aprovado de novo.
pub(super) fn created_before(first_new: usize, records: Vec<Record>) -> Vec<Record> {
    let is_known = |record: &Record| number(&record.id).is_some_and(|id| id < first_new);
    records.into_iter().filter(is_known).collect()
}

/// Histórias da pasta de tarefas, na ordem do mapa. Para com o caminho quando falta um arquivo citado
/// por uma tarefa ou quando um deles não pode ser lido.
pub(crate) fn load(tasks_dir: &Path) -> Result<Vec<Record>> {
    if !tasks_dir.is_dir() {
        return Ok(Vec::new());
    }
    let dir = tasks_dir.join(DIR);
    let mut members = members(tasks_dir)?;
    for (story, tasks) in &members {
        let path = file_of(&dir, story);
        if !path.is_file() {
            bail!(
                "arquivo de história ausente: {}, citado por {}; {RESTORE}",
                path.display(),
                tasks.join(", ")
            );
        }
    }
    let mut records = Vec::new();
    for path in story_files(&dir)? {
        let mut record = parse(&path).map_err(|reason| {
            let path = path.display();
            anyhow!("arquivo de história ilegível: {path} ({reason:#}); {RESTORE}")
        })?;
        record.tasks = members.remove(&record.id).unwrap_or_default();
        records.push(record);
    }
    records.sort_by_key(|record| record.order);
    Ok(records)
}

/// Tarefas de cada história citada no `estado.yml`. A tarefa em arquivo único é anterior às histórias e
/// fica de fora: assim, a spec antiga com os dois formatos segue como antes (RNF-03).
fn members(tasks_dir: &Path) -> Result<BTreeMap<String, Vec<String>>> {
    let mut members: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in task_folders(tasks_dir)? {
        let story = TaskDoc::at(&file).get("story").unwrap_or_default();
        if !story.trim().is_empty() {
            let tasks = members.entry(story.trim().to_string()).or_default();
            tasks.push(task_id_of(&file));
        }
    }
    Ok(members)
}

fn task_folders(tasks_dir: &Path) -> Result<Vec<PathBuf>> {
    let entries = fs::read_dir(tasks_dir)
        .with_context(|| format!("não foi possível ler {}", tasks_dir.display()))?;
    let mut folders = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if is_task_folder(&path) {
            folders.push(path);
        }
    }
    folders.sort();
    Ok(folders)
}

/// O arquivo da história na pasta de tarefas da spec.
pub(crate) fn path_of(tasks_dir: &Path, id: &str) -> PathBuf {
    file_of(&tasks_dir.join(DIR), id)
}

/// IDs das histórias com arquivo, em ordem, sem ler o conteúdo.
pub(crate) fn ids(tasks_dir: &Path) -> Result<Vec<String>> {
    let files = story_files(&tasks_dir.join(DIR))?;
    let mut ids: Vec<String> = files.iter().map(|path| task_id_of(path)).collect();
    ids.sort();
    Ok(ids)
}

fn file_of(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.{EXTENSION}"))
}

fn story_files(dir: &Path) -> Result<Vec<PathBuf>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    for entry in
        fs::read_dir(dir).with_context(|| format!("não foi possível ler {}", dir.display()))?
    {
        let path = entry?.path();
        let is_yaml = path.extension().is_some_and(|name| name == EXTENSION);
        if is_yaml && number(&task_id_of(&path)).is_some() {
            files.push(path);
        }
    }
    Ok(files)
}

fn parse(path: &Path) -> Result<Record> {
    let content = read(path)?;
    let id = top_value(&content, "id")?;
    if id != task_id_of(path) {
        bail!("o id \"{id}\" não é o do nome do arquivo");
    }
    let order = top_value(&content, "order")?;
    let order = order
        .parse()
        .map_err(|_| anyhow!("order \"{order}\" não é um número"))?;
    let decisions = content::decisions(&content)?;
    let last = decisions.last().map(|decision| decision.result);
    Ok(Record {
        title: unquoted(&top_value(&content, "title")?),
        value: unquoted(&top_value(&content, "value")?),
        depends: listed(&top_value(&content, "depends_on")?),
        accepted: last == Some(DecisionResult::Accepted),
        tasks: Vec::new(),
        criteria: content::criteria(&content, &id)?,
        decisions,
        path: path.to_path_buf(),
        id,
        order,
        content,
    })
}

/// Valor de uma chave do começo da linha.
fn top_value(content: &str, key: &str) -> Result<String> {
    let start = format!("{key}:");
    let value = content.lines().find_map(|line| line.strip_prefix(&start));
    match value {
        Some(value) => Ok(value.trim().to_string()),
        None => bail!("falta \"{key}\""),
    }
}

pub(super) fn unquoted(value: &str) -> String {
    let inner = value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'));
    inner.map_or_else(|| value.to_string(), yaml_unescape)
}

pub(super) fn listed(value: &str) -> Vec<String> {
    id_list(value.trim_start_matches('[').trim_end_matches(']'))
}

fn render(story: &Story, order: usize, depends: &[String], criteria: &[&Criterion]) -> String {
    format!(
        "id: {}\norder: {order}\ntitle: \"{}\"\nvalue: \"{}\"\n{}\ncriteria:\n{}decisions: []\n",
        story.id,
        yaml_escape(&story.title),
        yaml_escape(&story.value),
        depends_line(depends),
        criteria_lines(criteria),
    )
}

fn depends_line(depends: &[String]) -> String {
    format!("depends_on: [{}]", depends.join(", "))
}

fn criteria_lines(criteria: &[&Criterion]) -> String {
    criteria
        .iter()
        .map(|criterion| {
            format!(
                "  - given: \"{}\"\n    when: \"{}\"\n    then: \"{}\"\n    tests: [{}]\n",
                yaml_escape(&criterion.given),
                yaml_escape(&criterion.when),
                yaml_escape(&criterion.then),
                criterion.tests.join(", "),
            )
        })
        .collect()
}

/// O arquivo com as dependências trocadas e os critérios acrescentados; o resto fica como está.
fn amended(content: &str, depends: &[String], criteria: &[&Criterion]) -> String {
    let mut out = String::new();
    let mut in_criteria = false;
    for line in content.split_inclusive('\n') {
        if in_criteria && !line.starts_with(' ') {
            out.push_str(&criteria_lines(criteria));
            in_criteria = false;
        }
        if line.starts_with("depends_on:") {
            out.push_str(&depends_line(depends));
            out.push('\n');
            continue;
        }
        in_criteria = in_criteria || line.starts_with("criteria:");
        out.push_str(line);
    }
    if in_criteria {
        out.push_str(&criteria_lines(criteria));
    }
    out
}

/// As histórias já criadas com as tarefas que o plano acrescenta, seguidas das novas.
pub(crate) fn merged(known: &[Record], rows: Vec<Story>) -> Vec<Story> {
    let in_plan = |id: &String| rows.iter().any(|row| row.tasks.contains(id));
    let mut stories: Vec<Story> = known
        .iter()
        .map(|record| {
            let kept = record.tasks.iter().filter(|id| !in_plan(id)).cloned();
            let row = rows.iter().find(|row| row.id == record.id);
            Story {
                id: record.id.clone(),
                title: record.title.clone(),
                value: record.value.clone(),
                tasks: kept
                    .chain(row.into_iter().flat_map(|row| row.tasks.clone()))
                    .collect(),
                depends: String::new(),
            }
        })
        .collect();
    let is_new = |row: &Story| known.iter().all(|record| record.id != row.id);
    stories.extend(rows.into_iter().filter(is_new));
    stories
}

/// Arquivos que a aprovação do plano cria ou complementa, sem gravar nada.
pub(crate) fn planned(plan: &str, tasks_dir: &Path) -> Result<Planned> {
    let records = load(tasks_dir)?;
    let known = created_before(first_new(plan, &records), records);
    let rows = plan_map::rows(plan).unwrap_or_default();
    let criteria = plan_map::criteria(plan);
    let mut planned = Planned::default();
    for story in &rows {
        let tasks = story.tasks.iter();
        planned
            .of_task
            .extend(tasks.map(|task| (task.clone(), story.id.clone())));
    }
    let in_plan: Vec<String> = rows.iter().map(|story| story.id.clone()).collect();
    let stories = merged(&known, rows);
    let depends = plan_map::depends_column(&stories, &depends_of(plan));
    let mut order = known.iter().map(|record| record.order).max().unwrap_or(0);
    for (story, depends) in stories.iter().zip(depends) {
        if !in_plan.contains(&story.id) {
            continue;
        }
        let depends = id_list(&depends);
        let own: Vec<&Criterion> = criteria
            .iter()
            .filter(|row| row.story == story.id && !is_empty(row))
            .collect();
        if let Some(record) = known.iter().find(|record| record.id == story.id) {
            let depends = united(&record.depends, depends);
            let is_new = |row: &&Criterion| !record.content.contains(&criteria_lines(&[row]));
            let added: Vec<&Criterion> = own.into_iter().filter(is_new).collect();
            let content = amended(&record.content, &depends, &added);
            planned.files.push((record.path.clone(), content));
            planned.updated.push(story.id.clone());
        } else {
            order += 1;
            let path = file_of(&tasks_dir.join(DIR), &story.id);
            let content = render(story, order, &depends, &own);
            planned.files.push((path, content));
            planned.created.push(story.id.clone());
        }
    }
    Ok(planned)
}

/// A linha que sobrou em branco da proposta.
fn is_empty(criterion: &Criterion) -> bool {
    let texts = [&criterion.given, &criterion.when, &criterion.then];
    criterion.tests.is_empty() && texts.iter().all(|text| is_blank(text))
}

fn united(known: &[String], added: Vec<String>) -> Vec<String> {
    let mut all: Vec<String> = known.iter().cloned().chain(added).collect();
    all.sort_by_key(|id| number(id));
    all.dedup();
    all
}
