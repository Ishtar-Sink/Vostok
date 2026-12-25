//! Comandos bug publish e suggest publish com gh, curl e uname falsos, sem rede (SPEC-114).

mod common;

use common::github::{assert_ends_with, assert_line, issue_json, FakeGitHub, REPO};
use common::reports::{REPORT, SUGGESTION};
use common::Project;

const ISSUE_URL: &str = "https://github.com/Ishtar-Sink/Vostok/issues/41";
const CREATED: &str =
    r#"{"number":41,"html_url":"https://github.com/Ishtar-Sink/Vostok/issues/41"}"#;
const OLD: &str = "000000000000";

fn project_with(name: &str, content: &str) -> Project {
    let project = Project::new();
    std::fs::write(project.root().join(name), content).expect("gravar o arquivo");
    project
}

fn read(project: &Project, name: &str) -> String {
    std::fs::read_to_string(project.root().join(name)).expect("ler o arquivo")
}

fn version_of(project: &Project, fake: &FakeGitHub, group: &str, file: &str) -> String {
    let (code, stdout, stderr) = fake.run(project, &[group, "check", file]);
    assert_eq!(code, 4, "stdout:\n{stdout}\nstderr:\n{stderr}");
    stdout
        .lines()
        .find_map(|line| line.strip_prefix("Versão: "))
        .map(str::to_string)
        .unwrap_or_else(|| panic!("sem a linha Versão:\n{stdout}"))
}

fn publish(
    project: &Project,
    fake: &FakeGitHub,
    group: &str,
    extra: &[&str],
) -> (i32, String, String) {
    let mut args = vec![group, "publish"];
    args.extend_from_slice(extra);
    fake.run(project, &args)
}

fn no_gh_api(calls: &str) {
    assert!(
        !calls.lines().any(|line| line.starts_with("gh api")),
        "o gh api foi chamado:\n{calls}"
    );
}

#[test]
fn bug_publish_creates_the_issue_with_the_shown_version() {
    let project = project_with("r.md", REPORT);
    let fake = FakeGitHub::new().authenticated().with_uname();
    fake.respond("POST", &format!("{REPO}/issues"), 201, CREATED);
    let hash = version_of(&project, &fake, "bug", "r.md");
    let (code, stdout, stderr) = publish(&project, &fake, "bug", &["r.md", "--versao", &hash]);
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &[
            &format!("Issue criada: {ISSUE_URL}"),
            "Próximo: responder ao usuário",
        ],
    );
    let content = read(&project, "r.md");
    assert!(content.contains("issue: 41\n"), "{content}");
    assert!(!content.contains("issue: null"), "{content}");
    let input = fake.stdin();
    assert!(input.contains(r#""title":"[harness-bug] x""#), "{input}");
    assert!(input.contains("A tarefa bloqueia."), "{input}");
    assert!(!input.contains("created_at"), "{input}");
    assert!(!input.contains("---"), "{input}");
    let calls = fake.calls();
    assert!(
        calls.contains("gh api --include --method POST repos/Ishtar-Sink/Vostok/issues --input -"),
        "{calls}"
    );
    assert_eq!(version_of(&project, &fake, "bug", "r.md"), hash);
}

#[test]
fn suggest_publish_creates_the_issue_with_the_suggestion_prefix() {
    let project = project_with("s.md", SUGGESTION);
    let fake = FakeGitHub::new().authenticated().with_uname();
    fake.respond("POST", &format!("{REPO}/issues"), 201, CREATED);
    let hash = version_of(&project, &fake, "suggest", "s.md");
    let (code, stdout, stderr) = publish(&project, &fake, "suggest", &["s.md", "--versao", &hash]);
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &[
            &format!("Issue criada: {ISSUE_URL}"),
            "Próximo: responder ao usuário",
        ],
    );
    let content = read(&project, "s.md");
    assert!(content.contains("issue: 41\n"), "{content}");
    let input = fake.stdin();
    assert!(
        input.contains(r#""title":"[harness-improvement] y""#),
        "{input}"
    );
    assert!(input.contains("Algo."), "{input}");
}

#[test]
fn bug_publish_refuses_an_edited_report_without_calling_gh() {
    let project = project_with("r.md", REPORT);
    let fake = FakeGitHub::new().authenticated().with_uname();
    let hash = version_of(&project, &fake, "bug", "r.md");
    let edited = REPORT.replace("A tarefa bloqueia.", "A tarefa bloqueia sempre.");
    std::fs::write(project.root().join("r.md"), &edited).expect("editar o relato");
    let (code, stdout, stderr) = publish(&project, &fake, "bug", &["r.md", "--versao", &hash]);
    assert_eq!(code, 3, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &[
            &format!("Parar: a versão {hash} não é a do relato atual"),
            "Próximo: rodar vostok bug check r.md e mostrar o relato de novo",
        ],
    );
    assert_eq!(read(&project, "r.md"), edited);
    assert_eq!(fake.calls(), "");
}

#[test]
fn suggest_publish_refuses_an_old_version() {
    let project = project_with("s.md", SUGGESTION);
    let fake = FakeGitHub::new().authenticated().with_uname();
    let (code, stdout, stderr) = publish(&project, &fake, "suggest", &["s.md", "--versao", OLD]);
    assert_eq!(code, 3, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &[
            "Parar: a versão 000000000000 não é a da sugestão atual",
            "Próximo: rodar vostok suggest check s.md e mostrar a sugestão de novo",
        ],
    );
    assert_eq!(fake.calls(), "");
}

#[test]
fn bug_publish_without_gh_prints_the_link_and_asks_for_the_number() {
    let project = project_with("r.md", REPORT);
    let fake = FakeGitHub::without_gh().with_uname();
    let hash = version_of(&project, &fake, "bug", "r.md");
    let (code, stdout, stderr) = publish(&project, &fake, "bug", &["r.md", "--versao", &hash]);
    assert_eq!(code, 4, "{stdout}{stderr}");
    let link = "https://github.com/Ishtar-Sink/Vostok/issues/new?title=%5Bharness-bug%5D%20x&body=";
    assert!(
        stdout.lines().any(|line| line.starts_with(link)),
        "{stdout}"
    );
    assert_ends_with(
        &stdout,
        &[
            "Parar: crie a issue pelo link e informe o número",
            &format!("Próximo: perguntar ao usuário o número da issue e rodar vostok bug publish r.md --versao {hash} --numero <N>"),
        ],
    );
    assert_eq!(read(&project, "r.md"), REPORT);
    no_gh_api(&fake.calls());
}

#[test]
fn bug_publish_with_the_number_checks_the_prefix_through_curl() {
    let project = project_with("r.md", REPORT);
    let fake = FakeGitHub::without_gh().with_uname();
    fake.get("issues/41", 200, &issue_json(41, "[harness-bug] x"));
    let hash = version_of(&project, &fake, "bug", "r.md");
    let args = ["r.md", "--versao", &hash, "--numero", "41"];
    let (code, stdout, stderr) = publish(&project, &fake, "bug", &args);
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &[
            &format!("Issue registrada: {ISSUE_URL}"),
            "Próximo: responder ao usuário",
        ],
    );
    let content = read(&project, "r.md");
    assert!(content.contains("issue: 41\n"), "{content}");
    let calls = fake.calls();
    assert!(
        calls
            .lines()
            .any(|line| line.starts_with("curl ")
                && line.contains("repos/Ishtar-Sink/Vostok/issues/41")),
        "{calls}"
    );
    no_gh_api(&calls);
}

#[test]
fn bug_publish_refuses_a_number_without_the_prefix() {
    let project = project_with("r.md", REPORT);
    let fake = FakeGitHub::without_gh().with_uname();
    fake.get("issues/41", 200, &issue_json(41, "Trava sem prefixo"));
    let hash = version_of(&project, &fake, "bug", "r.md");
    let args = ["r.md", "--versao", &hash, "--numero", "41"];
    let (code, stdout, stderr) = publish(&project, &fake, "bug", &args);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &[&format!("Próximo: conferir o número da issue com o usuário e rodar vostok bug publish r.md --versao {hash} --numero <N>")],
    );
    for expected in ["Erro:", "#41", "Trava sem prefixo", "[harness-bug]"] {
        assert!(stderr.contains(expected), "{expected}:\n{stderr}");
    }
    assert_eq!(read(&project, "r.md"), REPORT);
}

#[test]
fn suggest_publish_refuses_the_prefix_of_another_type() {
    let project = project_with("s.md", SUGGESTION);
    let fake = FakeGitHub::without_gh().with_uname();
    fake.get("issues/41", 200, &issue_json(41, "[harness-feature] y"));
    let hash = version_of(&project, &fake, "suggest", "s.md");
    let args = ["s.md", "--versao", &hash, "--numero", "41"];
    let (code, stdout, stderr) = publish(&project, &fake, "suggest", &args);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &[&format!("Próximo: conferir o número da issue com o usuário e rodar vostok suggest publish s.md --versao {hash} --numero <N>")],
    );
    assert!(stderr.contains("[harness-improvement]"), "{stderr}");
    assert_eq!(read(&project, "s.md"), SUGGESTION);
}

#[test]
fn bug_publish_refuses_a_report_already_published() {
    let project = project_with("r.md", &REPORT.replace("issue: null", "issue: 36"));
    let fake = FakeGitHub::new().authenticated().with_uname();
    let hash = version_of(&project, &fake, "bug", "r.md");
    let (code, stdout, stderr) = publish(&project, &fake, "bug", &["r.md", "--versao", &hash]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &["Próximo: responder ao usuário que o relato já está na issue #36"],
    );
    assert!(
        stderr.contains("r.md já foi publicado na issue #36"),
        "{stderr}"
    );
    assert_eq!(fake.calls(), "");
}

#[test]
fn bug_publish_stops_on_personal_data_before_the_version() {
    let content = REPORT.replace("A tarefa bloqueia.", "A tarefa bloqueia em /home/fulano/x.");
    let project = project_with("r.md", &content);
    let fake = FakeGitHub::new().authenticated().with_uname();
    let (code, stdout, stderr) = publish(&project, &fake, "bug", &["r.md", "--versao", OLD]);
    assert_eq!(code, 3, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &[
            "Parar: o arquivo tem dado pessoal ou segredo",
            "Próximo: trocar os achados por exemplos neutros e rodar vostok bug check r.md",
        ],
    );
    assert_line(&stdout, "Dado pessoal no arquivo r.md; nada foi alterado:");
    assert_eq!(fake.calls(), "");
}

#[test]
fn bug_publish_refuses_a_malformed_report_with_the_next_step() {
    let content = REPORT.replace("## Causa provável\n\nDesconhecida.\n\n", "");
    let project = project_with("r.md", &content);
    let fake = FakeGitHub::new().authenticated().with_uname();
    let (code, stdout, stderr) = publish(&project, &fake, "bug", &["r.md", "--versao", OLD]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &["Próximo: corrigir o erro acima, rodar vostok bug check r.md e mostrar de novo"],
    );
    assert!(stderr.contains("Erro:"), "{stderr}");
    assert!(
        stderr.contains("seção ausente: ## Causa provável"),
        "{stderr}"
    );
}

#[test]
fn bug_publish_without_the_version_shows_the_usage() {
    let project = project_with("r.md", REPORT);
    let fake = FakeGitHub::new().authenticated().with_uname();
    let (code, stdout, stderr) = publish(&project, &fake, "bug", &["r.md"]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &["Próximo: rodar vostok bug check <arquivo> e usar a versão impressa em vostok bug publish <arquivo> --versao <hash>"],
    );
    assert!(
        stderr.contains("Uso: vostok bug publish <arquivo> --versao <hash> [--numero <N>]"),
        "{stderr}"
    );
    assert_eq!(fake.calls(), "");
}

#[test]
fn bug_publish_reports_a_missing_issue_number() {
    let project = project_with("r.md", REPORT);
    let fake = FakeGitHub::without_gh().with_uname();
    let hash = version_of(&project, &fake, "bug", "r.md");
    let args = ["r.md", "--versao", &hash, "--numero", "41"];
    let (code, stdout, stderr) = publish(&project, &fake, "bug", &args);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &["Próximo: conferir o número da issue com o usuário e rodar o comando de novo"],
    );
    assert!(stderr.contains("#41"), "{stderr}");
    assert_eq!(read(&project, "r.md"), REPORT);
}

#[test]
fn bug_publish_without_gh_and_curl_asks_to_install() {
    let project = project_with("r.md", REPORT);
    let fake = FakeGitHub::without_tools().with_uname();
    let hash = version_of(&project, &fake, "bug", "r.md");
    let (code, stdout, stderr) = publish(&project, &fake, "bug", &["r.md", "--versao", &hash]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &["Próximo: instalar o gh (e rodar gh auth login) ou o curl e rodar o comando de novo"],
    );
    assert!(stderr.contains("gh") && stderr.contains("curl"), "{stderr}");
}

#[test]
fn bug_publish_refuses_a_created_issue_without_number() {
    let project = project_with("r.md", REPORT);
    let fake = FakeGitHub::new().authenticated().with_uname();
    let created = r#"{"html_url":"https://github.com/Ishtar-Sink/Vostok/issues/41"}"#;
    fake.respond("POST", &format!("{REPO}/issues"), 201, created);
    let hash = version_of(&project, &fake, "bug", "r.md");
    let (code, stdout, stderr) = publish(&project, &fake, "bug", &["r.md", "--versao", &hash]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &["Próximo: conferir no repositório se a issue foi criada antes de rodar o comando de novo"],
    );
    assert!(
        stderr.contains("o GitHub não devolveu o número da issue criada"),
        "{stderr}"
    );
    assert_eq!(read(&project, "r.md"), REPORT);
}
