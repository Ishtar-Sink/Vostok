//! SPEC-110, CT-29: os textos do harness ensinam os oráculos e não mandam o agente julgar.

fn embedded(path: &str) -> String {
    let bytes = vostok::embedded::file(path).unwrap_or_else(|| panic!("{path} fora do pacote"));
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[track_caller]
fn assert_texts(path: &str, expected: &[&str]) {
    let text = embedded(path);
    for part in expected {
        assert!(text.contains(part), "falta '{part}' em {path}");
    }
}

#[test]
fn ct29_persona_and_formats_teach_the_oracles() {
    assert_texts(
        "personas/qa-lead.md",
        &[
            "[persona/qa-lead-14]",
            "[persona/qa-lead-15]",
            "`Trecho:` deixa de ser conferido",
            "só aparece quando o resultado está certo",
            "texto da página",
        ],
    );
    assert_texts(
        "skills/default/approve-plan/references/formatos.md",
        &[
            "`Oráculo:`",
            "`Oráculo: humano`",
            "`Oráculo: estrutura`",
            ".estrutura.yml",
            "`Trecho:` deixa de ser conferido",
        ],
    );
}

#[test]
fn ct29_rule_keeps_the_agent_from_judging() {
    assert_texts(
        "rules/agent/evidence.md",
        &[
            "[agent/evidence-06]",
            "o agente nunca julga a evidência",
            "vostok task oracle check",
        ],
    );
}

#[test]
fn ct29_cycle_skills_leave_the_approval_to_the_machine() {
    let shared = [
        "o que o oráculo aprova",
        "`oraculo`",
        "vostok task oracle check",
        "--version",
        "espera o usuário",
    ];
    assert_texts("skills/default/execute-task/SKILL.md", &shared);
    assert_texts("skills/default/finish-task/SKILL.md", &shared);
    assert_texts(
        "skills/default/execute-task/SKILL.md",
        &["Tarefa reaberta pela lista para olhar depois"],
    );
}

#[test]
fn ct29_adjust_task_asks_the_words_to_loosen() {
    assert_texts(
        "skills/default/adjust-task/SKILL.md",
        &[
            "[adjust-task-19]",
            "--weaken-oracle \"<palavras do usuário>\"",
            "`Oráculo: humano`",
        ],
    );
}

#[test]
fn ct29_review_evidence_follows_the_watch_list() {
    assert_texts(
        "skills/default/review-evidence/SKILL.md",
        &[
            "## Lista para olhar depois",
            "vostok task oracle list",
            "--version <hash>",
            "mesmo com a tarefa `done`",
            "o comando que o `oracle list` imprime",
        ],
    );
}

#[test]
fn ct29_other_texts_follow_the_oracles() {
    assert_texts(
        "skills/default/finalize-spec/SKILL.md",
        &["vostok task oracle list <SPEC_ID>"],
    );
    assert_texts("skills/default/conduct/SKILL.md", &["[agent/evidence-06]"]);
    assert_texts("personas/ui-ux-designer.md", &["[persona/qa-lead-15]"]);
    assert_texts("config/autonomy.yml", &["oracle: 1"]);
}

#[test]
fn ct29_autonomous_origin_always_names_the_mark() {
    for path in vostok::embedded::files() {
        if !path.ends_with("SKILL.md") {
            continue;
        }
        for line in embedded(&path).lines() {
            assert!(
                !line.contains("--origem autonoma") || line.contains("oracle: 1"),
                "`--origem autonoma` sem `oracle: 1` em {path}: {line}"
            );
        }
    }
}

#[track_caller]
fn assert_absent(path: &str, removed: &[&str]) {
    let text = embedded(path);
    for part in removed {
        assert!(!text.contains(part), "sobrou '{part}' em {path}");
    }
}

fn markdown() -> impl Iterator<Item = String> {
    vostok::embedded::files()
        .into_iter()
        .filter(|path| path.ends_with(".md"))
}

#[test]
fn ct29_old_sentences_about_who_checks_are_gone() {
    for path in markdown() {
        assert_absent(
            &path,
            &[
                "conferidos pelo usuário na finalização",
                "O print é conferido pelo usuário",
                "de qualquer tipo, é sempre do usuário",
            ],
        );
    }
}

#[test]
fn ct29_coordinator_review_belongs_to_the_unmarked_task() {
    for (path, rule) in [
        ("skills/default/execute-task/SKILL.md", "[execute-task-13]:"),
        ("skills/default/finish-task/SKILL.md", "[finish-task-09]:"),
    ] {
        let text = embedded(path);
        let line = text.lines().find(|line| line.starts_with(rule)).unwrap();
        let unmarked = line.find("Na tarefa sem a marca").unwrap();
        let review = line.find("Com `coordenador`, ele confere e registra");
        assert!(
            review.is_some_and(|at| at > unmarked),
            "conferência do coordenador fora da tarefa sem a marca em {rule}"
        );
    }
}

#[test]
fn ct29_machine_recording_always_names_the_condition() {
    let records = [
        "grava o que o oráculo aprova",
        "grava o que aprova",
        "grava sozinho",
        "máquina aprova sozinha",
        "a aprovada já sai registrada",
        "a máquina, pelo",
    ];
    for path in markdown() {
        for line in embedded(&path).lines() {
            assert!(
                !records.iter().any(|claim| line.contains(claim))
                    || line.contains("`evidence_review: coordenador`"),
                "gravação da máquina sem a condição em {path}: {line}"
            );
        }
    }
    assert_texts("personas/qa-lead.md", &["máquina aprova sozinha por ele"]);
    assert_texts("rules/agent/evidence.md", &["grava o que aprova"]);
    assert_texts(
        "skills/default/execute-task/SKILL.md",
        &["a aprovada já sai registrada"],
    );
}

#[test]
fn ct29_wrong_proof_becomes_an_adjustment() {
    assert_texts(
        "rules/agent/evidence.md",
        &["vira ajuste pela skill `adjust-task`"],
    );
    for path in [
        "skills/default/execute-task/SKILL.md",
        "skills/default/finish-task/SKILL.md",
    ] {
        assert_texts(path, &["Prova escrita errada"]);
    }
}

#[test]
fn ct29_refused_task_skips_the_start() {
    let text = embedded("skills/default/execute-task/SKILL.md");
    let exception = "recusa do usuário no `conferencias.md` não passa pelo `vostok task start`";
    let rule = text.lines().find(|l| l.starts_with("[execute-task-02]:"));
    assert!(
        rule.is_some_and(|line| line.contains(exception)),
        "execute-task-02"
    );
    let step = text.split("### 5. Executar a onda").nth(1).unwrap();
    let opening = step.split("**Antes de executar").next().unwrap();
    assert!(opening.contains(exception), "início do passo 5");
}

#[test]
fn ct29_watch_list_fits_the_review_rules() {
    let path = "skills/default/review-evidence/SKILL.md";
    let text = embedded(path);
    let rule = text
        .lines()
        .find(|l| l.starts_with("[review-evidence-01]:"));
    assert!(
        rule.is_some_and(|line| line.contains("Lista para olhar depois")),
        "review-evidence-01"
    );
    assert_texts(
        path,
        &[
            "os prints que só a máquina aprovou",
            "Na tarefa `done`, a recusa",
        ],
    );
    assert_absent(path, &["ou o que só a máquina aprovou"]);
    assert_absent(
        "skills/default/finish-task/SKILL.md",
        &["de qualquer tipo exigido em `evidence_review_kinds`"],
    );
}

#[test]
fn ct29_unmarked_warning_has_a_next_step() {
    assert_texts(
        "rules/agent/evidence.md",
        &["só avisa: corrija a `Falha:` apontada antes de pedir a conferência"],
    );
}

#[test]
fn ct29_wrong_proof_has_one_way_out() {
    for path in [
        "skills/default/execute-task/SKILL.md",
        "skills/default/finish-task/SKILL.md",
    ] {
        let text = embedded(path);
        let line = text
            .lines()
            .find(|l| l.contains("Prova escrita errada"))
            .unwrap();
        for part in [
            "inclusive o comando",
            "sem o aval, **PARE** e leve o ajuste ao usuário com o template `blocker`",
            "sob o aval, siga a `adjust-task`",
            "[adjust-task-19]",
        ] {
            assert!(line.contains(part), "falta '{part}' em {path}");
        }
    }
}

#[test]
fn ct29_open_task_refused_from_the_list() {
    assert_texts(
        "skills/default/review-evidence/SKILL.md",
        &["Na tarefa ainda aberta, a recusa a deixa em `in_progress` e a spec não muda"],
    );
}
