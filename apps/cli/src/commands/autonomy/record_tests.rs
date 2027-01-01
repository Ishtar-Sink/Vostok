//! Testes do registro comum do aval.

use super::record::*;

fn task_target() -> Target {
    Target::Task {
        spec: "SPEC-001".into(),
        task: "TASK-24".into(),
    }
}

fn record(target: Target) -> Record {
    Record {
        target,
        desde: "approved".into(),
        ate: "done".into(),
        pai: None,
        plano: "abc".into(),
        regra: "r1".into(),
        motivo: "vai \"já\"".into(),
        data: "2026-12-09T12:00:00Z".into(),
        revogado: None,
        revogado_motivo: None,
        extras: Vec::new(),
    }
}

fn spec_record() -> Record {
    Record {
        desde: "planned".into(),
        ate: "implemented".into(),
        plano: String::new(),
        motivo: "vai".into(),
        ..record(Target::Spec("SPEC-001".into()))
    }
}

fn parse(target: &Target, text: &str) -> anyhow::Result<Option<Record>> {
    let lines: Vec<&str> = text.lines().collect();
    parse_block(target, &lines)
}

const PUBLISHED_SPEC: &str = "id: SPEC-001\nstatus: planned\nautonomy:\n  desde: planned\n  ate: implemented\n  motivo: \"conduz até a implementação\"\n  data: 2026-12-01T12:00:00Z\n  regra: abc123\n  projeto: PRJ-001\n  revogado: null\ntitle: \"x\"\n";

const PUBLISHED_PROJECT: &str = "id: PRJ-001\nstatus: clear\nautonomy:\n  desde: clear\n  ate: implemented\n  motivo: \"conduz o projeto\"\n  data: 2026-12-01T12:00:00Z\n  correlation_hash: abc123def456\n  children_hash: 0123456789ab\n  revogado: null\n";

#[test]
fn level_from_kind_reads_the_hierarchy_kinds() {
    assert_eq!(Level::from_kind("project"), Some(Level::Project));
    assert_eq!(Level::from_kind("spec"), Some(Level::Spec));
    assert_eq!(Level::from_kind("task"), Some(Level::Task));
    assert_eq!(Level::from_kind("story"), Some(Level::Story));
    assert_eq!(Level::from_kind("subtask"), None);
}

#[test]
fn target_id_of_a_task_carries_the_spec() {
    assert_eq!(task_target().id(), "SPEC-001/TASK-24");
    assert_eq!(task_target().level(), Level::Task);
}

#[test]
fn block_lines_write_the_eleven_fields_in_order() {
    assert_eq!(
        record(task_target()).block_lines(),
        [
            "autonomy:",
            "  nivel: task",
            "  id: SPEC-001/TASK-24",
            "  desde: approved",
            "  ate: done",
            "  pai: null",
            "  plano: abc",
            "  regra: r1",
            "  motivo: \"vai \\\"já\\\"\"",
            "  data: 2026-12-09T12:00:00Z",
            "  revogado: null",
            "  revogado_motivo: null",
        ]
    );
}

#[test]
fn block_lines_of_a_spec_with_pai_add_projeto() {
    let record = Record {
        pai: Some("PRJ-001".into()),
        ..spec_record()
    };
    let lines = record.block_lines();
    assert_eq!(lines[5], "  pai: PRJ-001");
    assert_eq!(lines[6], "  plano: null");
    assert_eq!(lines.last().unwrap(), "  projeto: PRJ-001");
    assert_eq!(lines.len(), 13);
}

#[test]
fn block_lines_keep_the_extras_in_order() {
    let record = Record {
        extras: vec![
            ("correlation_hash".into(), "abc123def456".into()),
            ("children_hash".into(), "0123456789ab".into()),
        ],
        ..record(Target::Project("PRJ-001".into()))
    };
    let lines = record.block_lines();
    assert_eq!(
        lines[lines.len() - 3..],
        [
            "  revogado_motivo: null",
            "  correlation_hash: abc123def456",
            "  children_hash: 0123456789ab",
        ]
    );
}

#[test]
fn parse_reads_the_published_spec_block() {
    let record = parse(&Target::Spec("SPEC-001".into()), PUBLISHED_SPEC)
        .unwrap()
        .unwrap();
    assert_eq!(record.target, Target::Spec("SPEC-001".into()));
    assert_eq!(record.pai.as_deref(), Some("PRJ-001"));
    assert_eq!(record.plano, "");
    assert_eq!(record.regra, "abc123");
    assert_eq!(record.motivo, "conduz até a implementação");
    assert_eq!(record.desde, "planned");
    assert_eq!(record.revogado, None);
    assert!(record.extras.is_empty(), "{:?}", record.extras);
}

#[test]
fn parse_reads_the_published_project_block() {
    let record = parse(&Target::Project("PRJ-001".into()), PUBLISHED_PROJECT)
        .unwrap()
        .unwrap();
    assert_eq!(record.regra, "");
    assert_eq!(record.desde, "clear");
    assert_eq!(record.motivo, "conduz o projeto");
    assert_eq!(record.extra("correlation_hash"), Some("abc123def456"));
    assert_eq!(record.extra("children_hash"), Some("0123456789ab"));
}

#[test]
fn parse_round_trips_the_new_block() {
    let mut revoked = Record {
        pai: Some("PRJ-001".into()),
        ..spec_record()
    };
    revoked.revoke("2026-12-09T13:00:00Z", "pare \"já\"");
    for original in [record(task_target()), revoked] {
        let lines = original.block_lines();
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let parsed = parse_block(&original.target, &refs).unwrap();
        assert_eq!(parsed, Some(original));
    }
}

#[test]
fn parse_without_block_or_with_null_is_none() {
    let target = Target::Spec("SPEC-001".into());
    assert_eq!(parse(&target, "id: SPEC-001\n").unwrap(), None);
    assert_eq!(parse(&target, "autonomy: null\nid: x\n").unwrap(), None);
    assert_eq!(parse(&target, "autonomy: ~\n").unwrap(), None);
}

#[test]
fn parse_without_desde_fails_naming_the_field() {
    let target = Target::Spec("SPEC-001".into());
    for field in ["desde", "ate", "data"] {
        let text: String = PUBLISHED_SPEC
            .lines()
            .filter(|line| !line.starts_with(&format!("  {field}:")))
            .map(|line| format!("{line}\n"))
            .collect();
        let error = parse(&target, &text).unwrap_err().to_string();
        assert!(
            error.contains(&format!("sem o campo {field}")),
            "{field}: {error}"
        );
    }
}

#[test]
fn parse_with_another_nivel_or_id_fails() {
    let spec = Target::Spec("SPEC-001".into());
    let as_task = PUBLISHED_SPEC.replace("autonomy:\n", "autonomy:\n  nivel: task\n");
    let error = parse(&spec, &as_task).unwrap_err().to_string();
    assert!(error.contains("nivel task"), "{error}");
    let other = PUBLISHED_SPEC.replace("autonomy:\n", "autonomy:\n  id: SPEC-002\n");
    let error = parse(&spec, &other).unwrap_err().to_string();
    assert!(error.contains("id SPEC-002"), "{error}");
}

#[test]
fn history_item_is_one_flow_line() {
    assert_eq!(
        spec_record().history_item(),
        "  - {nivel: spec, id: SPEC-001, desde: planned, ate: implemented, pai: null, plano: null, regra: r1, motivo: \"vai\", data: 2026-12-09T12:00:00Z, revogado: null, revogado_motivo: null}"
    );
}

#[test]
fn revoke_fills_date_and_reason() {
    let mut record = spec_record();
    assert!(!record.is_revoked());
    record.revoke("2026-12-09T13:00:00Z", "pare");
    assert!(record.is_revoked());
    assert_eq!(record.revogado.as_deref(), Some("2026-12-09T13:00:00Z"));
    assert_eq!(record.revogado_motivo.as_deref(), Some("pare"));
}
