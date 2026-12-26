//! Skills do projeto instaladas pelo vostok init (SPEC-098).

mod common;

use common::vostok_at;
use tempfile::TempDir;

const SKILLS: [&str; 5] = [
    "create-project",
    "decompose-project",
    "adjust-project",
    "approve-project",
    "refine-project",
];

const CONTEXT_FILES: [(&str, &[&str]); 5] = [
    (
        "create-project",
        &[
            "templates/project/projeto.md",
            "templates/project/insumos.md",
        ],
    ),
    (
        "decompose-project",
        &["config/hierarchy.yml", "templates/project/decomposicao.md"],
    ),
    ("adjust-project", &["templates/project/decomposicao.md"]),
    ("approve-project", &["config/hierarchy.yml"]),
    (
        "refine-project",
        &[
            "rules/project/naming-convention.md",
            "skills/default/refine-spec/references/sections.md",
            "templates/project/correlacao.md",
        ],
    ),
];

const REFINE_PROJECT_PHRASES: [&str; 8] = [
    "uma única rodada do projeto",
    "assinatura",
    "vostok decision answer <PRJ_ID> --pergunta \"<pergunta>\" --resposta \"<resposta>\"",
    "vostok-planejador",
    "janela limpa",
    "vostok spec validate <SPEC_ID>",
    "vostok project analyze <PRJ_ID>",
    "vostok project mark-clear <PRJ_ID>",
];

const PAUSE_COMMAND: &str = "vostok project pause <PRJ_ID> --motivo \"<palavras do usuário>\"";
const RESUME_COMMAND: &str = "vostok project resume <PRJ_ID>";
const DESCRIPTION_LIMIT: usize = 1024;
const CONTEXT_LIMIT: usize = vostok::output_budget::OUTPUT_LIMIT;

fn installed() -> TempDir {
    let dir = TempDir::new().expect("criar pasta temporária");
    vostok_at(dir.path())
        .args(["init", "--yes"])
        .assert()
        .success();
    dir
}

fn read(dir: &TempDir, relative: &str) -> String {
    std::fs::read_to_string(dir.path().join(relative))
        .unwrap_or_else(|error| panic!("ler {relative}: {error}"))
}

fn stdout_of(command: &mut assert_cmd::Command) -> String {
    let output = command.assert().success().get_output().stdout.clone();
    String::from_utf8(output).expect("stdout em UTF-8")
}

fn assert_contains(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(content.contains(snippet), "{owner}: falta `{snippet}`");
    }
}

fn installed_skill(dir: &TempDir, name: &str) -> String {
    read(dir, &format!("vostok/skills/default/{name}/SKILL.md"))
}

fn description_of(skill: &str) -> &str {
    skill
        .lines()
        .find_map(|line| line.strip_prefix("description: \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("description entre aspas no front-matter")
}

#[test]
fn init_installs_the_project_skills_with_redirects_and_catalog() {
    let dir = installed();
    let catalog = read(&dir, "vostok/context/skill-catalog.md");
    let context =
        stdout_of(vostok_at(dir.path()).args(["context", "load", "context/skill-catalog.md"]));

    for name in SKILLS {
        for tool_dir in [".claude/skills", ".agents/skills"] {
            let redirect = read(&dir, &format!("{tool_dir}/{name}/SKILL.md"));
            assert!(
                redirect.contains(&format!("`vostok/skills/default/{name}/SKILL.md`")),
                "{tool_dir}/{name}: {redirect}"
            );
        }
        let path = format!("`../skills/default/{name}`");
        assert!(
            catalog
                .lines()
                .any(|line| line.starts_with(&format!("| {name} |")) && line.contains(&path)),
            "catálogo sem a linha de {name}"
        );
        assert!(
            context.contains(&format!("| {name} |")),
            "context load sem {name}"
        );
    }
}

#[test]
fn context_load_of_each_project_skill_prints_its_files() {
    let dir = installed();

    for (name, files) in CONTEXT_FILES {
        let output = stdout_of(vostok_at(dir.path()).args(["context", "load", "--skill", name]));
        assert!(
            output.contains("# Contexto adicional"),
            "{name} sem o contexto adicional"
        );
        for file in files {
            assert!(
                output.contains(&format!("--- arquivo: {file} ---")),
                "{name} sem {file}"
            );
        }
    }
    let refine = stdout_of(vostok_at(dir.path()).args([
        "context",
        "load",
        "--skill",
        "refine-project",
        "--persona",
        "planejador",
    ]));
    assert!(refine.contains("--- arquivo: personas/planejador.md ---"));
}

#[test]
fn refine_project_joins_the_questions_in_one_project_round() {
    let dir = installed();
    let content = installed_skill(&dir, "refine-project");

    assert_contains("refine-project", &content, &REFINE_PROJECT_PHRASES);
    assert!(
        !content.contains("## Sob o aval"),
        "refine-project não pode ter caminho sob aval"
    );
}

#[test]
fn refine_project_stops_on_the_round_refusals() {
    let dir = installed();
    let content = installed_skill(&dir, "refine-project");

    assert_contains(
        "refine-project",
        &content,
        &[
            "vostok project round <PRJ_ID> refine --abertas <N>",
            "teto de rodadas",
            "sem queda das perguntas abertas",
            "viram pendências do projeto",
        ],
    );
}

#[test]
fn project_skills_call_their_commands() {
    let dir = installed();
    let expected: [(&str, &[&str]); 4] = [
        (
            "create-project",
            &[
                "vostok project new \"<título>\"",
                "vostok project research <PRJ_ID> ampliar --motivo \"<frase do usuário>\"",
                "só com o que o usuário disse",
            ],
        ),
        (
            "decompose-project",
            &[
                "vostok project round <PRJ_ID> decompose",
                "vostok project validate <PRJ_ID>",
                "vostok project mark-proposed <PRJ_ID>",
                "| ID | Título | Tipo | Objetivo | Fora | Cobre | Depende de | Onda | Spec |",
            ],
        ),
        (
            "adjust-project",
            &[
                "vostok project adjust record <PRJ_ID> \"<resumo>\"",
                "vostok project adjust record-manual <PRJ_ID>",
                "vostok project detach <PRJ_ID> <SPEC_ID> --motivo \"<palavras do usuário>\"",
                "nunca renumere",
            ],
        ),
        (
            "approve-project",
            &[
                "vostok project approve <PRJ_ID>",
                "Só aprove a pedido do usuário",
            ],
        ),
    ];

    for (name, phrases) in expected {
        assert_contains(name, &installed_skill(&dir, name), phrases);
    }
    assert!(
        !installed_skill(&dir, "approve-project").contains("## Sob o aval"),
        "approve-project não pode ter caminho sob aval"
    );
}

#[test]
fn adjust_project_pauses_and_resumes_only_when_the_user_asks() {
    let dir = installed();
    let skill = installed_skill(&dir, "adjust-project");
    let start = skill
        .find("### 8. Pausar ou retomar o projeto")
        .expect("passo de pausa");
    let end = skill
        .find("### 9. Validar e registrar")
        .expect("passo de validação");
    assert_contains(
        "adjust-project",
        &skill[start..end],
        &[
            PAUSE_COMMAND,
            RESUME_COMMAND,
            "[adjust-project-08]",
            "template `blocker`",
        ],
    );
    assert_contains(
        "adjust-project",
        &skill,
        &[
            "Para pausar ou retomar, procure com `vostok project list approved` e `vostok project list clear`",
            "[adjust-project-08]: Pause e retome o projeto só a pedido do usuário",
            "version: \"1.2.0\"",
            "vostok project detach, vostok project pause, vostok project resume",
        ],
    );
    let description = description_of(&skill);
    assert!(description.contains("pausa ou retoma o projeto"));
    assert!(
        description.chars().count() <= DESCRIPTION_LIMIT,
        "description com {} caracteres",
        description.chars().count()
    );
    let catalog = read(&dir, "vostok/context/skill-catalog.md");
    let line = catalog
        .lines()
        .find(|line| line.starts_with("| adjust-project |"))
        .expect("linha de adjust-project no catálogo");
    assert!(line.contains(description), "catálogo diferente: {line}");
    let context = stdout_of(vostok_at(dir.path()).args([
        "context",
        "load",
        "--skill",
        "adjust-project",
        "--persona",
        "planejador",
    ]));
    assert!(
        context.chars().count() < CONTEXT_LIMIT,
        "contexto com {} caracteres",
        context.chars().count()
    );
}
