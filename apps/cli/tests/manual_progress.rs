//! Gravação e leitura do `andamento.yml` de um caso manual (SPEC-135, RF-08, RNF-04).

use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;
use vostok::commands::evidence_marks::Marks;
use vostok::commands::manual_attachment::{receive, remove, store};
use vostok::commands::manual_case::script_hash;
use vostok::commands::manual_progress::{Attachment, Case, Origin, Progress, Stage, DISCARDED};

const LINES: [&str; 3] = [
    "- `foto.png` (manual): foto",
    "  - Passos:",
    "    1. Abrir.",
];

fn case() -> (TempDir, Case, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let evidence = dir.path().join("evidencias");
    let case = Case::new(&evidence, "foto.png", &LINES, &dir.path().join("travas"));
    let file = evidence.join("manual/foto.png/andamento.yml");
    (dir, case, file)
}

fn written(file: &PathBuf, text: &str) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn attachment(stage: Stage, file: &str, origin: Origin) -> Attachment {
    Attachment {
        stage,
        file: file.to_string(),
        origin,
        sha256: "ab12".to_string(),
    }
}

/// `load` e `update` recusam o arquivo, citam o caminho e não gravam por cima.
fn assert_unreadable(text: &str) {
    let (_dir, case, file) = case();
    written(&file, text);
    let load = case.load().map(|_| ());
    let update = case.update(|_| Ok(())).map(|_| ());
    for result in [load, update] {
        let error = format!("{:#}", result.expect_err(text));
        assert!(error.contains(&file.display().to_string()), "{error}");
        assert!(error.contains("ilegível"), "{error}");
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
}

#[test]
fn progress_survives_the_round_trip() {
    let (_dir, case, file) = case();
    let notes = [
        ("1", "vi: tudo # certo"),
        ("B1", "disse \"não\"\ne fechou\\"),
    ];
    let expected = Progress {
        script_hash: script_hash(&LINES),
        before: vostok::commands::manual_progress::Before {
            marks: Marks::parse_cell("A1:falhou").unwrap(),
            missing_reason: "sem: aparelho".to_string(),
        },
        marks: Marks::parse_cell("1:ok 2:na B1:bloqueado").unwrap(),
        notes: notes
            .map(|(item, note)| (item.to_string(), note.to_string()))
            .into(),
        attachments: vec![
            attachment(Stage::Before, "01-a b.png", Origin::Agent),
            attachment(Stage::After, "01-c.log", Origin::User),
        ],
        retest_reason: "corrigido".to_string(),
        tested_code: "abc".to_string(),
    };
    let wanted = expected.clone();
    case.update(|progress| {
        *progress = wanted;
        Ok(())
    })
    .unwrap();
    assert!(file.is_file());
    let loaded = case.load().unwrap();
    assert_eq!(loaded.progress, expected);
    assert_eq!(loaded.discarded, None);
}

#[test]
fn contract_example_is_read() {
    let (_dir, case, file) = case();
    let hash = script_hash(&LINES);
    written(
        &file,
        &format!("script_hash: {hash}\nbefore: {{ marks: \"A1:ok\", missing_reason: \"\" }}\nmarks: \"1:ok B1:bloqueado\"\nnotes: {{ B1: \"sem o segundo aparelho\" }}\nattachments:\n  - {{ stage: after, file: 01-recusada.png, origin: usuario, sha256: ab12 }}\nretest_reason: \"\"\n"),
    );
    let progress = case.load().unwrap().progress;
    assert_eq!(progress.before.marks.cell(), "A1:ok");
    assert_eq!(progress.marks.cell(), "1:ok B1:bloqueado");
    assert_eq!(progress.notes["B1"], "sem o segundo aparelho");
    assert_eq!(
        progress.attachments,
        [attachment(Stage::After, "01-recusada.png", Origin::User)]
    );
}

#[test]
fn broken_file_is_an_error_and_is_not_overwritten() {
    let item = |stage: &str, origin: &str| {
        format!("attachments:\n  - {{ stage: {stage}, file: 01-a.png, origin: {origin}, sha256: ab }}\n")
    };
    for text in [
        "script_hash \"sem dois pontos\"\n".to_string(),
        "marks: \"1:talvez\"\n".to_string(),
        "notes: \"texto\"\n".to_string(),
        "attachments: \"texto\"\n".to_string(),
        item("durante", "usuario"),
        item("after", "outro"),
    ] {
        assert_unreadable(&text);
    }
}

#[test]
fn file_outside_the_folder_is_refused() {
    for name in ["../x.png", "a/b.png", "..", ""] {
        assert_unreadable(&format!(
            "attachments:\n  - {{ stage: after, file: \"{name}\", origin: usuario, sha256: ab }}\n"
        ));
    }
}

#[test]
fn failed_change_writes_nothing() {
    let (_dir, case, file) = case();
    let change = |progress: &mut Progress| {
        progress.retest_reason = "x".to_string();
        anyhow::bail!("mudança recusada")
    };
    let error = case.update(change).expect_err("deveria falhar");
    assert_eq!(error.to_string(), "mudança recusada");
    assert!(!file.exists());
    case.update(|progress| {
        progress.retest_reason = "primeiro".to_string();
        Ok(())
    })
    .unwrap();
    let before = fs::read_to_string(&file).unwrap();
    assert!(case.update(change).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
}

/// Grava uma marca e devolve o mesmo caso com o roteiro já mudado.
fn marked_then_changed(dir: &TempDir, case: &Case) -> Case {
    case.update(|progress| {
        progress.marks = Marks::parse_cell("1:ok").unwrap();
        Ok(())
    })
    .unwrap();
    let lines = [LINES[0], LINES[1], "    1. Fechar."];
    let evidence = dir.path().join("evidencias");
    Case::new(&evidence, "foto.png", &lines, &dir.path().join("travas"))
}

#[test]
fn cb05_attaching_and_removing_tell_what_was_discarded() {
    let (dir, case, _) = case();
    let changed = marked_then_changed(&dir, &case);
    let incoming = receive(&changed, "a.log", &mut &b"um"[..], 100).unwrap();
    let (stored, discarded) = store(&changed, incoming, Stage::After, Origin::User).unwrap();
    assert_eq!(discarded, Some(DISCARDED));
    let changed = marked_then_changed(&dir, &case);
    let discarded = remove(&changed, Stage::After, &stored.file, Origin::User).unwrap();
    assert_eq!(discarded, Some(DISCARDED));
}
