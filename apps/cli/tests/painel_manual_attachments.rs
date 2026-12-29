//! Envio e remoção de anexo de um caso manual pelo painel (SPEC-135, RF-07, CB-01 a CB-03, CB-11).
#![cfg(all(feature = "painel", painel_bundle))]

mod common;

use common::cancel_fixture::snapshot;
use common::detail_fixture::{set_config, set_status};
use common::manual_fixture::{
    attach, case, decide, has, inside, lacks, replace, running, shown, state, OLD, PLAIN, SCRIPT,
    TASK, TASK_DIR,
};
use common::painel_http::{answered, body_text, get_raw, post, post_file, route, CasePanel, Raw};
use common::Project;
use serde_json::{json, Value};
use vostok::commands::manual_progress::Origin;

const REJECT: [&str; 6] = [
    "--rejected",
    "EV-02",
    "--motivo",
    "conectou",
    "--marcas",
    "1:falhou",
];
const DECIDED: &str = "EV-02 protecao.png já tem resultado; retire-o antes de mudar o teste";

fn project() -> Project {
    running("[manual]", &[SCRIPT])
}

/// Pedido recusado sem mudar nenhum arquivo do trabalho.
#[track_caller]
fn refuses(p: &Project, status: u16, text: &str, send: impl FnOnce() -> Raw) {
    let before = snapshot(p);
    let raw = send();
    answered(status, text, &raw);
    assert!(snapshot(p) == before, "mudou arquivos: {}", body_text(&raw));
}

fn removal(stage: &str, file: &str) -> String {
    json!({"etapa": stage, "arquivo": file}).to_string()
}

fn files(reply: &Value) -> Vec<&str> {
    let items = reply["anexos"].as_array().unwrap();
    let names = items.iter().map(|item| item["arquivo"].as_str().unwrap());
    names.collect()
}

/// O único aviso da resposta.
#[track_caller]
fn notice(reply: &Value) -> &str {
    let notices = reply["avisos"].as_array().unwrap();
    assert_eq!(notices.len(), 1, "{reply}");
    notices[0].as_str().unwrap()
}

#[test]
fn rf07_upload_is_listed_and_can_be_accepted() {
    let p = project();
    let panel = CasePanel::open(&p);
    let reply = panel.sent("nome=foto%201.png&etapa=depois", b"imagem");
    assert_eq!(reply["id"], "EV-02");
    assert_eq!(reply["arquivo"], "protecao.png");
    assert_eq!(reply["avisos"], json!([]));
    let item = &reply["anexos"][0];
    assert_eq!(files(&reply), ["01-foto 1.png"]);
    assert_eq!(item["etapa"], "depois");
    assert_eq!(item["origem"], "usuario");
    assert_eq!(item["antigo"], false);
    assert_eq!(item["presente"], true);
    let path = item["caminho"].as_str().unwrap().replace(' ', "%20");
    let raw = get_raw(panel.painel.address, &format!("/arquivos/{path}"), None);
    assert_eq!(raw.body, b"imagem");
    let body = json!({"sha256": reply["sha256"], "marcas": {"1": "ok", "B1": "ok"}});
    panel.posted("aceitar", &body.to_string());
    assert_eq!(state(&p, "EV-02"), "conferida");
}

#[test]
fn rf07_upload_follows_the_given_stage() {
    let p = running("[manual]", &[SCRIPT, PLAIN]);
    let panel = CasePanel::open(&p);
    let reply = panel.sent("nome=foto.png&etapa=antes", b"um");
    assert_eq!(reply["anexos"][0]["etapa"], "antes");
    assert!(inside(&p, "protecao.png", "antes/01-foto.png").is_file());
    let invalid = "etapa inválida; use antes ou depois";
    for query in [
        "nome=a.png",
        "nome=a.png&etapa=meio",
        "nome=a.png&etapa=before",
    ] {
        refuses(&p, 400, invalid, || panel.upload(query, b"x"));
    }
    let plain = route("anexos?nome=a.png&etapa=antes").replace("EV-02", "EV-03");
    refuses(&p, 400, "não tem 'Antes:'", || {
        post_file(panel.painel.address, &plain, &panel.headers, b"x")
    });
}

#[test]
fn cb01_upload_over_the_limit_is_refused() {
    let p = project();
    set_config(&p, "evidence_attachment_max_mb", "1");
    let panel = CasePanel::open(&p);
    let body = vec![7; 1_048_577];
    refuses(&p, 400, "passa do limite de 1 MB", || {
        panel.upload("nome=video.mp4&etapa=depois", &body)
    });
}

#[test]
fn cb02_upload_of_another_type_is_refused() {
    let p = project();
    let panel = CasePanel::open(&p);
    for name in ["pagina.html", "desenho.svg"] {
        let query = format!("nome={name}&etapa=depois");
        refuses(&p, 400, "tipo de anexo não aceito", || {
            let raw = panel.upload(&query, b"x");
            has(&body_text(&raw), "png");
            raw
        });
    }
    refuses(&p, 400, "está vazio", || {
        panel.upload("nome=vazio.png&etapa=depois", b"")
    });
}

#[test]
fn cb03_same_name_gets_its_own_number() {
    let p = project();
    let panel = CasePanel::open(&p);
    panel.sent("nome=foto.png&etapa=depois", b"um");
    let reply = panel.sent("nome=foto.png&etapa=depois", b"dois");
    assert_eq!(files(&reply), ["01-foto.png", "02-foto.png"]);
    for (name, bytes) in [("01-foto.png", "um"), ("02-foto.png", "dois")] {
        let path = inside(&p, "protecao.png", &format!("depois/{name}"));
        assert_eq!(std::fs::read_to_string(path).unwrap(), bytes);
    }
}

#[test]
fn rf07_removal_deletes_only_the_given_file() {
    let p = project();
    let panel = CasePanel::open(&p);
    panel.sent("nome=um.png&etapa=depois", b"um");
    let before = panel.sent("nome=dois.png&etapa=depois", b"dois");
    let by_agent = attach(&case(&p, "protecao.png"), "log.txt", b"log", Origin::Agent);
    let reply = panel.posted("anexos/remover", &removal("depois", "01-um.png"));
    assert_eq!(files(&reply), ["02-dois.png", by_agent.file.as_str()]);
    assert_ne!(reply["sha256"], before["sha256"]);
    assert!(!inside(&p, "protecao.png", "depois/01-um.png").exists());
    assert!(inside(&p, "protecao.png", "depois/02-dois.png").is_file());
    let reply = panel.posted("anexos/remover", &removal("depois", &by_agent.file));
    assert_eq!(files(&reply), ["02-dois.png"]);

    let p = running("[manual]", &[SCRIPT, OLD]);
    let old = p.root().join(TASK_DIR).join("evidencias/foto.png");
    std::fs::write(&old, "foto").unwrap();
    let panel = CasePanel::open(&p);
    let target = route("anexos/remover").replace("EV-02", "EV-03");
    let body = removal("depois", "foto.png");
    let raw = post(panel.painel.address, &target, &panel.headers, &body);
    answered(200, "", &raw);
    assert!(!old.exists());
}

#[test]
fn rf07_removal_of_an_unknown_file_is_refused() {
    let p = project();
    let panel = CasePanel::open(&p);
    panel.sent("nome=foto.png&etapa=depois", b"um");
    for (stage, file) in [
        ("depois", "02-outra.png"),
        ("depois", "../andamento.yml"),
        ("antes", "01-foto.png"),
    ] {
        refuses(&p, 404, "não é anexo deste caso", || {
            panel.post("anexos/remover", &removal(stage, file))
        });
    }
    for body in [
        r#"{"arquivo":"01-foto.png"}"#,
        r#"{"etapa":"depois"}"#,
        r#"{"etapa":"depois","arquivo":1}"#,
        r#"{"etapa":"after","arquivo":"01-foto.png"}"#,
        "01-foto.png",
    ] {
        refuses(&p, 400, "nada foi gravado", || {
            panel.post("anexos/remover", body)
        });
    }
}

/// Caso recusado com `01-foto.png`, cujo roteiro mudou depois.
fn refused_with_a_new_script() -> (Project, CasePanel) {
    let p = project();
    let panel = CasePanel::open(&p);
    panel.sent("nome=foto.png&etapa=depois", b"um");
    decide(&p, &REJECT);
    replace(&p, "Tentar conectar", "Conectar pelo cabo");
    (p, panel)
}

#[test]
fn rf07_upload_after_a_new_script_keeps_the_old_round() {
    let (p, panel) = refused_with_a_new_script();
    let reply = panel.sent("nome=nova.png&etapa=depois", b"dois");
    has(notice(&reply), "guardado na rodada 1");
    assert_eq!(files(&reply).len(), 1);
    has(files(&reply)[0], "nova.png");
    assert!(inside(&p, "protecao.png", "rodadas/1/depois/01-foto.png").is_file());
    assert_eq!(state(&p, "EV-02"), "retirada");
    assert_eq!(reply["sha256"], panel.state()["sha256"]);
}

#[test]
fn rf07_removal_after_a_new_script_keeps_the_old_round() {
    let (p, panel) = refused_with_a_new_script();
    let reply = panel.posted("anexos/remover", &removal("depois", "01-foto.png"));
    has(notice(&reply), "guardado na rodada 1");
    assert!(files(&reply).is_empty());
    assert!(inside(&p, "protecao.png", "rodadas/1/depois/01-foto.png").is_file());
}

#[test]
fn cb11_decided_case_refuses_every_change() {
    let decisions: [&[&str]; 3] = [
        &["--reviewed", "EV-02", "--marcas", "1:ok,B1:ok"],
        &REJECT,
        &["--blocked", "EV-02", "--motivo", "sem o aparelho"],
    ];
    for decision in decisions {
        let p = project();
        let panel = CasePanel::open(&p);
        panel.sent("nome=foto.png&etapa=depois", b"um");
        decide(&p, decision);
        let remove = removal("depois", "01-foto.png");
        let progress = r#"{"marcas":{"1":"ok"},"notas":{}}"#;
        for send in [
            &(|| panel.upload("nome=nova.png&etapa=depois", b"x")) as &dyn Fn() -> Raw,
            &|| panel.post("anexos/remover", &remove),
            &|| panel.post("andamento", progress),
        ] {
            refuses(&p, 409, DECIDED, || {
                let raw = send();
                lacks(&body_text(&raw), "--undo");
                raw
            });
        }
        panel.posted("retirar", r#"{"texto":"testar de novo"}"#);
        assert!(files(&panel.posted("anexos/remover", &remove)).is_empty());
    }
}

#[test]
fn cb11_deleted_file_drops_the_result() {
    let p = project();
    let panel = CasePanel::open(&p);
    let sent = panel.sent("nome=foto.png&etapa=depois", b"um");
    let body = json!({"sha256": sent["sha256"], "marcas": {"1": "ok", "B1": "ok"}});
    panel.posted("aceitar", &body.to_string());
    lacks(&shown(&p, &[]), "Resultado: falta testar");
    std::fs::remove_file(inside(&p, "protecao.png", "depois/01-foto.png")).unwrap();
    let now = panel.state();
    assert_eq!(now["anexos"][0]["presente"], false);
    assert_ne!(now["sha256"], sent["sha256"]);
    has(&shown(&p, &[]), "Resultado: falta testar");
}

#[test]
fn rf07_closed_or_unknown_case_is_refused() {
    let p = project();
    let panel = CasePanel::open(&p);
    let bodies = [
        ("anexos?nome=a.png&etapa=depois", "x".to_string()),
        ("anexos/remover", removal("depois", "01-foto.png")),
        ("andamento", r#"{"marcas":{},"notas":{}}"#.to_string()),
    ];
    for (action, body) in &bodies {
        let send = |from: &str, to: &str| {
            let target = route(action).replace(from, to);
            post(panel.painel.address, &target, &panel.headers, body)
        };
        refuses(&p, 404, "", || send("EV-02", "EV-99"));
        refuses(&p, 404, "", || send("EV-02", "EV-x"));
        refuses(&p, 404, "", || send("TASK-01", "TASK-99"));
        let manual = "não é um caso de teste manual";
        refuses(&p, 409, manual, || send("EV-02", "EV-01"));
    }
    set_status(&p, TASK, "done");
    for (action, body) in &bodies {
        refuses(&p, 409, "status 'done'", || panel.post(action, body));
    }
}
