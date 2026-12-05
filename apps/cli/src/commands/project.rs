//! Comandos `project`: projetos acima da spec (SPEC-098). Um projeto é uma pasta em
//! `paths.projects` com o estado e os documentos da decomposição; as specs filhas não ficam
//! registradas nele e são achadas pelo `parent` do front-matter de cada spec (RN-01).

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::Subcommand;

use crate::commands::task::{task_entries, TaskDoc};
use crate::harness::Harness;
use crate::support::{
    clean_title, config_get, config_list, config_set, frontmatter_lines, markdown_cell,
    markdown_section, markdown_table_rows, render, sha256_hex, utc_date, utc_datetime, yaml_escape,
    yaml_unescape,
};

pub const PROJECT_PREFIX: &str = "PRJ";
pub const PROJECT_DIGITS: usize = 3;
pub const PROJECT_STATUSES: [&str; 6] = [
    "draft", "proposed", "approved", "clear", "closed", "archived",
];

pub const STATE_FILE: &str = "estado.yml";
pub const BRIEF_FILE: &str = "projeto.md";
pub const INPUTS_FILE: &str = "insumos.md";
pub const DECOMPOSITION_FILE: &str = "decomposicao.md";
pub const CORRELATION_FILE: &str = "correlacao.md";

const PROJECT_FILES: [&str; 5] = [
    BRIEF_FILE,
    STATE_FILE,
    INPUTS_FILE,
    DECOMPOSITION_FILE,
    CORRELATION_FILE,
];
const SPEC_STATUS_ORDER: [&str; 6] = [
    "draft",
    "refined",
    "approved",
    "planned",
    "implemented",
    "archived",
];
const DEFAULT_ROUNDS: u32 = 2;
const DEFAULT_MAX_DEPTH: u32 = 5;
const HIERARCHY_FILE: &str = "hierarchy.yml";
const SEQUENCE_KEY: &str = "projects";
const NEW_USAGE: &str = "título inválido. Uso: vostok project new \"Título do projeto\"";

#[derive(Debug, Subcommand)]
pub enum ProjectCommand {
    /// Cria um projeto em rascunho com os cinco arquivos da pasta.
    New { title: Option<String> },
    /// Lista os projetos com o andamento das specs filhas, opcionalmente filtrando pelo status.
    List { status: Option<String> },
    /// Mostra o status, as specs filhas por status, as tarefas e as pendências de um projeto.
    Status { project_id: String },
    /// Troca o modo de pesquisa do projeto para ampliar, com a frase do usuário.
    Research {
        project_id: String,
        mode: String,
        #[arg(long, allow_hyphen_values = true)]
        motivo: Option<String>,
    },
    /// Valida a decomposição, sem alterar nada.
    Validate { project_id: String },
    /// Marca o projeto como proposto, com a decomposição válida.
    MarkProposed { project_id: String },
    /// Ajustes da decomposição.
    #[command(subcommand)]
    Adjust(ProjectAdjustCommand),
}

#[derive(Debug, Subcommand)]
pub enum ProjectAdjustCommand {
    /// Registra o ajuste no histórico do projeto.
    Record {
        project_id: String,
        summary: Option<String>,
    },
    /// Registra a edição feita à mão em decomposicao.md.
    RecordManual { project_id: String },
}

pub fn run(command: ProjectCommand) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    match command {
        ProjectCommand::New { title } => create(&harness, title.as_deref().unwrap_or("")),
        ProjectCommand::List { status } => list(&harness, status.as_deref()),
        ProjectCommand::Status { project_id } => status(&harness, &project_id),
        ProjectCommand::Research {
            project_id,
            mode,
            motivo,
        } => research(&harness, &project_id, &mode, motivo.as_deref()),
        ProjectCommand::Validate { project_id } => validate(&harness, &project_id),
        ProjectCommand::MarkProposed { project_id } => mark_proposed(&harness, &project_id),
        ProjectCommand::Adjust(ProjectAdjustCommand::Record {
            project_id,
            summary,
        }) => adjust_record(&harness, &project_id, summary.as_deref()),
        ProjectCommand::Adjust(ProjectAdjustCommand::RecordManual { project_id }) => {
            adjust_record_manual(&harness, &project_id)
        }
    }
}

/// `PRJ-` seguido só de dígitos, ao menos um.
pub fn is_project_id(text: &str) -> bool {
    text.strip_prefix(PROJECT_PREFIX)
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

pub fn projects_dir(harness: &Harness) -> PathBuf {
    harness
        .path("projects")
        .unwrap_or_else(|_| harness.root.join("work/projects"))
}

pub fn project_dir(harness: &Harness, project_id: &str) -> PathBuf {
    projects_dir(harness).join(project_id)
}

// --- Estado ---

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rounds {
    pub decompose: u32,
    pub refine: u32,
    pub analyze: u32,
    pub refine_open: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectState {
    pub id: String,
    pub title: String,
    pub status: String,
    pub created_at: String,
    pub decomposition_hash: Option<String>,
    pub approved_hash: Option<String>,
    pub research: String,
    pub research_reason: Option<String>,
    pub rounds: Rounds,
    pub autonomy: Option<Vec<(String, String)>>,
}

impl ProjectState {
    pub fn load(harness: &Harness, project_id: &str) -> Result<ProjectState> {
        let file = existing_project(harness, project_id)?.join(STATE_FILE);
        let content = fs::read_to_string(&file)
            .with_context(|| format!("não foi possível ler {}", file.display()))?;
        Ok(parse_state(&content))
    }

    /// Regrava o `estado.yml` inteiro, nas chaves e na ordem do template.
    pub fn save(&self, harness: &Harness) -> Result<()> {
        let file = project_dir(harness, &self.id).join(STATE_FILE);
        fs::write(&file, self.render())
            .with_context(|| format!("não foi possível gravar {}", file.display()))
    }

    fn render(&self) -> String {
        let optional = |value: &Option<String>| value.clone().unwrap_or_else(|| "null".into());
        let mut out = format!(
            "id: {}\ntitle: \"{}\"\nstatus: {}\ncreated_at: {}\ndecomposition_hash: {}\n\
             approved_hash: {}\nresearch: {}\nresearch_reason: {}\nrounds:\n  decompose: {}\n  \
             refine: {}\n  analyze: {}\n  refine_open: {}\n",
            self.id,
            yaml_escape(&self.title),
            self.status,
            self.created_at,
            optional(&self.decomposition_hash),
            optional(&self.approved_hash),
            self.research,
            optional(&self.research_reason),
            self.rounds.decompose,
            self.rounds.refine,
            self.rounds.analyze,
            optional(&self.rounds.refine_open.map(|round| round.to_string())),
        );
        match &self.autonomy {
            None => out.push_str("autonomy: null\n"),
            Some(entries) => {
                out.push_str("autonomy:\n");
                for (key, value) in entries {
                    out.push_str(&format!("  {key}: {value}\n"));
                }
            }
        }
        out
    }
}

fn existing_project(harness: &Harness, project_id: &str) -> Result<PathBuf> {
    if !is_project_id(project_id) {
        bail!("ID de projeto inválido: '{project_id}'");
    }
    let dir = project_dir(harness, project_id);
    if !dir.join(STATE_FILE).is_file() {
        bail!("projeto {project_id} não encontrado");
    }
    Ok(dir)
}

fn scalar(value: &str) -> String {
    let value = value.trim();
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        yaml_unescape(&value[1..value.len() - 1])
    } else {
        value.to_string()
    }
}

fn nullable(value: &str) -> Option<String> {
    let value = scalar(value);
    (!value.is_empty() && value != "null").then_some(value)
}

fn parse_state(content: &str) -> ProjectState {
    let mut top: HashMap<String, String> = HashMap::new();
    let mut rounds: HashMap<String, String> = HashMap::new();
    let mut autonomy: Vec<(String, String)> = Vec::new();
    let mut block = String::new();
    for line in content.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if line.starts_with(' ') {
            let entry = (key.trim().to_string(), value.trim().to_string());
            match block.as_str() {
                "rounds" => {
                    rounds.insert(entry.0, entry.1);
                }
                "autonomy" => autonomy.push(entry),
                _ => {}
            }
        } else {
            block = key.trim().to_string();
            top.insert(block.clone(), value.trim().to_string());
        }
    }
    let text = |key: &str| top.get(key).map(|value| scalar(value)).unwrap_or_default();
    let optional = |key: &str| top.get(key).and_then(|value| nullable(value));
    let round = |key: &str| {
        rounds
            .get(key)
            .and_then(|value| value.parse().ok())
            .unwrap_or(0)
    };
    let autonomy_inline = top.get("autonomy").is_some_and(|value| !value.is_empty());
    ProjectState {
        id: text("id"),
        title: text("title"),
        status: text("status"),
        created_at: text("created_at"),
        decomposition_hash: optional("decomposition_hash"),
        approved_hash: optional("approved_hash"),
        research: text("research"),
        research_reason: optional("research_reason"),
        rounds: Rounds {
            decompose: round("decompose"),
            refine: round("refine"),
            analyze: round("analyze"),
            refine_open: rounds
                .get("refine_open")
                .and_then(|value| nullable(value))
                .and_then(|value| value.parse().ok()),
        },
        autonomy: (!autonomy_inline && !autonomy.is_empty()).then_some(autonomy),
    }
}

// --- Specs filhas ---

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildSpec {
    pub id: String,
    pub title: String,
    pub status: String,
    pub path: PathBuf,
}

/// Uma spec no disco, com a precedência do arquivo: refinada (0), arquivada (1), rascunho (2).
struct SpecFile {
    child: ChildSpec,
    parent: Option<String>,
    rank: u8,
}

/// Specs do disco, uma por ID, cada arquivo lido uma única vez.
fn spec_files(harness: &Harness) -> BTreeMap<String, SpecFile> {
    let mut found: BTreeMap<String, SpecFile> = BTreeMap::new();
    let mut keep = |file: SpecFile| {
        let better = found
            .get(&file.child.id)
            .is_none_or(|current| file.rank < current.rank);
        if better {
            found.insert(file.child.id.clone(), file);
        }
    };
    if let Ok(specs_dir) = harness.path("specs") {
        let refined_dir = specs_dir.join(
            config_get(&harness.config_file("specs.yml"), "refined_dir")
                .unwrap_or_else(|_| "refined".into()),
        );
        for path in markdown_files(&specs_dir) {
            let rank = if path.starts_with(&refined_dir) { 0 } else { 2 };
            if let Some(file) = read_spec(&path, rank) {
                keep(file);
            }
        }
    }
    if let Ok(archive) = harness.path("archive") {
        for entry in fs::read_dir(archive).into_iter().flatten().flatten() {
            if let Some(file) = read_spec(&entry.path().join("spec.md"), 1) {
                keep(file);
            }
        }
    }
    found
}

fn read_spec(path: &Path, rank: u8) -> Option<SpecFile> {
    let content = fs::read_to_string(path).ok()?;
    let lines = frontmatter_lines(&content)?;
    let value = |key: &str| front_value(&lines, key);
    let id = value("id").filter(|id| !id.is_empty())?;
    Some(SpecFile {
        child: ChildSpec {
            id,
            title: value("title").unwrap_or_default(),
            status: value("status").unwrap_or_default(),
            path: path.to_path_buf(),
        },
        parent: value("parent").filter(|parent| !parent.is_empty()),
        rank,
    })
}

fn front_value(lines: &[&str], key: &str) -> Option<String> {
    let prefix = format!("{key}:");
    lines
        .iter()
        .find_map(|line| line.strip_prefix(&prefix))
        .map(scalar)
}

/// Arquivos `.md` da pasta e das subpastas.
fn markdown_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in fs::read_dir(&current).into_iter().flatten().flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => pending.push(path),
                Ok(kind) if kind.is_file() && path.extension().is_some_and(|ext| ext == "md") => {
                    files.push(path)
                }
                _ => {}
            }
        }
    }
    files
}

/// Specs com `parent` igual ao projeto, ordenadas por ID (RF-05).
pub fn children(harness: &Harness, project_id: &str) -> Result<Vec<ChildSpec>> {
    Ok(children_of(&spec_files(harness), project_id))
}

fn children_of(specs: &BTreeMap<String, SpecFile>, project_id: &str) -> Vec<ChildSpec> {
    specs
        .values()
        .filter(|file| file.parent.as_deref() == Some(project_id))
        .map(|file| file.child.clone())
        .collect()
}

/// Projeto pai da spec, pelo `parent` do arquivo de maior precedência.
pub fn parent_of(harness: &Harness, spec_id: &str) -> Option<String> {
    spec_files(harness).remove(spec_id)?.parent
}

/// Valor de `parent` do front-matter de uma spec, sem aspas.
pub fn spec_parent(content: &str) -> Option<String> {
    let lines = frontmatter_lines(content)?;
    front_value(&lines, "parent").filter(|parent| !parent.is_empty())
}

/// Tarefas `done` e o total da spec, nas tarefas em andamento e nas arquivadas.
pub fn task_progress(harness: &Harness, spec_id: &str) -> (usize, usize) {
    let mut dirs = Vec::new();
    if let Ok(tasks) = harness.path("tasks") {
        dirs.push(tasks.join(spec_id));
    }
    if let Ok(archive) = harness.path("archive") {
        dirs.push(archive.join(spec_id).join("tasks"));
    }
    let mut done = 0;
    let mut total = 0;
    for dir in dirs.iter().filter(|dir| dir.is_dir()) {
        for entry in task_entries(dir).unwrap_or_default() {
            total += 1;
            if TaskDoc::at(&entry).get("status").is_ok_and(|s| s == "done") {
                done += 1;
            }
        }
    }
    (done, total)
}

// --- Decomposição e pendências ---

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposedSpec {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub objective: String,
    pub boundary: String,
    pub covers: Vec<String>,
    pub depends_on: Vec<String>,
    pub wave: String,
    pub spec: Option<String>,
}

fn cell_list(cell: &str) -> Vec<String> {
    if cell == "-" {
        return Vec::new();
    }
    cell.split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(String::from)
        .collect()
}

/// Linhas da tabela de `## Specs propostas` de `decomposicao.md`, sem a linha de vazio.
pub fn proposed_specs(content: &str) -> Vec<ProposedSpec> {
    let Some(section) = markdown_section(content, "Specs propostas") else {
        return Vec::new();
    };
    markdown_table_rows(&section)
        .iter()
        .filter(|row| markdown_cell(row, 1) != "-")
        .map(|row| {
            let cell = |column| markdown_cell(row, column);
            let spec = cell(9);
            ProposedSpec {
                id: cell(1),
                title: cell(2),
                kind: cell(3),
                objective: cell(4),
                boundary: cell(5),
                covers: cell_list(&cell(6)),
                depends_on: cell_list(&cell(7)),
                wave: cell(8),
                spec: (!spec.is_empty() && spec != "-").then_some(spec),
            }
        })
        .collect()
}

/// Specs citadas na coluna Spec de `decomposicao.md` sem arquivo no disco (CB-12).
pub fn missing_children(harness: &Harness, project_id: &str) -> Result<Vec<String>> {
    Ok(missing_of(harness, project_id, &spec_files(harness)))
}

fn missing_of(
    harness: &Harness,
    project_id: &str,
    specs: &BTreeMap<String, SpecFile>,
) -> Vec<String> {
    let file = project_dir(harness, project_id).join(DECOMPOSITION_FILE);
    let content = fs::read_to_string(file).unwrap_or_default();
    proposed_specs(&content)
        .into_iter()
        .filter_map(|proposed| proposed.spec)
        .filter(|spec| !specs.contains_key(spec))
        .collect()
}

/// Texto das pendências abertas da seção `## Pendências` (linhas cujo `#` não é `-`).
pub fn open_pendencies(content: &str) -> Vec<String> {
    let Some(section) = markdown_section(content, "Pendências") else {
        return Vec::new();
    };
    markdown_table_rows(&section)
        .iter()
        .filter(|row| {
            let number = markdown_cell(row, 1);
            !number.is_empty() && number != "-"
        })
        .map(|row| markdown_cell(row, 2))
        .collect()
}

// --- Hierarquia e rodadas ---

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level {
    pub kind: String,
    pub prefix: String,
    pub dir: String,
    pub scope: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hierarchy {
    pub levels: Vec<Level>,
    pub max_depth: u32,
}

impl Hierarchy {
    pub fn level_of_id(&self, id: &str) -> Option<&Level> {
        let (prefix, _) = id.split_once('-')?;
        self.levels.iter().find(|level| level.prefix == prefix)
    }

    pub fn parent_level(&self, kind: &str) -> Option<&Level> {
        let index = self.levels.iter().position(|level| level.kind == kind)?;
        index.checked_sub(1).map(|parent| &self.levels[parent])
    }
}

fn level(kind: &str, prefix: &str, dir: &str, scope: &str) -> Level {
    Level {
        kind: kind.into(),
        prefix: prefix.into(),
        dir: dir.into(),
        scope: scope.into(),
    }
}

fn default_hierarchy() -> Hierarchy {
    Hierarchy {
        levels: vec![
            level("project", "PRJ", "projects", "global"),
            level("spec", "SPEC", "specs", "global"),
            level("task", "TASK", "tasks", "parent"),
        ],
        max_depth: DEFAULT_MAX_DEPTH,
    }
}

/// Mapa de níveis de `config/hierarchy.yml`; ausente ou ilegível, o mapa embutido (RF-06).
pub fn hierarchy(harness: &Harness) -> Hierarchy {
    fs::read_to_string(harness.config_file(HIERARCHY_FILE))
        .ok()
        .and_then(|content| parse_hierarchy(&content))
        .unwrap_or_else(default_hierarchy)
}

fn parse_hierarchy(content: &str) -> Option<Hierarchy> {
    let mut levels = Vec::new();
    let mut current: HashMap<String, String> = HashMap::new();
    let mut max_depth = None;
    let flush = |current: &mut HashMap<String, String>, levels: &mut Vec<Level>| {
        if current.is_empty() {
            return;
        }
        let get = |key: &str| current.get(key).cloned().unwrap_or_default();
        levels.push(level(
            &get("kind"),
            &get("prefix"),
            &get("dir"),
            &get("scope"),
        ));
        current.clear();
    };
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(value) = line.strip_prefix("max_depth:") {
            max_depth = scalar(value).parse().ok();
            continue;
        }
        let item = trimmed.strip_prefix("- ");
        if item.is_some() {
            flush(&mut current, &mut levels);
        }
        if let Some((key, value)) = item.unwrap_or(trimmed).split_once(':') {
            if line.starts_with(' ') {
                current.insert(key.trim().to_string(), scalar(value));
            }
        }
    }
    flush(&mut current, &mut levels);
    let valid = !levels.is_empty()
        && levels
            .iter()
            .all(|level| !level.kind.is_empty() && !level.prefix.is_empty());
    valid.then(|| Hierarchy {
        levels,
        max_depth: max_depth.unwrap_or(DEFAULT_MAX_DEPTH),
    })
}

/// Teto de rodadas de uma etapa (`project_rounds.<step>`); ausente, não inteiro ou 0: 2.
pub fn project_rounds(harness: &Harness, step: &str) -> u32 {
    config_get(
        &harness.config_file("main.yml"),
        &format!("project_rounds.{step}"),
    )
    .ok()
    .and_then(|value| value.parse().ok())
    .filter(|rounds| *rounds > 0)
    .unwrap_or(DEFAULT_ROUNDS)
}

// --- new ---

fn create(harness: &Harness, title: &str) -> Result<()> {
    let Ok(title) = clean_title(title) else {
        bail!("{NEW_USAGE}");
    };
    let dir = projects_dir(harness);
    let sequences = harness.config_file("sequences.yml");
    let sequence = config_get(&sequences, SEQUENCE_KEY)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|number| *number > 0);
    let number = sequence.unwrap_or(1).max(last_project_number(&dir) + 1);
    let project_id = format!("{PROJECT_PREFIX}-{number:0PROJECT_DIGITS$}");
    let target = dir.join(&project_id);
    if target.exists() {
        bail!("a pasta já existe: {}", target.display());
    }

    let templates = harness
        .path("templates")
        .unwrap_or_else(|_| harness.root.join("templates"))
        .join("project");
    let values = HashMap::from([
        ("PROJECT_ID", project_id.clone()),
        ("PROJECT_TITLE", title.clone()),
        ("PROJECT_TITLE_YAML", yaml_escape(&title)),
        ("DATETIME", utc_datetime()),
    ]);
    let mut rendered = Vec::new();
    for file in PROJECT_FILES {
        let template = templates.join(file);
        let content = fs::read_to_string(&template)
            .with_context(|| format!("template não encontrado: {}", template.display()))?;
        rendered.push((file, render(&content, &values)));
    }
    fs::create_dir_all(&target)
        .with_context(|| format!("não foi possível criar {}", target.display()))?;
    for (file, content) in rendered {
        fs::write(target.join(file), content)?;
    }

    advance_sequence(&sequences, sequence.is_some(), number + 1)?;
    println!("{project_id} criado em {}", target.display());
    Ok(())
}

fn last_project_number(dir: &Path) -> u64 {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            is_project_id(&name)
                .then(|| name[PROJECT_PREFIX.len() + 1..].parse::<u64>().ok())
                .flatten()
        })
        .max()
        .unwrap_or(0)
}

fn advance_sequence(sequences: &Path, has_key: bool, next: u64) -> Result<()> {
    if has_key || config_get(sequences, SEQUENCE_KEY).is_ok() {
        return config_set(sequences, SEQUENCE_KEY, &next.to_string());
    }
    let mut content = fs::read_to_string(sequences).unwrap_or_default();
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str(&format!("{SEQUENCE_KEY}: {next}\n"));
    fs::write(sequences, content)
        .with_context(|| format!("não foi possível gravar {}", sequences.display()))
}

// --- list e status ---

fn project_ids(harness: &Harness) -> Vec<String> {
    let mut ids: Vec<String> = fs::read_dir(projects_dir(harness))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().join(STATE_FILE).is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| is_project_id(name))
        .collect();
    ids.sort();
    ids
}

/// Contagem das filhas por status, na ordem do ciclo da spec e os demais no fim, por nome.
fn status_counts(children: &[ChildSpec]) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for child in children {
        *counts.entry(child.status.clone()).or_default() += 1;
    }
    let mut ordered: Vec<(String, usize)> = SPEC_STATUS_ORDER
        .iter()
        .filter_map(|status| counts.remove(*status).map(|n| (status.to_string(), n)))
        .collect();
    ordered.extend(counts);
    ordered
}

fn children_tasks(harness: &Harness, children: &[ChildSpec]) -> (usize, usize) {
    children
        .iter()
        .map(|child| task_progress(harness, &child.id))
        .fold((0, 0), |(done, total), (d, t)| (done + d, total + t))
}

fn table_cell(value: &str) -> String {
    value.replace('|', "\\|")
}

fn list(harness: &Harness, status_filter: Option<&str>) -> Result<()> {
    if let Some(wanted) = status_filter {
        if !PROJECT_STATUSES.contains(&wanted) {
            bail!(
                "status inválido: '{wanted}'. Use: {}",
                PROJECT_STATUSES.join(", ")
            );
        }
    }
    let specs = spec_files(harness);
    let mut rows = Vec::new();
    for project_id in project_ids(harness) {
        let state = ProjectState::load(harness, &project_id)?;
        if status_filter.is_some_and(|wanted| wanted != state.status) {
            continue;
        }
        let children = children_of(&specs, &project_id);
        let by_status = status_counts(&children)
            .iter()
            .map(|(status, count)| format!("{count} {status}"))
            .collect::<Vec<_>>()
            .join(", ");
        let (done, total) = children_tasks(harness, &children);
        rows.push(format!(
            "| {project_id} | {} | {} | {} | {} | {done} de {total} |",
            table_cell(&state.title),
            state.status,
            children.len(),
            if by_status.is_empty() {
                "-".into()
            } else {
                by_status
            },
        ));
    }
    if rows.is_empty() {
        println!("Nenhum projeto encontrado.");
        return Ok(());
    }
    println!("| ID | Título | Status | Specs | Por status | Tarefas |");
    println!("|---|---|---|---|---|---|");
    for row in rows {
        println!("{row}");
    }
    Ok(())
}

fn status(harness: &Harness, project_id: &str) -> Result<()> {
    let state = ProjectState::load(harness, project_id)?;
    let specs = spec_files(harness);
    let children = children_of(&specs, project_id);
    let mut out = format!(
        "# {project_id}: {}\n\nStatus: {}\n\n## Specs filhas\n\n",
        state.title, state.status
    );
    if children.is_empty() {
        out.push_str("Nenhuma spec filha.\n");
    } else {
        out.push_str("| Status | Specs |\n|---|---|\n");
        for (status, count) in status_counts(&children) {
            out.push_str(&format!("| {status} | {count} |\n"));
        }
    }
    let (done, total) = children_tasks(harness, &children);
    out.push_str(&format!(
        "\nTarefas: {done} de {total} done\n\n## Pendências\n\n"
    ));
    let pendencies = pendencies(harness, project_id, &specs, &children);
    if pendencies.is_empty() {
        out.push_str("Nenhuma pendência aberta.\n");
    } else {
        for pendency in pendencies {
            out.push_str(&format!("- {pendency}\n"));
        }
    }
    print!("{out}");
    Ok(())
}

/// Filhas ausentes, pendências do projeto e pendências de cada filha.
fn pendencies(
    harness: &Harness,
    project_id: &str,
    specs: &BTreeMap<String, SpecFile>,
    children: &[ChildSpec],
) -> Vec<String> {
    let mut out: Vec<String> = missing_of(harness, project_id, specs)
        .into_iter()
        .map(|spec| format!("{spec} citada em {DECOMPOSITION_FILE} não foi encontrada"))
        .collect();
    let brief =
        fs::read_to_string(project_dir(harness, project_id).join(BRIEF_FILE)).unwrap_or_default();
    out.extend(
        open_pendencies(&brief)
            .into_iter()
            .map(|text| format!("{project_id}: {text}")),
    );
    for child in children {
        let content = fs::read_to_string(&child.path).unwrap_or_default();
        out.extend(
            open_pendencies(&content)
                .into_iter()
                .map(|text| format!("{}: {text}", child.id)),
        );
    }
    out
}

// --- Insumos e decomposição ---

pub const RESEARCH_MODES: [&str; 2] = ["informados", "ampliar"];
pub const HISTORY_HEADING: &str = "Histórico de ajustes";
pub const HISTORY_PROPOSAL: &str = "proposta";
pub const HISTORY_ADJUST: &str = "ajuste";
pub const HISTORY_MANUAL: &str = "manual";
const PROPOSED_MARKER: &str = "(specs propostas: ";
const DEFAULT_SPEC_TYPES: [&str; 5] = ["feature", "improvement", "fix", "study", "analysis"];

fn digits_after(text: &str, prefix: &str) -> bool {
    text.strip_prefix(prefix)
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// `(RP-NN, texto)` da tabela de `## Requisitos do projeto`, na ordem.
pub fn project_requirements(brief: &str) -> Vec<(String, String)> {
    let Some(section) = markdown_section(brief, "Requisitos do projeto") else {
        return Vec::new();
    };
    markdown_table_rows(&section)
        .iter()
        .map(|row| (markdown_cell(row, 1), markdown_cell(row, 2)))
        .filter(|(id, _)| digits_after(id, "RP-"))
        .collect()
}

/// Tipos de spec de `config/specs.yml`, ou os cinco padrões.
pub fn spec_types(harness: &Harness) -> Vec<String> {
    match config_list(&harness.config_file("specs.yml"), "types") {
        Ok(types) if !types.is_empty() => types,
        _ => DEFAULT_SPEC_TYPES.iter().map(|t| t.to_string()).collect(),
    }
}

/// IDs sem onda em `plan::waves` (ciclo ou presos a ele), ordenados.
pub fn cyclic_specs(proposed: &[ProposedSpec]) -> Vec<String> {
    let mut seen: Vec<&str> = Vec::new();
    let mut input: Vec<(String, Vec<String>)> = Vec::new();
    for spec in proposed {
        if !seen.contains(&spec.id.as_str()) {
            seen.push(&spec.id);
            input.push((spec.id.clone(), spec.depends_on.clone()));
        }
    }
    let waves = crate::commands::plan::waves(&input);
    let mut cyclic: Vec<String> = input
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| !waves.contains_key(id))
        .collect();
    cyclic.sort();
    cyclic
}

/// Problemas da decomposição, todos de uma vez, sem o `- ` inicial.
pub fn decomposition_problems(brief: &str, decomposition: &str, types: &[String]) -> Vec<String> {
    let proposed = proposed_specs(decomposition);
    let mut problems = Vec::new();
    if proposed.is_empty() {
        problems.push("decomposicao.md não tem specs propostas".to_string());
    }
    let ids: Vec<&str> = proposed.iter().map(|spec| spec.id.as_str()).collect();
    let mut seen: Vec<&str> = Vec::new();
    let mut repeated: Vec<&str> = Vec::new();
    for spec in &proposed {
        if !digits_after(&spec.id, "P-") {
            problems.push(format!(
                "ID de spec proposta inválido: '{}'; use P-NN",
                spec.id
            ));
        }
        if seen.contains(&spec.id.as_str()) {
            if !repeated.contains(&spec.id.as_str()) {
                repeated.push(&spec.id);
                problems.push(format!(
                    "{} aparece mais de uma vez em decomposicao.md",
                    spec.id
                ));
            }
        } else {
            seen.push(&spec.id);
        }
        if !types.contains(&spec.kind) {
            problems.push(format!(
                "{}: tipo '{}' inválido; use {}",
                spec.id,
                spec.kind,
                types.join(", ")
            ));
        }
        for dependency in &spec.depends_on {
            if !ids.contains(&dependency.as_str()) {
                problems.push(format!(
                    "{} depende de {dependency}, que não está na decomposição",
                    spec.id
                ));
            }
        }
    }
    let cyclic = cyclic_specs(&proposed);
    if !cyclic.is_empty() {
        problems.push(format!(
            "dependência circular entre as specs propostas: {}",
            cyclic.join(", ")
        ));
    }
    for (requirement, _) in project_requirements(brief) {
        if !proposed
            .iter()
            .any(|spec| spec.covers.contains(&requirement))
        {
            problems.push(format!(
                "{requirement} não é coberto por nenhuma spec proposta"
            ));
        }
    }
    problems
}

fn read_project_file(dir: &Path, file: &str) -> Result<String> {
    let path = dir.join(file);
    fs::read_to_string(&path).with_context(|| format!("não foi possível ler {}", path.display()))
}

/// Problemas da decomposição do projeto, lendo `projeto.md` e `decomposicao.md`.
pub fn decomposition_errors(harness: &Harness, project_id: &str) -> Result<Vec<String>> {
    let dir = existing_project(harness, project_id)?;
    let brief = read_project_file(&dir, BRIEF_FILE)?;
    let decomposition = read_project_file(&dir, DECOMPOSITION_FILE)?;
    Ok(decomposition_problems(
        &brief,
        &decomposition,
        &spec_types(harness),
    ))
}

/// SHA-256 dos bytes de `decomposicao.md`.
pub fn decomposition_hash(harness: &Harness, project_id: &str) -> Result<String> {
    let dir = existing_project(harness, project_id)?;
    let path = dir.join(DECOMPOSITION_FILE);
    let bytes =
        fs::read(&path).with_context(|| format!("não foi possível ler {}", path.display()))?;
    Ok(sha256_hex(&bytes))
}

/// IDs da última linha do histórico com `(specs propostas: ...)`.
pub fn recorded_proposed_ids(brief: &str) -> Option<Vec<String>> {
    let section = markdown_section(brief, HISTORY_HEADING)?;
    markdown_table_rows(&section).iter().rev().find_map(|row| {
        let summary = markdown_cell(row, 4);
        let summary = summary.strip_suffix(')')?;
        let start = summary.rfind(PROPOSED_MARKER)? + PROPOSED_MARKER.len();
        Some(cell_list(&summary[start..]))
    })
}

/// Grava uma linha no histórico de `projeto.md` e devolve o número dela.
pub fn append_history(
    harness: &Harness,
    project_id: &str,
    origin: &str,
    summary: &str,
) -> Result<u64> {
    let dir = existing_project(harness, project_id)?;
    let path = dir.join(BRIEF_FILE);
    let content = read_project_file(&dir, BRIEF_FILE)?;
    let heading = format!("## {HISTORY_HEADING}");
    let Some(section) = markdown_section(&content, HISTORY_HEADING) else {
        bail!("seção ausente: '{heading}' em {BRIEF_FILE}; nada foi registrado");
    };
    let number = markdown_table_rows(&section).len() as u64 + 1;
    let row = format!(
        "| {number} | {} | {origin} | {} |",
        utc_date(),
        table_cell(summary)
    );
    let mut lines: Vec<String> = content.lines().map(String::from).collect();
    let start = lines
        .iter()
        .position(|line| line.trim_end() == heading)
        .context("seção do histórico não encontrada")?;
    let end = lines[start + 1..]
        .iter()
        .position(|line| line.starts_with("## "))
        .map_or(lines.len(), |offset| start + 1 + offset);
    let at = lines[start + 1..end]
        .iter()
        .rposition(|line| line.starts_with('|'))
        .map_or(start + 1, |offset| start + 2 + offset);
    lines.insert(at, row);
    let mut out = lines.join("\n");
    if content.ends_with('\n') {
        out.push('\n');
    }
    fs::write(&path, out).with_context(|| format!("não foi possível gravar {}", path.display()))?;
    Ok(number)
}

fn problem_lines(problems: &[String]) -> String {
    problems
        .iter()
        .map(|problem| format!("- {problem}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn current_ids(harness: &Harness, project_id: &str) -> Result<Vec<String>> {
    let dir = existing_project(harness, project_id)?;
    let content = read_project_file(&dir, DECOMPOSITION_FILE)?;
    Ok(proposed_specs(&content)
        .into_iter()
        .map(|spec| spec.id)
        .collect())
}

fn research(harness: &Harness, project_id: &str, mode: &str, reason: Option<&str>) -> Result<()> {
    if mode != RESEARCH_MODES[1] {
        bail!("modo de pesquisa inválido: '{mode}'; só 'ampliar' é aceito (o padrão é informados)");
    }
    let reason = reason.map(str::trim).unwrap_or("");
    if reason.is_empty() {
        bail!("o modo ampliar exige --motivo com a frase do usuário");
    }
    let mut state = ProjectState::load(harness, project_id)?;
    if state.status != "draft" && state.status != "proposed" {
        bail!(
            "o projeto {project_id} está com status '{}'; o modo de pesquisa só muda em draft ou proposed",
            state.status
        );
    }
    state.research = RESEARCH_MODES[1].to_string();
    state.research_reason = Some(reason.to_string());
    state.save(harness)?;
    println!("{project_id}: modo de pesquisa ampliar, motivo: {reason}");
    Ok(())
}

fn validate(harness: &Harness, project_id: &str) -> Result<()> {
    let problems = decomposition_errors(harness, project_id)?;
    if !problems.is_empty() {
        bail!(
            "a decomposição de {project_id} tem problemas:\n{}",
            problem_lines(&problems)
        );
    }
    let count = current_ids(harness, project_id)?.len();
    println!("Decomposição de {project_id} válida: {count} specs propostas.");
    Ok(())
}

fn mark_proposed(harness: &Harness, project_id: &str) -> Result<()> {
    let mut state = ProjectState::load(harness, project_id)?;
    if state.status != "draft" {
        bail!(
            "o projeto {project_id} está com status '{}'; só um projeto em draft é proposto",
            state.status
        );
    }
    let problems = decomposition_errors(harness, project_id)?;
    if !problems.is_empty() {
        bail!(
            "a decomposição de {project_id} tem problemas; o projeto continua em draft:\n{}",
            problem_lines(&problems)
        );
    }
    let ids = current_ids(harness, project_id)?;
    let summary = format!(
        "Decomposição proposta com {} specs {PROPOSED_MARKER}{})",
        ids.len(),
        ids.join(", ")
    );
    append_history(harness, project_id, HISTORY_PROPOSAL, &summary)?;
    state.status = "proposed".to_string();
    state.decomposition_hash = Some(decomposition_hash(harness, project_id)?);
    state.save(harness)?;
    println!(
        "{project_id} proposto: {} specs propostas; hash de decomposicao.md gravado.",
        ids.len()
    );
    Ok(())
}

fn require_adjustable(state: &ProjectState) -> Result<()> {
    if state.status != "proposed" && state.status != "approved" {
        bail!(
            "o projeto {} está com status '{}'; só a decomposição de um projeto em proposed ou approved tem ajuste registrado",
            state.id,
            state.status
        );
    }
    Ok(())
}

/// O resumo cita o ID como palavra inteira (IDs têm hífen e dígitos).
fn cites(summary: &str, id: &str) -> bool {
    summary
        .split(|c: char| !(c.is_alphanumeric() || c == '-'))
        .any(|word| word == id)
}

fn adjust_record(harness: &Harness, project_id: &str, summary: Option<&str>) -> Result<()> {
    let summary = summary.map(str::trim).unwrap_or("");
    if summary.is_empty() || summary.contains('\n') {
        bail!("informe o resumo do ajuste. Uso: vostok project adjust record PRJ-NNN \"<resumo>\"");
    }
    let mut state = ProjectState::load(harness, project_id)?;
    require_adjustable(&state)?;
    let problems = decomposition_errors(harness, project_id)?;
    if !problems.is_empty() {
        bail!(
            "a decomposição de {project_id} tem problemas; nenhum ajuste registrado:\n{}",
            problem_lines(&problems)
        );
    }
    let ids = current_ids(harness, project_id)?;
    let brief = read_project_file(&existing_project(harness, project_id)?, BRIEF_FILE)?;
    if let Some(previous) = recorded_proposed_ids(&brief) {
        let missing: Vec<String> = previous
            .into_iter()
            .filter(|id| !ids.contains(id) && !cites(summary, id))
            .collect();
        if !missing.is_empty() {
            bail!(
                "o ajuste muda IDs de specs propostas não citados no resumo: {}; os IDs P-NN são estáveis: cite no resumo o ID removido ou renumerado",
                missing.join(", ")
            );
        }
    }
    let number = append_history(
        harness,
        project_id,
        HISTORY_ADJUST,
        &format!("{summary} {PROPOSED_MARKER}{})", ids.join(", ")),
    )?;
    state.decomposition_hash = Some(decomposition_hash(harness, project_id)?);
    state.save(harness)?;
    println!("Ajuste {number} registrado em {project_id}: {summary}");
    Ok(())
}

fn adjust_record_manual(harness: &Harness, project_id: &str) -> Result<()> {
    let mut state = ProjectState::load(harness, project_id)?;
    require_adjustable(&state)?;
    let hash = decomposition_hash(harness, project_id)?;
    if state.decomposition_hash.as_deref() == Some(hash.as_str()) {
        println!("Nenhuma edição manual.");
        return Ok(());
    }
    let ids = current_ids(harness, project_id)?;
    let number = append_history(
        harness,
        project_id,
        HISTORY_MANUAL,
        &format!(
            "Edição manual de {DECOMPOSITION_FILE} {PROPOSED_MARKER}{})",
            ids.join(", ")
        ),
    )?;
    state.decomposition_hash = Some(hash);
    state.save(harness)?;
    println!("Ajuste manual {number} registrado em {project_id}.");
    let problems = decomposition_errors(harness, project_id)?;
    if !problems.is_empty() {
        println!("Problemas de validação:\n{}", problem_lines(&problems));
    }
    Ok(())
}
