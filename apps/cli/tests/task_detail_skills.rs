//! Skills no ciclo por dependências, instaladas pelo vostok update (SPEC-109, CT-13, CT-15).

mod common;

use common::vostok_at;
use tempfile::TempDir;

const RECADO: [&str; 3] = [
    "grave cada um dos cinco arquivos dela assim que ele fechar",
    "devolva a linha `Parcial: <TASK_ID>: <o que falta>; ...` só com as tarefas ainda não gravadas",
    "continue o mesmo subagente com uma mensagem que pede só as tarefas da linha",
];

fn installed_skills() -> TempDir {
    let dir = TempDir::new().unwrap();
    vostok_at(dir.path())
        .args(["init", "--yes", "--tools", "codex"])
        .assert()
        .success();
    vostok_at(dir.path()).arg("update").assert().success();
    dir
}

fn skill(dir: &TempDir, name: &str) -> String {
    std::fs::read_to_string(
        dir.path()
            .join(format!("vostok/skills/default/{name}/SKILL.md")),
    )
    .unwrap()
}

fn assert_contains(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(content.contains(snippet), "{owner}: falta `{snippet}`");
    }
}

fn assert_lacks(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(!content.contains(snippet), "{owner}: sobra `{snippet}`");
    }
}

fn has_line(content: &str, line: &str) -> bool {
    content.lines().any(|candidate| candidate.trim() == line)
}

#[test]
fn ct13_approve_plan_details_only_the_ready_tasks() {
    let content = skill(&installed_skills(), "approve-plan");
    assert_contains(
        "approve-plan",
        &content,
        &[
            "vostok task detail ready <SPEC_ID>",
            "vostok task detail brief <SPEC_ID> <TASK_ID>",
            "detalhe só as tarefas da lista \"Prontas para detalhar\"",
            "vá para o passo 4, que retoma só as tarefas listadas pelo `vostok task detail ready <SPEC_ID>`",
            "`vostok task rehearse <SPEC_ID> <TASK_ID>...` com as tarefas detalhadas no passo 4",
            "version: \"1.11.0\"",
        ],
    );
    assert_lacks(
        "approve-plan",
        &content,
        &["vá para o passo 4 com as tarefas existentes do plano"],
    );
    for bare in [
        "vostok task rehearse <SPEC_ID>",
        "vostok review brief task <SPEC_ID>",
    ] {
        assert!(
            !has_line(&content, bare),
            "approve-plan: sobra a linha `{bare}`"
        );
    }
}

#[test]
fn ct13_adjust_task_has_the_detail_path() {
    let content = skill(&installed_skills(), "adjust-task");
    assert_contains(
        "adjust-task",
        &content,
        &[
            "## Caminho \"detalhar\"",
            "vostok task detail brief <SPEC_ID> <TASK_ID>",
            "vostok task detail validate <SPEC_ID> <TASK_ID>...",
            "vostok task detail record <SPEC_ID> <TASK_ID>...",
            "--antecipado",
            "só nas tarefas recém-detalhadas",
            "as demais tarefas da spec entram em \"## Contexto\"",
            "version: \"1.8.0\"",
        ],
    );
    let path = content.find("## Caminho \"detalhar\"").unwrap();
    let steps = content.find("## Passos").unwrap();
    assert!(path < steps, "adjust-task: o caminho vem depois dos passos");
}

#[test]
fn ct13_finish_task_runs_ready_after_done() {
    let content = skill(&installed_skills(), "finish-task");
    assert_contains(
        "finish-task",
        &content,
        &[
            "**Detalhar as prontas:**",
            "caminho \"detalhar\" da skill `adjust-task`",
            "version: \"1.4.0\"",
        ],
    );
    let finish = content
        .find("vostok task finish <SPEC_ID> <TASK_ID>")
        .unwrap();
    let ready = content.find("vostok task detail ready <SPEC_ID>").unwrap();
    assert!(finish < ready, "finish-task: o ready vem antes do done");
}

#[test]
fn ct13_execute_task_leaves_out_the_task_to_detail() {
    assert_contains(
        "execute-task",
        &skill(&installed_skills(), "execute-task"),
        &[
            "fica fora da onda, com o motivo `a detalhar`",
            "detalhar pela skill `adjust-task` (caminho \"detalhar\")",
            "Onda só com tarefas a detalhar",
            "version: \"1.5.0\"",
        ],
    );
}

#[test]
fn ct15_detail_message_saves_each_task_before_the_next() {
    let dir = installed_skills();
    for name in ["approve-plan", "adjust-task"] {
        let content = skill(&dir, name);
        assert_contains(name, &content, &RECADO);
        assert_contains(
            name,
            &content,
            &["nunca encurte a investigação para gravar antes"],
        );
    }
}

#[test]
fn ct10_detail_message_uses_the_brief() {
    let dir = installed_skills();
    for name in ["approve-plan", "adjust-task"] {
        let content = skill(&dir, name);
        assert_contains(
            name,
            &content,
            &[
                "Rode `vostok task detail brief <SPEC_ID> <TASK_ID>` e leia primeiro só os trechos que ele lista",
                "leia além dos trechos quando a tarefa pedir e diga no retorno o que leu a mais",
            ],
        );
    }
}

#[test]
fn ct10_detail_message_saves_each_file_when_it_closes() {
    let dir = installed_skills();
    for name in ["approve-plan", "adjust-task"] {
        let content = skill(&dir, name);
        assert_contains(
            name,
            &content,
            &["grave cada um dos cinco arquivos dela assim que ele fechar"],
        );
        assert_lacks(name, &content, &["grave os cinco arquivos dela"]);
    }
}

#[test]
fn ct10_detail_message_does_not_cite_turns() {
    let dir = installed_skills();
    for name in ["approve-plan", "adjust-task"] {
        let content = skill(&dir, name);
        assert_lacks(name, &content, &["turno"]);
    }
}

#[test]
fn ct10_approve_plan_caps_the_tasks_per_subagent() {
    let dir = installed_skills();
    let content = skill(&dir, "approve-plan");
    assert_contains(
        "approve-plan",
        &content,
        &[
            "no máximo `detail_tasks_per_subagent` tarefas",
            "Tarefas por subagente de passada única: N",
        ],
    );
}
