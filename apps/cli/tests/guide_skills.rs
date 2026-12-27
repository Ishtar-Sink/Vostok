//! As skills de spec e de plano usam os comandos novos e ficam menores (SPEC-113, CT-24).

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
fn ct24_create_spec_sem_a_conferencia_repetida() {
    assert_lacks(
        "create-spec",
        &["Conferir o rascunho", "vostok spec list draft"],
    );
}

#[test]
fn ct24_refine_spec_usa_a_cli() {
    assert_cites(
        "refine-spec",
        &["spec candidates", "spec next", "spec mark-refined"],
    );
    assert_lacks(
        "refine-spec",
        &[
            "vostok spec list",
            "vostok spec validate <SPEC_ID>\n```",
            "vostok spec adjust validate",
        ],
    );
}

#[test]
fn ct24_adjust_spec_usa_a_cli() {
    assert_cites(
        "adjust-spec",
        &["spec candidates", "spec impact", "spec adjust validate"],
    );
    assert!(skill("adjust-spec").contains("Próximo ajuste: N"));
    assert_lacks(
        "adjust-spec",
        &[
            "vostok spec list",
            "vostok task status",
            "`covers`",
            "pule este passo: o `validate`",
        ],
    );
}

#[test]
fn ct24_approve_spec_usa_a_cli() {
    assert_cites(
        "approve-spec",
        &["spec candidates", "spec next", "spec impact"],
    );
    assert_lacks("approve-spec", &["vostok spec list", "do passo 3"]);
}

#[test]
fn ct24_plan_tasks_usa_a_cli() {
    assert_cites("plan-tasks", &["spec candidates"]);
    assert_lacks(
        "plan-tasks",
        &["vostok spec list", "vostok plan adjust validate"],
    );
}

#[test]
fn ct24_adjust_plan_usa_a_cli() {
    assert_cites("adjust-plan", &["spec candidates", "plan adjust record"]);
    assert_lacks(
        "adjust-plan",
        &[
            "Os planos existentes são os arquivos",
            "Diferenças de perfil são resolvidas",
        ],
    );
}

#[test]
fn ct24_approve_plan_usa_a_cli() {
    assert_cites(
        "approve-plan",
        &["spec candidates", "plan next", "plan approve mark-planned"],
    );
    assert_lacks(
        "approve-plan",
        &[
            "Os planos existentes são os arquivos",
            "vostok plan approve validate",
        ],
    );
}

#[test]
fn ct24_revisao_registrada_sem_contar_a_rodada() {
    for name in ["refine-spec", "adjust-spec"] {
        assert_cites(name, &["review record"]);
        assert!(
            skill(name).contains("vostok review record spec <SPEC_ID>"),
            "{name}"
        );
    }
    for name in ["plan-tasks", "adjust-plan"] {
        assert_cites(name, &["review record"]);
        assert!(
            skill(name).contains("vostok review record plan <SPEC_ID>"),
            "{name}"
        );
    }
    for name in ["refine-spec", "adjust-spec", "plan-tasks", "adjust-plan"] {
        assert_lacks(name, &["--rodada", "<N+1>"]);
    }
}

#[test]
fn rnf04_skills_de_spec_e_de_plano_menores_que_as_da_0_19_1() {
    assert_smaller(&[
        ("create-spec", 4896),
        ("refine-spec", 17112),
        ("adjust-spec", 14188),
        ("approve-spec", 7418),
        ("plan-tasks", 13727),
        ("adjust-plan", 13040),
        ("approve-plan", 20324),
    ]);
}
