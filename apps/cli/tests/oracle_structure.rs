//! Print conferido pelo acompanhante `.estrutura.yml`: recusa, reaproveitamento e guarda das
//! evidências (SPEC-110, TASK-04).

mod common;

use std::fs::{self, File};
use std::path::PathBuf;
use std::time::Duration;

use common::closing::{self, checked_ahead, state, PASSING};
use common::detail_fixture::write_file;
use common::task_format::set_format;
use common::Project;

const SPEC: &str = "SPEC-001";
const TASK: &str = "TASK-01";
const FOLDER: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const EVIDENCES: &str = "vostok/work/tasks/SPEC-001/TASK-01/evidencias";
const INDEX_COMPANIONS: &str = "vostok/work/evidence-index/companions";
const RUNS: &str = "rodadas.txt";
const COMPANION: &str = "tela.estrutura.yml";
const EXPLAINED: &str = "  - Título: A tela da spec\n  - Prova: a tela aparece.\n  - Cobre: RF-01\n  - Trecho: `Spec cancelada`\n";
const STRUCTURE: &str = "  - Oráculo: estrutura\n";
const DEPENDS: &str = "  - Depende: `valor.txt`\n";
const DELIVERY: &str = "## O que foi executado\n\nUm.\n\n## Problemas encontrados\n\nNenhum.\n\n## Como interpretar as evidências\n\nLeia.\n";
const RIGHT_SCREEN: &str = "arvore: |\n  - heading \"Spec\"\ntexto: |\n  Spec cancelada\n";
const CHECK: [&str; 5] = ["task", "oracle", "check", SPEC, TASK];

/// Evidência `print` cujo comando grava a imagem e, quando há texto, o acompanhante depois dela.
fn print(companion: Option<&str>, extra: &str) -> String {
    let companion = companion.map_or(String::new(), |text| {
        format!(
            "; printf '{}' > \"$VOSTOK_EVIDENCE/{COMPANION}\"",
            text.replace('\n', "\\n")
        )
    });
    format!(
        "- `tela.png` (print): `echo x >> {RUNS}; printf 'PNG1' > \"$VOSTOK_EVIDENCE/tela.png\"{companion}`\n{EXPLAINED}{extra}"
    )
}

/// Tira da saída impressa os textos que o baseline da tarefa leria como falha.
fn masked(text: &str) -> String {
    text.replace("FAILED", "<falha>")
        .replace("Error", "<erro>")
        .replace("error", "<erro>")
}

fn output_of(mut command: assert_cmd::Command, label: &str) -> (i32, String) {
    let output = command.output().unwrap();
    let code = output.status.code().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    println!("\n$ vostok {label}\n{}código: {code}", masked(&text));
    (code, text)
}

#[track_caller]
fn expect(project: &Project, args: &[&str], code: i32) -> String {
    let mut command = project.vostok();
    command.args(args);
    let (actual, text) = output_of(command, &args.join(" "));
    assert_eq!(actual, code, "{args:?}\n{}", masked(&text));
    text
}

#[track_caller]
fn ahead(project: &Project, code: i32) -> String {
    let command = checked_ahead(project, SPEC, TASK);
    let (actual, text) = output_of(command, "task evidence SPEC-001 TASK-01 --antecipada");
    assert_eq!(actual, code, "{}", masked(&text));
    text
}

#[track_caller]
fn assert_has(text: &str, expected: &str) {
    assert!(
        text.contains(expected),
        "falta {expected:?} em:\n{}",
        masked(text)
    );
}

/// Tarefa do formato novo, marcada e em execução.
fn task_with(evidences: &str) -> Project {
    let project = closing::project("[manual]");
    closing::add(&project, TASK, PASSING);
    closing::add(&project, "TASK-02", PASSING);
    set_format(&project, "SPEC-001/TASK-01", true);
    let running = state(&project, TASK).replace("status: pending", "status: in_progress");
    write_file(
        &project,
        &format!("{FOLDER}/estado.yml"),
        &format!("{running}oracle: 1\n"),
    );
    write_file(&project, &format!("{FOLDER}/entrega.md"), DELIVERY);
    write_file(
        &project,
        &format!("{FOLDER}/verificacao.md"),
        &format!("### Baseline\n\n- `true`\n\n### Verificação\n\n{PASSING}\n\n### Evidências\n\n{evidences}"),
    );
    write_file(&project, "valor.txt", "a\n");
    project
}

fn evidence_path(project: &Project, name: &str) -> PathBuf {
    project.root().join(EVIDENCES).join(name)
}

fn verdict(project: &Project) -> serde_json::Value {
    let path = evidence_path(project, "oraculos/EV-01.json");
    let text = fs::read_to_string(&path).unwrap_or_else(|_| panic!("sem {path:?}"));
    serde_json::from_str(&text).unwrap()
}

fn runs(project: &Project) -> usize {
    fs::read_to_string(project.root().join(RUNS))
        .unwrap_or_default()
        .lines()
        .count()
}

fn leave_stale_companion(project: &Project) {
    write_file(project, &format!("{EVIDENCES}/{COMPANION}"), RIGHT_SCREEN);
}

#[test]
fn ct08_wrong_screen_is_refused() {
    let screen = "arvore: |\n  - heading \"Erro\"\ntexto: |\n  Algo deu errado\n";
    let project = task_with(&print(Some(screen), ""));
    let text = ahead(&project, 1);
    assert_has(
        &text,
        "- EV-01 tela.png: o Trecho não apareceu: `Spec cancelada`.",
    );
    assert_eq!(verdict(&project)["oraculo"], "estrutura");
    assert_eq!(verdict(&project)["resultado"], "reprovou");
}

#[test]
fn ct08_declared_structure_without_companion_is_refused() {
    let project = task_with(&print(None, STRUCTURE));
    let text = ahead(&project, 1);
    assert_has(
        &text,
        "- EV-01 tela.png: não há o acompanhante tela.estrutura.yml; o comando do print grava `arvore` e `texto` nele.",
    );
    assert_eq!(verdict(&project)["resultado"], "reprovou");
}

#[test]
fn rf08_print_without_oracle_or_companion_waits_for_the_user() {
    let project = task_with(&print(None, ""));
    leave_stale_companion(&project);
    ahead(&project, 0);
    let verdict = verdict(&project);
    assert_eq!(verdict["resultado"], "humano");
    assert_has(
        verdict["motivo"].as_str().unwrap(),
        "print sem acompanhante; a conferência é do usuário.",
    );
}

#[test]
fn rf08_matching_companion_passes() {
    let project = task_with(&print(Some(RIGHT_SCREEN), ""));
    ahead(&project, 0);
    let verdict = verdict(&project);
    assert_eq!(verdict["resultado"], "passou");
    assert_eq!(verdict["itens"][0]["texto"], "Spec cancelada");
    assert_eq!(verdict["itens"][0]["linha"], 4);
}

#[test]
fn rf08_empty_companion_is_refused() {
    let project = task_with(&print(Some("arvore: |\ntexto: |\n"), ""));
    let text = ahead(&project, 1);
    assert_has(
        &text,
        "- EV-01 tela.png: o acompanhante tela.estrutura.yml está vazio.",
    );
}

#[test]
fn rf08_older_companion_is_refused() {
    let project = task_with(&print(Some(RIGHT_SCREEN), ""));
    ahead(&project, 0);
    let image = fs::metadata(evidence_path(&project, "tela.png")).unwrap();
    let before = image.modified().unwrap() - Duration::from_secs(60);
    File::options()
        .write(true)
        .open(evidence_path(&project, COMPANION))
        .unwrap()
        .set_modified(before)
        .unwrap();
    let text = expect(&project, &CHECK, 3);
    assert_has(
        &text,
        "EV-01 tela.png: o acompanhante tela.estrutura.yml é mais antigo que a imagem; gere o print de novo.",
    );
}

#[test]
fn rf08_generation_removes_the_previous_companion() {
    let project = task_with(&print(None, STRUCTURE));
    leave_stale_companion(&project);
    let text = ahead(&project, 1);
    assert_has(&text, "não há o acompanhante tela.estrutura.yml");
    assert!(!evidence_path(&project, COMPANION).exists());
}

#[test]
fn rf08_failure_text_in_the_companion_is_refused() {
    let screen = "arvore: |\ntexto: |\n  Spec cancelada\n  Falha ao salvar\n";
    let failure = "  - Falha: se aparecer `Falha ao salvar`.\n";
    let project = task_with(&print(Some(screen), failure));
    let text = ahead(&project, 1);
    assert_has(
        &text,
        "- EV-01 tela.png: a Falha apareceu na linha 4: `Falha ao salvar`.",
    );
}

#[test]
fn ct26_reused_print_brings_the_companion() {
    let project = task_with(&print(Some(RIGHT_SCREEN), DEPENDS));
    ahead(&project, 0);
    fs::remove_file(evidence_path(&project, COMPANION)).unwrap();
    let text = ahead(&project, 0);
    assert_has(&text, "reaproveitada de SPEC-001 TASK-01 EV-01");
    assert_eq!(runs(&project), 1);
    let companion = fs::read_to_string(evidence_path(&project, COMPANION)).unwrap();
    assert_eq!(companion, RIGHT_SCREEN);
    assert_eq!(verdict(&project)["resultado"], "passou");
}

#[test]
fn ct26_print_indexed_without_companion_runs_again() {
    let declared = format!("{STRUCTURE}{DEPENDS}");
    let project = task_with(&print(Some(RIGHT_SCREEN), &declared));
    ahead(&project, 0);
    fs::remove_dir_all(project.root().join(INDEX_COMPANIONS)).unwrap();
    let text = ahead(&project, 0);
    assert!(!text.contains("reaproveitada"), "{}", masked(&text));
    assert_eq!(runs(&project), 2);
    assert_eq!(verdict(&project)["resultado"], "passou");
}

fn enable_persist(project: &Project) {
    let path = "vostok/config/tasks.yml";
    let config: String = fs::read_to_string(project.root().join(path))
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with("persist_dir:"))
        .map(|line| format!("{line}\n"))
        .collect();
    write_file(
        project,
        path,
        &format!("{config}persist_dir: docs/evidencias/<SPEC>/<TASK>\n"),
    );
}

#[test]
fn ct27_persist_refuses_sensitive_text_in_the_companion() {
    let address = "maria.souza@empresa.com.br";
    let screen = format!("arvore: |\ntexto: |\n  Spec cancelada\n  {address}\n");
    let project = task_with(&print(Some(&screen), ""));
    enable_persist(&project);
    expect(&project, &["task", "baseline", SPEC, TASK], 0);
    expect(&project, &["task", "tests", SPEC, TASK], 0);
    expect(&project, &["task", "regression", SPEC, TASK], 0);
    expect(&project, &["task", "evidence", SPEC, TASK], 0);
    let text = expect(&project, &["task", "persist", SPEC, TASK], 1);
    assert_has(&text, "tela.estrutura.yml:4");
    assert!(!text.contains(address), "o valor apareceu na recusa");
}

#[test]
fn index_failure_only_warns() {
    let project = task_with(&print(Some(RIGHT_SCREEN), DEPENDS));
    // um arquivo no lugar da pasta impede a gravação mesmo como root
    write_file(&project, INDEX_COMPANIONS, "ocupado");
    let text = ahead(&project, 0);
    assert_has(
        &text,
        "Aviso: o acompanhante de tela.png não foi para o índice",
    );
    assert_eq!(verdict(&project)["resultado"], "passou");
    ahead(&project, 0);
    assert_eq!(runs(&project), 2);
}

#[test]
fn reuse_without_companion_warns() {
    let project = task_with(&print(Some(RIGHT_SCREEN), DEPENDS));
    ahead(&project, 0);
    fs::remove_dir_all(project.root().join(INDEX_COMPANIONS)).unwrap();
    let text = ahead(&project, 0);
    assert_has(
        &text,
        "Aviso: tela.png reaproveitada sem o acompanhante no índice; a conferência segue para a pessoa.",
    );
    assert_eq!(verdict(&project)["resultado"], "humano");
}

#[test]
fn older_companion_message_tells_the_order() {
    let project = task_with(&print(Some(RIGHT_SCREEN), ""));
    ahead(&project, 0);
    let image = fs::metadata(evidence_path(&project, "tela.png")).unwrap();
    let before = image.modified().unwrap() - Duration::from_secs(60);
    File::options()
        .write(true)
        .open(evidence_path(&project, COMPANION))
        .unwrap()
        .set_modified(before)
        .unwrap();
    let text = expect(&project, &CHECK, 3);
    assert_has(
        &text,
        "gere o print de novo. O comando do print grava o acompanhante depois da imagem.",
    );
}
