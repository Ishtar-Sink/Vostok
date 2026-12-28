//! Afrouxamento pelo oráculo efetivo e a definição mudada no `task advance` (SPEC-110, TASK-05).

mod aval;
mod common;

use common::closing::{self, record, state, PASSING};
use common::detail_fixture::write_file;
use common::task_format::set_format;
use common::Project;

const SPEC: &str = "SPEC-001";
const TASK: &str = "TASK-01";
const FOLDER: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const EXPLAINED: &str = "  - Título: A soma passa\n  - Prova: a soma dá certo.\n  - Cobre: RF-01\n";
const PROMISE: &str = "  - Trecho: `soma pronta`\n  - Falha: se aparecer `quebrou`.\n";
const TEXT_ITEM: &str = "- `log.txt` (automática): `cat saida.txt`\n";
const PRINT_ITEM: &str = "- `tela.png` (print): `cp saida.txt \"$VOSTOK_EVIDENCE/tela.png\"`\n";
const MANUAL_ITEM: &str = "- `conferencia.txt` (manual): ver o resultado\n";
const HUMAN: &str = "  - Oráculo: humano\n";
const STRUCTURE: &str = "  - Oráculo: estrutura\n";
const RECORD: [&str; 6] = ["task", "adjust", "record", SPEC, TASK, "troca a prova"];
const TO_HUMAN: &str = "o Oráculo passou a humano";
const APPROVED: &str = "vostok/work/tasks/SPEC-001/TASK-01/evidencias/oraculos/aprovado.json";

fn item(head: &str, oracle: &str) -> String {
    format!("{head}{EXPLAINED}{PROMISE}{oracle}")
}

/// Tira da saída impressa os textos que o baseline da tarefa leria como falha.
fn masked(text: &str) -> String {
    text.replace("FAILED", "<falha>")
        .replace("Error", "<erro>")
        .replace("error", "<erro>")
}

fn vostok(project: &Project, args: &[&str]) -> (i32, String) {
    let output = project.vostok().args(args).output().unwrap();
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
    let (actual, text) = vostok(project, args);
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

fn read(project: &Project, path: &str) -> String {
    std::fs::read_to_string(project.root().join(path)).unwrap_or_else(|_| panic!("sem {path}"))
}

fn write_verification(project: &Project, evidences: &str) {
    write_file(
        project,
        &format!("{FOLDER}/verificacao.md"),
        &format!("### Baseline\n\n- `true`\n\n### Verificação\n\n{PASSING}\n\n### Evidências\n\n{evidences}"),
    );
}

/// Tarefa marcada, aprovada com as evidências dadas e em execução.
fn running_task(evidences: &str) -> Project {
    let project = closing::project("[manual]");
    closing::add(&project, TASK, PASSING);
    set_format(&project, "SPEC-001/TASK-01", true);
    let marked = format!("{}oracle: 1\n", state(&project, TASK));
    write_file(&project, &format!("{FOLDER}/estado.yml"), &marked);
    write_verification(&project, evidences);
    write_file(&project, "saida.txt", "soma pronta\n");
    closing::approve(&project, TASK);
    expect(&project, &["task", "start", SPEC, TASK], 0);
    project
}

fn under_aval(evidences: &str) -> Project {
    let project = running_task(evidences);
    aval::write_spec(&project, SPEC, "planned");
    aval::spec_grant(&project, SPEC, "implemented");
    project
}

#[track_caller]
fn assert_refused(project: &Project, expected: &str) {
    let text = expect(project, &RECORD, 1);
    assert_has(&text, "o ajuste afrouxa a prova aprovada");
    assert_has(&text, expected);
    assert!(!record(project, TASK).contains("troca a prova"));
}

#[test]
fn changing_to_print_is_a_weakening() {
    let project = under_aval(&item(TEXT_ITEM, ""));
    let print = TEXT_ITEM.replace("(automática)", "(print)");
    write_verification(&project, &item(&print, ""));
    assert_refused(&project, &format!("- log.txt: {TO_HUMAN}"));
}

#[test]
fn removing_the_structure_oracle_is_a_weakening() {
    let project = under_aval(&item(PRINT_ITEM, STRUCTURE));
    write_verification(&project, &item(PRINT_ITEM, ""));
    assert_refused(&project, &format!("- tela.png: {TO_HUMAN}"));
}

#[test]
fn tightening_the_kind_is_accepted() {
    let project = under_aval(&item(TEXT_ITEM, HUMAN));
    write_verification(&project, &item(TEXT_ITEM, ""));
    expect(&project, &RECORD, 0);
    let history = record(&project, TASK);
    assert_has(&history, "troca a prova");
    assert!(!history.contains("afrouxamento autorizado"));
}

#[test]
fn advance_shows_the_changed_definition() {
    let evidences = format!("{}{}", item(TEXT_ITEM, ""), item(MANUAL_ITEM, ""));
    let project = running_task(&evidences);
    write_file(
        &project,
        &format!("{FOLDER}/entrega.md"),
        "## O que foi executado\n\nUm.\n\n## Problemas encontrados\n\nNenhum.\n\n## Como interpretar as evidências\n\nLeia.\n",
    );
    write_file(
        &project,
        &format!("{FOLDER}/evidencias/conferencia.txt"),
        "soma pronta\n",
    );
    for step in ["tests", "regression", "evidence"] {
        vostok(&project, &["task", step, SPEC, TASK]);
    }
    assert_has(&state(&project, TASK), "evidence_result: pending");
    let weakened = evidences.replacen("`soma pronta`", "`soma`", 1);
    write_verification(&project, &weakened);
    let (code, text) = vostok(&project, &["task", "advance", SPEC, TASK]);
    assert_ne!(code, 0, "{}", masked(&text));
    assert_has(&text, "a definição dos oráculos mudou desde a aprovação");
    assert_has(&text, "Próximo: vostok task adjust record SPEC-001 TASK-01");
}

/// Linhas e colunas da tabela, nesta ordem.
const VARIANTS: [&str; 8] = [
    "texto",
    "diff",
    "print",
    "estrutura",
    "imagem",
    "testes",
    "humano",
    "manual",
];

/// Aprovado na linha, atual na coluna: `A` o ajuste passa, `R` é recusado como afrouxamento.
/// Escrita à mão: `texto`, `diff`, `estrutura` e `testes` a máquina sempre confere; `print` e
/// `imagem` sem `Oráculo:`, só com acompanhante; `humano` e `manual`, nunca.
const EXPECTED: [&str; 8] = [
    // texto, diff, print, estrutura, imagem, testes, humano, manual
    "AARARARR", // texto
    "AARARARR", // diff
    "AAAAAARR", // print
    "AARARARR", // estrutura
    "RRAAAARR", // imagem
    "RRRRRARR", // testes: retirar o teste citado já afrouxa
    "AAAAAAAA", // humano
    "AAAAAAAA", // manual
];

/// A imagem automática só existe com nome de imagem, e texto e diff só sem ele: entre os dois o
/// arquivo troca de nome, e a evidência aprovada sai.
fn file_for(variant: &str, other: &str) -> &'static str {
    let textual = ["texto", "diff"].contains(&variant);
    let image = variant == "imagem" || (other == "imagem" && !["texto", "diff"].contains(&variant));
    if image && !textual {
        "tela.png"
    } else {
        "log.txt"
    }
}

fn variant_item(variant: &str, file: &str) -> String {
    let (kind, extra) = match variant {
        "texto" | "imagem" => ("automática", ""),
        "diff" => ("diff", ""),
        "print" => ("print", ""),
        "estrutura" => ("print", STRUCTURE),
        "testes" => ("automática", "  - Testes: `soma`\n"),
        "humano" => ("automática", HUMAN),
        "manual" => ("manual", ""),
        other => panic!("variante desconhecida: {other}"),
    };
    let command = if kind == "manual" {
        "ver o resultado"
    } else {
        "`cat saida.txt`"
    };
    item(&format!("- `{file}` ({kind}): {command}\n"), extra)
}

#[test]
fn every_kind_change_is_judged() {
    let mut projects = std::collections::HashMap::new();
    let mut wrong = Vec::new();
    for (row, approved) in VARIANTS.iter().enumerate() {
        for (column, current) in VARIANTS.iter().enumerate() {
            let file = file_for(approved, current);
            let (project, frozen, saved) = projects.entry((row, file)).or_insert_with(|| {
                let project = under_aval(&variant_item(approved, file));
                let frozen = read(&project, APPROVED);
                let saved = [state(&project, TASK), record(&project, TASK)];
                (project, frozen, saved)
            });
            write_file(project, APPROVED, frozen);
            write_file(project, &format!("{FOLDER}/estado.yml"), &saved[0]);
            write_file(project, &format!("{FOLDER}/registro.md"), &saved[1]);
            write_verification(project, &variant_item(current, file_for(current, approved)));
            let (code, text) = vostok(project, &RECORD);
            let got = match code {
                0 => 'A',
                _ if text.contains("o ajuste afrouxa a prova aprovada") => 'R',
                _ => panic!("{approved} -> {current}: {}", masked(&text)),
            };
            let expected = EXPECTED[row].as_bytes()[column] as char;
            if got != expected {
                wrong.push(format!(
                    "{approved} -> {current}: esperado {expected}, veio {got}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
