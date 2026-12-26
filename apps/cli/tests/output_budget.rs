//! Testes do teto comum de saída: corte em 28.000 caracteres, arquivo com o resto e limpeza da pasta.

mod common;

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, SystemTime};

use common::cancel_fixture::{write_spec, write_task, TaskSpec};
use common::Project;

const LIMIT: usize = vostok::output_budget::OUTPUT_LIMIT;
const CUT_PREFIX: &str = "Saída cortada em ";

fn big_task(project: &Project, lines: usize) {
    write_spec(project, "planned");
    write_task(
        project,
        &TaskSpec {
            id: "TASK-01",
            status: "approved",
            depends_on: &[],
            closes_after: &[],
            covers: &["RF-01"],
        },
    );
    let mut execution = String::from(
        "### Ler\n\n- x\n\n### Mudar\n\n- `src/a.txt` (alterar): motivo\n\n### Passos\n\n",
    );
    for i in 1..=lines {
        execution.push_str(&format!(
            "{i:04}. passo de exemplo com texto suficiente para encher a saída do teste.\n"
        ));
    }
    fs::write(
        project
            .harness()
            .join("work/tasks/SPEC-001/TASK-01/execucao.md"),
        execution,
    )
    .unwrap();
}

fn load(project: &Project) -> Output {
    project
        .vostok()
        .args(["task", "load", "SPEC-001", "TASK-01"])
        .output()
        .unwrap()
}

fn saidas(project: &Project) -> PathBuf {
    project.harness().join(".state/saidas")
}

fn txt_files(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".txt"))
        .collect();
    names.sort();
    names
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn last_line(text: &str) -> &str {
    text.trim_end_matches('\n').rsplit('\n').next().unwrap()
}

/// Caminho citado na linha final, entre "está em " e ": continue".
fn cited_path(line: &str) -> String {
    let start = line.find("está em ").unwrap() + "está em ".len();
    let end = line.find(": continue").unwrap();
    line[start..end].to_string()
}

fn cited_line(line: &str) -> usize {
    let start = line.find("na linha ").unwrap() + "na linha ".len();
    line[start..].trim_end_matches('.').parse().unwrap()
}

fn pt_number(value: usize) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push('.');
        }
        out.push(digit);
    }
    out
}

#[test]
fn teto_saida_grande_corta_na_linha_e_cita_o_arquivo() {
    let project = Project::new();
    big_task(&project, 600);
    let output = load(&project);
    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.chars().count() <= LIMIT, "{}", text.chars().count());
    let line = last_line(&text);
    assert!(line.starts_with(CUT_PREFIX), "{line}");
    assert!(line.contains("caracteres. A saída inteira está em vostok/.state/saidas/task-load-"));
    assert!(line.contains(".txt: continue a leitura na linha "));
    let file = project.root().join(cited_path(line));
    let full = fs::read_to_string(&file).unwrap();
    let body = &text[..text.len() - line.len() - 1];
    assert!(body.ends_with('\n'));
    assert!(full.starts_with(body));
    let total = full.chars().count();
    assert!(total > LIMIT);
    assert!(
        line.contains(&format!("de {} caracteres", pt_number(total))),
        "{line}"
    );
    let next = cited_line(line);
    assert_eq!(body.lines().count(), next - 1);
    assert!(full.lines().nth(next - 1).is_some());
}

#[test]
fn teto_mesma_chamada_sobrescreve_o_arquivo() {
    let project = Project::new();
    big_task(&project, 600);
    load(&project);
    load(&project);
    let names = txt_files(&saidas(&project));
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].starts_with("task-load-"));
}

fn touch(path: &Path, age: Duration) {
    fs::write(path, "velho\n").unwrap();
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::now() - age)
        .unwrap();
}

#[test]
fn teto_limpeza_apaga_antigos_e_mantem_vinte() {
    let project = Project::new();
    let dir = saidas(&project);
    fs::create_dir_all(&dir).unwrap();
    for n in 1..=25u64 {
        let age = if n <= 3 {
            Duration::from_secs(2 * 24 * 3600)
        } else {
            Duration::from_secs(100 + n)
        };
        touch(&dir.join(format!("velho-{n:02}.txt")), age);
    }
    big_task(&project, 600);
    load(&project);
    let names = txt_files(&dir);
    assert_eq!(names.len(), 20, "{names:?}");
    let mut expected: Vec<String> = (4..=22).map(|n| format!("velho-{n:02}.txt")).collect();
    let current = names
        .iter()
        .find(|name| name.starts_with("task-load-"))
        .unwrap();
    expected.push(current.clone());
    expected.sort();
    assert_eq!(names, expected);
    let day = Duration::from_secs(24 * 3600);
    for name in &names {
        let modified = fs::metadata(dir.join(name)).unwrap().modified().unwrap();
        assert!(
            SystemTime::now().duration_since(modified).unwrap() < day,
            "{name}"
        );
    }
}

#[test]
fn teto_saida_que_volta_a_caber_apaga_o_arquivo() {
    let project = Project::new();
    big_task(&project, 600);
    load(&project);
    assert_eq!(txt_files(&saidas(&project)).len(), 1);
    big_task(&project, 10);
    let output = load(&project);
    assert!(txt_files(&saidas(&project)).is_empty());
    assert!(!stdout(&output).contains("Saída cortada"));
}

#[test]
fn teto_chamadas_simultaneas_deixam_um_arquivo_inteiro() {
    let project = Project::new();
    big_task(&project, 600);
    let spawn = || {
        Command::new(assert_cmd::cargo::cargo_bin("vostok"))
            .current_dir(project.root())
            .env("PWD", project.root())
            .args(["task", "load", "SPEC-001", "TASK-01"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let first = spawn();
    let second = spawn();
    let outputs = [
        first.wait_with_output().unwrap(),
        second.wait_with_output().unwrap(),
    ];
    let dir = saidas(&project);
    let names = txt_files(&dir);
    assert_eq!(names.len(), 1, "{names:?}");
    let leftovers: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty());
    let total = fs::read_to_string(dir.join(&names[0]))
        .unwrap()
        .chars()
        .count();
    for output in &outputs {
        let text = stdout(output);
        assert!(last_line(&text).contains(&format!("de {} caracteres", pt_number(total))));
    }
}

#[test]
fn teto_cria_a_pasta_saidas_sem_state() {
    let project = Project::new();
    let _ = fs::remove_dir_all(project.harness().join(".state"));
    big_task(&project, 600);
    load(&project);
    let names = txt_files(&saidas(&project));
    assert_eq!(names.len(), 1);
    assert!(names[0].starts_with("task-load-"));
}

#[test]
fn teto_falha_ao_gravar_imprime_tudo_com_aviso() {
    let project = Project::new();
    fs::create_dir_all(project.harness().join(".state")).unwrap();
    fs::write(saidas(&project), "não é pasta").unwrap();
    big_task(&project, 600);
    let output = load(&project);
    assert_eq!(output.status.code(), Some(0));
    let text = stdout(&output);
    assert!(text.chars().count() > LIMIT);
    assert!(!text.contains("Saída cortada"));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("Aviso: não foi possível gravar a saída inteira em"),
        "{stderr}"
    );
    assert!(stderr.contains("saidas"));
}

#[test]
fn teto_erro_mantem_o_codigo_e_corta() {
    let project = Project::new();
    let mut rules = String::from("# Ruído\n\nDefine regras de teste.\n\n");
    for i in 1..=800 {
        rules.push_str(&format!("[project/ruido-{i}]: regra.\n"));
    }
    fs::write(project.harness().join("rules/project/ruido.md"), rules).unwrap();
    let output = project
        .vostok()
        .args(["rules", "validate"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let text = stdout(&output);
    assert!(text.chars().count() <= LIMIT, "{}", text.chars().count());
    assert!(
        last_line(&text).contains("vostok/.state/saidas/rules-validate-"),
        "{}",
        last_line(&text)
    );
}

#[test]
fn teto_context_load_nao_grava_arquivo() {
    let project = Project::new();
    let mut rule = String::from("# Enorme\n\nDefine regras grandes.\n\n");
    while rule.chars().count() < 30_000 {
        rule.push_str("[project/enorme-01]: texto longo para encher o contexto obrigatório.\n");
    }
    fs::write(project.harness().join("rules/project/enorme.md"), rule).unwrap();
    fs::write(
        project.harness().join("config/context.yml"),
        "required:\n  - rules/project/enorme.md\n",
    )
    .unwrap();
    let output = project.vostok().args(["context", "load"]).output().unwrap();
    assert!(txt_files(&saidas(&project)).is_empty());
    assert!(!stdout(&output).contains("Saída cortada"));
}

#[test]
fn teto_saida_combinada_traz_o_proximo_antes_do_erro() {
    let project = Project::new();
    let combined = project.root().join("combinada.txt");
    let file = File::create(&combined).unwrap();
    // Um `PATH` sem `gh` nem `curl` faz o comando recusar sem rede.
    let status = Command::new(assert_cmd::cargo::cargo_bin("vostok"))
        .current_dir(project.root())
        .env("PWD", project.root())
        .env("PATH", project.root().join("sem-ferramentas"))
        .args(["issue", "status", "36"])
        .stdout(file.try_clone().unwrap())
        .stderr(file)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
    let text = fs::read_to_string(&combined).unwrap();
    let next = text.find("Próximo: ").expect("sem a linha Próximo:");
    let error = text.find("Erro: ").expect("sem a linha Erro:");
    assert!(next < error, "{text}");
}
