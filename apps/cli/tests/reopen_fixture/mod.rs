//! Tarefa concluída sob o aval e a recusa que a reabre, para os testes de reabertura (SPEC-134, TASK-02).

#![allow(dead_code)]

use std::fs;

use crate::common::detail_fixture::write_file;
use crate::common::painel_http::{body_text, page_token, post, start, trusted};
use crate::common::Project;
use crate::oracle_fixture::*;

pub const KINDS: &str = "[automática, print]";
pub const QUICK: &str = "QT-001";
pub const QUICK_DIR: &str = "vostok/work/tasks/QT-001";
pub const SPEC_FILE: &str = "vostok/work/specs/refined/SPEC-001-x.md";
pub const REFUSE: [&str; 8] = [
    "task",
    "evidence",
    SPEC,
    TASK,
    "--rejected",
    "EV-01",
    "--motivo",
    "cor",
];

/// A TASK-01 concluída, com as evidências aprovadas pela máquina sob o aval da spec.
pub fn finished(evidences: &str, spec_status: &str) -> Project {
    let project = under_aval(KINDS, COORDINATOR, evidences);
    ahead(&project, 0);
    set_status(&project, TASK, "done");
    set_spec(&project, spec_status);
    project
}

pub fn set_spec(project: &Project, status: &str) {
    let wanted = format!("status: {status}");
    replace_in(project, SPEC_FILE, "status: planned", &wanted);
}

pub fn read(project: &Project, path: &str) -> String {
    fs::read_to_string(project.root().join(path)).unwrap()
}

pub fn spec_text(project: &Project) -> String {
    read(project, SPEC_FILE)
}

/// Copia a TASK-01, com as evidências e as conferências, para a avulsa.
pub fn clone_to_quick(project: &Project) {
    let from = project.root().join(folder(TASK));
    for sub in ["", "evidencias/"] {
        for entry in fs::read_dir(from.join(sub)).unwrap().flatten() {
            if entry.path().is_file() {
                let name = entry.file_name().into_string().unwrap();
                let text = fs::read_to_string(entry.path()).unwrap();
                let text =
                    text.replace("id: TASK-01\nspec: SPEC-001\n", "id: QT-001\nkind: quick\n");
                write_file(project, &format!("{QUICK_DIR}/{sub}{name}"), &text);
            }
        }
    }
}

/// POST confiável de conferência no painel; devolve o status HTTP e o corpo.
pub fn send(project: &Project, task: &str, action: &str, sha256: Option<&str>) -> (i32, String) {
    let panel = start(project.root());
    let headers = trusted(panel.address, "127.0.0.1", &page_token(panel.address));
    let sha256 = sha256.map_or(String::new(), |hash| format!(",\"sha256\":\"{hash}\""));
    let body = format!("{{\"texto\":\"cor errada\"{sha256}}}");
    let route = format!("/api/tarefas/{task}/evidencias/EV-01/{action}");
    let reply = post(panel.address, &route, &headers, &body);
    let code = reply.status().split_whitespace().nth(1).unwrap();
    let text = body_text(&reply);
    println!("POST {route} {body}\n{code} {}", masked(&text));
    (code.parse().unwrap(), text)
}
