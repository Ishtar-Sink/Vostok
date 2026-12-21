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

/// Um item de `perguntas` com três opções; `depende` vazio omite a dependência.
pub fn question_block(title: &str, depende: &str) -> String {
    let mut block = format!(
        "  - titulo: \"{title}\"\n    decide: \"Decidir.\"\n    opcoes:\n      - {{ id: A, rotulo: \"A\", consequencia: \"x.\" }}\n      - {{ id: B, rotulo: \"B\", consequencia: \"x.\" }}\n      - {{ id: C, rotulo: \"C\", consequencia: \"x.\" }}\n    recomendada: A\n    porque: \"Porque sim.\"\n"
    );
    if !depende.is_empty() {
        block.push_str(&format!("    depende: {depende}\n"));
    }
    block
}

/// A rodada `number` com os blocos de pergunta já montados.
pub fn round_of(number: u32, blocks: &[String]) -> String {
    format!("rodada: {number}\nperguntas:\n{}", blocks.concat())
}

/// Rodada 1 com `count` perguntas de título realista.
pub fn many_questions(count: usize) -> String {
    let blocks: Vec<String> = (1..=count)
        .map(|n| {
            question_block(
                &format!("Pergunta número {n} com um título de tamanho realista para a lista"),
                "",
            )
        })
        .collect();
    round_of(1, &blocks)
}
