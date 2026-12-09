//! O painel lê o aval da spec e do projeto gravados pelo registro comum (SPEC-103, RF-32).

use super::read::{autonomy_json, project_autonomy_json};
use crate::commands::autonomy::record::{Record, Target};

fn record(target: Target, desde: &str) -> Record {
    Record {
        target,
        desde: desde.into(),
        ate: "implemented".into(),
        pai: None,
        plano: "abc".into(),
        regra: "r1".into(),
        motivo: "conduz até a implementação".into(),
        data: "2026-12-01T12:00:00Z".into(),
        revogado: None,
        revogado_motivo: None,
        extras: Vec::new(),
    }
}

fn spec_record() -> Record {
    Record {
        pai: Some("PRJ-001".into()),
        ..record(Target::Spec("SPEC-001".into()), "planned")
    }
}

fn spec_markdown(record: &Record) -> String {
    format!(
        "---\nid: SPEC-001\nstatus: planned\n{}\n---\n\n# Corpo\n",
        record.block_lines().join("\n")
    )
}

#[test]
fn painel_reads_the_new_spec_block() {
    let json = autonomy_json(&spec_markdown(&spec_record()));
    for expected in [
        "\"desde\":\"planned\"",
        "\"ate\":\"implemented\"",
        "\"motivo\":\"conduz até a implementação\"",
        "\"data\":\"2026-12-01T12:00:00Z\"",
        "\"revogado\":\"\"",
        "\"projeto\":\"PRJ-001\"",
    ] {
        assert!(json.contains(expected), "{expected}: {json}");
    }
}

#[test]
fn painel_reads_a_revoked_new_spec_block() {
    let mut revoked = spec_record();
    revoked.revoke("2026-12-01T13:00:00Z", "pare");
    let json = autonomy_json(&spec_markdown(&revoked));
    assert!(
        json.contains("\"revogado\":\"2026-12-01T13:00:00Z\""),
        "{json}"
    );
    assert!(json.contains("\"revogado_motivo\":\"pare\""), "{json}");
}

#[test]
fn painel_reads_the_new_project_block() {
    let project = Record {
        extras: vec![
            ("correlation_hash".into(), "abc123def456".into()),
            ("children_hash".into(), "0123456789ab".into()),
        ],
        ..record(Target::Project("PRJ-001".into()), "clear")
    };
    let content = format!(
        "id: PRJ-001\nstatus: clear\n{}\n",
        project.block_lines().join("\n")
    );
    let value = project_autonomy_json(&content);
    assert_eq!(value["desde"], "clear");
    assert_eq!(value["revogado"], "");
    assert_eq!(value["correlation_hash"], "abc123def456");
}
