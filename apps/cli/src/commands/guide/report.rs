//! Saída comum dos comandos que guiam as skills: texto ou JSON, com o que falta, a parada, o
//! próximo passo e o código de saída (SPEC-113).

use std::io::Write;

use anyhow::Result;
use serde_json::{Map, Value};

use crate::commands::cycle::outcome::{Exit, Outcome, StopKind};

#[derive(Debug, Clone)]
pub struct Report {
    fields: Map<String, Value>,
    lines: Vec<String>,
    missing: Option<Vec<String>>,
    stop: Option<(StopKind, String)>,
    next: String,
}

impl Report {
    pub fn new(next: impl Into<String>) -> Self {
        Self {
            fields: Map::new(),
            lines: Vec::new(),
            missing: None,
            stop: None,
            next: next.into(),
        }
    }

    pub fn field(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.fields.insert(key.to_string(), value.into());
        self
    }

    pub fn line(mut self, text: impl Into<String>) -> Self {
        self.lines.push(text.into());
        self
    }

    pub fn missing(mut self, items: Vec<String>) -> Self {
        self.missing = Some(items);
        self
    }

    pub fn stopped(mut self, kind: StopKind, reason: impl Into<String>) -> Self {
        self.stop = Some((kind, reason.into()));
        self
    }

    pub(crate) fn next_step(&self) -> &str {
        &self.next
    }

    fn outcome(&self) -> Outcome {
        let outcome = Outcome::new(self.next.as_str());
        match &self.stop {
            Some((kind, reason)) => outcome.stopped(*kind, reason.as_str()),
            None => outcome,
        }
    }

    pub fn text(&self) -> String {
        let mut out: String = self.lines.iter().map(|line| format!("{line}\n")).collect();
        let missing = self.missing.as_deref().unwrap_or_default();
        if !missing.is_empty() {
            out.push_str("Falta:\n");
            out.extend(missing.iter().map(|item| format!("- {item}\n")));
        }
        out + &self.outcome().text()
    }

    pub fn json(&self) -> Value {
        let mut out = self.fields.clone();
        if let Some(missing) = &self.missing {
            out.insert("falta".into(), missing.clone().into());
        }
        let reason = self.stop.as_ref().map(|(_, reason)| reason.clone());
        out.insert("parar".into(), reason.into());
        out.insert("proximo".into(), self.next.clone().into());
        out.insert("codigo".into(), self.outcome().code().into());
        Value::Object(out)
    }

    pub fn finish(&self, json: bool) -> Result<()> {
        let mut out = std::io::stdout();
        if json {
            writeln!(out, "{}", serde_json::to_string_pretty(&self.json())?)?;
        } else {
            write!(out, "{}", self.text())?;
        }
        out.flush()?;
        match self.outcome().code() {
            0 => Ok(()),
            code => Err(anyhow::Error::new(Exit(code))),
        }
    }
}

/// Um passo do `next`, na mesma forma para a spec, o plano e o projeto (SPEC-113, RF-04).
#[derive(Debug, Clone)]
pub(crate) struct Step {
    next: String,
    stop: Option<(StopKind, String)>,
    missing: Vec<String>,
    skill: Option<String>,
}

impl Step {
    /// Passo que pode rodar já, com código 0: `next` é só o comando.
    pub(crate) fn run(next: impl Into<String>) -> Self {
        Self {
            next: next.into(),
            stop: None,
            missing: Vec::new(),
            skill: None,
        }
    }

    /// Passo que espera o agente (código 3) ou o usuário (código 4).
    pub(crate) fn stop(kind: StopKind, reason: impl Into<String>, next: impl Into<String>) -> Self {
        Self {
            stop: Some((kind, reason.into())),
            ..Self::run(next)
        }
    }

    pub(crate) fn skill(mut self, name: &str) -> Self {
        self.skill = Some(name.to_string());
        self
    }

    pub(crate) fn missing(mut self, items: Vec<String>) -> Self {
        self.missing = items;
        self
    }

    pub(crate) fn into_report(self, level: &str, id: &str, status: &str) -> Report {
        let report = Report::new(self.next)
            .line(format!("{id}: {status}"))
            .field("id", id)
            .field("nivel", level)
            .field("status", status)
            .field("skill", self.skill)
            .missing(self.missing);
        match self.stop {
            Some((kind, reason)) => report.stopped(kind, reason),
            None => report,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falta_vem_antes_de_parar_e_some_quando_vazia() {
        let report = |missing: Vec<String>| {
            Report::new("corrigir a spec")
                .line("SPEC-001 (refined)")
                .missing(missing)
                .stopped(StopKind::Agent, "a spec tem problemas")
        };
        assert_eq!(
            report(vec!["RF-01 sem teste".into(), "CA-02 vazio".into()]).text(),
            "SPEC-001 (refined)\nFalta:\n- RF-01 sem teste\n- CA-02 vazio\n\
             Parar: a spec tem problemas\nPróximo: corrigir a spec\n"
        );
        assert_eq!(
            report(Vec::new()).text(),
            "SPEC-001 (refined)\nParar: a spec tem problemas\nPróximo: corrigir a spec\n"
        );
        assert_eq!(report(Vec::new()).json()["falta"], serde_json::json!([]));
    }
}
