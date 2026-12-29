//! Anexos do caso manual e o resultado ligado ao texto e aos anexos (SPEC-135, RF-07, RF-09, RF-11, CT-06, CT-08, CT-11, CB-01 a CB-05).

mod common;

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::thread;

use common::closing::{add, project, PASSING};
use common::detail_fixture::{run, task_file, write_file};
use common::manual_fixture::start_without_comparison;
use common::Project;
use vostok::commands::evidence_fields::evidence_lines;
use vostok::commands::evidence_marks::Marks;
use vostok::commands::manual_attachment::{max_bytes, receive, remove, store};
use vostok::commands::manual_progress::{Attachment, Case, Origin, Stage, DISCARDED};
use vostok::commands::review_hash::case_hash;
use vostok::support::sha256_hex;

const TASK_DIR: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const NAME: &str = "protecao.png";
const MB: u64 = 1_048_576;
const SCRIPT: &str = "- `protecao.png` (manual): resultado da ferramenta no aparelho\n  - Título: A ferramenta não se conecta\n  - Prova: a proteção impede a depuração.\n  - Trecho: o aviso de recusa.\n  - Falha: a ferramenta conecta.\n  - Passos:\n    1. Abrir o aplicativo.\n    2. Tentar conectar a ferramenta.\n  - Antes:\n    1. A ferramenta se conecta.\n  - Deve:\n    1. A ferramenta não se conecta.\n  - Bordas:\n    1. O aplicativo segue abrindo.";
const OLD: &str = "- `protecao.png` (manual): foto do aparelho\n  - Prova: a proteção aparece.\n  - Trecho: o aviso.\n  - Falha: sem aviso.\n  - Deve:\n    1. A foto mostra o aviso.";
const ALL_MARKED: [&str; 4] = ["--reviewed", "EV-01", "--marcas", "1:ok,B1:na"];
const UNREVIEWED: &str = "sem conferência humana";
const WITHOUT_FILE: &str = "Casos de teste manual sem resultado";

fn evidence_dir(p: &Project) -> PathBuf {
    p.root().join(TASK_DIR).join("evidencias")
}

/// TASK-01 em execução, com a EV-01 manual já pedida pelo `task evidence`.
fn reviewing(evidence: &str) -> Project {
    let p = project("[manual]");
    add(&p, "TASK-01", PASSING);
    write_file(
        &p,
        &format!("{TASK_DIR}/verificacao.md"),
        &format!("### Baseline\n\n- `cat valor.txt`\n\n### Verificação\n\n{PASSING}\n\n### Evidências\n\n{evidence}\n"),
    );
    start_without_comparison(&p);
    review(&p, &[]);
    p
}

fn case_of(p: &Project, text: &str) -> Case {
    let lines = evidence_lines(text, NAME);
    Case::new(&evidence_dir(p), NAME, &lines, &p.root().join("travas"))
}

fn case(p: &Project) -> Case {
    case_of(p, &task_file(p, "TASK-01", "verificacao.md"))
}

fn attach_at(case: &Case, name: &str, bytes: &[u8], stage: Stage) -> Attachment {
    let incoming = receive(case, name, &mut &bytes[..], MB).unwrap();
    store(case, incoming, stage, Origin::User).unwrap().0
}

fn attach(case: &Case, name: &str, bytes: &[u8], origin: Origin) -> Attachment {
    let incoming = receive(case, name, &mut &bytes[..], MB).unwrap();
    store(case, incoming, Stage::After, origin).unwrap().0
}

fn review(p: &Project, args: &[&str]) -> (bool, String, String) {
    let command = ["task", "evidence", "SPEC-001", "TASK-01"];
    run(p, &[command.as_slice(), args].concat())
}

fn accepted(p: &Project, args: &[&str]) -> String {
    let (ok, stdout, stderr) = review(p, args);
    assert!(ok, "{args:?}: {stdout}{stderr}");
    stdout
}

fn refused(p: &Project, args: &[&str], message: &str) {
    let path = p.root().join(TASK_DIR).join("conferencias.md");
    let before = fs::read(&path).ok();
    let (ok, stdout, stderr) = review(p, args);
    assert!(!ok, "{args:?} foi aceito: {stdout}");
    assert!(stderr.contains(message), "faltou {message:?} em {stderr}");
    assert_eq!(fs::read(&path).ok(), before);
}

fn row(p: &Project) -> String {
    let reviews = task_file(p, "TASK-01", "conferencias.md");
    let last = reviews.lines().rfind(|line| line.starts_with("| EV-01 |"));
    last.unwrap_or_default().to_string()
}

fn progress_text(case: &Case) -> String {
    fs::read_to_string(case.folder().join("andamento.yml")).unwrap()
}

/// Todos os arquivos abaixo de `dir`, inclusive temporários.
fn files_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .map(|entry| entry.unwrap().path())
        .flat_map(|path| match path.is_dir() {
            true => files_in(&path),
            false => vec![path],
        })
        .collect()
}

fn message<T>(result: anyhow::Result<T>) -> String {
    match result {
        Ok(_) => panic!("deveria recusar"),
        Err(error) => format!("{error:#}"),
    }
}

#[test]
fn ct06_case_without_attachment_is_accepted() {
    let p = reviewing(SCRIPT);
    let stdout = accepted(&p, &ALL_MARKED);
    assert!(stdout.contains("Resultado: passed"), "{stdout}");
    let line = row(&p);
    assert!(line.contains("| protecao.png | conferida |"), "{line}");
    assert!(line.contains(&case_hash(&case(&p)).unwrap()), "{line}");
    assert!(line.contains("| sem anexo |"), "{line}");
    assert!(line.ends_with("| 1:ok B1:na |"), "{line}");
    let stdout = accepted(&p, &[]);
    assert!(stdout.contains("Resultado: passed"), "{stdout}");
    assert!(!stdout.contains(WITHOUT_FILE), "{stdout}");
    assert!(!stdout.contains(UNREVIEWED), "{stdout}");
}

#[test]
fn ct06_accept_without_every_mark_is_refused() {
    let p = reviewing(SCRIPT);
    refused(
        &p,
        &["--reviewed", "EV-01", "--marcas", "1:ok"],
        "sem marca: B1",
    );
}

#[test]
fn ct06_text_of_the_user_comes_before_the_note() {
    let p = reviewing(SCRIPT);
    accepted(
        &p,
        &[&ALL_MARKED[..], &["--motivo", "vi no aparelho"]].concat(),
    );
    let line = row(&p);
    assert!(line.contains("| vi no aparelho · sem anexo |"), "{line}");
}

#[test]
fn ct06_empty_file_is_still_refused() {
    let p = reviewing(SCRIPT);
    fs::write(evidence_dir(&p).join(NAME), "").unwrap();
    refused(&p, &ALL_MARKED, "está vazia; nada foi registrado");
}

#[test]
fn ct06_old_manual_without_script_can_go_without_file() {
    let p = reviewing(OLD);
    accepted(&p, &["--reviewed", "EV-01", "--marcas", "1:ok"]);
    assert!(row(&p).contains("| sem anexo |"), "{}", row(&p));
    fs::write(evidence_dir(&p).join(NAME), "foto").unwrap();
    let stdout = accepted(&p, &[]);
    assert!(stdout.contains(UNREVIEWED), "{stdout}");
}

#[test]
fn ct08_agent_attachment_keeps_its_origin() {
    let p = reviewing(SCRIPT);
    let case = case(&p);
    attach(&case, "saida.log", b"recusada", Origin::Agent);
    let progress = case.load().unwrap().progress;
    assert_eq!(progress.attachments.len(), 1);
    assert_eq!(progress.attachments[0].origin, Origin::Agent);
    assert_eq!(progress.attachments[0].sha256, sha256_hex(b"recusada"));
    assert!(progress_text(&case).contains("origin: \"agente\""));
}

#[test]
fn ct08_agent_cannot_remove_the_attachment_of_the_user() {
    let p = reviewing(SCRIPT);
    let case = case(&p);
    let old = evidence_dir(&p).join(NAME);
    fs::write(&old, "foto antiga").unwrap();
    let mine = attach(&case, "foto.png", b"minha", Origin::User);
    let stored = case.folder().join("depois").join(&mine.file);
    let before = progress_text(&case);
    for file in [mine.file.as_str(), NAME] {
        let error = message(remove(&case, Stage::After, file, Origin::Agent));
        assert!(error.contains("anexo do usuário"), "{error}");
    }
    assert_eq!(progress_text(&case), before);
    assert_eq!(fs::read(&stored).unwrap(), b"minha");
    assert_eq!(fs::read(&old).unwrap(), b"foto antiga");
    for file in [mine.file.as_str(), NAME] {
        remove(&case, Stage::After, file, Origin::User).unwrap();
    }
    assert!(!stored.exists() && !old.exists());
    assert!(case.load().unwrap().progress.attachments.is_empty());
    let error = message(remove(&case, Stage::After, &mine.file, Origin::User));
    assert!(error.contains("não é anexo deste caso"), "{error}");
}

#[test]
fn ct11_swapped_attachment_drops_the_result() {
    let p = reviewing(SCRIPT);
    let case = case(&p);
    attach(&case, "a.png", b"um", Origin::User);
    let second = attach(&case, "b.png", b"dois", Origin::User);
    let path = case.folder().join("depois").join(&second.file);
    let stdout = accepted(&p, &ALL_MARKED);
    assert!(stdout.contains("Resultado: passed"), "{stdout}");
    assert!(!row(&p).contains("sem anexo"), "{}", row(&p));
    let asks = |p: &Project| accepted(p, &[]).contains(WITHOUT_FILE);
    fs::write(&path, "outro").unwrap();
    assert!(asks(&p));
    fs::write(&path, "dois").unwrap();
    assert!(!asks(&p));
    fs::remove_file(&path).unwrap();
    assert!(asks(&p));
}

#[test]
fn ct11_changed_step_drops_the_result() {
    let p = reviewing(SCRIPT);
    fs::write(evidence_dir(&p).join(NAME), "foto").unwrap();
    accepted(&p, &ALL_MARKED);
    let text = task_file(&p, "TASK-01", "verificacao.md");
    let changed = text.replace("Tentar conectar", "Conectar pelo cabo");
    assert_ne!(changed, text);
    write_file(&p, &format!("{TASK_DIR}/verificacao.md"), &changed);
    let adjust = [
        "task",
        "adjust",
        "record",
        "SPEC-001",
        "TASK-01",
        "muda o passo",
    ];
    let (ok, stdout, stderr) = run(&p, &adjust);
    assert!(ok, "{stdout}{stderr}");
    assert!(
        stdout.contains("EV-01 protecao.png derrubada (roteiro mudou)"),
        "{stdout}"
    );
    assert!(row(&p).contains("| retirada |"), "{}", row(&p));
}

#[test]
fn cb01_attachment_over_the_limit_writes_nothing() {
    let p = reviewing(SCRIPT);
    let config = p.root().join("tasks-teste.yml");
    let limit_of = |text: &str| {
        fs::write(&config, text).unwrap();
        max_bytes(&config)
    };
    assert_eq!(limit_of("outra: 1\n").unwrap(), 50 * MB);
    for value in ["abc", "0", "18446744073709551615"] {
        let error = message(limit_of(&format!("evidence_attachment_max_mb: {value}\n")));
        assert!(
            error.contains("evidence_attachment_max_mb") && error.contains(value),
            "{error}"
        );
    }
    let limit = limit_of("evidence_attachment_max_mb: 1\n").unwrap();
    assert_eq!(limit, MB);
    let case = case(&p);
    let exact = vec![7; MB as usize];
    let incoming = receive(&case, "video.mp4", &mut exact.as_slice(), limit).unwrap();
    store(&case, incoming, Stage::After, Origin::User).unwrap();
    let (text, files) = (progress_text(&case), files_in(&evidence_dir(&p)));
    let above = vec![7; MB as usize + 1];
    let error = message(receive(&case, "video.mp4", &mut above.as_slice(), limit));
    assert!(error.contains("passa do limite de 1 MB"), "{error}");
    assert_eq!(progress_text(&case), text);
    assert_eq!(files_in(&evidence_dir(&p)), files);
}

#[test]
fn cb02_type_outside_the_list_is_refused() {
    let p = reviewing(SCRIPT);
    let case = case(&p);
    let list = "png, jpg, jpeg, gif, webp, mp4, webm, mov, txt, log, md, csv, json";
    for name in ["pagina.html", "desenho.svg", "semtipo"] {
        let error = message(receive(&case, name, &mut &b"x"[..], MB));
        assert!(error.contains(name) && error.contains(list), "{error}");
    }
    assert!(!case.folder().exists());
    let stored = attach(&case, "FOTO.PNG", b"x", Origin::User);
    assert_eq!(stored.file, "01-FOTO.PNG");
}

#[test]
fn cb03_same_name_gets_its_own_number() {
    let p = reviewing(SCRIPT);
    let case = case(&p);
    let first = attach(&case, "foto.png", b"um", Origin::User);
    let second = attach(&case, "/tmp/foto.png", b"dois", Origin::User);
    assert_eq!([&first.file, &second.file], ["01-foto.png", "02-foto.png"]);
    let after = case.folder().join("depois");
    assert_eq!(fs::read(after.join("01-foto.png")).unwrap(), b"um");
    assert_eq!(fs::read(after.join("02-foto.png")).unwrap(), b"dois");
    let before = attach_at(&case, "foto.png", b"antes", Stage::Before);
    assert_eq!(before.file, "01-foto.png");
    assert!(case.folder().join("antes/01-foto.png").is_file());
    thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| attach(&case, "foto.png", b"junto", Origin::User));
        }
    });
    let progress = case.load().unwrap().progress;
    let mut names: Vec<&str> = progress
        .attachments
        .iter()
        .filter(|attachment| attachment.stage == Stage::After)
        .map(|attachment| attachment.file.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["01-foto.png", "02-foto.png", "03-foto.png", "04-foto.png"]
    );
}

#[test]
fn cb04_old_file_is_the_first_attachment() {
    let p = reviewing(SCRIPT);
    let case = case(&p);
    let old = evidence_dir(&p).join(NAME);
    fs::write(&old, "foto antiga").unwrap();
    attach(&case, "nova.png", b"nova", Origin::User);
    let progress = case.load().unwrap().progress;
    let listed = case.attachments(&progress);
    assert_eq!(listed.len(), 2);
    assert!(listed[0].legacy && !listed[1].legacy);
    assert_eq!(listed[0].path, old);
    assert_eq!(listed[0].attachment.stage, Stage::After);
    assert_eq!(listed[0].attachment.origin, Origin::User);
    assert_eq!(listed[1].attachment.file, "01-nova.png");
    assert!(!progress_text(&case).contains(NAME));
}

#[test]
fn cb05_changed_script_drops_marks_and_keeps_attachments() {
    let p = reviewing(SCRIPT);
    let case = case(&p);
    attach(&case, "foto.png", b"um", Origin::User);
    case.update(|progress| {
        progress.marks = Marks::parse_cell("1:ok").unwrap();
        progress.before.marks = Marks::parse_cell("A1:ok").unwrap();
        progress.before.missing_reason = "sem aparelho".to_string();
        progress.notes.insert("1".to_string(), "nota".to_string());
        Ok(())
    })
    .unwrap();
    let text = progress_text(&case);
    let changed = case_of(&p, &SCRIPT.replace("Abrir o aplicativo", "Fechar tudo"));
    let loaded = changed.load().unwrap();
    assert_eq!(loaded.discarded, Some(DISCARDED));
    let progress = loaded.progress;
    assert_eq!(progress.marks, Marks::default());
    assert_eq!(progress.before.marks, Marks::default());
    assert!(progress.notes.is_empty());
    assert_eq!(progress.before.missing_reason, "sem aparelho");
    assert_eq!(progress.attachments.len(), 1);
    assert_eq!(progress_text(&case), text);
    changed.update(|_| Ok(())).unwrap();
    assert_eq!(changed.load().unwrap().discarded, None);
}

/// Entrega 70.000 bytes e cai, como um envio cortado.
struct Broken(usize);

impl Read for Broken {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.0.min(buffer.len());
        if count == 0 {
            return Err(io::Error::other("conexão caiu"));
        }
        self.0 -= count;
        Ok(count)
    }
}

#[test]
fn interrupted_upload_leaves_nothing() {
    let p = reviewing(SCRIPT);
    let case = case(&p);
    let error = message(receive(&case, "video.mp4", &mut Broken(70_000), MB));
    assert!(error.contains("conexão caiu"), "{error}");
    assert_eq!(files_in(&case.folder()), Vec::<PathBuf>::new());
}
