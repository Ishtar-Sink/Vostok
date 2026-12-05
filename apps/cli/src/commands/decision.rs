//! Comandos `decision`: registro das decisões tomadas sob o aval de condução autônoma (SPEC-082).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

use anyhow::{bail, Context, Result};
use clap::Subcommand;

use crate::commands::loops::{self, Observation, Scope, Signal, Target};
use crate::commands::project::{self, ProjectState};
use crate::commands::spec::{self, AutonomyState};
use crate::harness::Harness;
use crate::support::{is_kebab_case, markdown_cell, markdown_table_rows, utc_datetime};

const DEFAULT_CHECKS: [&str; 6] = ["C1", "C2", "C3", "C4", "C5", "C6"];
const DEFAULT_EFFECTS: [&str; 5] = ["push", "tag", "release", "issue_comment", "issue_close"];
const DECISIONS_HEADER: &str =
    "| # | Data | Etapa | Decisão | Checagens | Fonte |\n|---|---|---|---|---|---|\n";
const ANSWER_STAGE: &str = "resposta";
const ANSWER_SOURCE: &str = "usuário";
const ANSWER_ARROW: &str = " → ";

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
    /// Registra a resposta do usuário a uma pergunta da spec ou do projeto (PRJ-NNN), com a assinatura da pergunta; avisa quando ela já tem resposta vigente na spec ou no projeto da spec.
    Answer {
        spec_id: String,
        /// Texto da pergunta feita ao usuário.
        #[arg(long, allow_hyphen_values = true)]
        pergunta: String,
        /// Texto da resposta do usuário.
        #[arg(long, allow_hyphen_values = true)]
        resposta: String,
        /// Número da resposta anterior que esta substitui, por fato novo.
        #[arg(long, value_name = "N")]
        substitui: Option<u64>,
    },
    /// Relatório da condução: as decisões e as voltas registradas durante o último aval da spec.
    Report { spec_id: String },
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
        DecisionCommand::Answer {
            spec_id,
            pergunta,
            resposta,
            substitui,
        } => answer(&harness, &spec_id, &pergunta, &resposta, substitui),
        DecisionCommand::Report { spec_id } => report(&harness, &spec_id),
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
    let (number, relative) = append_row(
        harness,
        spec_id,
        etapa,
        &decision,
        &required.join(","),
        &cell(fonte),
    )?;
    println!("Decisão {number} registrada em {relative}.");
    Ok(())
}

/// Grava a linha no arquivo de decisões da spec, numerada pelo maior `#` + 1.
fn append_row(
    harness: &Harness,
    spec_id: &str,
    etapa: &str,
    decision: &str,
    checks: &str,
    fonte: &str,
) -> Result<(u64, String)> {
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
        "| {number} | {} | {etapa} | {decision} | {checks} | {fonte} |\n",
        utc_datetime()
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
    Ok((number, relative))
}

struct RowParts {
    number: u64,
    date: String,
    stage: String,
    text: String,
    source: String,
}

/// Número, data, etapa, texto (com o `\|` inteiro) e fonte de uma linha de decisão.
fn row_parts(row: &str) -> Option<RowParts> {
    let inner = row.trim().strip_prefix('|')?;
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let parts: Vec<&str> = inner.split('|').collect();
    if parts.len() < 6 {
        return None;
    }
    Some(RowParts {
        number: parts[0].trim().parse().ok()?,
        date: parts[1].trim().to_string(),
        stage: parts[2].trim().to_string(),
        text: parts[3..parts.len() - 2].join("|").trim().to_string(),
        source: parts[parts.len() - 1].trim().to_string(),
    })
}

struct Answer {
    number: u64,
    signature: String,
    replaces: Option<u64>,
    text: String,
}

fn answers(content: &str) -> Vec<Answer> {
    markdown_table_rows(content)
        .iter()
        .filter_map(|row| row_parts(row))
        .filter(|parts| parts.stage == ANSWER_STAGE)
        .map(|parts| {
            let mut signature = String::new();
            let mut replaces = None;
            for item in parts.source.split(", ") {
                if let Some(value) = item.strip_prefix("assinatura ") {
                    signature = value.trim().to_string();
                } else if let Some(value) = item.strip_prefix("substitui ") {
                    replaces = value.trim().parse().ok();
                }
            }
            Answer {
                number: parts.number,
                signature,
                replaces,
                text: parts.text.replace("\\|", "|"),
            }
        })
        .collect()
}

fn answer(
    harness: &Harness,
    spec_id: &str,
    pergunta: &str,
    resposta: &str,
    substitui: Option<u64>,
) -> Result<()> {
    let pergunta = pergunta.trim();
    let resposta = resposta.trim();
    if pergunta.is_empty() {
        bail!("a pergunta não pode ficar vazia");
    }
    if resposta.is_empty() {
        bail!("a resposta não pode ficar vazia");
    }
    let is_project = project::is_project_id(spec_id);
    if is_project {
        ProjectState::load(harness, spec_id)?;
    } else {
        spec::autonomy_state(harness, spec_id)?;
    }
    let content = fs::read_to_string(decisions_path(harness, spec_id)?).unwrap_or_default();
    let existing = answers(&content);
    if let Some(n) = substitui {
        if !existing.iter().any(|a| a.number == n) {
            bail!("a {spec_id} não tem a resposta {n}: o --substitui aceita só o número de uma resposta gravada pelo decision answer");
        }
        if let Some(other) = existing.iter().find(|a| a.replaces == Some(n)) {
            bail!(
                "a resposta {n} já foi substituída pela {}; substitua a {}",
                other.number,
                other.number
            );
        }
    }
    let signature = loops::signature(&[pergunta]);
    let current: Vec<&Answer> = if substitui.is_some() {
        Vec::new()
    } else {
        current_answers(&existing, &signature)
    };
    let mut fonte = format!("{ANSWER_SOURCE}, assinatura {signature}");
    if let Some(n) = substitui {
        fonte.push_str(&format!(", substitui {n}"));
    }
    let (number, relative) = append_row(
        harness,
        spec_id,
        ANSWER_STAGE,
        &format!("{}{ANSWER_ARROW}{}", cell(pergunta), cell(resposta)),
        "-",
        &fonte,
    )?;
    match substitui {
        Some(n) => println!("Resposta {number} registrada em {relative} (substitui a {n})."),
        None => println!("Resposta {number} registrada em {relative}."),
    }
    if let Some(last) = current.last() {
        println!("Já respondida na resposta {}: {}", last.number, last.text);
        let scope = if is_project {
            Scope::Project(spec_id.into())
        } else {
            Scope::Spec(spec_id.into())
        };
        let volta = loops::observe(
            harness,
            &scope,
            Observation {
                signal: Signal::RepeatedQuestion,
                target: Target::Spec(spec_id.into()),
                signature,
                count: current.len() as u32 + 1,
                detail: format!("resposta vigente {}: {}", last.number, last.text),
            },
        );
        if let Some(volta) = volta {
            print!("{}", loops::block_for(harness, &scope, &[volta]));
        }
    } else if substitui.is_none() && !is_project {
        if let Some((parent, n, text)) = project_current_answer(harness, spec_id, &signature) {
            println!("Já respondida no {parent}, resposta {n}: {text}");
            let scope = Scope::Project(parent.clone());
            let volta = loops::observe(
                harness,
                &scope,
                Observation {
                    signal: Signal::RepeatedQuestion,
                    target: Target::Spec(spec_id.into()),
                    signature,
                    count: 2,
                    detail: format!("resposta vigente do {parent}, {n}: {text}"),
                },
            );
            if let Some(volta) = volta {
                print!("{}", loops::block_for(harness, &scope, &[volta]));
            }
        }
    }
    Ok(())
}

/// As respostas de mesma assinatura que nenhuma outra substitui.
fn current_answers<'a>(existing: &'a [Answer], signature: &str) -> Vec<&'a Answer> {
    existing
        .iter()
        .filter(|a| a.signature == signature)
        .filter(|a| !existing.iter().any(|o| o.replaces == Some(a.number)))
        .collect()
}

/// Resposta vigente do projeto da spec para a pergunta: (projeto, número, texto).
pub(crate) fn project_current_answer(
    harness: &Harness,
    spec_id: &str,
    signature: &str,
) -> Option<(String, u64, String)> {
    let parent = project::parent_of(harness, spec_id)?;
    let content = fs::read_to_string(decisions_path(harness, &parent).ok()?).ok()?;
    let existing = answers(&content);
    let last = current_answers(&existing, signature).last().copied()?;
    Some((parent, last.number, last.text.clone()))
}

fn within(date: &str, since: &str, until: Option<&str>) -> bool {
    date >= since && until.is_none_or(|until| date <= until)
}

fn report(harness: &Harness, spec_id: &str) -> Result<()> {
    let (_, autonomy, _) = spec::autonomy_state(harness, spec_id)?;
    let Some(autonomy) = autonomy else {
        bail!("a {spec_id} não teve aval de condução autônoma; não há relatório da condução");
    };
    let since = autonomy.data.as_str();
    let until = autonomy.revogado.as_deref();
    let mut head = format!(
        "Aval: desde {}, até {}, dado em {}.",
        autonomy.desde, autonomy.ate, autonomy.data
    );
    if let Some(revoked) = until {
        head.push_str(&format!(" Revogado em {revoked}."));
    }
    println!("# Relatório da condução: {spec_id}\n\n{head}\n");

    let content = fs::read_to_string(decisions_path(harness, spec_id)?).unwrap_or_default();
    let rows: Vec<RowParts> = markdown_table_rows(&content)
        .iter()
        .filter_map(|row| row_parts(row))
        .filter(|parts| within(&parts.date, since, until))
        .collect();
    println!("## Decisões\n");
    if rows.is_empty() {
        println!("Nenhuma decisão registrada no aval.");
    } else {
        println!("| # | Etapa | Decisão | Fonte |\n|---|---|---|---|");
        for row in &rows {
            println!(
                "| {} | {} | {} | {} |",
                row.number, row.stage, row.text, row.source
            );
        }
    }

    let all = loops::list(harness, &Scope::Spec(spec_id.into()));
    let total = all.len();
    let inside: Vec<_> = all
        .into_iter()
        .filter(|volta| within(&volta.date, since, until))
        .collect();
    println!("\n## Voltas\n");
    if inside.is_empty() {
        println!("Nenhuma volta registrada no aval.");
    } else {
        println!(
            "| # | Data | Sinal | Alvo | Assinatura | Contagem | Teto | Freio |\n|---|---|---|---|---|---|---|---|"
        );
        for volta in &inside {
            println!(
                "| {} | {} | {} | {} | {} | {} | {} | {} |",
                volta.number,
                volta.date,
                volta.signal.key(),
                volta.target,
                volta.signature,
                volta.count,
                volta.limit,
                if volta.brake { "sim" } else { "não" }
            );
        }
    }
    println!(
        "\nVoltas no aval: {} de {total} registradas na spec.",
        inside.len()
    );
    Ok(())
}
