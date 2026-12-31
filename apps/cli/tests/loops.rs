//! Testes do núcleo das voltas (SPEC-097).

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

use common::{vostok_at, Project};
use vostok::commands::loops::{self, Observation, Scope, Signal, Target};
use vostok::harness::Harness;

const HEADER: &str = "| # | Data | Sinal | Alvo | Assinatura | Contagem | Teto | Freio |";

fn harness(project: &Project) -> Harness {
    Harness::locate(project.root()).unwrap()
}

fn voltas(project: &Project, name: &str) -> String {
    fs::read_to_string(
        project
            .harness()
            .join("work/voltas")
            .join(format!("{name}.md")),
    )
    .unwrap_or_default()
}

fn set_loops(project: &Project, from: &str, to: &str) {
    let file = project.harness().join("config/loops.yml");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains(from), "{from} não está em loops.yml");
    fs::write(file, text.replacen(from, to, 1)).unwrap();
}

fn obs(signal: Signal, target: Target, count: u32) -> Observation {
    Observation {
        signal,
        target,
        signature: "abc123".to_string(),
        count,
        detail: "repetiu".to_string(),
    }
}

fn spec_scope() -> Scope {
    Scope::Spec("SPEC-001".into())
}

fn task(id: &str) -> Target {
    Target::Task(id.into())
}

fn archive_spec(project: &Project, id: &str, adjustments: &[u32]) {
    let dir = project.harness().join("work/.archive").join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("spec.md"), format!("---\nid: {id}\n---\n")).unwrap();
    for (index, value) in adjustments.iter().enumerate() {
        let task_dir = dir.join(format!("tasks/TASK-0{}", index + 1));
        fs::create_dir_all(&task_dir).unwrap();
        fs::write(
            task_dir.join("estado.yml"),
            format!("status: done\nadjustments: {value}\n"),
        )
        .unwrap();
    }
}

fn run_vostok(project: &Project, args: &[&str]) -> String {
    let output = vostok_at(project.root())
        .args(args)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

fn new_spec(project: &Project) {
    project
        .vostok()
        .args(["spec", "new", "Sem aval"])
        .assert()
        .success();
}

fn sample_loop(signal: Signal, target: Target, count: u32, limit: u32) -> loops::Loop {
    loops::Loop {
        number: 1,
        date: "2026-12-05T10:00:00Z".to_string(),
        signal,
        target,
        signature: "abc123".to_string(),
        count,
        limit,
        brake: false,
        detail: "repetiu".to_string(),
    }
}

fn snapshot(root: &Path) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let relative = path.strip_prefix(root).unwrap().display().to_string();
                let hash = vostok::support::sha256_hex(&fs::read(&path).unwrap());
                files.insert(relative, hash);
            }
        }
    }
    files
}

#[test]
fn loops_observe_above_limit_appends_row_with_eight_columns() {
    let project = Project::new();
    let volta = loops::observe(
        &harness(&project),
        &spec_scope(),
        obs(Signal::TaskAdjustments, task("TASK-01"), 5),
    );
    assert!(volta.is_some());
    let content = voltas(&project, "SPEC-001");
    assert!(content.starts_with("# Voltas: SPEC-001\n"), "{content}");
    assert!(content.contains(HEADER), "{content}");
    let row = content
        .lines()
        .find(|line| line.starts_with("| 1 |"))
        .expect("linha 1");
    assert!(
        row.contains("| ajustes-tarefa | TASK-01 | abc123 | 5 | 4 | não |"),
        "{row}"
    );
    assert_eq!(row.matches('|').count(), 9, "{row}");
}

#[test]
fn loops_three_observations_keep_append_only_table() {
    let project = Project::new();
    let harness = harness(&project);
    for count in [5, 6, 7] {
        loops::observe(
            &harness,
            &spec_scope(),
            obs(Signal::TaskAdjustments, task("TASK-01"), count),
        )
        .unwrap();
    }
    let content = voltas(&project, "SPEC-001");
    assert_eq!(content.matches(HEADER).count(), 1, "{content}");
    let numbers: Vec<&str> = content
        .lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("| #"))
        .map(|line| &line[..5])
        .collect();
    assert_eq!(numbers, ["| 1 |", "| 2 |", "| 3 |"], "{content}");
}

#[test]
fn loops_observe_at_limit_records_nothing() {
    let project = Project::new();
    let volta = loops::observe(
        &harness(&project),
        &spec_scope(),
        obs(Signal::TaskAdjustments, task("TASK-01"), 4),
    );
    assert!(volta.is_none());
    assert!(!project.harness().join("work/voltas/SPEC-001.md").exists());
}

#[test]
fn loops_record_ignores_limit_but_not_zero() {
    let project = Project::new();
    let volta = loops::record(
        &harness(&project),
        &spec_scope(),
        obs(Signal::TaskAdjustments, task("TASK-01"), 1),
    );
    assert!(volta.is_some());
    assert!(voltas(&project, "SPEC-001").contains("| 1 | 4 | não |"));

    set_loops(&project, "ajustes-tarefa: 4", "ajustes-tarefa: 0");
    let volta = loops::record(
        &harness(&project),
        &spec_scope(),
        obs(Signal::TaskAdjustments, task("TASK-01"), 1),
    );
    assert!(volta.is_none());
}

#[test]
fn loops_zero_limit_disables_signal() {
    let project = Project::new();
    set_loops(&project, "ajustes-tarefa: 4", "ajustes-tarefa: 0");
    let harness = harness(&project);
    for count in 1..=5 {
        let volta = loops::observe(
            &harness,
            &spec_scope(),
            obs(Signal::TaskAdjustments, task("TASK-01"), count),
        );
        assert!(volta.is_none(), "contagem {count}");
    }
    assert!(!project.harness().join("work/voltas/SPEC-001.md").exists());
}

#[test]
fn loops_missing_config_uses_defaults() {
    let project = Project::new();
    fs::remove_file(project.harness().join("config/loops.yml")).unwrap();
    let harness = harness(&project);
    let limits = loops::limits(&harness);
    let values: Vec<u32> = Signal::ALL
        .iter()
        .map(|signal| limits.limit(*signal))
        .collect();
    assert_eq!(values, [2, 2, 4, 1, 3, 2, 2, 1, 3]);
    assert_eq!(limits.brake_multiplier, 3);
    let volta = loops::observe(
        &harness,
        &spec_scope(),
        obs(Signal::TaskAdjustments, task("TASK-01"), 5),
    )
    .expect("volta");
    assert_eq!(volta.limit, 4);
}

#[test]
fn loops_invalid_values_fall_back_to_defaults() {
    let project = Project::new();
    set_loops(&project, "ajustes-tarefa: 4", "ajustes-tarefa: abc");
    set_loops(&project, "alternancia: 2", "alternancia: -1");
    set_loops(&project, "brake_multiplier: 3", "brake_multiplier: 1");
    let limits = loops::limits(&harness(&project));
    assert_eq!(limits.limit(Signal::TaskAdjustments), 4);
    assert_eq!(limits.limit(Signal::Alternation), 2);
    assert_eq!(limits.brake_multiplier, 3);
    assert_eq!(limits.brake_at(Signal::TaskAdjustments), Some(12));
    run_vostok(&project, &["loops", "status", "SPEC-001"]);
}

#[test]
fn loops_block_lists_signal_target_count_and_limit() {
    let volta = sample_loop(Signal::TaskAdjustments, task("TASK-01"), 5, 4);
    let block = loops::render_block(&[volta], false);
    assert!(block.starts_with("## Voltas detectadas"), "{block}");
    assert!(
        block.contains("- ajustes-tarefa em TASK-01: 5 de 4 (repetiu)"),
        "{block}"
    );
    assert!(!block.contains("Freio:"), "{block}");
    assert_eq!(loops::render_block(&[], false), "");
}

#[test]
fn loops_block_for_without_aval_adds_brake_line() {
    let project = Project::new();
    new_spec(&project);
    let harness = harness(&project);
    let volta = loops::observe(
        &harness,
        &spec_scope(),
        obs(Signal::TaskAdjustments, task("TASK-01"), 12),
    )
    .expect("volta");
    assert!(volta.brake);
    assert!(voltas(&project, "SPEC-001").contains("| 12 | 4 | sim |"));
    let block = loops::block_for(&harness, &spec_scope(), &[volta]);
    assert!(
        block.contains("Freio: pergunte ao usuário antes de seguir."),
        "{block}"
    );
}

#[test]
fn loops_block_for_under_aval_omits_brake_line() {
    let project = Project::new();
    new_spec(&project);
    project
        .vostok()
        .args([
            "spec", "autonomy", "grant", "SPEC-001", "--ate", "approved", "--motivo", "conduz",
        ])
        .assert()
        .success();
    let harness = harness(&project);
    let volta = loops::observe(
        &harness,
        &spec_scope(),
        obs(Signal::TaskAdjustments, task("TASK-01"), 12),
    )
    .expect("volta");
    let block = loops::block_for(&harness, &spec_scope(), &[volta]);
    assert!(block.contains("## Voltas detectadas"), "{block}");
    assert!(!block.contains("Freio:"), "{block}");
    assert!(loops::brake_since(&harness, "SPEC-001", "2000-01-01T00:00:00Z").is_some());
    assert!(loops::brake_since(&harness, "SPEC-001", "2999-01-01T00:00:00Z").is_none());
}

#[test]
fn loops_split_proposal_for_repeated_task_failure() {
    let project = Project::new();
    let tasks_dir = project.harness().join("work/tasks");
    let before = fs::read_dir(&tasks_dir)
        .map(|entries| entries.count())
        .unwrap_or(0);

    let adjustments = sample_loop(Signal::TaskAdjustments, task("TASK-01"), 5, 4);
    let block = loops::render_block(&[adjustments], false);
    assert!(
        block.contains("Proposta: dividir TASK-01 pela skill adjust-plan."),
        "{block}"
    );

    let alternation = sample_loop(Signal::Alternation, task("TASK-02"), 3, 2);
    let block = loops::render_block(&[alternation], false);
    assert!(
        block.contains("Proposta: dividir TASK-02 pela skill adjust-plan."),
        "{block}"
    );

    let rejected = sample_loop(
        Signal::RejectedValidation,
        Target::Spec("SPEC-001".into()),
        4,
        3,
    );
    let block = loops::render_block(&[rejected], false);
    assert!(!block.contains("Proposta:"), "{block}");

    let after = fs::read_dir(&tasks_dir)
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert_eq!(before, after);
}

#[test]
fn loops_split_proposal_only_above_limit() {
    let project = Project::new();
    let volta = loops::record(
        &harness(&project),
        &spec_scope(),
        obs(Signal::TaskAdjustments, task("TASK-01"), 2),
    )
    .expect("volta");
    let block = loops::render_block(&[volta], false);
    assert!(
        block.contains("- ajustes-tarefa em TASK-01: 2 de 4"),
        "{block}"
    );
    assert!(!block.contains("Proposta:"), "{block}");

    let at_limit = sample_loop(Signal::TaskAdjustments, task("TASK-01"), 4, 4);
    let block = loops::render_block(&[at_limit], false);
    assert!(!block.contains("Proposta:"), "{block}");
}

#[test]
fn loops_counters_streak_tally_and_reset() {
    let project = Project::new();
    let harness = harness(&project);
    let mut counters = loops::Counters::open(&harness, &spec_scope());
    assert_eq!(counters.streak("k", "a"), 1);
    assert_eq!(counters.streak("k", "a"), 2);
    assert_eq!(counters.streak("k", "b"), 1);
    assert_eq!(counters.tally("t"), 1);
    assert_eq!(counters.tally("t"), 2);
    counters.reset("k");
    assert_eq!(counters.streak("k", "b"), 1);
    for value in ["x", "y", "z"] {
        counters.push_history("h", value, 2);
    }
    assert_eq!(counters.history("h"), ["y", "z"]);
    counters.set_text(loops::LAST_GATE_KEY, "approve-task");
    counters.save();

    assert!(project
        .harness()
        .join(".state/loops/SPEC-001.json")
        .is_file());
    let mut reopened = loops::Counters::open(&harness, &spec_scope());
    assert_eq!(reopened.history("h"), ["y", "z"]);
    assert_eq!(
        reopened.text(loops::LAST_GATE_KEY).as_deref(),
        Some("approve-task")
    );
    assert_eq!(reopened.tally("t"), 3);
    assert_eq!(reopened.streak("k", "b"), 2);
    assert_eq!(
        loops::counter_key(Signal::RejectedValidation, &Target::Spec("SPEC-001".into())),
        "validacao-recusada:SPEC-001"
    );
}

#[test]
fn loops_counters_survive_corrupt_file() {
    let project = Project::new();
    let dir = project.harness().join(".state/loops");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("SPEC-001.json"), "{").unwrap();
    let mut counters = loops::Counters::open(&harness(&project), &spec_scope());
    assert_eq!(counters.tally("t"), 1);
}

#[test]
fn loops_signature_normalizes_text() {
    let one = loops::signature(&["Qual  é o TETO?"]);
    let two = loops::signature(&["qual é o teto"]);
    assert_eq!(one, two);
    assert_eq!(one.len(), 12);
    assert!(one.chars().all(|c| c.is_ascii_hexdigit()), "{one}");
    assert_ne!(one, loops::signature(&["outra"]));
}

#[test]
fn loops_list_and_task_filter() {
    let project = Project::new();
    let harness = harness(&project);
    loops::observe(
        &harness,
        &spec_scope(),
        obs(Signal::TaskAdjustments, task("TASK-01"), 5),
    )
    .unwrap();
    loops::observe(
        &harness,
        &spec_scope(),
        obs(
            Signal::RejectedValidation,
            Target::Spec("SPEC-001".into()),
            4,
        ),
    )
    .unwrap();
    let all = loops::list(&harness, &spec_scope());
    let numbers: Vec<u32> = all.iter().map(|volta| volta.number).collect();
    assert_eq!(numbers, [1, 2]);
    assert_eq!(all[0].target, task("TASK-01"));
    assert_eq!(all[1].signal, Signal::RejectedValidation);
    let for_task = loops::list_for_task(&harness, "SPEC-001", "TASK-01");
    assert_eq!(for_task.len(), 1);
    assert_eq!(for_task[0].number, 1);

    loops::observe(
        &harness,
        &Scope::Harness,
        obs(Signal::HookRefusal, Target::Rule("context-load".into()), 3),
    )
    .unwrap();
    let content = voltas(&project, "harness");
    assert!(content.starts_with("# Voltas: harness\n"), "{content}");
    assert!(
        content.contains("| recusa-hook | regra context-load |"),
        "{content}"
    );
    let listed = loops::list(&harness, &Scope::Harness);
    assert_eq!(listed[0].target, Target::Rule("context-load".into()));
}

#[test]
fn loops_status_groups_by_signal_and_target() {
    let project = Project::new();
    let harness = harness(&project);
    for count in [5, 6] {
        loops::observe(
            &harness,
            &spec_scope(),
            obs(Signal::TaskAdjustments, task("TASK-01"), count),
        )
        .unwrap();
    }
    loops::observe(
        &harness,
        &spec_scope(),
        obs(
            Signal::RejectedValidation,
            Target::Spec("SPEC-001".into()),
            4,
        ),
    )
    .unwrap();
    let output = run_vostok(&project, &["loops", "status", "SPEC-001"]);
    assert!(output.contains("# Voltas: SPEC-001"), "{output}");
    assert!(
        output.contains("| ajustes-tarefa | TASK-01 | 2 | 6 | 4 | não |"),
        "{output}"
    );
    assert!(
        output.contains("| validacao-recusada | SPEC-001 | 1 | 4 | 3 | não |"),
        "{output}"
    );
}

#[test]
fn loops_status_without_loops_says_none() {
    let project = Project::new();
    let output = run_vostok(&project, &["loops", "status", "SPEC-001"]);
    assert!(
        output.contains("Nenhuma volta registrada na SPEC-001."),
        "{output}"
    );
    let output = run_vostok(&project, &["loops", "status", "harness"]);
    assert!(
        output.contains("Nenhuma volta registrada no harness."),
        "{output}"
    );
    project
        .vostok()
        .args(["loops", "status", "qualquer"])
        .assert()
        .failure();
}

#[test]
fn loops_suggest_prints_p75_beside_limit_without_writing() {
    let project = Project::new();
    for (id, adjustments) in [
        ("SPEC-010", 1),
        ("SPEC-011", 2),
        ("SPEC-012", 5),
        ("SPEC-013", 7),
    ] {
        archive_spec(&project, id, &[adjustments]);
    }
    let dir = project.harness().join("work/voltas");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SPEC-010.md"),
        format!(
            "# Voltas: SPEC-010\n\n{HEADER}\n|---|---|---|---|---|---|---|---|\n| 1 | 2026-12-05T10:00:00Z | portao-repetido | portão approve-task | abc123 | 3 | 2 | não |\n"
        ),
    )
    .unwrap();
    let before = snapshot(project.root());
    let output = run_vostok(&project, &["loops", "suggest"]);
    assert!(
        output.contains("| Sinal | Teto | P75 | Amostras |"),
        "{output}"
    );
    assert!(
        output.contains("| ajustes-tarefa | 4 | 5 | 4 |"),
        "{output}"
    );
    assert!(
        output.contains("| portao-repetido | 2 | 3 | 1 |"),
        "{output}"
    );
    assert!(output.contains("brake_multiplier: 3"), "{output}");
    assert!(!output.contains("Sem histórico"), "{output}");
    assert_eq!(before, snapshot(project.root()));
}

#[test]
fn loops_suggest_without_archive_says_no_history() {
    let project = Project::new();
    let output = run_vostok(&project, &["loops", "suggest"]);
    assert!(
        output.contains("Sem histórico: nenhuma spec arquivada em work/.archive."),
        "{output}"
    );
    assert!(
        output.contains("| ajustes-tarefa | 4 | - | 0 |"),
        "{output}"
    );
}

#[test]
fn loops_observe_is_fast_with_100_archived_specs() {
    let project = Project::new();
    for number in 100..200 {
        archive_spec(&project, &format!("SPEC-{number}"), &[1]);
    }
    let harness = harness(&project);
    let start = Instant::now();
    let volta = loops::observe(
        &harness,
        &spec_scope(),
        obs(Signal::TaskAdjustments, task("TASK-01"), 5),
    )
    .expect("volta");
    let block = loops::block_for(&harness, &spec_scope(), &[volta]);
    let elapsed = start.elapsed();
    assert!(!block.is_empty());
    assert!(elapsed.as_millis() < 50, "{elapsed:?}");
}
