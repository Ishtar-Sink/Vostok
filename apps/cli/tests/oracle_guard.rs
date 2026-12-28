//! Definição dos oráculos congelada na aprovação e recusa do afrouxamento sob o aval (SPEC-110,
//! TASK-05).

mod aval;
mod common;

use common::closing::{self, checked_ahead, record, state, PASSING};
use common::detail_fixture::write_file;
use common::task_format::set_format;
use common::Project;

const SPEC: &str = "SPEC-001";
const TASK: &str = "TASK-01";
const FOLDER: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const APPROVED: &str = "vostok/work/tasks/SPEC-001/TASK-01/evidencias/oraculos/aprovado.json";
const EXPLAINED: &str = "  - Título: A soma passa\n  - Prova: a soma dá certo.\n  - Cobre: RF-01\n";
const TEXT_ITEM: &str = "- `log.txt` (automática): `cat saida.txt`\n";
const TESTS_ITEM: &str = "- `testes.txt` (automática): `cat testes.txt`\n";
const TRECHO: &str = "`soma pronta` e `total 3`";
const TESTS: &str = "`soma`, `subtrai`";
const CHANGED: &str = "a definição dos oráculos mudou desde a aprovação";
const REFUSED: &str = "o ajuste afrouxa a prova aprovada";
const CHECK: [&str; 5] = ["task", "oracle", "check", SPEC, TASK];
const RECORD: [&str; 6] = ["task", "adjust", "record", SPEC, TASK, "troca a prova"];
const RECORD_MANUAL: [&str; 5] = ["task", "adjust", "record-manual", SPEC, TASK];

const STRICTER: &str = "`soma pronta`, `total 3` e `fim`";

fn text_evidence(trecho: &str) -> String {
    format!("{TEXT_ITEM}{EXPLAINED}  - Trecho: {trecho}\n  - Falha: se aparecer `quebrou`.\n")
}

fn evidences(trecho: &str, tests: &str) -> String {
    format!(
        "{}{TESTS_ITEM}{EXPLAINED}  - Testes: {tests}\n",
        text_evidence(trecho)
    )
}

/// Tira da saída impressa os textos que o baseline da tarefa leria como falha.
fn masked(text: &str) -> String {
    text.replace("FAILED", "<falha>")
        .replace("Error", "<erro>")
        .replace("error", "<erro>")
}

fn printed(args: &[&str], output: std::process::Output) -> (i32, String) {
    let code = output.status.code().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    println!(
        "\n$ vostok {}\n{}código: {code}",
        args.join(" "),
        masked(&text)
    );
    (code, text)
}

#[track_caller]
fn expect(project: &Project, args: &[&str], code: i32) -> String {
    let (actual, text) = printed(args, project.vostok().args(args).output().unwrap());
    assert_eq!(actual, code, "{args:?}\n{}", masked(&text));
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

#[track_caller]
fn assert_lacks(text: &str, unexpected: &str) {
    assert!(
        !text.contains(unexpected),
        "sobra {unexpected:?} em:\n{}",
        masked(text)
    );
}

fn write_verification(project: &Project, evidences: &str) {
    write_file(
        project,
        &format!("{FOLDER}/verificacao.md"),
        &format!("### Baseline\n\n- `true`\n\n### Verificação\n\n{PASSING}\n\n### Evidências\n\n{evidences}"),
    );
}

/// Arquivos já gerados, para o `oracle check` ter o que conferir.
fn generated(project: &Project) {
    let files = [
        ("log.txt", "soma pronta\ntotal 3\n"),
        ("testes.txt", "test soma ... ok\ntest subtrai ... ok\n"),
    ];
    for (name, body) in files {
        let text = format!("$ cat {name}\n# código de saída: 0\n\n{body}");
        write_file(project, &format!("{FOLDER}/evidencias/{name}"), &text);
    }
}

fn approved_task(marked: bool) -> Project {
    let project = closing::project("[manual]");
    closing::add(&project, TASK, PASSING);
    set_format(&project, "SPEC-001/TASK-01", true);
    if marked {
        let text = format!("{}oracle: 1\n", state(&project, TASK));
        write_file(&project, &format!("{FOLDER}/estado.yml"), &text);
    }
    write_verification(&project, &evidences(TRECHO, TESTS));
    write_file(&project, "saida.txt", "soma pronta\ntotal 3\n");
    write_file(
        &project,
        "testes.txt",
        "test soma ... ok\ntest subtrai ... ok\n",
    );
    closing::approve(&project, TASK);
    project
}

fn running_task(marked: bool) -> Project {
    let project = approved_task(marked);
    expect(&project, &["task", "start", SPEC, TASK], 0);
    generated(&project);
    project
}

fn under_aval() -> Project {
    let project = running_task(true);
    grant(&project);
    project
}

fn grant(project: &Project) {
    aval::write_spec(project, SPEC, "planned");
    aval::spec_grant(project, SPEC, "implemented");
}

fn read(project: &Project, path: &str) -> String {
    std::fs::read_to_string(project.root().join(path)).unwrap_or_else(|_| panic!("sem {path}"))
}

fn state_value(project: &Project, key: &str) -> Option<String> {
    let prefix = format!("{key}: ");
    state(project, TASK)
        .lines()
        .find_map(|line| line.strip_prefix(&prefix).map(str::to_string))
}

/// A aprovação da fixture já registra um ajuste.
const APPROVAL_ADJUSTMENTS: &str = "1";

/// Nada gravado: nem o ajuste, nem o congelamento novo.
#[track_caller]
fn assert_untouched(project: &Project, frozen: &str) {
    assert_eq!(
        state_value(project, "adjustments").as_deref(),
        Some(APPROVAL_ADJUSTMENTS)
    );
    assert_eq!(read(project, APPROVED), frozen);
    assert_lacks(&record(project, TASK), "troca a prova");
}

fn weakened() -> String {
    evidences("`soma pronta`", "`soma`")
}

#[test]
fn rf19_approval_stores_the_definition_and_its_hash() {
    let project = running_task(true);
    let text = read(&project, APPROVED);
    let stored: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(stored[0]["arquivo"], "log.txt");
    assert_eq!(stored[0]["tipo"], "automática");
    assert_eq!(stored[0]["oraculo"], serde_json::Value::Null);
    assert_eq!(stored[0]["testes"], serde_json::Value::Null);
    assert_eq!(stored[0]["trecho"], TRECHO);
    assert_eq!(stored[0]["falha"], "se aparecer `quebrou`.");
    assert_eq!(stored[1]["testes"], TESTS);
    let hash = state_value(&project, "oracle_hash").expect("sem oracle_hash");
    assert_eq!(hash, vostok::support::sha256_hex(text.as_bytes()));
    expect(&project, &CHECK, 0);
}

#[test]
fn ct18_manual_trecho_edit_stops_the_machine() {
    let project = running_task(true);
    let mut ahead = checked_ahead(&project, SPEC, TASK);
    write_verification(&project, &evidences("`soma pronta`", TESTS));
    let args = ["task", "evidence", SPEC, TASK, "--antecipada"];
    let (code, text) = printed(&args, ahead.output().unwrap());
    assert_eq!(code, 1, "{}", masked(&text));
    assert_has(&text, CHANGED);
    assert_has(&text, "vostok task adjust record SPEC-001 TASK-01");
    let verdict = project.root().join(FOLDER).join("evidencias/oraculos");
    assert!(!verdict.join("EV-01.json").exists());
    assert_has(&expect(&project, &CHECK, 1), CHANGED);
}

#[test]
fn rf19_recorded_adjustment_freezes_again() {
    let project = running_task(true);
    let before = state_value(&project, "oracle_hash");
    write_verification(&project, &weakened());
    assert_has(&expect(&project, &CHECK, 1), CHANGED);
    expect(&project, &RECORD, 0);
    assert_ne!(state_value(&project, "oracle_hash"), before);
    assert_lacks(&read(&project, APPROVED), "total 3");
    assert_lacks(&expect(&project, &CHECK, 0), CHANGED);
}

#[test]
fn ct19_weakening_under_aval_is_refused() {
    let project = under_aval();
    let frozen = read(&project, APPROVED);
    write_verification(&project, &weakened());
    let text = expect(&project, &RECORD, 1);
    assert_has(&text, REFUSED);
    assert_has(&text, "- log.txt: texto retirado do Trecho: `total 3`");
    assert_has(&text, "- testes.txt: teste retirado do Testes: `subtrai`");
    assert_has(&text, "--weaken-oracle");
    assert_untouched(&project, &frozen);
    let blank = [&RECORD[..], &["--weaken-oracle", "  "]].concat();
    assert_has(&expect(&project, &blank, 1), REFUSED);
    assert_untouched(&project, &frozen);
}

#[test]
fn ct19_user_words_allow_and_are_recorded() {
    let project = under_aval();
    write_verification(&project, &weakened());
    let allowed = [&RECORD[..], &["--weaken-oracle", "pode tirar o total"]].concat();
    expect(&project, &allowed, 0);
    assert_has(
        &record(&project, TASK),
        "troca a prova; afrouxamento autorizado: \"pode tirar o total\"",
    );
    assert_eq!(state_value(&project, "adjustments").as_deref(), Some("2"));
    assert_lacks(&read(&project, APPROVED), "total 3");
}

#[test]
fn ct19_stricter_change_is_accepted() {
    let project = under_aval();
    let stricter = evidences(STRICTER, TESTS);
    write_verification(&project, &stricter);
    let words = [&RECORD[..], &["--weaken-oracle", "não precisa"]].concat();
    expect(&project, &words, 0);
    let history = record(&project, TASK);
    assert_has(&history, "troca a prova");
    assert_lacks(&history, "afrouxamento autorizado");
    assert_has(&read(&project, APPROVED), "`fim`");
}

#[test]
fn rf20_removed_evidence_and_human_oracle_are_weakening() {
    let project = under_aval();
    let frozen = read(&project, APPROVED);
    let human = format!("{}  - Oráculo: humano\n", text_evidence(TRECHO));
    write_verification(&project, &human);
    let text = expect(&project, &RECORD, 1);
    assert_has(&text, "- log.txt: o Oráculo passou a humano");
    assert_has(&text, "- testes.txt: evidência retirada ou renomeada");
    assert_untouched(&project, &frozen);
    std::fs::remove_file(project.root().join(APPROVED)).unwrap();
    let unproven = expect(&project, &RECORD, 1);
    assert_has(&unproven, "sem o aprovado.json da aprovação");
    assert_eq!(
        state_value(&project, "adjustments").as_deref(),
        Some(APPROVAL_ADJUSTMENTS)
    );
}

#[test]
fn rf20_without_aval_the_adjustment_is_accepted() {
    let project = running_task(true);
    write_verification(&project, &text_evidence("`soma pronta`"));
    expect(&project, &RECORD, 0);
    assert_has(&record(&project, TASK), "troca a prova");
    assert_lacks(&read(&project, APPROVED), "testes.txt");
}

#[test]
fn rf20_manual_record_does_not_bypass() {
    let project = under_aval();
    let frozen = read(&project, APPROVED);
    write_verification(&project, &weakened());
    let text = expect(&project, &RECORD_MANUAL, 1);
    assert_has(&text, REFUSED);
    assert_has(&text, "- log.txt: texto retirado do Trecho: `total 3`");
    assert_untouched(&project, &frozen);
    let stricter = evidences(STRICTER, TESTS);
    write_verification(&project, &stricter);
    expect(&project, &RECORD_MANUAL, 0);
    assert_has(&read(&project, APPROVED), "`fim`");
    assert_has(&expect(&project, &CHECK, 3), "o Trecho não apareceu: `fim`");
}

#[test]
fn rf19_unmarked_task_is_not_frozen() {
    let project = running_task(false);
    assert_eq!(state_value(&project, "oracle_hash"), None);
    assert!(!project.root().join(APPROVED).exists());
    grant(&project);
    write_verification(&project, &weakened());
    assert_lacks(&expect(&project, &CHECK, 0), CHANGED);
    expect(&project, &RECORD, 0);
    assert_eq!(state_value(&project, "oracle_hash"), None);
    assert!(!project.root().join(APPROVED).exists());
}

/// Sem o `state_hash`, a edição do estado não é acusada como manual.
fn set_state_line(project: &Project, key: &str, value: Option<&str>) {
    let prefix = format!("{key}:");
    let kept: String = state(project, TASK)
        .lines()
        .filter(|line| !line.starts_with(&prefix) && !line.starts_with("state_hash:"))
        .map(|line| format!("{line}\n"))
        .collect();
    let line = value.map_or(String::new(), |value| format!("{key}: {value}\n"));
    write_file(
        project,
        &format!("{FOLDER}/estado.yml"),
        &format!("{kept}{line}"),
    );
}

#[test]
fn changing_to_manual_is_a_weakening() {
    let project = under_aval();
    let frozen = read(&project, APPROVED);
    let manual = evidences(TRECHO, TESTS).replace(TEXT_ITEM, "- `log.txt` (manual): ver o log\n");
    write_verification(&project, &manual);
    let text = expect(&project, &RECORD, 1);
    assert_has(&text, "- log.txt: o tipo passou de automática a manual");
    assert_untouched(&project, &frozen);
}

#[test]
fn approval_under_aval_refuses_a_loosened_definition() {
    let project = approved_task(true);
    let frozen = read(&project, APPROVED);
    let hash = state_value(&project, "oracle_hash").expect("sem oracle_hash");
    write_verification(&project, &weakened());
    expect(&project, &RECORD, 0);
    // o congelado volta a ser o forte, como se a definição fraca nunca tivesse sido registrada
    write_file(&project, APPROVED, &frozen);
    set_state_line(&project, "oracle_hash", Some(&hash));
    grant(&project);
    let approve = ["task", "approve", "approve", SPEC, TASK];
    let text = expect(&project, &[&approve[..], &["--detalhe"]].concat(), 1);
    assert_has(&text, "a definição afrouxa a prova aprovada");
    assert_has(&text, "log.txt: texto retirado do Trecho: `total 3`");
    assert_has(&text, "--weaken-oracle");
    assert_eq!(state_value(&project, "status").as_deref(), Some("pending"));
    assert_eq!(read(&project, APPROVED), frozen);
    let allowed = [&RECORD[..], &["--weaken-oracle", "pode tirar o total"]].concat();
    expect(&project, &allowed, 0);
    expect(&project, &approve, 0);
    assert_eq!(state_value(&project, "status").as_deref(), Some("approved"));
}

/// A linha nova substitui a da mesma chave.
fn change_rule(project: &Project, line: &str) {
    let path = "vostok/config/autonomy.yml";
    let key = line.split(':').next().unwrap_or(line);
    let kept: String = read(project, path)
        .lines()
        .filter(|current| !current.starts_with(key))
        .map(|current| format!("{current}\n"))
        .collect();
    write_file(project, path, &format!("{kept}{line}\n"));
}

#[test]
fn limit_reached_and_rule_changed_count_as_aval() {
    let limit = running_task(true);
    let log = "| # | Data | Decisão |\n|---|---|---|\n| 1 | 2999-01-01T00:00:00Z | x |\n";
    write_file(&limit, "vostok/work/decisoes/SPEC-001.md", log);
    change_rule(&limit, "max_decisions: 1");
    grant(&limit);
    let changed = under_aval();
    change_rule(&changed, "nova_regra: 1");
    for project in [limit, changed] {
        let status = ["spec", "autonomy", "status", SPEC];
        expect(&project, &status, 1);
        write_verification(&project, &weakened());
        assert_has(&expect(&project, &RECORD, 1), REFUSED);
    }
}

#[test]
fn changed_definition_is_listed_with_the_other_problems() {
    let project = running_task(true);
    write_verification(&project, &weakened());
    let text = expect(&project, &["task", "finish", SPEC, TASK], 1);
    assert_has(&text, CHANGED);
    assert_has(
        &text,
        "vostok task adjust record SPEC-001 TASK-01 \"<resumo>\"",
    );
    assert_has(&text, "tests_result 'null'");
}

#[test]
fn missing_hash_with_frozen_file_is_a_change() {
    let project = under_aval();
    set_state_line(&project, "oracle_hash", None);
    assert_has(&expect(&project, &CHECK, 1), CHANGED);
    write_verification(&project, &weakened());
    assert_has(&expect(&project, &RECORD, 1), REFUSED);
}
