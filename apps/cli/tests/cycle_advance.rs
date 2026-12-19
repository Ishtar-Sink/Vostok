//! `vostok task advance`: as etapas que faltam na finalização da tarefa (SPEC-111, TASK-05).

mod aval;
mod common;

use aval::{conduct_grant, snapshot};
use common::detail_fixture::{run, set_config, set_status, task_file, write_file};
use common::Project;
use serde_json::Value;

const TASK_DIR: &str = "vostok/work/tasks/SPEC-001/TASK-01";
const SPEC_FILE: &str = "vostok/work/specs/refined/SPEC-001-exemplo.md";
const SPEC_TEXT: &str = "---\nid: SPEC-001\nstatus: planned\ntype: feature\n---\n\n# Exemplo\n";
const RECORD: &str = "## Registro de execução\n\n| # | Data | Etapa | Resultado | Detalhe |\n|---|---|---|---|---|\n\n## Histórico de ajustes\n\n| # | Data | Origem | Resumo |\n|---|---|---|---|\n";
const PASSING: &str = "echo passou";
const FAILING: &str = "grep dois a.txt";
const TESTS_STOP: &str = "Parar: testes: a tentativa 1 de 2 falhou; saída em validation/tests.out";
const TESTS_NEXT: &str = "Próximo: corrigir o código de \"Mudar\" e rodar de novo vostok task advance SPEC-001 TASK-01; sem mudança no código, os testes não rodam de novo";
const DONE_NEXT: &str = "Próximo: vostok task status SPEC-001 para a próxima tarefa da onda";
const TESTS_PROOF: &str = "verificação:testes.txt";

fn verification(command: &str, echo: &str) -> String {
    let evidences = format!("- `saida.txt` (automática): `echo {echo}`\n  - Título: Saída do eco\n  - Prova: o eco responde.\n  - Trecho: a linha `ok`.\n  - Falha: se aparecer `erro`, o eco quebrou.\n- `testes.txt` (automática, da verificação)\n  - Título: Saída dos testes\n  - Prova: os testes passam.\n  - Trecho: a linha `passou`.\n  - Falha: se aparecer `erro`, os testes quebraram.");
    format!("### Baseline\n\n- `true`\n\n### Verificação\n\n```bash\n# evidência: testes.txt\n{command}\n```\n\n### Evidências\n\n{evidences}\n")
}

/// Critérios da cena: um por prova, com "Como comprovar" e, se houver, a linha `Prova:`.
fn criteria(proofs: &[&str]) -> String {
    let items: Vec<String> = proofs
        .iter()
        .map(|proof| {
            let line = if proof.is_empty() {
                String::new()
            } else {
                format!("\n  > Prova: {proof}")
            };
            format!("- [ ] Critério (RF-01).\n\n  > Como comprovar: ver.{line}")
        })
        .collect();
    format!("### Concluída quando\n\n{}\n", items.join("\n\n"))
}

struct Scene<'a> {
    command: &'a str,
    echo: &'a str,
    proofs: &'a [&'a str],
    kinds: &'a str,
}

const BASE: Scene = Scene {
    command: PASSING,
    echo: "ok",
    proofs: &[TESTS_PROOF],
    kinds: "[]",
};

fn write_task_folder(project: &Project, dir: &str, state: &str, s: &Scene) {
    let parts = [
        ("estado.yml", state.to_string()),
        (
            "execucao.md",
            "### Mudar\n\n- `a.txt` (alterar): muda.\n".to_string(),
        ),
        ("verificacao.md", verification(s.command, s.echo)),
        ("criterios.md", criteria(s.proofs)),
        ("executivo.md", "Texto executivo.\n".to_string()),
        ("tecnico.md", "Texto técnico.\n".to_string()),
        ("registro.md", RECORD.to_string()),
    ];
    for (name, text) in parts {
        write_file(project, &format!("{dir}/{name}"), &text);
    }
}

fn state_of(id: &str, status: &str) -> String {
    format!("id: {id}\nspec: SPEC-001\nstatus: {status}\ndepends_on: []\ncloses_after: []\nattempts: 0\ntests_result: null\nregression_result: null\nevidence_result: null\n")
}

/// TASK-01 em pasta, com o baseline coletado e o status `executed`.
fn scene(s: &Scene) -> Project {
    let project = Project::new();
    set_config(&project, "evidence_review_kinds", s.kinds);
    write_file(&project, "a.txt", "um\n");
    write_file(&project, SPEC_FILE, SPEC_TEXT);
    write_task_folder(&project, TASK_DIR, &state_of("TASK-01", "in_progress"), s);
    ok(&project, &["task", "baseline", "SPEC-001", "TASK-01"]);
    set_status(&project, "TASK-01", "executed");
    project
}

fn advance(project: &Project, extra: &[&str]) -> (i32, String, String) {
    let output = project
        .vostok()
        .args(["task", "advance", "SPEC-001", "TASK-01"])
        .args(extra)
        .output()
        .unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn ok(project: &Project, args: &[&str]) {
    let (success, stdout, stderr) = run(project, args);
    assert!(success, "{args:?}\n{stdout}\n{stderr}");
}

fn evidence(project: &Project, extra: &[&str]) {
    let mut args = vec!["task", "evidence", "SPEC-001", "TASK-01"];
    args.extend_from_slice(extra);
    ok(project, &args);
}

fn state(project: &Project) -> String {
    task_file(project, "TASK-01", "estado.yml")
}

fn rows(project: &Project, row: &str) -> usize {
    let record = task_file(project, "TASK-01", "registro.md");
    record.lines().filter(|line| line.contains(row)).count()
}

fn tail(stdout: &str) -> (&str, &str) {
    let lines: Vec<&str> = stdout.lines().collect();
    match lines.as_slice() {
        [.., before, last] => (before, last),
        _ => panic!("saída com menos de duas linhas:\n{stdout}"),
    }
}

fn marks(project: &Project) -> String {
    task_file(project, "TASK-01", "criterios.md")
}

fn assert_done(project: &Project, code: i32, stdout: &str, stderr: &str) {
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert!(
        state(project).contains("status: done"),
        "{}",
        state(project)
    );
}

#[test]
fn happy_path_finishes_in_three_calls() {
    let project = scene(&Scene {
        proofs: &[TESTS_PROOF, "EV-01"],
        kinds: "[automática]",
        ..BASE
    });
    let (code, stdout, stderr) = advance(&project, &[]);
    assert_eq!(code, 4, "{stdout}\n{stderr}");
    assert_eq!(
        tail(&stdout),
        (
            "Parar: evidências: EV-01 a conferir pelo usuário",
            "Próximo: mostrar EV-01 ao usuário e, com a resposta dele, rodar vostok task evidence SPEC-001 TASK-01 --reviewed <EV-NN> ou --rejected <EV-NN> --motivo \"<palavras do usuário>\"; depois, vostok task advance SPEC-001 TASK-01"
        )
    );
    assert!(
        stdout.contains("- 2: EV-01 espera a conferência do usuário"),
        "{stdout}"
    );
    let text = marks(&project);
    assert_eq!(text.matches("- [x] ").count(), 1, "{text}");
    evidence(&project, &["--reviewed", "EV-01"]);
    let (code, stdout, stderr) = advance(&project, &[]);
    assert_done(&project, code, &stdout, &stderr);
    assert_eq!(stdout.lines().last(), Some(DONE_NEXT), "{stdout}");
    assert!(
        !stdout.lines().any(|line| line.starts_with("Parar:")),
        "{stdout}"
    );
    assert_eq!(stdout.matches("Próximo:").count(), 1, "{stdout}");
}

#[test]
fn repeated_test_failure_without_code_change_spends_no_attempt() {
    let project = scene(&Scene {
        command: FAILING,
        ..BASE
    });
    let mut outputs = Vec::new();
    for _ in 0..2 {
        let (code, stdout, stderr) = advance(&project, &[]);
        assert_eq!(code, 3, "{stdout}\n{stderr}");
        assert_eq!(tail(&stdout), (TESTS_STOP, TESTS_NEXT), "{stdout}");
        outputs.push(stdout);
    }
    let text = state(&project);
    assert!(text.contains("attempts: 1"), "{text}");
    assert!(text.contains("tests_result: failed"), "{text}");
    assert!(
        text.lines()
            .any(|line| line.starts_with("tests_failed_hash: ")),
        "{text}"
    );
    assert_eq!(rows(&project, "| testes | failed |"), 1);
    assert!(
        !outputs[1].contains("Testes de TASK-01 falharam"),
        "{}",
        outputs[1]
    );
    write_file(&project, "a.txt", "dois\n");
    let (code, stdout, stderr) = advance(&project, &[]);
    assert_done(&project, code, &stdout, &stderr);
    assert!(state(&project).contains("tests_result: passed"));
}

#[test]
fn resume_does_not_run_valid_steps_again() {
    let project = scene(&BASE);
    let executive = format!("{TASK_DIR}/executivo.md");
    write_file(&project, &executive, concat!("#", "{TASK_EXECUTIVE}\n"));
    let (code, stdout, stderr) = advance(&project, &[]);
    assert_eq!(code, 3, "{stdout}\n{stderr}");
    assert_eq!(
        tail(&stdout),
        (
            "Parar: documentos: o documento executivo.md de TASK-01 ainda está no template; escreva-o a partir de vostok task describe",
            "Próximo: vostok task describe SPEC-001 TASK-01; depois, vostok task advance SPEC-001 TASK-01"
        )
    );
    assert!(marks(&project).contains("- [x] "), "{}", marks(&project));
    write_file(&project, &executive, "Texto executivo.\n");
    let (code, stdout, stderr) = advance(&project, &[]);
    assert_done(&project, code, &stdout, &stderr);
    assert_eq!(rows(&project, "| testes | passed |"), 1);
    assert!(!stdout.contains("Testes de TASK-01 passaram"), "{stdout}");
}

#[test]
fn outside_finalization_only_prints_the_next_step() {
    let done = format!("{DONE_NEXT}\n");
    let cases = [
        ("a detalhar", 3, "Parar: a TASK-01 está pending: a detalhar\nPróximo: detalhar TASK-01 pela skill adjust-task\n".to_string()),
        ("pending", 4, "Parar: a TASK-01 está pending: aguarda a aprovação do usuário\nPróximo: pedir ao usuário a aprovação da TASK-01 (vostok task approve approve SPEC-001 TASK-01)\n".to_string()),
        ("approved", 4, "Parar: a TASK-01 está approved: aguarda o pedido de execução do usuário\nPróximo: pedir ao usuário a execução da TASK-01 (vostok task start SPEC-001 TASK-01)\n".to_string()),
        ("queued", 4, "Parar: a TASK-01 está queued: aguarda a vez na fila\nPróximo: aguardar a vez da tarefa e iniciá-la com vostok task begin SPEC-001 TASK-01\n".to_string()),
        ("in_progress", 3, "Parar: a TASK-01 está in_progress: a execução ainda não terminou\nPróximo: executar os passos de vostok task brief SPEC-001 TASK-01 e, ao terminar, vostok task check SPEC-001 TASK-01\n".to_string()),
        ("blocked", 4, "Parar: a TASK-01 está blocked: espera a decisão do usuário\nPróximo: mostrar as falhas ao usuário e, com a decisão dele, vostok task resume SPEC-001 TASK-01 \"<decisão do usuário>\"\n".to_string()),
        ("done", 0, done.clone()),
        ("cancelled", 0, done),
    ];
    for (status, expected_code, expected) in cases {
        let project = scene(&BASE);
        let to_detail = status == "a detalhar";
        if to_detail {
            let path = format!("{TASK_DIR}/execucao.md");
            let steps = concat!("\n### Passos\n\n#", "{TASK_STEPS}\n");
            let text = format!("{}{steps}", task_file(&project, "TASK-01", "execucao.md"));
            write_file(&project, &path, &text);
        }
        set_status(
            &project,
            "TASK-01",
            if to_detail { "pending" } else { status },
        );
        let before = snapshot(&project);
        let (code, stdout, stderr) = advance(&project, &[]);
        assert_eq!(code, expected_code, "{status}: {stdout}\n{stderr}");
        assert_eq!(stdout, expected, "{status}");
        assert!(snapshot(&project) == before, "{status}: a pasta mudou");
    }
}

#[test]
fn json_has_the_same_data_and_the_exit_code() {
    let project = scene(&Scene {
        command: FAILING,
        ..BASE
    });
    let (code, stdout, stderr) = advance(&project, &["--json"]);
    let value: Value = serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("{e}\n{stdout}"));
    assert!(!stdout.contains("Testes de TASK-01"), "{stdout}");
    assert_eq!(code, 3, "{stderr}");
    assert_eq!(value["codigo"], 3);
    let stop = TESTS_STOP.trim_start_matches("Parar: ");
    assert_eq!(value["parar"], stop);
    assert_eq!(value["proximo"], TESTS_NEXT.trim_start_matches("Próximo: "));
    let task = serde_json::json!({"id": "TASK-01", "status": "validating", "resultado": "parou", "motivo": stop});
    assert_eq!(value["tarefas"], serde_json::json!([task]));
    let pending = serde_json::json!([{"numero": 1, "ligado": true, "motivo": "os testes da tarefa ainda não passaram"}]);
    assert_eq!(value["criterios"], pending);
    write_file(&project, "a.txt", "dois\n");
    let (code, stdout, _) = advance(&project, &["--json"]);
    let value: Value = serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("{e}\n{stdout}"));
    assert_eq!((code, value["codigo"].clone()), (0, Value::from(0)));
    assert_eq!(value["parar"], Value::Null);
    assert_eq!(value["proximo"], DONE_NEXT.trim_start_matches("Próximo: "));
    assert_eq!(value["tarefas"][0]["status"], "done");
    assert_eq!(value["tarefas"][0]["resultado"], "concluída");
    assert_eq!(value["tarefas"][0]["motivo"], Value::Null);
    assert_eq!(value["criterios"], serde_json::json!([]));
}

#[test]
fn criteria_without_valid_proof_are_listed_by_number() {
    let project = scene(&Scene {
        proofs: &[TESTS_PROOF, "EV-01", ""],
        kinds: "[automática]",
        ..BASE
    });
    assert_eq!(advance(&project, &[]).0, 4);
    evidence(
        &project,
        &["--rejected", "saida.txt", "--motivo", "falta o total"],
    );
    let (code, stdout, stderr) = advance(&project, &[]);
    assert_eq!(code, 3, "{stdout}\n{stderr}");
    for line in [
        "Critérios sem marcar de TASK-01:",
        "- 2: EV-01 foi recusada: falta o total",
        "- 3: sem prova ligada",
        "Sem prova ligada, o agente confere e marca: vostok task mark-criteria SPEC-001 TASK-01 3",
    ] {
        assert!(stdout.contains(line), "{line}\n{stdout}");
    }
    assert_eq!(
        tail(&stdout),
        (
            "Parar: evidências: EV-01 recusada(s) pelo usuário",
            "Próximo: refazer EV-01 pelo motivo da recusa, rodar vostok task evidence SPEC-001 TASK-01 --antecipada e depois vostok task advance SPEC-001 TASK-01"
        )
    );
    assert!(!stdout.contains("a TASK-01 está in_progress"), "{stdout}");
    let text = marks(&project);
    assert_eq!(text.matches("- [x] ").count(), 1, "{text}");
    assert!(text.find("- [x] ") < text.find("- [ ] "), "{text}");
    let text = state(&project);
    assert!(text.contains("status: in_progress"), "{text}");
}

fn persist_scene(echo: &str) -> Project {
    let project = scene(&Scene { echo, ..BASE });
    set_config(&project, "persist_dir", "docs/evidencias/<SPEC>/<TASK>");
    project
}

#[test]
fn persistence_stops_for_the_agent_or_for_the_user() {
    let project = persist_scene("ok");
    let (code, stdout, stderr) = advance(&project, &[]);
    assert_eq!(code, 3, "{stdout}\n{stderr}");
    let (stop, next) = tail(&stdout);
    assert!(
        stop.starts_with("Parar: persistência: o guia README.md tem campo a preencher: linha "),
        "{stdout}"
    );
    assert_eq!(next, "Próximo: preencher os campos do guia e revisar os binários listados (vostok task persist SPEC-001 TASK-01 --reviewed <arquivo>=<agente|usuário>); depois, vostok task advance SPEC-001 TASK-01");
    assert!(!state(&project).contains("status: done"));
    let project = persist_scene("fulano@exemplo.com");
    let (code, stdout, stderr) = advance(&project, &[]);
    assert_eq!(code, 4, "{stdout}\n{stderr}");
    assert_eq!(
        tail(&stdout),
        (
            "Parar: persistência: dado sensível nas evidências de TASK-01",
            "Próximo: mostrar os achados ao usuário e, com a decisão dele, rodar vostok task persist SPEC-001 TASK-01 com --redact, --exclude ou --accept <arquivo>; depois, vostok task advance SPEC-001 TASK-01"
        )
    );
    let target = project.root().join("docs/evidencias/SPEC-001/TASK-01");
    assert!(!target.exists());
    assert!(!state(&project).contains("status: done"));
}

#[test]
fn before_done_persona_without_round_stops_for_the_agent() {
    let project = scene(&BASE);
    write_file(
        &project,
        "vostok/personas/custom/perf.md",
        "# Persona: Perf\n\nRevisa desempenho.\n",
    );
    write_file(&project, "vostok/config/reviews.yml", "diff_reviewers:\n  perf:\n    quando: [\"*.txt\"]\n    momento: before_done\n    bloqueia: true\n");
    let (code, stdout, stderr) = advance(&project, &[]);
    assert_eq!(code, 3, "{stdout}\n{stderr}");
    assert_eq!(
        tail(&stdout),
        (
            "Parar: revisão before_done: perf ainda não revisou a diff de TASK-01",
            "Próximo: vostok review brief diff SPEC-001 TASK-01 --persona perf --rodada 1 e seguir a revisão da skill finish-task; depois, vostok task advance SPEC-001 TASK-01"
        )
    );
    assert!(!state(&project).contains("status: done"));
    let round = format!("---\npersona: perf\nrodada: 1\ndiff_hash: {}\ndata: 2026-01-01T00:00:00Z\nsem_progresso: 0\n---\n\n# Revisão da diff: perf\n\nNenhum achado.\n", "0".repeat(64));
    write_file(&project, &format!("{TASK_DIR}/revisoes/perf.md"), &round);
    let (code, stdout, stderr) = advance(&project, &[]);
    assert_done(&project, code, &stdout, &stderr);
}

#[test]
fn advance_outside_the_task_aval_needs_pedido() {
    let project = scene(&BASE);
    let other = "vostok/work/tasks/SPEC-001/TASK-02";
    write_task_folder(&project, other, &state_of("TASK-02", "validating"), &BASE);
    conduct_grant(&project, "SPEC-001/TASK-02", "done");
    let before = snapshot(&project);
    let (code, stdout, stderr) = advance(&project, &[]);
    assert_eq!(code, 1, "{stdout}\n{stderr}");
    assert!(
        stderr.contains("a TASK-01 está fora do aval ativo da TASK-02 (SPEC-001)"),
        "{stderr}"
    );
    assert!(snapshot(&project) == before, "a pasta mudou");
    let (code, stdout, stderr) = advance(&project, &["--pedido", "finalize a 1"]);
    assert_done(&project, code, &stdout, &stderr);
    for gate in ["task advance", "task finish"] {
        let row = format!("| pedido | liberado | {gate}: finalize a 1 |");
        assert_eq!(rows(&project, &row), 1, "{row}");
    }
}
