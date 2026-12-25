//! Testes de `bug new` e `suggest new`, da busca de dado pessoal e da versão do conteúdo (SPEC-114).

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use assert_cmd::Command;
use common::reports::{REPORT, SUGGESTION};
use common::Project;

const SYSTEM: &str = "Linux 6.18.33.2-microsoft-standard-WSL2";
const MACHINE: &str = "maquina-ficticia";

fn fake_uname(project: &Project) -> PathBuf {
    let bin = project.root().join("fake-bin");
    fs::create_dir_all(&bin).unwrap();
    let path = bin.join("uname");
    let script =
        format!("#!/bin/sh\ncase \"$1\" in -n) echo {MACHINE} ;; *) echo \"{SYSTEM}\" ;; esac\n");
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    bin
}

fn vostok(project: &Project) -> Command {
    let bin = fake_uname(project);
    let mut command = project.vostok();
    command.env("PATH", bin);
    command
}

fn run(project: &Project, args: &[&str], code: i32) -> (String, String) {
    let output = vostok(project)
        .args(args)
        .assert()
        .code(code)
        .get_output()
        .clone();
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn write(project: &Project, name: &str, content: &str) {
    fs::write(project.root().join(name), content).unwrap();
}

fn read(project: &Project, name: &str) -> String {
    fs::read_to_string(project.root().join(name)).unwrap()
}

fn files_in(project: &Project, dir: &str) -> Vec<PathBuf> {
    fs::read_dir(project.harness().join(dir))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .collect()
}

fn fake_token() -> String {
    format!("ghp_{}", "a".repeat(36))
}

fn version_line(output: &str) -> String {
    let version = output
        .lines()
        .find_map(|line| line.strip_prefix("Versão: "))
        .unwrap_or_else(|| panic!("sem linha de versão: {output}"));
    assert_eq!(version.len(), 12, "{output}");
    assert!(version.chars().all(|c| c.is_ascii_hexdigit()), "{output}");
    version.to_string()
}

#[test]
fn bug_new_creates_the_prefilled_report() {
    let project = Project::new();
    let (output, _) = run(&project, &["bug", "new", "falha x"], 3);
    let files = files_in(&project, "work/bugs");
    assert_eq!(files.len(), 1, "{files:?}");
    let content = fs::read_to_string(&files[0]).unwrap();
    let created = content
        .lines()
        .find_map(|line| line.strip_prefix("created_at: "))
        .unwrap();
    assert_eq!(
        files[0].file_name().unwrap().to_str().unwrap(),
        format!("{}-falha-x.md", &created[..10])
    );
    assert!(
        content.contains("title: \"[harness-bug] falha x\""),
        "{content}"
    );
    assert!(content.contains("issue: null"), "{content}");
    let system = format!("vostok {}, {SYSTEM}", env!("CARGO_PKG_VERSION"));
    assert!(content.contains(&system), "{content}");
    for text in [
        "Arquivo criado: ",
        "Seções a preencher:",
        "- Comportamento atual",
        "Parar: o relato precisa ser preenchido",
        "Próximo: preencher as seções e rodar vostok bug check vostok/work/bugs/",
    ] {
        assert!(output.contains(text), "{text}: {output}");
    }
    assert!(!output.contains("- Versão"), "{output}");
}

#[test]
fn suggest_new_uses_the_template_of_the_type() {
    for (kind, section) in [
        ("improvement", "- Melhoria proposta"),
        ("feature", "- Recurso proposto"),
    ] {
        let project = Project::new();
        let (output, _) = run(&project, &["suggest", "new", "--tipo", kind, "y"], 3);
        let files = files_in(&project, "work/suggestions");
        assert_eq!(files.len(), 1, "{files:?}");
        let content = fs::read_to_string(&files[0]).unwrap();
        assert!(content.contains(&format!("type: {kind}\n")), "{content}");
        let title = format!("title: \"[harness-{kind}] y\"");
        assert!(content.contains(&title), "{content}");
        assert!(output.contains(section), "{output}");
        assert!(
            output.contains("Parar: a sugestão precisa ser preenchida"),
            "{output}"
        );
    }
}

#[test]
fn new_refuses_bad_input() {
    let project = Project::new();
    let (_, stderr) = run(&project, &["suggest", "new", "--tipo", "bug", "y"], 1);
    assert!(stderr.contains("tipo inválido 'bug'"), "{stderr}");
    let (_, stderr) = run(&project, &["bug", "new", "!!!"], 1);
    assert!(
        stderr.contains("o resumo precisa ter letras ou números"),
        "{stderr}"
    );
    run(&project, &["bug", "new", "falha x"], 3);
    let file = files_in(&project, "work/bugs").remove(0);
    fs::write(&file, "conteúdo editado").unwrap();
    let (_, stderr) = run(&project, &["bug", "new", "falha x"], 1);
    assert!(stderr.contains("já existe"), "{stderr}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "conteúdo editado");
}

#[test]
fn check_refuses_personal_data_without_printing_values() {
    let project = Project::new();
    let token = fake_token();
    let cases = [
        ("/home/fulano/app", "caminho pessoal"),
        ("/Users/fulano/app", "caminho pessoal"),
        ("fulano@empresa-ficticia.com", "e-mail"),
        ("10.1.2.3", "IP"),
        ("fe80::1", "IP"),
        (token.as_str(), "token"),
        ("-----BEGIN RSA PRIVATE KEY-----", "chave"),
        (MACHINE, "nome da máquina"),
    ];
    let content: String = cases
        .iter()
        .map(|(value, _)| format!("{value}\n"))
        .collect();
    write(&project, "r.md", &content);
    let (stdout, stderr) = run(&project, &["bug", "check", "r.md"], 3);
    for (index, (_, kind)) in cases.iter().enumerate() {
        let finding = format!("- linha {}: {kind} (", index + 1);
        assert!(stdout.contains(&finding), "{finding}: {stdout}");
    }
    assert!(
        stdout.contains("Parar: o arquivo tem dado pessoal ou segredo"),
        "{stdout}"
    );
    assert!(
        stdout.contains(
            "Próximo: trocar os achados por exemplos neutros e rodar vostok bug check r.md"
        ),
        "{stdout}"
    );
    for value in [
        "fulano",
        "empresa-ficticia",
        "10.1.2.3",
        "fe80",
        "ghp_",
        MACHINE,
    ] {
        assert!(!stdout.contains(value), "{value}: {stdout}");
        assert!(!stderr.contains(value), "{value}: {stderr}");
    }
    assert_eq!(read(&project, "r.md"), content);
}

#[test]
fn suggest_check_and_link_refuse_personal_data() {
    let project = Project::new();
    write(&project, "s.md", &format!("{SUGGESTION}{}\n", fake_token()));
    for action in ["check", "link"] {
        let (stdout, _) = run(&project, &["suggest", action, "s.md"], 3);
        assert!(stdout.contains(": token ("), "{stdout}");
        assert!(!stdout.contains("https://"), "{stdout}");
    }
}

#[test]
fn check_accepts_neutral_examples() {
    let project = Project::new();
    let neutral = "usuario@example.com a@example.org b@example.net 192.0.2.10 198.51.100.7 203.0.113.9 127.0.0.1 /caminho/do/projeto ~/projeto";
    write(&project, "r.md", &REPORT.replace("Nada.", neutral));
    let (output, _) = run(&project, &["bug", "check", "r.md"], 4);
    version_line(&output);
    for text in [
        "Relato válido: r.md",
        "Parar: a publicação precisa da autorização do usuário",
        "Próximo: mostrar o relato e pedir a autorização",
    ] {
        assert!(output.contains(text), "{text}: {output}");
    }
}

#[test]
fn check_does_not_flag_versions_and_times() {
    let project = Project::new();
    let text = format!("{SYSTEM}, vostok 0.18.0, às 10:00:00, std::env");
    write(&project, "r.md", &REPORT.replace("Nada.", &text));
    let (output, _) = run(&project, &["bug", "check", "r.md"], 4);
    assert!(output.contains("Relato válido: r.md"), "{output}");
}

#[test]
fn version_ignores_the_issue_field_and_follows_the_content() {
    let project = Project::new();
    let version = |content: &str| {
        write(&project, "r.md", content);
        version_line(&run(&project, &["bug", "check", "r.md"], 4).0)
    };
    let unpublished = version(REPORT);
    let published = version(&REPORT.replace("issue: null", "issue: 42"));
    let changed = version(&REPORT.replace("Nada.", "Outra coisa."));
    assert_eq!(unpublished, published);
    assert_ne!(unpublished, changed);
}

#[test]
fn suggest_check_prints_the_version() {
    let project = Project::new();
    write(&project, "s.md", SUGGESTION);
    let (output, _) = run(&project, &["suggest", "check", "s.md"], 4);
    version_line(&output);
    for text in [
        "Sugestão válida: s.md",
        "Próximo: mostrar a sugestão e pedir a autorização",
    ] {
        assert!(output.contains(text), "{text}: {output}");
    }
}
