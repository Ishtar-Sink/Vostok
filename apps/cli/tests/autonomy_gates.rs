//! Os portões de spec e plano sob o aval da própria spec (SPEC-082, TASK-07).

use vostok::embedded;

const GATES: [&str; 5] = [
    "refine-spec",
    "approve-spec",
    "plan-tasks",
    "approve-plan",
    "approve-task",
];

fn skill(name: &str) -> String {
    let path = format!("skills/default/{name}/SKILL.md");
    String::from_utf8(embedded::file(&path).unwrap().to_vec()).unwrap()
}

fn each_gate(check: impl Fn(&str, &str)) {
    for name in GATES {
        check(name, &skill(name));
    }
}

#[test]
fn autonomy_gate_skills_check_the_status_of_their_own_spec() {
    each_gate(|name, content| {
        let aval = content
            .find("\n## Sob o aval\n")
            .unwrap_or_else(|| panic!("{name}: sem a seção Sob o aval"));
        let checklist = content.find("\n## Checklist\n").unwrap();
        assert!(aval < checklist, "{name}: a seção vem antes do Checklist");
        for snippet in [
            "vostok spec autonomy status <SPEC_ID>",
            "Só o código 0 libera.",
            "O aval de outra spec nunca conta, nem o da spec que estava em condução.",
        ] {
            assert!(content.contains(snippet), "{name}: falta `{snippet}`");
        }
    });
}

#[test]
fn autonomy_gate_skills_log_the_decision_or_ask() {
    each_gate(|name, content| {
        let log = format!(
            "`vostok decision log <SPEC_ID> \"<decisão>\" --checks <checagens> --etapa {name} --fonte \"<fonte>\"`"
        );
        for snippet in [
            log.as_str(),
            "A fonte é o ID da spec, da regra ou da memória que sustenta a decisão, ou a citação da mensagem do usuário (C1).",
            "acrescente `--efeito <efeito>`",
            "Com alguma falsa, pergunte como hoje, com o template `question`.",
            "A recusa do `decision log` (fonte ausente, efeito desligado, validação da etapa falhando ou limite de decisões atingido) vale como checagem falsa: não siga e pergunte.",
        ] {
            assert!(content.contains(snippet), "{name}: falta `{snippet}`");
        }
    });
}

#[test]
fn autonomy_gate_scope_finding_adjusts_only_the_tasks_or_stops() {
    each_gate(|name, content| {
        for snippet in [
            "tente cumprir o critério da spec ajustando só as tarefas (ou o plano, antes de elas existirem), nunca a spec",
            "Se a saída exigir mudar a spec, **PARE** e pergunte com o template `question`: sob o aval, a spec nunca muda sem o usuário.",
        ] {
            assert!(content.contains(snippet), "{name}: falta `{snippet}`");
        }
    });
    for name in ["refine-spec", "plan-tasks", "approve-plan"] {
        assert!(
            skill(name).contains(
                "Sob o aval, o achado que muda o escopo segue o item 6 da seção [Sob o aval](#sob-o-aval)."
            ),
            "{name}: falta a menção ao item 6"
        );
    }
}

#[test]
fn autonomy_gate_skills_stop_at_the_end_and_before_another_spec() {
    each_gate(|name, content| {
        for snippet in [
            "a spec chegou ao `ate` ou o aval foi revogado: **PARE** e responda com o relatório das decisões",
            "sem começar nenhuma ação nela: o aval vale só para a spec que o recebeu.",
        ] {
            assert!(content.contains(snippet), "{name}: falta `{snippet}`");
        }
    });
}

#[test]
fn autonomy_gate_without_the_aval_nothing_changes() {
    each_gate(|name, content| {
        assert!(
            content.contains("Sem o aval, a skill segue como nas regras acima."),
            "{name}: falta a frase do fluxo sem aval"
        );
    });
    for name in ["approve-spec", "approve-plan", "approve-task"] {
        let content = skill(name);
        for snippet in [
            "Só aprove a pedido do usuário ou sob o aval da própria spec",
            "Fora dele, nunca aprove por iniciativa própria, nem como parte de outro fluxo.",
        ] {
            assert!(content.contains(snippet), "{name}: falta `{snippet}`");
        }
    }
}
