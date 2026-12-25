//! `vostok persona create` e `vostok persona finalize` (SPEC-114).

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use common::Project;

const NAME: &str = "revisor-de-testes";
const PERSONA_PATH: &str = "personas/custom/revisor-de-testes.md";

const YAML: &str = r#"titulo: "Revisor de Testes"
descricao: "Revisa os testes do projeto."
foco: "achar testes que não provam nada."
responsabilidade: ["Ler os testes"]
quando_atua: ["Na revisão da diff"]
entradas: ["A diff"]
saidas: ["Achados"]
regras: ["Aponta a linha de cada achado."]
limites: ["Não implementa."]
"#;

const BLOCK_YAML: &str = r#"titulo: Revisor de Testes
descricao: Revisa os testes do projeto.
foco: achar testes que não provam nada
responsabilidade:
  - Ler os testes
  - Rodar os testes
quando_atua:
  - Na revisão da diff
entradas:
  - A diff
saidas:
  - Achados
limites:
  - Não implementa.
"#;

const EXPECTED: &str = r#"---
name: revisor-de-testes
title: Revisor de Testes
description: "Revisa os testes do projeto."
---

# Persona: Revisor de Testes

Você atua como Revisor de Testes do time do projeto. Seu foco é achar testes que não provam nada.

## Responsabilidade

- Ler os testes

## Quando atua

- Na revisão da diff

## Entradas

- A diff

## Saídas

- Achados

## Regras

[persona/revisor-de-testes-01]: Esta persona se soma às regras do harness (`rules/agent/`) e do projeto (`rules/project/`) e nunca as substitui; em conflito, as regras prevalecem ([agent/boundaries-03]).
[persona/revisor-de-testes-02]: Aponta a linha de cada achado.

## Limites

- Não implementa.

## Ao terminar

- Ao fim da skill que a carregou, inclusive numa parada com o template `blocker` ou `question`, o chat volta à persona Coordenador e nada é gravado sobre a persona ativa (RN-06). Como subagente, devolve ao Coordenador só o resultado pedido, no template `completion` ou `blocker`.
"#;

const REQUIRED_FIELDS: &str =
    "titulo, descricao, foco, responsabilidade, quando_atua, entradas, saidas, limites";

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn persona(project: &Project, args: &[&str], input: &str) -> Run {
    let output = project
        .vostok()
        .arg("persona")
        .args(args)
        .write_stdin(input)
        .output()
        .expect("rodar o vostok");
    Run {
        code: output.status.code().expect("código de saída"),
        stdout: String::from_utf8(output.stdout).expect("stdout em UTF-8"),
        stderr: String::from_utf8(output.stderr).expect("stderr em UTF-8"),
    }
}

fn read_persona(project: &Project) -> String {
    fs::read_to_string(project.harness().join(PERSONA_PATH)).expect("ler a persona")
}

fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    collect(root, root, &mut found);
    found
}

fn collect(root: &Path, dir: &Path, found: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(dir).expect("listar a pasta").flatten() {
        let path = entry.path();
        let relative = path.strip_prefix(root).expect("caminho na raiz");
        if relative == Path::new("vostok/.state") {
            continue;
        }
        if path.is_dir() {
            collect(root, &path, found);
        } else {
            found.insert(
                relative.to_path_buf(),
                fs::read(&path).expect("ler o arquivo"),
            );
        }
    }
}

#[test]
fn ct01_create_writes_the_filled_template_and_points_to_finalize() {
    let project = Project::new();

    let run = persona(&project, &["create", NAME], YAML);

    assert_eq!(run.stderr, "");
    assert_eq!(
        run.stdout,
        "Persona gravada em personas/custom/revisor-de-testes.md\n\
         Parar: faltam os subagentes da persona\n\
         Próximo: vostok persona finalize revisor-de-testes\n"
    );
    assert_eq!(run.code, 3);
    assert_eq!(read_persona(&project), EXPECTED);
}

#[test]
fn create_accepts_block_lists_without_extra_rules() {
    let project = Project::new();

    let run = persona(&project, &["create", NAME], BLOCK_YAML);

    assert_eq!(run.stderr, "");
    assert_eq!(run.code, 3);
    let written = read_persona(&project);
    assert!(written.contains("- Ler os testes\n- Rodar os testes\n\n## Quando atua"));
    assert!(written.contains("provam nada.\n"));
    assert!(written.contains("([agent/boundaries-03]).\n\n## Limites"));
    assert!(written.contains("[persona/revisor-de-testes-01]:"));
    assert!(!written.contains("[persona/revisor-de-testes-02]"));
}

#[test]
fn ct02_create_refuses_default_personas_and_lists_missing_fields() {
    let project = Project::new();
    let before = files(project.root());

    for name in ["coordenador", "qa-lead"] {
        let run = persona(&project, &["create", name], YAML);
        assert_eq!(run.code, 1);
        assert_eq!(
            run.stdout,
            format!("Próximo: escolher outro nome e rodar vostok persona create {name}\n")
        );
        assert_eq!(
            run.stderr,
            format!(
                "Erro: '{name}' é uma persona padrão (personas/{name}.md); escolha outro nome\n"
            )
        );
    }

    let without_limits = YAML.replace("limites: [\"Não implementa.\"]\n", "");
    for (input, missing) in [(without_limits.as_str(), "limites"), ("", REQUIRED_FIELDS)] {
        let run = persona(&project, &["create", NAME], input);
        assert_eq!(run.code, 1);
        assert_eq!(
            run.stdout,
            "Próximo: completar o YAML e rodar vostok persona create revisor-de-testes\n"
        );
        assert_eq!(
            run.stderr,
            format!("Erro: campos obrigatórios ausentes no YAML: {missing}\n")
        );
    }

    assert_eq!(files(project.root()), before);
}

#[test]
fn create_refuses_a_bad_name_or_an_existing_persona() {
    let project = Project::new();

    let bad = persona(&project, &["create", "Revisor_X"], YAML);
    assert_eq!(bad.code, 1);
    assert_eq!(
        bad.stderr,
        "Erro: nome inválido: 'Revisor_X'; use kebab-case\n"
    );
    assert!(!project
        .harness()
        .join("personas/custom/Revisor_X.md")
        .exists());

    assert_eq!(persona(&project, &["create", NAME], YAML).code, 3);
    let again = persona(&project, &["create", NAME], BLOCK_YAML);
    assert_eq!(again.code, 1);
    assert_eq!(
        again.stderr,
        "Erro: a persona já existe em personas/custom/revisor-de-testes.md; escolha outro nome\n"
    );
    assert_eq!(read_persona(&project), EXPECTED);
}

#[test]
fn ct03_finalize_generates_only_the_persona_agents() {
    let project = Project::new();
    assert_eq!(persona(&project, &["create", NAME], YAML).code, 3);
    let before = files(project.root());

    let run = persona(&project, &["finalize", NAME], "");

    assert_eq!(run.stderr, "");
    assert_eq!(
        run.stdout,
        "Arquivo gerado: .claude/agents/vostok-revisor-de-testes.md\n\
         Arquivo gerado: .codex/agents/vostok-revisor-de-testes.toml\n\
         Próximo: responder ao usuário\n"
    );
    assert_eq!(run.code, 0);
    let after = files(project.root());
    let changed: Vec<&PathBuf> = after
        .iter()
        .filter(|(path, content)| before.get(*path) != Some(*content))
        .map(|(path, _)| path)
        .collect();
    assert_eq!(
        changed,
        [
            &PathBuf::from(".claude/agents/vostok-revisor-de-testes.md"),
            &PathBuf::from(".codex/agents/vostok-revisor-de-testes.toml"),
        ]
    );
    assert!(before.keys().all(|path| after.contains_key(path)));
}

#[test]
fn finalize_of_an_unknown_persona_points_to_create() {
    let project = Project::new();
    let before = files(project.root());

    let run = persona(&project, &["finalize", "nada"], "");

    assert_eq!(run.code, 1);
    assert_eq!(run.stdout, "Próximo: vostok persona create nada\n");
    assert_eq!(
        run.stderr,
        "Erro: persona não encontrada: personas/custom/nada.md\n"
    );
    assert_eq!(files(project.root()), before);
}
