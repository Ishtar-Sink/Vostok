//! O `resumo.md` da tarefa nova: criação, regras, card, fontes e painel (SPEC-130, TASK-02).

mod common;
mod quick_fixture;

use common::closing;
use common::detail_fixture::{
    create_current_tasks, fill_task, set_config, two_roots_plan, two_roots_project,
};
use common::finalize_light::{full_project, passes, read, spec_with, write_spec, write_task};
use common::task_format::set_format;
use common::Project;
use quick_fixture::{assert_has, assert_line, exits, quick_project, run, verify_quick};

const TASKS: &str = "vostok/work/tasks";
const FIRST: &str = "SPEC-001/TASK-01";
const SECOND: &str = "SPEC-001/TASK-02";
const QUICK: &str = "QT-001";
const LEAN_FILES: [&str; 7] = [
    "README.md",
    "criterios.md",
    "estado.yml",
    "execucao.md",
    "registro.md",
    "resumo.md",
    "verificacao.md",
];
const PLANNED: &str = "**Vai mudar:** a tela mostra o total.";
const BOTH_PARTS: &str = "**Vai mudar:** a tela mostra o total.\n\n**Ficou pronto:** o total já aparece\nna tela inicial.\n";

/// Tarefas criadas pelos templates do pacote, sem detalhe.
fn current() -> Project {
    let project = two_roots_plan();
    create_current_tasks(&project);
    project
}

/// Conteúdo de um arquivo da tarefa, impresso: é o que vira a evidência.
fn show(project: &Project, folder: &str, name: &str) -> String {
    let text = read(project, &format!("{TASKS}/{folder}/{name}"));
    println!("\n--- {folder}/{name}\n{text}");
    text
}

fn files(project: &Project, folder: &str) -> Vec<String> {
    let dir = project.root().join(TASKS).join(folder);
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    println!("\narquivos de {folder}: {}", names.join(", "));
    names
}

fn summary(project: &Project, folder: &str, text: &str) {
    println!("\nresumo.md de {folder}: {text}");
    let path = project.root().join(TASKS).join(folder).join("resumo.md");
    std::fs::write(path, text).unwrap();
}

fn validate(project: &Project) -> (i32, String, String) {
    run(
        project,
        &["task", "detail", "validate", "SPEC-001", "TASK-01"],
        "",
    )
}

#[track_caller]
fn refused(project: &Project, text: &str, expected: &str) {
    summary(project, FIRST, text);
    let (code, _, stderr) = validate(project);
    assert_ne!(code, 0, "{text}");
    assert_has(&stderr, expected);
}

#[track_caller]
fn accepted(project: &Project, text: &str) {
    summary(project, FIRST, text);
    let (code, _, stderr) = validate(project);
    assert_eq!(code, 0, "{text}: {stderr}");
}

fn planned(letters: usize) -> String {
    format!("**Vai mudar:** {}", "a".repeat(letters))
}

fn filled() -> Project {
    let project = current();
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    fill_task(&project, "TASK-02", "RF-02");
    project
}

#[track_caller]
fn assert_lean_folder(project: &Project, folder: &str) {
    assert_eq!(files(project, folder), LEAN_FILES);
    assert_line(&show(project, folder, "estado.yml"), "flow: 2");
    let readme = show(project, folder, "README.md");
    assert_line(
        &readme,
        "- [Resumo](resumo.md): o que vai mudar e o que ficou pronto.",
    );
    for old in ["executivo.md", "tecnico.md", "TASK_DOCUMENT_LINKS"] {
        assert!(!readme.contains(old), "{old} em:\n{readme}");
    }
}

#[test]
fn summary_new_task_has_the_new_files() {
    let project = current();
    assert_lean_folder(&project, FIRST);
    let readme = show(&project, FIRST, "README.md");
    assert_line(&readme, "- **Descrição:** Faz.");
    assert!(!readme.contains("#{"), "{readme}");
}

#[test]
fn summary_old_template_creates_the_old_files() {
    let project = two_roots_project();
    let names = files(&project, FIRST);
    for (name, exists) in [
        ("executivo.md", true),
        ("tecnico.md", true),
        ("resumo.md", false),
    ] {
        assert_eq!(names.iter().any(|found| found == name), exists, "{name}");
    }
    let state = show(&project, FIRST, "estado.yml");
    assert!(
        !state.lines().any(|line| line.starts_with("flow:")),
        "{state}"
    );
    let readme = show(&project, FIRST, "README.md");
    let list = readme.split_once("## Arquivos\n\n").unwrap().1;
    let list = list.split_once("\n\n").unwrap().0;
    let today = "- [Execução](execucao.md): o que ler, mudar e os passos.\n- [Verificação](verificacao.md): baseline, comandos e evidências.\n- [Critérios](criterios.md): quando a tarefa está concluída.\n- [Resumo executivo](executivo.md)\n- [Detalhes técnicos](tecnico.md)\n- [Registro](registro.md): etapas da execução e histórico de ajustes.";
    assert_eq!(list, today);
}

#[test]
fn summary_quick_task_has_the_new_files() {
    let project = Project::new();
    passes(
        &project,
        &["task", "new", "Corrigir rótulo", "--request", "trocar"],
    );
    assert_lean_folder(&project, QUICK);
    assert_line(&show(&project, QUICK, "estado.yml"), "kind: quick");
}

#[test]
fn summary_unfilled_part_counts_as_to_detail() {
    let project = current();
    let args = ["plan", "approve", "validate", "SPEC-001"];
    let (code, stdout, stderr) = run(&project, &args, "");
    assert_ne!(code, 0);
    let output = format!("{stdout}{stderr}");
    let detailing = output
        .lines()
        .find(|line| line.contains("TASK-01") && line.contains("TASK_SUMMARY"));
    assert!(detailing.is_some(), "{output}");
    assert_has(&output, "Malformadas: nenhuma tarefa");

    let (code, stdout, _) = validate(&project);
    assert_ne!(code, 0);
    assert_line(
        &stdout,
        "Parcial: TASK-01: execucao.md, verificacao.md, criterios.md, resumo.md",
    );
}

#[test]
fn summary_plan_part_has_a_limit() {
    let project = filled();
    accepted(&project, &planned(300));
    let long = "TASK-01: a parte 'Vai mudar' do resumo.md tem 301 caracteres (máximo: 300)";
    refused(&project, &planned(301), long);
    let args = ["plan", "approve", "validate", "SPEC-001"];
    let (stdout, stderr) = exits(&project, &args, 1);
    assert_has(&format!("{stdout}{stderr}"), long);

    let missing = "TASK-01: a parte 'Vai mudar' não está em resumo.md; escreva o que a tarefa vai mudar, em linguagem simples";
    refused(&project, "**Vai mudar:**\n", missing);
    std::fs::remove_file(project.root().join(TASKS).join(FIRST).join("resumo.md")).unwrap();
    let (code, _, stderr) = validate(&project);
    assert_ne!(code, 0);
    assert_has(&stderr, missing);
}

#[test]
fn summary_done_part_is_refused_in_the_detail() {
    let project = filled();
    refused(
        &project,
        BOTH_PARTS,
        "a parte 'Ficou pronto' do resumo.md só é escrita na execução; tire-a do detalhamento",
    );
    accepted(&project, PLANNED);
}

#[test]
fn summary_limits_come_from_the_config() {
    let project = filled();
    set_config(&project, "summary_max_chars", "{ plan: 5, done: 600 }");
    refused(&project, &planned(6), "tem 6 caracteres (máximo: 5)");
    set_config(&project, "summary_max_chars", "{ plan: x, done: 600 }");
    refused(
        &project,
        &planned(5),
        "valor inválido de summary_max_chars.plan em tasks.yml: 'x'; use um número inteiro maior que zero",
    );
    let config = "vostok/config/tasks.yml";
    let kept: String = read(&project, config)
        .lines()
        .filter(|line| !line.starts_with("summary_max_chars"))
        .map(|line| format!("{line}\n"))
        .collect();
    std::fs::write(project.root().join(config), kept).unwrap();
    accepted(&project, &planned(300));
    refused(&project, &planned(301), "(máximo: 300)");
}

#[test]
fn summary_refuses_paths_commands_and_harness_terms() {
    let project = filled();
    for (text, kind, quoted) in [
        ("usa `total` na tela", "código", "`total`"),
        ("muda o main.rs agora", "caminho", "main.rs"),
        ("lê ./x agora", "caminho", "./x"),
        ("lê ~/x agora", "caminho", "~/x"),
        ("grava em /tmp.", "caminho", "/tmp"),
        ("muda a/b/c agora", "caminho", "a/b/c"),
        ("aceita --force agora", "comando", "--force"),
        ("roda vostok task agora", "comando", "vostok task"),
        ("fecha a onda.", "termo do harness", "onda"),
        ("Ondas fechadas", "termo do harness", "Ondas"),
        ("compara com o baseline", "termo do harness", "baseline"),
        ("o Coordenador lê", "termo do harness", "Coordenador"),
        ("atende o RF-08.", "termo do harness", "RF-08"),
        ("depois da TASK-02", "termo do harness", "TASK-02"),
    ] {
        let expected = format!(
            "TASK-01: a parte 'Vai mudar' do resumo.md tem {kind}: '{quoted}'; escreva em linguagem simples"
        );
        refused(&project, &format!("**Vai mudar:** {text}"), &expected);
    }
    for text in ["e/ou", "em 10/12/2026", "O Vostok avisa", "mesa redonda"] {
        accepted(&project, &format!("**Vai mudar:** {text}"));
    }
}

#[test]
fn summary_finish_needs_the_done_part() {
    let project = quick_project("pending");
    set_format(&project, QUICK, true);
    verify_quick(&project);
    // A revisão do código tem os testes dela.
    common::code_review::set_review(&project, "review:\n  code: false");
    let long = format!("**Ficou pronto:** {}", "a".repeat(601));
    for (done, expected) in [
        ("", "a parte 'Ficou pronto' não está em resumo.md; escreva o que a tarefa entregou, em linguagem simples"),
        (long.as_str(), "a parte 'Ficou pronto' do resumo.md tem 601 caracteres (máximo: 600)"),
        ("**Ficou pronto:** muda src/a/b.rs", "tem caminho: 'src/a/b.rs'; escreva em linguagem simples"),
    ] {
        summary(&project, QUICK, &format!("{PLANNED}\n\n{done}\n"));
        let (stdout, stderr) = exits(&project, &["task", "finish", QUICK], 1);
        assert_has(&format!("{stdout}{stderr}"), expected);
        assert_line(&show(&project, QUICK, "estado.yml"), "status: validating");
    }
    summary(&project, QUICK, BOTH_PARTS);
    exits(&project, &["task", "finish", QUICK], 0);
    let state = show(&project, QUICK, "estado.yml");
    assert_line(&state, "status: done");
    assert!(!state.contains("executive_hash"), "{state}");
    assert_line(
        &show(&project, QUICK, "README.md"),
        "- **Descrição:** o total já aparece na tela inicial.",
    );
}

#[test]
fn summary_describe_asks_for_the_done_part() {
    let project = quick_project("pending");
    set_format(&project, QUICK, true);
    verify_quick(&project);
    let (stdout, _) = exits(&project, &["task", "describe", QUICK], 0);
    let guide = stdout.split("\n# ").next().unwrap();
    for expected in ["Ficou pronto", "resumo.md", "600"] {
        assert_has(guide, expected);
    }
    for old in ["executivo.md", "tecnico.md"] {
        assert!(!stdout.contains(old), "{old} em:\n{stdout}");
    }
}

#[test]
fn summary_mixed_spec_follows_each_format() {
    let project = two_roots_project();
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    fill_task(&project, "TASK-02", "RF-02");
    set_format(&project, SECOND, true);
    let technical = project.root().join(TASKS).join(FIRST).join("tecnico.md");
    std::fs::write(&technical, "#{TASK_TECHNICAL}\n").unwrap();
    summary(&project, SECOND, "");
    let args = [
        "task", "detail", "validate", "SPEC-001", "TASK-01", "TASK-02",
    ];
    let (_, stderr) = exits(&project, &args, 1);
    let of = |id: &str| -> Vec<&str> { stderr.lines().filter(|l| l.contains(id)).collect() };
    let (first, second) = (of("TASK-01: ").join("\n"), of("TASK-02: ").join("\n"));
    assert_has(&first, "o documento tecnico.md de TASK-01 ainda está no template; escreva-o com o que a tarefa vai fazer");
    assert_has(&second, "a parte 'Vai mudar' não está em resumo.md");
    assert!(!first.contains("resumo.md"), "{first}");
    assert!(!second.contains("tecnico.md"), "{second}");

    std::fs::write(&technical, "Detalhes.\n").unwrap();
    summary(&project, SECOND, PLANNED);
    exits(&project, &args, 0);
}

#[test]
fn summary_decisions_survive_a_rewrite() {
    let project = closing::project("[]");
    closing::add(&project, "TASK-01", closing::PASSING);
    set_format(&project, FIRST, true);
    let before = show(&project, FIRST, "execucao.md");
    assert_has(&before, "### Decisões");
    closing::approve(&project, "TASK-01");
    assert_eq!(show(&project, FIRST, "execucao.md"), before);
}

#[test]
fn summary_sources_bring_the_summary_and_the_decisions() {
    let project = full_project();
    write_spec(&project);
    write_task(&project, FIRST, "TASK-01", "done", "RF-01");
    write_task(&project, SECOND, "TASK-02", "done", "RF-02");
    set_format(&project, SECOND, true);
    summary(&project, SECOND, BOTH_PARTS);
    let sources = passes(&project, &["finalize", "sources", "SPEC-001"]);
    let tasks = sources.split_once("### TASK-01").unwrap().1;
    let (first, second) = tasks.split_once("### TASK-02").unwrap();
    assert_has(first, "**Resumo executivo**\n\nResumo da TASK-01.\n");
    assert_has(first, "**Detalhes técnicos**\n\nTécnico da TASK-01.\n");
    assert_has(second, &format!("**Resumo**\n\n{BOTH_PARTS}"));
    assert_has(second, "**Decisões**\n\n| Decisão | Motivo |");
    assert_has(second, "| Um arquivo | Basta |");
    assert!(!second.contains("**Resumo executivo**"), "{second}");

    let execution = project.root().join(TASKS).join(SECOND).join("execucao.md");
    std::fs::write(&execution, "### Mudar\n\n- `src/b.rs` (criar): novo.\n").unwrap();
    let sources = passes(&project, &["finalize", "sources", "SPEC-001"]);
    assert_has(&sources, "**Decisões**\n\nNão se aplica.\n");
}

#[test]
fn summary_light_finalization_uses_the_summary() {
    let project = spec_with(&["done", "done"]);
    set_format(&project, SECOND, true);
    summary(&project, SECOND, PLANNED);
    let create = ["finalize", "create", "SPEC-001"];
    let (_, stderr) = exits(&project, &create, 1);
    assert_has(&stderr, "TASK-02: resumo.md não preenchido em");
    summary(&project, SECOND, BOTH_PARTS);
    exits(&project, &create, 0);
    let content = read(&project, "vostok/work/finalize/SPEC-001/content.md");
    println!("\n--- content.md\n{content}");
    assert_has(&content, "o total já aparece\nna tela inicial.");
    assert_has(&content, "| Um arquivo | Basta |");
    assert!(!content.contains("a tela mostra o total"), "{content}");
    exits(&project, &["finalize", "validate", "SPEC-001"], 0);
    exits(&project, &["finalize", "build", "SPEC-001"], 0);
}

#[cfg(feature = "painel")]
#[test]
fn summary_panel_serves_the_files_of_each_format() {
    let project = spec_with(&["done", "done"]);
    set_format(&project, SECOND, true);
    let panel = vostok::painel::Painel::new(&vostok::harness::Harness {
        root: project.harness(),
    })
    .unwrap();
    let served = |id: &str| -> Vec<String> {
        let parts = ["api", "tarefas", "SPEC-001", id];
        let reply = vostok::painel::read::route(&panel, &parts, "").unwrap();
        let body: serde_json::Value = serde_json::from_slice(&reply.body).unwrap();
        let names: Vec<String> = body["files"].as_object().unwrap().keys().cloned().collect();
        println!("\nGET /{}\nfiles: {}", parts.join("/"), names.join(", "));
        names
    };
    let sorted = |names: &[&str]| -> Vec<String> {
        let mut names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
        names.sort();
        names
    };
    let mut lean = served("TASK-02");
    lean.sort();
    assert_eq!(
        lean,
        sorted(&["execucao", "verificacao", "criterios", "resumo", "registro"])
    );
    let mut legacy = served("TASK-01");
    legacy.sort();
    let today = [
        "execucao",
        "verificacao",
        "criterios",
        "executivo",
        "tecnico",
        "registro",
    ];
    assert_eq!(legacy, sorted(&today));
}
