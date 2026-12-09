//! Preparo por tarefa na coleta: briefs do detalhamento e da revisão (SPEC-123, TASK-06).

mod common;

use common::metrics::*;
use common::Project;
use vostok::commands::metrics::store::StageTotals;

const CALL_EQUIVALENT: u64 = 410;
const PREP: &str = "preparo";

/// Coleta a principal `main` e os subagentes `(agente, fixture)` com o evento `SubagentStop`.
fn collect_session(project: &Project, main: &str, agents: &[(&str, &str)]) {
    let main_path = write_transcript(project, "t/s1.jsonl", &fixture(main));
    for (agent, name) in agents {
        let relative = format!("t/s1/subagents/{agent}.jsonl");
        write_transcript(project, &relative, &fixture(name));
    }
    let output = collect(project, &hook_input(&main_path, "SubagentStop"));
    assert!(output.status.success(), "{}", stderr(&output));
}

fn prep(project: &Project, spec: &str, task: &str) -> StageTotals {
    metrics(project, spec, task)
        .stages
        .get(PREP)
        .cloned()
        .unwrap_or_default()
}

fn stage(calls: u64, equivalent: u64) -> StageTotals {
    StageTotals { calls, equivalent }
}

fn two_tasks(project: &Project) {
    task_dir(project, "SPEC-900", "TASK-01");
    task_dir(project, "SPEC-900", "TASK-02");
}

#[test]
fn task_prep_detail_brief_takes_subagent_calls() {
    let project = Project::new();
    two_tasks(&project);
    collect_session(
        &project,
        "principal-sem-id.jsonl",
        &[("agent-d", "subagente-detalhe.jsonl")],
    );
    let task = metrics(&project, "SPEC-900", "TASK-01");
    assert_eq!((task.calls, task.equivalent), (4, 1640));
    assert_eq!(prep(&project, "SPEC-900", "TASK-01"), stage(4, 1640));
    assert!(!metrics_path(&project, "SPEC-900", "TASK-02").exists());
    assert_eq!(unscoped(&project).calls, 2);
}

#[test]
fn task_prep_two_briefs_split_equally() {
    let project = Project::new();
    two_tasks(&project);
    collect_session(
        &project,
        "principal-sem-id.jsonl",
        &[("agent-e", "subagente-detalhe-duas.jsonl")],
    );
    let first = metrics(&project, "SPEC-900", "TASK-01");
    let second = metrics(&project, "SPEC-900", "TASK-02");
    assert_eq!(first.calls, 3);
    assert_eq!(prep(&project, "SPEC-900", "TASK-01"), stage(3, 1025));
    assert_eq!(second.calls, 2);
    assert_eq!(prep(&project, "SPEC-900", "TASK-02"), stage(2, 1025));
    assert_eq!(first.equivalent + second.equivalent, 5 * CALL_EQUIVALENT);
}

#[test]
fn task_prep_split_across_two_collections_keeps_total() {
    let project = Project::new();
    two_tasks(&project);
    let main = write_transcript(&project, "t/s1.jsonl", &fixture("principal-sem-id.jsonl"));
    let content = fixture("subagente-detalhe-duas.jsonl");
    let lines: Vec<String> = content.lines().map(|line| format!("{line}\n")).collect();
    let agent = write_transcript(
        &project,
        "t/s1/subagents/agent-e.jsonl",
        &lines[..3].concat(),
    );
    let first = collect(&project, &hook_input(&main, "SubagentStop"));
    assert!(first.status.success(), "{}", stderr(&first));
    append(&agent, &lines[3..6].concat());
    let second = collect(&project, &hook_input(&main, "SubagentStop"));
    assert!(second.status.success(), "{}", stderr(&second));
    assert_eq!(metrics(&project, "SPEC-900", "TASK-01").calls, 4);
    assert_eq!(prep(&project, "SPEC-900", "TASK-01"), stage(4, 1435));
    assert_eq!(metrics(&project, "SPEC-900", "TASK-02").calls, 1);
    assert_eq!(prep(&project, "SPEC-900", "TASK-02"), stage(1, 615));
    let total = prep(&project, "SPEC-900", "TASK-01").equivalent
        + prep(&project, "SPEC-900", "TASK-02").equivalent;
    assert_eq!(total, 5 * CALL_EQUIVALENT);
}

#[test]
fn task_prep_review_brief_splits_all_tasks() {
    let project = Project::new();
    two_tasks(&project);
    collect_session(
        &project,
        "principal-sem-id.jsonl",
        &[("agent-r", "subagente-revisao.jsonl")],
    );
    for task in ["TASK-01", "TASK-02"] {
        assert_eq!(metrics(&project, "SPEC-900", task).calls, 2, "{task}");
        assert_eq!(prep(&project, "SPEC-900", task), stage(2, 820), "{task}");
    }
}

#[test]
fn task_prep_other_spec_goes_to_its_task() {
    let project = Project::new();
    task_dir(&project, "SPEC-900", "TASK-01");
    task_dir(&project, "SPEC-901", "TASK-01");
    collect_session(
        &project,
        "principal-sem-id.jsonl",
        &[("agent-o", "subagente-outra-spec.jsonl")],
    );
    let task = metrics(&project, "SPEC-901", "TASK-01");
    assert_eq!(task.spec, "SPEC-901");
    assert_eq!(task.calls, 3);
    assert_eq!(prep(&project, "SPEC-901", "TASK-01"), stage(3, 1230));
    assert!(!metrics_path(&project, "SPEC-900", "TASK-01").exists());
    assert!(!metrics_path(&project, "SPEC-901", "TASK-09").exists());
}

#[test]
fn task_prep_subagent_without_brief_stays_on_spec() {
    let project = Project::new();
    task_dir(&project, "SPEC-900", "TASK-01");
    collect_session(
        &project,
        "principal-preparo.jsonl",
        &[("agent-x", "subagente-sem-id.jsonl")],
    );
    let spec = metrics(&project, "SPEC-900", "spec");
    assert_eq!(spec.calls, 5);
    assert_eq!(spec.stages[PREP], stage(5, 2050));
    assert_eq!(metrics(&project, "SPEC-900", "TASK-01").calls, 2);
    assert_eq!(prep(&project, "SPEC-900", "TASK-01"), stage(2, 820));
    assert_eq!(unscoped(&project).calls, 2);
}

#[test]
fn task_prep_adjust_task_detail_counts_as_prep() {
    let project = Project::new();
    two_tasks(&project);
    collect_session(
        &project,
        "principal-ajuste.jsonl",
        &[("agent-d", "subagente-detalhe.jsonl")],
    );
    let task = metrics(&project, "SPEC-900", "TASK-01");
    assert_eq!((task.calls, task.equivalent), (8, 3280));
    assert_eq!(prep(&project, "SPEC-900", "TASK-01"), stage(7, 2870));
    assert!(!metrics_path(&project, "SPEC-900", "TASK-02").exists());
    assert_eq!(unscoped(&project).calls, 2);
}

#[test]
fn task_prep_totals_match_before() {
    let project = Project::new();
    two_tasks(&project);
    collect_session(
        &project,
        "principal-preparo.jsonl",
        &[
            ("agent-a", "subagente-sem-id.jsonl"),
            ("agent-b", "subagente-detalhe-duas.jsonl"),
        ],
    );
    let spec = metrics(&project, "SPEC-900", "spec");
    let first = metrics(&project, "SPEC-900", "TASK-01");
    let second = metrics(&project, "SPEC-900", "TASK-02");
    let outside = unscoped(&project);
    assert_eq!(spec.stages[PREP], stage(5, 2050));
    assert_eq!(prep(&project, "SPEC-900", "TASK-01"), stage(5, 1845));
    assert_eq!(first.equivalent, 1845);
    assert_eq!(prep(&project, "SPEC-900", "TASK-02"), stage(2, 1025));
    assert_eq!(second.equivalent, 1025);
    assert_eq!(outside.equivalent, 820);
    let total = spec.equivalent + first.equivalent + second.equivalent + outside.equivalent;
    assert_eq!(total, 14 * CALL_EQUIVALENT);
    let prepared = spec.stages[PREP].equivalent
        + prep(&project, "SPEC-900", "TASK-01").equivalent
        + prep(&project, "SPEC-900", "TASK-02").equivalent;
    assert_eq!(prepared, total - outside.equivalent);
}
