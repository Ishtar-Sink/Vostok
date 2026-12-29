//! Criação do relato de defeito e da sugestão já preenchidos e a versão do conteúdo (SPEC-114).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{anyhow, bail, Result};

use crate::commands::bug::{body_of, section, without_comments};
use crate::commands::cycle::outcome::{Outcome, StopKind};
use crate::harness::Harness;
use crate::manifest;
use crate::support::{
    clean_title, current_dir, render, sha256_hex, slugify, utc_datetime, yaml_escape,
};

const VERSION_LEN: usize = 12;
const DATE_LEN: usize = 10;

/// O que muda entre a criação de um relato e a de uma sugestão.
pub(crate) struct NewReport<'a> {
    pub dir: PathBuf,
    pub template: &'a str,
    pub title_key: &'a str,
    pub version_key: &'a str,
    pub check_command: &'a str,
    pub stop_reason: &'a str,
}

pub(crate) fn system_info(flag: &str) -> Result<String> {
    let failure = || anyhow!("não foi possível rodar uname: confira o PATH");
    let output = Command::new("uname")
        .arg(flag)
        .output()
        .map_err(|_| failure())?;
    if !output.status.success() {
        return Err(failure());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Resumo do conteúdo sem a linha `issue:` do front-matter, que só muda ao publicar.
pub(crate) fn content_version(content: &str) -> String {
    let mut fences = 0;
    let mut kept = String::with_capacity(content.len());
    for line in content.split_inclusive('\n') {
        if line.trim_end() == "---" {
            fences += 1;
        }
        if fences == 1 && line.starts_with("issue:") {
            continue;
        }
        kept.push_str(line);
    }
    let mut version = sha256_hex(kept.as_bytes());
    version.truncate(VERSION_LEN);
    version
}

pub(crate) fn finish_accepted(version: &str, next: &str) -> Result<()> {
    println!("Versão: {version}");
    Outcome::new(next)
        .stopped(
            StopKind::User,
            "a publicação precisa da autorização do usuário",
        )
        .finish(false)
}

pub(crate) fn create(harness: &Harness, spec: &NewReport, summary: &str) -> Result<()> {
    let summary = clean_title(summary)?;
    let slug = slugify(&summary);
    if slug.is_empty() {
        bail!("o resumo precisa ter letras ou números");
    }
    let created_at = utc_datetime();
    let path = spec
        .dir
        .join(format!("{}-{slug}.md", &created_at[..DATE_LEN]));
    let shown = relative_to_current_dir(&path)?;
    if path.exists() {
        bail!("o arquivo {shown} já existe: use outro resumo ou edite o existente");
    }
    let content = prefilled(harness, spec, &summary, created_at)?;
    fs::create_dir_all(&spec.dir)?;
    crate::safe_write::write(&path, &content)?;
    print_pending_sections(&shown, &content);
    Outcome::new(format!(
        "preencher as seções e rodar {} {shown}",
        spec.check_command
    ))
    .stopped(StopKind::Agent, spec.stop_reason)
    .finish(false)
}

fn prefilled(
    harness: &Harness,
    spec: &NewReport,
    summary: &str,
    created_at: String,
) -> Result<String> {
    let template = fs::read_to_string(harness.path("templates")?.join(spec.template))?;
    let system = format!("vostok {}, {}", manifest::VERSION, system_info("-sr")?);
    let values = HashMap::from([
        (spec.title_key, yaml_escape(summary)),
        ("CREATED_AT", created_at),
        (spec.version_key, system),
    ]);
    Ok(render(&template, &values))
}

fn print_pending_sections(file: &str, content: &str) {
    println!("Arquivo criado: {file}");
    println!("Seções a preencher:");
    let body = without_comments(body_of(content));
    for heading in body.lines().filter(|line| line.starts_with("## ")) {
        if section(&body, heading).is_some_and(|text| text.contains("#{")) {
            println!("- {}", heading.trim_start_matches("## "));
        }
    }
}

fn relative_to_current_dir(path: &Path) -> Result<String> {
    let current = current_dir()?;
    let shown = path.strip_prefix(&current).unwrap_or(path);
    Ok(shown.display().to_string())
}
