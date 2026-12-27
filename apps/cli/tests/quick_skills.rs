//! Skills da tarefa avulsa e da finalização leve (SPEC-108, TASK-09).

mod common;

use common::detail_fixture::{set_config, write_file};
use common::finalize_light::{passes, read, write_spec, write_task};
use common::task_format::legacy_templates;
use common::{vostok_at, Project};
use tempfile::TempDir;

const FOLDER: &str = "vostok/work/tasks/QT-001";
const EXECUTION: &str =
    "### Ler\n\n- `a.txt`\n\n### Mudar\n\n- `a.txt` (alterar): muda.\n\n### Passos\n\n1. Escreva dois.\n";
const VERIFICATION: &str = "### Baseline\n\n- `test -f a.txt`\n\n### Verificação\n\n```bash\n# evidência: tests.txt\ngrep -c dois a.txt\n```\n\n### Evidências\n\n- `tests.txt` (automática, da verificação)\n  - Título: A saudação muda\n  - Prova: a troca.\n  - Trecho: `1`\n  - Falha: se aparecer `0`, falhou.\n";
const CRITERIA: &str = "### Concluída quando\n\n- [ ] a saudação mostra dois.\n\n  > Como comprovar: abrir o arquivo.\n  > Prova: EV-01\n";
const FINALIZE_COMMANDS: [&str; 4] = [
    "vostok finalize create <SPEC_ID>",
    "vostok finalize validate <SPEC_ID>",
    "vostok finalize build <SPEC_ID>",
    "vostok finalize archive <SPEC_ID>",
];
const SIGNALS: [&str; 3] = [
    "mais de um dia de trabalho",
    "mais de um grupo de arquivos",
    "decisão de produto em aberto",
];
const SPEC_ONLY_COMMANDS: [&str; 10] = [
    "vostok task status QT",
    "wave show QT",
    "wave close QT",
    "wave advance QT",
    "task detail ready QT",
    "task detail brief QT",
    "task detail record QT",
    "loops status QT",
    "review brief task QT",
    "review personas QT-NNN`",
];

fn skill(name: &str) -> String {
    let path = format!("skills/default/{name}/SKILL.md");
    let bytes = vostok::embedded::file(&path).unwrap_or_else(|| panic!("{path} ausente"));
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[track_caller]
fn assert_contains(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(content.contains(snippet), "{owner}: falta `{snippet}`");
    }
}

#[track_caller]
fn assert_lacks(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(!content.contains(snippet), "{owner}: sobra `{snippet}`");
    }
}

/// Os títulos aparecem todos, nesta ordem.
#[track_caller]
fn assert_order(content: &str, titles: &[&str]) {
    let positions: Vec<usize> = titles
        .iter()
        .map(|title| {
            content
                .find(title)
                .unwrap_or_else(|| panic!("falta {title}"))
        })
        .collect();
    assert!(positions.is_sorted(), "fora de ordem: {titles:?}");
}

/// A skill cita os comandos que o teste roda em seguida.
#[track_caller]
fn cites(name: &str, commands: &[&str]) {
    assert_contains(name, &skill(name), commands);
}

fn write_part(project: &Project, name: &str, text: &str) {
    write_file(project, &format!("{FOLDER}/{name}"), text);
}

fn fill_quick(project: &Project) {
    let readme = read(project, &format!("{FOLDER}/README.md"));
    let filled = readme.replace("#{TASK_DONE_WHEN}", "A saudação mostra dois.");
    assert_ne!(readme, filled, "README sem a variável de Pronto quando");
    write_part(project, "README.md", &filled);
    write_part(project, "execucao.md", EXECUTION);
    write_part(project, "verificacao.md", VERIFICATION);
    write_part(project, "criterios.md", CRITERIA);
    write_part(project, "executivo.md", "Texto executivo.\n");
    write_part(project, "tecnico.md", "Texto técnico.\n");
}

fn quick_project() -> Project {
    let project = Project::new();
    legacy_templates(&project);
    write_file(&project, "a.txt", "um\n");
    set_config(&project, "evidence_review_kinds", "[]");
    passes(
        &project,
        &[
            "task",
            "new",
            "Ajustar saudação",
            "--request",
            "trocar a saudação",
        ],
    );
    fill_quick(&project);
    project
}

fn state(project: &Project) -> String {
    read(project, &format!("{FOLDER}/estado.yml"))
}

#[test]
fn skill_create_task_is_installed_with_redirects_and_catalog() {
    let dir = TempDir::new().unwrap();
    let installed = |relative: &str| std::fs::read_to_string(dir.path().join(relative)).unwrap();
    vostok_at(dir.path())
        .args(["init", "--yes"])
        .assert()
        .success();
    for folder in [".claude/skills", ".agents/skills", ".cursor/skills"] {
        let redirect = installed(&format!("{folder}/create-task/SKILL.md"));
        assert_contains(
            folder,
            &redirect,
            &["`vostok/skills/default/create-task/SKILL.md`"],
        );
    }
    let catalog = installed("vostok/context/skill-catalog.md");
    assert!(catalog
        .lines()
        .any(|line| line.starts_with("| create-task |")
            && line.contains("`../skills/default/create-task`")));
}

#[test]
fn skill_create_task_loads_the_task_formats() {
    let project = Project::new();
    let load = ["context", "load", "--skill", "create-task"];
    let first = passes(&project, &load);
    let total = first
        .lines()
        .next()
        .and_then(|line| line.split(" (parte 1 de ").nth(1))
        .and_then(|rest| rest.trim_end_matches(')').parse::<usize>().ok())
        .unwrap_or(1);
    let text = (2..=total).fold(first, |out, part| {
        let part = part.to_string();
        out + &passes(&project, &[&load[..], &["--parte", &part]].concat())
    });
    assert_contains(
        "contexto da create-task",
        &text,
        &[
            "--- arquivo: config/tasks.yml ---",
            "--- arquivo: skills/default/approve-plan/references/formatos.md ---",
        ],
    );
}

#[test]
fn skill_create_task_has_the_whole_flow() {
    let content = skill("create-task");
    assert!(content.starts_with("---\nname: create-task\n"));
    assert_contains(
        "create-task",
        &content,
        &[
            "vostok context load --skill create-task",
            "AskUserQuestion",
            "explicando por que cada sinal está ou não presente",
            "(Recomendado)",
            "vostok task new \"<título>\" --request \"<pedido>\"",
            "vostok task detail validate QT-NNN",
            "vostok task approve approve QT-NNN",
            "vostok task promote QT-NNN --reason \"<porquê>\" --pedido \"<palavras do usuário>\"",
        ],
    );
    assert_contains("create-task", &content, &SIGNALS);
    assert_order(
        &content,
        &[
            "### 3. Criar a avulsa",
            "### 4. Detalhar a avulsa",
            "### 5. Validar",
            "### 6. Conferir os sinais com o usuário",
            "### 7. Aprovar ou promover",
        ],
    );
    assert_lacks("create-task", &content, &["--persona"]);
    assert_lacks("create-task", &content, &SPEC_ONLY_COMMANDS);
}

#[test]
fn skill_finalize_spec_skips_the_synthesis_in_the_light_finalization() {
    let content = skill("finalize-spec");
    assert_contains(
        "finalize-spec",
        &content,
        &[
            "Finalização leve:",
            "não execute o `vostok finalize sources`",
            "vá direto para o `validate`, o `build` e o `archive`",
            "QT-NNN",
            "docs/tasks/QT-NNN/",
        ],
    );
    assert_order(
        &content,
        &[
            "### 3. Criar o conteúdo",
            "### 4. Ler as fontes e escrever o conteúdo",
        ],
    );
}

#[test]
fn skill_task_skills_accept_the_quick_id() {
    let expected: [(&str, &[&str]); 8] = [
        (
            "approve-task",
            &["[approve-task-06]", "vostok task approve approve QT-NNN"],
        ),
        (
            "cancel-task",
            &[
                "[cancel-task-08]",
                "vostok task cancel QT-NNN --motivo \"<motivo>\"",
                "vostok task cancel QT-NNN --rollback --confirm --version <hash>",
            ],
        ),
        (
            "adjust-task",
            &[
                "[adjust-task-18]",
                "vostok task adjust record-manual QT-NNN",
                "vostok task adjust record QT-NNN \"<resumo>\"",
            ],
        ),
        (
            "execute-task",
            &[
                "[execute-task-15]",
                "vostok task start QT-NNN --model <MODELO>",
                "vostok review brief diff QT-NNN QT-NNN --persona <nome>",
            ],
        ),
        (
            "finish-task",
            &[
                "[finish-task-12]",
                "vostok task advance QT-NNN --pedido \"<palavras do usuário>\"",
            ],
        ),
        (
            "approve-commit",
            &[
                "[approve-commit-07]",
                "vostok task commit propose QT-NNN",
                "vostok task commit apply QT-NNN --commit <K> --versao <hash>",
            ],
        ),
        (
            "conduct",
            &[
                "[conduct-08]",
                "vostok conduct propose QT-NNN",
                "vostok task commit propose QT-NNN",
            ],
        ),
        (
            "review-evidence",
            &["[review-evidence-08]", "vostok task reviews QT-NNN"],
        ),
    ];
    for (name, snippets) in expected {
        let content = skill(name);
        assert_contains(name, &content, snippets);
        assert_lacks(name, &content, &SPEC_ONLY_COMMANDS);
    }
}

#[test]
fn flow_create_and_approve_the_quick_task() {
    cites(
        "create-task",
        &[
            "vostok task new \"<título>\" --request \"<pedido>\"",
            "vostok task detail validate QT-NNN",
            "vostok task approve approve QT-NNN",
        ],
    );
    let project = quick_project();
    let validated = passes(&project, &["task", "detail", "validate", "QT-001"]);
    assert_contains("validação", &validated, &SIGNALS);
    let approved = passes(&project, &["task", "approve", "approve", "QT-001"]);
    assert_contains(
        "aprovação",
        &approved,
        &["Próximo: vostok task start QT-001 --model <MODELO>"],
    );
    assert_lacks("aprovação", &approved, &["wave show"]);
    assert!(state(&project)
        .lines()
        .any(|line| line == "status: approved"));
}

#[test]
fn flow_create_and_promote_the_quick_task() {
    cites(
        "create-task",
        &["vostok task promote QT-NNN --reason \"<porquê>\" --pedido \"<palavras do usuário>\""],
    );
    let project = quick_project();
    passes(&project, &["task", "detail", "validate", "QT-001"]);
    let promote = "task promote QT-001 --reason grupos --pedido promova";
    let promoted = passes(&project, &promote.split(' ').collect::<Vec<_>>());
    assert_contains("promoção", &promoted, &["Promovida: QT-001 → SPEC-001"]);
    assert_contains("estado", &state(&project), &["status: promoted"]);
}

#[test]
fn flow_execute_and_finalize_the_quick_task() {
    cites(
        "execute-task",
        &[
            "vostok task start QT-NNN --model <MODELO>",
            "vostok task brief QT-NNN",
            "vostok task check QT-NNN",
            "vostok task evidence QT-NNN --antecipada",
            "vostok review personas QT-NNN QT-NNN",
        ],
    );
    cites(
        "finish-task",
        &["vostok task advance QT-NNN --pedido \"<palavras do usuário>\""],
    );
    cites("finalize-spec", &FINALIZE_COMMANDS);
    let project = quick_project();
    let id = "QT-001";
    passes(&project, &["task", "detail", "validate", id]);
    passes(&project, &["task", "approve", "approve", id]);
    let started = passes(&project, &["task", "start", id, "--model", "sonnet"]);
    passes(&project, &["task", "brief", id]);
    write_file(&project, "a.txt", "dois\n");
    let checked = passes(&project, &["task", "check", id]);
    for output in [&started, &checked] {
        assert_lacks("próximo passo", output, &["QT-001 QT-001"]);
    }
    passes(&project, &["task", "evidence", id, "--antecipada"]);
    passes(&project, &["review", "personas", id, id]);
    passes(&project, &["task", "reviews", id]);
    write_part(&project, "executivo.md", "Texto executivo feito.\n");
    write_part(&project, "tecnico.md", "Texto técnico feito.\n");
    let advanced = passes(&project, &["task", "advance", id, "--pedido", "finaliza"]);
    assert_contains("advance", &advanced, &["Tarefa QT-001 concluída"]);
    let created = passes(&project, &["finalize", "create", id]);
    assert_contains("create", &created, &["Finalização leve: QT-001"]);
    for step in ["validate", "build", "archive"] {
        passes(&project, &["finalize", step, id]);
    }
    assert!(project
        .root()
        .join("docs/tasks/QT-001/executivo.html")
        .is_file());
}

#[test]
fn flow_light_spec_finalization_needs_no_sources() {
    cites("finalize-spec", &["Finalização leve:"]);
    cites("finalize-spec", &FINALIZE_COMMANDS);
    let project = Project::new();
    write_spec(&project);
    for (id, covers) in [("TASK-01", "RF-01"), ("TASK-02", "RF-02")] {
        write_task(&project, &format!("SPEC-001/{id}"), id, "done", covers);
    }
    let created = passes(&project, &["finalize", "create", "SPEC-001"]);
    assert_contains(
        "create",
        &created,
        &["Finalização leve: SPEC-001 (2 tarefas)"],
    );
    for step in ["validate", "build", "archive"] {
        passes(&project, &["finalize", step, "SPEC-001"]);
    }
    assert!(project
        .root()
        .join("docs/specs/SPEC-001/executivo.html")
        .is_file());
}
