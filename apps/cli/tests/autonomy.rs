//! Testes de integração do aval de condução autônoma: `vostok spec autonomy grant|revoke|status`
//! e a citação do aval no `vostok context load` (SPEC-082).

mod common;

use std::fs;
use std::path::PathBuf;

use common::{failure_stderr, Project};

const DECISIONS_HEADER: &str =
    "| # | Data | Etapa | Decisão | Checagens | Fonte |\n|---|---|---|---|---|---|\n";

fn write_spec(project: &Project, dir: &str, id: &str, status: &str) -> PathBuf {
    let folder = project.harness().join("work/specs").join(dir);
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{id}-x.md"));
    fs::write(
        &file,
        format!("---\nid: {id}\ntitle: \"X\"\nstatus: {status}\n---\n\n# X\n"),
    )
    .unwrap();
    file
}

fn write_archived(project: &Project, id: &str) {
    let folder = project.harness().join("work/.archive").join(id);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("spec.md"),
        format!("---\nid: {id}\ntitle: \"X\"\nstatus: archived\n---\n\n# X\n"),
    )
    .unwrap();
}

fn grant(project: &Project, id: &str, ate: &str, motivo: &str) -> assert_cmd::assert::Assert {
    project
        .vostok()
        .args([
            "spec", "autonomy", "grant", id, "--ate", ate, "--motivo", motivo,
        ])
        .assert()
}

fn revoke(project: &Project, id: &str, motivo: &str) -> assert_cmd::assert::Assert {
    project
        .vostok()
        .args(["spec", "autonomy", "revoke", id, "--motivo", motivo])
        .assert()
}

fn status(project: &Project, id: &str) -> (i32, String) {
    let output = project
        .vostok()
        .args(["spec", "autonomy", "status", id])
        .output()
        .unwrap();
    let mut text = String::from_utf8(output.stdout).unwrap();
    text.push_str(&String::from_utf8(output.stderr).unwrap());
    (output.status.code().unwrap_or(-1), text)
}

fn context_load(project: &Project) -> String {
    let output = project
        .vostok()
        .args(["context", "load"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

fn decisions_file(project: &Project, id: &str) -> PathBuf {
    let folder = project.harness().join("work/decisoes");
    fs::create_dir_all(&folder).unwrap();
    folder.join(format!("{id}.md"))
}

fn aval_date(file: &PathBuf) -> String {
    fs::read_to_string(file)
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("  data: "))
        .expect("linha data do aval")
        .to_string()
}

fn config_file(project: &Project) -> PathBuf {
    project.harness().join("config/autonomy.yml")
}

fn draft_spec(project: &Project) -> PathBuf {
    project
        .vostok()
        .args(["spec", "new", "Conduzida"])
        .assert()
        .success();
    project
        .harness()
        .join("work/specs/draft/SPEC-001-conduzida.md")
}

#[test]
fn autonomy_grant_in_draft_and_planned_records_the_block() {
    let project = Project::new();
    let draft = draft_spec(&project);
    let planned = write_spec(&project, "refined", "SPEC-002", "planned");

    grant(&project, "SPEC-001", "approved", "refina e aprova").success();
    grant(&project, "SPEC-002", "implemented", "conduz até o fim").success();

    let draft_text = fs::read_to_string(&draft).unwrap();
    let planned_text = fs::read_to_string(&planned).unwrap();
    assert!(draft_text.contains("\nautonomy:\n"), "{draft_text}");
    assert!(draft_text.contains("\n  desde: draft\n"), "{draft_text}");
    assert!(draft_text.contains("\n  ate: approved\n"), "{draft_text}");
    assert!(
        draft_text.contains("\n  motivo: \"refina e aprova\"\n"),
        "{draft_text}"
    );
    assert!(
        planned_text.contains("\n  desde: planned\n"),
        "{planned_text}"
    );
    assert!(
        planned_text.contains("\n  ate: implemented\n"),
        "{planned_text}"
    );
    assert!(planned_text.contains("\n  data: "), "{planned_text}");
    assert!(
        planned_text.contains("\n  revogado: null\n"),
        "{planned_text}"
    );
    let rule = planned_text
        .lines()
        .find_map(|line| line.strip_prefix("  regra: "))
        .expect("linha regra");
    assert_eq!(rule.len(), 64, "{rule}");
    assert!(rule.chars().all(|c| c.is_ascii_hexdigit()), "{rule}");
}

#[test]
fn autonomy_grant_on_an_archived_spec_is_refused() {
    let project = Project::new();
    write_archived(&project, "SPEC-003");
    let stderr = failure_stderr(project.vostok().args([
        "spec",
        "autonomy",
        "grant",
        "SPEC-003",
        "--ate",
        "implemented",
        "--motivo",
        "vai",
    ]));
    assert!(stderr.contains("já terminou"), "{stderr}");
    let archived =
        fs::read_to_string(project.harness().join("work/.archive/SPEC-003/spec.md")).unwrap();
    assert!(!archived.contains("autonomy:"), "{archived}");
}

#[test]
fn autonomy_grant_with_ate_not_after_the_current_status_is_refused() {
    let project = Project::new();
    let file = write_spec(&project, "refined", "SPEC-001", "planned");
    for ate in ["approved", "planned"] {
        let stderr = failure_stderr(project.vostok().args([
            "spec", "autonomy", "grant", "SPEC-001", "--ate", ate, "--motivo", "vai",
        ]));
        assert!(stderr.contains("o status atual é planned"), "{stderr}");
    }
    let stderr = failure_stderr(project.vostok().args([
        "spec", "autonomy", "grant", "SPEC-001", "--ate", "foo", "--motivo", "vai",
    ]));
    assert!(
        stderr.contains("draft, refined, approved, planned, implemented"),
        "{stderr}"
    );
    assert!(!fs::read_to_string(&file).unwrap().contains("autonomy:"));
}

#[test]
fn autonomy_grant_without_motivo_is_refused() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    let stderr = failure_stderr(project.vostok().args([
        "spec",
        "autonomy",
        "grant",
        "SPEC-001",
        "--ate",
        "implemented",
        "--motivo",
        "  ",
    ]));
    assert!(stderr.contains("palavras do usuário"), "{stderr}");
}

#[test]
fn autonomy_grant_twice_is_refused_until_revoke() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    grant(&project, "SPEC-001", "implemented", "vai").success();
    let stderr = failure_stderr(project.vostok().args([
        "spec",
        "autonomy",
        "grant",
        "SPEC-001",
        "--ate",
        "implemented",
        "--motivo",
        "de novo",
    ]));
    assert!(stderr.contains("revogue antes"), "{stderr}");
}

#[test]
fn autonomy_revoke_keeps_the_block_and_status_exits_1() {
    let project = Project::new();
    let file = write_spec(&project, "refined", "SPEC-001", "planned");
    grant(&project, "SPEC-001", "implemented", "vai").success();
    revoke(&project, "SPEC-001", "pare").success();

    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("\n  revogado: 20"), "{text}");
    assert!(text.contains("\n  revogado_motivo: \"pare\"\n"), "{text}");
    assert!(text.contains("\n  desde: planned\n"), "{text}");
    assert!(text.contains("\n  motivo: \"vai\"\n"), "{text}");
    let (code, out) = status(&project, "SPEC-001");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("foi revogado"), "{out}");
}

#[test]
fn autonomy_revoke_without_an_active_aval_is_refused() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    let stderr = failure_stderr(
        project
            .vostok()
            .args(["spec", "autonomy", "revoke", "SPEC-001", "--motivo", "pare"]),
    );
    assert!(stderr.contains("não está sob o aval"), "{stderr}");
}

#[test]
fn autonomy_regrant_after_revoke_exits_0_and_keeps_the_history() {
    let project = Project::new();
    let file = write_spec(&project, "refined", "SPEC-001", "planned");
    grant(&project, "SPEC-001", "implemented", "vai").success();
    revoke(&project, "SPEC-001", "pare").success();
    grant(&project, "SPEC-001", "implemented", "pode seguir").success();

    let (code, out) = status(&project, "SPEC-001");
    assert_eq!(code, 0, "{out}");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("\nautonomy_history:\n"), "{text}");
    let item = text
        .lines()
        .find(|line| line.starts_with("  - {"))
        .expect("item do histórico");
    assert!(item.contains("revogado: 20"), "{item}");
    assert!(item.contains("revogado_motivo: \"pare\""), "{item}");
    assert!(text.contains("\n  motivo: \"pode seguir\"\n"), "{text}");
    assert!(text.contains("\n  revogado: null\n"), "{text}");
}

#[test]
fn autonomy_status_after_reaching_ate_exits_1() {
    let project = Project::new();
    let file = write_spec(&project, "refined", "SPEC-001", "planned");
    grant(&project, "SPEC-001", "implemented", "vai").success();
    let text = fs::read_to_string(&file)
        .unwrap()
        .replace("status: planned", "status: implemented");
    fs::write(&file, text).unwrap();

    let (code, out) = status(&project, "SPEC-001");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("terminou"), "{out}");
}

#[test]
fn autonomy_status_reports_ate_since_and_decisions() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    grant(&project, "SPEC-001", "implemented", "vai").success();
    fs::write(
        decisions_file(&project, "SPEC-001"),
        format!(
            "# Decisões\n\n{DECISIONS_HEADER}| 1 | 2999-01-01T00:00:00Z | approve-task | a | C1 | spec |\n| 2 | 2999-01-01T00:00:00Z | execute-task | b | C1 | regra |\n"
        ),
    )
    .unwrap();

    let (code, out) = status(&project, "SPEC-001");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("desde planned"), "{out}");
    assert!(out.contains("até implemented"), "{out}");
    assert!(out.contains("Decisões registradas: 2"), "{out}");
    assert!(out.contains("Limite de decisões: sem limite"), "{out}");
    assert!(out.contains("vale só para a SPEC-001"), "{out}");
}

#[test]
fn autonomy_status_at_max_decisions_exits_1_and_regrant_resets() {
    let project = Project::new();
    let file = write_spec(&project, "refined", "SPEC-001", "planned");
    let config = fs::read_to_string(config_file(&project)).unwrap();
    assert!(config.contains("max_decisions: 0"), "{config}");
    fs::write(
        config_file(&project),
        config.replace("max_decisions: 0", "max_decisions: 2"),
    )
    .unwrap();
    grant(&project, "SPEC-001", "implemented", "vai").success();
    let decisions = decisions_file(&project, "SPEC-001");
    fs::write(&decisions, format!("# Decisões\n\n{DECISIONS_HEADER}")).unwrap();

    let (code, out) = status(&project, "SPEC-001");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Limite de decisões: 2"), "{out}");

    let date = aval_date(&file);
    fs::write(
        &decisions,
        format!(
            "# Decisões\n\n{DECISIONS_HEADER}| 1 | {date} | approve-task | a | C1 | spec |\n| 2 | {date} | execute-task | b | C1 | regra |\n"
        ),
    )
    .unwrap();
    let (code, out) = status(&project, "SPEC-001");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("atingiu o limite de 2 decisões"), "{out}");

    std::thread::sleep(std::time::Duration::from_millis(1100));
    revoke(&project, "SPEC-001", "limite").success();
    grant(&project, "SPEC-001", "implemented", "mais um ciclo").success();
    let (code, out) = status(&project, "SPEC-001");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Decisões registradas: 0"), "{out}");
}

#[test]
fn autonomy_status_of_another_spec_exits_1_citing_the_owner() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    write_spec(&project, "refined", "SPEC-002", "planned");
    grant(&project, "SPEC-001", "implemented", "vai").success();

    let (code, out) = status(&project, "SPEC-002");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("não está sob o aval"), "{out}");
    assert!(
        out.contains("O aval ativo é da SPEC-001 e vale só para ela"),
        "{out}"
    );
}

#[test]
fn autonomy_status_with_a_changed_rule_exits_1() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    grant(&project, "SPEC-001", "implemented", "vai").success();
    let config = fs::read_to_string(config_file(&project)).unwrap();
    let config = config.replace("evidence_review: usuario", "evidence_review: coordenador");
    assert!(config.contains("evidence_review: coordenador"), "{config}");
    fs::write(config_file(&project), config).unwrap();

    let (code, out) = status(&project, "SPEC-001");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("regra de confiança mudou"), "{out}");
}

#[test]
fn autonomy_status_with_only_a_comment_added_stays_active() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    grant(&project, "SPEC-001", "implemented", "vai").success();
    let mut config = fs::read_to_string(config_file(&project)).unwrap();
    config.push_str("# mudança depois do aval\n");
    fs::write(config_file(&project), config).unwrap();

    let (code, out) = status(&project, "SPEC-001");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn autonomy_status_without_config_uses_the_defaults() {
    let project = Project::new();
    let file = write_spec(&project, "refined", "SPEC-001", "planned");
    fs::remove_file(config_file(&project)).unwrap();
    grant(&project, "SPEC-001", "implemented", "vai").success();
    assert!(fs::read_to_string(&file)
        .unwrap()
        .contains("\n  regra: padrao\n"));

    let (code, out) = status(&project, "SPEC-001");
    assert_eq!(code, 0, "{out}");
    for line in [
        "Conferência das evidências: usuario",
        "Efeitos externos autorizados: nenhum",
        "Limite de decisões: sem limite",
    ] {
        assert!(out.contains(line), "{line}\n{out}");
    }

    let installed = Project::new();
    write_spec(&installed, "refined", "SPEC-001", "planned");
    grant(&installed, "SPEC-001", "implemented", "vai").success();
    let (code, out) = status(&installed, "SPEC-001");
    assert_eq!(code, 0, "{out}");
    for line in [
        "Conferência das evidências: usuario",
        "Efeitos externos autorizados: nenhum",
        "Limite de decisões: sem limite",
    ] {
        assert!(out.contains(line), "{line}\n{out}");
    }
}

#[test]
fn autonomy_status_of_an_unknown_spec_fails() {
    let project = Project::new();
    let (code, out) = status(&project, "SPEC-404");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("não encontrada"), "{out}");
}

#[test]
fn autonomy_context_load_cites_the_aval_only_by_its_spec() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    write_spec(&project, "refined", "SPEC-002", "planned");
    grant(&project, "SPEC-001", "implemented", "vai").success();

    let out = context_load(&project);
    assert!(out.contains("# Aval de condução autônoma"), "{out}");
    let line = out
        .lines()
        .find(|line| line.starts_with("- SPEC-001:"))
        .expect("linha da SPEC-001");
    assert!(line.contains("até implemented"), "{line}");
    assert!(line.contains("Decisões registradas: 0"), "{line}");
    assert!(line.contains("vale só para a SPEC-001"), "{line}");
    assert!(
        !out.lines().any(|line| line.starts_with("- SPEC-002")),
        "{out}"
    );
}

#[test]
fn autonomy_context_load_without_aval_is_unchanged() {
    let project = Project::new();
    write_spec(&project, "refined", "SPEC-001", "planned");
    let out = context_load(&project);
    assert!(!out.contains("Aval de condução autônoma"), "{out}");
}

#[test]
fn autonomy_block_survives_the_refinement() {
    let project = Project::new();
    draft_spec(&project);
    grant(&project, "SPEC-001", "planned", "refina e planeja").success();
    project
        .vostok()
        .args(["spec", "refine", "SPEC-001", "fix"])
        .assert()
        .success();

    let refined = fs::read_to_string(
        project
            .harness()
            .join("work/specs/refined/SPEC-001-conduzida.md"),
    )
    .unwrap();
    assert!(refined.contains("\nautonomy:\n"), "{refined}");
    assert!(refined.contains("\n  desde: draft\n"), "{refined}");
    assert!(refined.contains("\n  ate: planned\n"), "{refined}");
    assert!(refined.contains("\n  revogado: null\n"), "{refined}");
}
