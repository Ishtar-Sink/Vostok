//! As skills de projeto e de finalização usam os comandos novos e ficam menores (SPEC-113,
//! CT-24).

use std::process::Command;

use vostok::embedded;

fn skill(name: &str) -> String {
    let path = format!("skills/default/{name}/SKILL.md");
    String::from_utf8(embedded::file(&path).unwrap().to_vec()).unwrap()
}

/// Cada comando precisa estar no texto e existir no binário.
fn assert_cites(name: &str, commands: &[&str]) {
    let content = skill(name);
    for command in commands {
        assert!(
            content.contains(&format!("vostok {command}")),
            "{name}: falta `vostok {command}`"
        );
        let status = Command::new(env!("CARGO_BIN_EXE_vostok"))
            .args(command.split(' '))
            .arg("--help")
            .output()
            .unwrap()
            .status;
        assert!(status.success(), "{name}: `vostok {command}` não existe");
    }
}

fn assert_lacks(name: &str, snippets: &[&str]) {
    let content = skill(name);
    for snippet in snippets {
        assert!(!content.contains(snippet), "{name}: sobra `{snippet}`");
    }
}

/// Tamanhos medidos com `git show v0.19.1:<caminho> | wc -c`.
fn assert_smaller(limits: &[(&str, usize)]) {
    for (name, limit) in limits {
        let size = skill(name).len();
        println!("{name}: {size} bytes (0.19.1: {limit})");
        assert!(size < *limit, "{name}: {size} bytes, limite {limit}");
    }
}

#[test]
fn ct24_decompose_project_usa_a_cli() {
    assert_cites(
        "decompose-project",
        &["project candidates", "project mark-proposed"],
    );
    assert!(skill("decompose-project").contains("Com pergunta `aberta`, ele recusa"));
    assert_lacks(
        "decompose-project",
        &["vostok project list", "vostok project validate"],
    );
}

#[test]
fn ct24_refine_project_usa_a_cli() {
    assert_cites("refine-project", &["project candidates", "project round"]);
    assert_lacks("refine-project", &["vostok project list"]);
}

#[test]
fn ct24_refine_project_grava_as_perguntas_antes_da_rodada() {
    let content = skill("refine-project");
    let write = content.find("vostok question write <PRJ_ID>").unwrap();
    let round = content.find("vostok project round <PRJ_ID> refine`, sem `--abertas`");
    assert!(round.is_some_and(|round| write < round));
}

#[test]
fn ct24_adjust_project_usa_a_cli() {
    assert_cites(
        "adjust-project",
        &["project candidates", "project adjust record"],
    );
    assert_lacks(
        "adjust-project",
        &[
            "vostok project list proposed",
            "Com a decomposição válida, registre",
        ],
    );
}

#[test]
fn ct24_approve_project_usa_a_cli() {
    assert_cites(
        "approve-project",
        &["project candidates", "project approve"],
    );
    assert!(skill("approve-project").contains("Só sem a versão mostrada na conversa (passo 4)"));
    assert_lacks("approve-project", &["vostok project list"]);
}

#[test]
fn ct24_finalize_spec_usa_a_cli() {
    assert_cites(
        "finalize-spec",
        &["spec candidates", "spec next", "finalize validate"],
    );
    assert!(
        skill("finalize-spec").contains("Tarefa avulsa citada (`QT-NNN`): confira `status: done`")
    );
    assert_lacks(
        "finalize-spec",
        &[
            "leia o front-matter das refinadas",
            "No máximo 2 rodadas",
            "Confira os três documentos",
        ],
    );
}

#[test]
fn rnf04_skills_de_projeto_e_de_finalizacao_menores_que_as_da_0_19_1() {
    assert_smaller(&[
        ("decompose-project", 7908),
        ("refine-project", 10887),
        ("adjust-project", 8083),
        ("approve-project", 5577),
        ("finalize-spec", 12458),
    ]);
}
