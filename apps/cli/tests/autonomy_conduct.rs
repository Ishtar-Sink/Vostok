//! Execução, commit e finalização sob o aval da própria spec (SPEC-082, TASK-08).

mod common;

use std::fs;

use common::Project;
use vostok::embedded;

const SKILLS: [&str; 4] = [
    "execute-task",
    "finish-task",
    "approve-commit",
    "finalize-spec",
];

fn text(path: &str) -> String {
    String::from_utf8(embedded::file(path).unwrap().to_vec()).unwrap()
}

fn skill(name: &str) -> String {
    text(&format!("skills/default/{name}/SKILL.md"))
}

fn load_skill(project: &Project, name: &str) -> String {
    let run = |part: Option<usize>| {
        let mut command = project.vostok();
        command.args(["context", "load", "--skill", name]);
        if let Some(part) = part {
            command.args(["--parte", &part.to_string()]);
        }
        String::from_utf8(command.assert().success().get_output().stdout.clone()).unwrap()
    };
    let first = run(None);
    let total = first
        .lines()
        .next()
        .and_then(|line| line.split(" (parte 1 de ").nth(1))
        .and_then(|rest| rest.trim_end_matches(')').parse::<usize>().ok())
        .unwrap_or(1);
    (2..=total).fold(first, |out, part| out + &run(Some(part)))
}

/// Saída do `context load --skill` de uma spec sob o aval.
fn aval_block(name: &str) -> String {
    let project = Project::new();
    let folder = project.harness().join("work/specs/refined");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("SPEC-001-x.md"),
        "---\nid: SPEC-001\ntitle: \"X\"\nstatus: planned\n---\n\n# X\n",
    )
    .unwrap();
    project
        .vostok()
        .args([
            "spec",
            "autonomy",
            "grant",
            "SPEC-001",
            "--ate",
            "implemented",
            "--motivo",
            "vai",
        ])
        .assert()
        .success();
    load_skill(&project, name)
}

fn boundaries() -> String {
    text("rules/agent/boundaries.md")
}

fn assert_contains(owner: &str, content: &str, snippets: &[&str]) {
    for snippet in snippets {
        assert!(content.contains(snippet), "{owner}: falta `{snippet}`");
    }
}

#[test]
fn autonomy_conduct_skills_share_the_gate_wording() {
    for name in SKILLS {
        let content = skill(name);
        let aval = content
            .find("\n## Sob o aval\n")
            .unwrap_or_else(|| panic!("{name}: sem a seção Sob o aval"));
        let checklist = content.find("\n## Checklist\n").unwrap();
        assert!(aval < checklist, "{name}: a seção vem antes do Checklist");
        let remission = format!("vostok context load --skill {name}");
        assert_contains(name, &content, &[&remission]);
        assert!(
            !content.contains("Só o código 0 libera."),
            "{name}: a cópia da seção ficou na skill"
        );
        let etapa = format!("--etapa {name} ");
        assert_contains(
            name,
            &aval_block(name),
            &[
                "Só o código 0 libera.",
                "O aval de outra spec nunca conta, nem o da spec que estava em condução.",
                &etapa,
                "a spec chegou ao `ate` ou o aval foi revogado: **PARE** e responda com o relatório das decisões",
                "sem começar nenhuma ação nela: o aval vale só para a spec que o recebeu.",
                "--fonte \"<fonte>\"",
                "A recusa do `decision log` (fonte ausente, efeito desligado, validação da etapa falhando ou limite de decisões atingido) vale como checagem falsa: não siga e pergunte.",
                "Se a saída exigir mudar a spec, **PARE** e pergunte com o template `question`: sob o aval, a spec nunca muda sem o usuário.",
                "O relatório das decisões lista cada linha de `work/decisoes/<SPEC_ID>.md`, com as checagens, a fonte, os commits feitos sob o aval e o que ficou pendente.",
            ],
        );
    }
}

#[test]
fn autonomy_conduct_boundaries_allow_commits_only_under_the_aval() {
    let content = boundaries();
    assert_contains(
        "boundaries",
        &content,
        &[
            "Sob o aval da própria spec (`vostok spec autonomy status` dessa spec com código 0), o Coordenador commita pela skill `approve-commit` só os arquivos dessa spec, sem nova pergunta, e registra a decisão.",
            "[agent/boundaries-05]:",
        ],
    );
    let rule = content
        .lines()
        .find(|line| line.starts_with("[agent/boundaries-05]:"))
        .unwrap();
    assert!(
        rule.contains("external_effects"),
        "boundaries-05 sem `external_effects`"
    );
}

#[test]
fn autonomy_conduct_external_effects_stop_outside_the_list() {
    assert_contains(
        "boundaries",
        &boundaries(),
        &[
            "fora da lista, **PARE** e pergunte com o template `question`",
            "--efeito <efeito>",
        ],
    );
    assert_contains(
        "approve-commit",
        &skill("approve-commit"),
        &[
            "push só com `push: true` em `external_effects`",
            "--efeito push",
        ],
    );
}

#[test]
fn autonomy_conduct_finalize_reports_the_decisions_with_the_source() {
    assert_contains(
        "finalize-spec",
        &skill("finalize-spec"),
        &[
            "o relatório das decisões, com a fonte de cada uma",
            "o documento técnico leva as decisões com a fonte",
        ],
    );
}

#[test]
fn autonomy_conduct_evidence_review_follows_the_config() {
    for name in ["execute-task", "finish-task"] {
        assert_contains(
            name,
            &skill(name),
            &[
                "`evidence_review`",
                "--reviewed <EV-NN> --origem autonoma",
                "aceita só sob o aval da própria spec e com `coordenador`",
                "Com `usuario`, só a evidência de tipo exigido em `evidence_review_kinds` de `config/tasks.yml` deixa a tarefa aguardando conferência; as demais não param a finalização, e o Coordenador segue com o que não depende dela.",
            ],
        );
        assert!(
            !skill(name).contains("Com `usuario`, a tarefa fica aguardando conferência"),
            "{name}: o texto antigo continua"
        );
    }
}

#[test]
fn autonomy_conduct_single_task_wave_goes_to_a_subagent() {
    assert_contains(
        "execute-task",
        &skill("execute-task"),
        &["Sob o aval, a onda de uma tarefa pode ir para um subagente"],
    );
}
