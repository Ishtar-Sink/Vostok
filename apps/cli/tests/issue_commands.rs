//! Comandos vostok issue com gh e curl falsos (SPEC-114).

mod common;

use common::github::{
    assert_ends_with, assert_line, comments, fix_comment, issue_json, json_of, logged_in,
    short_hash, with_bug_answered, FakeGitHub, REPO,
};
use common::Project;

const LINK: &str = "https://github.com/Ishtar-Sink/Vostok/issues/36";
const NEWER: &str = "999.0.0";
const OLDER: &str = "0.0.1";
const COMMENT: &str = "Corrigido na versão 999.0.0.\nObrigado pelo relato.\n";
const NEXT_NOT_HARNESS: &str = "Próximo: responder ao usuário que a issue #36 não é do harness";
const STOP_RELEASE: &str = "Parar: a release v999.0.0 ainda não foi publicada";
const NEXT_RELEASE: &str =
    "Próximo: responder ao usuário que a validação fica para depois da release";

fn run(project: &Project, fake: &FakeGitHub, args: &[&str]) -> (i32, String, String) {
    let mut full = vec!["issue"];
    full.extend_from_slice(args);
    fake.run(project, &full)
}

/// `vostok issue comment 36 --arquivo c.md` com os argumentos de `extra`.
fn run_comment(project: &Project, fake: &FakeGitHub, extra: &[&str]) -> (i32, String, String) {
    let mut args = vec!["comment", "36", "--arquivo", "c.md"];
    args.extend_from_slice(extra);
    run(project, fake, &args)
}

fn comment_project(fake: &FakeGitHub, title: &str) -> Project {
    let project = Project::new();
    std::fs::write(project.root().join("c.md"), COMMENT).expect("gravar c.md");
    fake.get("issues/36", 200, &issue_json(36, title));
    project
}

fn write_spec(project: &Project, relative: &str, id: &str, issue: u64) {
    let path = project.harness().join(relative);
    std::fs::create_dir_all(path.parent().expect("pasta da spec")).expect("criar a pasta");
    let content = format!("---\nid: {id}\nissue: {issue}\n---\n\n# {id}\n");
    std::fs::write(path, content).expect("gravar a spec");
}

#[test]
fn fixes_without_gh_asks_for_the_issue_number() {
    let project = Project::new();
    let fake = FakeGitHub::without_gh();
    let (code, stdout, _) = run(&project, &fake, &["fixes"]);
    assert_eq!(code, 4, "{stdout}");
    assert_ends_with(
        &stdout,
        &[
            "Parar: sem o gh autenticado, a CLI não sabe quais issues são suas",
            "Próximo: perguntar ao usuário o número da issue e rodar vostok issue status <N>",
        ],
    );
}

#[test]
fn fixes_without_answered_issues_stops_for_the_user() {
    let project = Project::new();
    let fake = FakeGitHub::new().authenticated();
    let mut pull = json_of(&issue_json(42, "[harness-bug] PR"));
    pull["pull_request"] = serde_json::json!({ "url": "x" });
    logged_in(
        &fake,
        &[
            issue_json(40, "[harness-bug] Sem resposta"),
            issue_json(41, "[harness-feature] Recurso"),
            pull.to_string(),
        ],
    );
    fake.get(&comments(40), 200, r#"[{"body":"oi"}]"#);
    fake.get(
        &comments(41),
        200,
        r#"[{"body":"<!-- vostok:release -->\nSaiu na 999.0.0."}]"#,
    );
    fake.get(&comments(42), 200, &fix_comment(NEWER));
    let (code, stdout, _) = run(&project, &fake, &["fixes"]);
    assert_eq!(code, 4, "{stdout}");
    assert_ends_with(
        &stdout,
        &[
            "Parar: nenhuma issue de defeito respondida",
            "Próximo: responder ao usuário",
        ],
    );
    let (code, stdout, _) = run(&project, &fake, &["fixes", "--json"]);
    assert_eq!(code, 4, "{stdout}");
    let value = json_of(&stdout);
    assert_eq!(value["issues"], serde_json::json!([]));
    assert_eq!(value["codigo"], 4);
    assert_eq!(value["parar"], "nenhuma issue de defeito respondida");
}

#[test]
fn fixes_with_one_answered_issue_prints_the_version_and_the_steps() {
    let project = Project::new();
    let fake = FakeGitHub::new().authenticated();
    logged_in(&fake, &[issue_json(36, "[harness-bug] Trava 36")]);
    with_bug_answered(&fake, 36, NEWER, true);
    let (code, stdout, stderr) = run(&project, &fake, &["fixes"]);
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert_line(&stdout, "Versão citada: 999.0.0");
    assert_line(&stdout, "Release publicada: sim");
    assert_line(&stdout, "2. Rode vostok update.");
    assert_ends_with(
        &stdout,
        &["Próximo: reinstalar o vostok 999.0.0 pelos passos da resposta e rodar vostok update"],
    );
    let (code, stdout, _) = run(&project, &fake, &["fixes", "--json"]);
    assert_eq!(code, 0, "{stdout}");
    let value = json_of(&stdout);
    assert_eq!(value["issues"][0]["numero"], 36);
    assert_eq!(value["issues"][0]["versao_citada"], "999.0.0");
    assert_eq!(value["issues"][0]["release_publicada"], true);
    assert_eq!(value["issues"][0]["instalada_mais_antiga"], true);
    assert_eq!(value["codigo"], 0);
}

#[test]
fn fixes_with_an_installed_version_not_older_says_update() {
    let project = Project::new();
    let fake = FakeGitHub::new().authenticated();
    logged_in(&fake, &[issue_json(36, "[harness-bug] Trava 36")]);
    with_bug_answered(&fake, 36, OLDER, true);
    let (code, stdout, stderr) = run(&project, &fake, &["fixes"]);
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &["Próximo: rodar vostok update e seguir os passos da resposta"],
    );
}

#[test]
fn fixes_with_two_answered_issues_lists_them_and_stops() {
    let project = Project::new();
    let fake = FakeGitHub::new().authenticated();
    logged_in(
        &fake,
        &[
            issue_json(36, "[harness-bug] Trava 36"),
            issue_json(37, "[harness-bug] Trava 37"),
        ],
    );
    with_bug_answered(&fake, 36, NEWER, true);
    with_bug_answered(&fake, 37, NEWER, true);
    let (code, stdout, _) = run(&project, &fake, &["fixes"]);
    assert_eq!(code, 4, "{stdout}");
    assert_eq!(
        stdout
            .lines()
            .filter(|line| line.starts_with("#36 "))
            .count(),
        1,
        "{stdout}"
    );
    assert_eq!(
        stdout
            .lines()
            .filter(|line| line.starts_with("#37 "))
            .count(),
        1,
        "{stdout}"
    );
    assert_ends_with(
        &stdout,
        &[
            "Parar: 2 issues de defeito respondidas",
            "Próximo: perguntar ao usuário qual issue validar e rodar vostok issue status <N>",
        ],
    );
    let (_, stdout, _) = run(&project, &fake, &["fixes", "--json"]);
    assert_eq!(json_of(&stdout)["issues"].as_array().map(Vec::len), Some(2));
}

#[test]
fn fixes_stops_when_the_release_is_not_published() {
    let project = Project::new();
    let fake = FakeGitHub::new().authenticated();
    logged_in(&fake, &[issue_json(36, "[harness-bug] Trava 36")]);
    with_bug_answered(&fake, 36, NEWER, false);
    let (code, stdout, _) = run(&project, &fake, &["fixes"]);
    assert_eq!(code, 4, "{stdout}");
    assert_ends_with(&stdout, &[STOP_RELEASE, NEXT_RELEASE]);
}

#[test]
fn status_shows_every_field_through_the_public_api() {
    let project = Project::new();
    write_spec(&project, "work/specs/draft/SPEC-001-a.md", "SPEC-001", 36);
    write_spec(&project, "work/.archive/SPEC-002/spec.md", "SPEC-002", 36);
    write_spec(&project, "work/specs/refined/SPEC-003-b.md", "SPEC-003", 37);
    let fake = FakeGitHub::without_gh();
    with_bug_answered(&fake, 36, NEWER, true);
    fake.get("issues/36", 200, &issue_json(36, "[harness-bug] Trava"));
    let (code, stdout, stderr) = run(&project, &fake, &["status", "36"]);
    assert_eq!(code, 0, "{stdout}{stderr}");
    let installed = format!("Versão instalada: {}", env!("CARGO_PKG_VERSION"));
    let link = format!("Link: {LINK}");
    for line in [
        "Issue #36: [harness-bug] Trava",
        "Tipo: bug",
        "Estado: open",
        "Resposta da correção: sim",
        "Versão citada: 999.0.0",
        "Release publicada: sim",
        installed.as_str(),
        "Specs ligadas: SPEC-001, SPEC-002",
        link.as_str(),
    ] {
        assert_line(&stdout, line);
    }
    let calls = fake.calls();
    assert!(!calls.is_empty(), "sem chamadas registradas");
    assert!(
        calls.lines().all(|line| line.starts_with("curl ")),
        "{calls}"
    );
    let (_, stdout, _) = run(&project, &fake, &["status", "36", "--json"]);
    assert_eq!(
        json_of(&stdout)["issue"]["specs"],
        serde_json::json!(["SPEC-001", "SPEC-002"])
    );
}

#[test]
fn status_without_the_fix_answer_says_no() {
    let project = Project::new();
    let fake = FakeGitHub::without_gh();
    fake.get("issues/36", 200, &issue_json(36, "[harness-bug] Trava"));
    fake.get("issues/36/comments?per_page=100", 200, "[]");
    let (code, stdout, stderr) = run(&project, &fake, &["status", "36"]);
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert_line(&stdout, "Resposta da correção: não");
    assert_ends_with(&stdout, &["Próximo: responder ao usuário"]);
}

#[test]
fn status_stops_when_the_release_is_not_published() {
    let project = Project::new();
    let fake = FakeGitHub::without_gh();
    with_bug_answered(&fake, 36, NEWER, false);
    let (code, stdout, _) = run(&project, &fake, &["status", "36"]);
    assert_eq!(code, 4, "{stdout}");
    assert_ends_with(&stdout, &[STOP_RELEASE, NEXT_RELEASE]);
}

#[test]
fn status_refuses_an_issue_without_prefix() {
    let project = Project::new();
    let fake = FakeGitHub::without_gh();
    fake.get("issues/36", 200, &issue_json(36, "Trava sem prefixo"));
    let (code, stdout, stderr) = run(&project, &fake, &["status", "36"]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert_ends_with(&stdout, &[NEXT_NOT_HARNESS]);
    for piece in [
        "Erro:",
        "Trava sem prefixo",
        "[harness-bug]",
        "[harness-improvement]",
        "[harness-feature]",
    ] {
        assert!(stderr.contains(piece), "sem {piece:?}:\n{stderr}");
    }
}

#[test]
fn status_reports_the_rate_limit() {
    let project = Project::new();
    let fake = FakeGitHub::without_gh();
    for status in [403, 429] {
        let message = r#"{"message":"API rate limit exceeded"}"#;
        fake.respond("GET", &format!("{REPO}/issues/36"), status, message);
        let (code, stdout, stderr) = run(&project, &fake, &["status", "36"]);
        assert_eq!(code, 1, "{stdout}{stderr}");
        assert_ends_with(
            &stdout,
            &["Próximo: esperar o limite de requisições ou autenticar o gh com gh auth login e rodar o comando de novo"],
        );
        assert!(stderr.contains(&format!("HTTP {status}")), "{stderr}");
        assert!(stderr.contains("gh auth login"), "{stderr}");
    }
}

#[test]
fn status_reports_a_missing_issue() {
    let project = Project::new();
    let fake = FakeGitHub::without_gh();
    let (code, stdout, stderr) = run(&project, &fake, &["status", "36"]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert!(
        stderr.contains("#36") && stderr.contains("Ishtar-Sink/Vostok"),
        "{stderr}"
    );
}

#[test]
fn status_without_gh_and_curl_asks_to_install() {
    let project = Project::new();
    let fake = FakeGitHub::without_tools();
    let (code, stdout, stderr) = run(&project, &fake, &["status", "36"]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert!(stderr.contains("gh") && stderr.contains("curl"), "{stderr}");
}

#[test]
fn comment_shows_the_text_and_the_version_without_publishing() {
    let fake = FakeGitHub::new().authenticated();
    let project = comment_project(&fake, "[harness-bug] Trava");
    let hash = short_hash(COMMENT);
    let (code, stdout, stderr) = run_comment(&project, &fake, &[]);
    assert_eq!(code, 4, "{stdout}{stderr}");
    assert!(stdout.contains(COMMENT), "{stdout}");
    assert_line(&stdout, &format!("Versão: {hash}"));
    let next = format!("Próximo: vostok issue comment 36 --arquivo c.md --versao {hash}");
    assert_ends_with(
        &stdout,
        &[
            "Parar: mostre o comentário ao usuário e peça a autorização",
            next.as_str(),
        ],
    );
    let (code, stdout, _) = run_comment(&project, &fake, &["--fechar"]);
    assert_eq!(code, 4, "{stdout}");
    assert_ends_with(&stdout, &[format!("{next} --fechar").as_str()]);
    assert!(!fake.calls().contains("--method POST"), "{}", fake.calls());
}

#[test]
fn comment_with_the_version_publishes_and_closes() {
    let fake = FakeGitHub::new().authenticated();
    let project = comment_project(&fake, "[harness-bug] Trava");
    let published = format!(r#"{{"html_url":"{LINK}#issuecomment-1"}}"#);
    fake.respond(
        "POST",
        &format!("{REPO}/issues/36/comments"),
        201,
        &published,
    );
    fake.respond(
        "PATCH",
        &format!("{REPO}/issues/36"),
        200,
        r#"{"state":"closed"}"#,
    );
    let hash = short_hash(COMMENT);
    let (code, stdout, stderr) = run_comment(&project, &fake, &["--versao", &hash, "--fechar"]);
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert_line(
        &stdout,
        &format!("Comentário publicado: {LINK}#issuecomment-1"),
    );
    assert_line(&stdout, "Issue fechada: #36");
    assert_ends_with(&stdout, &["Próximo: responder ao usuário"]);
    let calls = fake.calls();
    let post = calls.find("--method POST").expect("chamada do POST");
    let patch = calls.find("--method PATCH").expect("chamada do PATCH");
    assert!(post < patch, "{calls}");
    let input = fake.stdin();
    assert!(input.contains("\"body\""), "{input}");
    assert!(input.contains("Corrigido na versão 999.0.0."), "{input}");
    assert!(input.contains("Obrigado pelo relato."), "{input}");
    assert!(input.contains(r#""state":"closed""#), "{input}");
}

#[test]
fn comment_with_an_old_version_stops_for_the_agent() {
    let fake = FakeGitHub::new().authenticated();
    let project = comment_project(&fake, "[harness-bug] Trava");
    let (code, stdout, stderr) = run_comment(&project, &fake, &["--versao", "000000000000"]);
    assert_eq!(code, 3, "{stdout}{stderr}");
    assert_ends_with(
        &stdout,
        &[
            "Parar: a versão 000000000000 não é a do comentário atual",
            "Próximo: vostok issue comment 36 --arquivo c.md",
        ],
    );
    assert!(!fake.calls().contains("--method"), "{}", fake.calls());
}

#[test]
fn comment_without_gh_stops_with_the_text_and_the_link() {
    let fake = FakeGitHub::without_gh();
    let project = comment_project(&fake, "[harness-bug] Trava");
    let hash = short_hash(COMMENT);
    let (code, stdout, stderr) = run_comment(&project, &fake, &["--versao", &hash, "--fechar"]);
    assert_eq!(code, 4, "{stdout}{stderr}");
    assert!(stdout.contains(COMMENT), "{stdout}");
    assert!(stdout.contains(LINK), "{stdout}");
    assert_ends_with(
        &stdout,
        &[
            "Parar: sem o gh autenticado, cole o comentário na issue pelo link e feche a issue",
            "Próximo: responder ao usuário",
        ],
    );
    assert!(
        !fake.calls().lines().any(|line| line.starts_with("gh ")),
        "{}",
        fake.calls()
    );
}

#[test]
fn comment_refuses_an_issue_without_prefix() {
    let fake = FakeGitHub::without_gh();
    let project = comment_project(&fake, "Trava sem prefixo");
    let (code, stdout, stderr) = run_comment(&project, &fake, &[]);
    assert_eq!(code, 1, "{stdout}{stderr}");
    assert_ends_with(&stdout, &[NEXT_NOT_HARNESS]);
}
