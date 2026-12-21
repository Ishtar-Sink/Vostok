//! Testes de unidade do nível projeto: ordem das ondas das specs filhas e destinos (SPEC-103, TASK-02).

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::level::{self, Destinations, Standing, Step};
use super::level_project;
use super::record::Target;
use crate::commands::project::{self, ProjectState, ProposedSpec, Rounds};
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

fn child(h: &Harness, id: &str, status: &str) {
    let text = format!("---\nid: {id}\nstatus: {status}\n---\n\n# Corpo\n");
    put(&h.root.join(format!("work/specs/refined/{id}.md")), &text);
}

fn proposed(id: &str, depends_on: &[&str], spec: Option<&str>) -> ProposedSpec {
    ProposedSpec {
        id: id.into(),
        title: "x".into(),
        kind: "x".into(),
        objective: "x".into(),
        boundary: "x".into(),
        covers: Vec::new(),
        depends_on: depends_on.iter().map(|item| item.to_string()).collect(),
        wave: "-".into(),
        spec: spec.map(String::from),
    }
}

fn save_project(h: &Harness, autonomy: Option<Vec<(String, String)>>) {
    fs::create_dir_all(h.root.join("work/projects/PRJ-001")).unwrap();
    ProjectState {
        id: "PRJ-001".into(),
        title: "Projeto".into(),
        status: "clear".into(),
        created_at: DATE.into(),
        decomposition_hash: None,
        approved_hash: None,
        research: "none".into(),
        research_reason: None,
        rounds: Rounds::default(),
        autonomy,
        paused_at: None,
        paused_reason: None,
    }
    .save(h)
    .unwrap();
}

fn published_pairs(h: &Harness) -> Vec<(String, String)> {
    let correlation = project::correlation_file_hash(h, "PRJ-001").unwrap();
    let children = project::children_hash(h, "PRJ-001").unwrap();
    [
        ("desde", "clear".to_string()),
        ("ate", "implemented".to_string()),
        ("motivo", "\"pode\"".to_string()),
        ("data", DATE.to_string()),
        ("correlation_hash", correlation),
        ("children_hash", children),
        ("revogado", "null".to_string()),
    ]
    .map(|(key, value)| (key.to_string(), value))
    .to_vec()
}

fn target() -> Target {
    Target::Project("PRJ-001".into())
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

fn two_proposals() -> Vec<ProposedSpec> {
    vec![
        proposed("P2", &["P1"], Some("SPEC-001")),
        proposed("P1", &[], Some("SPEC-002")),
    ]
}

#[test]
fn project_open_children_follow_the_waves() {
    let (_dir, h) = harness();
    child(&h, "SPEC-001", "draft");
    child(&h, "SPEC-002", "draft");
    let open = level_project::open_children(&h, &two_proposals(), "implemented").unwrap();
    assert_eq!(open.first().map(String::as_str), Some("SPEC-002"));
    child(&h, "SPEC-002", "implemented");
    let open = level_project::open_children(&h, &two_proposals(), "implemented").unwrap();
    assert_eq!(open, strings(&["SPEC-001"]));
}

#[test]
fn project_open_children_skip_the_cancelled_child() {
    let (_dir, h) = harness();
    child(&h, "SPEC-001", "draft");
    child(&h, "SPEC-002", "cancelled");
    let open = level_project::open_children(&h, &two_proposals(), "implemented").unwrap();
    assert_eq!(open, strings(&["SPEC-001"]));
}

#[test]
fn project_proposal_without_spec_fails() {
    let (_dir, h) = harness();
    let error =
        level_project::open_children(&h, &[proposed("P1", &[], None)], "implemented").unwrap_err();
    assert_eq!(error.to_string(), "a proposta P1 ainda não tem spec criada");
}

#[test]
fn project_published_block_is_active_without_rule() {
    let (_dir, h) = harness();
    save_project(&h, None);
    put(&h.root.join("work/projects/PRJ-001/correlacao.md"), "x\n");
    let mut pairs = published_pairs(&h);
    save_project(&h, Some(pairs.clone()));
    assert_eq!(level::standing(&h, &target()).unwrap(), Standing::Active);
    pairs.push(("regra".into(), "abc".into()));
    save_project(&h, Some(pairs));
    assert_eq!(
        level::standing(&h, &target()).unwrap(),
        Standing::RuleChanged
    );
}

#[test]
fn project_next_without_aval_stops() {
    let (_dir, h) = harness();
    save_project(&h, None);
    assert_eq!(
        level::next(&h, &target()),
        Step::Stop("PRJ-001 não está sob o aval".into())
    );
}

#[test]
fn project_destinations_are_spec_statuses() {
    let (_dir, h) = harness();
    save_project(&h, None);
    let expected = Destinations {
        accepted: strings(&["refined", "approved", "planned", "implemented"]),
        suggested: "implemented".into(),
        alternative: None,
    };
    assert_eq!(level::destinations(&h, &target()).unwrap(), expected);
}
