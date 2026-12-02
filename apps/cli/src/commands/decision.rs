//! Comandos `decision`: registro das decisões tomadas sob o aval de condução autônoma (SPEC-082).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

use anyhow::{bail, Context, Result};
use clap::Subcommand;

use crate::commands::spec::{self, AutonomyState};
use crate::harness::Harness;
use crate::support::{is_kebab_case, markdown_cell, markdown_table_rows, utc_datetime};

const DEFAULT_CHECKS: [&str; 6] = ["C1", "C2", "C3", "C4", "C5", "C6"];
const DEFAULT_EFFECTS: [&str; 5] = ["push", "tag", "release", "issue_comment", "issue_close"];
const DECISIONS_HEADER: &str =
    "| # | Data | Etapa | Decisão | Checagens | Fonte |\n|---|---|---|---|---|---|\n";

#[derive(Debug, Subcommand)]
pub enum DecisionCommand {
    /// Registra uma decisão tomada sob o aval da spec, com a fonte e as checagens.
    Log {
        spec_id: String,
        /// Texto da decisão.
        #[arg(allow_hyphen_values = true)]
        text: String,
        /// Checagens passadas, separadas por vírgula e sem espaços (as de config/autonomy.yml).
        #[arg(long, value_name = "C1,...", allow_hyphen_values = true)]
        checks: String,
        /// Etapa em que a decisão foi tomada, pelo nome da skill (kebab-case).
        #[arg(long)]
        etapa: String,
        /// De onde vem a decisão: o ID da spec, da regra ou da memória, ou a mensagem do usuário.
        #[arg(long, value_name = "FONTE", allow_hyphen_values = true)]
        fonte: String,
        /// Efeito externo da decisão, que precisa estar ligado em external_effects.
        #[arg(long, value_name = "EFEITO")]
        efeito: Option<String>,
    },
}

pub fn run(command: DecisionCommand) -> Result<()> {
    let harness = Harness::from_current_dir()?;
    match command {
        DecisionCommand::Log {
            spec_id,
            text,
            checks,
            etapa,
            fonte,
            efeito,
        } => log(
            &harness,
            &spec_id,
            &text,
            &checks,
            &etapa,
            &fonte,
            efeito.as_deref(),
        ),
    }
}

/// Arquivo das decisões da spec, usado também pela finalização.
pub(crate) fn decisions_path(harness: &Harness, spec_id: &str) -> Result<PathBuf> {
    spec::decisions_file(harness, spec_id)
}

/// Recusa quando a spec não está sob o próprio aval ativo; `refused` fecha a primeira frase.
pub(crate) fn require_autonomy(harness: &Harness, spec_id: &str, refused: &str) -> Result<()> {
    let (state, autonomy, status) = spec::autonomy_state(harness, spec_id)?;
    let autonomy = autonomy.unwrap_or_default();
    match state {
        AutonomyState::Active => Ok(()),
        AutonomyState::Missing => {
            let mut message =
                format!("a {spec_id} não está sob o aval de condução autônoma; {refused}.");
            for (other, _, _) in spec::active_autonomies(harness) {
                if other != spec_id {
                    message.push_str(&format!(" O aval ativo é da {other} e vale só para ela."));
                }
            }
            bail!("{message}")
        }
        AutonomyState::Revoked => bail!(
            "o aval da {spec_id} foi revogado em {}; {refused}. Só um novo grant, com as palavras do usuário, devolve a autonomia.",
            autonomy.revogado.unwrap_or_default()
        ),
        AutonomyState::Ended => bail!(
            "o aval da {spec_id} terminou: a spec chegou a {status} (até {}); {refused}.",
            autonomy.ate
        ),
        AutonomyState::RuleChanged => bail!(
            "a regra de confiança mudou desde o aval (config/autonomy.yml); {refused}. Pergunte ao usuário antes de seguir."
        ),
        AutonomyState::LimitReached => bail!(
            "o aval da {spec_id} atingiu o limite de {} decisões (max_decisions em config/autonomy.yml); {refused}. Pergunte ao usuário antes de seguir.",
            spec::max_decisions(harness)?
        ),
    }
}

/// Chaves e valores recuados logo abaixo de `<group>:` em `config/autonomy.yml`.
fn group_entries(harness: &Harness, group: &str) -> Option<Vec<(String, String)>> {
    let content = fs::read_to_string(harness.config_file("autonomy.yml")).ok()?;
    let header = format!("{group}:");
    let entries = content
        .lines()
        .skip_while(|line| line.trim_end() != header)
        .skip(1)
        .take_while(|line| {
            line.starts_with(' ') || line.trim().is_empty() || line.trim_start().starts_with('#')
        })
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| line.trim().split_once(':'))
        .map(|(name, value)| {
            let value = value.split('#').next().unwrap_or_default().trim();
            (name.trim().to_string(), value.to_string())
        })
        .collect();
    Some(entries)
}

fn required_checks(harness: &Harness) -> Vec<String> {
    match group_entries(harness, "checks") {
        Some(entries) if !entries.is_empty() => entries.into_iter().map(|(name, _)| name).collect(),
        _ => DEFAULT_CHECKS.iter().map(|name| name.to_string()).collect(),
    }
}

fn external_effects(harness: &Harness) -> Vec<(String, bool)> {
    match group_entries(harness, "external_effects") {
        Some(entries) => entries
            .into_iter()
            .map(|(name, value)| (name, value == "true"))
            .collect(),
        None => DEFAULT_EFFECTS
            .iter()
            .map(|name| (name.to_string(), false))
            .collect(),
    }
}

/// C6: a validação do harness da etapa, nas que têm uma.
fn stage_check(harness: &Harness, spec_id: &str, etapa: &str) -> Result<()> {
    let args: Vec<&str> = match etapa {
        "approve-spec" => vec!["spec", "approve", "validate", spec_id],
        "approve-plan" => vec!["plan", "approve", "validate", spec_id],
        "approve-task" => vec!["task", "approve", "validate", spec_id, "--all"],
        "finish-task" => {
            return crate::commands::task::finish_gate(harness, spec_id).map_err(|error| {
                anyhow::anyhow!(
                    "a validação da etapa {etapa} não passou (C6); a decisão não foi registrada.\n{error}"
                )
            })
        }
        _ => return Ok(()),
    };
    let dir = harness.root.parent().unwrap_or(&harness.root);
    let exe = std::env::current_exe().context("não foi possível achar o executável do vostok")?;
    let output = Command::new(exe).args(&args).current_dir(dir).output();
    let detail = match output {
        Ok(output) if output.status.success() => return Ok(()),
        Ok(output) => format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stderr).trim(),
            String::from_utf8_lossy(&output.stdout).trim()
        ),
        Err(error) => error.to_string(),
    };
    bail!(
        "a validação da etapa {etapa} não passou (C6); a decisão não foi registrada.\n{}",
        detail.trim()
    )
}

/// Texto de uma célula: uma linha só e com os `|` escapados.
fn cell(text: &str) -> String {
    text.replace("\r\n", " ")
        .replace(['\n', '\r'], " ")
        .replace('|', "\\|")
}

fn log(
    harness: &Harness,
    spec_id: &str,
    text: &str,
    checks: &str,
    etapa: &str,
    fonte: &str,
    efeito: Option<&str>,
) -> Result<()> {
    let text = text.trim();
    if text.is_empty() {
        bail!("a decisão não pode ficar vazia");
    }
    if !is_kebab_case(etapa) {
        bail!("etapa inválida: {etapa}; use o nome da skill, como refine-spec");
    }
    let fonte = fonte.trim();
    if fonte.is_empty() {
        bail!("a fonte não pode ficar vazia: cite o ID da spec, da regra ou da memória, ou a mensagem do usuário (C1); a decisão não foi registrada.");
    }
    require_autonomy(harness, spec_id, "a decisão não foi registrada")?;

    let required = required_checks(harness);
    let given: Vec<&str> = checks
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .collect();
    if let Some(unknown) = given
        .iter()
        .find(|item| !required.iter().any(|r| r == *item))
    {
        bail!("checagem desconhecida: {unknown}");
    }
    let missing: Vec<&str> = required
        .iter()
        .map(String::as_str)
        .filter(|name| !given.contains(name))
        .collect();
    if !missing.is_empty() {
        bail!("faltam as checagens: {}", missing.join(", "));
    }

    if let Some(effect) = efeito {
        let effects = external_effects(harness);
        match effects.iter().find(|(name, _)| name == effect) {
            None => {
                let names: Vec<&str> = effects.iter().map(|(name, _)| name.as_str()).collect();
                bail!(
                    "efeito desconhecido: {effect}; os aceitos são: {}",
                    names.join(", ")
                )
            }
            Some((_, false)) => bail!(
                "o efeito externo {effect} não está autorizado em external_effects (config/autonomy.yml) (C5); a decisão não foi registrada."
            ),
            Some(_) => {}
        }
    }
    stage_check(harness, spec_id, etapa)?;

    let mut decision = cell(text);
    if let Some(effect) = efeito {
        decision.push_str(&format!(" (efeito: {effect})"));
    }
    let path = decisions_path(harness, spec_id)?;
    let existing = fs::read_to_string(&path).ok();
    let number = existing
        .as_deref()
        .map(|content| {
            markdown_table_rows(content)
                .iter()
                .filter_map(|row| markdown_cell(row, 1).parse::<u64>().ok())
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0)
        + 1;
    let mut row = String::new();
    if existing.is_none() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("não foi possível criar {}", parent.display()))?;
        }
        row.push_str(&format!(
            "# Decisões autônomas: {spec_id}\n\n{DECISIONS_HEADER}"
        ));
    } else if existing.as_deref().is_some_and(|c| !c.ends_with('\n')) {
        row.push('\n');
    }
    row.push_str(&format!(
        "| {number} | {} | {etapa} | {decision} | {} | {} |\n",
        utc_datetime(),
        required.join(","),
        cell(fonte)
    ));
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .with_context(|| format!("não foi possível gravar {}", path.display()))?;
    file.write_all(row.as_bytes())
        .with_context(|| format!("não foi possível gravar {}", path.display()))?;
    let relative = path
        .strip_prefix(&harness.root)
        .unwrap_or(&path)
        .display()
        .to_string();
    println!("Decisão {number} registrada em {relative}.");
    Ok(())
}
