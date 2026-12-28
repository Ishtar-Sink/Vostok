//! Relatório do `vostok conduct run`, em texto ou em JSON, com o código de saída (SPEC-112, RF-10 e RF-11).

use std::io::Write;

use anyhow::Result;
use serde_json::{json, Value};

use crate::commands::cycle::advance::{Advanced, RESULT_IDLE};
use crate::commands::cycle::outcome::{Exit, Outcome, StopKind, TaskResult};
use crate::commands::session::switch_notice::Switch;

const REACHED_CODE: u8 = 0;
const FAILED_CODE: u8 = 1;

/// Como a chamada terminou: no destino do aval, com recusa ou erro, ou à espera de alguém.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    Reached,
    Failed,
    Stop(StopKind),
}

impl End {
    fn code(self) -> u8 {
        match self {
            End::Reached => REACHED_CODE,
            End::Failed => FAILED_CODE,
            End::Stop(kind) => Outcome::new("").stopped(kind, "").code(),
        }
    }
}

/// As linhas `Parar:` e `Próximo:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Finish {
    pub end: End,
    pub reason: String,
    pub next: String,
}

impl Finish {
    /// Erro da chamada; quem chama corrige e repete o comando.
    pub(super) fn failed(id: &str, error: &anyhow::Error) -> Self {
        Finish {
            end: End::Failed,
            reason: format!("{error:#}"),
            next: format!("resolver o que a linha Parar diz; depois, vostok conduct run {id}"),
        }
    }
}

/// Tarefa que parou à espera do usuário; o laço a guarda e segue com o trabalho livre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Held {
    pub spec: String,
    pub id: String,
    pub reason: String,
    pub next: String,
}

/// Paradas da finalização; sem nenhuma do agente, ficam as do usuário, que podem ser zero.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Stopped {
    Agent(Finish),
    User(Vec<Held>),
}

/// Um passo executado: o item de `passos` e a linha dele no texto.
#[derive(Debug, Clone)]
pub(super) struct Passed {
    pub gate: &'static str,
    pub target: String,
    pub result: String,
    pub line: String,
}

/// O que um portão fez; `finish` vazio manda o laço seguir.
#[derive(Default)]
pub(super) struct GateRun {
    pub steps: Vec<Passed>,
    pub tasks: Vec<TaskResult>,
    pub notices: Vec<String>,
    /// Tarefas à espera do usuário, que não encerram a chamada.
    pub held: Vec<Held>,
    pub finish: Option<Finish>,
}

impl GateRun {
    pub(super) fn ended(finish: Finish) -> Self {
        GateRun {
            finish: Some(finish),
            ..GateRun::default()
        }
    }
}

pub(super) struct Report {
    pub steps: Vec<Passed>,
    pub tasks: Vec<TaskResult>,
    pub notices: Vec<String>,
    pub finish: Finish,
    pub switch: Option<Switch>,
}

impl Report {
    fn unique_notices(&self) -> Vec<&str> {
        let mut unique: Vec<&str> = Vec::new();
        for notice in &self.notices {
            let notice = notice.trim();
            if !notice.is_empty() && !unique.contains(&notice) {
                unique.push(notice);
            }
        }
        unique
    }

    pub(super) fn text(&self) -> String {
        let mut text = String::new();
        for step in &self.steps {
            text.push_str(&format!("{}\n", step.line));
        }
        let switch = self.switch.as_ref().map(Switch::text);
        let mut blocks = self.unique_notices();
        blocks.extend(switch.as_deref());
        if !text.is_empty() && !blocks.is_empty() {
            text.push('\n');
        }
        for block in &blocks {
            text.push_str(&format!("{block}\n\n"));
        }
        let Finish { reason, next, .. } = &self.finish;
        text.push_str(&format!("Parar: {reason}\nPróximo: {next}\n"));
        text
    }

    pub(super) fn json(&self) -> Value {
        let steps: Vec<Value> = self
            .steps
            .iter()
            .map(|step| json!({"portao": step.gate, "alvo": step.target, "resultado": step.result}))
            .collect();
        let mut value = Outcome::new(self.finish.next.clone())
            .with_tasks(self.tasks.clone())
            .json();
        value["parar"] = json!(self.finish.reason);
        value["codigo"] = json!(self.finish.end.code());
        value["passos"] = json!(steps);
        value["avisos"] = json!(self.unique_notices());
        value["troca_de_sessao"] = self.switch.as_ref().map_or(Value::Null, Switch::json);
        value
    }

    /// Imprime o relatório uma vez; o código diferente de 0 sai como `Exit`, sem a linha `Erro:`.
    pub(super) fn emit(&self, json: bool) -> Result<()> {
        let text = if json {
            format!("{}\n", serde_json::to_string_pretty(&self.json())?)
        } else {
            self.text()
        };
        let mut out = std::io::stdout();
        out.write_all(text.as_bytes())?;
        out.flush()?;
        match self.finish.end.code() {
            REACHED_CODE => Ok(()),
            code => Err(anyhow::Error::new(Exit(code))),
        }
    }
}

/// Paradas da finalização: o motivo cita todas as tarefas paradas, e o trabalho do agente vem antes.
pub(super) fn stops_of(spec: &str, advanced: &[Advanced], waiting: &[String]) -> Stopped {
    let stopped: Vec<(Held, StopKind)> = advanced
        .iter()
        .filter(|item| item.task.result != RESULT_IDLE && !waiting.contains(&item.task.id))
        .filter_map(|item| Some((held_of(spec, item), item.task.stop?)))
        .collect();
    let by_agent = stopped.iter().find(|(_, kind)| *kind == StopKind::Agent);
    let Some((first, _)) = by_agent else {
        return Stopped::User(stopped.into_iter().map(|(item, _)| item).collect());
    };
    let reasons: Vec<&str> = stopped
        .iter()
        .map(|(item, _)| item.reason.as_str())
        .collect();
    Stopped::Agent(Finish {
        end: End::Stop(StopKind::Agent),
        reason: reasons.join("; "),
        next: first.next.clone(),
    })
}

fn held_of(spec: &str, item: &Advanced) -> Held {
    let id = &item.task.id;
    let reason = item.task.reason.as_deref().unwrap_or_default();
    // Quem retoma é o conduct run, não o avanço da tarefa.
    let again = format!("; depois, vostok task advance {spec} {id}");
    Held {
        spec: spec.to_string(),
        id: id.clone(),
        reason: format!("{id}: {reason}"),
        next: item.next.replace(&again, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::cycle::advance::RESULT_DONE;

    fn item(id: &str, result: &str, stop: Option<StopKind>) -> Advanced {
        Advanced {
            task: TaskResult {
                id: id.into(),
                status: "validating".into(),
                result: result.into(),
                reason: Some(format!("motivo de {id}")),
                stop,
            },
            next: format!("passo de {id}; depois, vostok task advance SPEC-001 {id}"),
            criteria: Vec::new(),
            notice: None,
        }
    }

    fn passed(gate: &'static str, target: &str, result: &str, line: &str) -> Passed {
        Passed {
            gate,
            target: target.into(),
            result: result.into(),
            line: line.into(),
        }
    }

    fn report(notices: &[&str]) -> Report {
        Report {
            steps: vec![
                passed("approve-task", "SPEC-001", "TASK-02", "Aprovadas: TASK-02"),
                passed("finish-task", "SPEC-001 onda 1", "TASK-01", "Concluídas: x"),
            ],
            tasks: vec![TaskResult {
                id: "TASK-01".into(),
                status: "done".into(),
                result: "concluída".into(),
                reason: None,
                stop: None,
            }],
            notices: notices.iter().map(|notice| notice.to_string()).collect(),
            finish: Finish {
                end: End::Stop(StopKind::Agent),
                reason: "motivo".into(),
                next: "execute-task SPEC-001 onda 2".into(),
            },
            switch: None,
        }
    }

    #[test]
    fn text_has_steps_notices_and_the_final_lines() {
        assert_eq!(
            report(&["## Aviso\n- item\n"]).text(),
            "Aprovadas: TASK-02\nConcluídas: x\n\n## Aviso\n- item\n\nParar: motivo\nPróximo: execute-task SPEC-001 onda 2\n"
        );
    }

    #[test]
    fn switch_block_comes_before_the_final_lines() {
        let mut report = report(&[]);
        report.switch = Some(Switch {
            point: "onda-1".into(),
            headline: "Onda 1 da SPEC-001 fechada.".into(),
            tokens: Some(182_000),
            ceiling: 150_000,
            phrase: Some("frase".into()),
        });
        assert_eq!(
            report.text(),
            "Aprovadas: TASK-02\nConcluídas: x\n\n## Troca de sessão\nOnda 1 da SPEC-001 fechada. Contexto: 182 mil tokens (teto: 150 mil).\nPara continuar numa sessão nova, cole: \"frase\"\n\nParar: motivo\nPróximo: execute-task SPEC-001 onda 2\n"
        );
    }

    #[test]
    fn json_has_every_key() {
        assert_eq!(
            report(&["aviso"]).json(),
            json!({
                "parar": "motivo",
                "proximo": "execute-task SPEC-001 onda 2",
                "codigo": 3,
                "tarefas": [{"id": "TASK-01", "status": "done", "resultado": "concluída", "motivo": null}],
                "passos": [
                    {"portao": "approve-task", "alvo": "SPEC-001", "resultado": "TASK-02"},
                    {"portao": "finish-task", "alvo": "SPEC-001 onda 1", "resultado": "TASK-01"},
                ],
                "avisos": ["aviso"],
                "troca_de_sessao": null,
            })
        );
    }

    #[test]
    fn codes_follow_the_end() {
        let ends = [
            End::Reached,
            End::Failed,
            End::Stop(StopKind::Agent),
            End::Stop(StopKind::User),
        ];
        assert_eq!(ends.map(End::code), [0, 1, 3, 4]);
    }

    #[test]
    fn repeated_notices_appear_once() {
        let report = report(&["um\n", "dois", "um", ""]);
        assert_eq!(report.json()["avisos"], json!(["um", "dois"]));
        assert_eq!(report.text().matches("um\n").count(), 1);
    }

    #[test]
    fn agent_stop_wins_over_user_stop() {
        let items = [
            item("TASK-01", "parou", Some(StopKind::User)),
            item("TASK-02", "parou", Some(StopKind::Agent)),
        ];
        let Stopped::Agent(finish) = stops_of("SPEC-001", &items, &[]) else {
            panic!("a parada é do agente");
        };
        assert_eq!(finish.end, End::Stop(StopKind::Agent));
        assert_eq!(
            finish.reason,
            "TASK-01: motivo de TASK-01; TASK-02: motivo de TASK-02"
        );
        assert_eq!(finish.next, "passo de TASK-02");

        let held = Held {
            spec: "SPEC-001".into(),
            id: "TASK-01".into(),
            reason: "TASK-01: motivo de TASK-01".into(),
            next: "passo de TASK-01".into(),
        };
        let user = stops_of("SPEC-001", &items[..1], &[]);
        assert_eq!(user, Stopped::User(vec![held]));
    }

    #[test]
    fn idle_and_waiting_tasks_are_ignored() {
        let items = [
            item("TASK-01", RESULT_IDLE, Some(StopKind::User)),
            item("TASK-02", "parou", Some(StopKind::Agent)),
            item("TASK-03", "fora", None),
            item("TASK-04", RESULT_DONE, None),
        ];
        let ignored = stops_of("SPEC-001", &items, &["TASK-02".into()]);
        assert_eq!(ignored, Stopped::User(Vec::new()));
        let Stopped::Agent(finish) = stops_of("SPEC-001", &items, &[]) else {
            panic!("a parada é do agente");
        };
        assert_eq!(finish.reason, "TASK-02: motivo de TASK-02");
    }
}
