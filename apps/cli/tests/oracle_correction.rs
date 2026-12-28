//! Condução depois da recusa: o portão aponta a correção, o aval que chegou ao fim volta a valer e
//! nenhuma parada se repete sem quem a resolva (SPEC-110, RF-23, RF-25, CB-13, CT-23).

mod aval;
mod common;
mod oracle_fixture;

use std::fs;

use aval::{clear_project, conduct_grant, git_init};
use common::detail_fixture::write_file;
use common::Project;
use oracle_fixture::*;

const PRINTS: &str = "[print]";
const OTHER: &str = "TASK-02";
const QUICK: &str = "QT-001";
const QUICK_STATE: &str = "vostok/work/tasks/QT-001/estado.yml";
const SPEC_FILE: &str = "vostok/work/specs/refined/SPEC-001-x.md";
const CHILD: &str = "vostok/work/specs/refined/SPEC-001-filha-1.md";
const SIBLING: &str = "vostok/work/specs/refined/SPEC-002-filha-2.md";
const PROJECT_STATE: &str = "vostok/work/projects/PRJ-001/estado.yml";
const AUTONOMY: &str = "vostok/config/autonomy.yml";
const END: &str = "fim no ate:";
const CORRECT: &str = "Próximo: execute-task SPEC-001 TASK-01";

fn spec_text(project: &Project) -> String {
    fs::read_to_string(project.root().join(SPEC_FILE)).unwrap()
}

/// Troca o status da spec sem mexer no aval dela.
fn set_spec(project: &Project, status: &str) {
    let current = line_of(&spec_text(project), "status: ");
    replace_in(project, SPEC_FILE, &current, &format!("status: {status}"));
}

fn next(project: &Project, id: &str) -> String {
    let output = project.vostok().args(["conduct", "next", id]).output();
    let text = String::from_utf8(output.unwrap().stdout).unwrap();
    println!("\n$ vostok conduct next {id}\n{}", masked(&text));
    text
}

fn judge(project: &Project) {
    ahead(project, 0);
    assert_eq!(marks(project, TASK), ["conferida oraculo"]);
    set_status(project, TASK, "done");
    git_init(project);
}

/// A TASK-01 concluída sob o aval da spec, já `implemented`.
fn implemented() -> Project {
    let project = under_aval(PRINTS, COORDINATOR, &approved_print());
    judge(&project);
    set_spec(&project, "implemented");
    project
}

/// Grava o fim do aval, como a condução faz ao chegar ao destino.
fn record_end(project: &Project) {
    next(project, SPEC);
    assert_has(&spec_text(project), END);
}

fn change_the_rule(project: &Project) {
    let (from, to) = ("evidence_review: coordenador", "evidence_review: usuario");
    replace_in(project, AUTONOMY, from, to);
}

fn limited() -> Project {
    let project = marked(PRINTS, COORDINATOR, &approved_print());
    replace_in(
        &project,
        AUTONOMY,
        "\nmax_decisions: 0\n",
        "\nmax_decisions: 1\n",
    );
    grant(&project);
    judge(&project);
    let decision = "| # | Data | Decisão |\n|---|---|---|\n| 1 | 2999-01-01T00:00:00Z | x |\n";
    write_file(&project, "vostok/work/decisoes/SPEC-001.md", decision);
    set_spec(&project, "implemented");
    project
}

/// O aval até `planned`, já no fim gravado, com a spec levada depois a `implemented`.
fn ended_at_planned() -> Project {
    let project = implemented();
    revoke(&project);
    set_spec(&project, "approved");
    conduct_grant(&project, SPEC, "planned");
    set_spec(&project, "implemented");
    record_end(&project);
    project
}

/// O projeto com o aval de cada linha da tabela, antes da recusa.
fn with_aval(kind: &str) -> Project {
    if kind == "limite atingido" {
        return limited();
    }
    if kind == "fim gravado em planned" {
        return ended_at_planned();
    }
    let project = implemented();
    match kind {
        "ativo" => set_spec(&project, "planned"),
        "fim não gravado" => {}
        "fim gravado" => record_end(&project),
        "revogado" => revoke(&project),
        "regra alterada" => change_the_rule(&project),
        "fim gravado e regra alterada" => {
            record_end(&project);
            change_the_rule(&project);
        }
        "nenhum" => {
            aval::write_spec(&project, SPEC, "implemented");
        }
        other => panic!("aval desconhecido: {other}"),
    }
    project
}

/// Aval da spec antes da recusa | código do `run` | linha dos dois comandos depois dela.
const TABLE: &str = "\
ativo                        | 3 | Próximo: execute-task SPEC-001 TASK-01
fim não gravado              | 3 | Próximo: execute-task SPEC-001 TASK-01
fim gravado                  | 3 | Próximo: execute-task SPEC-001 TASK-01
fim gravado em planned       | 0 | Parar: o aval de SPEC-001 terminou: a SPEC-001 chegou a implemented
revogado                     | 1 | Parar: o aval de SPEC-001 foi revogado
regra alterada               | 1 | Parar: a regra de confiança mudou desde o aval de SPEC-001
fim gravado e regra alterada | 1 | Parar: a regra de confiança mudou desde o aval de SPEC-001
limite atingido              | 4 | Parar: o aval de SPEC-001 chegou ao limite de decisões
nenhum                       | 1 | Parar: SPEC-001 não está sob o aval";

#[track_caller]
fn check(line: &str) {
    let cells: Vec<&str> = line.split('|').map(str::trim).collect();
    let [kind, code, expected] = cells[..] else {
        panic!("linha fora do formato: {line}");
    };
    let refused = || {
        let project = with_aval(kind);
        reject(&project, "EV-01");
        assert_eq!(line_of(&spec_text(&project), "status: "), "status: planned");
        project
    };
    let shown = next(&refused(), SPEC);
    assert!(
        shown.lines().any(|text| text == expected),
        "{line}\n{shown}"
    );
    let project = refused();
    let shown = expect(&project, &["conduct", "run", SPEC], code.parse().unwrap());
    assert!(
        shown.lines().any(|text| text.starts_with(expected)),
        "{line}\n{shown}"
    );
}

#[test]
fn every_aval_has_the_written_next_step() {
    TABLE.lines().for_each(check);
    reopened_with_a_free_task();
    for other in ["blocked", "awaiting_review"] {
        reopened_with_a_waiting_task(other);
    }
    task_avals_come_back(false);
    task_avals_come_back(true);
}

/// A tarefa livre anda antes; depois dela, a correção.
fn reopened_with_a_free_task() {
    let project = implemented();
    add_task(&project, OTHER, true, &text());
    set_status(&project, OTHER, "approved");
    set_wave(&project, OTHER, 1);
    reject(&project, "EV-01");
    assert_next(&project, SPEC, "Próximo: execute-task SPEC-001 onda 1");
    let run = expect(&project, &["conduct", "run", SPEC], STOP_AGENT);
    assert_has(&line_of(&run, "Próximo:"), "execute-task SPEC-001 onda 1");
    set_status(&project, OTHER, "done");
    aval::commit_all(&project);
    assert_next(&project, SPEC, CORRECT);
}

/// A correção anda antes; depois dela, a parada da outra tarefa.
fn reopened_with_a_waiting_task(other: &str) {
    let project = implemented();
    add_task(&project, OTHER, true, &video());
    put_evidence(&project, OTHER, "demo.webm", "PNG1");
    set_status(&project, OTHER, other);
    set_wave(&project, OTHER, 1);
    reject(&project, "EV-01");
    assert_next(&project, SPEC, CORRECT);
    let run = expect(&project, &["conduct", "run", SPEC], STOP_AGENT);
    assert_has(&line_of(&run, "Próximo:"), "execute-task SPEC-001 TASK-01");
    set_status(&project, TASK, "done");
    aval::commit_all(&project);
    assert_has(&line_of(&next(&project, SPEC), "Parar:"), OTHER);
}

/// Aval só da tarefa ou da avulsa, até `done`, com o fim gravado ou não.
fn task_avals_come_back(recorded: bool) {
    let spec_task = marked(PRINTS, COORDINATOR, &approved_print());
    conduct_grant(&spec_task, "SPEC-001/TASK-01", "done");
    judge(&spec_task);
    let quick = under_aval(PRINTS, COORDINATOR, &approved_print());
    judge(&quick);
    move_to_quick(&quick);
    conduct_grant(&quick, QUICK, "done");
    replace_in(&quick, QUICK_STATE, "status: in_progress", "status: done");
    aval::commit_all(&quick);
    let state = format!("{}/estado.yml", folder(TASK));
    for (project, id, shown, state) in [
        (
            spec_task,
            "SPEC-001/TASK-01",
            "SPEC-001 TASK-01",
            state.as_str(),
        ),
        (quick, QUICK, QUICK, QUICK_STATE),
    ] {
        let read = || fs::read_to_string(project.root().join(state)).unwrap();
        if recorded {
            next(&project, id);
            assert_has(&read(), END);
        }
        let refuse = format!("task evidence {shown} --rejected EV-01 --motivo cor");
        let refuse: Vec<&str> = refuse.split_whitespace().collect();
        expect(&project, &refuse, 0);
        assert_lacks(&read(), END);
        let expected = format!("Próximo: execute-task {shown}");
        assert_next(&project, id, &expected);
        let run = expect(&project, &["conduct", "run", id], STOP_AGENT);
        assert_has(&line_of(&run, "Próximo:"), &expected);
    }
}

/// Leva a TASK-01, com as evidências e as conferências, para a avulsa em execução.
fn move_to_quick(project: &Project) {
    let (from, to) = (folder(TASK), "vostok/work/tasks/QT-001");
    let root = project.root();
    fs::rename(root.join(from), root.join(to)).unwrap();
    let ids = ("id: TASK-01\nspec: SPEC-001\n", "id: QT-001\nkind: quick\n");
    replace_in(project, QUICK_STATE, ids.0, ids.1);
    replace_in(project, QUICK_STATE, "status: done", "status: in_progress");
}

#[test]
fn ct23_new_print_waits_for_the_user() {
    let project = implemented();
    reject(&project, "EV-01");
    write_file(&project, IMAGE, "PNG2");
    ahead(&project, 0);
    assert_eq!(
        marks(&project, TASK),
        ["conferida oraculo", "recusada chat"]
    );
    assert_eq!(status(&project, TASK), "awaiting_review");
    let stop =
        "Parar: aguardando conferência do usuário: TASK-01 (EV-01, recusada antes pelo usuário)";
    assert_next(&project, SPEC, stop);
}

#[test]
fn same_image_ends_in_the_brake() {
    for generated in [false, true] {
        repeated_run_calls_the_user(generated);
    }
}

/// Repete o `conduct run` sem corrigir a imagem, com ou sem gerá-la de novo antes de cada um.
fn repeated_run_calls_the_user(generated: bool) {
    let project = implemented();
    reject(&project, "EV-01");
    let mut codes = Vec::new();
    let mut last = String::new();
    while codes.last() != Some(&STOP_USER) && codes.len() < 6 {
        if generated {
            ahead(&project, 0);
            // a mesma imagem não tira a recusa
            assert_eq!(field(&project, TASK, "rejected_evidences"), "[tela.png]");
        }
        let output = project
            .vostok()
            .args(["conduct", "run", SPEC])
            .output()
            .unwrap();
        codes.push(output.status.code().unwrap());
        last = String::from_utf8(output.stdout).unwrap();
        println!("$ vostok conduct run {SPEC}\n{}", masked(&last));
    }
    if !generated {
        assert_eq!(codes.first(), Some(&STOP_AGENT));
    }
    assert_eq!(codes.last(), Some(&STOP_USER), "{codes:?}");
    if generated {
        let stop = "Parar: aguardando conferência do usuário: TASK-01 (EV-01, recusada antes pelo usuário)";
        assert_eq!(line_of(&last, "Parar:"), stop);
    } else {
        let brake = "Próximo: parar-e-perguntar SPEC-001";
        assert_eq!(line_of(&last, "Próximo:"), brake);
    }
    expect(&project, &["conduct", "run", SPEC], STOP_USER);
}

/// Projeto sob o aval, com a SPEC-001 e a tarefa dela concluídas.
fn delivered_project() -> Project {
    let project = marked(PRINTS, COORDINATOR, &approved_print());
    fs::remove_file(project.root().join(SPEC_FILE)).unwrap();
    clear_project(&project);
    conduct_grant(&project, "PRJ-001", "implemented");
    set_child(&project, CHILD, "refined", "planned");
    judge(&project);
    set_child(&project, CHILD, "planned", "implemented");
    set_child(&project, SIBLING, "approved", "implemented");
    project
}

fn set_child(project: &Project, file: &str, from: &str, to: &str) {
    let (from, to) = (format!("status: {from}"), format!("status: {to}"));
    replace_in(project, file, &from, &to);
}

fn text_of(project: &Project, file: &str) -> String {
    fs::read_to_string(project.root().join(file)).unwrap()
}

/// O fim fica gravado no aval da spec filha; o do projeto segue ativo.
#[test]
fn project_aval_reaches_the_correction() {
    let project = delivered_project();
    next(&project, SPEC);
    assert_has(&text_of(&project, CHILD), END);
    reject(&project, "EV-01");
    assert_lacks(&text_of(&project, CHILD), END);
    assert_next(&project, "PRJ-001", CORRECT);
    let run = expect(&project, &["conduct", "run", "PRJ-001"], STOP_AGENT);
    assert_has(&line_of(&run, "Próximo:"), "execute-task SPEC-001 TASK-01");
}

/// O fim que não é o destino (aqui, a correlação mudou) não volta com a reabertura.
#[test]
fn project_aval_ended_by_a_change_stays_ended() {
    let project = delivered_project();
    let correlation = "vostok/work/projects/PRJ-001/correlacao.md";
    let text = text_of(&project, correlation);
    write_file(&project, correlation, &format!("{text}\nOutra linha.\n"));
    next(&project, "PRJ-001");
    assert_has(&text_of(&project, PROJECT_STATE), END);
    write_file(&project, correlation, &text);
    let ended =
        [PROJECT_STATE, CHILD].map(|file| line_of(&text_of(&project, file), "  revogado_motivo:"));
    reject(&project, "EV-01");
    assert_eq!(field(&project, TASK, "status"), "in_progress");
    let kept =
        [PROJECT_STATE, CHILD].map(|file| line_of(&text_of(&project, file), "  revogado_motivo:"));
    assert_eq!(kept, ended);
    assert_has(
        &line_of(&next(&project, "PRJ-001"), "Parar:"),
        "correlacao.md mudou",
    );
}
