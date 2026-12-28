//! Oráculo das evidências: texto, diff, testes citados, formato do subitem e marca (SPEC-110).

mod common;

use std::collections::BTreeMap;
use std::path::Path;

use common::detail_fixture::{fill_task, run, two_roots_project, write_file};
use common::task_format::{set_format, DECISIONS_BLOCK};
use common::Project;

const SPEC: &str = "SPEC-001";
const TASK: &str = "TASK-01";
const FIRST: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const QUICK: &str = "vostok/work/tasks/QT-001";
const CHECK: [&str; 5] = ["task", "oracle", "check", SPEC, TASK];
const CHECK_JSON: [&str; 6] = ["task", "oracle", "check", SPEC, TASK, "--json"];
const VALIDATE: [&str; 5] = ["task", "adjust", "validate", SPEC, TASK];
const DETAIL_RECORD: [&str; 5] = ["task", "detail", "record", SPEC, TASK];
const NEW_QUICK: [&str; 5] = ["task", "new", "Corrigir rótulo", "--request", "trocar X"];
const LOG: &str = "- `log.txt` (automática): `true`\n";
const PRINT: &str = "- `tela.png` (print): `true`\n";
const TITLE: &str = "  - Título: A soma passa\n  - Prova: a soma dá certo.\n  - Cobre: RF-01\n";
const NOT_PROVEN: &str = "A evidência não comprova a tarefa.";

/// Imprime o comando, a saída e o código: é o que vira a evidência da tarefa.
fn vostok(project: &Project, args: &[&str]) -> (i32, String) {
    let output = project.vostok().args(args).output().unwrap();
    let code = output.status.code().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    println!("\n$ vostok {}\n{text}código: {code}", args.join(" "));
    (code, text)
}

#[track_caller]
fn expect(project: &Project, args: &[&str], code: i32) -> String {
    let (actual, text) = vostok(project, args);
    assert_eq!(actual, code, "{args:?}\n{text}");
    text
}

#[track_caller]
fn assert_has(text: &str, expected: &str) {
    assert!(text.contains(expected), "falta {expected:?} em:\n{text}");
}

fn read(project: &Project, relative: &str) -> String {
    std::fs::read_to_string(project.root().join(relative)).unwrap()
}

fn marked(project: &Project, folder: &str) -> bool {
    read(project, &format!("{folder}/estado.yml"))
        .lines()
        .any(|line| line == "oracle: 1")
}

/// Deixa a tarefa como as criadas antes da marca.
fn unmark(project: &Project, folder: &str) {
    let path = format!("{folder}/estado.yml");
    let kept: String = read(project, &path)
        .lines()
        .filter(|line| !line.starts_with("oracle:") && !line.starts_with("state_hash:"))
        .map(|line| format!("{line}\n"))
        .collect();
    write_file(project, &path, &kept);
}

fn write_evidences(project: &Project, folder: &str, evidences: &str) {
    println!("\nevidências:\n{evidences}");
    write_file(
        project,
        &format!("{folder}/verificacao.md"),
        &format!("### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n{evidences}"),
    );
}

/// Arquivos da tarefa avulsa que `detail validate` exige além da Verificação.
fn fill_quick(project: &Project) {
    let execution = format!("### Ler\n\n- `a.txt`\n\n### Mudar\n\n- `a.txt` (criar): muda.\n\n{DECISIONS_BLOCK}### Passos\n\n1. Crie.\n");
    let criteria = "### Concluída quando\n\n- [ ] Pronto.\n\n  > Como comprovar: ver.\n";
    for (name, text) in [
        ("execucao.md", execution.as_str()),
        ("criterios.md", criteria),
        ("executivo.md", "Resumo.\n"),
        ("tecnico.md", "Detalhe.\n"),
    ] {
        write_file(project, &format!("{QUICK}/{name}"), text);
    }
    write_evidences(project, QUICK, "Não se aplica.\n");
    let readme = format!("{QUICK}/README.md");
    let filled = read(project, &readme).replace("#{TASK_DONE_WHEN}", "O rótulo mostra Y.");
    write_file(project, &readme, &filled);
}

/// Duas tarefas do plano detalhadas, a primeira no formato novo e com as evidências dadas.
fn planned(evidences: &str) -> Project {
    let project = two_roots_project();
    fill_task(&project, TASK, "RF-01, CT-01");
    fill_task(&project, "TASK-02", "RF-02");
    set_format(&project, "SPEC-001/TASK-01", true);
    write_evidences(&project, FIRST, evidences);
    project
}

/// Projeto com o plano já marcado como planejado, para registrar o detalhamento.
fn plan_marked(evidences: &str) -> Project {
    let project = planned("Não se aplica.\n");
    let (ok, stdout, stderr) = run(&project, &["plan", "approve", "mark-planned", SPEC]);
    assert!(ok, "{stdout}{stderr}");
    write_evidences(&project, FIRST, evidences);
    project
}

fn evidence_file(project: &Project, folder: &str, name: &str, content: &str) {
    write_file(project, &format!("{folder}/evidencias/{name}"), content);
}

fn log_of(command: &str, code: u8, body: &str) -> String {
    format!("$ {command}\n# data: x\n# commit: -\n# código de saída: {code}\n\n{body}\n")
}

/// Grava o `log.txt` ou outro log da primeira tarefa, como um comando que terminou bem.
fn log_file(project: &Project, name: &str, body: &str) {
    evidence_file(project, FIRST, name, &log_of("cmd", 0, body));
}

fn quick_project() -> Project {
    let project = Project::new();
    expect(&project, &NEW_QUICK, 0);
    project
}

#[test]
fn ct01_task_created_by_plan_is_marked() {
    let project = two_roots_project();
    println!("{}", read(&project, &format!("{FIRST}/estado.yml")));
    assert!(marked(&project, FIRST));
    assert!(marked(&project, "vostok/work/tasks/SPEC-001/TASK-02"));
}

#[test]
fn ct01_quick_task_is_marked() {
    let project = quick_project();
    println!("{}", read(&project, &format!("{QUICK}/estado.yml")));
    assert!(marked(&project, QUICK));
}

#[test]
fn ct01_old_task_detailed_now_gains_the_mark() {
    let project = plan_marked("Não se aplica.\n");
    unmark(&project, FIRST);
    assert!(!marked(&project, FIRST));
    expect(&project, &DETAIL_RECORD, 0);
    assert!(marked(&project, FIRST));
}

#[test]
fn ct01_detailed_old_quick_task_stays_unmarked() {
    let project = quick_project();
    assert!(marked(&project, QUICK));
    unmark(&project, QUICK);
    fill_quick(&project);
    let record = format!("{QUICK}/registro.md");
    let row = "|---|---|---|---|---|\n| 1 | 2026-01-01 | detalhamento | pending | x |";
    let detailed = read(&project, &record).replacen("|---|---|---|---|---|", row, 1);
    assert_has(&detailed, "| detalhamento |");
    write_file(&project, &record, &detailed);

    expect(&project, &["task", "detail", "validate", "QT-001"], 0);
    assert!(!marked(&project, QUICK));
}

#[test]
fn ct02_default_oracle_follows_the_kind() {
    let evidences =
        "- `testes.txt` (automática, da verificação)\n  - Testes: `calc::soma`, `calc::divide`\n\
        - `log.txt` (automática): `true`\n  - Trecho: `total 1`\n\
        - `novo.diff` (diff): `novo.txt`\n  - Trecho: `linha nova`\n\
        - `tela.png` (print): `true`\n  - Trecho: `Spec cancelada`\n\
        - `outra.png` (automática): `true`\n\
        - `demo.webm` (automática): `true`\n\
        - `roteiro.txt` (manual): conferir à mão\n";
    let project = planned(evidences);
    log_file(
        &project,
        "testes.txt",
        "test calc::soma ... ok\ntest calc::divide ... ok",
    );
    log_file(&project, "log.txt", "total 1");
    evidence_file(
        &project,
        FIRST,
        "novo.diff",
        "diff --git a/n b/n\n@@ -0,0 +1 @@\n+linha nova\n",
    );
    for name in ["tela.png", "outra.png", "demo.webm"] {
        evidence_file(&project, FIRST, name, "bytes");
    }
    evidence_file(&project, FIRST, "tela.estrutura.yml", "texto: |\n  x\n");

    let (_, text) = vostok(&project, &CHECK_JSON);
    let report: serde_json::Value = serde_json::from_str(&text).unwrap();
    let verdicts = report["evidencias"].as_array().unwrap();
    let oracles: Vec<&str> = verdicts
        .iter()
        .map(|verdict| verdict["oraculo"].as_str().unwrap())
        .collect();
    let expected = "testes texto texto estrutura humano humano humano";
    assert_eq!(oracles.join(" "), expected);
    let items = verdicts[0]["itens"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|item| item["campo"] == "Testes"));
    assert_eq!(items[1]["texto"], "calc::divide");
    assert_eq!(verdicts[0]["resultado"], "passou");
    assert_eq!(verdicts[3]["resultado"], "reprovou");
    assert_eq!(
        verdicts[4]["motivo"],
        "print sem acompanhante; a conferência é do usuário. Para a máquina conferir, o comando grava $VOSTOK_EVIDENCE/outra.estrutura.yml com `arvore` e `texto`."
    );
    assert_eq!(verdicts[3]["acompanhante"].as_str().unwrap().len(), 64);
    assert!(verdicts[4]["acompanhante"].is_null());
}

#[test]
fn rf03_missing_trecho_fails_with_the_message() {
    let project = planned(&format!("{LOG}  - Trecho: `total 1`\n"));
    let text = expect(&project, &CHECK, 3);
    assert_has(&text, "EV-01 log.txt: arquivo não gerado; rode vostok task evidence SPEC-001 TASK-01 --antecipada. ");
    log_file(&project, "log.txt", "total 2");
    let text = expect(&project, &CHECK, 3);
    assert_has(
        &text,
        &format!("EV-01 log.txt: o Trecho não apareceu: `total 1`. {NOT_PROVEN}"),
    );
    assert_has(&text, "Parar: evidências reprovadas: EV-01");
    assert_has(&text, "--antecipada");
}

#[test]
fn rf03_text_only_in_the_command_header_does_not_pass() {
    let project = planned(&format!("{LOG}  - Trecho: `total 1`\n"));
    let header_only = log_of("echo total 1", 0, "nada");
    evidence_file(&project, FIRST, "log.txt", &header_only);
    let text = expect(&project, &CHECK, 3);
    assert_has(&text, "o Trecho não apareceu: `total 1`.");
}

#[test]
fn rf04_failure_text_reports_the_line() {
    let project = planned(&format!(
        "{LOG}  - Trecho: `total 1`\n  - Falha: `FAILED`\n"
    ));
    log_file(&project, "log.txt", "total 1\nFAILED");
    let text = expect(&project, &CHECK, 3);
    assert_has(
        &text,
        &format!("EV-01 log.txt: a Falha apareceu na linha 7: `FAILED`. {NOT_PROVEN}"),
    );
}

#[test]
fn rf02_cited_test_that_failed_fails_the_evidence() {
    let project = planned(&format!("{LOG}  - Testes: `soma`\n"));
    log_file(&project, "log.txt", "test soma ... FAILED");
    let text = expect(&project, &CHECK, 3);
    assert_has(
        &text,
        &format!("EV-01 log.txt: o teste `soma` falhou. {NOT_PROVEN}"),
    );
    let broken = log_of("cmd", 1, "test soma ... ok");
    evidence_file(&project, FIRST, "log.txt", &broken);
    let text = expect(&project, &CHECK, 3);
    assert_has(&text, "o comando não terminou com código de saída 0.");
}

#[test]
fn rf02_declared_human_waits_for_the_user() {
    let project = planned(&format!("{LOG}  - Oráculo: humano\n"));
    log_file(&project, "log.txt", "qualquer");
    let text = expect(&project, &CHECK, 4);
    assert_has(&text, "EV-01 log.txt: a máquina não confere evidência com Oráculo: humano; a conferência é do usuário. Nada foi registrado.");
}

#[test]
fn ct05_diff_searches_only_added_lines() {
    let project = planned("- `novo.diff` (diff): `novo.txt`\n  - Trecho: `alvo`\n");
    let head = "diff --git a/n b/n\n--- a/n\n+++ b/alvo\n@@ -1 +1 @@\n";
    let refused = ["-alvo\n+outra\n", " alvo\n+outra\n", "+outra\n", "-alvo\n"];
    for hunk in refused {
        evidence_file(&project, FIRST, "novo.diff", &format!("{head}{hunk}"));
        let text = expect(&project, &CHECK, 3);
        assert_has(&text, "o Trecho não apareceu: `alvo`.");
    }
    evidence_file(&project, FIRST, "novo.diff", &format!("{head}+alvo\n"));
    let text = expect(&project, &CHECK, 0);
    assert_has(&text, "EV-01 novo.diff: passou (texto).");
}

#[test]
fn ct25_each_bad_oracle_subitem_gives_one_error() {
    let cases = [
        (
            LOG,
            "  - Trecho: `a`\n  - Oráculo: pixel\n",
            "'Evidências' com 'Oráculo' fora do formato (use: texto ou humano)",
        ),
        (
            LOG,
            "  - Testes: `soma`\n  - Oráculo: texto\n  - Trecho: `a`\n",
            "'Evidências' com 'Oráculo' junto de 'Testes' (tire um dos dois)",
        ),
        (
            PRINT,
            "  - Oráculo: estrutura\n  - Trecho: a tela\n  - Falha: erro.\n",
            "'Evidências' com oráculo estrutura sem texto que dê para buscar no 'Trecho' (cite entre crases)",
        ),
        (
            LOG,
            "  - Trecho: `a`\n  - Oráculo: texto\n  - Oráculo: texto\n",
            "'Evidências' com 'Oráculo' repetido na mesma evidência",
        ),
    ];
    for (head, fields, problem) in cases {
        let project = planned(&format!("{head}{TITLE}{fields}"));
        let text = expect(&project, &VALIDATE, 1);
        assert_has(&text, &format!("{problem}: {}", head.trim_end()));
        let count = text.lines().filter(|line| line.contains("ráculo")).count();
        assert_eq!(count, 1, "{text}");
    }
}

#[test]
fn ct25_old_task_detailed_now_is_refused_without_the_mark() {
    let project = plan_marked(&format!("{LOG}{TITLE}  - Trecho: a linha.\n"));
    unmark(&project, FIRST);
    let record = read(&project, &format!("{FIRST}/registro.md"));
    let state = read(&project, &format!("{FIRST}/estado.yml"));
    let validate = ["task", "detail", "validate", SPEC, TASK];
    for args in [validate, DETAIL_RECORD] {
        let text = expect(&project, &args, 1);
        assert_has(
            &text,
            "TASK-01: 'Evidências' com oráculo texto sem texto que dê para buscar no 'Trecho'",
        );
    }
    assert_eq!(read(&project, &format!("{FIRST}/registro.md")), record);
    assert_eq!(read(&project, &format!("{FIRST}/estado.yml")), state);
}

#[test]
fn ct25_unmarked_detailed_task_keeps_validating() {
    let project = planned(&format!("{LOG}{TITLE}  - Trecho: a linha.\n"));
    let text = expect(&project, &VALIDATE, 1);
    assert_has(&text, "oráculo texto sem texto");
    unmark(&project, FIRST);
    expect(&project, &VALIDATE, 0);
}

fn snapshot(dir: &Path) -> BTreeMap<std::path::PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(snapshot(&path));
        } else {
            files.insert(path.clone(), std::fs::read(&path).unwrap());
        }
    }
    files
}

#[test]
fn rf11_check_is_repeatable_and_writes_nothing() {
    let project = planned(&format!("{LOG}  - Trecho: `total 1`\n"));
    log_file(&project, "log.txt", "total 1");
    let folder = project.root().join(FIRST);
    let before = snapshot(&folder);
    let first = expect(&project, &CHECK_JSON, 0);
    let second = expect(&project, &CHECK_JSON, 0);
    assert_eq!(first, second);
    assert_has(&first, "\"linha\": 6");
    assert_eq!(snapshot(&folder), before);
}

#[test]
fn rf11_only_user_evidences_exit_with_four() {
    let project = planned("- `demo.webm` (automática): `true`\n");
    evidence_file(&project, FIRST, "demo.webm", "bytes");
    let text = expect(&project, &CHECK, 4);
    assert_has(&text, "EV-01 demo.webm: a máquina não confere vídeo; a conferência é do usuário. Nada foi registrado.");
    assert_has(
        &text,
        "Parar: aguardando conferência do usuário: TASK-01 (EV-01, vídeo)",
    );
    assert_has(&text, "--reviewed <EV-NN>");
}

#[test]
fn rf11_unknown_evidence_is_an_error() {
    let project = planned(&format!("{LOG}  - Trecho: `a`\n"));
    let args = ["task", "oracle", "check", SPEC, TASK, "EV-09"];
    let text = expect(&project, &args, 1);
    assert_has(&text, "a evidência EV-09 não existe em TASK-01");
}

#[test]
fn rf11_quick_task_takes_an_evidence_id() {
    let project = quick_project();
    write_evidences(&project, QUICK, &format!("{LOG}  - Trecho: `total 1`\n"));
    evidence_file(&project, QUICK, "log.txt", &log_of("cmd", 0, "total 1"));
    let args = ["task", "oracle", "check", "QT-001", "EV-01"];
    let text = expect(&project, &args, 0);
    assert_has(&text, "EV-01 log.txt: passou (texto).");
    assert_has(&text, "Próximo: vostok task status QT-001");
}
