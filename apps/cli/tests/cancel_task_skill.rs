mod common;

use common::vostok_at;
use std::fs;
use tempfile::TempDir;

fn installed() -> TempDir {
    let dir = TempDir::new().unwrap();
    vostok_at(dir.path())
        .args(["init", "--yes"])
        .assert()
        .success();
    dir
}

#[test]
fn cancel_task_skill_is_installed_with_redirects_and_catalog() {
    let dir = installed();
    for folder in [".claude/skills", ".agents/skills", ".cursor/skills"] {
        let redirect = fs::read_to_string(dir.path().join(folder).join("cancel-task/SKILL.md"))
            .unwrap_or_else(|_| panic!("{folder}: atalho da skill ausente"));
        assert!(
            redirect.contains("`vostok/skills/default/cancel-task/SKILL.md`"),
            "{folder}: redirecionamento sem o caminho instalado"
        );
    }
    let catalog = fs::read_to_string(dir.path().join("vostok/context/skill-catalog.md")).unwrap();
    assert!(catalog
        .lines()
        .any(|line| line.starts_with("| cancel-task |")
            && line.contains("`../skills/default/cancel-task`")));
}

#[test]
fn cancel_task_skill_context_loads_the_tasks_config() {
    let dir = installed();
    let out = vostok_at(dir.path())
        .args(["context", "load", "--skill", "cancel-task"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("# Contexto adicional"));
    assert!(text.contains("--- arquivo: config/tasks.yml ---"));
    assert!(text.contains("cancelled: cancelled"));
}

#[test]
fn cancel_task_skill_confirms_the_reason_and_the_rollback() {
    let dir = installed();
    let skill = fs::read_to_string(
        dir.path()
            .join("vostok/skills/default/cancel-task/SKILL.md"),
    )
    .unwrap();
    assert!(skill.starts_with("---\nname: cancel-task\n"));
    for snippet in [
        "vostok context load --skill cancel-task",
        "vostok task cancel <SPEC_ID> <TASK_ID...> --motivo \"<motivo>\"",
        "vostok task cancel <SPEC_ID> <TASK_ID...> --rollback",
        "vostok task cancel <SPEC_ID> <TASK_ID...> --rollback --confirm --version <hash>",
        "vostok task status <SPEC_ID>",
        "template `question`",
        "template `completion`",
        "Nunca cancele uma tarefa por iniciativa própria",
        "Nunca aplique o rollback sem a confirmação do usuário",
        "finalize-spec",
    ] {
        assert!(skill.contains(snippet), "skill sem `{snippet}`");
    }
    let confirm_task = skill
        .find("### 3. Confirmar as tarefas e o motivo")
        .expect("passo 3");
    assert!(skill.find("--motivo \"<motivo>\"").unwrap() > confirm_task);
    let confirm_rollback = skill.find("### 6. Confirmar o rollback").expect("passo 6");
    assert!(skill.find("--rollback --confirm --version <hash>").unwrap() > confirm_rollback);
    assert!(!skill.contains("## Sob o aval"));
    assert!(!skill.contains("--persona"));
}
