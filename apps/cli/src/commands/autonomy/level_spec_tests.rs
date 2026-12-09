//! Testes de unidade do nível spec: igualdade ao próximo portão de hoje e destinos (SPEC-103, TASK-02).

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::level::{self, Destinations, Standing, Step};
use super::record::{Record, Target};
use super::rule;
use crate::commands::spec::{self, Specs};
use crate::harness::Harness;

const MAIN: &str = "paths:\n  specs: ./work/specs\n  tasks: ./work/tasks\n  state: ./.state\n  archive: ./work/.archive\n  projects: ./work/projects\n  plans: ./work/plans\n  root: ../\n";
const DATE: &str = "2026-12-01T12:00:00Z";

fn harness() -> (TempDir, Harness) {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("vostok");
    fs::create_dir_all(root.join("config")).unwrap();
    fs::write(root.join("config/main.yml"), MAIN).unwrap();
    put(
        &root.join("config/tasks.yml"),
        include_str!("../../../../../packages/harness/config/tasks.yml"),
    );
    put(
        &root.join("config/specs.yml"),
        include_str!("../../../../../packages/harness/config/specs.yml"),
    );
    (dir, Harness { root })
}

fn put(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn target() -> Target {
    Target::Spec("SPEC-001".into())
}

fn record(h: &Harness, ate: &str) -> Record {
    Record {
        target: target(),
        desde: "draft".into(),
        ate: ate.into(),
        pai: None,
        plano: String::new(),
        regra: rule::hash(h),
        motivo: "pode".into(),
        data: DATE.into(),
        revogado: None,
        revogado_motivo: None,
        extras: Vec::new(),
    }
}

fn spec(h: &Harness, status: &str, block: &str) {
    let text = format!("---\nid: SPEC-001\nstatus: {status}\n{block}---\n\n# Corpo\n");
    put(&h.root.join("work/specs/refined/SPEC-001.md"), &text);
}

fn default_spec(h: &Harness, status: &str, ate: &str) {
    let block = record(h, ate).block_lines().join("\n") + "\n";
    spec(h, status, &block);
}

fn translated(step: spec::Step) -> Step {
    match step {
        spec::Step::Gate { next, reason } => Step::Gate { next, reason },
        spec::Step::Stop(reason) => Step::Stop(reason),
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

#[test]
fn spec_next_matches_next_gate_in_each_status() {
    let (_dir, h) = harness();
    for status in ["draft", "refined", "approved", "planned", "implemented"] {
        default_spec(&h, status, "implemented");
        let today = spec::next_gate(&Specs { harness: h.clone() }, "SPEC-001").unwrap();
        assert_eq!(level::next(&h, &target()), translated(today), "{status}");
    }
    default_spec(&h, "draft", "implemented");
    let first = Step::Gate {
        next: "refine-spec SPEC-001".into(),
        reason: "a spec está em draft".into(),
    };
    assert_eq!(level::next(&h, &target()), first);
}

#[test]
fn spec_published_block_reads_as_spec_aval() {
    let (_dir, h) = harness();
    let block = format!(
        "autonomy:\n  desde: refined\n  ate: planned\n  motivo: \"pode\"\n  data: {DATE}\n  regra: {}\n  revogado: null\n",
        rule::hash(&h)
    );
    spec(&h, "refined", &block);
    assert_eq!(level::standing(&h, &target()).unwrap(), Standing::Active);
    match level::next(&h, &target()) {
        Step::Gate { next, .. } => assert_eq!(next, "approve-spec SPEC-001"),
        other => panic!("esperava Gate: {other:?}"),
    }
}

#[test]
fn spec_standing_ended_names_the_status() {
    let (_dir, h) = harness();
    default_spec(&h, "implemented", "implemented");
    let ended = Standing::Ended("a SPEC-001 chegou a implemented".into());
    assert_eq!(level::standing(&h, &target()).unwrap(), ended);
}

#[test]
fn spec_destinations_follow_the_cycle_after_the_status() {
    let (_dir, h) = harness();
    default_spec(&h, "refined", "implemented");
    let expected = Destinations {
        accepted: strings(&["approved", "planned", "implemented"]),
        suggested: "implemented".into(),
        alternative: None,
    };
    assert_eq!(level::destinations(&h, &target()).unwrap(), expected);
}

#[test]
fn spec_destinations_without_a_next_status_fail() {
    let (_dir, h) = harness();
    default_spec(&h, "implemented", "implemented");
    let error = level::destinations(&h, &target()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "a SPEC-001 está em implemented; não há destino à frente"
    );
}

#[test]
fn spec_planned_gates_until_planned() {
    let (_dir, h) = harness();
    default_spec(&h, "refined", "planned");
    let gates = level::planned_gates(&h, &target(), "planned").unwrap();
    assert_eq!(
        gates,
        strings(&["approve-spec", "plan-tasks", "approve-plan"])
    );
}
