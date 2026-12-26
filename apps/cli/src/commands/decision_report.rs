//! `vostok decision report`: as decisões e as voltas do último aval da spec, aberta ou arquivada
//! (SPEC-082, SPEC-129).

use std::fs;
use std::io;
use std::path::Path;

use anyhow::{bail, Context, Result};

use super::decision::{decisions_path, row_parts, RowParts};
use crate::commands::loops::{self, Scope};
use crate::commands::spec::Autonomy;
use crate::harness::Harness;
use crate::support::markdown_table_rows;

const ARCHIVED_DECISIONS: &str = "decisoes.md";

pub(super) fn report(harness: &Harness, spec_id: &str) -> Result<()> {
    let Some(autonomy) = super::quick::aval::autonomy_of(harness, spec_id)? else {
        bail!("a {spec_id} não teve aval de condução autônoma; não há relatório da condução");
    };
    let content = decisions_of(harness, spec_id)?;
    let since = autonomy.data.as_str();
    let until = autonomy.revogado.as_deref();
    print_head(spec_id, &autonomy);
    print_decisions(&content, since, until);
    print_loops(harness, spec_id, since, until);
    Ok(())
}

fn read_if_present(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(content) => Ok(Some(content)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| {
            format!(
                "não foi possível ler {}; confira se é um arquivo de texto com permissão de leitura",
                path.display()
            )
        }),
    }
}

/// O arquivo aberto vale enquanto existe; o arquivamento o leva para a pasta da spec.
fn decisions_of(harness: &Harness, spec_id: &str) -> Result<String> {
    if let Some(open) = read_if_present(&decisions_path(harness, spec_id)?)? {
        return Ok(open);
    }
    let archived = harness
        .path("archive")?
        .join(spec_id)
        .join(ARCHIVED_DECISIONS);
    Ok(read_if_present(&archived)?.unwrap_or_default())
}

fn within(date: &str, since: &str, until: Option<&str>) -> bool {
    date >= since && until.is_none_or(|until| date <= until)
}

fn print_head(spec_id: &str, autonomy: &Autonomy) {
    let mut head = format!(
        "Aval: desde {}, até {}, dado em {}.",
        autonomy.desde, autonomy.ate, autonomy.data
    );
    if let Some(revoked) = &autonomy.revogado {
        head.push_str(&format!(" Revogado em {revoked}."));
    }
    println!("# Relatório da condução: {spec_id}\n\n{head}\n");
}

fn print_decisions(content: &str, since: &str, until: Option<&str>) {
    let rows: Vec<RowParts> = markdown_table_rows(content)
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
}

fn print_loops(harness: &Harness, spec_id: &str, since: &str, until: Option<&str>) {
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
}
