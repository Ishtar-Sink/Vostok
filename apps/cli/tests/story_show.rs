//! O detalhe de uma história: provas de cada critério, prints por olhar e versão (SPEC-115, RF-12,
//! CT-09, CB-10, CB-16 e CB-21).

mod common;

use common::cancel_fixture::set_state;
use common::detail_fixture::{run, write_file};
use common::manual_fixture::{broken, case, PLAIN};
use common::story_fixture::{
    created_with_stories, created_without_stories, decide, evidence_file, evidences, reviews,
    story_file, write_story,
};
use common::Project;
use serde_json::{json, Value};
use vostok::commands::review_hash::case_hash;

const TASKS: &str = "vostok/work/tasks/SPEC-001";
const LOG: &str =
    "- `saida.txt` (automática): `echo ok`\n  - Título: Saída\n  - Cobre: RF-01, CT-01";
const PRINT: &str = "- `tela.png` (print): `true`\n  - Título: Tela\n  - Cobre: CT-01";

/// A STO-01 com as duas tarefas concluídas, um log aceito e um print que só a máquina aprovou.
fn ready() -> Project {
    let project = created_with_stories();
    evidences(&project, "TASK-01", LOG);
    evidence_file(&project, "TASK-01", "saida.txt", "ok\n");
    let accepted = ("EV-01", "saida.txt", "conferida", "chat", "ok\n");
    reviews(&project, "TASK-01", &[accepted]);
    evidences(&project, "TASK-02", PRINT);
    evidence_file(&project, "TASK-02", "tela.png", "img");
    review_print(&project, "oraculo");
    set_state(&project, "TASK-01", "status", "done");
    set_state(&project, "TASK-02", "status", "done");
    project
}

fn review_print(project: &Project, origin: &str) {
    let row = ("EV-01", "tela.png", "conferida", origin, "img");
    reviews(project, "TASK-02", &[row]);
}

fn show(project: &Project, id: &str) -> String {
    let (ok, stdout, stderr) = run(project, &["story", "show", "SPEC-001", id]);
    assert!(ok, "{stdout}{stderr}");
    stdout
}

fn show_json(project: &Project) -> Value {
    let args = ["story", "show", "SPEC-001", "STO-01", "--json"];
    let (ok, stdout, stderr) = run(project, &args);
    assert!(ok, "{stdout}{stderr}");
    serde_json::from_str(&stdout).unwrap()
}

fn version(text: &str) -> &str {
    let line = text.lines().find_map(|line| line.strip_prefix("Versão: "));
    line.unwrap_or_else(|| panic!("sem versão: {text}"))
}

#[track_caller]
fn has_line(text: &str, line: &str) {
    assert!(text.lines().any(|found| found == line), "{line}\n{text}");
}

#[track_caller]
fn refuses(project: &Project, args: &[&str], problem: &str) {
    let (ok, stdout, stderr) = run(project, args);
    assert!(!ok, "aceito: {stdout}");
    assert!(stderr.contains(problem), "{stderr}");
}

#[test]
fn rf12_show_text_of_a_ready_story() {
    let text = show(&ready(), "STO-01");
    let version = version(&text).to_string();
    assert_eq!(version.len(), 12, "{version}");
    assert!(version.chars().all(|c| c.is_ascii_hexdigit()), "{version}");
    assert_eq!(
        text.replace(&version, "<versão>"),
        "SPEC-001/STO-01: Exportar\n\
         Estado: pronta para o aceite\n\
         Valor: Baixa\n\
         Critério 1: Dado um dado, quando uma ação, então um resultado\n\
         \x20 CT-01: TASK-01 EV-01 (log, aceita); TASK-02 EV-01 (print, aprovado pela máquina, ainda não olhado)\n\
         Tarefas: 2 de 2 fechadas\n\
         Para olhar depois: 1 print\n\
         Versão: <versão>\n\
         Próximo: o usuário aceita ou recusa a história\n"
    );
}

#[test]
fn rf12_each_situation_is_named() {
    let project = ready();
    let items = "- `falta.txt` (automática): `true`\n  - Cobre: CT-01\n\
                 - `nova.png` (print): `true`\n  - Cobre: CT-01\n\
                 - `testes.txt` (automática): `true`\n  - Testes: `caso_um`\n  - Cobre: CT-01\n\
                 - `ruim.png` (print): `true`\n  - Cobre: CT-01";
    evidences(&project, "TASK-01", items);
    evidence_file(&project, "TASK-01", "nova.png", "nova");
    evidence_file(&project, "TASK-01", "ruim.png", "ruim");
    let log = "$ x\n# código de saída: 0\n\ntest caso_um ... ok\n";
    evidence_file(&project, "TASK-01", "testes.txt", log);
    let refused = ("EV-04", "ruim.png", "recusada", "chat", "ruim");
    reviews(&project, "TASK-01", &[refused]);
    set_state(&project, "TASK-01", "status", "in_progress");
    set_state(&project, "TASK-02", "status", "cancelled");
    let line = |tests: &str| {
        format!("  CT-01: TASK-01 EV-01 (log, não gerada); TASK-01 EV-02 (print, por conferir); TASK-01 EV-03 (testes, {tests}); TASK-01 EV-04 (print, recusado)")
    };
    has_line(&show(&project, "STO-01"), &line("gerada"));
    let failed = log.replace("... ok", "... FAILED");
    evidence_file(&project, "TASK-01", "testes.txt", &failed);
    let text = show(&project, "STO-01");
    has_line(&text, &line("reprovada"));
    has_line(
        &text,
        "Tarefas: 1 de 2 fechadas; abertas: TASK-01 (in_progress)",
    );
    has_line(&text, "Próximo: concluir as tarefas abertas da história");
}

#[test]
fn rf12_manual_cases_say_what_the_user_still_owes() {
    let project = ready();
    let items = "- `aparelho.txt` (manual): testar no aparelho\n  - Cobre: CT-01\n\
                 - `outro.txt` (manual): testar em outro\n  - Cobre: CT-01";
    evidences(&project, "TASK-01", items);
    evidence_file(&project, "TASK-01", "outro.txt", "parei");
    let blocked = ("EV-02", "outro.txt", "bloqueada", "chat", "parei");
    reviews(&project, "TASK-01", &[blocked]);
    let text = show(&project, "STO-01");
    let expected = "TASK-01 EV-01 (manual, por testar); TASK-01 EV-02 (manual, bloqueada);";
    assert!(text.contains(expected), "{text}");
}

/// TASK-01 com um caso manual com roteiro e a `saida.txt`.
fn with_case() -> Project {
    let project = ready();
    let items = format!("{PLAIN}\n  - Cobre: CT-01\n{LOG}");
    evidences(&project, "TASK-01", &items);
    project
}

#[test]
fn rf12_case_accepted_without_attachment_is_accepted() {
    let project = with_case();
    let row = ("EV-01", "tela.png", "conferida", "chat", "");
    reviews(&project, "TASK-01", &[row]);
    let path = format!("{TASKS}/TASK-01/conferencias.md");
    let text = std::fs::read_to_string(project.root().join(&path)).unwrap();
    let hash = case_hash(&case(&project, "tela.png")).unwrap();
    let text = text.replace(&vostok::support::sha256_hex(b""), &hash);
    write_file(&project, &path, &text);
    let text = show(&project, "STO-01");
    assert!(text.contains("TASK-01 EV-01 (manual, aceita);"), "{text}");
}

#[test]
fn rf12_unreadable_case_does_not_hide_the_others() {
    let project = with_case();
    broken(&project, "tela.png");
    let text = show(&project, "STO-01");
    let expected = "TASK-01 EV-01 (manual, por conferir); TASK-01 EV-02 (log, aceita); TASK-02";
    assert!(text.contains(expected), "{text}");
}

#[test]
fn rf12_criterion_without_evidence_names_the_tasks() {
    let text = show(&ready(), "STO-02");
    has_line(&text, "  CT-03: sem evidência; tarefas que cobrem: TASK-03");
    has_line(&text, "Próximo: detalhar e executar as tarefas da história");
}

#[test]
fn rf12_held_and_waiting_stories_point_to_the_one_before() {
    let project = created_with_stories();
    let text = show(&project, "STO-02");
    has_line(&text, "Próximo: nada a fazer: a vez é da STO-01");
    let content = story_file(&project, "STO-02").replace("depends_on: []", "depends_on: [STO-01]");
    write_story(&project, "STO-02", &content);
    let text = show(&project, "STO-02");
    has_line(&text, "Estado: à espera de aceite");
    has_line(&text, "À espera do aceite de: STO-01");
    has_line(&text, "Próximo: vostok story show SPEC-001 STO-01");
}

#[test]
fn rf12_rejected_story_shows_the_reason() {
    let project = ready();
    decide(&project, "STO-01", "rejected");
    set_state(&project, "TASK-02", "status", "in_progress");
    let text = show(&project, "STO-01");
    has_line(&text, "Estado: em correção");
    has_line(&text, "Motivo da recusa: ok");
    has_line(&text, "Próximo: corrigir as tarefas abertas da história");
}

#[test]
fn rf12_version_follows_what_was_shown() {
    let project = ready();
    let first = version(&show(&project, "STO-01")).to_string();
    assert_eq!(version(&show(&project, "STO-01")), first);

    decide(&project, "STO-01", "accepted");
    let accepted = show(&project, "STO-01");
    assert_eq!(version(&accepted), first);
    has_line(&accepted, "Aceita em: 2027-01-10T12:00:00Z (chat)");

    let mut seen = vec![first];
    let mut assert_new = |change: &str| {
        let found = version(&show(&project, "STO-01")).to_string();
        assert!(!seen.contains(&found), "{change} não mudou a versão");
        seen.push(found);
    };
    let story = story_file(&project, "STO-01");
    write_story(
        &project,
        "STO-01",
        &story.replace("given: \"um dado\"", "given: \"outro\""),
    );
    assert_new("critério");
    evidence_file(&project, "TASK-01", "saida.txt", "outra\n");
    assert_new("arquivo da evidência");
    review_print(&project, "chat");
    assert_new("conferência do print");
    set_state(&project, "TASK-02", "status", "in_progress");
    assert_new("status da tarefa");
}

#[test]
fn cb10_show_lists_what_was_not_delivered() {
    let project = ready();
    set_state(&project, "TASK-02", "status", "cancelled");
    set_state(&project, "TASK-02", "cancel_reason", "\"mudou o escopo\"");
    let text = show(&project, "STO-01");
    has_line(&text, "Estado: pronta para o aceite");
    has_line(&text, "Tarefas: 2 de 2 fechadas");
    has_line(
        &text,
        "Não entregue: TASK-02 (Tarefa 2): mudou o escopo; cobria RF-02, CT-02",
    );
    assert!(!text.contains("Para olhar depois"), "{text}");
}

#[test]
fn rf12_print_outside_the_criteria_is_listed() {
    let project = ready();
    let other = PRINT.replace("CT-01", "CT-02");
    evidences(&project, "TASK-02", &other);
    let text = show(&project, "STO-01");
    assert!(
        text.contains("Para olhar depois: 1 print\n  TASK-02 EV-01 Tela\n"),
        "{text}"
    );
}

#[test]
fn cb16_archived_spec_is_still_read() {
    let project = ready();
    let before = show(&project, "STO-01");
    let archive = project.root().join("vostok/work/.archive/SPEC-001");
    std::fs::create_dir_all(&archive).unwrap();
    std::fs::rename(project.root().join(TASKS), archive.join("tasks")).unwrap();
    let spec = project
        .root()
        .join("vostok/work/specs/refined/SPEC-001-exemplo.md");
    std::fs::rename(spec, archive.join("spec.md")).unwrap();
    assert_eq!(show(&project, "STO-01"), before);
    let (ok, stdout, stderr) = run(&project, &["story", "list", "SPEC-001"]);
    assert!(ok, "{stderr}");
    assert!(stdout.starts_with("SPEC-001: 2 histórias\n"), "{stdout}");
}

#[test]
fn cb21_task_without_verdict_has_no_print_count() {
    let project = ready();
    for task in ["TASK-01", "TASK-02"] {
        let path = format!("{TASKS}/{task}/estado.yml");
        let text = std::fs::read_to_string(project.root().join(&path)).unwrap();
        let kept: Vec<&str> = text
            .lines()
            .filter(|line| !line.starts_with("oracle:"))
            .collect();
        assert_eq!(kept.len() + 1, text.lines().count(), "{text}");
        write_file(&project, &path, &format!("{}\n", kept.join("\n")));
    }
    let reviews = format!("{TASKS}/TASK-02/conferencias.md");
    std::fs::remove_file(project.root().join(reviews)).unwrap();
    let text = show(&project, "STO-01");
    has_line(
        &text,
        "  CT-01: TASK-01 EV-01 (log, aceita); TASK-02 EV-01 (print, por conferir)",
    );
    assert!(!text.contains("Para olhar depois"), "{text}");
}

#[test]
fn ct09_show_json_of_a_ready_story() {
    let project = ready();
    let found = show_json(&project);
    assert_eq!(found["estado"], "ready");
    assert_eq!(found["da_vez"], false);
    let proofs = &found["criterios"][0]["testes"][0]["evidencias"];
    assert_eq!(proofs[1], json!({"tarefa": "TASK-02", "id": "EV-01"}));
    let print = json!({
        "tarefa": "TASK-02", "id": "EV-01", "arquivo": "tela.png", "titulo": "Tela",
        "tipo": "print", "cobre": ["CT-01"], "situacao": "unseen",
    });
    assert_eq!(found["evidencias"][1], print);
    let unseen = json!([{"tarefa": "TASK-02", "id": "EV-01", "titulo": "Tela"}]);
    assert_eq!(found["para_olhar"], unseen);
    assert_eq!(found["tarefas"][0]["status"], "done");
    assert_eq!(found["decisoes"], json!([]));
    assert_eq!(found["versao"], version(&show(&project, "STO-01")));
    assert_eq!(found["codigo"], 0);
    decide(&project, "STO-01", "accepted");
    let decision = json!({
        "resultado": "accepted", "data": "2027-01-10T12:00:00Z", "versao": "4be1c09a",
        "origem": "chat", "palavras": "ok", "tarefas": [],
    });
    assert_eq!(show_json(&project)["decisoes"], json!([decision]));
}

#[test]
fn rf12_unknown_story_and_spec_without_stories() {
    let args = |id| ["story", "show", "SPEC-001", id];
    let unknown = "história STO-09 não encontrada em SPEC-001; veja: vostok story list SPEC-001";
    refuses(&created_with_stories(), &args("STO-09"), unknown);
    let none = "a spec SPEC-001 não tem histórias; não há o que mostrar";
    refuses(&created_without_stories(), &args("STO-01"), none);
}
