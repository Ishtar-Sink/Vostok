//! Histórico do conferencias.md e versão das evidências no aceite sob o aval (SPEC-110, RF-12, RF-17, CT-11, CT-16).

mod aval;
mod common;

use aval::conduct_grant;
use common::advancing::project_for;
use common::closing::{add, checked_ahead, start, PASSING};
use common::detail_fixture::{run, task_file, write_file};
use common::Project;

const VERIFICATION_PATH: &str = "vostok/work/tasks/SPEC-001/TASK-01/verificacao.md";
const VERIFICATION: &str = "### Baseline\n\n- `cat valor.txt`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n- `saida.txt` (automática): `cat valor.txt`\n  - Prova: o valor é lido.\n  - Trecho: a linha.\n  - Falha: arquivo ausente.\n- `velha.txt` (automática): `echo fixo`\n  - Prova: o texto fixo.\n  - Trecho: fixo.\n  - Falha: arquivo ausente.\n";
const SECOND_EVIDENCE: &str = "- `velha.txt` (automática): `echo fixo`\n  - Prova: o texto fixo.\n  - Trecho: fixo.\n  - Falha: arquivo ausente.\n";
const FULL_HASH: usize = 64;
const OLD_HASH: usize = 8;

/// Roda o comando, imprime a saída e devolve o código, o stdout e o stderr.
fn output(p: &Project, args: &[&str]) -> (i32, String, String) {
    let output = p.vostok().args(args).output().unwrap();
    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    println!(
        "$ vostok {}\n{stdout}{stderr}(código {code})",
        args.join(" ")
    );
    (code, stdout, stderr)
}

fn evidence(p: &Project, args: &[&str]) -> (i32, String, String) {
    let mut command = vec!["task", "evidence", "SPEC-001", "TASK-01"];
    command.extend(args);
    output(p, &command)
}

#[track_caller]
fn accepted(p: &Project, args: &[&str]) -> String {
    let (code, stdout, stderr) = evidence(p, args);
    assert_eq!(code, 0, "{args:?}: {stdout}{stderr}");
    stdout
}

/// Fecha o `task check` e gera as evidências antecipadas; devolve o stdout.
#[track_caller]
fn ahead(p: &Project, spec: &str) -> String {
    let output = checked_ahead(p, spec, "TASK-01").output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    println!("{stdout}");
    assert!(output.status.success(), "{output:?}");
    stdout
}

/// TASK-01 em execução com a EV-01 e a EV-02 geradas e a conferir.
fn reviewing() -> Project {
    let p = project_for("[automática]");
    write_file(&p, "valor.txt", "a\n");
    add(&p, "TASK-01", PASSING);
    write_file(&p, VERIFICATION_PATH, VERIFICATION);
    start(&p, "TASK-01");
    ahead(&p, "SPEC-001");
    p
}

fn under_aval() -> Project {
    let p = reviewing();
    conduct_grant(&p, "SPEC-001", "implemented");
    p
}

fn history(p: &Project) -> String {
    let content = task_file(p, "TASK-01", "conferencias.md");
    println!("conferencias.md:\n{content}");
    content
}

/// Células das linhas de `name`, na ordem do arquivo.
fn lines_of(p: &Project, name: &str) -> Vec<Vec<String>> {
    history(p)
        .lines()
        .filter(|line| line.contains(&format!("| {name} |")))
        .map(|line| {
            line.split('|')
                .map(|cell| cell.trim().to_string())
                .collect()
        })
        .collect()
}

fn states(lines: &[Vec<String>]) -> Vec<&str> {
    lines.iter().map(|cells| cells[3].as_str()).collect()
}

fn reviews(p: &Project) -> String {
    output(p, &["task", "reviews", "SPEC-001", "TASK-01"]).1
}

/// Linha da tarefa na tabela do `task reviews`.
fn table_row(p: &Project) -> String {
    let stdout = reviews(p);
    let row = stdout.lines().find(|line| line.starts_with("| TASK-01 |"));
    row.unwrap_or_default().to_string()
}

fn version_in(stdout: &str) -> String {
    let line = stdout
        .lines()
        .find_map(|line| line.strip_prefix("Versão: "));
    let version = line.unwrap_or_else(|| panic!("sem a linha Versão: em\n{stdout}"));
    version.split(' ').next().unwrap_or_default().to_string()
}

fn edit_verification(p: &Project, from: &str, to: &str) {
    let text = task_file(p, "TASK-01", "verificacao.md");
    assert!(text.contains(from), "sem {from:?}");
    write_file(p, VERIFICATION_PATH, &text.replacen(from, to, 1));
}

fn adjust(p: &Project) {
    let args = ["task", "adjust", "record", "SPEC-001", "TASK-01", "ajuste"];
    let (ok, stdout, stderr) = run(p, &args);
    println!("{stdout}{stderr}");
    assert!(ok, "{stdout}{stderr}");
}

fn snapshot(p: &Project) -> [String; 3] {
    ["conferencias.md", "registro.md", "estado.yml"].map(|name| task_file(p, "TASK-01", name))
}

#[test]
fn ct11_reject_then_accept_keeps_both_lines() {
    let p = reviewing();
    accepted(&p, &["--rejected", "EV-01", "--motivo", "falta o total"]);
    accepted(&p, &["--reviewed", "EV-01", "--motivo", "agora sim"]);
    let lines = lines_of(&p, "saida.txt");
    assert_eq!(states(&lines), ["recusada", "conferida"]);
    for cells in &lines {
        assert_eq!(cells[4].len(), FULL_HASH, "{cells:?}");
    }
    let row = table_row(&p);
    assert!(row.contains("| EV-01 (chat) | - |"), "{row}");
}

/// Deixa a conferência da EV-01 como a 0.19.1 a gravava: hash de 8 dígitos e, antes das marcas,
/// sem a coluna.
fn write_as_0_19_1(p: &Project, with_marks: bool) -> String {
    let hash = lines_of(p, "saida.txt")[0][4].clone();
    let mut old = history(p).replace(&hash, &hash[..OLD_HASH]);
    if !with_marks {
        old = old
            .replace(" Texto | Marcas |", " Texto |")
            .replace(
                "|---|---|---|---|---|---|---|---|",
                "|---|---|---|---|---|---|---|",
            )
            .replace("| antes |  |", "| antes |");
        assert!(!old.contains("Marcas"), "{old}");
    }
    write_file(
        p,
        "vostok/work/tasks/SPEC-001/TASK-01/conferencias.md",
        &old,
    );
    hash[..OLD_HASH].to_string()
}

#[test]
fn ct11_file_from_0_19_1_stays_valid() {
    for with_marks in [true, false] {
        let p = reviewing();
        accepted(&p, &["--reviewed", "EV-01", "--motivo", "antes"]);
        let short = write_as_0_19_1(&p, with_marks);
        let row = table_row(&p);
        assert!(row.contains("| EV-01 (chat) | - |"), "{with_marks}: {row}");
        accepted(&p, &["--rejected", "EV-01", "--motivo", "depois"]);
        let lines = lines_of(&p, "saida.txt");
        assert_eq!(states(&lines), ["conferida", "recusada"], "{with_marks}");
        assert_eq!(lines[0][4], short);
        assert_eq!(lines[1][4].len(), FULL_HASH);
    }
}

#[test]
fn rf12_dropped_review_keeps_the_history() {
    let p = reviewing();
    accepted(&p, &["--rejected", "EV-01", "--motivo", "falta"]);
    accepted(&p, &["--reviewed", "EV-01", "--motivo", "ok"]);
    accepted(&p, &["--reviewed", "EV-02", "--motivo", "ok"]);
    edit_verification(&p, "  - Trecho: a linha.", "  - Trecho: a primeira linha.");
    edit_verification(&p, "`echo fixo`", "`echo novo`");
    adjust(&p);
    let dropped = lines_of(&p, "velha.txt");
    assert_eq!(states(&dropped), ["conferida", "retirada"]);
    assert_eq!(dropped[1][7], "derrubada no ajuste: comando mudou");
    assert_eq!(dropped[1][4], dropped[0][4]);
    assert_eq!(dropped[1][6], dropped[0][6]);
    let kept = lines_of(&p, "saida.txt");
    assert_eq!(states(&kept), ["recusada", "conferida"]);
    assert!(!kept[0][7].contains("trecho anterior"), "{kept:?}");
    assert!(kept[1][7].contains("trecho anterior"), "{kept:?}");
}

#[test]
fn rf12_removed_evidence_keeps_the_history() {
    let p = reviewing();
    accepted(&p, &["--reviewed", "EV-02", "--motivo", "ok"]);
    edit_verification(&p, SECOND_EVIDENCE, "");
    adjust(&p);
    ahead(&p, "SPEC-001");
    ahead(&p, "SPEC-001");
    let lines = lines_of(&p, "velha.txt");
    assert_eq!(states(&lines), ["conferida", "removida"]);
    assert_eq!(lines[0][1], "EV-02");
    assert_eq!(lines[1][1], "-");
}

const REUSED_EVIDENCE: &str = "- `saida.txt` (automática): `cat valor.txt`\n  - Título: O valor é lido\n  - Prova: o valor é lido.\n  - Depende: `valor.txt`\n  - Trecho: a linha `a`.\n  - Falha: se aparecer `ausente`, o arquivo sumiu.\n";

fn reused_task(p: &Project, spec: &str) {
    let folder = format!("vostok/work/tasks/{spec}/TASK-01");
    let state = format!("id: TASK-01\nspec: {spec}\ntitle: \"Tarefa\"\neffort: simples\ndepends_on: []\ncovers: [RF-01]\ntype: tarefa\nlabels: [{spec}, simples]\nstatus: pending\ncontent_hash: null\nadjustments: 0\nadjusted_at: null\napproved_at: null\napproved_hash: null\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n");
    let verification = format!("### Baseline\n\n- `cat valor.txt`\n\n### Verificação\n\n{PASSING}\n\n### Evidências\n\n{REUSED_EVIDENCE}");
    let record = "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n";
    let files = [
        ("estado.yml", state.as_str()),
        ("execucao.md", "### Ler\n\n- `README.md`\n\n### Mudar\n\n- `novo.txt` (criar): arquivo novo.\n\n### Passos\n\n1. Crie o arquivo.\n"),
        ("verificacao.md", verification.as_str()),
        ("criterios.md", "### Concluída quando\n\n- [ ] Pronto (RF-01).\n\n  > Como comprovar: ver o arquivo.\n"),
        ("executivo.md", "Resumo.\n"),
        ("tecnico.md", "Detalhes.\n"),
        ("registro.md", record),
    ];
    for (name, content) in files {
        write_file(p, &format!("{folder}/{name}"), content);
    }
    for args in [
        vec!["task", "adjust", "record-manual", spec, "TASK-01"],
        vec!["task", "approve", "approve", spec, "TASK-01"],
        vec!["task", "start", spec, "TASK-01"],
    ] {
        let (code, stdout, stderr) = output(p, &args);
        assert_eq!(code, 0, "{stdout}{stderr}");
    }
}

#[test]
fn rf12_reused_review_does_not_repeat_the_line() {
    let p = project_for("[automática]");
    write_file(&p, "valor.txt", "a\n");
    reused_task(&p, "SPEC-001");
    ahead(&p, "SPEC-001");
    accepted(&p, &["--reviewed", "EV-01"]);
    reused_task(&p, "SPEC-002");
    ahead(&p, "SPEC-002");
    let undo = ["task", "evidence", "SPEC-002", "TASK-01", "--undo", "EV-01"];
    let (code, stdout, stderr) = output(&p, &[&undo[..], &["--motivo", "x"]].concat());
    assert_eq!(code, 0, "{stdout}{stderr}");
    ahead(&p, "SPEC-002");
    let args = ["task", "adjust", "record", "SPEC-002", "TASK-01", "ajuste"];
    assert_eq!(output(&p, &args).0, 0);
    ahead(&p, "SPEC-002");
    let path = p
        .harness()
        .join("work/tasks/SPEC-002/TASK-01/conferencias.md");
    let content = std::fs::read_to_string(path).unwrap();
    println!("conferencias.md:\n{content}");
    let marks: Vec<&str> = content
        .lines()
        .filter(|line| line.starts_with("| EV-01 |"))
        .map(|line| line.split('|').nth(3).unwrap().trim())
        .collect();
    assert_eq!(marks, ["conferida", "retirada", "conferida"]);
}

#[test]
fn rf12_oraculo_origin_is_read() {
    let p = reviewing();
    accepted(
        &p,
        &["--reviewed", "EV-01", "--motivo", "aprovada pela máquina"],
    );
    let changed = history(&p).replace("| chat |", "| oraculo |");
    write_file(
        &p,
        "vostok/work/tasks/SPEC-001/TASK-01/conferencias.md",
        &changed,
    );
    let (code, stdout, stderr) = output(&p, &["task", "reviews", "SPEC-001", "TASK-01"]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout.contains("| EV-01 (oraculo) |"), "{stdout}");
    assert!(!stderr.contains("inválida"), "{stderr}");
}

#[test]
fn ct16_accept_without_version_is_refused_under_aval() {
    let p = under_aval();
    let version = version_in(&reviews(&p));
    let before = snapshot(&p);
    let (code, stdout, stderr) = evidence(&p, &["--reviewed", "EV-01"]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert_eq!(version_in(&stdout), version);
    assert!(
        stdout.contains("vostok task reviews SPEC-001 TASK-01"),
        "{stdout}"
    );
    assert_eq!(before, snapshot(&p));
}

#[test]
fn ct16_old_version_is_refused() {
    let p = under_aval();
    let old = version_in(&reviews(&p));
    write_file(&p, "valor.txt", "b\n");
    let current = version_in(&ahead(&p, "SPEC-001"));
    assert_ne!(old, current);
    let before = snapshot(&p);
    let (code, stdout, stderr) = evidence(&p, &["--reviewed", "EV-01", "--version", &old]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert_eq!(version_in(&stdout), current);
    assert_eq!(before, snapshot(&p));
}

#[test]
fn ct16_current_version_is_accepted_and_stays() {
    let p = under_aval();
    let version = version_in(&reviews(&p));
    accepted(&p, &["--reviewed", "EV-01", "--version", &version]);
    assert_eq!(version_in(&reviews(&p)), version);
    accepted(&p, &["--reviewed", "EV-02", "--version", &version]);
    let row = table_row(&p);
    assert!(row.contains("| EV-01 (chat), EV-02 (chat) |"), "{row}");
}

#[test]
fn ct16_without_aval_the_version_is_shown_but_not_asked() {
    let p = reviewing();
    let version = version_in(&reviews(&p));
    assert_eq!(version.len(), 12, "{version}");
    accepted(&p, &["--reviewed", "EV-01"]);
    accepted(&p, &["--reviewed", "EV-02", "--version", "000000000000"]);
    assert_eq!(states(&lines_of(&p, "velha.txt")), ["conferida"]);
}

#[test]
fn ct16_evidence_and_reviews_print_the_same_version() {
    let p = reviewing();
    let ahead = version_in(&ahead(&p, "SPEC-001"));
    let plain = version_in(&accepted(&p, &[]));
    let listed = reviews(&p);
    assert_eq!(plain, ahead);
    let line = format!("Versão: {ahead} (TASK-01)");
    assert!(listed.lines().any(|found| found == line), "{listed}");
}

#[test]
fn ct16_reject_and_undo_need_no_version() {
    let p = under_aval();
    let version = version_in(&reviews(&p));
    let (code, ..) = evidence(&p, &["--reviewed", "EV-01"]);
    assert_eq!(code, 1, "o aceite sem {version} devia ser recusado");
    accepted(&p, &["--rejected", "EV-01", "--motivo", "falta"]);
    accepted(&p, &["--undo", "EV-01", "--motivo", "engano"]);
    assert_eq!(states(&lines_of(&p, "saida.txt")), ["recusada", "retirada"]);
}
