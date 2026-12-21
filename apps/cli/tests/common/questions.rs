//! Auxiliares dos testes do arquivo de perguntas (SPEC-105).

use std::net::SocketAddr;
use std::path::PathBuf;

use super::painel_http::{body_text, get_raw};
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

/// Projeto com o PRJ-001, a SPEC-001 e a SPEC-002 criados.
pub fn project_with_specs() -> Project {
    let project = Project::new();
    project
        .vostok()
        .args(["project", "new", "Loja"])
        .assert()
        .success();
    for title in ["Primeira", "Segunda"] {
        project
            .vostok()
            .args(["spec", "new", title])
            .assert()
            .success();
    }
    project
}

/// O bloco de pergunta com a lista `specs`, que a torna herdada pelas specs citadas.
pub fn with_specs(block: String, specs: &str) -> String {
    format!("{block}    specs: [{specs}]\n")
}

/// O documento de `GET /api/perguntas/<scope>`, exigindo 200 e JSON.
pub fn panel_document(address: SocketAddr, scope: &str) -> serde_json::Value {
    let response = get_raw(address, &format!("/api/perguntas/{scope}"), None);
    let text = body_text(&response);
    assert!(
        response.status().contains(" 200 "),
        "{} {text}",
        response.head
    );
    assert_eq!(
        response.header("Content-Type").as_deref(),
        Some("application/json; charset=utf-8")
    );
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{error}: {text}"))
}

/// Rodada de 6 perguntas para cobrir os estados: depois de `answer_states`, a Q-01 está
/// respondida, a Q-02 em rever, a Q-03 bloqueada, a Q-04 pendente, a Q-05 não se aplica
/// e a Q-06 respondida.
pub fn states_round() -> String {
    round_of(
        1,
        &[
            question_block("Primeira", ""),
            question_block("Segunda", "{ pergunta: Q-01 }"),
            question_block("Terceira", "{ pergunta: Q-04 }"),
            question_block("Quarta", ""),
            question_block("Quinta", "{ pergunta: Q-01, opcao: A }"),
            question_block("Sexta", ""),
        ],
    )
}

/// Responde pelo chat, nesta ordem: Q-01 A, Q-02 A, Q-06 A e Q-01 B.
pub fn answer_states(project: &Project) {
    for (id, option) in [("Q-01", "A"), ("Q-02", "A"), ("Q-06", "A"), ("Q-01", "B")] {
        project
            .vostok()
            .args(["question", "answer", "SPEC-001", id, "--opcao", option])
            .assert()
            .success();
    }
}

/// Projeto com a SPEC-001 e uma pergunta em cada estado.
pub fn states_project() -> Project {
    let project = spec_project();
    write_round(&project, "SPEC-001", &states_round()).success();
    answer_states(&project);
    project
}
