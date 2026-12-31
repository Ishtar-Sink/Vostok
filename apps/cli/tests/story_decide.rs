//! O aceite da história dado no chat e o término da spec (SPEC-115, RF-19, RF-20, RF-23, RF-38, RN-01,
//! RN-09, RN-11, CT-13, CT-16, CB-11, CB-12, CB-16, CB-18, CB-22, CB-28 e CB-29).

mod aval;
mod common;

use aval::{conduct, conduct_grant};
use common::cancel_fixture::{cancel, snapshot, spec_text};
use common::finalize_light::{passes, run};
use common::story_fixture::{
    accept_story, archive_spec, created_without_stories, decide, evidence_file, evidences,
    ready_story, remove_story, reviews, set_statuses, spec_status, story_depends, story_file,
    story_version, write_story,
};
use common::Project;

const SECOND_STORY: [&str; 2] = ["TASK-03", "TASK-04"];
const OLD_VERSION: &str = "000000000000";
const DECIDED: &str = "SPEC-001/STO-01 já foi aceita em 2027-01-10T12:00:00Z";
const NEXT: &str = "Próximo: vostok spec next SPEC-001\n";
const SPEC: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";

fn accept(project: &Project, id: &str, options: &[&str]) -> (i32, String, String) {
    run(
        project,
        &[&["story", "accept", "SPEC-001", id], options].concat(),
    )
}

fn accept_args(version: &str) -> [&str; 8] {
    [
        "story",
        "accept",
        "SPEC-001",
        "STO-01",
        "--version",
        version,
        "--pedido",
        "ok",
    ]
}

/// O comando sai com 1, a mensagem é a esperada e nada muda.
#[track_caller]
fn refused(project: &Project, args: &[&str], message: &str) {
    let before = snapshot(project);
    let (code, stdout, stderr) = run(project, args);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert!(stderr.contains(message), "{message}\n{stderr}");
    assert_eq!(snapshot(project), before);
}

#[test]
fn ct13_accept_records_words_version_and_origin() {
    let project = ready_story();
    let version = story_version(&project, "STO-01");
    let before = story_file(&project, "STO-01");
    let (code, stdout, stderr) = accept_story(&project, "STO-01");
    assert_eq!(code, 0, "{stderr}");
    let first =
        format!("Aceite gravado: SPEC-001/STO-01 (Exportar), versão {version}, origem chat.");
    assert_eq!(stdout.lines().next(), Some(first.as_str()));
    let after = story_file(&project, "STO-01");
    let at = after.lines().find_map(|line| line.strip_prefix("    at: "));
    let at = at.expect("a decisão tem data");
    let decision = format!("decisions:\n  - result: accepted\n    at: {at}\n    version: {version}\n    origin: chat\n    words: \"aceito a STO-01\"\n    tasks: []\n");
    assert_eq!(after, before.replace("decisions: []\n", &decision));
}

#[test]
fn rn09_unseen_print_does_not_stop_the_accept() {
    let project = ready_story();
    let (code, stdout, _) = accept_story(&project, "STO-01");
    assert_eq!(code, 0);
    let line = "Para olhar depois: 1 print; veja: vostok task oracle list SPEC-001\n";
    assert!(stdout.contains(line), "{stdout}");
    let list = passes(&project, &["task", "oracle", "list", "SPEC-001"]);
    assert!(list.contains("SPEC-001 TASK-02 EV-01"), "{list}");
}

#[test]
fn ct13_words_stay_in_one_line() {
    let project = ready_story();
    let version = story_version(&project, "STO-01");
    let words = "aceito \"tudo\" \\ já\n  - result: voided\u{7}";
    let options = ["--version", &version, "--pedido", words];
    let (code, _, stderr) = accept(&project, "STO-01", &options);
    assert_eq!(code, 0, "{stderr}");
    let shown = passes(&project, &["story", "show", "SPEC-001", "STO-01", "--json"]);
    let shown: serde_json::Value = serde_json::from_str(&shown).unwrap();
    let decisions = shown["decisoes"].as_array().unwrap();
    assert_eq!(decisions.len(), 1, "{shown}");
    assert_eq!(decisions[0]["resultado"], "accepted");
    let kept = "aceito \"tudo\" \\ já - result: voided";
    assert_eq!(decisions[0]["palavras"], kept);
}

#[test]
fn rn11_accept_keeps_the_rest_of_the_file() {
    let project = ready_story();
    let block = "autonomy:\n  ate: done\n";
    let before = story_file(&project, "STO-01") + block;
    write_story(&project, "STO-01", &before);
    let (code, _, stderr) = accept_story(&project, "STO-01");
    assert_eq!(code, 0, "{stderr}");
    let after = story_file(&project, "STO-01");
    let start = |text: &str| text.split("decisions:").next().unwrap().to_string();
    assert_eq!(start(&after), start(&before));
    assert!(after.contains("  - result: accepted\n"), "{after}");
    assert!(
        after.ends_with(&format!("    tasks: []\n{block}")),
        "{after}"
    );
}

#[test]
fn ct13_accept_without_words_is_refused() {
    let project = ready_story();
    let version = story_version(&project, "STO-01");
    let args = [
        "story",
        "accept",
        "SPEC-001",
        "STO-01",
        "--version",
        &version,
    ];
    let message =
        "o aceite precisa das palavras do usuário em --pedido \"<palavras>\"; nada foi gravado";
    refused(&project, &args, message);
    let control = [&args[..], &["--pedido", "\u{7}"]].concat();
    refused(&project, &control, message);
    assert_eq!(accept(&project, "STO-01", &["--pedido", "ok"]).0, 2);
}

#[test]
fn cb11_old_version_is_refused() {
    let project = ready_story();
    let args = accept_args(OLD_VERSION);
    refused(&project, &args, "a versão 000000000000 não é a atual da SPEC-001/STO-01; mostre a história de novo ao usuário: vostok story show SPEC-001 STO-01; nada foi gravado");
}

#[test]
fn ct13_pending_evidences_are_listed() {
    let project = ready_story();
    set_statuses(&project, &["TASK-02"], "in_progress");
    let items = "- `falta.txt` (automática): `true`\n- `nova.png` (print): `true`\n\
                 - `testes.txt` (automática): `true`\n  - Testes: `caso_um`\n\
                 - `ruim.png` (print): `true`\n- `aparelho.txt` (manual): no aparelho\n\
                 - `outro.txt` (manual): no aparelho";
    evidences(&project, "TASK-01", items);
    evidence_file(&project, "TASK-01", "nova.png", "nova");
    let log = "$ x\n# código de saída: 0\n\ntest caso_um ... FAILED\n";
    evidence_file(&project, "TASK-01", "testes.txt", log);
    evidence_file(&project, "TASK-01", "ruim.png", "ruim");
    evidence_file(&project, "TASK-01", "outro.txt", "parei");
    let rows = [
        ("EV-04", "ruim.png", "recusada", "chat", "ruim"),
        ("EV-06", "outro.txt", "bloqueada", "chat", "parei"),
    ];
    reviews(&project, "TASK-01", &rows);
    let args = accept_args(OLD_VERSION);
    let expected = "Erro: a SPEC-001/STO-01 ainda não pode ser aceita:\n\
                    - TASK-02 (in_progress): tarefa aberta\n\
                    - TASK-01 EV-02 nova.png (print, por conferir)\n\
                    - TASK-01 EV-03 testes.txt (testes, reprovada)\n\
                    - TASK-01 EV-04 ruim.png (print, recusado)\n\
                    - TASK-01 EV-05 aparelho.txt (manual, por testar)\n\
                    - TASK-01 EV-06 outro.txt (manual, bloqueada)\n\
                    - TASK-02 EV-01 tela.png (print, por conferir)\n\
                    nada foi gravado\n";
    refused(&project, &args, expected);
}

#[test]
fn ct13_other_refusals_say_the_reason() {
    let refuse = |project: &Project, spec: &str, story: &str, message: &str| {
        let args = [
            "story",
            "accept",
            spec,
            story,
            "--version",
            OLD_VERSION,
            "--pedido",
            "ok",
        ];
        refused(project, &args, &format!("{message}; nada foi gravado"));
    };
    let project = ready_story();
    let missing = "história STO-09 não encontrada em SPEC-001; veja: vostok story list SPEC-001";
    refuse(&project, "SPEC-001", "STO-09", missing);
    refuse(
        &project,
        "SPEC-009",
        "STO-01",
        "spec SPEC-009 não encontrada",
    );
    spec_status(&project, "approved");
    refuse(
        &project,
        "SPEC-001",
        "STO-01",
        "a SPEC-001 está 'approved'; só história de spec 'planned' ou 'implemented' é decidida",
    );
    spec_status(&project, "planned");
    set_statuses(&project, &["TASK-01", "TASK-02"], "cancelled");
    let cancelled = "a SPEC-001/STO-01 está cancelada; não há o que aceitar";
    refuse(&project, "SPEC-001", "STO-01", cancelled);
    let without = created_without_stories();
    let none = "a spec SPEC-001 não tem histórias; não há o que decidir";
    refuse(&without, "SPEC-001", "STO-01", none);
}

#[test]
fn cb16_archived_story_is_not_accepted() {
    let project = ready_story();
    let version = story_version(&project, "STO-01");
    archive_spec(&project);
    let args = accept_args(&version);
    let message = "a SPEC-001 está arquivada; a história só pode ser lida; nada foi gravado";
    refused(&project, &args, message);
}

#[test]
fn cb18_missing_story_file_stops_the_accept() {
    let project = ready_story();
    let version = story_version(&project, "STO-01");
    remove_story(&project, "STO-02");
    let args = accept_args(&version);
    refused(&project, &args, "arquivo de história ausente:");
    refused(&project, &args, "historias/STO-02.yml");
}

#[test]
fn rn01_only_the_user_words_accept() {
    let project = ready_story();
    set_statuses(&project, &SECOND_STORY, "done");
    conduct_grant(&project, "SPEC-001", "implemented");
    let files = || ["STO-01", "STO-02"].map(|id| story_file(&project, id));
    let before = files();
    let (code, stdout, _) = conduct(&project, &["next", "SPEC-001"]);
    assert_eq!(code, 4, "{stdout}");
    let version = story_version(&project, "STO-01");
    let (code, _, stderr) = accept(&project, "STO-01", &["--version", &version]);
    assert_eq!(code, 1);
    assert!(stderr.contains("o aceite precisa das palavras"), "{stderr}");
    assert_eq!(files(), before);
    let args = ["story", "list", "SPEC-001", "--pedido", "x"];
    let gates = "task commit apply, plan extend e story accept";
    refused(&project, &args, gates);
}

#[cfg(unix)]
fn set_mode(project: &Project, path: &str, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let permissions = std::fs::Permissions::from_mode(mode);
    std::fs::set_permissions(project.root().join(path), permissions).unwrap();
}

#[cfg(unix)]
#[test]
fn cb28_failed_accept_changes_nothing() {
    let project = ready_story();
    let version = story_version(&project, "STO-01");
    let path = "vostok/work/tasks/SPEC-001/historias/STO-01.yml";
    set_mode(&project, path, 0o444);
    let args = accept_args(&version);
    refused(&project, &args, "não foi possível gravar");
}

#[track_caller]
fn assert_spec(project: &Project, status: &str) {
    let text = spec_text(project);
    assert!(text.contains(&format!("\nstatus: {status}\n")), "{text}");
}

#[track_caller]
fn accepted(project: &Project, id: &str) -> String {
    let (code, stdout, stderr) = accept_story(project, id);
    assert_eq!(code, 0, "{stdout}{stderr}");
    stdout
}

#[track_caller]
fn repeated(project: &Project) -> String {
    let options = ["--version", OLD_VERSION, "--pedido", "ok"];
    let (code, stdout, stderr) = accept(project, "STO-01", &options);
    assert_eq!(code, 0, "{stdout}{stderr}");
    stdout
}

#[test]
fn ct16_accept_says_what_was_released_and_what_is_open() {
    let project = ready_story();
    story_depends(&project, "STO-02", "STO-01");
    let version = story_version(&project, "STO-01");
    let expected = format!(
        "Aceite gravado: SPEC-001/STO-01 (Exportar), versão {version}, origem chat.\n\
         Para olhar depois: 1 print; veja: vostok task oracle list SPEC-001\n\
         Histórias liberadas: STO-02.\n\
         Tarefas de SPEC-001 ainda não concluídas: TASK-03, TASK-04.\n{NEXT}"
    );
    assert_eq!(accepted(&project, "STO-01"), expected);
    assert_spec(&project, "planned");
    let free = accepted(&ready_story(), "STO-01");
    assert!(!free.contains("Histórias liberadas"), "{free}");
}

#[test]
fn ct16_last_accept_marks_the_spec() {
    let project = ready_story();
    set_statuses(&project, &SECOND_STORY, "done");
    let first = accepted(&project, "STO-01");
    let waiting = "\nFaltam aceites em SPEC-001: STO-02.\n";
    assert!(first.contains(waiting), "{first}");
    assert_spec(&project, "planned");
    let last = accepted(&project, "STO-02");
    let marked = "\nSPEC-001 marcada como 'implemented'.\n";
    assert!(last.contains(marked), "{last}");
    assert_spec(&project, "implemented");
}

#[test]
fn ct16_cancelled_story_needs_no_accept() {
    let project = ready_story();
    accepted(&project, "STO-01");
    let output = cancel(&project, &SECOND_STORY, "fora").success();
    let stdout = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    assert!(
        stdout.contains("Spec marcada como 'implemented'."),
        "{stdout}"
    );
    assert_spec(&project, "implemented");

    let project = ready_story();
    cancel(&project, &SECOND_STORY, "fora").success();
    assert_spec(&project, "planned");
    let last = accepted(&project, "STO-01");
    assert!(
        last.contains("SPEC-001 marcada como 'implemented'."),
        "{last}"
    );
    assert_spec(&project, "implemented");
}

#[test]
fn cb12_accepted_story_is_not_recorded_again() {
    let project = ready_story();
    decide(&project, "STO-01", "accepted");
    let before = snapshot(&project);
    let expected = format!("{DECIDED} (chat); nada foi gravado.\n{NEXT}");
    assert_eq!(repeated(&project), expected);
    assert_eq!(snapshot(&project), before);
}

#[test]
fn cb22_repeated_accept_completes_the_mark() {
    let project = ready_story();
    set_statuses(&project, &SECOND_STORY, "done");
    decide(&project, "STO-01", "accepted");
    decide(&project, "STO-02", "accepted");
    let files = || ["STO-01", "STO-02"].map(|id| story_file(&project, id));
    let before = files();
    let expected = format!(
        "{DECIDED} (chat); faltava só marcar a spec.\nSPEC-001 marcada como 'implemented'.\n{NEXT}"
    );
    assert_eq!(repeated(&project), expected);
    assert_eq!(files(), before);
    assert_spec(&project, "implemented");
    let marked = snapshot(&project);
    let expected = format!("{DECIDED} (chat); nada foi gravado.\n{NEXT}");
    assert_eq!(repeated(&project), expected);
    assert_eq!(snapshot(&project), marked);
}

#[cfg(unix)]
#[test]
fn cb22_failed_mark_keeps_the_accept() {
    let project = ready_story();
    set_statuses(&project, &SECOND_STORY, "done");
    decide(&project, "STO-02", "accepted");
    set_mode(&project, SPEC, 0o444);
    let (code, stdout, stderr) = accept_story(&project, "STO-01");
    assert_eq!(code, 1, "{stdout}");
    let start = "Erro: aceite de SPEC-001/STO-01 gravado, mas a spec não foi marcada: ";
    assert!(stderr.starts_with(start), "{stderr}");
    let end = "; repita o mesmo comando para completar\n";
    assert!(stderr.ends_with(end), "{stderr}");
    set_mode(&project, SPEC, 0o644);
    repeated(&project);
    assert_spec(&project, "implemented");
    let content = story_file(&project, "STO-01");
    assert_eq!(content.matches("- result:").count(), 1, "{content}");
}

#[test]
fn rf38_repeated_accept_shows_the_recorded_origin() {
    let project = ready_story();
    decide(&project, "STO-01", "accepted");
    let content = story_file(&project, "STO-01").replace("origin: chat", "origin: painel");
    write_story(&project, "STO-01", &content);
    let stdout = repeated(&project);
    let first = format!("{DECIDED} (painel); nada foi gravado.\n");
    assert!(stdout.starts_with(&first), "{stdout}");
}

#[test]
fn cb29_decision_without_origin_is_from_the_chat() {
    let project = ready_story();
    decide(&project, "STO-01", "accepted");
    let content = story_file(&project, "STO-01").replace("    origin: chat\n", "");
    assert!(!content.contains("origin"), "{content}");
    write_story(&project, "STO-01", &content);
    let stdout = repeated(&project);
    let first = format!("{DECIDED} (chat); nada foi gravado.\n");
    assert!(stdout.starts_with(&first), "{stdout}");
}
