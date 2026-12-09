//! Atribuição da coleta à onda, à etapa da spec e ao subagente (SPEC-104, TASK-03).

mod common;

use std::fs;

use common::metrics::*;
use common::Project;

/// Coleta `content` como a sessão principal `t/s1.jsonl` com o evento `Stop` e exige saída 0.
fn collect_main(project: &Project, content: &str) {
    let path = write_transcript(project, "t/s1.jsonl", content);
    let output = collect(project, &hook_input(&path, "Stop"));
    assert!(output.status.success(), "{}", stderr(&output));
}

/// Coleta a principal e um subagente com o evento `SubagentStop` e exige saída 0.
fn collect_with_subagent(project: &Project, agent: &str, content: &str) {
    let main = write_transcript(project, "t/s1.jsonl", &fixture("principal.jsonl"));
    write_transcript(project, &format!("t/s1/subagents/{agent}.jsonl"), content);
    let output = collect(project, &hook_input(&main, "SubagentStop"));
    assert!(output.status.success(), "{}", stderr(&output));
}

fn tokens(project: &Project, task: &str) -> [u64; 5] {
    let file = metrics(project, "SPEC-900", task);
    [
        file.input,
        file.cache_read,
        file.cache_write,
        file.output,
        file.calls,
    ]
}

#[test]
fn attribution_wave_splits_equally() {
    let project = Project::new();
    task_status(&project, "SPEC-900", "TASK-01", "in_progress");
    task_status(&project, "SPEC-900", "TASK-02", "in_progress");
    collect_main(&project, &fixture("onda.jsonl"));
    for task in ["TASK-01", "TASK-02"] {
        assert_eq!(tokens(&project, task), [22, 2002, 202, 42, 2], "{task}");
    }
    assert_eq!(unscoped(&project).calls, 1);
}

#[test]
fn attribution_wave_split_keeps_totals() {
    let project = Project::new();
    for task in ["TASK-01", "TASK-02", "TASK-03"] {
        task_status(&project, "SPEC-900", task, "in_progress");
    }
    collect_main(&project, &fixture("onda.jsonl"));
    let parts: Vec<[u64; 5]> = ["TASK-01", "TASK-02", "TASK-03"]
        .iter()
        .map(|task| tokens(&project, task))
        .collect();
    assert_eq!(
        parts.iter().map(|part| part[4]).collect::<Vec<_>>(),
        [2, 1, 1]
    );
    assert_eq!(
        parts.iter().map(|part| part[0]).collect::<Vec<_>>(),
        [15, 15, 14]
    );
    let total: Vec<u64> = (0..5)
        .map(|at| parts.iter().map(|part| part[at]).sum())
        .collect();
    assert_eq!(total, [44, 4004, 404, 84, 4]);
}

#[test]
fn attribution_single_task_in_progress_takes_all() {
    let project = Project::new();
    task_status(&project, "SPEC-900", "TASK-01", "in_progress");
    task_status(&project, "SPEC-900", "TASK-02", "pending");
    collect_main(&project, &fixture("onda.jsonl"));
    assert_eq!(metrics(&project, "SPEC-900", "TASK-01").calls, 4);
    assert!(!metrics_path(&project, "SPEC-900", "TASK-02").exists());
}

#[test]
fn attribution_spec_stage_from_skill() {
    let project = Project::new();
    task_status(&project, "SPEC-900", "TASK-01", "pending");
    collect_main(&project, &fixture("etapa.jsonl"));
    let spec = metrics(&project, "SPEC-900", "spec");
    assert_eq!(spec.calls, 3);
    assert_eq!(spec.stages.keys().collect::<Vec<_>>(), ["preparo"]);
    assert_eq!(spec.stages["preparo"].calls, 3);
    assert_eq!(unscoped(&project).calls, 2);
}

#[test]
fn attribution_stages_follow_last_skill() {
    let project = Project::new();
    task_status(&project, "SPEC-900", "TASK-01", "pending");
    collect_main(&project, &fixture("etapas-skill.jsonl"));
    let spec = metrics(&project, "SPEC-900", "spec");
    assert_eq!(spec.stages["fechamento"].calls, 3);
    assert_eq!(spec.stages["execucao"].calls, 2);
    let stages: u64 = spec.stages.values().map(|stage| stage.equivalent).sum();
    assert_eq!(stages, spec.equivalent);
}

#[test]
fn attribution_subagent_brief_takes_whole_transcript() {
    let project = Project::new();
    task_dir(&project, "SPEC-900", "TASK-01");
    task_dir(&project, "SPEC-900", "TASK-02");
    collect_with_subagent(&project, "agent-b", &fixture("subagente-brief.jsonl"));
    assert_eq!(metrics(&project, "SPEC-900", "TASK-02").calls, 6);
    assert_eq!(metrics(&project, "SPEC-900", "TASK-01").calls, 10);
}

#[test]
fn attribution_subagent_without_ids_follows_main() {
    let project = Project::new();
    task_dir(&project, "SPEC-900", "TASK-01");
    collect_with_subagent(&project, "agent-x", &fixture("subagente-sem-id.jsonl"));
    assert_eq!(metrics(&project, "SPEC-900", "TASK-01").calls, 13);
}

#[test]
fn attribution_keeps_task_state_untouched() {
    let project = Project::new();
    task_status(&project, "SPEC-900", "TASK-01", "in_progress");
    let state = project
        .harness()
        .join("work/tasks/SPEC-900/TASK-01/estado.yml");
    fs::write(&state, "status: in_progress\n").expect("gravar o estado");
    collect_main(&project, &fixture("onda.jsonl"));
    assert_eq!(
        fs::read(&state).expect("ler o estado"),
        b"status: in_progress\n"
    );
}

#[test]
fn conduct_skill_belongs_to_the_execution_stage() {
    assert_eq!(
        vostok::commands::metrics::attribution::stage_of("conduct"),
        Some("execucao")
    );
    assert_eq!(
        vostok::commands::metrics::attribution::stage_of("conduct-spec"),
        Some("execucao")
    );
}
