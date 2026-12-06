//! Comandos `project`: projetos acima da spec (SPEC-098). Um projeto é uma pasta em
//! `paths.projects` com o estado e os documentos da decomposição; as specs filhas não ficam
//! registradas nele e são achadas pelo `parent` do front-matter de cada spec (RN-01).

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::Subcommand;

use crate::commands::loops::{self, Counters, Observation, Scope, Signal, Target};
use crate::commands::spec::{self, frontmatter_put};
use crate::commands::task::{task_entries, TaskDoc};
use crate::harness::Harness;
use crate::support::{
    clean_title, config_get, config_list, config_set, frontmatter_get, frontmatter_lines,
    markdown_cell, markdown_section, markdown_table_rows, render, sha256_hex, utc_date,
    utc_datetime, yaml_escape, yaml_unescape,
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
pub const SPEC_CANCELLED: &str = "cancelled";
const DEFAULT_ROUNDS: u32 = 2;
const DEFAULT_MAX_DEPTH: u32 = 5;
const HIERARCHY_FILE: &str = "hierarchy.yml";
const APPROVE_GATE: &str = "project-approve";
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
    /// Aprova a decomposição e cria as specs draft do projeto.
    Approve { project_id: String },
    /// Vincula ao projeto uma spec em draft, refined ou approved.
    Attach { project_id: String, spec_id: String },
    /// Retira a spec do projeto, com o motivo.
    Detach {
        project_id: String,
        spec_id: String,
        #[arg(long, allow_hyphen_values = true)]
        motivo: String,
    },
    /// Ajustes da decomposição.
    #[command(subcommand)]
    Adjust(ProjectAdjustCommand),
    /// Registra uma rodada da etapa do projeto, com o teto de project_rounds e a convergência das perguntas abertas.
    Round {
        project_id: String,
        step: String,
        #[arg(long)]
        abertas: Option<u32>,
    },
    /// Mostra a ordem das specs do projeto em ondas, pelas dependências da decomposição.
    Plan { project_id: String },
    /// Cruza as specs filhas e lista os achados, sem alterar os documentos; cada execução é uma rodada.
    Analyze { project_id: String },
    /// Marca o projeto como clear quando nada falta.
    MarkClear { project_id: String },
    /// Fecha o projeto com todas as specs filhas arquivadas.
    Close { project_id: String },
    /// Move o projeto fechado para a pasta de arquivo.
    Archive { project_id: String },
    /// Aval de condução do projeto.
    #[command(subcommand)]
    Autonomy(ProjectAutonomyCommand),
}

#[derive(Debug, Subcommand)]
pub enum ProjectAutonomyCommand {
    /// Dá o aval ao projeto clear e a cada spec filha.
    Grant {
        project_id: String,
        #[arg(long)]
        ate: String,
        #[arg(long, allow_hyphen_values = true)]
        motivo: String,
    },
    /// Revoga o aval do projeto e o de cada spec filha.
    Revoke {
        project_id: String,
        #[arg(long, allow_hyphen_values = true)]
        motivo: String,
    },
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
        ProjectCommand::Approve { project_id } => approve(&harness, &project_id),
        ProjectCommand::Attach {
            project_id,
            spec_id,
        } => attach(&harness, &project_id, &spec_id),
        ProjectCommand::Detach {
            project_id,
            spec_id,
            motivo,
        } => detach(&harness, &project_id, &spec_id, &motivo),
        ProjectCommand::Adjust(ProjectAdjustCommand::Record {
            project_id,
            summary,
        }) => adjust_record(&harness, &project_id, summary.as_deref()),
        ProjectCommand::Adjust(ProjectAdjustCommand::RecordManual { project_id }) => {
            adjust_record_manual(&harness, &project_id)
        }
        ProjectCommand::Round {
            project_id,
            step,
            abertas,
        } => round(&harness, &project_id, &step, abertas),
        ProjectCommand::Plan { project_id } => plan(&harness, &project_id),
        ProjectCommand::Analyze { project_id } => analyze(&harness, &project_id),
        ProjectCommand::MarkClear { project_id } => mark_clear(&harness, &project_id),
        ProjectCommand::Close { project_id } => close(&harness, &project_id),
        ProjectCommand::Archive { project_id } => archive(&harness, &project_id),
        ProjectCommand::Autonomy(ProjectAutonomyCommand::Grant {
            project_id,
            ate,
            motivo,
        }) => autonomy_grant(&harness, &project_id, &ate, &motivo),
        ProjectCommand::Autonomy(ProjectAutonomyCommand::Revoke { project_id, motivo }) => {
            autonomy_revoke(&harness, &project_id, &motivo)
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
        read_state(&existing_project(harness, project_id)?.join(STATE_FILE))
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

fn read_state(file: &Path) -> Result<ProjectState> {
    let content = fs::read_to_string(file)
        .with_context(|| format!("não foi possível ler {}", file.display()))?;
    Ok(parse_state(&content))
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
    pub cancel_reason: Option<String>,
}

impl ChildSpec {
    pub fn is_cancelled(&self) -> bool {
        self.status == SPEC_CANCELLED
    }
}

/// Uma spec no disco, com a precedência do arquivo: refinada (0), arquivada (1), rascunho (2).
struct SpecFile {
    child: ChildSpec,
    parent: Option<String>,
    rank: u8,
}

/// Specs do disco, uma por ID, cada arquivo lido uma única vez.
fn disk_specs(harness: &Harness) -> BTreeMap<String, SpecFile> {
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
            cancel_reason: value("cancel_reason").filter(|reason| !reason.is_empty()),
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
    Ok(children_of(&disk_specs(harness), project_id))
}

fn children_of(specs: &BTreeMap<String, SpecFile>, project_id: &str) -> Vec<ChildSpec> {
    specs
        .values()
        .filter(|file| file.parent.as_deref() == Some(project_id))
        .map(|file| file.child.clone())
        .collect()
}

pub fn cancelled_children(harness: &Harness, project_id: &str) -> Result<Vec<ChildSpec>> {
    Ok(children(harness, project_id)?
        .into_iter()
        .filter(ChildSpec::is_cancelled)
        .collect())
}

fn active(children: &[ChildSpec]) -> Vec<ChildSpec> {
    children
        .iter()
        .filter(|child| !child.is_cancelled())
        .cloned()
        .collect()
}

/// Projeto pai da spec, pelo `parent` do arquivo de maior precedência.
pub fn parent_of(harness: &Harness, spec_id: &str) -> Option<String> {
    disk_specs(harness).remove(spec_id)?.parent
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
    Ok(missing_of(harness, project_id, &disk_specs(harness)))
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

fn reopened_of(
    harness: &Harness,
    project_id: &str,
    specs: &BTreeMap<String, SpecFile>,
) -> Vec<String> {
    let file = project_dir(harness, project_id).join(DECOMPOSITION_FILE);
    let content = fs::read_to_string(file).unwrap_or_default();
    proposed_specs(&content)
        .into_iter()
        .filter_map(|proposed| {
            let spec = proposed.spec.clone()?;
            let cancelled = specs.get(&spec)?.child.is_cancelled();
            cancelled.then(|| {
                format!(
                    "{} volta a ficar pendente: {spec} foi cancelada",
                    proposed.id
                )
            })
        })
        .collect()
}

pub fn reopened_pendencies(harness: &Harness, project_id: &str) -> Result<Vec<String>> {
    Ok(reopened_of(harness, project_id, &disk_specs(harness)))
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
    let mut states = Vec::new();
    for project_id in project_ids(harness) {
        reopen_if_changed(harness, &project_id)?;
        states.push(ProjectState::load(harness, &project_id)?);
    }
    for project_id in archived_ids(harness) {
        let file = archive_dir(harness).join(&project_id).join(STATE_FILE);
        states.push(read_state(&file)?);
    }
    states.sort_by(|a, b| a.id.cmp(&b.id));
    let specs = disk_specs(harness);
    let mut rows = Vec::new();
    for state in states {
        let project_id = state.id.clone();
        if status_filter.is_some_and(|wanted| wanted != state.status) {
            continue;
        }
        let children = active(&children_of(&specs, &project_id));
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

fn cancelled_section(cancelled: &[&ChildSpec]) -> String {
    let mut section = String::from("\n## Canceladas\n\n| ID | Título | Motivo |\n|---|---|---|\n");
    for child in cancelled {
        let reason = child.cancel_reason.as_deref().unwrap_or("-");
        section.push_str(&format!(
            "| {} | {} | {} |\n",
            child.id,
            table_cell(&child.title),
            table_cell(reason)
        ));
    }
    section
}

fn archive_dir(harness: &Harness) -> PathBuf {
    harness
        .path("archive")
        .unwrap_or_else(|_| harness.root.join("work/.archive"))
}

fn archived_ids(harness: &Harness) -> Vec<String> {
    let mut ids: Vec<String> = fs::read_dir(archive_dir(harness))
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

fn status(harness: &Harness, project_id: &str) -> Result<()> {
    if project_dir(harness, project_id).join(STATE_FILE).is_file() {
        reopen_if_changed(harness, project_id)?;
    }
    let state = ProjectState::load(harness, project_id)?;
    let specs = disk_specs(harness);
    let all = children_of(&specs, project_id);
    let children = active(&all);
    let cancelled: Vec<&ChildSpec> = all.iter().filter(|child| child.is_cancelled()).collect();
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
    out.push_str(&format!("\nTarefas: {done} de {total} done\n"));
    if !cancelled.is_empty() {
        out.push_str(&cancelled_section(&cancelled));
    }
    out.push_str("\n## Ordem das specs\n\n");
    for line in order_section(harness, project_id)? {
        out.push_str(&format!("{line}\n"));
    }
    out.push_str("\n## Pendências\n\n");
    let pendencies = pendencies(harness, project_id, &specs, &children);
    if pendencies.is_empty() {
        out.push_str("Nenhuma pendência aberta.\n");
    } else {
        for pendency in pendencies {
            out.push_str(&format!("- {pendency}\n"));
        }
    }
    out.push_str("\n## Aval\n\n");
    out.push_str(&autonomy_section(harness, project_id, &children)?);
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
    out.extend(reopened_of(harness, project_id, specs));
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
pub const HISTORY_APPROVAL: &str = "aprovação";
pub const HISTORY_ATTACH: &str = "vínculo";
pub const HISTORY_DETACH: &str = "retirada";
pub const HISTORY_CLEAR: &str = "clear";
pub const HISTORY_REOPEN: &str = "reabertura";
pub const HISTORY_CLOSE: &str = "fechamento";
const CLEAR_MARKER: &str = "(contratos: ";
const CLEAR_MARKER_MIDDLE: &str = ", specs filhas: ";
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

/// Acrescenta o bloco de voltas, separado por uma linha vazia, ao fim da mensagem de erro.
fn with_loops_block(message: String, block: String) -> String {
    if block.is_empty() {
        message
    } else {
        format!("{message}\n\n{}", block.trim_end())
    }
}

/// Soma as recusas seguidas do `project validate` e devolve o bloco de voltas, se houver.
fn count_validation(harness: &Harness, project_id: &str, refused: Option<usize>) -> String {
    let scope = Scope::Project(project_id.to_string());
    let target = Target::Project(project_id.to_string());
    let mut counters = Counters::open(harness, &scope);
    let key = loops::counter_key(Signal::RejectedValidation, &target);
    let Some(problems) = refused else {
        counters.reset(&key);
        counters.save();
        return String::new();
    };
    let count = counters.streak(&key, "recusada");
    counters.save();
    let found = loops::observe(
        harness,
        &scope,
        Observation {
            signal: Signal::RejectedValidation,
            target,
            signature: loops::signature(&["validacao-recusada", project_id]),
            count,
            detail: format!(
                "project validate recusado {count} vezes seguidas: {problems} problemas"
            ),
        },
    );
    loops::block_for(harness, &scope, &found.into_iter().collect::<Vec<_>>())
}

/// Soma as aprovações repetidas e devolve o bloco de voltas; a primeira repetição conta 2.
fn count_repeated_approve(harness: &Harness, project_id: &str, status: &str) -> String {
    let scope = Scope::Project(project_id.to_string());
    let target = Target::Gate(APPROVE_GATE.to_string());
    let mut counters = Counters::open(harness, &scope);
    let count = counters.tally(&loops::counter_key(Signal::ReopenedCycle, &target)) + 1;
    counters.save();
    let found = loops::record(
        harness,
        &scope,
        Observation {
            signal: Signal::ReopenedCycle,
            target,
            signature: loops::signature(&[APPROVE_GATE, project_id]),
            count,
            detail: format!("project approve repetido com o projeto em {status}"),
        },
    );
    loops::block_for(harness, &scope, &found.into_iter().collect::<Vec<_>>())
}

fn validate(harness: &Harness, project_id: &str) -> Result<()> {
    let problems = decomposition_errors(harness, project_id)?;
    if !problems.is_empty() {
        let block = count_validation(harness, project_id, Some(problems.len()));
        bail!(with_loops_block(
            format!(
                "a decomposição de {project_id} tem problemas:\n{}",
                problem_lines(&problems)
            ),
            block
        ));
    }
    count_validation(harness, project_id, None);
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

// --- Aprovação e vínculo das specs ---

/// Reescreve só a linha de `## Specs propostas` do `P-NN`, com a coluna Spec preenchida.
pub fn set_spec_column(decomposition: &str, proposed_id: &str, spec_id: &str) -> String {
    let mut inside = false;
    let mut out = String::new();
    for raw in decomposition.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\n', '\r']);
        if line.starts_with("## ") {
            inside = line.trim_end() == "## Specs propostas";
        }
        if inside && line.starts_with('|') && markdown_cell(line, 1) == proposed_id {
            let cells: Vec<String> = (1..=8).map(|column| markdown_cell(line, column)).collect();
            out.push_str(&format!("| {} | {spec_id} |", cells.join(" | ")));
            out.push_str(&raw[line.len()..]);
        } else {
            out.push_str(raw);
        }
    }
    out
}

/// Texto da seção `## Contexto` da spec filha.
pub fn draft_context(
    project_id: &str,
    proposed: &ProposedSpec,
    requirements: &[(String, String)],
    spec_ids: &BTreeMap<String, String>,
) -> String {
    let covers = if proposed.covers.is_empty() {
        "nenhum".to_string()
    } else {
        proposed
            .covers
            .iter()
            .map(|rp| match requirements.iter().find(|(id, _)| id == rp) {
                Some((_, text)) => format!("{rp} ({text})"),
                None => rp.clone(),
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let depends = if proposed.depends_on.is_empty() {
        "nenhuma".to_string()
    } else {
        proposed
            .depends_on
            .iter()
            .map(|id| match spec_ids.get(id) {
                Some(spec) => format!("{id} ({spec})"),
                None => id.clone(),
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    [
        format!(
            "Spec do projeto {project_id} ({}), criada na aprovação da decomposição.",
            proposed.id
        ),
        String::new(),
        format!("- Tipo proposto: {}", proposed.kind),
        format!("- Objetivo: {}", proposed.objective),
        format!("- Fora do escopo: {}", proposed.boundary),
        format!("- Requisitos do projeto cobertos: {covers}"),
        format!("- Depende de: {depends}"),
        format!("- Onda proposta: {}", proposed.wave),
    ]
    .join("\n")
}

/// Arquivos da spec: refinada, arquivada e demais, nessa ordem; vazio sem a spec.
pub fn spec_files(harness: &Harness, spec_id: &str) -> Result<Vec<PathBuf>> {
    let has_id = |path: &Path| {
        frontmatter_get(path, "id")
            .map(|id| id.trim_matches('"') == spec_id)
            .unwrap_or(false)
    };
    let mut refined = Vec::new();
    let mut others = Vec::new();
    if let Ok(specs_dir) = harness.path("specs") {
        let refined_dir = specs_dir.join(
            config_get(&harness.config_file("specs.yml"), "refined_dir")
                .unwrap_or_else(|_| "refined".into()),
        );
        let mut files = markdown_files(&specs_dir);
        files.sort();
        for path in files.into_iter().filter(|path| has_id(path)) {
            if path.starts_with(&refined_dir) {
                refined.push(path);
            } else {
                others.push(path);
            }
        }
    }
    let mut found = refined;
    if let Ok(archive) = harness.path("archive") {
        let path = archive.join(spec_id).join("spec.md");
        if path.is_file() {
            found.push(path);
        }
    }
    found.extend(others);
    Ok(found)
}

/// IDs de spec retirados do projeto com motivo, na ordem e sem repetir.
pub fn detached_specs(brief: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let Some(section) = markdown_section(brief, HISTORY_HEADING) else {
        return ids;
    };
    for row in markdown_table_rows(&section) {
        if markdown_cell(&row, 3) != HISTORY_DETACH {
            continue;
        }
        let summary = markdown_cell(&row, 4);
        if let Some((id, _)) = summary.split_once(" saiu do projeto") {
            let id = id.trim().to_string();
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    ids
}

/// Cria a spec em draft rodando o próprio binário com `spec new`.
fn create_draft_spec(harness: &Harness, title: &str) -> Result<(String, PathBuf)> {
    let dir = harness.root.parent().unwrap_or(&harness.root);
    let exe = std::env::current_exe().context("não foi possível achar o executável do vostok")?;
    let output = std::process::Command::new(exe)
        .args(["spec", "new", title])
        .current_dir(dir)
        .env("PWD", dir)
        .output()
        .with_context(|| format!("vostok spec new falhou para '{title}'"))?;
    if !output.status.success() {
        bail!(
            "vostok spec new falhou para '{title}': {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .find_map(|line| {
            let (id, path) = line.split_once(" criada em ")?;
            Some((id.trim().to_string(), PathBuf::from(path.trim())))
        })
        .with_context(|| format!("vostok spec new não informou a spec criada para '{title}'"))
}

/// Troca o conteúdo de `## Contexto` por `body`, ou acrescenta a seção no fim.
fn replace_context(content: &str, body: &str) -> String {
    let lines: Vec<&str> = content.lines().collect();
    let Some(start) = lines
        .iter()
        .position(|line| line.trim_end() == "## Contexto")
    else {
        let mut out = content.to_string();
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!("\n## Contexto\n\n{body}\n"));
        return out;
    };
    let end = lines[start + 1..]
        .iter()
        .position(|line| line.starts_with("## "))
        .map_or(lines.len(), |offset| start + 1 + offset);
    let mut out: Vec<String> = lines[..=start].iter().map(|l| l.to_string()).collect();
    out.push(String::new());
    out.push(body.to_string());
    out.push(String::new());
    out.extend(lines[end..].iter().map(|l| l.to_string()));
    let mut text = out.join("\n");
    if content.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// Apaga do front-matter a linha que começa por `<key>:`.
fn frontmatter_remove(path: &Path, key: &str) -> Result<()> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("não foi possível ler {}", path.display()))?;
    let prefix = format!("{key}:");
    let mut inside = false;
    let mut out = String::new();
    for (index, raw) in content.split_inclusive('\n').enumerate() {
        let line = raw.trim_end_matches(['\n', '\r']);
        if index == 0 && line == "---" {
            inside = true;
        } else if inside && line == "---" {
            inside = false;
        } else if inside && line.starts_with(&prefix) {
            continue;
        }
        out.push_str(raw);
    }
    fs::write(path, out).with_context(|| format!("não foi possível gravar {}", path.display()))
}

fn approve(harness: &Harness, project_id: &str) -> Result<()> {
    let mut state = ProjectState::load(harness, project_id)?;
    if state.status != "proposed" {
        let block = if state.status == "draft" {
            String::new()
        } else {
            count_repeated_approve(harness, project_id, &state.status)
        };
        bail!(with_loops_block(
            format!(
                "o projeto {project_id} está com status '{}'; só um projeto em proposed é aprovado",
                state.status
            ),
            block
        ));
    }
    if state.decomposition_hash.as_deref()
        != Some(decomposition_hash(harness, project_id)?.as_str())
    {
        bail!(
            "{DECOMPOSITION_FILE} de {project_id} tem edição manual sem registro; registre com vostok project adjust record-manual {project_id}"
        );
    }
    let problems = decomposition_errors(harness, project_id)?;
    if !problems.is_empty() {
        bail!(
            "a decomposição de {project_id} tem problemas; o projeto continua em proposed:\n{}",
            problem_lines(&problems)
        );
    }
    let dir = existing_project(harness, project_id)?;
    let decomposition_path = dir.join(DECOMPOSITION_FILE);
    let proposed = proposed_specs(&read_project_file(&dir, DECOMPOSITION_FILE)?);
    let mut spec_ids: BTreeMap<String, String> = proposed
        .iter()
        .filter_map(|item| Some((item.id.clone(), item.spec.clone()?)))
        .collect();
    let mut created: Vec<(String, PathBuf)> = Vec::new();
    for item in proposed.iter().filter(|item| item.spec.is_none()) {
        let (spec_id, path) = create_draft_spec(harness, &item.title)?;
        frontmatter_put(&path, "parent", project_id)?;
        let text = read_project_file(&dir, DECOMPOSITION_FILE)?;
        fs::write(
            &decomposition_path,
            set_spec_column(&text, &item.id, &spec_id),
        )
        .with_context(|| format!("não foi possível gravar {}", decomposition_path.display()))?;
        state.decomposition_hash = Some(decomposition_hash(harness, project_id)?);
        state.save(harness)?;
        println!("{} → {spec_id} criada em {}", item.id, path.display());
        spec_ids.insert(item.id.clone(), spec_id);
        created.push((item.id.clone(), path));
    }
    let requirements = project_requirements(&read_project_file(&dir, BRIEF_FILE)?);
    for (proposed_id, path) in &created {
        let Some(item) = proposed.iter().find(|item| &item.id == proposed_id) else {
            continue;
        };
        let body = draft_context(project_id, item, &requirements, &spec_ids);
        let content = fs::read_to_string(path)
            .with_context(|| format!("não foi possível ler {}", path.display()))?;
        fs::write(path, replace_context(&content, &body))
            .with_context(|| format!("não foi possível gravar {}", path.display()))?;
    }
    let pairs: Vec<String> = proposed
        .iter()
        .filter_map(|item| Some(format!("{} → {}", item.id, spec_ids.get(&item.id)?)))
        .collect();
    append_history(
        harness,
        project_id,
        HISTORY_APPROVAL,
        &format!("Decomposição aprovada: {}", pairs.join(", ")),
    )?;
    let hash = decomposition_hash(harness, project_id)?;
    state.status = "approved".to_string();
    state.approved_hash = Some(hash.clone());
    state.decomposition_hash = Some(hash);
    state.save(harness)?;
    println!(
        "{project_id} aprovado: {} specs criadas em draft; {DECOMPOSITION_FILE} mantido.",
        created.len()
    );
    Ok(())
}

fn require_open(state: &ProjectState) -> Result<()> {
    if state.status == "closed" || state.status == "archived" {
        bail!(
            "o projeto {} está com status '{}'; specs só entram ou saem de um projeto aberto",
            state.id,
            state.status
        );
    }
    Ok(())
}

fn attach(harness: &Harness, project_id: &str, spec_id: &str) -> Result<()> {
    let state = ProjectState::load(harness, project_id)?;
    require_open(&state)?;
    let files = spec_files(harness, spec_id)?;
    let Some(first) = files.first() else {
        bail!("spec {spec_id} não encontrada");
    };
    let status = frontmatter_get(first, "status")?;
    let status = status.trim_matches('"');
    if !["draft", "refined", "approved"].contains(&status) {
        bail!(
            "a spec {spec_id} está com status '{status}'; só specs em draft, refined ou approved entram num projeto"
        );
    }
    match parent_of(harness, spec_id) {
        Some(parent) if parent == project_id => bail!("{spec_id} já pertence a {project_id}"),
        Some(other) => bail!(
            "{spec_id} já pertence a {other}; retire-a com vostok project detach {other} {spec_id}"
        ),
        None => {}
    }
    for file in &files {
        frontmatter_put(file, "parent", project_id)?;
    }
    append_history(
        harness,
        project_id,
        HISTORY_ATTACH,
        &format!("{spec_id} entrou no projeto"),
    )?;
    println!("{spec_id} vinculada a {project_id}.");
    reopen_if_changed(harness, project_id)?;
    Ok(())
}

fn detach(harness: &Harness, project_id: &str, spec_id: &str, reason: &str) -> Result<()> {
    let reason = reason.trim();
    if reason.is_empty() {
        bail!("informe o motivo da retirada com --motivo");
    }
    let state = ProjectState::load(harness, project_id)?;
    require_open(&state)?;
    let files = spec_files(harness, spec_id)?;
    if files.is_empty() {
        bail!("spec {spec_id} não encontrada");
    }
    if parent_of(harness, spec_id).as_deref() != Some(project_id) {
        bail!("{spec_id} não pertence a {project_id}");
    }
    for file in &files {
        frontmatter_remove(file, "parent")?;
    }
    append_history(
        harness,
        project_id,
        HISTORY_DETACH,
        &format!("{spec_id} saiu do projeto: {reason}"),
    )?;
    println!("{spec_id} retirada de {project_id}: {reason}");
    reopen_if_changed(harness, project_id)?;
    Ok(())
}

// --- Rodadas e ordem das specs ---

pub const ROUND_STEPS: [&str; 3] = ["decompose", "refine", "analyze"];

/// Contadores depois da próxima rodada de `step`, conferindo a etapa, o `--abertas`, o teto e
/// a convergência das perguntas abertas, nessa ordem (RF-15, RF-16).
pub fn next_round(
    rounds: &Rounds,
    step: &str,
    ceiling: u32,
    open: Option<u32>,
) -> std::result::Result<Rounds, String> {
    if !ROUND_STEPS.contains(&step) {
        return Err(format!(
            "etapa inválida: '{step}'. Use: {}",
            ROUND_STEPS.join(", ")
        ));
    }
    if open.is_some() && step != "refine" {
        return Err("--abertas só vale para a etapa refine".to_string());
    }
    let mut next = rounds.clone();
    let counter = match step {
        "decompose" => &mut next.decompose,
        "refine" => &mut next.refine,
        _ => &mut next.analyze,
    };
    let n = *counter + 1;
    if n > ceiling {
        return Err(format!(
            "a rodada {n} de {step} passa do teto de {ceiling} (project_rounds.{step}); registre o que sobrou como pendência do projeto em projeto.md"
        ));
    }
    *counter = n;
    if let (Some(current), Some(previous)) = (open, rounds.refine_open) {
        if current >= previous {
            return Err(format!(
                "a rodada {n} de refine não reduz as perguntas abertas ({current}, antes {previous}); registre as que sobram como pendências do projeto em projeto.md"
            ));
        }
    }
    if open.is_some() {
        next.refine_open = open;
    }
    Ok(next)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderedSpec {
    pub proposed: ProposedSpec,
    pub wave: usize,
}

/// Specs propostas por onda das dependências e, na mesma onda, pela ordem da tabela; com ciclo,
/// os IDs em ciclo (RF-20).
pub fn spec_waves(proposed: &[ProposedSpec]) -> std::result::Result<Vec<OrderedSpec>, Vec<String>> {
    let cyclic = cyclic_specs(proposed);
    if !cyclic.is_empty() {
        return Err(cyclic);
    }
    let mut firsts: Vec<&ProposedSpec> = Vec::new();
    for spec in proposed {
        if !firsts.iter().any(|first| first.id == spec.id) {
            firsts.push(spec);
        }
    }
    let input: Vec<(String, Vec<String>)> = firsts
        .iter()
        .map(|spec| (spec.id.clone(), spec.depends_on.clone()))
        .collect();
    let waves = crate::commands::plan::waves(&input);
    let mut ordered: Vec<OrderedSpec> = firsts
        .into_iter()
        .map(|spec| OrderedSpec {
            proposed: spec.clone(),
            wave: waves.get(&spec.id).copied().unwrap_or_default(),
        })
        .collect();
    ordered.sort_by_key(|spec| spec.wave);
    Ok(ordered)
}

fn project_proposed(harness: &Harness, project_id: &str) -> Result<Vec<ProposedSpec>> {
    let dir = existing_project(harness, project_id)?;
    Ok(proposed_specs(&read_project_file(
        &dir,
        DECOMPOSITION_FILE,
    )?))
}

fn cycle_text(cyclic: &[String]) -> String {
    format!(
        "dependência circular entre as specs propostas: {}",
        cyclic.join(", ")
    )
}

/// Linhas da ordem das specs, as mesmas no `plan` e na seção do `status`.
fn order_section(harness: &Harness, project_id: &str) -> Result<Vec<String>> {
    let proposed = project_proposed(harness, project_id)?;
    if proposed.is_empty() {
        return Ok(vec!["Nenhuma spec proposta.".to_string()]);
    }
    let ordered = match spec_waves(&proposed) {
        Ok(ordered) => ordered,
        Err(cyclic) => {
            return Ok(vec![format!(
                "A ordem não pôde ser calculada: {}.",
                cycle_text(&cyclic)
            )])
        }
    };
    let children = children(harness, project_id)?;
    let mut lines = vec!["| Onda | Specs |".to_string(), "|---|---|".to_string()];
    let mut rows: Vec<(usize, Vec<String>)> = Vec::new();
    for spec in &ordered {
        let item = order_item(&spec.proposed, &children);
        match rows.last_mut() {
            Some((wave, items)) if *wave == spec.wave => items.push(item),
            _ => rows.push((spec.wave, vec![item])),
        }
    }
    for (wave, items) in rows {
        lines.push(format!("| {wave} | {} |", items.join(", ")));
    }
    let outside: Vec<&str> = children
        .iter()
        .filter(|child| {
            !proposed
                .iter()
                .any(|spec| spec.spec.as_deref() == Some(child.id.as_str()))
        })
        .map(|child| child.id.as_str())
        .collect();
    if !outside.is_empty() {
        lines.push(String::new());
        lines.push(format!("Fora da decomposição: {}.", outside.join(", ")));
    }
    for spec in &ordered {
        if spec.proposed.wave != spec.wave.to_string() {
            lines.push(format!(
                "Aviso: {} está na onda {} em {DECOMPOSITION_FILE}; a ordem calculada é {}.",
                spec.proposed.id, spec.proposed.wave, spec.wave
            ));
        }
    }
    Ok(lines)
}

fn order_item(spec: &ProposedSpec, children: &[ChildSpec]) -> String {
    match &spec.spec {
        None => spec.id.clone(),
        Some(spec_id) => {
            let status = children
                .iter()
                .find(|child| &child.id == spec_id)
                .map_or("não encontrada", |child| child.status.as_str());
            format!("{} ({spec_id}: {status})", spec.id)
        }
    }
}

fn round(harness: &Harness, project_id: &str, step: &str, open: Option<u32>) -> Result<()> {
    let mut state = ProjectState::load(harness, project_id)?;
    let ceiling = if ROUND_STEPS.contains(&step) {
        project_rounds(harness, step)
    } else {
        0
    };
    let rounds = next_round(&state.rounds, step, ceiling, open).map_err(anyhow::Error::msg)?;
    let n = match step {
        "decompose" => rounds.decompose,
        "refine" => rounds.refine,
        _ => rounds.analyze,
    };
    state.rounds = rounds;
    state.save(harness)?;
    match open {
        Some(open) => println!(
            "Rodada {n} de {step} registrada em {project_id} (teto {ceiling}, {open} perguntas abertas)."
        ),
        None => println!("Rodada {n} de {step} registrada em {project_id} (teto {ceiling})."),
    }
    Ok(())
}

fn plan(harness: &Harness, project_id: &str) -> Result<()> {
    ProjectState::load(harness, project_id)?;
    let proposed = project_proposed(harness, project_id)?;
    if proposed.is_empty() {
        println!("Nenhuma spec proposta em {DECOMPOSITION_FILE}.");
        return Ok(());
    }
    if let Err(cyclic) = spec_waves(&proposed) {
        bail!(
            "a ordem das specs não pôde ser calculada: {}",
            cycle_text(&cyclic)
        );
    }
    println!("# Ordem das specs: {project_id}\n");
    for line in order_section(harness, project_id)? {
        println!("{line}");
    }
    Ok(())
}

// --- Análise entre specs ---

const SEVERITIES: [&str; 3] = ["bloqueia", "recomenda", "observa"];
const ANALYSIS_ID_PREFIX: &str = "AN-";
const ANALYSIS_LAST: &str = "analyze:last";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisFinding {
    pub id: String,
    pub severity: String,
    pub kind: String,
    pub specs: Vec<String>,
    pub detail: String,
}

fn finding(
    kind: &str,
    severity: &str,
    key: &str,
    mut specs: Vec<String>,
    detail: String,
) -> AnalysisFinding {
    specs.sort();
    specs.dedup();
    let signature = loops::signature(&[kind, key]);
    AnalysisFinding {
        id: format!("{ANALYSIS_ID_PREFIX}{}", &signature[..8]),
        severity: severity.to_string(),
        kind: kind.to_string(),
        specs,
        detail: detail.replace('|', "/").replace(['\r', '\n'], " "),
    }
}

/// Specs filhas com status diferente de `draft`.
pub fn refined_children(harness: &Harness, project_id: &str) -> Result<Vec<ChildSpec>> {
    Ok(children(harness, project_id)?
        .into_iter()
        .filter(|child| child.status != "draft")
        .collect())
}

/// Uma spec filha refinada, lida uma vez.
struct AnalyzedSpec {
    id: String,
    content: String,
}

const REQUIREMENT_SECTIONS: [&str; 3] = [
    "Requisitos funcionais",
    "Requisitos não funcionais",
    "Regras de negócio",
];

/// Achados cruzando as specs filhas refinadas com os documentos do projeto, em ordem estável.
pub fn analysis_findings(harness: &Harness, project_id: &str) -> Result<Vec<AnalysisFinding>> {
    ProjectState::load(harness, project_id)?;
    let specs: Vec<AnalyzedSpec> = refined_children(harness, project_id)?
        .into_iter()
        .map(|child| AnalyzedSpec {
            content: fs::read_to_string(&child.path).unwrap_or_default(),
            id: child.id,
        })
        .collect();
    let dir = project_dir(harness, project_id);
    let read = |file: &str| fs::read_to_string(dir.join(file)).unwrap_or_default();
    let brief = read(BRIEF_FILE);
    let decomposition = read(DECOMPOSITION_FILE);
    let correlation = read(CORRELATION_FILE);
    let all_children: Vec<String> = children(harness, project_id)?
        .into_iter()
        .map(|child| child.id)
        .collect();

    let mut found = requirement_findings(&specs);
    found.extend(contract_findings(&correlation));
    found.extend(term_findings(&specs, &correlation));
    found.extend(coverage_findings(
        &brief,
        &decomposition,
        &correlation,
        &all_children,
    ));
    found.extend(component_findings(&specs));
    let rank = |severity: &str| {
        SEVERITIES
            .iter()
            .position(|known| *known == severity)
            .unwrap_or(SEVERITIES.len())
    };
    found.sort_by(|a, b| {
        rank(&a.severity)
            .cmp(&rank(&b.severity))
            .then_with(|| a.id.cmp(&b.id))
    });
    found.dedup_by(|a, b| a.id == b.id);
    Ok(found)
}

fn requirement_findings(specs: &[AnalyzedSpec]) -> Vec<AnalysisFinding> {
    let mut by_text: BTreeMap<String, (String, Vec<(String, String)>)> = BTreeMap::new();
    for spec in specs {
        for title in REQUIREMENT_SECTIONS {
            let Some(section) = markdown_section(&spec.content, title) else {
                continue;
            };
            for row in markdown_table_rows(&section) {
                let id = markdown_cell(&row, 1);
                let text = markdown_cell(&row, 2);
                let key = loops::normalize(&text);
                if id == "-" || id.is_empty() || key.is_empty() {
                    continue;
                }
                let entry = by_text.entry(key).or_insert((text, Vec::new()));
                entry.1.push((spec.id.clone(), id));
            }
        }
    }
    let mut out = Vec::new();
    for (key, (text, owners)) in by_text {
        let mut ids: Vec<String> = owners.iter().map(|(spec, _)| spec.clone()).collect();
        ids.sort();
        ids.dedup();
        if ids.len() < 2 {
            continue;
        }
        let who: Vec<String> = owners
            .iter()
            .map(|(spec, rf)| format!("{spec} {rf}"))
            .collect();
        out.push(finding(
            "requisito-duplicado",
            "bloqueia",
            &key,
            ids,
            format!("{} repetem: {text}", who.join(" e ")),
        ));
    }
    out
}

fn contract_findings(correlation: &str) -> Vec<AnalysisFinding> {
    let Some(section) = markdown_section(correlation, "Contratos entre specs") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for row in markdown_table_rows(&section) {
        if markdown_cell(&row, 1) == "-" {
            continue;
        }
        let name = markdown_cell(&row, 2);
        let producers = cell_list(&markdown_cell(&row, 3));
        let consumers = cell_list(&markdown_cell(&row, 4));
        let key = loops::normalize(&name);
        if key.is_empty() {
            continue;
        }
        if producers.len() > 1 {
            out.push(finding(
                "requisito-em-conflito",
                "bloqueia",
                &key,
                producers.clone(),
                format!("o contrato {name} é produzido por {}", producers.join(", ")),
            ));
        }
        if !producers.is_empty() && consumers.is_empty() {
            out.push(finding(
                "contrato-sem-consumidor",
                "bloqueia",
                &key,
                producers.clone(),
                format!(
                    "o contrato {name} é produzido por {} e ninguém o consome",
                    producers.join(", ")
                ),
            ));
        }
        if !consumers.is_empty() && producers.is_empty() {
            out.push(finding(
                "contrato-sem-produtor",
                "bloqueia",
                &key,
                consumers.clone(),
                format!(
                    "o contrato {name} é consumido por {} e ninguém o produz",
                    consumers.join(", ")
                ),
            ));
        }
    }
    out
}

/// Trechos entre crases das linhas fora do front-matter e dos blocos de código.
fn backtick_terms(content: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut in_code = false;
    let mut front = 0;
    for (index, line) in content.lines().enumerate() {
        if line.trim_end() == "---" && front < 2 && (index == 0 || front == 1) {
            front += 1;
            continue;
        }
        if front == 1 {
            continue;
        }
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        for (position, piece) in line.split('`').enumerate() {
            if position % 2 == 1 && !piece.trim().is_empty() {
                terms.push(piece.trim().to_string());
            }
        }
    }
    terms
}

fn term_findings(specs: &[AnalyzedSpec], correlation: &str) -> Vec<AnalysisFinding> {
    // chave -> grafia em minúsculas -> fontes
    let mut by_key: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    let mut add = |term: &str, source: &str| {
        let key: String = term
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect();
        if key.chars().count() < 3 {
            return;
        }
        let sources = by_key
            .entry(key)
            .or_default()
            .entry(term.to_lowercase())
            .or_default();
        if !sources.iter().any(|known| known == source) {
            sources.push(source.to_string());
        }
    };
    for spec in specs {
        for term in backtick_terms(&spec.content) {
            add(&term, &spec.id);
        }
    }
    if let Some(section) = markdown_section(correlation, "Glossário") {
        for row in markdown_table_rows(&section) {
            let term = markdown_cell(&row, 1);
            if term != "-" {
                add(term.trim_matches('`'), "glossário");
            }
        }
    }
    let mut out = Vec::new();
    for (key, spellings) in by_key {
        let mut sources: Vec<&String> = spellings.values().flatten().collect();
        sources.sort();
        sources.dedup();
        if spellings.len() < 2 || sources.len() < 2 {
            continue;
        }
        let parts: Vec<String> = spellings
            .iter()
            .map(|(spelling, from)| format!("{spelling} ({})", from.join(", ")))
            .collect();
        let owners: Vec<String> = sources
            .iter()
            .filter(|source| source.as_str() != "glossário")
            .map(|source| source.to_string())
            .collect();
        out.push(finding(
            "termo-divergente",
            "recomenda",
            &key,
            owners,
            format!("grafias diferentes do mesmo termo: {}", parts.join(", ")),
        ));
    }
    out
}

fn coverage_findings(
    brief: &str,
    decomposition: &str,
    correlation: &str,
    children: &[String],
) -> Vec<AnalysisFinding> {
    let is_child = |id: &str| children.iter().any(|child| child == id);
    let proposed = proposed_specs(decomposition);
    let matrix = markdown_section(correlation, "Matriz RP → spec")
        .map(|section| markdown_table_rows(&section))
        .unwrap_or_default();
    let mut out = Vec::new();
    for (rp, _) in project_requirements(brief) {
        let by_decomposition = proposed
            .iter()
            .any(|spec| spec.covers.contains(&rp) && spec.spec.as_deref().is_some_and(&is_child));
        let by_matrix = matrix.iter().any(|row| {
            markdown_cell(row, 1) == rp
                && cell_list(&markdown_cell(row, 2))
                    .iter()
                    .any(|spec| is_child(spec))
        });
        if !by_decomposition && !by_matrix {
            out.push(finding(
                "rp-sem-spec",
                "bloqueia",
                &rp,
                Vec::new(),
                format!("{rp} não é coberto por nenhuma spec filha"),
            ));
        }
    }
    out
}

fn component_findings(specs: &[AnalyzedSpec]) -> Vec<AnalysisFinding> {
    let mut by_path: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for spec in specs {
        let Some(section) = markdown_section(&spec.content, "Componentes afetados") else {
            continue;
        };
        for row in markdown_table_rows(&section) {
            let cell = markdown_cell(&row, 1);
            let path = cell.trim_matches('`').trim();
            if path.is_empty() || path == "-" {
                continue;
            }
            by_path
                .entry(path.to_string())
                .or_default()
                .push(spec.id.clone());
        }
    }
    let mut out = Vec::new();
    for (path, mut owners) in by_path {
        owners.sort();
        owners.dedup();
        if owners.len() < 2 {
            continue;
        }
        out.push(finding(
            "caminho-em-comum",
            "recomenda",
            &path,
            owners.clone(),
            format!(
                "{path} é citado em Componentes afetados por {}",
                owners.join(", ")
            ),
        ));
    }
    out
}

/// Última rodada da análise: o número e `(ID, severidade)` de cada achado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisRound {
    pub round: u32,
    pub findings: Vec<(String, String)>,
}

impl AnalysisRound {
    pub fn blockers(&self) -> usize {
        self.findings
            .iter()
            .filter(|(_, severity)| severity == "bloqueia")
            .count()
    }

    fn encode(&self) -> String {
        let items: Vec<String> = self
            .findings
            .iter()
            .map(|(id, severity)| format!("{id}:{severity}"))
            .collect();
        format!("{}|{}", self.round, items.join(","))
    }

    fn decode(text: &str) -> Option<AnalysisRound> {
        let (round, list) = text.split_once('|')?;
        let round = round.trim().parse().ok()?;
        let mut findings = Vec::new();
        for item in list.split(',').filter(|item| !item.is_empty()) {
            let (id, severity) = item.split_once(':')?;
            findings.push((id.to_string(), severity.to_string()));
        }
        Some(AnalysisRound { round, findings })
    }
}

/// A última rodada gravada nos contadores locais; `None` sem ela ou com texto inválido.
pub fn previous_analysis(harness: &Harness, project_id: &str) -> Option<AnalysisRound> {
    let counters = Counters::open(harness, &Scope::Project(project_id.to_string()));
    AnalysisRound::decode(&counters.text(ANALYSIS_LAST)?)
}

fn remember_analysis(harness: &Harness, project_id: &str, current: &AnalysisRound) {
    let mut counters = Counters::open(harness, &Scope::Project(project_id.to_string()));
    counters.set_text(ANALYSIS_LAST, &current.encode());
    counters.save();
}

/// Soma as rodadas seguidas sem queda dos achados que bloqueiam e devolve o bloco de voltas.
fn count_stalled_round(
    harness: &Harness,
    project_id: &str,
    round: u32,
    current: usize,
    previous: Option<&AnalysisRound>,
) -> String {
    let scope = Scope::Project(project_id.to_string());
    let target = Target::Project(project_id.to_string());
    let mut counters = Counters::open(harness, &scope);
    let key = loops::counter_key(Signal::StalledRound, &target);
    let stalled = previous.filter(|last| current > 0 && current >= last.blockers());
    let Some(last) = stalled else {
        counters.reset(&key);
        counters.save();
        return String::new();
    };
    let count = counters.streak(&key, "sem-queda") + 1;
    counters.save();
    let found = loops::observe(
        harness,
        &scope,
        Observation {
            signal: Signal::StalledRound,
            target,
            signature: loops::signature(&["rodada-sem-progresso", project_id]),
            count,
            detail: format!(
                "project analyze rodada {round}: {current} achados bloqueia, {} na rodada anterior",
                last.blockers()
            ),
        },
    );
    loops::block_for(harness, &scope, &found.into_iter().collect::<Vec<_>>())
}

fn analyze(harness: &Harness, project_id: &str) -> Result<()> {
    let mut state = ProjectState::load(harness, project_id)?;
    if refined_children(harness, project_id)?.is_empty() {
        println!("Nenhuma spec filha refinada no {project_id}: não há o que cruzar.");
        return Ok(());
    }
    let ceiling = project_rounds(harness, "analyze");
    let rounds = next_round(&state.rounds, "analyze", ceiling, None).map_err(anyhow::Error::msg)?;
    let n = rounds.analyze;
    let findings = analysis_findings(harness, project_id)?;
    let last_round = previous_analysis(harness, project_id);
    let previous: Vec<String> = last_round
        .iter()
        .flat_map(|last| last.findings.iter().map(|(id, _)| id.clone()))
        .collect();
    let repeated: Vec<&str> = findings
        .iter()
        .filter(|item| previous.contains(&item.id))
        .map(|item| item.id.as_str())
        .collect();
    println!("# Análise do {project_id}: rodada {n} de {ceiling}\n");
    if findings.is_empty() {
        println!("Nenhum achado.");
    } else {
        println!("| ID | Severidade | Tipo | Specs | Achado | Repetido |");
        println!("|---|---|---|---|---|---|");
        for item in &findings {
            let specs = if item.specs.is_empty() {
                "-".to_string()
            } else {
                item.specs.join(", ")
            };
            let again = if previous.contains(&item.id) {
                "sim"
            } else {
                "não"
            };
            println!(
                "| {} | {} | {} | {specs} | {} | {again} |",
                item.id, item.severity, item.kind, item.detail
            );
        }
    }
    let count = |severity: &str| {
        findings
            .iter()
            .filter(|item| item.severity == severity)
            .count()
    };
    println!(
        "\nAchados: {} ({} bloqueia, {} recomenda, {} observa).",
        findings.len(),
        count("bloqueia"),
        count("recomenda"),
        count("observa")
    );
    if !repeated.is_empty() {
        println!(
            "Achados repetidos depois de uma correção, para o usuário decidir: {}",
            repeated.join(", ")
        );
    }
    println!("A análise não altera arquivos: aplique as correções por ajuste.");
    state.rounds = rounds;
    state.save(harness)?;
    let current = AnalysisRound {
        round: n,
        findings: findings
            .iter()
            .map(|item| (item.id.clone(), item.severity.clone()))
            .collect(),
    };
    let block = count_stalled_round(
        harness,
        project_id,
        n,
        current.blockers(),
        last_round.as_ref(),
    );
    remember_analysis(harness, project_id, &current);
    print!("{block}");
    Ok(())
}

// --- Clear, fechamento e arquivo ---

/// Doze primeiros caracteres do SHA-256 do texto.
fn short_hash(text: &str) -> String {
    sha256_hex(text.as_bytes())[..12].to_string()
}

/// Hash da seção "Contratos entre specs" de `correlacao.md` (vazio sem a seção ou o arquivo).
pub fn contracts_hash(harness: &Harness, project_id: &str) -> Result<String> {
    let dir = existing_project(harness, project_id)?;
    let content = fs::read_to_string(dir.join(CORRELATION_FILE)).unwrap_or_default();
    let section = markdown_section(&content, "Contratos entre specs").unwrap_or_default();
    Ok(short_hash(&section))
}

/// Hash dos IDs das specs filhas, em ordem.
pub fn children_hash(harness: &Harness, project_id: &str) -> Result<String> {
    let ids: Vec<String> = children(harness, project_id)?
        .into_iter()
        .map(|child| child.id)
        .collect();
    Ok(short_hash(&ids.join("\n")))
}

/// Os dois hashes gravados na última linha `clear` do histórico.
fn clear_snapshot(brief: &str) -> Option<(String, String)> {
    let section = markdown_section(brief, HISTORY_HEADING)?;
    let row = markdown_table_rows(&section)
        .into_iter()
        .rev()
        .find(|row| markdown_cell(row, 3) == HISTORY_CLEAR)?;
    let summary = markdown_cell(&row, 4);
    let summary = summary.strip_suffix(')')?;
    let start = summary.rfind(CLEAR_MARKER)? + CLEAR_MARKER.len();
    let (contracts, children) = summary[start..].split_once(CLEAR_MARKER_MIDDLE)?;
    Some((contracts.to_string(), children.to_string()))
}

/// Volta o projeto de `clear` a `approved` quando um contrato ou o conjunto de filhas mudou.
pub fn reopen_if_changed(harness: &Harness, project_id: &str) -> Result<bool> {
    let mut state = ProjectState::load(harness, project_id)?;
    if state.status != "clear" {
        return Ok(false);
    }
    let brief =
        fs::read_to_string(project_dir(harness, project_id).join(BRIEF_FILE)).unwrap_or_default();
    let reason = match clear_snapshot(&brief) {
        Some((contracts, kids)) => {
            if contracts != contracts_hash(harness, project_id)? {
                "um contrato de correlacao.md mudou"
            } else if kids != children_hash(harness, project_id)? {
                "o conjunto de specs filhas mudou"
            } else {
                return Ok(false);
            }
        }
        None => "o marcador do clear sumiu de projeto.md",
    };
    state.status = "approved".to_string();
    state.save(harness)?;
    append_history(
        harness,
        project_id,
        HISTORY_REOPEN,
        &format!("Projeto voltou de clear a approved: {reason}"),
    )?;
    let scope = Scope::Project(project_id.to_string());
    let target = Target::Project(project_id.to_string());
    let mut counters = Counters::open(harness, &scope);
    let count = counters.tally(&loops::counter_key(Signal::ReopenedCycle, &target));
    counters.save();
    let recorded: Vec<_> = loops::record(
        harness,
        &scope,
        Observation {
            signal: Signal::ReopenedCycle,
            target,
            signature: loops::signature(&["clear", project_id]),
            count,
            detail: format!("{project_id} voltou de clear a approved: {reason}"),
        },
    )
    .into_iter()
    .collect();
    println!("O {project_id} voltou de clear a approved: {reason}.");
    print!("{}", loops::block_for(harness, &scope, &recorded));
    Ok(true)
}

/// O que impede o clear, na ordem fixa do contrato.
pub fn clear_gaps(harness: &Harness, project_id: &str) -> Result<Vec<String>> {
    let kids = children(harness, project_id)?;
    let mut gaps = Vec::new();
    if kids.is_empty() {
        gaps.push("o projeto não tem specs filhas".to_string());
    }
    for spec in missing_children(harness, project_id)? {
        gaps.push(format!(
            "{spec} citada em {DECOMPOSITION_FILE} não foi encontrada"
        ));
    }
    for child in &kids {
        if child.status != "refined" && child.status != "approved" {
            gaps.push(format!(
                "{} está em {}; o clear pede refined ou approved",
                child.id, child.status
            ));
        }
    }
    let brief =
        fs::read_to_string(project_dir(harness, project_id).join(BRIEF_FILE)).unwrap_or_default();
    for text in open_pendencies(&brief) {
        gaps.push(format!("{project_id}: pendência aberta: {text}"));
    }
    for child in &kids {
        let content = fs::read_to_string(&child.path).unwrap_or_default();
        for text in open_pendencies(&content) {
            gaps.push(format!("{}: pendência aberta: {text}", child.id));
        }
    }
    for item in analysis_findings(harness, project_id)? {
        if item.severity == "bloqueia" {
            gaps.push(format!(
                "achado {} ({}): {}",
                item.id, item.kind, item.detail
            ));
        }
    }
    Ok(gaps)
}

fn gap_lines(gaps: &[String]) -> String {
    gaps.iter()
        .map(|gap| format!("\n- {gap}"))
        .collect::<String>()
}

fn mark_clear(harness: &Harness, project_id: &str) -> Result<()> {
    let mut state = ProjectState::load(harness, project_id)?;
    if state.status == "clear" {
        bail!("o {project_id} já está clear");
    }
    if state.status != "approved" {
        bail!(
            "o {project_id} está com status '{}'; só um projeto approved vai a clear",
            state.status
        );
    }
    let gaps = clear_gaps(harness, project_id)?;
    if !gaps.is_empty() {
        bail!(
            "o {project_id} continua em approved; falta para o clear:{}",
            gap_lines(&gaps)
        );
    }
    append_history(
        harness,
        project_id,
        HISTORY_CLEAR,
        &format!(
            "Projeto marcado como clear {CLEAR_MARKER}{}{CLEAR_MARKER_MIDDLE}{})",
            contracts_hash(harness, project_id)?,
            children_hash(harness, project_id)?
        ),
    )?;
    state.status = "clear".to_string();
    state.save(harness)?;
    println!(
        "{project_id} marcado como clear: {} specs filhas prontas.",
        children(harness, project_id)?.len()
    );
    Ok(())
}

fn close(harness: &Harness, project_id: &str) -> Result<()> {
    let mut state = ProjectState::load(harness, project_id)?;
    if state.status != "approved" && state.status != "clear" {
        bail!(
            "o {project_id} está com status '{}'; só um projeto approved ou clear é fechado",
            state.status
        );
    }
    let (cancelled, kids): (Vec<ChildSpec>, Vec<ChildSpec>) = children(harness, project_id)?
        .into_iter()
        .partition(ChildSpec::is_cancelled);
    let mut gaps: Vec<String> = missing_children(harness, project_id)?
        .into_iter()
        .map(|spec| format!("{spec} citada em {DECOMPOSITION_FILE} não foi encontrada"))
        .collect();
    for child in kids.iter().filter(|child| child.status != "archived") {
        gaps.push(format!(
            "{} está em {}; o fechamento pede archived",
            child.id, child.status
        ));
    }
    if !gaps.is_empty() {
        bail!(
            "o {project_id} não pode ser fechado; falta:{}",
            gap_lines(&gaps)
        );
    }
    let brief =
        fs::read_to_string(project_dir(harness, project_id).join(BRIEF_FILE)).unwrap_or_default();
    let detached = detached_specs(&brief).len();
    let mut summary = format!("arquivadas {}, retiradas {detached}", kids.len());
    if !cancelled.is_empty() {
        summary.push_str(&format!(", canceladas {}", cancelled.len()));
    }
    append_history(
        harness,
        project_id,
        HISTORY_CLOSE,
        &format!("Projeto fechado: {summary}"),
    )?;
    state.status = "closed".to_string();
    state.save(harness)?;
    println!("{project_id} fechado: {summary}.");
    Ok(())
}

fn archive(harness: &Harness, project_id: &str) -> Result<()> {
    let mut state = ProjectState::load(harness, project_id)?;
    if state.status != "closed" {
        bail!(
            "o {project_id} está com status '{}'; só um projeto closed é arquivado",
            state.status
        );
    }
    let target = archive_dir(harness).join(project_id);
    if target.exists() {
        bail!("{} já existe", target.display());
    }
    state.status = "archived".to_string();
    state.save(harness)?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("não foi possível criar {}", parent.display()))?;
    }
    fs::rename(project_dir(harness, project_id), &target)
        .with_context(|| format!("não foi possível mover para {}", target.display()))?;
    println!("{project_id} arquivado em {}.", target.display());
    Ok(())
}

// --- Aval do projeto ---

/// Aval de condução do projeto, gravado no bloco autonomy do estado.yml.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectAutonomy {
    pub desde: String,
    pub ate: String,
    pub motivo: String,
    pub data: String,
    pub correlation_hash: String,
    pub children_hash: String,
    pub revogado: Option<String>,
    pub revogado_motivo: Option<String>,
}

impl ProjectAutonomy {
    fn to_pairs(&self) -> Vec<(String, String)> {
        let quoted = |value: &str| format!("\"{}\"", yaml_escape(value));
        let mut pairs = vec![
            ("desde".to_string(), self.desde.clone()),
            ("ate".to_string(), self.ate.clone()),
            ("motivo".to_string(), quoted(&self.motivo)),
            ("data".to_string(), self.data.clone()),
            (
                "correlation_hash".to_string(),
                self.correlation_hash.clone(),
            ),
            ("children_hash".to_string(), self.children_hash.clone()),
            (
                "revogado".to_string(),
                self.revogado.clone().unwrap_or_else(|| "null".to_string()),
            ),
        ];
        if let Some(motivo) = &self.revogado_motivo {
            pairs.push(("revogado_motivo".to_string(), quoted(motivo)));
        }
        pairs
    }

    fn from_pairs(pairs: &[(String, String)]) -> ProjectAutonomy {
        let field = |key: &str| {
            pairs
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| scalar(value))
                .unwrap_or_default()
        };
        let optional =
            |key: &str| Some(field(key)).filter(|value| !value.is_empty() && value != "null");
        ProjectAutonomy {
            desde: field("desde"),
            ate: field("ate"),
            motivo: field("motivo"),
            data: field("data"),
            correlation_hash: field("correlation_hash"),
            children_hash: field("children_hash"),
            revogado: optional("revogado"),
            revogado_motivo: optional("revogado_motivo"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectAutonomyState {
    Active,
    Missing,
    Revoked,
    Ended(String),
}

/// Doze primeiros caracteres do SHA-256 de correlacao.md inteiro.
pub fn correlation_file_hash(harness: &Harness, project_id: &str) -> Result<String> {
    let dir = existing_project(harness, project_id)?;
    let content = fs::read(dir.join(CORRELATION_FILE)).unwrap_or_default();
    Ok(sha256_hex(&content)[..12].to_string())
}

/// Estado do aval do projeto, calculado a cada leitura, sem gravar nada.
pub fn project_autonomy_state(
    harness: &Harness,
    project_id: &str,
) -> Result<(ProjectAutonomyState, Option<ProjectAutonomy>)> {
    let state = ProjectState::load(harness, project_id)?;
    let Some(pairs) = &state.autonomy else {
        return Ok((ProjectAutonomyState::Missing, None));
    };
    let autonomy = ProjectAutonomy::from_pairs(pairs);
    let verdict = if autonomy.revogado.is_some() {
        ProjectAutonomyState::Revoked
    } else if state.status != "clear" {
        ProjectAutonomyState::Ended(format!(
            "o projeto saiu de clear e está em {}",
            state.status
        ))
    } else if autonomy.correlation_hash != correlation_file_hash(harness, project_id)? {
        ProjectAutonomyState::Ended("correlacao.md mudou desde o aval".to_string())
    } else if autonomy.children_hash != children_hash(harness, project_id)? {
        ProjectAutonomyState::Ended("o conjunto de specs filhas mudou desde o aval".to_string())
    } else {
        ProjectAutonomyState::Active
    };
    Ok((verdict, Some(autonomy)))
}

/// Status gravado do projeto; None quando o projeto não existe.
pub fn project_status(harness: &Harness, project_id: &str) -> Option<String> {
    ProjectState::load(harness, project_id)
        .ok()
        .map(|state| state.status)
}

/// Motivo do fim do aval de uma spec filha pelo projeto; None quando o projeto não o encerra.
pub fn child_autonomy_block(
    harness: &Harness,
    parent: Option<&str>,
    granted_by: Option<&str>,
) -> Option<String> {
    if let Some(project_id) = granted_by {
        let reason = match project_autonomy_state(harness, project_id) {
            Ok((ProjectAutonomyState::Active, _)) => None,
            Ok((ProjectAutonomyState::Missing, _)) => {
                Some(format!("o projeto {project_id} não tem aval"))
            }
            Ok((ProjectAutonomyState::Revoked, _)) => {
                Some(format!("o aval do projeto {project_id} foi revogado"))
            }
            Ok((ProjectAutonomyState::Ended(reason), _)) => Some(reason),
            Err(_) => Some(format!("o projeto {project_id} não foi encontrado")),
        };
        if reason.is_some() {
            return reason;
        }
    }
    let project_id = parent?;
    let status = project_status(harness, project_id)?;
    (status != "clear").then(|| format!("o projeto {project_id} não está clear ({status})"))
}

fn id_list(ids: &[String]) -> String {
    if ids.is_empty() {
        "nenhuma".to_string()
    } else {
        ids.join(", ")
    }
}

fn autonomy_grant(harness: &Harness, project_id: &str, ate: &str, motivo: &str) -> Result<()> {
    let motivo = motivo.trim();
    if motivo.is_empty() {
        bail!("o aval precisa das palavras do usuário em --motivo");
    }
    reopen_if_changed(harness, project_id)?;
    let mut state = ProjectState::load(harness, project_id)?;
    if state.status != "clear" {
        let mut gaps = clear_gaps(harness, project_id)?;
        if gaps.is_empty() {
            gaps.push(format!("rode vostok project mark-clear {project_id}"));
        }
        bail!(
            "o {project_id} não está clear (status {}); falta para o clear:{}",
            state.status,
            gap_lines(&gaps)
        );
    }
    if let (ProjectAutonomyState::Active, Some(current)) =
        project_autonomy_state(harness, project_id)?
    {
        bail!(
            "o {project_id} já está sob o aval até {}; revogue antes com vostok project autonomy revoke {project_id}",
            current.ate
        );
    }
    let kids = children(harness, project_id)?;
    for child in &kids {
        spec::check_grant(harness, &child.id, ate).map_err(|error| {
            anyhow::anyhow!(
                "aval do projeto recusado, nada foi gravado: {}: {error}",
                child.id
            )
        })?;
    }
    for child in &kids {
        spec::grant_from_project(harness, &child.id, ate, motivo, project_id)?;
    }
    let autonomy = ProjectAutonomy {
        desde: "clear".to_string(),
        ate: ate.to_string(),
        motivo: motivo.to_string(),
        data: utc_datetime(),
        correlation_hash: correlation_file_hash(harness, project_id)?,
        children_hash: children_hash(harness, project_id)?,
        revogado: None,
        revogado_motivo: None,
    };
    state.autonomy = Some(autonomy.to_pairs());
    state.save(harness)?;
    let ids: Vec<String> = kids.into_iter().map(|child| child.id).collect();
    println!(
        "Aval do projeto gravado no {project_id}: até {ate}, para {} specs filhas: {}.",
        ids.len(),
        ids.join(", ")
    );
    Ok(())
}

fn autonomy_revoke(harness: &Harness, project_id: &str, motivo: &str) -> Result<()> {
    let motivo = motivo.trim();
    if motivo.is_empty() {
        bail!("a revogação precisa das palavras do usuário em --motivo");
    }
    let mut state = ProjectState::load(harness, project_id)?;
    let current = state
        .autonomy
        .as_deref()
        .map(ProjectAutonomy::from_pairs)
        .filter(|autonomy| autonomy.revogado.is_none());
    let Some(mut autonomy) = current else {
        bail!("o {project_id} não está sob o aval");
    };
    autonomy.revogado = Some(utc_datetime());
    autonomy.revogado_motivo = Some(motivo.to_string());
    state.autonomy = Some(autonomy.to_pairs());
    state.save(harness)?;
    let mut revoked = Vec::new();
    for child in children(harness, project_id)? {
        if spec::revoke_from_project(harness, &child.id, motivo, project_id)? {
            revoked.push(child.id);
        }
    }
    println!(
        "Aval do {project_id} revogado; specs filhas revogadas: {}.",
        id_list(&revoked)
    );
    Ok(())
}

/// Linhas da seção Aval do project status.
fn autonomy_section(harness: &Harness, project_id: &str, children: &[ChildSpec]) -> Result<String> {
    let (state, autonomy) = project_autonomy_state(harness, project_id)?;
    let autonomy = autonomy.unwrap_or_else(|| ProjectAutonomy {
        desde: String::new(),
        ate: String::new(),
        motivo: String::new(),
        data: String::new(),
        correlation_hash: String::new(),
        children_hash: String::new(),
        revogado: None,
        revogado_motivo: None,
    });
    Ok(match state {
        ProjectAutonomyState::Missing => "Sem aval do projeto.\n".to_string(),
        ProjectAutonomyState::Active => {
            let under_aval: Vec<String> = children
                .iter()
                .filter(|child| {
                    matches!(
                        spec::autonomy_state(harness, &child.id),
                        Ok((spec::AutonomyState::Active, Some(aval), _))
                            if aval.projeto.as_deref() == Some(project_id)
                    )
                })
                .map(|child| child.id.clone())
                .collect();
            format!(
                "Aval ativo: desde {}, até {}, dado em {} (\"{}\").\nSpecs filhas sob o aval: {}.\n",
                autonomy.desde,
                autonomy.ate,
                autonomy.data,
                autonomy.motivo,
                id_list(&under_aval)
            )
        }
        ProjectAutonomyState::Revoked => format!(
            "Aval revogado em {} (\"{}\").\n",
            autonomy.revogado.unwrap_or_default(),
            autonomy.revogado_motivo.unwrap_or_default()
        ),
        ProjectAutonomyState::Ended(reason) => format!("Aval encerrado: {reason}.\n"),
    })
}
