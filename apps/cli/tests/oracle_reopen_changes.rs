//! Segunda conclusão da tarefa reaberta depois do commit da primeira entrega: o `mudancas.json` soma
//! as duas, e o commit da correção leva só o que ela mudou (SPEC-110, RF-23, RF-24).

mod aval;
mod common;
mod oracle_fixture;

use std::fs;
use std::process::Command;

use common::code_review::{shown, NO_FINDINGS};
use common::detail_fixture::{task_file, write_file};
use common::Project;
use oracle_fixture::*;
use serde_json::Value;

const FILES: [&str; 3] = ["a.txt", "b.txt", "c.txt"];
const BASE: &str = "um\ndois\ntres\n";
/// Antes de qualquer conclusão: a proposta de commit compara as datas em segundos.
const PAST: &str = "2026-01-01T00:00:00Z";
const ADVANCE: [&str; 4] = ["task", "advance", SPEC, TASK];

fn git(project: &Project, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(project.root())
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_AUTHOR_DATE", PAST)
        .env("GIT_COMMITTER_DATE", PAST)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

fn commit(project: &Project) {
    git(project, &["add", "-A"]);
    git(project, &["commit", "-qm", "x"]);
}

/// A TASK-01 concluída com `a.txt` e `b.txt` mudados, a entrega commitada e o print recusado depois.
fn refused_after_the_commit() -> Project {
    let project = marked("[print]", COORDINATOR, &approved_print());
    let own = format!("- `{TASK}.txt` (criar): arquivo novo.\n");
    let listed = FILES.map(|name| {
        write_file(&project, name, BASE);
        format!("- `{name}` (alterar): muda.\n")
    });
    let steps = format!("{}/execucao.md", folder(TASK));
    replace_in(&project, &steps, &own, &listed.concat());
    // a imagem muda sem ser arquivo da entrega
    write_file(&project, ".gitignore", &format!("{IMAGE}\n"));
    git(&project, &["init", "-q", "-b", "main"]);
    commit(&project);
    expect(&project, &["commit", "check"], 0);
    grant(&project);
    expect(&project, &["task", "baseline", SPEC, TASK], 0);
    write_file(&project, "a.txt", "um\nDOIS\ntres\n");
    write_file(&project, "b.txt", "um\ndois\ntres\nquatro\n");
    ahead(&project, 0);
    expect(&project, &["task", "mark-criteria", SPEC, TASK, "1"], 0);
    conclude(&project);
    assert_eq!(paths(&changes(&project)), ["a.txt", "b.txt"]);
    commit(&project);
    reject(&project, "EV-01");
    assert_eq!(status(&project, TASK), "in_progress");
    project
}

/// Avança até `done`, gravando a revisão do código sem achados na rodada pedida.
#[track_caller]
fn conclude(project: &Project) {
    let (code, text, _) = shown(project, &ADVANCE, None);
    if code != 0 {
        let (_, round) = text.split_once("--rodada ").expect("rodada pedida");
        let round = round.split([',', ' ']).next().unwrap();
        let mut record = vec!["review", "record", "diff", SPEC, TASK];
        record.extend(["--persona", "revisor", "--rodada", round]);
        assert_eq!(shown(project, &record, Some(NO_FINDINGS)).0, 0);
        expect(project, &ADVANCE, 0);
    }
    assert_eq!(status(project, TASK), "done");
}

/// Gera a imagem nova, aceita e avança a tarefa até `done`.
fn finish_the_correction(project: &Project) {
    write_file(project, IMAGE, "PNG2");
    ahead(project, 0);
    accept(project, "EV-01");
    conclude(project);
    let spec = project.harness().join("work/specs/refined/SPEC-001-x.md");
    let text = fs::read_to_string(spec).unwrap();
    assert_eq!(line_of(&text, "status: "), "status: implemented");
}

fn changes(project: &Project) -> Value {
    let text = task_file(project, TASK, "mudancas.json");
    println!("mudancas.json:\n{}", masked(&text));
    serde_json::from_str(&text).unwrap()
}

fn paths(report: &Value) -> Vec<&str> {
    let files = report["files"].as_array().unwrap();
    files
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect()
}

fn entry<'a>(report: &'a Value, path: &str) -> &'a Value {
    let files = report["files"].as_array().unwrap();
    files.iter().find(|file| file["path"] == path).unwrap()
}

/// A entrada anterior com a marca de que veio da primeira entrega.
fn as_earlier(file: &Value) -> Value {
    let mut file = file.clone();
    file["earlier"] = Value::Bool(true);
    file
}

/// Os totais são a soma das entradas.
#[track_caller]
fn assert_totals(report: &Value, added: u64, removed: u64) {
    assert_eq!(report["added"], added);
    assert_eq!(report["removed"], removed);
    assert_eq!(report["frozen"], true);
    assert_eq!(report["reason"], Value::Null);
}

/// Linhas `- <arquivo>` da proposta de commit da spec.
fn proposed(project: &Project) -> Vec<String> {
    let text = expect(project, &["task", "commit", "propose", SPEC], 4);
    text.lines()
        .take_while(|line| *line != "Fora da proposta:")
        .filter_map(|line| line.strip_prefix("- "))
        .map(str::to_string)
        .collect()
}

#[test]
fn reopened_task_finishes_again() {
    let project = refused_after_the_commit();
    let first = changes(&project);
    write_file(&project, "c.txt", "um\ndois\nTRES\n");
    finish_the_correction(&project);
    let second = changes(&project);
    assert_eq!(paths(&second), FILES);
    for name in ["a.txt", "b.txt"] {
        assert_eq!(entry(&second, name), &as_earlier(entry(&first, name)));
    }
    let correction = entry(&second, "c.txt");
    assert_eq!(
        (&correction["added"], &correction["removed"]),
        (&1.into(), &1.into())
    );
    assert_eq!(correction.get("earlier"), None);
    assert_eq!(second["base"], first["base"]);
    assert_totals(&second, 3, 2);
}

#[test]
fn correction_without_file_change_keeps_the_first_delivery() {
    let project = refused_after_the_commit();
    let first = changes(&project);
    finish_the_correction(&project);
    let second = changes(&project);
    let expected: Vec<Value> = first["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(as_earlier)
        .collect();
    assert_eq!(second["files"], Value::Array(expected));
    assert_totals(&second, 2, 1);
}

#[test]
fn file_in_both_deliveries_uses_the_new_diff() {
    let project = refused_after_the_commit();
    write_file(&project, "a.txt", "um\nDOIS\nTRES\n");
    finish_the_correction(&project);
    let second = changes(&project);
    assert_eq!(paths(&second), ["a.txt", "b.txt"]);
    let file = entry(&second, "a.txt");
    assert_eq!((&file["added"], &file["removed"]), (&2.into(), &2.into()));
    assert_eq!(file.get("earlier"), None);
    let hunks = file["hunks"].to_string();
    for line in ["DOIS", "TRES", "dois", "tres"] {
        assert_has(&hunks, line);
    }
    assert_totals(&second, 3, 2);
}

#[test]
fn reverted_file_has_no_diff_and_is_committed() {
    let project = refused_after_the_commit();
    write_file(&project, "a.txt", BASE);
    finish_the_correction(&project);
    let second = changes(&project);
    let file = entry(&second, "a.txt");
    assert_eq!((&file["added"], &file["removed"]), (&0.into(), &0.into()));
    assert_eq!(file["hunks"], Value::Array(Vec::new()));
    assert_eq!(file.get("earlier"), None);
    assert_totals(&second, 1, 0);
    assert_eq!(proposed(&project), ["a.txt"]);
}

#[test]
fn second_commit_leaves_the_first_delivery_out() {
    let project = refused_after_the_commit();
    write_file(&project, "c.txt", "um\ndois\nTRES\n");
    finish_the_correction(&project);
    // outra tarefa mexe depois no arquivo da primeira entrega
    write_file(&project, "a.txt", "um\nDOIS\ntres\noutra\n");
    assert_eq!(proposed(&project), ["c.txt"]);
}
