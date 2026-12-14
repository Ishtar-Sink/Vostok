//! Contagem de evidências por estado e data da entrada no status no resumo de cada tarefa da leitura do painel (SPEC-117, RF-81, RF-83, CT-57, CT-59).
#![cfg(feature = "painel")]

use std::fs;
use std::path::Path;

use tempfile::TempDir;
use vostok::harness::Harness;
use vostok::painel::read::route;
use vostok::painel::Painel;
use vostok::support::sha256_hex;

const TASK: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const TASKS_CONFIG: &str = "status:\n  pending: pending\n  approved: approved\n  in_progress: in_progress\n  validating: validating\n  blocked: blocked\n  done: done\n  executed: executed\n  queued: queued\n  awaiting_review: awaiting_review\n  cancelled: cancelled\nexecution_section: Execução\nevidence_subsection: Evidências\nrecord_section: Registro de execução\nevidence_from_verify: \"automática, da verificação\"\nevidence_review_kinds: [automática]\n";
const REGISTRO_HEAD: &str = "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n";
const VERIFICACAO: &str = "### Evidências\n\n- `conferida.txt` (automática): `cat conferida.txt`\n- `recusada.txt` (automática): `cat recusada.txt`\n- `pendente.txt` (automática): `cat pendente.txt`\n- `faltando.txt` (automática): `cat faltando.txt`\n- `tela.png` (print): tela\n";
const FOUR_STATES: &str =
    r#""evidence_counts":{"a_conferir":1,"nao_geradas":1,"recusadas":1,"conferidas":1}"#;
const NO_EVIDENCE: &str =
    r#""evidence_counts":{"a_conferir":0,"nao_geradas":0,"recusadas":0,"conferidas":0}"#;
const SEVEN_ROWS: &str = "| 1 | 2026-12-01T10:00:00Z | detalhamento | pending | x |\n| 2 | 2026-12-01T11:00:00Z | início | queued | x |\n| 3 | 2026-12-01T12:00:00Z | começo | in_progress | x |\n| 4 | 2026-12-01T13:00:00Z | execução | awaiting_review | x |\n| 5 | 2026-12-01T14:00:00Z | ajuste | in_progress | x |\n| 6 | 2026-12-01T15:00:00Z | conferência | usuário | x |\n| 7 | 2026-12-01T16:00:00Z | testes | passed | x |\n";
const SINCE_FIVE: &str = r#""status_since":"2026-12-01T14:00:00Z""#;

fn write(project: &Path, relative: &str, content: &str) {
    let path = project.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn hash8(bytes: &[u8]) -> String {
    sha256_hex(bytes)[..8].to_string()
}

/// Projeto com a SPEC-001 e a TASK-01 em `status`, com as cinco evidências de `VERIFICACAO`
/// (`faltando.txt` e `tela.png` sem arquivo ou sem aval) e o registro dado, sem as linhas de conferência.
fn project(status: &str, registro_rows: &str) -> (TempDir, Painel) {
    let dir = TempDir::new().unwrap();
    let p = dir.path();
    write(
        p,
        "vostok/config/main.yml",
        "paths:\n  specs: ./work/specs\n  plans: ./work/plans\n  tasks: ./work/tasks\n  archive: ./work/.archive\n",
    );
    write(
        p,
        "vostok/config/specs.yml",
        "draft_dir: draft\nrefined_dir: refined\n",
    );
    write(p, "vostok/config/tasks.yml", TASKS_CONFIG);
    write(
        p,
        "vostok/work/specs/refined/SPEC-001-tarefa.md",
        "---\nid: SPEC-001\ntitle: \"Tarefa\"\ntype: feature\nstatus: planned\n---\n\n# Tarefa\n",
    );
    write(
        p,
        &format!("{TASK}/estado.yml"),
        &format!("id: TASK-01\ntitle: \"Tarefa\"\nstatus: {status}\nwave: 1\n"),
    );
    write(p, &format!("{TASK}/verificacao.md"), VERIFICACAO);
    write(
        p,
        &format!("{TASK}/registro.md"),
        &format!("{REGISTRO_HEAD}{registro_rows}"),
    );
    let painel = Painel::new(&Harness {
        root: p.join("vostok"),
    })
    .unwrap();
    (dir, painel)
}

/// A mesma tarefa com `conferida.txt` conferida, `recusada.txt` recusada e `pendente.txt` a conferir.
fn project_with_four_states() -> (TempDir, Painel) {
    let (dir, painel) = project("in_progress", "");
    let evidence = dir.path().join(TASK).join("evidencias");
    for name in ["conferida.txt", "recusada.txt", "pendente.txt", "tela.png"] {
        write(&evidence, name, &format!("conteúdo de {name}"));
    }
    let hash = |name: &str| hash8(&fs::read(evidence.join(name)).unwrap());
    let rows = format!(
        "| 1 | 2026-11-09 | conferência | usuário | evidência conferida.txt conferida pelo usuário (sha256 {}) |\n| 2 | 2026-11-09 | rejeição | blocked | evidência recusada.txt rejeitada pelo usuário (sha256 {}): falta o total |\n",
        hash("conferida.txt"),
        hash("recusada.txt")
    );
    write(
        dir.path(),
        &format!("{TASK}/registro.md"),
        &format!("{REGISTRO_HEAD}{rows}"),
    );
    (dir, painel)
}

fn get(painel: &Painel, target: &str) -> String {
    let parts: Vec<&str> = target.trim_matches('/').split('/').collect();
    let reply = route(painel, &parts, "").expect("rota existe");
    assert_eq!(reply.status, 200, "{target}");
    String::from_utf8(reply.body).unwrap()
}

#[test]
fn facts_visao_traz_as_quatro_contagens() {
    let (_dir, painel) = project_with_four_states();
    let body = get(&painel, "/api/visao");
    assert!(body.contains(FOUR_STATES), "{body}");
    assert!(body.contains(r#""pending_reviews":1"#), "{body}");
}

#[test]
fn facts_spec_e_tarefa_trazem_as_mesmas_contagens() {
    let (_dir, painel) = project_with_four_states();
    let spec = get(&painel, "/api/specs/SPEC-001");
    assert!(spec.contains(FOUR_STATES), "{spec}");
    assert!(spec.contains(r#""pending_reviews":1"#), "{spec}");
    let task = get(&painel, "/api/tarefas/SPEC-001/TASK-01");
    assert!(task.contains(FOUR_STATES), "{task}");
}

#[test]
fn facts_tarefa_sem_evidencias_tem_contagens_zeradas() {
    let (dir, painel) = project("pending", "");
    write(
        dir.path(),
        &format!("{TASK}/verificacao.md"),
        "### Verificação\n\ntrue\n",
    );
    let body = get(&painel, "/api/visao");
    assert!(body.contains(NO_EVIDENCE), "{body}");
    assert!(body.contains(r#""pending_reviews":0"#), "{body}");
}

#[test]
fn facts_status_since_e_a_data_da_ultima_entrada_no_status() {
    let (_dir, painel) = project("in_progress", SEVEN_ROWS);
    let body = get(&painel, "/api/visao");
    assert!(body.contains(SINCE_FIVE), "{body}");
}

#[test]
fn facts_status_since_repetido_fica_na_primeira_linha_da_sequencia() {
    let rows = "| 3 | 2026-12-01T12:00:00Z | começo | in_progress | x |\n| 4 | 2026-12-01T13:00:00Z | reaproveitada | awaiting_review | x |\n| 5 | 2026-12-01T14:00:00Z | reaproveitada | awaiting_review | x |\n";
    let (_dir, painel) = project("awaiting_review", rows);
    let body = get(&painel, "/api/visao");
    assert!(
        body.contains(r#""status_since":"2026-12-01T13:00:00Z""#),
        "{body}"
    );
}

#[test]
fn facts_status_since_vazio_sem_registro() {
    let (dir, painel) = project("pending", "");
    let body = get(&painel, "/api/visao");
    assert!(body.contains(r#""status_since":"""#), "{body}");
    fs::remove_file(dir.path().join(TASK).join("registro.md")).unwrap();
    let body = get(&painel, "/api/visao");
    assert!(body.contains(r#""status_since":"""#), "{body}");
}

#[test]
fn facts_status_since_vazio_quando_o_status_nao_tem_linha() {
    let rows: String = SEVEN_ROWS
        .lines()
        .take(3)
        .map(|line| format!("{line}\n"))
        .collect();
    let (_dir, painel) = project("done", &rows);
    let body = get(&painel, "/api/visao");
    assert!(body.contains(r#""status_since":"""#), "{body}");
}

#[test]
fn facts_status_since_ignora_o_historico_de_ajustes() {
    let rows = "| 1 | 2026-12-01T10:00:00Z | detalhamento | pending | x |\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n| 1 | 2026-12-05 | revisor | in_progress |\n";
    let (_dir, painel) = project("in_progress", rows);
    let body = get(&painel, "/api/visao");
    assert!(body.contains(r#""status_since":"""#), "{body}");
}

#[test]
fn facts_status_since_nas_tres_rotas() {
    let (_dir, painel) = project("in_progress", SEVEN_ROWS);
    for target in [
        "/api/visao",
        "/api/specs/SPEC-001",
        "/api/tarefas/SPEC-001/TASK-01",
    ] {
        let body = get(&painel, target);
        assert!(body.contains(SINCE_FIVE), "{target}: {body}");
    }
}
