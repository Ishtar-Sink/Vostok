//! As skills terminam com a versão do que mostram e aprovam com a versão mostrada (SPEC-107).

use vostok::embedded;

const SHOWING: [(&str, &str); 10] = [
    ("refine-spec", "vostok spec mark-refined"),
    ("adjust-spec", "vostok spec adjust record"),
    ("plan-tasks", "vostok plan validate"),
    ("adjust-plan", "vostok plan adjust record"),
    ("decompose-project", "vostok project mark-proposed"),
    ("adjust-project", "vostok project adjust record"),
    ("init-harness", "vostok rules preview"),
    ("customize-documents", "vostok documents brand --preview"),
    ("cancel-spec", "vostok spec cancel <SPEC_ID> --rollback"),
    (
        "cancel-task",
        "vostok task cancel <SPEC_ID> <TASK_ID...> --rollback",
    ),
];

const APPROVING: [(&str, &str); 7] = [
    ("approve-spec", "vostok spec approve approve"),
    ("approve-plan", "vostok plan approve create-tasks"),
    ("approve-project", "vostok project approve"),
    ("init-harness", "vostok rules write"),
    ("customize-documents", "vostok documents brand --primary"),
    (
        "cancel-spec",
        "vostok spec cancel <SPEC_ID> --rollback --confirm",
    ),
    (
        "cancel-task",
        "vostok task cancel <SPEC_ID> <TASK_ID...> --rollback --confirm",
    ),
];

fn skill(name: &str) -> String {
    let path = format!("skills/default/{name}/SKILL.md");
    String::from_utf8(embedded::file(&path).unwrap().to_vec()).unwrap()
}

fn bash_lines(content: &str) -> Vec<&str> {
    let mut inside = false;
    let mut lines = Vec::new();
    for line in content.lines() {
        if line.trim_start().starts_with("```") {
            inside = line.trim() == "```bash";
        } else if inside {
            lines.push(line.trim());
        }
    }
    lines
}

#[test]
fn showing_skills_end_the_answer_with_the_version() {
    for (name, command) in SHOWING {
        let content = skill(name);
        assert!(
            content.contains("Termine a resposta com a linha `Versão: <hash>`"),
            "{name}: não manda terminar a resposta com a versão"
        );
        assert!(content.contains(command), "{name}: falta `{command}`");
    }
}

#[test]
fn approving_skills_pass_the_shown_version() {
    for (name, command) in APPROVING {
        let content = skill(name);
        let calls: Vec<&str> = bash_lines(&content)
            .into_iter()
            .filter(|line| line.starts_with(command))
            .collect();
        assert!(!calls.is_empty(), "{name}: falta `{command}`");
        for call in calls {
            assert!(
                call.ends_with("--version <hash>"),
                "{name}: aprovação sem a versão: {call}"
            );
        }
        assert!(
            content.contains("última versão mostrada ao usuário"),
            "{name}: não diz qual versão passar"
        );
    }
}

#[test]
fn approving_skills_show_again_without_the_shown_version() {
    for (name, _) in APPROVING {
        let content = skill(name);
        assert!(
            content.contains("Sem a versão mostrada na conversa"),
            "{name}: não diz o que fazer sem a versão"
        );
        assert!(
            content.contains("a versão <hash> não é a atual"),
            "{name}: não trata a versão diferente"
        );
    }
}
