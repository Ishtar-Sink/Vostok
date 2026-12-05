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
            "rules/agent/writing.md",
            "context/glossario.md",
            "templates/project/projeto.md",
            "templates/project/insumos.md",
        ],
    ),
    (
        "decompose-project",
        &[
            "rules/agent/writing.md",
            "context/glossario.md",
            "config/hierarchy.yml",
            "templates/project/decomposicao.md",
        ],
    ),
    (
        "adjust-project",
        &[
            "rules/agent/writing.md",
            "context/glossario.md",
            "templates/project/decomposicao.md",
        ],
    ),
    ("approve-project", &["config/hierarchy.yml"]),
    (
        "refine-project",
        &[
            "rules/agent/writing.md",
            "context/glossario.md",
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

#[test]
fn init_installs_the_project_skills_with_redirects_and_catalog() {
    let dir = installed();
    let catalog = read(&dir, "vostok/context/skill-catalog.md");
    let context = stdout_of(vostok_at(dir.path()).args(["context", "load"]));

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
