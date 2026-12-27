//! Rodadas da revisão sem contexto de spec e de plano: limite, registro em
//! `work/revisoes/<SPEC_ID>.yml` e a rodada que vale para a versão atual (SPEC-113, RF-16 e RF-17).

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};

use crate::commands::review::{files_of, finding_cells, relative, DEFAULT_TABLE, NO_FINDINGS};
use crate::commands::shown_version::version_of;
use crate::commands::spec::decisions_file;
use crate::commands::spec_shown::front_matter_body;
use crate::harness::Harness;
use crate::support::{
    config_get, frontmatter_get, markdown_cell, markdown_section, markdown_table_rows, sha256_hex,
    utc_datetime,
};

const MAX_ROUNDS: u32 = 5;
/// Revisões ligadas quando a chave não está no `main.yml`.
const ON_BY_DEFAULT: [&str; 2] = ["task", "code"];
const DEFAULT_ROUNDS: u32 = 1;
const SPEC_FLOW: &str = "spec";
const PLAN_FLOW: &str = "plan";
const REGISTRY_DIR: &str = "revisoes";
const HISTORY_SECTION: &str = "Histórico de ajustes";
const HISTORY_NUMBER: usize = 1;
const HISTORY_ORIGIN: usize = 3;
const FINDING_COLUMNS: usize = 5;

/// Uma rodada gravada da revisão de spec ou de plano.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReviewRound {
    pub round: u32,
    pub date: String,
    pub version: String,
    pub findings: u32,
    pub scope_changes: u32,
    /// Ajustes que o documento tinha ao ser revisado.
    pub adjustments: u64,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Registry {
    spec: Vec<ReviewRound>,
    plan: Vec<ReviewRound>,
}

impl Registry {
    fn of(&mut self, flow: &str) -> &mut Vec<ReviewRound> {
        if flow == PLAN_FLOW {
            &mut self.plan
        } else {
            &mut self.spec
        }
    }
}

pub(crate) fn applies(flow: &str) -> bool {
    [SPEC_FLOW, PLAN_FLOW].contains(&flow)
}

/// Ausente ou vazia vale 1; fora de 1 a 5 é recusado.
pub(crate) fn rounds(harness: &Harness, flow: &str) -> Result<u32> {
    let key = format!("review_rounds.{flow}");
    let Ok(value) = config_get(&harness.config_file("main.yml"), &key) else {
        return Ok(DEFAULT_ROUNDS);
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(DEFAULT_ROUNDS);
    }
    match value.parse::<u32>() {
        Ok(number) if (1..=MAX_ROUNDS).contains(&number) => Ok(number),
        _ => bail!(
            "valor inválido em config/main.yml ({key}): '{value}'; use um número de 1 a {MAX_ROUNDS}"
        ),
    }
}

/// Ausente ou vazia vale o padrão de `ON_BY_DEFAULT`; true liga; false desliga; outro valor é recusado.
pub(crate) fn enabled(harness: &Harness, flow: &str) -> Result<bool> {
    let key = format!("review.{flow}");
    match config_get(&harness.config_file("main.yml"), &key) {
        Err(_) => Ok(ON_BY_DEFAULT.contains(&flow)),
        Ok(value) => match value.as_str() {
            "" => Ok(ON_BY_DEFAULT.contains(&flow)),
            "true" => Ok(true),
            "false" => Ok(false),
            other => {
                bail!("valor inválido em config/main.yml ({key}): '{other}'; use true ou false")
            }
        },
    }
}

pub(crate) fn read_input() -> Result<String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|error| anyhow!("não foi possível ler a entrada padrão: {error}"))?;
    Ok(input)
}

fn registry_file(harness: &Harness, spec_id: &str) -> Result<PathBuf> {
    let decisions = decisions_file(harness, spec_id)?;
    let work = decisions
        .parent()
        .and_then(Path::parent)
        .unwrap_or(&harness.root);
    Ok(work.join(REGISTRY_DIR).join(format!("{spec_id}.yml")))
}

fn load(file: &Path) -> Result<Registry> {
    if !file.is_file() {
        return Ok(Registry::default());
    }
    let content = fs::read_to_string(file)
        .with_context(|| format!("não foi possível ler {}", file.display()))?;
    parse(&content).map_err(|line| {
        anyhow!(
            "não foi possível ler {}: linha inesperada '{line}'; corrija ou apague o arquivo",
            file.display()
        )
    })
}

/// Lê o registro no formato exato de `render`; devolve a primeira linha fora dele.
fn parse(content: &str) -> std::result::Result<Registry, String> {
    let mut registry = Registry::default();
    let mut flow = "";
    let mut lines = content.lines();
    while let Some(line) = lines.next() {
        match line {
            "spec:" | "spec: []" => flow = SPEC_FLOW,
            "plan:" | "plan: []" => flow = PLAN_FLOW,
            _ if flow.is_empty() => return Err(line.to_string()),
            _ => {
                let round = field(line, "  - rodada: ")?;
                let mut next = |prefix: &str| {
                    let line = lines.next().unwrap_or_default();
                    let value = line.strip_prefix(prefix).ok_or(line)?;
                    Ok::<&str, String>(value)
                };
                let date = next("    data: ")?.to_string();
                let version = next("    versao: ")?.to_string();
                let findings = next("    achados: ")?;
                let scope_changes = next("    muda_escopo: ")?;
                let adjustments = next("    ajustes: ")?;
                registry.of(flow).push(ReviewRound {
                    round,
                    date,
                    version,
                    findings: number(findings)?,
                    scope_changes: number(scope_changes)?,
                    adjustments: number(adjustments)?,
                });
            }
        }
    }
    Ok(registry)
}

fn field<T: std::str::FromStr>(line: &str, prefix: &str) -> std::result::Result<T, String> {
    number(line.strip_prefix(prefix).ok_or(line)?)
}

fn number<T: std::str::FromStr>(value: &str) -> std::result::Result<T, String> {
    value.parse().map_err(|_| value.to_string())
}

fn render(registry: &Registry) -> String {
    let list = |flow: &str, rounds: &[ReviewRound]| {
        if rounds.is_empty() {
            return format!("{flow}: []\n");
        }
        let items: String = rounds
            .iter()
            .map(|item| {
                format!(
                    "  - rodada: {}\n    data: {}\n    versao: {}\n    achados: {}\n    \
                     muda_escopo: {}\n    ajustes: {}\n",
                    item.round,
                    item.date,
                    item.version,
                    item.findings,
                    item.scope_changes,
                    item.adjustments
                )
            })
            .collect();
        format!("{flow}:\n{items}")
    };
    list(SPEC_FLOW, &registry.spec) + &list(PLAN_FLOW, &registry.plan)
}

/// O documento revisado, com o que decide se uma rodada gravada ainda vale para ele.
struct Reviewed {
    file: PathBuf,
    content: String,
    version: String,
}

impl Reviewed {
    fn load(harness: &Harness, flow: &str, spec_id: &str) -> Result<Self> {
        let (files, _) = files_of(harness, flow, spec_id, &[])?;
        let file = files
            .into_iter()
            .next()
            .ok_or_else(|| anyhow!("nenhum documento para revisar em {spec_id}"))?;
        let content = fs::read_to_string(&file)
            .with_context(|| format!("não foi possível ler {}", file.display()))?;
        let version = if flow == PLAN_FLOW {
            version_of(content.as_bytes())
        } else {
            version_of(front_matter_body(&content).as_bytes())
        };
        Ok(Self {
            file,
            content,
            version,
        })
    }

    fn adjustments(&self) -> u64 {
        frontmatter_get(&self.file, "adjustments")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(0)
    }

    /// RN-06: tudo o que mudou desde a rodada foi registrado e veio do revisor.
    fn changed_only_by_reviewer(&self, harness: &Harness, since: u64) -> bool {
        let body_hash = sha256_hex(front_matter_body(&self.content).as_bytes());
        if frontmatter_get(&self.file, "content_hash").ok() != Some(body_hash) {
            return false;
        }
        let reviewer = config_get(
            &harness.config_file("specs.yml"),
            "adjustment_origins.reviewer",
        )
        .unwrap_or_else(|_| "revisor".to_string());
        let history = markdown_section(&self.content, HISTORY_SECTION).unwrap_or_default();
        let origins: Vec<String> = markdown_table_rows(&history)
            .iter()
            .filter(|row| {
                markdown_cell(row, HISTORY_NUMBER)
                    .parse::<u64>()
                    .is_ok_and(|number| number > since)
            })
            .map(|row| markdown_cell(row, HISTORY_ORIGIN))
            .collect();
        !origins.is_empty() && origins.iter().all(|origin| *origin == reviewer)
    }
}

/// A última rodada gravada, quando ela ainda vale para a versão atual do documento.
pub(crate) fn current_round(
    harness: &Harness,
    flow: &str,
    spec_id: &str,
) -> Result<Option<ReviewRound>> {
    let mut registry = load(&registry_file(harness, spec_id)?)?;
    let Some(last) = registry.of(flow).pop() else {
        return Ok(None);
    };
    let reviewed = Reviewed::load(harness, flow, spec_id)?;
    let valid = last.version == reviewed.version
        || reviewed.changed_only_by_reviewer(harness, last.adjustments);
    Ok(valid.then_some(last))
}

/// A rodada usada quando `--rodada` não é informada.
pub(crate) fn default_round(harness: &Harness, flow: &str, spec_id: &str) -> Result<u32> {
    if !applies(flow) {
        return Ok(1);
    }
    let last = current_round(harness, flow, spec_id)?;
    Ok(last.map_or(1, |last| last.round.saturating_add(1)))
}

/// Achados e quantos mudam o escopo, lidos da resposta do revisor.
fn count_findings(input: &str) -> Result<(u32, u32)> {
    let refuse =
        |reason: String| anyhow!("{reason}; formato esperado:\n{DEFAULT_TABLE}\nou {NO_FINDINGS}");
    if input.trim() == NO_FINDINGS {
        return Ok((0, 0));
    }
    let header = DEFAULT_TABLE.lines().next().unwrap_or_default();
    let mut lines = input.lines().map(str::trim);
    if !lines.any(|line| line == header) {
        return Err(refuse("a entrada não traz a tabela de achados".into()));
    }
    let (mut findings, mut scope_changes) = (0, 0);
    let rows = lines
        .skip_while(|line| line.starts_with("|---"))
        .take_while(|line| line.starts_with('|'));
    for row in rows {
        findings += 1;
        let cells = finding_cells(row);
        if cells.len() != FINDING_COLUMNS || cells[0].parse::<u32>().is_err() {
            return Err(refuse(format!(
                "a linha {findings} não tem o número e as cinco colunas"
            )));
        }
        match cells[FINDING_COLUMNS - 1].as_str() {
            "sim" => scope_changes += 1,
            "não" => {}
            other => {
                return Err(refuse(format!(
                    "'{other}' na linha {findings} não é sim nem não em \"Muda o escopo\""
                )))
            }
        }
    }
    if findings == 0 {
        return Err(refuse("a tabela de achados não tem linhas".into()));
    }
    Ok((findings, scope_changes))
}

pub(crate) fn record(
    harness: &Harness,
    flow: &str,
    spec_id: &str,
    round: Option<u32>,
) -> Result<()> {
    let round = match round {
        Some(round) => round,
        None => default_round(harness, flow, spec_id)?,
    };
    let limit = rounds(harness, flow)?;
    if round == 0 || round > limit {
        bail!("rodada {round} fora do limite de 1 a {limit} (review_rounds.{flow})");
    }
    let (findings, scope_changes) = count_findings(&read_input()?)?;
    let reviewed = Reviewed::load(harness, flow, spec_id)?;
    let file = registry_file(harness, spec_id)?;
    let mut registry = load(&file)?;
    registry.of(flow).push(ReviewRound {
        round,
        date: utc_datetime(),
        adjustments: reviewed.adjustments(),
        version: reviewed.version,
        findings,
        scope_changes,
    });
    save(&file, &registry)?;
    let project_root = harness.root.parent().unwrap_or(&harness.root);
    println!(
        "Revisão de {flow} da {spec_id} gravada em {}: rodada {round} de {limit}, {findings} achado(s), {scope_changes} com mudança de escopo.",
        relative(project_root, &file)
    );
    Ok(())
}

fn save(file: &Path, registry: &Registry) -> Result<()> {
    let write_error = || format!("não foi possível gravar {}", file.display());
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).with_context(write_error)?;
    }
    let temporary = file.with_extension("yml.tmp");
    fs::write(&temporary, render(registry)).with_context(write_error)?;
    fs::rename(&temporary, file).with_context(write_error)
}
