//! Envio do anexo pelo painel: proteções, memória, envio aberto e corpo cortado (SPEC-135, RNF-02 a
//! RNF-04).
#![cfg(all(feature = "painel", painel_bundle))]

mod common;

use std::io::Write;
use std::net::{Shutdown, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::cancel_fixture::snapshot;
use common::manual_fixture::{decide, inside, running, state, SCRIPT};
use common::painel_http::{answered, open_upload, post, post_file, read_answer, route, CasePanel};
use common::Project;
use serde_json::json;

const SIZE: usize = 4096;
const UPLOAD: &str = "anexos?nome=foto.png&etapa=depois";
const PROGRESS: &str = r#"{"marcas":{"1":"ok"},"notas":{}}"#;

fn project() -> Project {
    running("[manual]", &[SCRIPT])
}

/// Temporários de envio na pasta do caso.
fn incoming(p: &Project) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(inside(p, "protecao.png", "")) else {
        return Vec::new();
    };
    let paths = entries.map(|entry| entry.unwrap().path());
    paths
        .filter(|path| path.to_string_lossy().ends_with(".tmp"))
        .collect()
}

/// Envio com metade do corpo escrita e já no disco do painel.
fn half_sent(p: &Project, panel: &CasePanel) -> TcpStream {
    let target = route(UPLOAD);
    let mut stream = open_upload(panel.painel.address, &target, &panel.headers, Some(SIZE));
    stream.write_all(&[7; SIZE / 2]).unwrap();
    let limit = Instant::now() + Duration::from_secs(5);
    while incoming(p).is_empty() {
        assert!(Instant::now() < limit, "o envio não chegou ao disco");
        std::thread::yield_now();
    }
    stream
}

#[test]
fn rnf02_post_without_each_header_is_403() {
    let p = project();
    let panel = CasePanel::open(&p);
    let without = |name: &str| {
        let mut headers = panel.headers.clone();
        headers.retain(|(key, _)| key != name);
        headers
    };
    let with = |name: &str, value: &str| {
        let mut headers = without(name);
        headers.push((name.to_string(), value.to_string()));
        headers
    };
    let cases = [
        without("Host"),
        without("Origin"),
        without("X-Vostok-Token"),
        with("X-Vostok-Token", &"0".repeat(64)),
        with("Origin", "http://exemplo.com"),
    ];
    let before = snapshot(&p);
    for action in [UPLOAD, "anexos/remover", "andamento", "bloquear"] {
        for headers in &cases {
            let raw = post(panel.painel.address, &route(action), headers, PROGRESS);
            answered(403, "token ou origem recusados", &raw);
        }
    }
    assert!(snapshot(&p) == before, "pedido recusado mudou arquivos");
}

#[cfg(target_os = "linux")]
fn status_kb(pid: u32, field: &str) -> u64 {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap();
    status
        .lines()
        .find_map(|line| line.strip_prefix(field))
        .and_then(|value| value.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap_or_else(|| panic!("{field} no status do painel"))
}

#[test]
#[cfg(target_os = "linux")]
fn rnf03_upload_at_the_limit_does_not_raise_the_memory() {
    const LIMIT_MB: usize = 16;
    let p = project();
    let limit = LIMIT_MB.to_string();
    common::detail_fixture::set_config(&p, "evidence_attachment_max_mb", &limit);
    let panel = CasePanel::open(&p);
    panel.sent(UPLOAD.split_once('?').unwrap().1, b"aquecer");
    let before = status_kb(panel.painel.child.id(), "VmHWM:");
    let body = vec![7; LIMIT_MB * 1_048_576];
    panel.sent("nome=video.mp4&etapa=depois", &body);
    let raised = status_kb(panel.painel.child.id(), "VmHWM:") - before;
    assert!(raised <= 8 * 1024, "a memória subiu {raised} kB");
}

/// O servidor HTTP reserva de uma vez tudo o que ficou sem ler: um arquivo maior que a memória, mesmo
/// recusado, derrubaria o painel.
#[test]
#[cfg(target_os = "linux")]
fn rnf03_refused_upload_does_not_reserve_its_size() {
    const SENT_MB: usize = 256;
    let p = project();
    common::detail_fixture::set_config(&p, "evidence_attachment_max_mb", "1");
    let panel = CasePanel::open(&p);
    panel.sent(UPLOAD.split_once('?').unwrap().1, b"aquecer");
    let before = status_kb(panel.painel.child.id(), "VmPeak:");
    let body = vec![7; SENT_MB * 1_048_576];
    let address = panel.painel.address;
    for query in ["nome=video.mp4&etapa=depois", "nome=video.mp4&etapa=outra"] {
        let target = route(&format!("anexos?{query}"));
        let refused = post_file(address, &target, &panel.headers, &body);
        assert!(refused.status().contains(" 4"), "{}", refused.status());
    }
    let raised = status_kb(panel.painel.child.id(), "VmPeak:") - before;
    assert!(raised <= 160 * 1024, "a reserva subiu {raised} kB");
}

#[test]
fn rnf03_open_upload_does_not_hold_the_other_writes() {
    let p = project();
    let panel = CasePanel::open(&p);
    let mut stream = half_sent(&p, &panel);
    panel.posted("andamento", PROGRESS);
    stream.write_all(&[7; SIZE / 2]).unwrap();
    answered(200, "", &read_answer(stream));
    let now = panel.state();
    assert_eq!(now["marcas"], json!({"1": "ok"}));
    assert_eq!(now["anexos"][0]["arquivo"], "01-foto.png");
}

#[test]
fn rf07_decision_during_the_upload_refuses_it() {
    let p = project();
    let panel = CasePanel::open(&p);
    let mut stream = half_sent(&p, &panel);
    decide(&p, &["--reviewed", "EV-02", "--marcas", "1:ok,B1:ok"]);
    stream.write_all(&[7; SIZE / 2]).unwrap();
    answered(409, "já tem resultado", &read_answer(stream));
    assert_eq!(panel.state()["anexos"], json!([]));
    assert_eq!(incoming(&p), Vec::<PathBuf>::new());
    assert!(!inside(&p, "protecao.png", "depois/01-foto.png").exists());
    assert_eq!(state(&p, "EV-02"), "conferida");
}

#[test]
fn rnf04_cut_upload_is_not_listed() {
    let p = project();
    let panel = CasePanel::open(&p);
    let before = snapshot(&p);
    let target = route(UPLOAD);
    let mut stream = open_upload(panel.painel.address, &target, &panel.headers, Some(SIZE));
    stream.write_all(&[7; SIZE / 2]).unwrap();
    stream.shutdown(Shutdown::Write).unwrap();
    answered(400, "não foi recebido por inteiro", &read_answer(stream));
    assert!(snapshot(&p) == before, "o envio cortado mudou arquivos");
    assert_eq!(panel.state()["anexos"], json!([]));
}

#[test]
fn rnf04_upload_without_the_length_is_411() {
    let p = project();
    let panel = CasePanel::open(&p);
    let before = snapshot(&p);
    let stream = open_upload(panel.painel.address, &route(UPLOAD), &panel.headers, None);
    let text = "envie o tamanho do arquivo (Content-Length)";
    answered(411, text, &read_answer(stream));
    assert!(snapshot(&p) == before, "o envio sem tamanho mudou arquivos");
}
