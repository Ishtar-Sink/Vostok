use anyhow::Result;
use std::fmt;
use std::io::Write;

const AGENT_CODE: u8 = 3;
const USER_CODE: u8 = 4;

/// Quem precisa agir quando o comando para: o agente (código 3) ou o usuário (código 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopKind {
    Agent,
    User,
}

impl StopKind {
    fn code(self) -> u8 {
        match self {
            StopKind::Agent => AGENT_CODE,
            StopKind::User => USER_CODE,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TaskResult {
    pub id: String,
    pub status: String,
    pub result: String,
    pub reason: Option<String>,
    pub stop: Option<StopKind>,
}

#[derive(Debug, Clone)]
pub struct Outcome {
    next: String,
    stop: Option<(StopKind, String)>,
    tasks: Vec<TaskResult>,
}

impl Outcome {
    pub fn new(next: impl Into<String>) -> Self {
        Self {
            next: next.into(),
            stop: None,
            tasks: Vec::new(),
        }
    }

    pub fn stopped(mut self, kind: StopKind, reason: impl Into<String>) -> Self {
        self.stop = Some((kind, reason.into()));
        self
    }

    pub fn with_tasks(mut self, tasks: Vec<TaskResult>) -> Self {
        self.tasks = tasks;
        self
    }

    fn stop_kinds(&self) -> Vec<StopKind> {
        let own = self.stop.iter().map(|(kind, _)| *kind);
        let tasks = self.tasks.iter().filter_map(|task| task.stop);
        own.chain(tasks).collect()
    }

    pub fn code(&self) -> u8 {
        let kinds = self.stop_kinds();
        if kinds.contains(&StopKind::Agent) {
            return StopKind::Agent.code();
        }
        if kinds.contains(&StopKind::User) {
            return StopKind::User.code();
        }
        0
    }

    pub fn text(&self) -> String {
        let stop = self
            .stop
            .as_ref()
            .map(|(_, reason)| format!("Parar: {reason}\n"))
            .unwrap_or_default();
        format!("{stop}Próximo: {}\n", self.next)
    }

    pub fn json(&self) -> serde_json::Value {
        let tasks: Vec<serde_json::Value> = self
            .tasks
            .iter()
            .map(|task| {
                serde_json::json!({
                    "id": task.id,
                    "status": task.status,
                    "resultado": task.result,
                    "motivo": task.reason,
                })
            })
            .collect();
        serde_json::json!({
            "parar": self.stop.as_ref().map(|(_, reason)| reason),
            "proximo": self.next,
            "codigo": self.code(),
            "tarefas": tasks,
        })
    }

    pub fn finish(&self, json: bool) -> Result<()> {
        let mut out = std::io::stdout();
        if json {
            writeln!(out, "{}", serde_json::to_string_pretty(&self.json())?)?;
        } else {
            write!(out, "{}", self.text())?;
        }
        out.flush()?;
        match self.code() {
            0 => Ok(()),
            code => Err(anyhow::Error::new(Exit(code))),
        }
    }
}

/// Erro que só carrega o código de saída 3 ou 4, sem a linha `Erro:`.
#[derive(Debug)]
pub struct Exit(pub u8);

impl fmt::Display for Exit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "código de saída {}", self.0)
    }
}

impl std::error::Error for Exit {}

pub fn exit_status(error: &anyhow::Error) -> Option<u8> {
    error.downcast_ref::<Exit>().map(|exit| exit.0)
}
