//! Ligação da spec com a issue que a originou (`--issue`) e leitura das specs arquivadas.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};

use crate::commands::cycle::outcome::Outcome;
use crate::commands::guide::after;
use crate::commands::spec::{self, Specs};
use crate::harness::Harness;
use crate::support::frontmatter_get;

const FRONT_MATTER_END: &str = "\n---\n";

struct IssueRow {
    id: String,
    line: String,
}

pub(super) fn new(specs: &Specs, title: String, issue: Option<u64>) -> Result<()> {
    let target = spec::create_new(specs, title)?;
    if let Some(issue) = issue {
        write_issue(&target, issue)?;
    }
    let id = frontmatter_get(&target, "id")?;
    after::announce(&specs.harness, after::Level::Spec, id.trim_matches('"'));
    Ok(())
}

fn write_issue(path: &Path, issue: u64) -> Result<()> {
    let content = fs::read_to_string(path)?;
    let (front_matter, body) = content.split_once(FRONT_MATTER_END).ok_or_else(|| {
        anyhow!(
            "front-matter sem fechamento em {}: corrija o template da spec",
            path.display()
        )
    })?;
    let updated = format!("{front_matter}\nissue: {issue}{FRONT_MATTER_END}{body}");
    crate::safe_write::write(path, updated)?;
    Ok(())
}

pub(super) fn list(specs: &Specs, status_filter: Option<&str>, issue: Option<u64>) -> Result<()> {
    let Some(issue) = issue else {
        return spec::list(specs, status_filter);
    };
    let rows = issue_rows(specs, status_filter, issue)?;
    let next = if rows.is_empty() {
        println!("Nenhuma spec encontrada.");
        format!("vostok spec new \"<título>\" --issue {issue}")
    } else {
        print_table(&rows);
        let ids: BTreeSet<&str> = rows.iter().map(|row| row.id.as_str()).collect();
        let ids = ids.into_iter().collect::<Vec<_>>().join(", ");
        format!("usar a spec {ids} e não criar outra para a issue {issue}")
    };
    Outcome::new(next).finish(false)
}

fn print_table(rows: &[IssueRow]) {
    println!("| ID | Título | Status | Arquivo |");
    println!("|---|---|---|---|");
    for row in rows {
        println!("{}", row.line);
    }
}

/// Specs vivas e arquivadas da issue, nessa ordem, já filtradas por status.
fn issue_rows(specs: &Specs, status_filter: Option<&str>, issue: u64) -> Result<Vec<IssueRow>> {
    let specs_dir = specs.harness.path("specs")?;
    let live = spec::markdown_files(&specs_dir)
        .into_iter()
        .map(|file| (PathBuf::from(file), specs_dir.as_path()));
    let archived = archived_spec_files(&specs.harness)?
        .into_iter()
        .map(|file| (file, specs.harness.root.as_path()));
    let wanted = issue.to_string();
    Ok(live
        .chain(archived)
        .filter(|(file, _)| frontmatter_get(file, "issue").is_ok_and(|value| value == wanted))
        .filter_map(|(file, base)| issue_row(&file, base, status_filter))
        .collect())
}

fn issue_row(file: &Path, base: &Path, status_filter: Option<&str>) -> Option<IssueRow> {
    let id = frontmatter_get(file, "id").ok()?;
    let status = frontmatter_get(file, "status").unwrap_or_default();
    if status_filter.is_some_and(|wanted| !wanted.is_empty() && wanted != status) {
        return None;
    }
    let line = table_row(file, base, &id, &status);
    Some(IssueRow { id, line })
}

fn table_row(file: &Path, base: &Path, id: &str, status: &str) -> String {
    let title = frontmatter_get(file, "title").unwrap_or_default();
    let relative = file.strip_prefix(base).unwrap_or(file);
    format!(
        "| {} | {} | {} | {} |",
        spec::table_cell(id),
        spec::table_cell(&title),
        spec::table_cell(status),
        relative.display()
    )
}

fn archived_spec_files(harness: &Harness) -> Result<Vec<PathBuf>> {
    let Ok(entries) = fs::read_dir(harness.path("archive")?) else {
        return Ok(Vec::new());
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path().join("spec.md"))
        .filter(|file| file.is_file())
        .collect();
    files.sort();
    Ok(files)
}

/// Linhas das specs canceladas, que ficam no arquivo; as finalizadas continuam fora da lista.
pub(super) fn cancelled_rows(specs: &Specs, status_filter: Option<&str>) -> Result<Vec<String>> {
    let cancelled = spec::cancelled_status(specs);
    if status_filter.is_some_and(|wanted| !wanted.is_empty() && wanted != cancelled) {
        return Ok(Vec::new());
    }
    let rows = archived_spec_files(&specs.harness)?
        .iter()
        .filter(|file| frontmatter_get(file, "status").is_ok_and(|status| status == cancelled))
        .filter_map(|file| {
            let id = frontmatter_get(file, "id").ok()?;
            Some(table_row(file, &specs.harness.root, &id, &cancelled))
        })
        .collect();
    Ok(rows)
}
