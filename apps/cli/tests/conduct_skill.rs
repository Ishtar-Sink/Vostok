//! A skill conduct, que dá o aval da condução a uma tarefa, spec ou projeto pelo vostok conduct (SPEC-103).

mod common;

use common::vostok_at;
use std::fs;
use tempfile::TempDir;
use vostok::embedded;

fn text(path: &str) -> String {
    String::from_utf8(embedded::file(path).unwrap().to_vec()).unwrap()
}

fn skill() -> String {
    text("skills/default/conduct/SKILL.md")
}

fn assert_contains(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(content.contains(snippet), "{owner}: falta `{snippet}`");
    }
}

#[test]
fn conduct_skill_proposes_then_grants_with_the_version() {
    assert_contains(
        "conduct",
        &skill(),
        &[
            "vostok context load --skill conduct",
            "vostok conduct propose <ID>",
            "AskUserQuestion",
            "sugestão primeiro",
            "Versão:",
            "vostok conduct grant <ID> --ate <status> --versao <hash> --motivo \"<palavras do usuário>\"",
            "só depois da resposta",
            "Aval ativo:",
            "rode o `propose` de novo",
        ],
    );
}

#[test]
fn conduct_skill_without_text_asks_for_the_scope() {
    assert_contains(
        "conduct",
        &skill(),
        &[
            "vostok conduct propose",
            "Candidatos:",
            "Sem escopo:",
            "nunca escolha o escopo",
            "conduza a TASK-02 até executed",
        ],
    );
}

#[test]
fn conduct_skill_loops_on_next_until_stop() {
    let content = skill();
    assert_contains(
        "conduct",
        &content,
        &[
            "vostok conduct next <ID>",
            "Próximo:",
            "Parar:",
            "O próximo portão vem só do `next`",
            "Portão `adjust-task <SPEC_ID> <TASK_ID>...`",
            "caminho \"detalhar\" da skill `adjust-task`",
            "--etapa adjust-task",
            "approve-commit",
            "só os arquivos das tarefas da onda",
            "Tarefa `executed` ou `validating` à espera de fechamento",
            "parar-e-perguntar",
            "Com o aval ativo, não rode o `grant` de novo",
        ],
    );
    let start = content
        .find("### 4. Seguir o laço do próximo portão")
        .expect("título do passo 4");
    let end = content.find("### 5.").expect("título do passo 5");
    assert!(start < end);
}

#[test]
fn conduct_skill_stops_and_reports_progress() {
    assert_contains(
        "conduct",
        &skill(),
        &[
            "vostok conduct revoke <ID> --motivo \"<palavras do usuário>\"",
            "vostok conduct status <ID>",
            "sem nenhuma ação",
            "não há condução em andamento",
            "No pedido de parar ou na pergunta de andamento, vá direto para o passo 5, sem os passos 3 e 4.",
            "Só o pedido de condução passa por este passo.",
        ],
    );
}

#[test]
fn conduct_skill_conducts_task_spec_and_project() {
    assert_contains(
        "conduct",
        &skill(),
        &[
            "extraia só o ID",
            "TASK-NN",
            "SPEC-NNN/TASK-NN",
            "PRJ-NNN",
            "vostok project plan <PRJ_ID>",
            "uma spec filha por vez",
            "sem contorno",
            "vostok conduct grant <PRJ_ID> --ate <status> --versao <hash> --motivo \"<palavras do usuário>\"",
            "vostok conduct revoke <PRJ_ID> --motivo \"<palavras do usuário>\"",
        ],
    );
}

#[test]
fn conduct_skill_has_no_copied_aval_section() {
    let content = skill();
    assert!(!content.contains("\n## Sob o aval"));
    assert!(content.contains("bloco \"Sob o aval\" do `vostok context load`"));
    assert!(
        !content.contains("--persona"),
        "a skill não carrega persona"
    );
}

#[test]
fn conduct_skill_is_cataloged_and_redirected() {
    let dir = TempDir::new().unwrap();
    vostok_at(dir.path())
        .args(["init", "--yes"])
        .assert()
        .success();
    for folder in [".claude/skills", ".agents/skills"] {
        let redirect = fs::read_to_string(dir.path().join(folder).join("conduct/SKILL.md"))
            .unwrap_or_else(|_| panic!("{folder}: atalho da skill ausente"));
        assert!(
            redirect.contains("`vostok/skills/default/conduct/SKILL.md`"),
            "{folder}: redirecionamento sem o caminho instalado"
        );
    }
    let catalog = fs::read_to_string(dir.path().join("vostok/context/skill-catalog.md")).unwrap();
    assert!(catalog.lines().any(
        |line| line.starts_with("| conduct |") && line.contains("`../skills/default/conduct`")
    ));
}
