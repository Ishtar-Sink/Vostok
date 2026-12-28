//! Fila de conferência da leitura do painel: `GET /api/conferencia` (SPEC-117, RF-82, CT-58).
#![cfg(feature = "painel")]

use std::fs;
use std::path::Path;

use serde_json::{json, Value};
use tempfile::TempDir;
use vostok::harness::Harness;
use vostok::painel::read::route;
use vostok::painel::Painel;
use vostok::support::sha256_hex;

const TASKS_CONFIG: &str = "status:\n  pending: pending\n  approved: approved\n  in_progress: in_progress\n  validating: validating\n  blocked: blocked\n  done: done\n  executed: executed\n  queued: queued\n  awaiting_review: awaiting_review\n  cancelled: cancelled\nexecution_section: Execução\nevidence_subsection: Evidências\nrecord_section: Registro de execução\nevidence_from_verify: \"automática, da verificação\"\nevidence_review_kinds: [automática, print, diff]\n";
const REGISTRO_HEAD: &str = "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n";
const FIRST_TASK: &str = "- `pronta.txt` (automática): `cat pronta.txt`\n- `log.txt` (automática): `cat log.txt`\n  - Título: O log mostra o resultado\n  - Mostra: o resultado do comando.\n  - Trecho: a linha `ok`.\n  - Falha: se aparecer `erro`, então quebrou.\n- `tela.png` (print): tela\n- `falta.txt` (automática): `cat falta.txt`\n";

fn write(project: &Path, relative: &str, content: &str) {
    let path = project.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn hash8(text: &str) -> String {
    sha256_hex(text.as_bytes())[..8].to_string()
}

fn spec(p: &Path, relative: &str, id: &str, title: &str) {
    write(
        p,
        relative,
        &format!(
            "---\nid: {id}\ntitle: \"{title}\"\ntype: feature\nstatus: planned\n---\n\n# {title}\n"
        ),
    );
}

/// Tarefa `id` em `base` com o `status`, o texto de "Evidências", os arquivos de `evidencias/` e as linhas do registro.
fn task(
    p: &Path,
    base: &str,
    id: &str,
    status: &str,
    items: &str,
    files: &[(&str, &str)],
    rows: &str,
) {
    let dir = format!("{base}/{id}");
    write(
        p,
        &format!("{dir}/estado.yml"),
        &format!("id: {id}\ntitle: \"Tarefa {id}\"\nstatus: {status}\nwave: 1\n"),
    );
    write(
        p,
        &format!("{dir}/verificacao.md"),
        &format!("### Evidências\n\n{items}"),
    );
    write(
        p,
        &format!("{dir}/registro.md"),
        &format!("{REGISTRO_HEAD}{rows}"),
    );
    for (name, content) in files {
        write(p, &format!("{dir}/evidencias/{name}"), content);
    }
}

fn painel_of(dir: &TempDir) -> Painel {
    Painel::new(&Harness {
        root: dir.path().join("vostok"),
    })
    .unwrap()
}

fn base_project() -> TempDir {
    let dir = TempDir::new().unwrap();
    let p = dir.path();
    write(
        p,
        "vostok/config/main.yml",
        "paths:\n  specs: ./work/specs\n  plans: ./work/plans\n  tasks: ./work/tasks\n  archive: ./work/.archive\n",
    );
    write(
        p,
        "vostok/config/specs.yml",
        "draft_dir: draft\nrefined_dir: refined\n",
    );
    write(p, "vostok/config/tasks.yml", TASKS_CONFIG);
    spec(
        p,
        "vostok/work/specs/refined/SPEC-001-primeira.md",
        "SPEC-001",
        "Primeira",
    );
    dir
}

/// Duas specs abertas e uma arquivada. A fila tem três tarefas: SPEC-001/TASK-01 (`pronta.txt` conferida, `log.txt` e
/// `tela.png` a conferir, `falta.txt` não gerada), SPEC-002/TASK-01 (diff e vídeo) e SPEC-002/TASK-02 (um log).
/// Ficam fora: SPEC-001/TASK-02 (em execução), SPEC-001/TASK-03 (sem evidência gerada) e a SPEC-000 arquivada.
fn project() -> (TempDir, Painel) {
    let dir = base_project();
    let p = dir.path();
    spec(
        p,
        "vostok/work/specs/refined/SPEC-002-segunda.md",
        "SPEC-002",
        "Segunda",
    );
    let first = "vostok/work/tasks/SPEC-001";
    let pronta = format!(
        "| 1 | 2026-11-09 | conferência | usuário | evidência pronta.txt conferida pelo usuário (sha256 {}) |\n",
        hash8("pronta")
    );
    task(
        p,
        first,
        "TASK-01",
        "awaiting_review",
        FIRST_TASK,
        &[
            ("pronta.txt", "pronta"),
            ("log.txt", "ok"),
            ("tela.png", "imagem"),
        ],
        &pronta,
    );
    task(
        p,
        first,
        "TASK-02",
        "in_progress",
        "- `y.txt` (automática): `cat y.txt`\n",
        &[("y.txt", "y")],
        "",
    );
    task(
        p,
        first,
        "TASK-03",
        "awaiting_review",
        "- `x.txt` (automática): `cat x.txt`\n",
        &[],
        "",
    );
    let second = "vostok/work/tasks/SPEC-002";
    task(
        p,
        second,
        "TASK-01",
        "awaiting_review",
        "- `mudanca.diff` (diff): `docs/a.md`\n- `fluxo.webm` (print): vídeo\n",
        &[("mudanca.diff", "diff"), ("fluxo.webm", "video")],
        "",
    );
    task(
        p,
        second,
        "TASK-02",
        "awaiting_review",
        "- `b.txt` (automática): `cat b.txt`\n",
        &[("b.txt", "b")],
        "",
    );
    spec(
        p,
        "vostok/work/.archive/SPEC-000/spec.md",
        "SPEC-000",
        "Arquivada",
    );
    task(
        p,
        "vostok/work/.archive/SPEC-000/tasks",
        "TASK-01",
        "awaiting_review",
        "- `z.txt` (automática): `cat z.txt`\n",
        &[("z.txt", "z")],
        "",
    );
    let painel = painel_of(&dir);
    (dir, painel)
}

fn get(painel: &Painel, target: &str) -> String {
    let parts: Vec<&str> = target.trim_matches('/').split('/').collect();
    let reply = route(painel, &parts, "").expect("rota existe");
    assert_eq!(reply.status, 200, "{target}");
    String::from_utf8(reply.body).unwrap()
}

fn queue(painel: &Painel) -> Value {
    serde_json::from_str(&get(painel, "/api/conferencia")).unwrap()
}

fn evidence_field<'a>(task: &'a Value, field: &str) -> Vec<&'a str> {
    task["evidences"]
        .as_array()
        .unwrap()
        .iter()
        .map(|evidence| evidence[field].as_str().unwrap())
        .collect()
}

#[test]
fn queue_traz_so_as_evidencias_a_conferir_na_ordem_das_specs() {
    let (_dir, painel) = project();
    let value = queue(&painel);
    assert_eq!(value["total"], 5);
    let tasks = value["tasks"].as_array().unwrap();
    let ids: Vec<(&str, &str)> = tasks
        .iter()
        .map(|task| {
            (
                task["spec"].as_str().unwrap(),
                task["task"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        ids,
        [
            ("SPEC-001", "TASK-01"),
            ("SPEC-002", "TASK-01"),
            ("SPEC-002", "TASK-02")
        ]
    );
    let first = &tasks[0];
    assert_eq!(first["spec_title"], "Primeira");
    assert_eq!(first["task_title"], "Tarefa TASK-01");
    assert_eq!(evidence_field(first, "id"), ["EV-02", "EV-03"]);
    assert_eq!(
        evidence_field(first, "title"),
        ["O log mostra o resultado", "tela.png"]
    );
    assert_eq!(
        evidence_field(first, "hash"),
        [hash8("ok"), hash8("imagem")]
    );
}

#[test]
fn queue_notes_trazem_os_subitens_da_evidencia() {
    let (_dir, painel) = project();
    let value = queue(&painel);
    let evidences = &value["tasks"][0]["evidences"];
    assert_eq!(
        evidences[0]["notes"],
        json!({"shows": "o resultado do comando.", "excerpt": "a linha `ok`.", "failure": "se aparecer `erro`, então quebrou."})
    );
    assert_eq!(evidences[1]["notes"], json!({}));
}

#[test]
fn queue_tipo_pela_extensao_e_pelo_tipo_da_evidencia() {
    let (_dir, painel) = project();
    let value = queue(&painel);
    let tasks = &value["tasks"];
    assert_eq!(evidence_field(&tasks[0], "type"), ["log", "print"]);
    assert_eq!(evidence_field(&tasks[1], "type"), ["diff", "video"]);
    assert_eq!(evidence_field(&tasks[2], "type"), ["log"]);
}

#[test]
fn queue_so_das_specs_abertas_e_das_tarefas_aguardando_conferencia() {
    let (_dir, painel) = project();
    assert!(!get(&painel, "/api/conferencia").contains("SPEC-000"));
    let value = queue(&painel);
    for task in value["tasks"].as_array().unwrap() {
        let pair = (
            task["spec"].as_str().unwrap(),
            task["task"].as_str().unwrap(),
        );
        assert_ne!(pair, ("SPEC-001", "TASK-02"));
        assert_ne!(pair, ("SPEC-001", "TASK-03"));
    }
}

#[test]
fn queue_vazia_traz_total_zero() {
    let dir = base_project();
    task(
        dir.path(),
        "vostok/work/tasks/SPEC-001",
        "TASK-01",
        "pending",
        "",
        &[],
        "",
    );
    let painel = painel_of(&dir);
    assert_eq!(
        get(&painel, "/api/conferencia"),
        r#"{"total":0,"tasks":[]}"#
    );
    let bare = TempDir::new().unwrap();
    write(bare.path(), "vostok/config/main.yml", "paths:\n  specs: ./work/specs\n  plans: ./work/plans\n  tasks: ./work/tasks\n  archive: ./work/.archive\n");
    assert_eq!(
        get(&painel_of(&bare), "/api/conferencia"),
        r#"{"total":0,"tasks":[]}"#
    );
}

/// A concluída não é julgada de novo: a conferência da máquina segue visível depois de arquivada.
#[test]
fn archived_marked_task_keeps_its_reviews() {
    let (dir, painel) = project();
    let folder = "vostok/work/.archive/SPEC-000/tasks/TASK-01";
    write(
        dir.path(),
        &format!("{folder}/estado.yml"),
        "id: TASK-01\ntitle: \"Arquivada\"\nstatus: done\nwave: 1\noracle: 1\n",
    );
    let hash = sha256_hex(b"z");
    write(
        dir.path(),
        &format!("{folder}/conferencias.md"),
        &format!("| ID | Arquivo | Estado | sha256 | Data | Origem | Texto | Marcas |\n|---|---|---|---|---|---|---|---|\n| EV-01 | z.txt | conferida | {hash} | 2026-12-28T10:00:00Z | oraculo | aprovada pela máquina |  |\n"),
    );
    let task: Value = serde_json::from_str(&get(&painel, "/api/tarefas/SPEC-000/TASK-01")).unwrap();
    let review = &task["reviews"][0];
    assert_eq!(review["name"], "z.txt", "{task}");
    assert_eq!(review["status"], "conferida");
    assert_eq!(review["origin"], "oraculo");
}
