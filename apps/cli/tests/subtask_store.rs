//! Leitura da lista de subtarefas e gravação do estado de cada uma (SPEC-116, RF-08, CB-10 e CB-12).

use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;
use vostok::commands::subtask::definition::{read, Proof, Subtask};
use vostok::commands::subtask::store::{
    done_count, load, next, output_dir, save, Progress, Record, Status,
};
use vostok::support::sha256_hex;

const STEPS: &str = "### Passos\n\n1. Um.\n2. Dois.\n3. Três.\n\n";
const FIRST: &str = "Um\n  - Teste: `test um`\n  - Arquivos do teste: `a.rs`, `b.rs`\n  - Falha esperada: `cannot find`\n";
const SECOND: &str = "Dois\n  - Teste: `test dois`\n  - Arquivos do teste: `a.rs`\n";
const THIRD: &str = "Três\n  - Prova: `grep x`\n  - Motivo: texto\n";
const HEAD: &str = "id: TASK-01\nstatus: in_progress\n";

struct Task {
    _dir: TempDir,
    path: PathBuf,
}

impl Task {
    /// Tarefa em pasta com as provas na ordem dada, uma por passo, e `block` antes do hash do estado.
    fn new(proofs: &[&str], block: &str) -> Self {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("SPEC-001/TASK-01");
        fs::create_dir_all(&path).unwrap();
        let task = Self { _dir: dir, path };
        task.write_state(&synced(&format!("{HEAD}{block}")));
        task.write_list(proofs);
        task
    }

    fn write_state(&self, text: &str) {
        fs::write(self.path.join("estado.yml"), text).unwrap();
    }

    fn state(&self) -> String {
        fs::read_to_string(self.path.join("estado.yml")).unwrap()
    }

    fn write_execution(&self, text: &str) {
        fs::write(self.path.join("execucao.md"), text).unwrap();
    }

    fn write_list(&self, proofs: &[&str]) {
        let steps: String = (1..=proofs.len()).map(|n| format!("{n}. x\n")).collect();
        let items = proofs.iter().enumerate();
        let list: String = items
            .map(|(index, proof)| format!("- SUB-0{0}: {proof}  - Passos: {0}\n", index + 1))
            .collect();
        self.write_execution(&format!("### Passos\n\n{steps}\n### Subtarefas\n\n{list}"));
    }

    fn load(&self) -> Vec<Progress> {
        load(&self.path).unwrap()
    }
}

/// Estado com o `state_hash` das linhas anteriores, cada uma com a quebra no fim.
fn synced(body: &str) -> String {
    format!("{body}state_hash: {}\n", sha256_hex(body.as_bytes()))
}

fn statuses(items: &[Progress]) -> Vec<(&str, Status)> {
    items
        .iter()
        .map(|item| (item.subtask.title.as_str(), item.record.status))
        .collect()
}

fn done(record: &Record) -> Record {
    Record {
        status: Status::Done,
        definition: record.definition.clone(),
        before_exit: Some(101),
        before_at: Some("2027-01-10T12:00:00Z".into()),
        after_exit: Some(0),
        after_at: Some("2027-01-10T12:20:00Z".into()),
        test_hash: Some("9b41d07e".into()),
        test_changed: true,
        delivery: Some("Recusa o \"vazio\": ação concluída.".into()),
    }
}

fn red(record: &Record) -> Record {
    Record {
        status: Status::Red,
        before_exit: Some(1),
        before_at: Some("2027-01-10T13:00:00Z".into()),
        ..record.clone()
    }
}

fn test_proof(command: &str, files: &[&str], expected: Option<&str>) -> Proof {
    Proof::Test {
        command: command.into(),
        files: files.iter().map(|file| file.to_string()).collect(),
        expected: expected.map(String::from),
    }
}

fn check_proof(command: &str, reason: &str) -> Proof {
    Proof::Check {
        command: command.into(),
        reason: reason.into(),
    }
}

#[test]
fn definition_follows_only_the_proof() {
    let base = test_proof("t", &["a", "b"], Some("x")).definition();
    assert_eq!(base.len(), 8);
    assert!(base.chars().all(|c| c.is_ascii_hexdigit()), "{base}");
    assert_eq!(base, test_proof("t", &["b", "a"], Some("x")).definition());
    for changed in [
        test_proof("u", &["a", "b"], Some("x")),
        test_proof("t", &["a"], Some("x")),
        test_proof("t", &["a", "b"], Some("y")),
        test_proof("t", &["a", "b"], None),
        check_proof("t", "x"),
    ] {
        assert_ne!(changed.definition(), base, "{changed:?}");
    }
    assert_ne!(
        check_proof("t", "x").definition(),
        check_proof("t", "y").definition()
    );
}

#[test]
fn read_returns_the_list_or_every_problem() {
    let task = Task::new(&[], "");
    let list = format!("- SUB-01: {FIRST}  - Passos: 1, 3\n- SUB-02: {THIRD}  - Passos: 2\n");
    task.write_execution(&format!("{STEPS}### Subtarefas\n\n{list}"));
    let expected = [
        Subtask {
            id: "SUB-01".into(),
            title: "Um".into(),
            description: String::new(),
            proof: test_proof("test um", &["a.rs", "b.rs"], Some("cannot find")),
            steps: vec![1, 3],
            step_texts: vec!["1. Um.".into(), "3. Três.".into()],
            line: 9,
        },
        Subtask {
            id: "SUB-02".into(),
            title: "Três".into(),
            description: String::new(),
            proof: check_proof("grep x", "texto"),
            steps: vec![2],
            step_texts: vec!["2. Dois.".into()],
            line: 14,
        },
    ];
    assert_eq!(read(&task.path).unwrap(), expected);
    assert_eq!(expected[0].proof.command(), "test um");

    task.write_execution(STEPS);
    assert_eq!(read(&task.path).unwrap(), []);

    let broken = list
        .replace("SUB-02", "SUB-05")
        .replace("`grep x`", "grep x");
    task.write_execution(&format!("{STEPS}### Subtarefas\n\n{broken}"));
    let error = read(&task.path).unwrap_err().to_string();
    assert_eq!(error, "execucao.md, linha 14: SUB-05: o ID esperado aqui é SUB-02; numere a partir de SUB-01, sem pular\nexecucao.md, linha 15: SUB-05: 'Prova' precisa de valor entre crases, numa linha só");

    let single = task.path.with_extension("md");
    fs::write(&single, format!("## Execução\n\n### Subtarefas\n\n{list}")).unwrap();
    assert_eq!(read(&single).unwrap(), []);
}

#[test]
fn missing_block_reads_every_subtask_as_pending() {
    for block in ["", "subtasks: []\n"] {
        let task = Task::new(&[FIRST, SECOND, THIRD], block);
        let pending = Status::Pending;
        assert_eq!(
            statuses(&task.load()),
            [("Um", pending), ("Dois", pending), ("Três", pending)],
            "{block:?}"
        );
    }
}

#[test]
fn unreadable_block_is_refused_and_keeps_the_file() {
    // As duas primeiras linhas são de `HEAD`: a chave fica na 3 e o primeiro item na 4.
    let item = "  - id: SUB-01\n    status: done\n    definition: aaaaaaaa\n";
    let with = |line: &str| format!("subtasks:\n{item}    {line}\n");
    let without = |line: &str| format!("subtasks:\n{item}").replace(line, "");
    let cases = [
        ("subtasks:\n".to_string(), 3),
        ("subtasks: nada\n".into(), 3),
        ("subtasks:\n  solta\n".into(), 4),
        ("subtasks:\n  - solta\n".into(), 4),
        (with("solta"), 7),
        (
            "subtasks:\n  - status: done\n    definition: aaaaaaaa\n".into(),
            4,
        ),
        (without("    status: done\n"), 4),
        (without("    definition: aaaaaaaa\n"), 4),
        (with("").replace("status: done", "status: feita"), 4),
        (with("before_exit: um"), 4),
        (with("test_changed: talvez"), 4),
        (with("before_at: [1]"), 4),
        (with("nota: x"), 4),
        (format!("subtasks:\n{item}{item}"), 7),
        (format!("subtasks:\n{item}subtasks: []\n"), 7),
        (format!("subtasks:\n{item}\n    after_exit: 0\n"), 8),
    ];
    for (block, line) in cases {
        let task = Task::new(&[FIRST, SECOND], &block);
        let before = task.state();
        let path = task.path.join("estado.yml").display().to_string();
        for error in [
            load(&task.path).map(|_| ()).unwrap_err(),
            save(&task.path, &[]).unwrap_err(),
        ] {
            let error = error.to_string();
            println!("{error}");
            assert!(
                error.starts_with(&format!("{path}: linha {line}: ")),
                "esperada a linha {line} em {block:?}: {error}"
            );
            assert!(
                error.ends_with("; corrija a linha; nada foi gravado"),
                "{error}"
            );
        }
        assert_eq!(task.state(), before);
    }
}

#[test]
fn saved_state_round_trips_with_the_hash() {
    let task = Task::new(&[FIRST, SECOND, THIRD], "");
    let mut items = task.load();
    items[0].record = done(&items[0].record);
    items[1].record = red(&items[1].record);
    // O resumo gravado é o da prova de agora, nunca o que veio no registro.
    let mut stale = items.clone();
    stale[0].record.definition = "antiga".into();
    save(&task.path, &stale).unwrap();
    let block = format!("subtasks:\n  - id: SUB-01\n    status: done\n    definition: {}\n    before_exit: 101\n    before_at: 2027-01-10T12:00:00Z\n    after_exit: 0\n    after_at: 2027-01-10T12:20:00Z\n    test_hash: 9b41d07e\n    test_changed: true\n    delivery: \"Recusa o \\\"vazio\\\": ação concluída.\"\n  - id: SUB-02\n    status: red\n    definition: {}\n    before_exit: 1\n    before_at: 2027-01-10T13:00:00Z\n    after_exit: null\n    after_at: null\n    test_hash: null\n    test_changed: false\n    delivery: null\n", items[0].record.definition, items[1].record.definition);
    assert_eq!(task.state(), synced(&format!("{HEAD}{block}")));
    assert_eq!(task.load(), items);
}

#[test]
fn old_block_without_delivery_loads() {
    let task = Task::new(&[FIRST, SECOND], "");
    let mut items = task.load();
    items[0].record = done(&items[0].record);
    save(&task.path, &items).unwrap();
    let stored = task.state();
    let old: Vec<&str> = stored
        .lines()
        .filter(|line| !line.trim_start().starts_with("delivery:"))
        .collect();
    fs::write(
        task.path.join("estado.yml"),
        format!("{}\n", old.join("\n")),
    )
    .unwrap();
    assert_eq!(task.load()[0].record.delivery, None);
    assert_eq!(task.load()[0].record.status, Status::Done);
}

#[test]
fn state_follows_the_proof_and_not_the_id() {
    let task = Task::new(&[FIRST, SECOND, THIRD], "");
    let mut items = task.load();
    for item in &mut items {
        item.record = done(&item.record);
    }
    save(&task.path, &items).unwrap();

    let renamed = THIRD.replace("Três", "Outro título");
    let changed = SECOND.replace("test dois", "test outro");
    task.write_list(&[&renamed, &changed]);
    let moved = task.load();
    assert_eq!(
        statuses(&moved),
        [("Outro título", Status::Done), ("Dois", Status::Pending)]
    );
    assert_eq!(moved[0].record, items[2].record);

    save(&task.path, &moved).unwrap();
    let state = task.state();
    assert!(state.contains(&format!(
        "  - id: SUB-01\n    status: done\n    definition: {}\n",
        items[2].record.definition
    )));
    assert_eq!(state.matches("- id:").count(), 1, "{state}");
}

#[test]
fn nothing_to_save_leaves_the_file_alone() {
    let task = Task::new(&[FIRST, SECOND], "");
    let without_break = task.state().trim_end().to_string();
    task.write_state(&without_break);
    save(&task.path, &task.load()).unwrap();
    assert_eq!(task.state(), without_break);

    let block = "subtasks:\n  - id: SUB-01\n    status: done\n    definition: aaaaaaaa\n";
    task.write_state(&synced(&format!("{HEAD}{block}")));
    save(&task.path, &task.load()).unwrap();
    assert_eq!(task.state(), synced(&format!("{HEAD}subtasks: []\n")));
}

#[test]
fn count_and_next_follow_the_list() {
    let mut items = Task::new(&[FIRST, SECOND, THIRD], "").load();
    assert_eq!(done_count(&items), 0);
    items[0].record.status = Status::Done;
    items[2].record.status = Status::Done;
    assert_eq!(done_count(&items), 2);
    assert_eq!(next(&items).unwrap().subtask.id, "SUB-02");
    items[1].record.status = Status::Red;
    assert_eq!(next(&items).unwrap().subtask.id, "SUB-02");
    items[1].record.status = Status::Done;
    assert_eq!(next(&items), None);
}

#[test]
fn output_dir_is_inside_the_task_evidence() {
    let task = Task::new(&[FIRST, SECOND], "");
    let dir = output_dir(&task.path, "3f2a9c1b");
    assert!(dir.ends_with("TASK-01/evidencias/validation/subtasks/3f2a9c1b"));
    assert!(!dir.exists());
}

#[test]
fn single_file_save_is_refused_with_migrate() {
    let task = Task::new(&[FIRST, SECOND], "");
    let single = task.path.with_file_name("TASK-02.md");
    fs::write(&single, "---\nid: TASK-02\n---\n").unwrap();
    let error = save(&single, &task.load()).unwrap_err().to_string();
    assert_eq!(error, "a tarefa está em arquivo único; converta com: vostok task migrate SPEC-001; nada foi gravado");
    assert_eq!(
        fs::read_to_string(&single).unwrap(),
        "---\nid: TASK-02\n---\n"
    );
}
