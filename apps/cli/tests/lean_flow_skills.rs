//! Regra e modelos do fluxo enxuto no harness instalado, como o `context load` os imprime
//! (SPEC-130, TASK-04).

mod common;

use common::vostok_at;
use tempfile::TempDir;
use vostok::output_budget::OUTPUT_LIMIT;

const SECTION: &str = "## Preciso de você";
const FILE_MARK: &str = "--- arquivo: ";
const RULES: &str = "rules/agent/responses.md";
const GENERAL: &str = "templates/responses/general.md";
const COMPLETION: &str = "templates/responses/completion.md";

fn installed_context() -> String {
    let dir = TempDir::new().unwrap();
    vostok_at(dir.path())
        .args(["init", "--yes", "--tools", "claude-code"])
        .assert()
        .success();
    let output = vostok_at(dir.path())
        .args(["context", "load"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

fn file_block<'a>(context: &'a str, path: &str) -> &'a str {
    let header = format!("{FILE_MARK}{path} ---");
    let start = context
        .find(&header)
        .unwrap_or_else(|| panic!("{path} fora do contexto"))
        + header.len();
    let rest = &context[start..];
    &rest[..rest.find(FILE_MARK).unwrap_or(rest.len())]
}

fn rule(context: &str) -> String {
    file_block(context, RULES)
        .lines()
        .find(|line| line.starts_with("[agent/responses-08]:"))
        .expect("regra [agent/responses-08] no contexto")
        .to_string()
}

#[track_caller]
fn assert_has(text: &str, expected: &[&str]) {
    for part in expected {
        assert!(text.contains(part), "falta '{part}' em:\n{text}");
    }
}

#[test]
fn ct19_general_and_completion_end_with_what_depends_on_the_user() {
    let context = installed_context();
    for path in [GENERAL, COMPLETION] {
        let block = file_block(&context, path);
        let titles: Vec<&str> = block
            .lines()
            .filter(|line| line.starts_with("## "))
            .collect();
        assert_eq!(titles.last(), Some(&SECTION), "{path}");
        assert_eq!(titles.iter().filter(|line| **line == SECTION).count(), 1);
        assert!(block.trim_end().ends_with("#{NEEDS_USER}"), "{block}");
        assert_has(block, &["uma ação por item", "omita a seção inteira"]);
    }
    assert!(!file_block(&context, GENERAL).contains("NEXT_STEP"));
    assert!(context.chars().count() < OUTPUT_LIMIT);
    assert!(!context.contains("Continua:"));
}

#[test]
fn ct19_rule_repeats_the_item_until_it_is_resolved() {
    assert_has(
        &rule(&installed_context()),
        &[
            "só na seção `## Preciso de você`",
            "no fim da mensagem",
            "em toda mensagem até ser resolvido",
            "durante o trabalho",
            "[agent/responses-05]",
        ],
    );
}

#[test]
fn cb15_only_the_resolved_item_leaves_the_section() {
    assert_has(
        &rule(&installed_context()),
        &[
            "o item resolvido sai e os outros continuam",
            "Sugestão de próximo passo não entra",
        ],
    );
}

const NEW_FLOW: &str = "tarefa com `flow: 2` no `estado.yml`";
const FORMATS: &str = "skills/default/approve-plan/references/formatos.md";
const EVIDENCE_RULE: &str = "rules/agent/evidence.md";
const FLOW_SKILLS: [&str; 7] = [
    "approve-plan",
    "adjust-task",
    "create-task",
    "execute-task",
    "finish-task",
    "finalize-spec",
    "conduct",
];

const CATALOG: &str = "context/skill-catalog.md";
const DETAIL_SKILLS: [&str; 3] = ["approve-plan", "adjust-task", "create-task"];
const DETAIL_TEXT: &str =
    "escreva `executivo.md` e `tecnico.md` completos, uma vez só, e não escreva o `entrega.md`";
const OLD_REFUSAL: &str = "não escreva `executivo.md` nem `tecnico.md`";
/// Termos do resumo que saiu do fluxo.
const REMOVED: [&str; 6] = [
    "resumo.md",
    "Vai mudar",
    "Ficou pronto",
    "summary_max_chars",
    "TASK_SUMMARY",
    "resumo curto",
];

fn skill_path(name: &str) -> String {
    format!("skills/default/{name}/SKILL.md")
}

fn persona_path(name: &str) -> String {
    format!("personas/{name}.md")
}

fn embedded(path: &str) -> String {
    let bytes = vostok::embedded::file(path).unwrap_or_else(|| panic!("{path} fora do pacote"));
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// Exige cada trecho numa linha só do arquivo empacotado e imprime o que achou.
#[track_caller]
fn assert_lines(path: &str, expected: &[&str]) {
    let text = embedded(path);
    for part in expected {
        assert!(
            text.lines().any(|line| line.contains(part)),
            "falta '{part}' em {path}"
        );
        println!("ok {path}: {part}");
    }
}

#[track_caller]
fn assert_lacks(path: &str, removed: &[&str]) {
    let text = embedded(path);
    for part in removed {
        assert!(!text.contains(part), "'{part}' ainda está em {path}");
    }
    println!("ok {path}: sem {}", removed.join(", "));
}

#[track_caller]
fn assert_skills(names: &[&str], expected: &[&str]) {
    for name in names {
        assert_lines(&skill_path(name), expected);
    }
}

#[test]
fn ct20_skills_say_which_tasks_follow_the_new_flow() {
    assert_skills(&FLOW_SKILLS, &[NEW_FLOW]);
}

#[test]
fn ct20_detail_skills_write_the_two_documents() {
    assert_skills(&DETAIL_SKILLS, &[DETAIL_TEXT]);
    for name in DETAIL_SKILLS {
        assert_lacks(&skill_path(name), &[OLD_REFUSAL]);
    }
}

#[test]
fn ct20_approve_plan_describes_the_full_task() {
    let described = "(resumo executivo, detalhes técnicos e card para board)";
    assert_lines(&skill_path("approve-plan"), &[described]);
    assert_lines(CATALOG, &[described]);
}

#[test]
fn ct20_only_risk_tasks_are_rehearsed_and_reviewed() {
    assert_skills(&["approve-plan", "adjust-task"], &["Só a tarefa de risco"]);
}

#[test]
fn ct20_personas_describe_the_new_flow() {
    for (name, parts) in [
        ("arquiteto", &["`Decisões`", "`tecnico.md`"][..]),
        ("engenheiro", &["só para tirar uma dúvida"][..]),
        ("qa-lead", &["`Título:`, `Mostra:`, `Testes:`"][..]),
        ("desenvolvedor", &["`entrega.md`"][..]),
    ] {
        assert_lines(&persona_path(name), parts);
    }
}

#[test]
fn ct20_formats_and_rule_describe_test_evidence() {
    assert_lines(FORMATS, &["`#{TASK_DECISIONS}`", "`Testes:`"]);
    assert_lines(EVIDENCE_RULE, &["[agent/evidence-05]"]);
    for path in [FORMATS, EVIDENCE_RULE] {
        assert_lines(
            path,
            &["`Título:`", "`Mostra:`", "`--reporter=verbose`", "`-v`"],
        );
    }
}

#[test]
fn ct20_executor_writes_the_delivery_without_subagent() {
    assert_skills(
        &["execute-task", "finish-task"],
        &[
            "`entrega.md`",
            "sem subagente",
            "sem reescrever `executivo.md` nem `tecnico.md`",
            "`## O que foi executado`, `## Problemas encontrados` e `## Como interpretar as evidências`",
        ],
    );
    let text = embedded(&skill_path("execute-task"));
    let order = "depois das evidências geradas e antes de pedir a conferência";
    let delivery = text.find(order).expect("a ordem da entrega");
    let evidence = text
        .find("O `vostok task wave close` do passo 6 já gerou as evidências")
        .expect("o passo das evidências");
    let question = text.find("Faça uma única pergunta").expect("a conferência");
    assert!(evidence < delivery && delivery < question);
}

#[test]
fn cb18_refused_print_updates_the_delivery() {
    assert_skills(&["execute-task"], &["atualize o `entrega.md`"]);
}

#[test]
fn ct20_blocking_finding_in_scope_is_fixed_without_asking() {
    assert_skills(&["execute-task", "finish-task"], &["corrija sem perguntar"]);
}

#[test]
fn ct20_delivery_is_explained_before_it_is_used() {
    let explained = "explique ao usuário qual critério não fecha";
    let delivery = "--delivery <IDs>";
    let names = ["execute-task", "finish-task", "conduct"];
    assert_skills(&names, &[explained, delivery, "vostok task later add"]);
    for name in names {
        let text = embedded(&skill_path(name));
        assert!(text.find(explained) < text.find(delivery), "{name}");
    }
}

#[test]
fn ct20_conduct_asks_for_the_prints_once() {
    assert_skills(&["conduct"], &["numa única pergunta", "tarefa livre"]);
}

#[test]
fn ct20_finish_blocks_regression_only_when_worse() {
    assert_skills(&["finish-task"], &["só bloqueia quando piora"]);
}

#[test]
fn ct20_final_sources_use_delivery_and_decisions() {
    assert_skills(&["finalize-spec"], &["`entrega.md`", "`Decisões`"]);
}

#[test]
fn ct20_no_text_mentions_the_removed_summary() {
    let mut paths: Vec<String> = FLOW_SKILLS.map(skill_path).to_vec();
    paths.extend(["arquiteto", "engenheiro", "qa-lead", "desenvolvedor"].map(persona_path));
    paths.extend([FORMATS, EVIDENCE_RULE, CATALOG].map(String::from));
    for path in paths {
        assert_lacks(&path, &REMOVED);
    }
}
