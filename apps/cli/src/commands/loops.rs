//! Comandos `loops` e núcleo das voltas do agente: sinais, tetos de `config/loops.yml`, contadores
//! locais, registro em `work/voltas/` e o bloco `## Voltas detectadas` (SPEC-097).
//!
//! Nada aqui devolve erro a quem registra uma volta: leitura que falha vale o padrão e escrita que
//! falha vira aviso no stderr, para que a volta nunca mude o código de saída do comando (RN-01).

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use clap::Subcommand;
use serde_json::{Map, Value};

use crate::commands::project::{self, ProjectAutonomyState};
use crate::commands::spec::{self, AutonomyState};
use crate::harness::Harness;
use crate::support::{config_get, markdown_cell, markdown_table_rows, sha256_hex, utc_datetime};

/// Tetos da RN-05, na ordem de `Signal::ALL`.
const DEFAULT_LIMITS: [u32; 8] = [2, 2, 4, 1, 3, 2, 2, 1];
const DEFAULT_BRAKE_MULTIPLIER: u32 = 3;
const MIN_BRAKE_MULTIPLIER: u32 = 2;
const LOOPS_CONFIG: &str = "loops.yml";
const HARNESS_SCOPE: &str = "harness";
const TABLE_HEADER: &str = "| # | Data | Sinal | Alvo | Assinatura | Contagem | Teto | Freio |\n|---|---|---|---|---|---|---|---|\n";
const BLOCK_TITLE: &str = "## Voltas detectadas";
const BRAKE_LINE: &str = "Freio: pergunte ao usuário antes de seguir.";
const SIGNATURE_LEN: usize = 12;
const GATE_PREFIX: &str = "portão ";
const RULE_PREFIX: &str = "regra ";

/// Texto do último portão devolvido pela condução, gravado com `Counters::set_text`.
pub const LAST_GATE_KEY: &str = "last-gate";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Signal {
    RepeatedGate,
    Alternation,
    TaskAdjustments,
    StalledRound,
    RejectedValidation,
    ReopenedCycle,
    HookRefusal,
    RepeatedQuestion,
}

impl Signal {
    pub const ALL: [Signal; 8] = [
        Signal::RepeatedGate,
        Signal::Alternation,
        Signal::TaskAdjustments,
        Signal::StalledRound,
        Signal::RejectedValidation,
        Signal::ReopenedCycle,
        Signal::HookRefusal,
        Signal::RepeatedQuestion,
    ];

    /// Chave do sinal em `limits:` e na coluna Sinal.
    pub fn key(self) -> &'static str {
        match self {
            Signal::RepeatedGate => "portao-repetido",
            Signal::Alternation => "alternancia",
            Signal::TaskAdjustments => "ajustes-tarefa",
            Signal::StalledRound => "rodada-sem-progresso",
            Signal::RejectedValidation => "validacao-recusada",
            Signal::ReopenedCycle => "ciclo-reaberto",
            Signal::HookRefusal => "recusa-hook",
            Signal::RepeatedQuestion => "pergunta-repetida",
        }
    }

    pub fn from_key(key: &str) -> Option<Signal> {
        Signal::ALL.into_iter().find(|signal| signal.key() == key)
    }

    fn index(self) -> usize {
        self as usize
    }

    /// Falha repetida da mesma tarefa, que propõe dividi-la (RF-18).
    fn proposes_split(self) -> bool {
        matches!(self, Signal::TaskAdjustments | Signal::Alternation)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Spec(String),
    Task(String),
    Project(String),
    Gate(String),
    Rule(String),
}

impl Target {
    pub fn task(&self) -> Option<&str> {
        match self {
            Target::Task(id) => Some(id),
            _ => None,
        }
    }

    /// O alvo escrito na coluna Alvo.
    fn parse(text: &str) -> Target {
        if let Some(name) = text.strip_prefix(GATE_PREFIX) {
            Target::Gate(name.to_string())
        } else if let Some(name) = text.strip_prefix(RULE_PREFIX) {
            Target::Rule(name.to_string())
        } else if project::is_project_id(text) {
            Target::Project(text.to_string())
        } else if text.starts_with("TASK-") {
            Target::Task(text.to_string())
        } else {
            Target::Spec(text.to_string())
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Target::Spec(id) | Target::Task(id) | Target::Project(id) => write!(formatter, "{id}"),
            Target::Gate(name) => write!(formatter, "{GATE_PREFIX}{name}"),
            Target::Rule(name) => write!(formatter, "{RULE_PREFIX}{name}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    Spec(String),
    Project(String),
    Harness,
}

impl Scope {
    fn name(&self) -> &str {
        match self {
            Scope::Spec(id) | Scope::Project(id) => id,
            Scope::Harness => HARNESS_SCOPE,
        }
    }

    /// `SPEC-NNN`, `PRJ-NNN` ou `harness`; o resto é recusado, porque o nome vira caminho de arquivo.
    pub(crate) fn parse(text: &str) -> Result<Scope> {
        if text == HARNESS_SCOPE {
            return Ok(Scope::Harness);
        }
        if project::is_project_id(text) {
            return Ok(Scope::Project(text.to_string()));
        }
        let valid = text
            .strip_prefix("SPEC-")
            .is_some_and(|number| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()));
        if !valid {
            bail!("escopo inválido: {text}; use o ID de uma spec, como SPEC-001, de um projeto, como PRJ-001, ou harness");
        }
        Ok(Scope::Spec(text.to_string()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    pub brake_multiplier: u32,
    limits: [u32; 8],
}

impl Limits {
    /// Teto do sinal; 0 desliga o sinal.
    pub fn limit(&self, signal: Signal) -> u32 {
        self.limits[signal.index()]
    }

    /// Contagem do freio de emergência; `None` com o sinal desligado.
    pub fn brake_at(&self, signal: Signal) -> Option<u32> {
        match self.limit(signal) {
            0 => None,
            limit => Some(limit.saturating_mul(self.brake_multiplier)),
        }
    }
}

/// Tetos de `config/loops.yml`; arquivo ou chave ausente, não inteiro ou negativo vale o padrão (CB-01).
pub fn limits(harness: &Harness) -> Limits {
    let file = harness.config_file(LOOPS_CONFIG);
    let read = |key: &str| {
        config_get(&file, key)
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
    };
    let mut limits = DEFAULT_LIMITS;
    for signal in Signal::ALL {
        if let Some(value) = read(&format!("limits.{}", signal.key())) {
            limits[signal.index()] = value;
        }
    }
    let brake_multiplier = read("brake_multiplier")
        .filter(|value| *value >= MIN_BRAKE_MULTIPLIER)
        .unwrap_or(DEFAULT_BRAKE_MULTIPLIER);
    Limits {
        brake_multiplier,
        limits,
    }
}

#[derive(Debug, Clone)]
pub struct Observation {
    pub signal: Signal,
    pub target: Target,
    pub signature: String,
    pub count: u32,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loop {
    pub number: u32,
    pub date: String,
    pub signal: Signal,
    pub target: Target,
    pub signature: String,
    pub count: u32,
    pub limit: u32,
    pub brake: bool,
    pub detail: String,
}

/// Registro das voltas: `<pai de paths.specs>/voltas/<SPEC_ID ou harness>.md`.
pub fn voltas_file(harness: &Harness, scope: &Scope) -> PathBuf {
    let work = harness
        .path("specs")
        .ok()
        .and_then(|specs| specs.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| harness.root.join("work"));
    work.join("voltas").join(format!("{}.md", scope.name()))
}

/// Grava a volta só acima do teto do sinal, ligado.
pub fn observe(harness: &Harness, scope: &Scope, observation: Observation) -> Option<Loop> {
    let limits = limits(harness);
    let limit = limits.limit(observation.signal);
    if limit == 0 || observation.count <= limit {
        return None;
    }
    Some(append(harness, scope, observation, &limits))
}

/// Grava a volta com o sinal ligado, qualquer que seja a contagem (achado reaberto do RF-04).
pub fn record(harness: &Harness, scope: &Scope, observation: Observation) -> Option<Loop> {
    let limits = limits(harness);
    if limits.limit(observation.signal) == 0 {
        return None;
    }
    Some(append(harness, scope, observation, &limits))
}

fn append(harness: &Harness, scope: &Scope, observation: Observation, limits: &Limits) -> Loop {
    let path = voltas_file(harness, scope);
    let existing = fs::read_to_string(&path).ok();
    let number = existing
        .as_deref()
        .map(|content| {
            markdown_table_rows(content)
                .iter()
                .filter_map(|row| markdown_cell(row, 1).parse::<u32>().ok())
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0)
        + 1;
    let signal = observation.signal;
    let volta = Loop {
        number,
        date: utc_datetime(),
        signal,
        target: observation.target,
        signature: cell(&observation.signature),
        count: observation.count,
        limit: limits.limit(signal),
        brake: limits
            .brake_at(signal)
            .is_some_and(|brake| observation.count >= brake),
        detail: observation.detail,
    };
    let mut text = String::new();
    match existing.as_deref() {
        None => text.push_str(&format!("# Voltas: {}\n\n{TABLE_HEADER}", scope.name())),
        Some(content) if !content.ends_with('\n') => text.push('\n'),
        Some(_) => {}
    }
    text.push_str(&format!(
        "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
        volta.number,
        volta.date,
        signal.key(),
        cell(&volta.target.to_string()),
        volta.signature,
        volta.count,
        volta.limit,
        yes_no(volta.brake)
    ));
    if let Err(error) = append_text(&path, &text) {
        eprintln!(
            "Aviso: não foi possível gravar a volta em {}: {error}",
            path.display()
        );
    }
    volta
}

fn append_text(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(text.as_bytes())
}

/// Texto de uma célula: uma linha só e sem `|`, que quebraria a leitura da tabela.
fn cell(text: &str) -> String {
    text.replace("\r\n", " ")
        .replace(['\n', '\r'], " ")
        .replace('|', "/")
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "sim"
    } else {
        "não"
    }
}

/// Bloco `## Voltas detectadas`; vazio sem voltas.
pub fn render_block(loops: &[Loop], under_aval: bool) -> String {
    if loops.is_empty() {
        return String::new();
    }
    let mut lines = vec![BLOCK_TITLE.to_string()];
    for volta in loops {
        let mut line = format!(
            "- {} em {}: {} de {}",
            volta.signal.key(),
            volta.target,
            volta.count,
            volta.limit
        );
        if !volta.detail.is_empty() {
            line.push_str(&format!(" ({})", volta.detail));
        }
        lines.push(line);
    }
    if !under_aval && loops.iter().any(|volta| volta.brake) {
        lines.push(BRAKE_LINE.to_string());
    }
    let mut proposed: Vec<&str> = Vec::new();
    for volta in loops {
        let Some(task) = volta.target.task() else {
            continue;
        };
        if volta.signal.proposes_split() && volta.count > volta.limit && !proposed.contains(&task) {
            proposed.push(task);
            lines.push(format!("Proposta: dividir {task} pela skill adjust-plan."));
        }
    }
    lines.join("\n") + "\n"
}

/// Bloco da saída do comando: sem a linha do freio sob o aval ativo da spec ou do projeto, que a condução trata.
pub fn block_for(harness: &Harness, scope: &Scope, loops: &[Loop]) -> String {
    let under_aval = match scope {
        Scope::Spec(id) => matches!(
            spec::autonomy_state(harness, id),
            Ok((AutonomyState::Active, _, _))
        ),
        Scope::Project(id) => matches!(
            project::project_autonomy_state(harness, id),
            Ok((ProjectAutonomyState::Active, _))
        ),
        Scope::Harness => false,
    };
    render_block(loops, under_aval)
}

/// Voltas da tabela, na ordem; vazio sem o arquivo.
pub fn list(harness: &Harness, scope: &Scope) -> Vec<Loop> {
    let content = fs::read_to_string(voltas_file(harness, scope)).unwrap_or_default();
    markdown_table_rows(&content)
        .iter()
        .filter_map(|row| parse_row(row))
        .collect()
}

fn parse_row(row: &str) -> Option<Loop> {
    let number = markdown_cell(row, 1).parse().ok()?;
    let signal = Signal::from_key(&markdown_cell(row, 3))?;
    Some(Loop {
        number,
        date: markdown_cell(row, 2),
        signal,
        target: Target::parse(&markdown_cell(row, 4)),
        signature: markdown_cell(row, 5),
        count: markdown_cell(row, 6).parse().ok()?,
        limit: markdown_cell(row, 7).parse().ok()?,
        brake: markdown_cell(row, 8) == "sim",
        detail: String::new(),
    })
}

pub fn list_for_task(harness: &Harness, spec_id: &str, task_id: &str) -> Vec<Loop> {
    list(harness, &Scope::Spec(spec_id.to_string()))
        .into_iter()
        .filter(|volta| volta.target.task() == Some(task_id))
        .collect()
}

/// Última volta da spec no freio desde `since` (a data do aval).
pub fn brake_since(harness: &Harness, spec_id: &str, since: &str) -> Option<Loop> {
    list(harness, &Scope::Spec(spec_id.to_string()))
        .into_iter()
        .rev()
        .find(|volta| volta.brake && volta.date.as_str() >= since)
}

/// Minúsculas, pontuação vira espaço e espaços repetidos viram um.
pub fn normalize(text: &str) -> String {
    let spaced: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 12 primeiros hexadecimais do SHA-256 das partes normalizadas.
pub fn signature(parts: &[&str]) -> String {
    let joined = parts
        .iter()
        .map(|part| normalize(part))
        .collect::<Vec<_>>()
        .join("\u{1f}");
    sha256_hex(joined.as_bytes())[..SIGNATURE_LEN].to_string()
}

/// Chave de contador `<sinal>:<alvo>`.
pub fn counter_key(signal: Signal, target: &Target) -> String {
    format!("{}:{target}", signal.key())
}

const STREAKS: &str = "streaks";
const TALLIES: &str = "tallies";
const HISTORY: &str = "history";
const TEXTS: &str = "texts";

/// Contagens abaixo do teto, locais do clone, em `<paths.state>/loops/<escopo>.json`.
pub struct Counters {
    path: PathBuf,
    data: Map<String, Value>,
}

impl Counters {
    /// Nunca falha: arquivo ausente ou corrompido começa vazio.
    pub fn open(harness: &Harness, scope: &Scope) -> Counters {
        let state = harness
            .path("state")
            .unwrap_or_else(|_| harness.root.join(".state"));
        let path = state.join("loops").join(format!("{}.json", scope.name()));
        let data = fs::read_to_string(&path)
            .ok()
            .and_then(|content| serde_json::from_str::<Value>(&content).ok())
            .and_then(|value| match value {
                Value::Object(map) => Some(map),
                _ => None,
            })
            .unwrap_or_default();
        Counters { path, data }
    }

    fn group(&self, name: &str) -> Option<&Map<String, Value>> {
        self.data.get(name).and_then(Value::as_object)
    }

    fn group_mut(&mut self, name: &str) -> &mut Map<String, Value> {
        let entry = self
            .data
            .entry(name.to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        entry.as_object_mut().expect("grupo é objeto")
    }

    /// Soma 1 quando a assinatura repete a última; outra assinatura recomeça em 1.
    pub fn streak(&mut self, key: &str, signature: &str) -> u32 {
        let previous = self.group(STREAKS).and_then(|streaks| streaks.get(key));
        let same = previous
            .and_then(|entry| entry.get("signature"))
            .and_then(Value::as_str)
            == Some(signature);
        let count = if same {
            previous
                .and_then(|entry| entry.get("count"))
                .and_then(Value::as_u64)
                .unwrap_or(0) as u32
                + 1
        } else {
            1
        };
        self.group_mut(STREAKS).insert(
            key.to_string(),
            serde_json::json!({ "signature": signature, "count": count }),
        );
        count
    }

    pub fn tally(&mut self, key: &str) -> u32 {
        let count = self
            .group(TALLIES)
            .and_then(|tallies| tallies.get(key))
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32
            + 1;
        self.group_mut(TALLIES)
            .insert(key.to_string(), Value::from(count));
        count
    }

    /// Zera a sequência, a soma e o histórico da chave.
    pub fn reset(&mut self, key: &str) {
        for name in [STREAKS, TALLIES, HISTORY] {
            self.group_mut(name).remove(key);
        }
    }

    pub fn history(&self, key: &str) -> Vec<String> {
        self.group(HISTORY)
            .and_then(|history| history.get(key))
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Acrescenta ao histórico e guarda só os últimos `keep`.
    pub fn push_history(&mut self, key: &str, value: &str, keep: usize) {
        let mut items = self.history(key);
        items.push(value.to_string());
        let skip = items.len().saturating_sub(keep);
        let kept: Vec<Value> = items.into_iter().skip(skip).map(Value::from).collect();
        self.group_mut(HISTORY)
            .insert(key.to_string(), Value::Array(kept));
    }

    pub fn text(&self, key: &str) -> Option<String> {
        self.group(TEXTS)
            .and_then(|texts| texts.get(key))
            .and_then(Value::as_str)
            .map(str::to_string)
    }

    pub fn set_text(&mut self, key: &str, value: &str) {
        self.group_mut(TEXTS)
            .insert(key.to_string(), Value::from(value));
    }

    /// Grava num temporário e renomeia, para nunca deixar o arquivo pela metade.
    pub fn save(&self) {
        if let Err(error) = self.write() {
            eprintln!(
                "Aviso: não foi possível gravar os contadores das voltas em {}: {error}",
                self.path.display()
            );
        }
    }

    fn write(&self) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = self.path.with_extension("json.tmp");
        let content = serde_json::to_string_pretty(&Value::Object(self.data.clone()))
            .map_err(std::io::Error::other)?;
        fs::write(&temporary, content + "\n")?;
        fs::rename(&temporary, &self.path)
    }
}

#[derive(Debug, Subcommand)]
pub enum LoopsCommand {
    /// Lista as voltas de uma spec, de um projeto ou do harness, agrupadas por sinal e alvo.
    Status {
        /// ID da spec, como SPEC-001, do projeto, como PRJ-001, ou harness.
        scope: String,
    },
    /// Sugere tetos pelo percentil 75 das specs arquivadas, sem gravar nada.
    Suggest,
}

pub fn run(command: LoopsCommand) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    match command {
        LoopsCommand::Status { scope } => {
            print!("{}", status(&harness, &Scope::parse(&scope)?));
            Ok(())
        }
        LoopsCommand::Suggest => {
            print!("{}", suggest(&harness));
            Ok(())
        }
    }
}

fn status(harness: &Harness, scope: &Scope) -> String {
    let loops = list(harness, scope);
    if loops.is_empty() {
        return match scope {
            Scope::Spec(id) => format!("Nenhuma volta registrada na {id}.\n"),
            Scope::Project(id) => format!("Nenhuma volta registrada no {id}.\n"),
            Scope::Harness => "Nenhuma volta registrada no harness.\n".to_string(),
        };
    }
    let mut groups: Vec<(Signal, Target, Vec<&Loop>)> = Vec::new();
    for volta in &loops {
        match groups
            .iter_mut()
            .find(|(signal, target, _)| *signal == volta.signal && *target == volta.target)
        {
            Some((_, _, members)) => members.push(volta),
            None => groups.push((volta.signal, volta.target.clone(), vec![volta])),
        }
    }
    let mut out = format!(
        "# Voltas: {}\n\n| Sinal | Alvo | Voltas | Contagem | Teto | Freio |\n|---|---|---|---|---|---|\n",
        scope.name()
    );
    for (signal, target, members) in groups {
        let highest = members.iter().map(|volta| volta.count).max().unwrap_or(0);
        let limit = members.last().map_or(0, |volta| volta.limit);
        let brake = members.iter().any(|volta| volta.brake);
        out.push_str(&format!(
            "| {} | {target} | {} | {highest} | {limit} | {} |\n",
            signal.key(),
            members.len(),
            yes_no(brake)
        ));
    }
    out
}

fn suggest(harness: &Harness) -> String {
    let limits = limits(harness);
    let samples = archived_samples(harness);
    let mut out = String::new();
    if samples.is_empty() {
        out.push_str("Sem histórico: nenhuma spec arquivada em work/.archive.\n\n");
    }
    out.push_str("| Sinal | Teto | P75 | Amostras |\n|---|---|---|---|\n");
    for signal in Signal::ALL {
        let mut values: Vec<u32> = samples
            .iter()
            .filter_map(|spec| spec.get(&signal).copied())
            .collect();
        values.sort_unstable();
        let p75 = percentile_75(&values).map_or_else(|| "-".to_string(), |v| v.to_string());
        out.push_str(&format!(
            "| {} | {} | {p75} | {} |\n",
            signal.key(),
            limits.limit(signal),
            values.len()
        ));
    }
    out.push_str(&format!(
        "\nbrake_multiplier: {}\n",
        limits.brake_multiplier
    ));
    out
}

/// P75 pelo posto mais próximo: posição `ceil(0,75 × n)`, base 1, nas amostras ordenadas.
fn percentile_75(sorted: &[u32]) -> Option<u32> {
    if sorted.is_empty() {
        return None;
    }
    let rank = (3 * sorted.len()).div_ceil(4);
    Some(sorted[rank - 1])
}

/// Uma amostra por spec arquivada: a maior contagem de cada sinal da tabela de voltas, quando há
/// tabela, e, em toda spec, o maior `adjustments` das tarefas no sinal `ajustes-tarefa`.
fn archived_samples(harness: &Harness) -> Vec<BTreeMap<Signal, u32>> {
    let archive = harness
        .path("archive")
        .unwrap_or_else(|_| harness.root.join("work/.archive"));
    let Ok(entries) = fs::read_dir(&archive) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    dirs.iter()
        .filter_map(|dir| {
            let id = dir.file_name()?.to_str()?.to_string();
            if project::is_project_id(&id) || crate::commands::quick::task_ref::is_quick_id(&id) {
                return None;
            }
            Some(spec_sample(harness, &id, dir))
        })
        .collect()
}

fn spec_sample(harness: &Harness, id: &str, dir: &Path) -> BTreeMap<Signal, u32> {
    let scope = Scope::Spec(id.to_string());
    let mut sample = BTreeMap::new();
    if voltas_file(harness, &scope).is_file() {
        let loops = list(harness, &scope);
        for signal in Signal::ALL {
            let highest = loops
                .iter()
                .filter(|volta| volta.signal == signal)
                .map(|volta| volta.count)
                .max()
                .unwrap_or(0);
            sample.insert(signal, highest);
        }
    }
    let adjustments = max_adjustments(&dir.join("tasks"));
    let entry = sample.entry(Signal::TaskAdjustments).or_insert(0);
    *entry = (*entry).max(adjustments);
    sample
}

/// Maior `adjustments` de `tasks/*/estado.yml` e do front-matter de `tasks/*.md`.
fn max_adjustments(tasks: &Path) -> u32 {
    let Ok(entries) = fs::read_dir(tasks) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter_map(|path| {
            let file = if path.is_dir() {
                path.join("estado.yml")
            } else if path.extension().is_some_and(|ext| ext == "md") {
                path
            } else {
                return None;
            };
            fs::read_to_string(file).ok()
        })
        .filter_map(|content| adjustments_of(&content))
        .max()
        .unwrap_or(0)
}

/// Valor de `adjustments:` no YAML ou no front-matter (até o segundo `---`).
fn adjustments_of(content: &str) -> Option<u32> {
    let mut fences = 0;
    for line in content.lines() {
        if line.trim_end() == "---" {
            fences += 1;
            if fences == 2 {
                break;
            }
            continue;
        }
        if let Some(value) = line.strip_prefix("adjustments:") {
            return value.trim().parse().ok();
        }
    }
    None
}
