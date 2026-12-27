//! Documentos da tarefa nova e o `entrega.md`: criação, regras, fontes e painel (SPEC-130, TASK-12).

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
const CREATED_FILES: [&str; 8] = [
    "README.md",
    "criterios.md",
    "estado.yml",
    "execucao.md",
    "executivo.md",
    "registro.md",
    "tecnico.md",
    "verificacao.md",
];
const LINKS: &str = "- [Resumo executivo](executivo.md)\n- [Detalhes técnicos](tecnico.md)";
const DELIVERY_LINK: &str = "- [Entrega](entrega.md)";
const MISSING_FILE: &str = "o entrega.md não existe; escreva-o com o que foi executado, os problemas encontrados e como interpretar as evidências";
const TOO_EARLY: &str = "o entrega.md só é escrito depois da execução; tire-o do detalhamento";
const DEFAULT_MAX: usize = 2000;
const SECTIONS: [(&str, &str); 3] = [
    ("O que foi executado", "A tela mostra o total."),
    ("Problemas encontrados", "Nenhum problema."),
    (
        "Como interpretar as evidências",
        "O log mostra o teste aprovado.",
    ),
];

fn delivery_of(sections: &[(&str, &str)]) -> String {
    let parts: Vec<String> = sections
        .iter()
        .map(|(title, text)| format!("## {title}\n\n{text}\n"))
        .collect();
    parts.join("\n")
}

/// Texto de entrega completo com exatamente `size` caracteres.
fn sized(size: usize) -> String {
    let text = delivery_of(&SECTIONS);
    let missing = size - text.trim().chars().count();
    format!("{}{}\n", text.trim(), "a".repeat(missing))
}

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

fn deliver(project: &Project, folder: &str, text: &str) {
    println!("\nentrega.md de {folder}:\n{text}");
    let path = project.root().join(TASKS).join(folder).join("entrega.md");
    std::fs::write(path, text).unwrap();
}

fn validate(project: &Project) -> (i32, String, String) {
    run(
        project,
        &["task", "detail", "validate", "SPEC-001", "TASK-01"],
        "",
    )
}

fn filled() -> Project {
    let project = current();
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    fill_task(&project, "TASK-02", "RF-02");
    project
}

/// Tarefa avulsa do formato novo, com a verificação aprovada e a revisão do código desligada.
fn quick_verified() -> Project {
    let project = quick_project("pending");
    set_format(&project, QUICK, true);
    verify_quick(&project);
    common::code_review::set_review(&project, "review:\n  code: false");
    project
}

#[track_caller]
fn finish_refused(project: &Project, expected: &str) {
    let (stdout, stderr) = exits(project, &["task", "finish", QUICK], 1);
    assert_has(&format!("{stdout}{stderr}"), expected);
    assert_line(&show(project, QUICK, "estado.yml"), "status: validating");
}

#[track_caller]
fn assert_new_folder(project: &Project, folder: &str) {
    assert_eq!(files(project, folder), CREATED_FILES);
    assert_line(&show(project, folder, "estado.yml"), "flow: 2");
    assert_has(&show(project, folder, "execucao.md"), "### Decisões");
    let readme = show(project, folder, "README.md");
    assert_has(&readme, LINKS);
    for unexpected in [DELIVERY_LINK, "TASK_DOCUMENT_LINKS", "resumo.md"] {
        assert!(!readme.contains(unexpected), "{unexpected} em:\n{readme}");
    }
}

#[test]
fn delivery_new_task_has_the_files_of_today() {
    let project = current();
    assert_new_folder(&project, FIRST);
    let readme = show(&project, FIRST, "README.md");
    assert_line(&readme, "- **Descrição:** Faz.");
    assert!(!readme.contains("#{"), "{readme}");
}

#[test]
fn delivery_old_template_creates_the_old_files() {
    let project = two_roots_project();
    let names = files(&project, FIRST);
    for (name, exists) in [
        ("executivo.md", true),
        ("tecnico.md", true),
        ("entrega.md", false),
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
fn delivery_quick_task_has_the_same_files() {
    let project = Project::new();
    passes(
        &project,
        &["task", "new", "Corrigir rótulo", "--request", "trocar"],
    );
    assert_new_folder(&project, QUICK);
    assert_line(&show(&project, QUICK, "estado.yml"), "kind: quick");
}

#[test]
fn delivery_detail_needs_the_executive_and_the_technical() {
    let project = current();
    let args = ["plan", "approve", "validate", "SPEC-001"];
    let (stdout, stderr) = exits(&project, &args, 1);
    let output = format!("{stdout}{stderr}");
    for variable in ["TASK_EXECUTIVE", "TASK_TECHNICAL"] {
        let listed = output
            .lines()
            .any(|line| line.contains("TASK-01") && line.contains(variable));
        assert!(listed, "{variable} em:\n{output}");
    }
    assert_has(&output, "Malformadas: nenhuma tarefa");
    let (code, stdout, stderr) = validate(&project);
    assert_ne!(code, 0);
    assert_line(
        &stdout,
        "Parcial: TASK-01: execucao.md, verificacao.md, criterios.md, executivo.md, tecnico.md",
    );
    for name in ["executivo.md", "tecnico.md"] {
        assert_has(
            &stderr,
            &format!("o documento {name} de TASK-01 ainda está no template"),
        );
    }
}

#[test]
fn delivery_is_refused_before_the_execution() {
    let project = filled();
    assert_eq!(validate(&project).0, 0);
    deliver(&project, FIRST, &delivery_of(&SECTIONS));
    let (code, _, stderr) = validate(&project);
    assert_ne!(code, 0);
    assert_has(&stderr, TOO_EARLY);
    let args = ["plan", "approve", "validate", "SPEC-001"];
    let (stdout, stderr) = exits(&project, &args, 1);
    assert_has(&format!("{stdout}{stderr}"), TOO_EARLY);
}

#[test]
fn delivery_finish_needs_the_three_sections() {
    let project = quick_verified();
    finish_refused(&project, MISSING_FILE);
    for (index, (title, _)) in SECTIONS.iter().enumerate() {
        let expected = format!("a seção '{title}' do entrega.md está ausente ou vazia");
        let mut others = SECTIONS.to_vec();
        others.remove(index);
        deliver(&project, QUICK, &delivery_of(&others));
        finish_refused(&project, &expected);
        for blank in ["", "<!-- nada -->", "#{TASK_DELIVERED}"] {
            let mut sections = SECTIONS;
            sections[index].1 = blank;
            deliver(&project, QUICK, &delivery_of(&sections));
            finish_refused(&project, &expected);
        }
    }
    deliver(&project, QUICK, &sized(DEFAULT_MAX + 1));
    finish_refused(&project, "o entrega.md tem 2001 caracteres (máximo: 2000)");

    let documents = ["executivo.md", "tecnico.md"].map(|name| show(&project, QUICK, name));
    deliver(&project, QUICK, &sized(DEFAULT_MAX));
    exits(&project, &["task", "finish", QUICK], 0);
    assert_line(&show(&project, QUICK, "estado.yml"), "status: done");
    let after = ["executivo.md", "tecnico.md"].map(|name| show(&project, QUICK, name));
    assert_eq!(documents, after);
    let readme = show(&project, QUICK, "README.md");
    assert_has(&readme, &format!("{LINKS}\n{DELIVERY_LINK}"));
}

#[test]
fn delivery_limit_comes_from_the_config() {
    let project = quick_verified();
    set_config(&project, "delivery_max_chars", "300");
    deliver(&project, QUICK, &sized(301));
    finish_refused(&project, "tem 301 caracteres (máximo: 300)");
    for invalid in ["0", "x"] {
        set_config(&project, "delivery_max_chars", invalid);
        finish_refused(
            &project,
            &format!("valor inválido de delivery_max_chars em tasks.yml: '{invalid}'; use um número inteiro maior que zero"),
        );
    }
    let config = "vostok/config/tasks.yml";
    let kept: String = read(&project, config)
        .lines()
        .filter(|line| !line.starts_with("delivery_max_chars"))
        .map(|line| format!("{line}\n"))
        .collect();
    std::fs::write(project.root().join(config), kept).unwrap();
    deliver(&project, QUICK, &sized(DEFAULT_MAX + 1));
    finish_refused(&project, "(máximo: 2000)");
}

#[test]
fn delivery_describe_asks_for_the_text() {
    let project = quick_verified();
    let (stdout, _) = exits(&project, &["task", "describe", QUICK], 0);
    let guide = stdout.split("\n# ").next().unwrap();
    assert_has(guide, "`entrega.md`");
    assert_has(guide, "2000 caracteres");
    for (title, _) in SECTIONS {
        assert_has(guide, &format!("`## {title}`"));
    }
}

#[test]
fn delivery_mixed_spec_follows_each_format() {
    let project = two_roots_project();
    fill_task(&project, "TASK-01", "RF-01, CT-01");
    fill_task(&project, "TASK-02", "RF-02");
    set_format(&project, SECOND, true);
    let technical = project.root().join(TASKS).join(FIRST).join("tecnico.md");
    std::fs::write(&technical, "#{TASK_TECHNICAL}\n").unwrap();
    deliver(&project, SECOND, &delivery_of(&SECTIONS));
    let args = [
        "task", "detail", "validate", "SPEC-001", "TASK-01", "TASK-02",
    ];
    let (_, stderr) = exits(&project, &args, 1);
    let of = |id: &str| -> Vec<&str> { stderr.lines().filter(|l| l.contains(id)).collect() };
    let (first, second) = (of("TASK-01: ").join("\n"), of("TASK-02: ").join("\n"));
    assert_has(&first, "o documento tecnico.md de TASK-01 ainda está no template; escreva-o com o que a tarefa vai fazer");
    assert_has(&second, TOO_EARLY);
    assert!(!first.contains("entrega.md"), "{first}");
    assert!(!second.contains("tecnico.md"), "{second}");

    std::fs::write(&technical, "Detalhes.\n").unwrap();
    std::fs::remove_file(project.root().join(TASKS).join(SECOND).join("entrega.md")).unwrap();
    exits(&project, &args, 0);
}

#[test]
fn delivery_decisions_survive_a_rewrite() {
    let project = closing::project("[]");
    closing::add(&project, "TASK-01", closing::PASSING);
    set_format(&project, FIRST, true);
    let before = show(&project, FIRST, "execucao.md");
    assert_has(&before, "### Decisões");
    closing::approve(&project, "TASK-01");
    assert_eq!(show(&project, FIRST, "execucao.md"), before);
}

#[test]
fn delivery_sources_bring_the_four_texts() {
    let project = full_project();
    write_spec(&project);
    write_task(&project, FIRST, "TASK-01", "done", "RF-01");
    write_task(&project, SECOND, "TASK-02", "done", "RF-02");
    set_format(&project, SECOND, true);
    deliver(&project, SECOND, &delivery_of(&SECTIONS));
    let sources = passes(&project, &["finalize", "sources", "SPEC-001"]);
    let tasks = sources.split_once("### TASK-01").unwrap().1;
    let (first, second) = tasks.split_once("### TASK-02").unwrap();
    for (text, id) in [(first, "TASK-01"), (second, "TASK-02")] {
        assert_has(text, &format!("**Resumo executivo**\n\nResumo da {id}.\n"));
        assert_has(
            text,
            &format!("**Detalhes técnicos**\n\nTécnico da {id}.\n"),
        );
    }
    assert!(!first.contains("**Entrega**"), "{first}");
    assert_has(second, "**Entrega**\n\n#### O que foi executado\n");
    assert_has(second, "O log mostra o teste aprovado.");
    assert_has(second, "**Decisões**\n\n| Decisão | Motivo |");

    let execution = project.root().join(TASKS).join(SECOND).join("execucao.md");
    std::fs::write(&execution, "### Mudar\n\n- `src/b.rs` (criar): novo.\n").unwrap();
    let sources = passes(&project, &["finalize", "sources", "SPEC-001"]);
    assert_has(&sources, "**Decisões**\n\nNão se aplica.\n");
}

#[test]
fn delivery_light_finalization_uses_the_text() {
    let project = spec_with(&["done", "done"]);
    set_format(&project, SECOND, true);
    let create = ["finalize", "create", "SPEC-001"];
    let (_, stderr) = exits(&project, &create, 1);
    assert_has(&stderr, "TASK-02: entrega.md não preenchido em");
    deliver(&project, SECOND, &delivery_of(&SECTIONS));
    exits(&project, &create, 0);
    let content = read(&project, "vostok/work/finalize/SPEC-001/content.md");
    println!("\n--- content.md\n{content}");
    assert_has(
        &content,
        "#### O que foi executado\n\nA tela mostra o total.",
    );
    assert_has(&content, "Técnico da TASK-02.");
    assert_has(&content, "| Um arquivo | Basta |");
    exits(&project, &["finalize", "validate", "SPEC-001"], 0);
    exits(&project, &["finalize", "build", "SPEC-001"], 0);
}

#[cfg(feature = "painel")]
#[test]
fn delivery_panel_serves_the_text_when_it_exists() {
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
    let sorted = |mut names: Vec<String>| {
        names.sort();
        names
    };
    let today = [
        "execucao",
        "verificacao",
        "criterios",
        "executivo",
        "tecnico",
        "registro",
    ];
    for id in ["TASK-01", "TASK-02"] {
        assert_eq!(sorted(served(id)), sorted(today.map(String::from).to_vec()));
    }
    deliver(&project, SECOND, &delivery_of(&SECTIONS));
    let mut with_delivery = today.map(String::from).to_vec();
    with_delivery.push("entrega".to_string());
    assert_eq!(sorted(served("TASK-02")), sorted(with_delivery));
}
