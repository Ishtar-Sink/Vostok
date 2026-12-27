//! Uma spec em cada estado do `spec next`, do rascunho à finalização (SPEC-113).

use std::fs::{self, File};
use std::process::Command;
use std::time::Duration;

use super::detail_fixture::write_file;
use super::finalize_light::{fill_content, passes, read, set_light_limit, write_spec, write_task};
use super::next_steps::edit;
use super::Project;

pub const SPEC: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";
pub const CONTENT: &str = "vostok/work/finalize/SPEC-001/content.md";
pub const DOCUMENTS: [&str; 3] = [
    "vostok/work/finalize/SPEC-001/executivo.html",
    "vostok/work/finalize/SPEC-001/tecnico.html",
    "vostok/work/finalize/SPEC-001/evidencias.html",
];
pub const CRITERION: &str = "| CA-02 | atendido: dois | TASK-01 / saida.txt |";
const CONFIG: &str = "vostok/config/main.yml";
const NO_PENDING: &str = "| - | Nenhuma | - |";
const COVERED: &str = "| CT-01 | Cenário. | Passos. | Resultado. | RF-01, RF-02 |";
const FILLER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fill-refined.py"
);

pub fn drafted(project: &Project) {
    passes(project, &["spec", "new", "Exemplo"]);
}

/// Rascunho com a refinada criada e preenchida, ainda não marcada.
pub fn filled(project: &Project) {
    drafted(project);
    passes(project, &["spec", "refine", "SPEC-001", "improvement"]);
    write_file(project, "AGENTS.md", "");
    let file = project.root().join(SPEC);
    let status = Command::new("python3").arg(FILLER).arg(file).status();
    assert!(status.expect("rodar o fill-refined.py").success());
}

pub fn refined(project: &Project) {
    filled(project);
    passes(project, &["spec", "mark-refined", "SPEC-001"]);
}

pub fn uncover(project: &Project) {
    edit(project, SPEC, COVERED, &COVERED.replace(", RF-02", ""));
}

pub fn ask(project: &Project, rows: &str) {
    edit(project, SPEC, NO_PENDING, rows);
}

pub fn record(project: &Project) {
    passes(project, &["spec", "adjust", "record-manual", "SPEC-001"]);
}

/// Troca o valor de `review.spec`, a primeira linha `  spec:` da configuração.
pub fn set_spec_review(project: &Project, value: &str) {
    let config = read(project, CONFIG);
    let current = config.lines().find(|line| line.starts_with("  spec: "));
    let current = current.expect("review.spec em main.yml");
    edit(project, CONFIG, current, &format!("  spec: {value}"));
}

pub fn review(project: &Project) {
    let mut record = project.vostok();
    record.args(["review", "record", "spec", "SPEC-001"]);
    record.write_stdin("Nenhum achado.\n").assert().success();
}

pub fn change_ids(project: &Project) {
    let changed = "status: refined\nchanged_ids: [RF-01]";
    edit(project, SPEC, "status: refined", changed);
}

/// Spec `implemented` com uma tarefa concluída.
pub fn implemented(project: &Project) {
    write_spec(project);
    let covers = "RF-01, RF-02";
    write_task(project, "SPEC-001/TASK-01", "TASK-01", "done", covers);
}

pub fn light_content(project: &Project) {
    implemented(project);
    finalize(project, "create");
}

/// Conteúdo com síntese, ainda com as variáveis do modelo.
pub fn unfilled_content(project: &Project) {
    set_light_limit(project, "0");
    light_content(project);
}

pub fn full_content(project: &Project) {
    unfilled_content(project);
    let content = read(project, CONTENT);
    write_file(project, CONTENT, &fill_content(&content, "Texto."));
}

pub fn finalize(project: &Project, action: &str) {
    passes(project, &["finalize", action, "SPEC-001"]);
}

pub fn built(project: &Project, content: fn(&Project)) {
    content(project);
    finalize(project, "build");
}

/// Deixa um arquivo no destino em que o arquivamento gravaria os documentos.
pub fn occupy(project: &Project) {
    write_file(project, "docs/specs/SPEC-001/executivo.html", "antigo");
}

pub fn remove(project: &Project, path: &str) {
    fs::remove_file(project.root().join(path)).expect("apagar o arquivo");
}

/// Põe a data do documento `before` antes da do conteúdo, sem depender do relógio.
pub fn date_document(project: &Project, document: &str, before: Duration) {
    let content = fs::metadata(project.root().join(CONTENT)).and_then(|data| data.modified());
    let date = content.expect("data do conteúdo") - before;
    let file = File::options()
        .write(true)
        .open(project.root().join(document));
    let changed = file.and_then(|file| file.set_modified(date));
    changed.expect("mudar a data do documento");
}
