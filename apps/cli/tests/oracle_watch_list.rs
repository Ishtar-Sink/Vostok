//! Lista do que só a máquina aprovou, a decisão com a tarefa concluída e o aviso da finalização
//! (SPEC-110, RF-17, RF-21, RF-23, RF-30).

mod aval;
mod common;
mod oracle_fixture;

use std::fs;

use common::detail_fixture::write_file;
use common::finalize_light;
use common::Project;
use oracle_fixture::*;
use serde_json::{json, Value};
use vostok::output_budget::OUTPUT_LIMIT;

const PRINTS: &str = "[print]";
#[cfg(feature = "painel")]
const LOGS_AND_PRINTS: &str = "[automática, print]";
const OTHER_IMAGE: &str = "outra.png";
const QUICK: &str = "QT-001";
const SPEC_FILE: &str = "vostok/work/specs/refined/SPEC-001-x.md";
const EMPTY: &str = "Nenhum print para olhar depois.";
const ACCEPT_LINE: &str = "Para aceitar em ";
const REVIEWS_HEAD: &str = "| ID | Arquivo | Estado | sha256 | Data | Origem | Texto | Marcas |\n|---|---|---|---|---|---|---|---|\n";
const MUST: &str = "  - Deve:\n    1. O título aparece.\n    2. A cor é azul.\n";

fn two_prints() -> String {
    format!("{}{}", approved_print(), print("outra", Some(GOOD_SCREEN)))
}

/// Tarefa sob o aval da spec, com as evidências julgadas pela máquina e o status dado.
fn judged(kinds: &str, evidences: &str, final_status: &str) -> Project {
    let project = under_aval(kinds, COORDINATOR, evidences);
    ahead(&project, 0);
    set_status(&project, TASK, final_status);
    project
}

fn list(project: &Project, extra: &[&str]) -> String {
    expect(project, &[&["task", "oracle", "list"], extra].concat(), 0)
}

fn listed(project: &Project, extra: &[&str]) -> Value {
    serde_json::from_str(&list(project, &[&["--json"], extra].concat())).unwrap()
}

/// `spec tarefa evidência` de cada item, na ordem.
fn ids(value: &Value) -> Vec<String> {
    let items = value["itens"].as_array().unwrap().iter();
    let keys = ["spec", "tarefa", "evidencia"];
    items
        .map(|item| keys.map(|key| item[key].as_str().unwrap()).join(" "))
        .collect()
}

/// Data da linha de conferência do arquivo.
fn date_of(project: &Project, name: &str) -> String {
    let path = format!("{}/conferencias.md", folder(TASK));
    let content = fs::read_to_string(project.root().join(path)).unwrap();
    let line = content.lines().find(|line| line.contains(name)).unwrap();
    line.split('|').nth(5).unwrap().trim().to_string()
}

/// Roda, sem mudar nada, o comando sugerido depois do prefixo da linha.
#[track_caller]
fn run_suggested(project: &Project, line: &str) {
    let (_, command) = line.split_once(": vostok ").expect("comando na linha");
    let args: Vec<&str> = command.split_whitespace().collect();
    expect(project, &args, 0);
}

/// Copia a TASK-01, com as evidências e as conferências, para outra pasta de tarefa.
fn clone_task(project: &Project, target: &str, state: impl Fn(&str) -> String) {
    let from = project.root().join(folder(TASK));
    let base = format!("vostok/work/tasks/{target}");
    for sub in ["", "evidencias/"] {
        for entry in fs::read_dir(from.join(sub)).unwrap().flatten() {
            if entry.path().is_file() {
                let name = entry.file_name().into_string().unwrap();
                let text = fs::read_to_string(entry.path()).unwrap();
                let text = if name == "estado.yml" {
                    state(&text)
                } else {
                    text
                };
                write_file(project, &format!("{base}/{sub}{name}"), &text);
            }
        }
    }
}

fn clone_to_quick(project: &Project) {
    clone_task(project, QUICK, |state| {
        state
            .replace("id: TASK-01\nspec: SPEC-001\n", "id: QT-001\nkind: quick\n")
            .replace("spec: SPEC-001\n", "")
    });
}

fn implement(project: &Project) {
    replace_in(project, SPEC_FILE, "status: planned", "status: implemented");
}

#[test]
fn ct20_list_shows_only_what_the_user_has_not_seen() {
    let project = judged(PRINTS, &two_prints(), "executed");
    accept(&project, "EV-01");
    let date = date_of(&project, OTHER_IMAGE);
    let text = list(&project, &[]);
    let day = &date[..10];
    let line = format!("SPEC-001 TASK-01 EV-02 O resultado ({day})");
    assert_eq!(text.lines().next(), Some(line.as_str()));
    assert!(text.lines().any(|line| line == "Total: 1"), "{text}");
    assert_lacks(&text, "EV-01");
    let expected = json!({
        "total": 1,
        "itens": [{
            "spec": SPEC,
            "tarefa": TASK,
            "evidencia": "EV-02",
            "titulo": "O resultado",
            "arquivo": OTHER_IMAGE,
            "data": date,
            "status_tarefa": "executed",
        }],
    });
    assert_eq!(listed(&project, &[]), expected);
}

#[cfg(feature = "painel")]
#[test]
fn only_images_are_listed() {
    use vostok::harness::Harness;
    use vostok::painel::{read::route, Painel};

    let evidences = format!("{}{}", text(), approved_print());
    let project = judged(LOGS_AND_PRINTS, &evidences, "done");
    assert_eq!(
        marks(&project, TASK),
        ["conferida oraculo", "conferida oraculo"]
    );
    assert_has(&list(&project, &[]), "Total: 1\n");
    assert_eq!(ids(&listed(&project, &[])), ["SPEC-001 TASK-01 EV-02"]);

    let painel = Painel::new(&Harness {
        root: project.harness(),
    })
    .unwrap();
    let get = |parts: &[&str], query: &str| {
        let reply = route(&painel, parts, query).unwrap();
        String::from_utf8(reply.body).unwrap()
    };
    let later: Value = serde_json::from_str(&get(&["api", "conferencia"], "lista=depois")).unwrap();
    assert_eq!(later["total"], 1);
    assert_eq!(later["tasks"][0]["evidences"][0]["id"], "EV-02");
    let task = get(&["api", "tarefas", SPEC, TASK], "");
    assert_has(&task, "\"para_olhar\":1");

    implement(&project);
    let warned = expect(&project, &["finalize", "create", SPEC], 0);
    let warning = "Aviso: 1 print aprovado só pela máquina ainda não foi olhado: TASK-01 (EV-02).";
    assert_has(&warned, warning);
}

#[test]
fn list_covers_every_status_and_skips_cancelled() {
    let project = judged(PRINTS, &approved_print(), "executed");
    for current in ["executed", "validating", "blocked", "done"] {
        set_status(&project, TASK, current);
        let value = listed(&project, &[]);
        assert_eq!(value["total"], 1, "{current}");
        assert_eq!(value["itens"][0]["status_tarefa"], current);
    }
    for gone in ["cancelled", "promoted"] {
        set_status(&project, TASK, gone);
        assert_eq!(listed(&project, &[])["total"], 0, "{gone}");
    }
}

#[test]
fn list_filters_by_spec_and_quick_task() {
    let project = judged(PRINTS, &approved_print(), "done");
    aval::write_spec(&project, "SPEC-002", "planned");
    clone_task(&project, "SPEC-002/TASK-01", |state| {
        state.replace(SPEC, "SPEC-002")
    });
    clone_to_quick(&project);
    let (first, second) = ("SPEC-001 TASK-01 EV-01", "SPEC-002 TASK-01 EV-01");
    let quick = "QT-001 QT-001 EV-01";
    assert_eq!(ids(&listed(&project, &[])), [first, second, quick]);
    assert_eq!(ids(&listed(&project, &[SPEC])), [first]);
    assert_eq!(ids(&listed(&project, &[QUICK])), [quick]);
    let text = list(&project, &[QUICK]);
    assert!(
        text.starts_with("QT-001 EV-01 O resultado ("),
        "{}",
        masked(&text)
    );
    for unknown in ["SPEC-999", "QT-999"] {
        let refused = expect(&project, &["task", "oracle", "list", unknown], 1);
        assert_has(&refused, unknown);
        assert_has(&refused, "não existe");
    }
}

#[test]
fn empty_list_exits_zero() {
    let project = marked(PRINTS, COORDINATOR, &approved_print());
    assert_eq!(list(&project, &[]), format!("{EMPTY}\n"));
    assert_eq!(listed(&project, &[]), json!({"total": 0, "itens": []}));
}

/// A lista depois de trocar e, em outro projeto, apagar o arquivo da evidência.
#[track_caller]
fn total_without_the_approved_file(current: &str, expected: u64) {
    let project = judged(PRINTS, &approved_print(), current);
    assert_eq!(listed(&project, &[])["total"], 1);
    put_evidence(&project, TASK, "tela.png", "PNG9");
    assert_eq!(listed(&project, &[])["total"], expected, "trocado");

    let project = judged(PRINTS, &approved_print(), current);
    let image = format!("{}/evidencias/tela.png", folder(TASK));
    fs::remove_file(project.root().join(image)).unwrap();
    assert_eq!(listed(&project, &[])["total"], expected, "apagado");
}

#[test]
fn changed_or_missing_file_stays_listed_when_done() {
    total_without_the_approved_file("done", 1);
}

#[test]
fn expired_approval_leaves_the_list_while_open() {
    total_without_the_approved_file("executed", 0);
}

#[test]
fn removed_evidence_leaves_the_list() {
    let project = judged(PRINTS, &two_prints(), "done");
    let both = ["SPEC-001 TASK-01 EV-01", "SPEC-001 TASK-01 EV-02"];
    assert_eq!(ids(&listed(&project, &[])), both);
    let verification = format!("{}/verificacao.md", folder(TASK));
    let second = print("outra", Some(GOOD_SCREEN));
    replace_in(&project, &verification, &second, "");
    assert_eq!(ids(&listed(&project, &[])), both[..1]);
}

#[test]
fn list_with_200_items_respects_the_ceiling() {
    let project = marked(PRINTS, COORDINATOR, &approved_print());
    let mut evidences = String::from("### Evidências\n\n");
    let mut reviews = String::from(REVIEWS_HEAD);
    let title = "Tela da spec ".repeat(12);
    for number in 1..=200 {
        let name = format!("tela-{number}.png");
        evidences.push_str(&format!("- `{name}` (print): tela\n  - Título: {title}\n"));
        reviews.push_str(&format!("| EV-{number:02} | {name} | conferida | {} | 2026-12-28T10:00:00Z | oraculo | aprovada pela máquina |  |\n", "a".repeat(64)));
        put_evidence(&project, TASK, &name, "PNG1");
    }
    let dir = folder(TASK);
    write_file(&project, &format!("{dir}/verificacao.md"), &evidences);
    write_file(&project, &format!("{dir}/conferencias.md"), &reviews);
    set_status(&project, TASK, "done");
    let output = project
        .vostok()
        .args(["task", "oracle", "list"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    println!("saída com 200 itens: {} bytes", output.stdout.len());
    assert!(output.stdout.len() <= OUTPUT_LIMIT);
    let text = String::from_utf8(output.stdout).unwrap();
    let (_, rest) = text.split_once("A saída inteira está em ").unwrap();
    let (path, _) = rest.split_once(':').unwrap();
    let whole = fs::read_to_string(project.root().join(path)).unwrap();
    assert!(whole.lines().any(|line| line == "Total: 200"));
    assert_eq!(whole.matches("SPEC-001 TASK-01 EV-").count(), 200);
}

#[test]
fn accept_when_done_keeps_task_and_spec() {
    let project = judged(PRINTS, &approved_print(), "done");
    let names = [
        "status",
        "tests_result",
        "regression_result",
        "evidence_result",
    ];
    let values = || names.map(|name| field(&project, TASK, name));
    let spec = || fs::read(project.root().join(SPEC_FILE)).unwrap();
    let (before, spec_before) = (values(), spec());
    run_suggested(&project, &line_of(&list(&project, &[]), ACCEPT_LINE));
    assert_eq!(values(), before);
    assert_eq!(before[0], "done");
    assert_eq!(spec(), spec_before);
    assert_eq!(
        marks(&project, TASK),
        ["conferida oraculo", "conferida chat"]
    );
}

#[test]
fn accept_when_done_asks_the_version_only_under_the_aval() {
    let project = judged(PRINTS, &approved_print(), "done");
    let plain = ["task", "evidence", SPEC, TASK, "--reviewed", "EV-01"];
    let refused = expect(&project, &plain, 1);
    line_of(&refused, "Versão: ");
    assert_eq!(
        line_of(&refused, "Parar:"),
        "Parar: a aprovação precisa da versão mostrada ao usuário"
    );
    assert_eq!(
        line_of(&refused, "Próximo:"),
        "Próximo: vostok task oracle list SPEC-001"
    );
    assert_eq!(marks(&project, TASK), ["conferida oraculo"]);
    assert_has(&list(&project, &[]), " --version ");

    implement(&project);
    assert_lacks(&list(&project, &[]), "--version");
    expect(&project, &plain, 0);
    assert_eq!(list(&project, &[]), format!("{EMPTY}\n"));
}

#[test]
fn suggested_command_runs_as_written_when_done() {
    let project = judged(PRINTS, &two_prints(), "done");
    clone_to_quick(&project);
    for (target, shown) in [(SPEC, "SPEC-001 TASK-01"), (QUICK, QUICK)] {
        let text = list(&project, &[target]);
        let show = "Mostre cada print ao usuário antes de gravar a resposta dele.";
        let reject = "Para recusar: vostok task evidence <SPEC_ID> <TASK_ID> --rejected <EV-NN> --motivo \"<motivo do usuário>\"";
        let accept = format!(
            "{ACCEPT_LINE}{shown}: vostok task evidence {shown} --reviewed EV-01 --reviewed EV-02"
        );
        let lines: Vec<&str> = text.lines().skip(2).collect();
        assert_eq!(lines[..2], ["Total: 2", show]);
        assert!(lines[2].starts_with(&accept), "{}", lines[2]);
        assert_eq!(lines[3..], [reject]);
        run_suggested(&project, lines[2]);
        assert_eq!(list(&project, &[target]), format!("{EMPTY}\n"));
    }
}

#[test]
fn print_with_marks_has_its_own_command() {
    let marked_print = print("marcas", Some(GOOD_SCREEN)) + MUST;
    let evidences = format!("{}{marked_print}", approved_print());
    let project = judged(PRINTS, &evidences, "done");
    let text = list(&project, &[]);
    let commands: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with(ACCEPT_LINE))
        .collect();
    let base = "Para aceitar em SPEC-001 TASK-01: vostok task evidence SPEC-001 TASK-01 --reviewed";
    assert_eq!(commands.len(), 2, "{}", masked(&text));
    assert_has(commands[0], &format!("{base} EV-01 --version "));
    assert_lacks(commands[0], "EV-02");
    assert_has(commands[1], &format!("{base} EV-02 --version "));
    assert!(commands[1].ends_with(" --marcas <1:ok,2:falhou,3:na>"));
}

/// Troca a verificação por uma com print e grava a aprovação da máquina, quando pedida.
fn put_print(project: &Project, target: &str, approved: bool) {
    let dir = format!("vostok/work/tasks/{target}");
    let path = format!("{dir}/verificacao.md");
    let text = finalize_light::read(project, &path);
    write_file(
        project,
        &path,
        &format!("{text}- `tela.png` (print): tela\n  - Título: A tela\n"),
    );
    write_file(project, &format!("{dir}/evidencias/tela.png"), "PNG1");
    if approved {
        let hash = vostok::support::sha256_hex(b"PNG1");
        write_file(project, &format!("{dir}/conferencias.md"), &format!("{REVIEWS_HEAD}| EV-02 | tela.png | conferida | {hash} | 2026-12-28T10:00:00Z | oraculo | aprovada pela máquina |  |\n"));
    }
}

/// O código e as linhas do aviso de cada passo da finalização.
fn finalize_steps(targets: &[&str], id: &str, approved: bool) -> Vec<(i32, Vec<String>)> {
    let project = finalize_light::spec_with(&["done", "done"]);
    finalize_light::write_task(&project, QUICK, QUICK, "done", "");
    let state = format!("vostok/work/tasks/{QUICK}/estado.yml");
    let text = finalize_light::read(&project, &state) + "kind: quick\n";
    write_file(&project, &state, &text);
    for target in targets {
        put_print(&project, target, approved);
    }
    ["create", "validate", "build", "archive"]
        .map(|step| {
            let (code, out, _) = finalize_light::run(&project, &["finalize", step, id]);
            let warnings = out.lines().filter(|line| line.starts_with("Aviso: "));
            (code, warnings.map(str::to_string).collect())
        })
        .to_vec()
}

#[test]
fn ct28_finalize_warns_and_goes_on() {
    let spec_warning = "Aviso: 2 prints aprovados só pela máquina ainda não foram olhados: TASK-01 (EV-02), TASK-02 (EV-02). Depois de arquivar, recusar um deles pede uma spec de correção. Veja com vostok task oracle list SPEC-001.";
    let quick_warning = "Aviso: 1 print aprovado só pela máquina ainda não foi olhado: QT-001 (EV-02). Depois de arquivar, recusar um deles pede uma spec de correção. Veja com vostok task oracle list QT-001.";
    let both = ["SPEC-001/TASK-01", "SPEC-001/TASK-02"];
    for (targets, id, warning) in [
        (&both[..], SPEC, spec_warning),
        (&[QUICK][..], QUICK, quick_warning),
    ] {
        let quiet = finalize_steps(targets, id, false);
        assert_eq!(quiet, vec![(0, Vec::new()); 4]);
        let warned = finalize_steps(targets, id, true);
        let shown = |times: usize| (0, vec![warning.to_string(); times]);
        assert_eq!(warned, [shown(1), shown(1), shown(0), shown(1)]);
    }
}
