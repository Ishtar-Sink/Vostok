//! Tarefas marcadas, evidências de cada tipo e aval, para os testes de quem confere cada evidência
//! (SPEC-110, TASK-06).

#![allow(dead_code)]

use std::fs;

use crate::aval::{conduct_grant, set_task_status, write_spec};
use crate::common::closing::{self, checked_ahead, PASSING};
use crate::common::detail_fixture::{task_file, write_file};
use crate::common::task_format::set_format;
use crate::common::Project;

pub const SPEC: &str = "SPEC-001";
pub const TASK: &str = "TASK-01";
pub const COORDINATOR: &str = "coordenador";
pub const USER: &str = "usuario";
/// Fonte do acompanhante com o `Trecho` do print e outra sem ele.
pub const GOOD_SCREEN: &str = "tela-certa.txt";
pub const WRONG_SCREEN: &str = "tela-errada.txt";
pub const IMAGE: &str = "imagem.txt";
pub const RIGHT_SCREEN: &str = "arvore: |\n  - heading \"Spec\"\ntexto: |\n  Spec cancelada\n";
pub const OTHER_TREE: &str = "arvore: |\n  - heading \"Outra\"\ntexto: |\n  Spec cancelada\n";
/// Código de `Parar:` do agente e do usuário.
pub const STOP_AGENT: i32 = 3;
pub const STOP_USER: i32 = 4;

const AUTONOMY: &str = "vostok/config/autonomy.yml";
const EXPLAINED: &str =
    "  - Título: O resultado\n  - Prova: o resultado aparece.\n  - Cobre: RF-01\n";
const DELIVERY: &str = "## O que foi executado\n\nUm.\n\n## Problemas encontrados\n\nNenhum.\n\n## Como interpretar as evidências\n\nLeia.\n";
/// Uma decisão posterior a qualquer aval, que atinge o limite de uma.
const FUTURE_DECISION: &str =
    "| # | Data | Decisão |\n|---|---|---|\n| 1 | 2999-01-01T00:00:00Z | x |\n";

/// Print que copia a imagem e, quando há tela, o acompanhante depois dela.
pub fn print(name: &str, screen: Option<&str>) -> String {
    let companion = screen.map_or(String::new(), |screen| {
        format!("; cp {screen} \"$VOSTOK_EVIDENCE/{name}.estrutura.yml\"")
    });
    format!(
        "- `{name}.png` (print): `cp {IMAGE} \"$VOSTOK_EVIDENCE/{name}.png\"{companion}`\n{EXPLAINED}  - Trecho: `Spec cancelada`\n"
    )
}

pub fn approved_print() -> String {
    print("tela", Some(GOOD_SCREEN))
}

pub fn refused_print() -> String {
    print("tela", Some(WRONG_SCREEN))
}

pub fn text() -> String {
    format!("- `log.txt` (automática): `cat saida.txt`\n{EXPLAINED}  - Trecho: `soma pronta`\n")
}

pub fn video() -> String {
    format!(
        "- `demo.webm` (print): `cp {IMAGE} \"$VOSTOK_EVIDENCE/demo.webm\"`\n{EXPLAINED}  - Trecho: `Spec cancelada`\n"
    )
}

pub fn manual(name: &str) -> String {
    format!("- `{name}` (manual): foto do aparelho\n{EXPLAINED}  - Trecho: `aparelho`\n")
}

/// Print sem acompanhante de tela, que a máquina não decide.
pub fn bare_print() -> String {
    print("tela", None)
}

/// Projeto com a spec planejada, os tipos que pedem conferência e quem confere sob o aval.
pub fn project(kinds: &str, review: &str) -> Project {
    let project = closing::project(kinds);
    write_spec(&project, SPEC, "planned");
    for (name, content) in [
        (IMAGE, "PNG1"),
        (GOOD_SCREEN, RIGHT_SCREEN),
        (WRONG_SCREEN, "arvore: |\ntexto: |\n  Algo deu errado\n"),
        ("saida.txt", "soma pronta\n"),
    ] {
        write_file(&project, name, content);
    }
    // antes do aval: depois dele, a regra mudada para o aval
    replace_in(
        &project,
        AUTONOMY,
        "\nevidence_review: usuario\n",
        &format!("\nevidence_review: {review}\n"),
    );
    project
}

#[track_caller]
pub fn replace_in(project: &Project, path: &str, from: &str, to: &str) {
    let text = fs::read_to_string(project.root().join(path)).unwrap();
    assert!(text.contains(from), "falta {from:?} em {path}");
    write_file(project, path, &text.replacen(from, to, 1));
}

pub fn folder(id: &str) -> String {
    format!("vostok/work/tasks/{SPEC}/{id}")
}

/// Tarefa do formato novo, em execução, que muda um arquivo só dela.
pub fn add_task(project: &Project, id: &str, marked: bool, evidences: &str) {
    closing::add(project, id, PASSING);
    set_format(project, &format!("{SPEC}/{id}"), true);
    let mark = if marked { "oracle: 1\n" } else { "" };
    let state = task_file(project, id, "estado.yml");
    let running = state.replace("status: pending", "status: in_progress");
    let dir = folder(id);
    write_file(
        project,
        &format!("{dir}/estado.yml"),
        &format!("{running}{mark}"),
    );
    write_file(project, &format!("{dir}/entrega.md"), DELIVERY);
    write_file(
        project,
        &format!("{dir}/verificacao.md"),
        &format!("### Baseline\n\n- `true`\n\n### Verificação\n\n{PASSING}\n\n### Evidências\n\n{evidences}"),
    );
    replace_in(
        project,
        &format!("{dir}/execucao.md"),
        "`novo.txt`",
        &format!("`{id}.txt`"),
    );
}

/// Projeto com a TASK-01 marcada e em execução, ainda sem aval.
pub fn marked(kinds: &str, review: &str, evidences: &str) -> Project {
    let project = project(kinds, review);
    add_task(&project, TASK, true, evidences);
    project
}

/// Como `marked`, já sob o aval da spec.
pub fn under_aval(kinds: &str, review: &str, evidences: &str) -> Project {
    let project = marked(kinds, review, evidences);
    grant(&project);
    project
}

pub fn grant(project: &Project) {
    conduct_grant(project, SPEC, "implemented");
}

/// Aval dado com o limite de decisões já atingido: ele fica parado.
pub fn grant_stopped(project: &Project) {
    replace_in(
        project,
        AUTONOMY,
        "\nmax_decisions: 0\n",
        "\nmax_decisions: 1\n",
    );
    let log = format!("vostok/work/decisoes/{SPEC}.md");
    write_file(project, &log, FUTURE_DECISION);
    grant(project);
}

pub fn revoke(project: &Project) {
    let args = ["spec", "autonomy", "revoke", SPEC, "--motivo", "pare"];
    expect(project, &args, 0);
}

/// Tira da saída impressa os textos que o baseline da tarefa leria como falha.
pub fn masked(text: &str) -> String {
    text.replace("FAILED", "<falha>")
        .replace("Error", "<erro>")
        .replace("error", "<erro>")
}

fn output_of(command: &mut assert_cmd::Command, label: &str) -> (i32, String) {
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
pub fn expect(project: &Project, args: &[&str], code: i32) -> String {
    let (actual, text) = output_of(project.vostok().args(args), &args.join(" "));
    assert_eq!(actual, code, "{args:?}\n{}", masked(&text));
    text
}

/// `task check` e a geração antecipada da tarefa, com o código esperado.
#[track_caller]
pub fn ahead_of(project: &Project, id: &str, code: i32) -> String {
    let label = format!("task evidence {SPEC} {id} --antecipada");
    let (actual, text) = output_of(&mut checked_ahead(project, SPEC, id), &label);
    assert_eq!(actual, code, "{}", masked(&text));
    text
}

#[track_caller]
pub fn ahead(project: &Project, code: i32) -> String {
    ahead_of(project, TASK, code)
}

/// Baseline, testes, regressão e a geração da finalização; devolve a saída da geração.
#[track_caller]
pub fn finalize_evidences(project: &Project) -> String {
    expect(project, &["task", "baseline", SPEC, TASK], 0);
    expect(project, &["task", "tests", SPEC, TASK], 0);
    expect(project, &["task", "regression", SPEC, TASK], 0);
    expect(project, &["task", "evidence", SPEC, TASK], 0)
}

/// Baseline e geração antecipada: o baseline só é coletado antes da geração, com a tarefa em execução.
#[track_caller]
pub fn baselined_ahead(project: &Project) -> String {
    expect(project, &["task", "baseline", SPEC, TASK], 0);
    ahead(project, 0)
}

/// Recusa do usuário, pelo chat.
#[track_caller]
pub fn reject(project: &Project, id: &str) {
    let mut args = vec!["task", "evidence", SPEC, TASK];
    args.extend(["--rejected", id, "--motivo", "cor errada"]);
    expect(project, &args, 0);
}

/// Aceite do usuário, pelo chat, com a versão mostrada a ele.
#[track_caller]
pub fn accept(project: &Project, id: &str) {
    let shown = expect(project, &["task", "reviews", SPEC, TASK], 0);
    let version = line_of(&shown, "Versão: ");
    let version = version.split_whitespace().nth(1).unwrap();
    let mut args = vec!["task", "evidence", SPEC, TASK, "--reviewed", id];
    args.extend(["--version", version]);
    expect(project, &args, 0);
}

pub fn put_evidence(project: &Project, id: &str, name: &str, content: &str) {
    write_file(
        project,
        &format!("{}/evidencias/{name}", folder(id)),
        content,
    );
}

pub fn state(project: &Project, id: &str) -> String {
    task_file(project, id, "estado.yml")
}

/// Valor de um campo do `estado.yml`.
pub fn field(project: &Project, id: &str, name: &str) -> String {
    let prefix = format!("{name}: ");
    state(project, id)
        .lines()
        .find_map(|line| line.strip_prefix(&prefix).map(str::to_string))
        .unwrap_or_default()
}

pub fn status(project: &Project, id: &str) -> String {
    field(project, id, "status")
}

pub fn set_status(project: &Project, id: &str, status: &str) {
    set_task_status(project, SPEC, id, status);
}

/// A tarefa como a finalização a deixa quando falta conferir algo.
pub fn set_pending_validation(project: &Project, id: &str) {
    set_status(project, id, "validating");
    let current = format!("evidence_result: {}", field(project, id, "evidence_result"));
    replace_in(
        project,
        &format!("{}/estado.yml", folder(id)),
        &current,
        "evidence_result: pending",
    );
}

pub fn set_wave(project: &Project, id: &str, wave: u32) {
    let path = format!("{}/estado.yml", folder(id));
    let text = state(project, id);
    write_file(project, &path, &format!("{text}wave: {wave}\n"));
}

/// Uma linha do `conferencias.md`, com o que os testes conferem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub mark: String,
    pub hash: String,
    pub origin: String,
    pub text: String,
    /// Célula "Marcas".
    pub items: String,
}

pub fn rows_of(content: &str) -> Vec<Row> {
    content
        .lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("| ID |"))
        .map(|line| {
            let cells: Vec<String> = line.split('|').map(|cell| cell.trim().into()).collect();
            Row {
                id: cells[1].clone(),
                mark: cells[3].clone(),
                hash: cells[4].clone(),
                origin: cells[6].clone(),
                text: cells[7].clone(),
                items: cells[8].clone(),
            }
        })
        .collect()
}

/// Linhas do `conferencias.md`; sem o arquivo, nenhuma.
pub fn rows(project: &Project, id: &str) -> Vec<Row> {
    let path = project.root().join(folder(id)).join("conferencias.md");
    let content = fs::read_to_string(path).unwrap_or_default();
    println!("conferencias.md da {id}:\n{content}");
    rows_of(&content)
}

/// `estado origem` de cada linha, na ordem.
pub fn marks(project: &Project, id: &str) -> Vec<String> {
    rows(project, id)
        .iter()
        .map(|row| format!("{} {}", row.mark, row.origin))
        .collect()
}

#[track_caller]
pub fn assert_has(text: &str, expected: &str) {
    assert!(
        text.contains(expected),
        "falta {expected:?} em:\n{}",
        masked(text)
    );
}

#[track_caller]
pub fn assert_lacks(text: &str, unexpected: &str) {
    assert!(
        !text.contains(unexpected),
        "sobra {unexpected:?} em:\n{}",
        masked(text)
    );
}

/// A linha que começa com `prefix`.
#[track_caller]
pub fn line_of(text: &str, prefix: &str) -> String {
    let line = text.lines().find(|line| line.starts_with(prefix));
    line.unwrap_or_else(|| panic!("sem {prefix:?} em:\n{}", masked(text)))
        .to_string()
}

/// A linha do `conduct next` da spec.
#[track_caller]
pub fn assert_next(project: &Project, target: &str, expected: &str) {
    let (_, text) = output_of(
        project.vostok().args(["conduct", "next", target]),
        &format!("conduct next {target}"),
    );
    assert!(
        text.lines().any(|line| line == expected),
        "falta a linha {expected:?} em:\n{}",
        masked(&text)
    );
}
