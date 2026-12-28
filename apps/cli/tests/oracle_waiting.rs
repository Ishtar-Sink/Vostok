//! Toda evidência que a máquina não decide espera o usuário sob o aval, seja qual for o tipo dela
//! (SPEC-110, RF-14, RN-05, RN-06).

mod aval;
mod common;
mod oracle_fixture;

use common::detail_fixture::write_file;
use common::Project;
use oracle_fixture::*;
use Proof::*;

const PRINTS: &str = "[print]";
const LOG_SOURCE: &str = "saida.txt";
const DIFF_SOURCE: &str = "valor.txt";
const ADVANCE: [&str; 4] = ["task", "advance", SPEC, TASK];
const CRITERIA: &str = "critérios: 1 de TASK-01 sem marcar";
const FIELDS: &str = "  - Título: O resultado\n  - Prova: o resultado aparece.\n";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Proof {
    HumanLog,
    HumanFromCheck,
    HumanDiff,
    LogVideo,
    DiffVideo,
    LogImage,
    RejectedLog,
    RejectedDiff,
    RejectedTests,
    Log,
    Diff,
    Tests,
}

/// Evidência, motivo que o usuário lê sob o aval e status da antecipada, sob o aval e fora dele.
/// Motivo vazio: a máquina decidiu, e a tarefa segue até os critérios.
type Case = (Proof, &'static str, &'static str, &'static str);

#[rustfmt::skip]
const CASES: [Case; 12] = [
    (HumanLog, "EV-01, Oráculo: humano", "awaiting_review", "executed"),
    (HumanFromCheck, "EV-01, Oráculo: humano", "awaiting_review", "executed"),
    (HumanDiff, "EV-01, Oráculo: humano", "awaiting_review", "executed"),
    (LogVideo, "EV-01, vídeo", "awaiting_review", "executed"),
    (DiffVideo, "EV-01, vídeo", "awaiting_review", "executed"),
    (LogImage, "EV-01, print sem acompanhante", "awaiting_review", "executed"),
    (RejectedLog, "EV-01, recusada antes pelo usuário", "awaiting_review", "executed"),
    (RejectedDiff, "EV-01, recusada antes pelo usuário", "awaiting_review", "executed"),
    (RejectedTests, "EV-01, recusada antes pelo usuário", "awaiting_review", "executed"),
    (Log, "", "executed", "executed"),
    (Diff, "", "executed", "executed"),
    (Tests, "", "executed", "executed"),
];

/// Marca da tarefa e aval de cada cena.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Scene {
    Active,
    Stopped,
    WithoutAval,
    WithoutMark,
}

const SCENES: [(Scene, &str); 8] = [
    (Scene::Active, COORDINATOR),
    (Scene::Active, USER),
    (Scene::Stopped, COORDINATOR),
    (Scene::Stopped, USER),
    (Scene::WithoutAval, COORDINATOR),
    (Scene::WithoutAval, USER),
    (Scene::WithoutMark, COORDINATOR),
    (Scene::WithoutMark, USER),
];

fn evidence_of(proof: Proof) -> String {
    let log = "(automática): `cat saida.txt`";
    let diff = "(diff): `valor.txt`";
    let (head, tail) = match proof {
        HumanLog => (format!("`log.txt` {log}"), "Oráculo: humano"),
        HumanFromCheck => (
            "`rodada.txt` (automática, da verificação)".to_string(),
            "Oráculo: humano",
        ),
        HumanDiff => (format!("`novo.diff` {diff}"), "Oráculo: humano"),
        LogVideo => (format!("`demo.webm` {log}"), "Trecho: `soma pronta`"),
        DiffVideo => (format!("`demo.webm` {diff}"), "Trecho: `soma pronta`"),
        LogImage => (format!("`tela.png` {log}"), "Trecho: `soma pronta`"),
        RejectedLog | Log => (format!("`log.txt` {log}"), "Trecho: `soma pronta`"),
        RejectedDiff | Diff => (format!("`novo.diff` {diff}"), "Trecho: `soma pronta`"),
        RejectedTests | Tests => (format!("`log.txt` {log}"), "Testes: `soma`"),
    };
    format!("- {head}\n{FIELDS}  - {tail}\n  - Cobre: RF-01\n")
}

/// O conteúdo que a máquina aprova; cada versão tem outro texto, para a conferência não valer dela.
fn write_sources(project: &Project, version: u32) {
    let log = format!("soma pronta\ntest soma ... ok\nversão {version}\n");
    write_file(project, LOG_SOURCE, &log);
    write_file(project, DIFF_SOURCE, &format!("a\n{log}"));
}

fn scene_of(proof: Proof, scene: Scene, review: &str) -> Project {
    let project = project(PRINTS, review);
    // com o git do diff, a revisão do código pararia antes das evidências
    common::code_review::set_review(&project, "review:\n  code: false");
    aval::git_init(&project);
    write_sources(&project, 1);
    let marked = scene != Scene::WithoutMark;
    add_task(&project, TASK, marked, &evidence_of(proof));
    let verification = format!("{}/verificacao.md", folder(TASK));
    let labeled = "```bash\n# evidência: rodada.txt\ncat saida.txt";
    replace_in(&project, &verification, "```bash\ntrue", labeled);
    // a segunda versão das fontes é mudança da tarefa, e não arquivo fora de "Mudar"
    let sources =
        "`saida.txt` (editar): a saída.\n- `valor.txt` (editar): o valor.\n- `TASK-01.txt`";
    let execution = format!("{}/execucao.md", folder(TASK));
    replace_in(&project, &execution, "`TASK-01.txt`", sources);
    match scene {
        Scene::Active | Scene::WithoutMark => grant(&project),
        Scene::Stopped => grant_stopped(&project),
        Scene::WithoutAval => {}
    }
    project
}

/// Status depois da antecipada e a linha `Parar:` do avanço.
fn outcome(proof: Proof, scene: Scene, review: &str) -> (String, String) {
    let project = scene_of(proof, scene, review);
    baselined_ahead(&project);
    if [RejectedLog, RejectedDiff, RejectedTests].contains(&proof) {
        reject(&project, "EV-01");
        write_sources(&project, 2);
        ahead(&project, 0);
    }
    let status = status(&project, TASK);
    let output = project.vostok().args(ADVANCE).output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    println!("$ vostok task advance\n{}", masked(&text));
    let machine = marks(&project, TASK)
        .into_iter()
        .filter(|mark| mark.contains("oraculo"));
    assert_eq!(machine.count(), 0, "{proof:?} {scene:?}");
    (status, line_of(&text, "Parar:"))
}

#[test]
fn nothing_passes_without_a_reviewer() {
    for (proof, reason, under_aval, elsewhere) in CASES {
        for (scene, review) in SCENES {
            println!("\n## {proof:?} {scene:?} {review}");
            let covered = [Scene::Active, Scene::Stopped].contains(&scene);
            let expected = if covered { under_aval } else { elsewhere };
            let (status, stop) = outcome(proof, scene, review);
            assert_eq!(status, expected, "{proof:?} {scene:?} {review}");
            if covered && !reason.is_empty() {
                let waiting = format!("aguardando conferência do usuário: TASK-01 ({reason})");
                assert_eq!(
                    stop,
                    format!("Parar: {waiting}"),
                    "{proof:?} {scene:?} {review}"
                );
            } else {
                assert_has(&stop, CRITERIA);
            }
        }
    }
}
