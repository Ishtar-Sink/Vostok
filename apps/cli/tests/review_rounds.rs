//! Registro e rodada da revisão de spec e de plano (SPEC-113, RF-16 e RF-17).

mod common;

use std::fs;
use std::path::PathBuf;

use common::Project;
use vostok::support::sha256_hex;

const TABLE: &str = "| # | Local | Problema | Correção | Muda o escopo |\n|---|---|---|---|---|\n";
const BODY: &str =
    "\n# Exemplo\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n";
const NO_FINDINGS: &str = "Nenhum achado.\n";

fn doc(body: &str, adjustments: u32) -> String {
    format!(
        "---\nid: SPEC-001\nstatus: refined\nadjustments: {adjustments}\ncontent_hash: {}\n---\n{body}",
        sha256_hex(body.as_bytes())
    )
}

fn spec_path(project: &Project) -> PathBuf {
    project
        .harness()
        .join("work/specs/refined/SPEC-001-exemplo.md")
}

fn plan_path(project: &Project) -> PathBuf {
    project.harness().join("work/plans/SPEC-001.md")
}

fn registry_path(project: &Project) -> PathBuf {
    project.harness().join("work/revisoes/SPEC-001.yml")
}

fn setup(rounds: u32) -> Project {
    let project = Project::new();
    let config = project.harness().join("config/main.yml");
    let current = fs::read_to_string(&config).expect("ler main.yml");
    let kept = current.split("\nreview:").next().expect("início");
    fs::write(
        config,
        format!(
            "{kept}\nreview:\n  spec: true\n  plan: true\n  task: true\n\nreview_rounds:\n  spec: {rounds}\n  plan: {rounds}\n  task: 1\n"
        ),
    )
    .expect("gravar main.yml");
    for path in [spec_path(&project), plan_path(&project)] {
        fs::create_dir_all(path.parent().expect("pasta")).expect("criar a pasta");
        fs::write(path, doc(BODY, 0)).expect("gravar o documento");
    }
    project
}

fn run(project: &Project, args: &[&str], input: &str) -> (i32, String, String) {
    let output = project
        .vostok()
        .args(args)
        .write_stdin(input)
        .output()
        .expect("rodar vostok");
    (
        output.status.code().expect("código de saída"),
        String::from_utf8(output.stdout).expect("stdout em UTF-8"),
        String::from_utf8(output.stderr).expect("stderr em UTF-8"),
    )
}

fn record(project: &Project, flow: &str, input: &str, extra: &[&str]) -> (i32, String, String) {
    let args = [&["review", "record", flow, "SPEC-001"], extra].concat();
    run(project, &args, input)
}

fn recorded(project: &Project, flow: &str) {
    let (code, _, err) = record(project, flow, NO_FINDINGS, &[]);
    assert_eq!(code, 0, "{err}");
}

fn brief(project: &Project, flow: &str) -> String {
    let (code, out, err) = run(project, &["review", "brief", flow, "SPEC-001"], "");
    assert_eq!(code, 0, "{err}");
    out
}

fn registry(project: &Project) -> String {
    fs::read_to_string(registry_path(project)).expect("ler o registro")
}

#[test]
fn registro_spec_com_achados_grava_rodada_e_versao() {
    let project = setup(1);
    let input = format!(
        "{TABLE}| 1 | RF-01 | duas leituras | dizer qual | não |\n| 2 | CA-02 | a \\| b | trocar | sim |\n"
    );
    let (code, out, err) = record(&project, "spec", &input, &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        "Revisão de spec da SPEC-001 gravada em vostok/work/revisoes/SPEC-001.yml: rodada 1 de 1, 2 achado(s), 1 com mudança de escopo.\nPróximo: corrigir o que está em `Falta:` pela skill adjust-spec\n"
    );
    let saved = registry(&project);
    let version = &sha256_hex(BODY.as_bytes())[..12];
    for line in [
        "  - rodada: 1\n",
        &format!("    versao: {version}\n"),
        "    achados: 2\n",
        "    muda_escopo: 1\n",
        "    ajustes: 0\n",
        "plan: []\n",
    ] {
        assert!(saved.contains(line), "falta {line:?} em:\n{saved}");
    }
}

#[test]
fn registro_plano_sem_achados_grava_zero() {
    let project = setup(1);
    recorded(&project, "plan");
    let saved = registry(&project);
    let version = &sha256_hex(doc(BODY, 0).as_bytes())[..12];
    assert!(
        saved.starts_with("spec: []\nplan:\n  - rodada: 1\n"),
        "{saved}"
    );
    assert!(
        saved.contains(&format!(
            "    versao: {version}\n    achados: 0\n    muda_escopo: 0\n"
        )),
        "{saved}"
    );
}

#[test]
fn roteiro_sem_rodada_usa_a_seguinte() {
    for flow in ["spec", "plan"] {
        let project = setup(2);
        assert!(brief(&project, flow).contains("- Rodada: 1 de 2\n"));
        recorded(&project, flow);
        assert!(brief(&project, flow).contains("- Rodada: 2 de 2\n"));
        recorded(&project, flow);
        let saved = registry(&project);
        assert!(saved.contains("  - rodada: 2\n"), "{saved}");
    }
}

#[test]
fn roteiro_depois_da_ultima_rodada_mostra_o_limite() {
    for flow in ["spec", "plan"] {
        let project = setup(1);
        recorded(&project, flow);
        assert_eq!(
            brief(&project, flow),
            format!("Limite de 1 rodada(s) de revisão para {flow} atingido.\n")
        );
    }
}

#[test]
fn ajuste_do_revisor_mantem_a_contagem() {
    let project = setup(2);
    recorded(&project, "spec");
    let adjusted = format!("{BODY}| 1 | 2026-12-26 | revisor | correção |\n");
    fs::write(spec_path(&project), doc(&adjusted, 1)).expect("ajustar a spec");
    assert!(brief(&project, "spec").contains("- Rodada: 2 de 2\n"));
}

#[test]
fn outro_ajuste_ou_edicao_manual_recomeca_a_contagem() {
    let project = setup(2);
    recorded(&project, "spec");
    let adjusted = format!(
        "{BODY}| 1 | 2026-12-26 | revisor | correção |\n| 2 | 2026-12-26 | agente | mudança |\n"
    );
    fs::write(spec_path(&project), doc(&adjusted, 2)).expect("ajustar a spec");
    assert!(brief(&project, "spec").contains("- Rodada: 1 de 2\n"));

    let project = setup(2);
    recorded(&project, "spec");
    let edited = doc(BODY, 0).replace("# Exemplo", "# Exemplo editado");
    fs::write(spec_path(&project), edited).expect("editar a spec");
    assert!(brief(&project, "spec").contains("- Rodada: 1 de 2\n"));
}

#[test]
fn registro_com_tabela_ilegivel_nao_grava() {
    let project = setup(1);
    let row = |text: &str| format!("{TABLE}{text}\n");
    for input in [
        "texto solto\n".to_string(),
        row("| 1 | RF-01 | problema | não |"),
        row("| 1 | RF-01 | problema | correção | talvez |"),
        row("| um | RF-01 | problema | correção | não |"),
        TABLE.to_string(),
    ] {
        let (code, _, err) = record(&project, "spec", &input, &[]);
        assert_eq!(code, 1, "{input}");
        assert!(
            err.contains("| # | Local | Problema | Correção | Muda o escopo |"),
            "{input}: {err}"
        );
        assert!(!registry_path(&project).exists(), "{input}");
    }
}

#[test]
fn registro_acima_do_limite_nao_grava() {
    let project = setup(1);
    let limit = "fora do limite de 1 a 1 (review_rounds.spec)";
    for round in ["2", "0"] {
        let (code, _, err) = record(&project, "spec", NO_FINDINGS, &["--rodada", round]);
        assert_eq!(code, 1);
        assert!(err.contains(&format!("rodada {round} {limit}")), "{err}");
        assert!(!registry_path(&project).exists());
    }
    recorded(&project, "spec");
    let before = registry(&project);
    let (code, _, err) = record(&project, "spec", NO_FINDINGS, &[]);
    assert_eq!(code, 1);
    assert!(err.contains(&format!("rodada 2 {limit}")), "{err}");
    assert_eq!(registry(&project), before);
}

#[test]
fn registro_ilegivel_e_recusado_sem_regravar() {
    let project = setup(2);
    let path = registry_path(&project);
    fs::create_dir_all(path.parent().expect("pasta")).expect("criar a pasta");
    fs::write(&path, "spec: []\nlixo\nplan: []\n").expect("gravar o registro");
    let (code, _, err) = record(&project, "spec", NO_FINDINGS, &[]);
    assert_eq!(code, 1);
    assert!(err.contains("linha inesperada 'lixo'"), "{err}");
    assert_eq!(registry(&project), "spec: []\nlixo\nplan: []\n");
}

#[test]
fn registro_de_spec_recusa_tarefa_e_diff_exige_tarefa_e_persona() {
    let project = setup(1);
    for extra in [&["TASK-01"][..], &["--persona", "perf"]] {
        let (code, _, err) = record(&project, "spec", NO_FINDINGS, extra);
        assert_eq!(code, 1);
        assert!(
            err.contains("no fluxo spec não há tarefa nem --persona"),
            "{err}"
        );
    }
    assert_eq!(record(&project, "diff", NO_FINDINGS, &[]).0, 2);
    assert!(!registry_path(&project).exists());
}
