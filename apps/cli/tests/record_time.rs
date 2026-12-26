//! Testes da hora no "Registro de execução" (SPEC-104 RF-12, CT-09, CB-09): as linhas novas com data
//! e hora UTC e as antigas, só com data, ainda legíveis.

mod common;

use common::{finalize_light::full_project, Project};
use std::fs;
use vostok::commands::record_time::{record_day, record_seconds};

const FOLDER: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const PRINT_ONLY_REVIEW: &str = "evidence_review_kinds:\n  - print\n";
const EMPTY_RECORD: &str = "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n";
const OLD_RECORD: &str = "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n| 1 | 2026-12-01 | ajuste | pending | antigo |\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n";

fn write(project: &Project, relative: &str, content: &str) {
    let path = project.root().join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn read(project: &Project, relative: &str) -> String {
    fs::read_to_string(project.root().join(relative)).unwrap_or_default()
}

/// Troca a chave `evidence_review_kinds` do `config/tasks.yml` por só os prints.
fn with_print_only_review(project: &Project) {
    let path = "vostok/config/tasks.yml";
    let mut in_key = false;
    let mut content: String = read(project, path)
        .lines()
        .filter(|line| {
            if line.starts_with("evidence_review_kinds:") {
                in_key = true;
                return false;
            }
            in_key = in_key && line.starts_with("  - ");
            !in_key
        })
        .map(|line| format!("{line}\n"))
        .collect();
    content.push_str(PRINT_ONLY_REVIEW);
    write(project, path, &content);
}

/// TASK-01 da SPEC-001 em pasta, pendente, com o registro dado.
fn folder_task(record: &str) -> Project {
    let project = Project::new();
    with_print_only_review(&project);
    write(&project, "valor.txt", "a\n");
    let files = [
        ("estado.yml", "id: TASK-01\nspec: SPEC-001\ntitle: \"Tarefa\"\neffort: simples\ndepends_on: []\ncovers: [RF-01]\ntype: tarefa\nlabels: [SPEC-001, simples]\nstatus: pending\ncontent_hash: null\nadjustments: 0\nadjusted_at: null\napproved_at: null\napproved_hash: null\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n"),
        ("execucao.md", "### Ler\n\n- `README.md`\n\n### Mudar\n\n- `novo.txt` (criar): arquivo novo.\n\n### Passos\n\n1. Crie o arquivo.\n"),
        ("verificacao.md", "### Baseline\n\n- `cat valor.txt`\n\n### Verificação\n\n```bash\ntrue\n```\n\n### Evidências\n\n- `saida.txt` (automática): `cat valor.txt`\n  - Prova: o valor é lido.\n  - Trecho: a linha.\n  - Falha: arquivo ausente.\n"),
        ("criterios.md", "### Concluída quando\n\n- [ ] Pronto (RF-01).\n\n  > Como comprovar: ver o arquivo.\n"),
        ("executivo.md", "Resumo.\n"),
        ("tecnico.md", "Detalhes.\n"),
        ("registro.md", record),
    ];
    for (name, content) in files {
        write(&project, &format!("{FOLDER}/{name}"), content);
    }
    project
}

/// Registra a edição, aprova e inicia a TASK-01.
fn start(project: &Project) {
    for args in [
        ["task", "adjust", "record-manual"],
        ["task", "approve", "approve"],
    ] {
        project
            .vostok()
            .args(args)
            .args(["SPEC-001", "TASK-01"])
            .assert()
            .success();
    }
    project
        .vostok()
        .args(["task", "start", "SPEC-001", "TASK-01"])
        .assert()
        .success();
}

/// Segunda célula da linha numerada `| N |` do registro.
fn record_date(project: &Project, number: u32) -> String {
    let record = read(project, &format!("{FOLDER}/registro.md"));
    let prefix = format!("| {number} |");
    let line = record
        .lines()
        .find(|line| line.starts_with(&prefix))
        .unwrap_or_else(|| panic!("sem a linha {number}: {record}"));
    line.split('|').nth(2).unwrap_or("").trim().to_string()
}

/// `AAAA-MM-DDTHH:MM:SSZ`, com dígitos nas posições de número.
fn is_datetime(cell: &str) -> bool {
    let bytes = cell.as_bytes();
    bytes.len() == 20
        && bytes.iter().enumerate().all(|(at, byte)| match at {
            4 | 7 => *byte == b'-',
            10 => *byte == b'T',
            13 | 16 => *byte == b':',
            19 => *byte == b'Z',
            _ => byte.is_ascii_digit(),
        })
}

#[test]
fn record_time_new_row_has_utc_date_and_time() {
    let project = folder_task(EMPTY_RECORD);
    start(&project);
    let date = record_date(&project, 1);
    assert!(is_datetime(&date), "{date}");
    let record = read(&project, &format!("{FOLDER}/registro.md"));
    assert!(record.contains("| início | in_progress |"), "{record}");
}

#[test]
fn record_time_old_rows_stay_readable() {
    let project = folder_task(OLD_RECORD);
    start(&project);
    let record = read(&project, &format!("{FOLDER}/registro.md"));
    assert!(record.contains("| 1 | 2026-12-01 | ajuste |"), "{record}");
    let date = record_date(&project, 2);
    assert!(is_datetime(&date), "{date}");
    let output = project
        .vostok()
        .args(["task", "status", "SPEC-001"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("| TASK-01 |"), "{stdout}");
}

#[test]
fn record_time_day_and_seconds_read_both_forms() {
    assert_eq!(record_day("2026-12-09T14:02:11Z"), "2026-12-09");
    assert_eq!(record_day("2026-12-01"), "2026-12-01");
    assert_eq!(record_day("texto"), "texto");
    assert_eq!(record_seconds("2026-12-09"), Some(1_796_774_400));
    assert_eq!(
        record_seconds("2026-12-09T14:02:11Z"),
        Some(1_796_774_400 + 50_531)
    );
    assert_eq!(record_seconds("09/12/2026"), None);
}

// --- Documento final ---

fn write_spec(project: &Project) {
    let refined = project.harness().join("work/specs/refined");
    fs::create_dir_all(&refined).unwrap();
    fs::write(
        refined.join("SPEC-001-exemplo.md"),
        "---\nid: SPEC-001\ntitle: Exemplo\nstatus: implemented\n---\n\n# Exemplo\n",
    )
    .unwrap();
}

/// SPEC-001 implementada com a TASK-01 concluída numa linha de registro com data e hora.
fn finished_project() -> Project {
    let project = full_project();
    write_spec(&project);
    let tasks = project.harness().join("work/tasks/SPEC-001");
    fs::create_dir_all(&tasks).unwrap();
    fs::write(
        tasks.join("TASK-01.md"),
        "---\nid: TASK-01\ntitle: Tarefa\nstatus: done\n---\n\n# TASK-01: Tarefa\n\n## Execução\n\n### Evidências\n\n- `saida.txt` (automática): `echo depois`\n- `tela.txt` (manual): anotação\n\n## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n| 1 | 2026-12-09T14:02:11Z | conclusão | done | ok |\n",
    )
    .unwrap();
    let evidence = tasks.join("evidence/TASK-01");
    fs::create_dir_all(&evidence).unwrap();
    fs::write(evidence.join("saida.txt"), "depois\n").unwrap();
    fs::write(evidence.join("tela.txt"), "anotação\n").unwrap();
    project
        .vostok()
        .args(["finalize", "create", "SPEC-001"])
        .assert()
        .success();
    project
}

/// Troca cada variável `#{...}` por um texto válido para o tipo da seção.
fn fill_variables(content: &str) -> String {
    let mut out = String::new();
    for line in content.lines() {
        if let Some(start) = line.find("#{") {
            let name = &line[start + 2..line.find('}').unwrap()];
            out.push_str(match name {
                "EXEC_NUMBERS" => "- **2** tarefas concluídas",
                "EXEC_VALUE_INDICATOR" => "Não se aplica.",
                "TECH_NUMBERS" => "Não se aplica.",
                "TECH_OPERATION" => "1. Rodar `vostok finalize build`.",
                "TECH_CODE_MAP" => "| Caminho | Papel | Testes |\n|---|---|---|\n| `src/novo.rs` | novo | `novo_` |",
                "EVIDENCE_COVERAGE" => "| ID | O que foi verificado | Evidência |\n|---|---|---|\n| CT-01 | saída | TASK-01 / saida.txt |",
                _ => "Texto.",
            });
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

fn executive_html(project: &Project) -> String {
    let path = project.harness().join("work/finalize/SPEC-001/content.md");
    let mut content = fs::read_to_string(&path).unwrap();
    for number in 1..=9 {
        for field in ["PROOF", "HOW", "READ"] {
            content = content.replace(&format!("#{{EVIDENCE_{number:02}_{field}}}"), "texto.");
        }
    }
    fs::write(&path, fill_variables(&content)).unwrap();
    let output = project
        .vostok()
        .args(["finalize", "build", "SPEC-001"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read_to_string(path.with_file_name("executivo.html")).unwrap()
}

#[test]
fn record_time_final_document_shows_only_the_day() {
    let project = finished_project();
    let html = executive_html(&project);
    assert!(
        html.contains("<span class=\"date\">2026-12-09</span>"),
        "{html}"
    );
    assert!(!html.contains("T14:02:11Z"), "{html}");
}
