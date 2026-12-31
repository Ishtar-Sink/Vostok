//! A recusa parada no meio da gravação se completa ao ser repetida, e outra recusa não é confundida com
//! ela (SPEC-115, RN-11 e CB-28).

mod common;

use std::fs;
use std::path::PathBuf;

use common::cancel_fixture::{record, set_state, snapshot, spec_text, state};
use common::finalize_light::run;
use common::story_fixture::{accepted_story, spec_status, story_file};
use common::Project;

const TASKS: [&str; 2] = ["TASK-01", "TASK-02"];
const REASON: &str = "falta o total";

#[track_caller]
fn reject(project: &Project, reason: &str) -> String {
    let target = ["story", "reject", "SPEC-001", "STO-01"];
    let options = ["--reason", reason, "--tasks", "TASK-01,TASK-02"];
    let (code, stdout, stderr) = run(project, &[target, options].concat());
    assert_eq!(code, 0, "{stdout}{stderr}");
    stdout
}

/// Lugar do arquivo na gravação da recusa.
fn rank(path: &str) -> usize {
    let order = [
        "historias/STO-01.yml",
        "SPEC-001-exemplo.md",
        "TASK-01/README.md",
        "TASK-02/README.md",
        "TASK-01/registro.md",
        "TASK-02/registro.md",
        "TASK-01/estado.yml",
        "TASK-02/estado.yml",
    ];
    let found = order.iter().position(|end| path.ends_with(end));
    found.unwrap_or_else(|| panic!("fora da ordem: {path}"))
}

/// Uma recusa completa e, na ordem de gravação, o antes e o depois de cada arquivo que ela mudou.
struct Cut {
    project: Project,
    files: Vec<(PathBuf, Vec<u8>, Vec<u8>)>,
}

impl Cut {
    fn new() -> Self {
        let project = accepted_story();
        spec_status(&project, "implemented");
        let before = snapshot(&project);
        reject(&project, REASON);
        let after = snapshot(&project);
        assert_eq!(before.len(), after.len());
        let mut files: Vec<_> = before
            .into_iter()
            .zip(after)
            .filter(|(old, new)| old != new)
            .map(|((path, old), (_, new))| (path, old, new))
            .collect();
        files.sort_by_key(|(path, ..)| rank(&path.to_string_lossy()));
        assert!(files.len() >= 6, "{}", files.len());
        Cut { project, files }
    }

    /// Como uma queda depois de `done` arquivos gravados.
    fn stop_after(&self, done: usize) {
        for (at, (path, old, new)) in self.files.iter().enumerate() {
            fs::write(path, if at < done { new } else { old }).unwrap();
        }
    }
}

#[track_caller]
fn assert_rejections(project: &Project, count: usize) {
    for task in TASKS {
        let text = state(project, task);
        assert!(text.contains("\nstatus: in_progress\n"), "{text}");
    }
    let spec = spec_text(project);
    assert!(spec.contains("\nstatus: planned\n"), "{spec}");
    let content = story_file(project, "STO-01");
    let found = content.matches("result: rejected").count();
    assert_eq!(found, count, "{content}");
}

#[test]
fn cb28_interrupted_rejection_completes() {
    let cut = Cut::new();
    for done in 1..cut.files.len() {
        cut.stop_after(done);
        reject(&cut.project, REASON);
        assert_rejections(&cut.project, 1);
    }
}

#[test]
fn cb28_completing_reopens_only_what_is_left() {
    let cut = Cut::new();
    cut.stop_after(cut.files.len() - 1);
    let stdout = reject(&cut.project, REASON);
    assert!(stdout.contains("TASK-02 reaberta:"), "{stdout}");
    assert!(!stdout.contains("TASK-01 reaberta:"), "{stdout}");
}

#[test]
fn cb28_other_words_are_a_new_rejection() {
    let cut = Cut::new();
    cut.stop_after(1);
    reject(&cut.project, "outro");
    assert_rejections(&cut.project, 2);
}

#[test]
fn rn11_same_words_after_the_correction_are_a_new_rejection() {
    let project = accepted_story();
    reject(&project, REASON);
    for task in TASKS {
        set_state(&project, task, "status", "done");
        let path = format!("vostok/work/tasks/SPEC-001/{task}/registro.md");
        let row = "| 9 | 2099-01-01T00:00:00Z | conclusão | done | ok |\n";
        let text = record(&project, task) + row;
        fs::write(project.root().join(path), text).unwrap();
    }
    reject(&project, REASON);
    assert_rejections(&project, 2);
}
