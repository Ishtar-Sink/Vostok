//! Auxiliares dos testes do arquivo de perguntas (SPEC-105).

use std::path::PathBuf;

use super::Project;

/// Rodada 1 do contrato: duas perguntas completas.
pub const ROUND_TWO: &str = r#"rodada: 1
perguntas:
  - titulo: "Onde o formulário grava as respostas?"
    decide: "Escolher onde ficam as respostas do formulário."
    hoje: "As respostas só existem no chat e em work/decisoes/."
    spec_preve: "O estudo recomenda um arquivo por escopo."
    opcoes:
      - { id: A, rotulo: "Arquivo do harness", consequencia: "Painel e chat respondem o mesmo arquivo." }
      - { id: B, rotulo: "Navegador", consequencia: "Sem paridade com o chat." }
    recomendada: A
    porque: "Sem o arquivo não há paridade com o chat."
  - titulo: "Quantas perguntas por tela?"
    decide: "Escolher quantas perguntas aparecem juntas."
    opcoes:
      - { id: A, rotulo: "Uma", consequencia: "Foco total." }
      - { id: B, rotulo: "Duas", consequencia: "Menos telas." }
      - { id: C, rotulo: "Todas", consequencia: "Tela longa." }
    recomendada: B
    porque: "Equilibra foco e ritmo."
"#;

/// Projeto com a SPEC-001 criada.
pub fn spec_project() -> Project {
    let project = Project::new();
    project
        .vostok()
        .args(["spec", "new", "Teste"])
        .assert()
        .success();
    project
}

/// Roda `question write <scope>` com o YAML na entrada padrão.
pub fn write_round(project: &Project, scope: &str, yaml: &str) -> assert_cmd::assert::Assert {
    project
        .vostok()
        .args(["question", "write", scope])
        .write_stdin(yaml)
        .assert()
}

pub fn questions_file(project: &Project, scope: &str) -> PathBuf {
    project
        .harness()
        .join("work/perguntas")
        .join(format!("{scope}.yml"))
}

pub fn decisions_file(project: &Project, scope: &str) -> PathBuf {
    project
        .harness()
        .join("work/decisoes")
        .join(format!("{scope}.md"))
}
