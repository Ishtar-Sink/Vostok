//! Recusa que reabre a tarefa concluída e a spec numa gravação só (SPEC-110, RF-23, RF-24, RN-11).
#![cfg(feature = "painel")]

mod aval;
mod common;
mod oracle_fixture;

use std::fs;

use aval::{git_init, snapshot};
use common::detail_fixture::{task_file, write_file};
use common::painel_http::{body_text, page_token, post, start, trusted};
use common::Project;
use oracle_fixture::*;

const KINDS: &str = "[automática, print]";
const QUICK: &str = "QT-001";
const QUICK_DIR: &str = "vostok/work/tasks/QT-001";
const SPEC_FILE: &str = "vostok/work/specs/refined/SPEC-001-x.md";
const STALE: &str = "0000000000000000";
const REFUSE: [&str; 8] = [
    "task",
    "evidence",
    SPEC,
    TASK,
    "--rejected",
    "EV-01",
    "--motivo",
    "cor",
];

/// A TASK-01 concluída, com as evidências aprovadas pela máquina sob o aval da spec.
fn finished(evidences: &str, spec_status: &str) -> Project {
    let project = under_aval(KINDS, COORDINATOR, evidences);
    ahead(&project, 0);
    set_status(&project, TASK, "done");
    set_spec(&project, spec_status);
    project
}

fn set_spec(project: &Project, status: &str) {
    let wanted = format!("status: {status}");
    replace_in(project, SPEC_FILE, "status: planned", &wanted);
}

fn read(project: &Project, path: &str) -> String {
    fs::read_to_string(project.root().join(path)).unwrap()
}

fn spec_text(project: &Project) -> String {
    read(project, SPEC_FILE)
}

/// Copia a TASK-01, com as evidências e as conferências, para a avulsa.
fn clone_to_quick(project: &Project) {
    let from = project.root().join(folder(TASK));
    for sub in ["", "evidencias/"] {
        for entry in fs::read_dir(from.join(sub)).unwrap().flatten() {
            if entry.path().is_file() {
                let name = entry.file_name().into_string().unwrap();
                let text = fs::read_to_string(entry.path()).unwrap();
                let text =
                    text.replace("id: TASK-01\nspec: SPEC-001\n", "id: QT-001\nkind: quick\n");
                write_file(project, &format!("{QUICK_DIR}/{sub}{name}"), &text);
            }
        }
    }
}

/// POST confiável de conferência no painel; devolve o status HTTP e o corpo.
fn send(project: &Project, task: &str, action: &str, sha256: Option<&str>) -> (i32, String) {
    let panel = start(project.root());
    let headers = trusted(panel.address, "127.0.0.1", &page_token(panel.address));
    let sha256 = sha256.map_or(String::new(), |hash| format!(",\"sha256\":\"{hash}\""));
    let body = format!("{{\"texto\":\"cor errada\"{sha256}}}");
    let route = format!("/api/tarefas/{task}/evidencias/EV-01/{action}");
    let reply = post(panel.address, &route, &headers, &body);
    let code = reply.status().split_whitespace().nth(1).unwrap();
    let text = body_text(&reply);
    println!("POST {route} {body}\n{code} {}", masked(&text));
    (code.parse().unwrap(), text)
}

/// Cena | status | spec | pedido | código | status depois | spec depois | `conferencias.md` mudou.
/// `vista`: já aceita pelo usuário. `mista`: EV-01 na lista e EV-02 já aceita. `trocada` e `sem
/// arquivo`: o print mudou depois da aprovação. Código 1, ou 409 no painel, não grava nada.
const TABLE: &str = "\
listada     | done            | planned     | aceitar             | 0   | done        | planned     | sim
listada     | done            | implemented | aceitar             | 0   | done        | implemented | sim
listada     | done            | planned     | recusar             | 0   | in_progress | planned     | sim
listada     | done            | implemented | recusar             | 0   | in_progress | planned     | sim
avulsa      | done            | implemented | aceitar             | 0   | done        | implemented | sim
avulsa      | done            | implemented | recusar             | 0   | in_progress | implemented | sim
listada     | done            | planned     | retirar             | 1   | done        | planned     | não
listada     | done            | planned     | gerar               | 1   | done        | planned     | não
listada     | done            | planned     | autônoma            | 1   | done        | planned     | não
vista       | done            | planned     | aceitar             | 1   | done        | planned     | não
vista       | done            | planned     | recusar             | 1   | done        | planned     | não
vista       | done            | planned     | retirar             | 1   | done        | planned     | não
vista       | done            | planned     | api aceitar         | 409 | done        | planned     | não
vista       | done            | planned     | api recusar         | 409 | done        | planned     | não
texto       | done            | planned     | aceitar             | 1   | done        | planned     | não
texto       | done            | planned     | recusar             | 1   | done        | planned     | não
texto       | done            | planned     | api aceitar         | 409 | done        | planned     | não
texto       | done            | planned     | api recusar         | 409 | done        | planned     | não
mista       | done            | planned     | aceitar as duas     | 1   | done        | planned     | não
listada     | done            | planned     | api aceitar antiga  | 409 | done        | planned     | não
listada     | done            | planned     | api recusar antiga  | 409 | done        | planned     | não
trocada     | done            | planned     | aceitar             | 0   | done        | planned     | sim
trocada     | done            | planned     | recusar             | 0   | in_progress | planned     | sim
sem arquivo | done            | planned     | aceitar             | 1   | done        | planned     | não
sem arquivo | done            | planned     | recusar             | 1   | done        | planned     | não
listada     | in_progress     | planned     | aceitar             | 0   | in_progress | planned     | sim
listada     | in_progress     | planned     | recusar             | 0   | in_progress | planned     | sim
listada     | awaiting_review | planned     | aceitar             | 0   | executed    | planned     | sim
listada     | awaiting_review | planned     | recusar             | 0   | in_progress | planned     | sim
listada     | executed        | implemented | aceitar             | 0   | executed    | implemented | sim
listada     | executed        | implemented | recusar             | 0   | in_progress | implemented | sim
listada     | executed        | planned     | retirar             | 0   | awaiting_review | planned | sim
listada     | validating      | planned     | aceitar             | 0   | validating  | planned     | sim
listada     | validating      | planned     | recusar             | 0   | in_progress | planned     | sim
vista       | executed        | planned     | aceitar             | 0   | executed    | planned     | sim
vista       | executed        | planned     | recusar             | 0   | in_progress | planned     | sim
vista       | validating      | planned     | retirar             | 0   | validating  | planned     | sim";

/// Status em que nenhuma decisão vale.
const CLOSED: [&str; 5] = ["blocked", "queued", "pending", "approved", "cancelled"];

fn scene(kind: &str) -> Project {
    let second = print("outra", Some(GOOD_SCREEN));
    let evidences = match kind {
        "texto" => text(),
        "mista" => format!("{}{second}", approved_print()),
        _ => approved_print(),
    };
    let project = under_aval(KINDS, COORDINATOR, &evidences);
    ahead(&project, 0);
    match kind {
        "vista" => accept(&project, "EV-01"),
        "mista" => accept(&project, "EV-02"),
        "trocada" => put_evidence(&project, TASK, "tela.png", "PNG9"),
        "sem arquivo" => {
            let image = format!("{}/evidencias/tela.png", folder(TASK));
            fs::remove_file(project.root().join(image)).unwrap();
        }
        "avulsa" => clone_to_quick(&project),
        _ => {}
    }
    project
}

/// Faz o pedido da linha e devolve o código de saída ou o status HTTP.
fn decide(project: &Project, task: &str, request: &str) -> i32 {
    if let Some(call) = request.strip_prefix("api ") {
        let (action, stale) = call.split_once(' ').unwrap_or((call, ""));
        let sha256 = (!stale.is_empty()).then_some(STALE);
        return send(project, &task.replace(' ', "/"), action, sha256).0;
    }
    let options = match request {
        "aceitar" => "--reviewed EV-01",
        "aceitar as duas" => "--reviewed EV-01 --reviewed EV-02",
        "recusar" => "--rejected EV-01 --motivo cor",
        "retirar" => "--undo EV-01 --motivo cor",
        "autônoma" => "--reviewed EV-01 --origem autonoma",
        "gerar" => "",
        other => panic!("pedido desconhecido: {other}"),
    };
    let line = format!("task evidence {task} {options}");
    let args: Vec<&str> = line.split_whitespace().collect();
    let output = project.vostok().args(&args).output().unwrap();
    output.status.code().unwrap()
}

/// O texto de cada `conferencias.md`.
fn reviews(project: &Project) -> Vec<Vec<u8>> {
    let mut files = snapshot(project);
    files.retain(|path, _| path.ends_with("conferencias.md"));
    files.into_values().collect()
}

#[track_caller]
fn check(line: &str) {
    let cells: Vec<&str> = line.split('|').map(str::trim).collect();
    let [kind, status, spec, request, code, status_after, spec_after, recorded] = cells[..] else {
        panic!("linha fora do formato: {line}");
    };
    let project = scene(kind);
    // sem o aval, o aceite não pede a versão; com ele, a autônoma chega à regra desta tabela
    if request != "autônoma" {
        revoke(&project);
    }
    let (task, dir) = match kind {
        "avulsa" => (QUICK, QUICK_DIR.to_string()),
        _ => ("SPEC-001 TASK-01", folder(TASK)),
    };
    let state = format!("{dir}/estado.yml");
    let wanted = format!("\nstatus: {status}\n");
    let current = format!("\n{}\n", line_of(&read(&project, &state), "status: "));
    replace_in(&project, &state, &current, &wanted);
    set_spec(&project, spec);
    let (before, reviews_before) = (snapshot(&project), reviews(&project));
    assert_eq!(decide(&project, task, request).to_string(), code, "{line}");
    let status_line = line_of(&read(&project, &state), "status: ");
    assert_eq!(status_line, format!("status: {status_after}"), "{line}");
    let spec_line = line_of(&read(&project, SPEC_FILE), "status: ");
    assert_eq!(spec_line, format!("status: {spec_after}"), "{line}");
    assert_eq!(
        reviews(&project) != reviews_before,
        recorded == "sim",
        "{line}"
    );
    if recorded == "não" {
        assert_eq!(snapshot(&project), before, "{line}");
    }
    println!("{line}");
}

#[test]
fn every_decision_has_the_written_result() {
    TABLE.lines().for_each(check);
    for status in CLOSED {
        for request in ["aceitar", "recusar", "retirar"] {
            check(&format!(
                "listada | {status} | planned | {request} | 1 | {status} | planned | não"
            ));
        }
    }
}

#[test]
fn ct22_refusal_by_the_api_reopens_task_and_spec() {
    let project = finished(&approved_print(), "implemented");
    let path = format!("{}/estado.yml", folder(TASK));
    for (from, to) in [
        ("tests_result: null", "tests_result: passed"),
        ("regression_result: null", "regression_result: passed"),
        ("attempts: 0", "attempts: 2\noracle_counted: [EV-01]"),
    ] {
        replace_in(&project, &path, from, to);
    }
    let (code, body) = send(&project, "SPEC-001/TASK-01", "recusar", None);
    assert_eq!(code, 200);
    assert_has(&body, "\"status\":\"recusada\"");
    assert_has(&body, "\"task_status\":\"in_progress\"");
    for (name, expected) in [
        ("status", "in_progress"),
        ("tests_result", "null"),
        ("regression_result", "null"),
        ("evidence_result", "failed"),
        ("attempts", "0"),
        ("oracle_counted", "[]"),
        ("rejected_evidences", "[tela.png]"),
    ] {
        assert_eq!(field(&project, TASK, name), expected, "{name}");
    }
    let last = rows(&project, TASK).pop().unwrap();
    let decision = [&last.id, &last.mark, &last.origin, &last.text];
    assert_eq!(decision, ["EV-01", "recusada", "painel", "cor errada"]);
    let record = task_file(&project, TASK, "registro.md");
    let steps: Vec<&str> = record
        .lines()
        .skip_while(|line| !line.contains("reabertura"))
        .collect();
    assert!(
        steps[0].contains("| reabertura | in_progress |"),
        "{record}"
    );
    assert!(steps[0].contains("cor errada"), "{record}");
    assert!(steps[1].contains("| conferência |"), "{record}");
    let text = spec_text(&project);
    assert_eq!(line_of(&text, "status: "), "status: planned");
    assert!(line_of(&text, "status_history: ").contains("planned"));
    assert!(line_of(&text, "updated_at: ").starts_with("updated_at: 2"));
    assert!(!project
        .harness()
        .join(".state/reabertura/SPEC-001/TASK-01")
        .exists());

    let archive = project.harness().join("work/.archive/SPEC-001/tasks");
    fs::create_dir_all(&archive).unwrap();
    fs::rename(project.root().join(folder(TASK)), archive.join(TASK)).unwrap();
    let before = snapshot(&project);
    for action in ["aceitar", "recusar"] {
        let (code, body) = send(&project, "SPEC-001/TASK-01", action, None);
        assert_eq!(code, 409);
        assert_has(&body, "a SPEC-001 está arquivada; abra uma spec de correção com create-spec; nada foi registrado");
    }
    assert_eq!(snapshot(&project), before);
}

#[test]
fn cb14_changed_image_is_refused() {
    let project = finished(&approved_print(), "implemented");
    let shown = rows(&project, TASK).pop().unwrap().hash;
    put_evidence(&project, TASK, "tela.png", "PNG9");
    let before = snapshot(&project);
    for action in ["aceitar", "recusar"] {
        let (code, body) = send(&project, "SPEC-001/TASK-01", action, Some(&shown));
        assert_eq!(code, 409, "{action}");
        assert_has(&body, "EV-01 tela.png mudou depois de aberta");
        assert_eq!(snapshot(&project), before, "{action}");
    }
}

#[test]
fn cb10_started_dependents_are_listed_and_kept() {
    let project = finished(&approved_print(), "implemented");
    let dependents = [
        ("TASK-02", "done"),
        ("TASK-03", "in_progress"),
        ("TASK-04", "approved"),
    ];
    for (id, status) in dependents {
        add_task(&project, id, true, &text());
        set_status(&project, id, status);
        let path = format!("{}/estado.yml", folder(id));
        replace_in(&project, &path, "depends_on: []", "depends_on: [TASK-01]");
    }
    let states = || dependents.map(|(id, _)| state(&project, id));
    let before = states();
    let text = expect(&project, &REFUSE, 0);
    let line = "Dependentes já começadas, sem mudança: TASK-02 (done), TASK-03 (in_progress).";
    assert_eq!(line_of(&text, "Dependentes"), line);
    assert_eq!(states(), before);
}

#[test]
fn cb15_quick_task_reopens_alone() {
    for api in [false, true] {
        let project = finished(&approved_print(), "implemented");
        clone_to_quick(&project);
        let spec = spec_text(&project);
        if api {
            let (code, body) = send(&project, "QT-001/QT-001", "recusar", None);
            assert_eq!(code, 200);
            assert_has(&body, "\"task_status\":\"in_progress\"");
        } else {
            let args = [
                "task",
                "evidence",
                QUICK,
                "--rejected",
                "EV-01",
                "--motivo",
                "cor",
            ];
            let text = expect(&project, &args, 0);
            assert_has(&text, "QT-001 reaberta: 'done' passou a 'in_progress'.");
            assert_lacks(&text, "voltou de");
        }
        let state = read(&project, &format!("{QUICK_DIR}/estado.yml"));
        assert_eq!(line_of(&state, "status: "), "status: in_progress");
        assert_eq!(
            line_of(&state, "rejected_evidences: "),
            "rejected_evidences: [tela.png]"
        );
        assert_eq!(spec_text(&project), spec);
        assert_eq!(status(&project, TASK), "done");
    }
}

#[test]
fn baseline_and_marks_survive_the_reopening() {
    let project = under_aval(KINDS, COORDINATOR, &approved_print());
    git_init(&project);
    baselined_ahead(&project);
    set_status(&project, TASK, "done");
    let dir = folder(TASK);
    replace_in(&project, &format!("{dir}/criterios.md"), "- [ ]", "- [x]");
    write_file(
        &project,
        &format!("{dir}/mudancas.json"),
        "{\"files\":[]}\n",
    );
    let kept = || {
        let mut files = snapshot(&project);
        files.retain(|path, _| {
            let path = path.to_string_lossy();
            path.contains("/evidencias/")
                || path.ends_with("criterios.md")
                || path.ends_with("mudancas.json")
        });
        files
    };
    let (before, commit) = (kept(), field(&project, TASK, "baseline_commit"));
    assert!(before
        .keys()
        .any(|path| path.to_string_lossy().contains("baseline")));
    assert!(before.len() > 3 && commit.len() == 40);
    reject(&project, "EV-01");
    assert_eq!(status(&project, TASK), "in_progress");
    assert_eq!(kept(), before);
    assert_eq!(field(&project, TASK, "baseline_commit"), commit);
}

#[test]
fn nothing_changes_when_one_file_fails() {
    let dir = folder(TASK);
    let targets = [
        SPEC_FILE.to_string(),
        format!("{dir}/estado.yml"),
        format!("{dir}/registro.md"),
        format!("{dir}/conferencias.md"),
    ];
    for target in targets {
        let project = finished(&approved_print(), "implemented");
        let blocker = project.root().join(format!("{target}.aval.tmp"));
        fs::create_dir(&blocker).unwrap();
        let before = snapshot(&project);
        let refused = expect(&project, &REFUSE, 1);
        assert_has(&refused, "nada foi gravado");
        assert_eq!(snapshot(&project), before, "{target}");
        fs::remove_dir(&blocker).unwrap();
        expect(&project, &REFUSE, 0);
        assert_eq!(status(&project, TASK), "in_progress");
        assert_eq!(line_of(&spec_text(&project), "status: "), "status: planned");
    }
}
