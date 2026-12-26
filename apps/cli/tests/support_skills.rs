//! Skills de suporte guiadas pela CLI (SPEC-114).

mod common;

use common::vostok_at;
use std::path::Path;
use tempfile::TempDir;

const DESCRIPTION_LIMIT: usize = 1024;
const CONTEXT_LIMIT: usize = vostok::output_budget::OUTPUT_LIMIT;
const PACKAGE_CATALOG: &str = "packages/harness/context/skill-catalog.md";
const PROJECT_CATALOG: &str = "vostok/context/skill-catalog.md";
const FORBIDDEN: [&str; 4] = [
    "gh issue create",
    "gh issue comment",
    "gh issue close",
    "curl",
];

struct SupportSkill {
    name: &'static str,
    source: &'static str,
    catalog: &'static str,
    commands: &'static [&'static str],
}

fn repo_file(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative);
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("ler {relative}: {error}"))
}

fn description_of(skill: &str) -> String {
    skill
        .lines()
        .find_map(|line| line.strip_prefix("description: \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("description entre aspas no front-matter")
        .replace("\\\"", "\"")
}

/// Tamanho do `context load` num projeto novo; a skill custom é copiada para ele.
fn context_size(skill: &SupportSkill, content: &str) -> usize {
    let dir = TempDir::new().expect("criar pasta temporária");
    vostok_at(dir.path())
        .args(["init", "--yes"])
        .assert()
        .success();
    if skill.source.starts_with("vostok/skills/custom/") {
        let target = dir.path().join(skill.source);
        std::fs::create_dir_all(target.parent().expect("pasta da skill")).expect("criar pasta");
        std::fs::write(target, content).expect("copiar a skill custom");
    }
    let output = vostok_at(dir.path())
        .args(["context", "load", "--skill", skill.name])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output)
        .expect("stdout em UTF-8")
        .chars()
        .count()
}

fn assert_support_skill(skill: &SupportSkill) {
    let name = skill.name;
    let content = repo_file(skill.source);
    for command in skill.commands {
        assert!(content.contains(command), "{name}: falta `{command}`");
    }
    assert!(
        content.contains("`Próximo:`"),
        "{name}: não segue o `Próximo:`"
    );
    for forbidden in FORBIDDEN {
        assert!(!content.contains(forbidden), "{name}: cita `{forbidden}`");
    }
    let description = description_of(&content);
    let length = description.chars().count();
    assert!(
        length <= DESCRIPTION_LIMIT,
        "{name}: description com {length} caracteres"
    );
    let catalog = repo_file(skill.catalog);
    let line = catalog
        .lines()
        .find(|line| line.starts_with(&format!("| {name} |")))
        .unwrap_or_else(|| panic!("{name}: sem linha no catálogo"));
    assert!(
        line.contains(&format!("| {description} |")),
        "{name}: catálogo diferente da description"
    );
    let size = context_size(skill, &content);
    assert!(
        size <= CONTEXT_LIMIT,
        "{name}: contexto com {size} caracteres"
    );
}

#[test]
fn create_persona_skill_uses_the_persona_commands() {
    assert_support_skill(&SupportSkill {
        name: "create-persona",
        source: "packages/harness/skills/default/create-persona/SKILL.md",
        catalog: PACKAGE_CATALOG,
        commands: &[
            "vostok persona create <nome>",
            "vostok persona finalize <nome>",
        ],
    });
}

#[test]
fn adjust_rules_skill_uses_the_rules_commands() {
    assert_support_skill(&SupportSkill {
        name: "adjust-rules",
        source: "packages/harness/skills/default/adjust-rules/SKILL.md",
        catalog: PACKAGE_CATALOG,
        commands: &[
            "vostok rules add <categoria> \"<texto>\"",
            "vostok rules edit <categoria> <NN> \"<texto>\"",
        ],
    });
}

#[test]
fn validate_harness_bug_skill_uses_the_issue_commands() {
    assert_support_skill(&SupportSkill {
        name: "validate-harness-bug",
        source: "packages/harness/skills/default/validate-harness-bug/SKILL.md",
        catalog: PACKAGE_CATALOG,
        commands: &[
            "vostok issue fixes",
            "vostok issue status <N>",
            "vostok issue comment <N> --arquivo <arquivo>",
            "--versao <hash>",
            "--fechar",
        ],
    });
}

#[test]
fn triage_harness_issue_skill_uses_spec_and_issue_commands() {
    assert_support_skill(&SupportSkill {
        name: "triage-harness-issue",
        source: "vostok/skills/custom/triage-harness-issue/SKILL.md",
        catalog: PROJECT_CATALOG,
        commands: &[
            "vostok spec list --issue <N>",
            "vostok spec new \"<título>\" --issue <N>",
            "vostok issue comment <N> --arquivo <arquivo>",
            "--versao <hash>",
            "--fechar",
        ],
    });
}

// --- suggest-harness e report-harness-bug (TASK-07) ---

use vostok::embedded;
use vostok::manifest::Manifest;
use vostok::support::sha256_hex;

const OLD_SUGGESTION_SKILLS: [&str; 2] = ["suggest-harness-improvement", "suggest-harness-feature"];
const NEW_SUGGESTION_SKILL: &str = "suggest-harness";
const LEGACY_STEPS: [&str; 5] = [
    "uname",
    "date -u",
    "vostok bug link",
    "vostok suggest link",
    "gh auth status",
];

fn embedded_text(file: &str) -> String {
    String::from_utf8(embedded::file(file).expect("arquivo embutido").to_vec()).expect("UTF-8")
}

fn old_skill(name: &str) -> String {
    format!("---\nname: {name}\ndescription: \"Skill antiga de sugestão. Use quando pedirem.\"\n---\n\n# Antiga\n")
}

fn read_at(dir: &TempDir, relative: &str) -> String {
    std::fs::read_to_string(dir.path().join(relative))
        .unwrap_or_else(|error| panic!("ler {relative}: {error}"))
}

fn write_at(dir: &TempDir, relative: &str, content: &str) {
    let path = dir.path().join(relative);
    std::fs::create_dir_all(path.parent().expect("pasta")).expect("criar pasta");
    std::fs::write(path, content).expect("gravar");
}

/// Projeto com as duas skills antigas instaladas como padrão, no molde de `installed_0_4_0` de `init_update.rs`.
fn project_with_old_suggestion_skills() -> TempDir {
    let dir = TempDir::new().expect("criar pasta temporária");
    vostok_at(dir.path())
        .args(["init", "--yes", "--tools", "claude-code,codex"])
        .assert()
        .success();
    for name in OLD_SUGGESTION_SKILLS {
        write_at(
            &dir,
            &format!("vostok/skills/default/{name}/SKILL.md"),
            &old_skill(name),
        );
    }
    vostok_at(dir.path()).arg("update").assert().success();
    let context = read_at(&dir, "vostok/config/context.yml");
    assert!(context.contains("\nskills:\n"), "{context}");
    let maps: String = OLD_SUGGESTION_SKILLS
        .iter()
        .map(|name| format!("  {name}:\n    - config/main.yml\n"))
        .collect();
    write_at(
        &dir,
        "vostok/config/context.yml",
        &context.replacen("\nskills:\n", &format!("\nskills:\n{maps}"), 1),
    );
    let mut manifest = Manifest::parse(&read_at(&dir, "vostok/.manifest")).expect("manifesto");
    for name in OLD_SUGGESTION_SKILLS {
        manifest.files.insert(
            format!("skills/default/{name}/SKILL.md"),
            sha256_hex(old_skill(name).as_bytes()),
        );
    }
    write_at(&dir, "vostok/.manifest", &manifest.render());
    dir
}

#[test]
fn ct17_suggest_harness_replaces_the_two_old_skills() {
    let files = embedded::files();
    assert!(
        files
            .iter()
            .any(|file| file.as_str() == "skills/default/suggest-harness/SKILL.md"),
        "{files:?}"
    );
    let catalog = embedded_text("context/skill-catalog.md");
    let context = embedded_text("config/context.yml");
    assert!(
        catalog
            .lines()
            .any(|line| line.starts_with("| suggest-harness |")),
        "{catalog}"
    );
    assert!(
        context.lines().any(|line| line == "  suggest-harness:"),
        "{context}"
    );
    for name in OLD_SUGGESTION_SKILLS {
        assert!(
            !files
                .iter()
                .any(|file| file.starts_with(&format!("skills/default/{name}/"))),
            "{name} no pacote"
        );
        assert!(
            !catalog.contains(&format!("| {name} |")),
            "{name} no catálogo"
        );
        assert!(!context.contains(name), "{name} no mapa de contexto");
    }
}

#[test]
fn cb14_update_removes_the_old_suggestion_skills() {
    let dir = project_with_old_suggestion_skills();
    for name in OLD_SUGGESTION_SKILLS {
        for tool_dir in [".claude/skills", ".agents/skills"] {
            assert!(
                dir.path()
                    .join(format!("{tool_dir}/{name}/SKILL.md"))
                    .is_file(),
                "{tool_dir}/{name} antes"
            );
        }
        assert!(
            read_at(&dir, "vostok/context/skill-catalog.md").contains(&format!("| {name} |")),
            "{name} antes"
        );
    }

    let output = vostok_at(dir.path())
        .arg("update")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let out = String::from_utf8(output).expect("stdout em UTF-8");

    let catalog = read_at(&dir, "vostok/context/skill-catalog.md");
    let context = read_at(&dir, "vostok/config/context.yml");
    let manifest = read_at(&dir, "vostok/.manifest");
    for name in OLD_SUGGESTION_SKILLS {
        for folder in ["vostok/skills/default", ".claude/skills", ".agents/skills"] {
            assert!(
                !dir.path().join(format!("{folder}/{name}")).exists(),
                "{folder}/{name}"
            );
        }
        assert!(!catalog.contains(&format!("| {name} |")), "{catalog}");
        assert!(!context.contains(name), "{context}");
        assert!(!manifest.contains(name), "{manifest}");
        assert!(
            out.contains(&format!(
                "Removido: vostok/skills/default/{name}/SKILL.md\n"
            )),
            "{out}"
        );
        assert!(
            out.contains(&format!(
                "Configuração removida: config/context.yml: skills.{name}\n"
            )),
            "{out}"
        );
    }
    assert!(
        context.lines().any(|line| line == "  suggest-harness:"),
        "{context}"
    );
    assert!(!out.contains(".local"), "{out}");
}

#[test]
fn ct18_suggest_and_report_skills_follow_the_cli() {
    let skills = [
        SupportSkill {
            name: NEW_SUGGESTION_SKILL,
            source: "packages/harness/skills/default/suggest-harness/SKILL.md",
            catalog: PACKAGE_CATALOG,
            commands: &[
                "vostok suggest new --tipo <improvement|feature> \"<resumo>\"",
                "vostok suggest check <arquivo>",
                "vostok suggest publish <arquivo> --versao <hash>",
                "--numero <N>",
                "Versão:",
            ],
        },
        SupportSkill {
            name: "report-harness-bug",
            source: "packages/harness/skills/default/report-harness-bug/SKILL.md",
            catalog: PACKAGE_CATALOG,
            commands: &[
                "vostok bug new \"<resumo>\"",
                "vostok bug check <arquivo>",
                "vostok bug publish <arquivo> --versao <hash>",
                "--numero <N>",
                "Versão:",
            ],
        },
    ];
    for skill in &skills {
        assert_support_skill(skill);
        let content = repo_file(skill.source);
        for legacy in LEGACY_STEPS {
            assert!(!content.contains(legacy), "{}: cita `{legacy}`", skill.name);
        }
    }
    let suggest = repo_file("packages/harness/skills/default/suggest-harness/SKILL.md");
    let description = description_of(&suggest);
    for word in ["melhoria", "recurso"] {
        assert!(description.contains(word), "description sem `{word}`");
    }
}
