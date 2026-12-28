//! Tipos do veredicto de uma evidência, na ordem do contrato da SPEC-110.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::{json, Value};

use super::definition::{self, Class, Oracle};
use super::hash_of;
use crate::commands::task::EvidenceEntry;

/// Pasta dos veredictos, dentro da pasta das evidências.
pub(super) const FOLDER: &str = "oraculos";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    Passou,
    Reprovou,
    Humano,
}

impl Status {
    fn name(self) -> &'static str {
        match self {
            Status::Passou => "passou",
            Status::Reprovou => "reprovou",
            Status::Humano => "humano",
        }
    }
}

/// Um texto ou teste comparado.
#[derive(Debug)]
pub(crate) struct Item {
    pub(crate) campo: &'static str,
    pub(crate) texto: String,
    pub(crate) passou: bool,
    pub(crate) linha: Option<usize>,
}

impl Item {
    fn json(&self) -> Value {
        json!({
            "campo": self.campo,
            "texto": self.texto,
            "passou": self.passou,
            "linha": self.linha,
        })
    }
}

/// Natureza da evidência e o oráculo que a decide.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ruling {
    pub(super) class: Class,
    pub(super) oracle: Oracle,
}

/// O que um oráculo concluiu, antes da identificação da evidência.
pub(super) struct Judged {
    status: Status,
    problems: Vec<String>,
    items: Vec<Item>,
}

impl Judged {
    /// Passou quando não sobra problema.
    pub(super) fn decided(items: Vec<Item>, problems: Vec<String>) -> Judged {
        let status = if problems.is_empty() {
            Status::Passou
        } else {
            Status::Reprovou
        };
        Judged {
            status,
            problems,
            items,
        }
    }

    pub(super) fn refused(problem: String) -> Judged {
        Judged::decided(Vec::new(), vec![problem])
    }

    pub(super) fn human(reason: String) -> Judged {
        Judged {
            status: Status::Humano,
            problems: vec![reason],
            items: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Verdict {
    pub(crate) evidencia: String,
    pub(crate) arquivo: String,
    pub(crate) oraculo: Oracle,
    pub(crate) resultado: Status,
    pub(crate) motivo: Option<String>,
    conteudo: Option<String>,
    pub(super) acompanhante: Option<String>,
    definicao: String,
    itens: Vec<Item>,
    cli: &'static str,
    /// Preenchida só na gravação, para duas conferências darem a mesma saída.
    data: Option<String>,
    /// Como a evidência aparece na linha `Parar:`.
    pub(crate) label: &'static str,
    pub(crate) problems: Vec<String>,
}

impl Verdict {
    pub(super) fn new(id: &str, entry: &EvidenceEntry, ruling: Ruling, judged: Judged) -> Verdict {
        let motivo = (!judged.problems.is_empty()).then(|| judged.problems.join(" "));
        Verdict {
            evidencia: id.to_string(),
            arquivo: entry.name.clone(),
            oraculo: ruling.oracle,
            resultado: judged.status,
            motivo,
            conteudo: None,
            acompanhante: None,
            definicao: definition::hash(entry),
            itens: judged.items,
            cli: env!("CARGO_PKG_VERSION"),
            data: None,
            label: ruling.class.label(),
            problems: judged.problems,
        }
    }

    pub(super) fn with_hashes(
        mut self,
        content: Option<&[u8]>,
        companion: Option<&[u8]>,
    ) -> Verdict {
        self.conteudo = hash_of(content);
        self.acompanhante = hash_of(companion);
        self
    }

    pub(super) fn definition(&self) -> &str {
        &self.definicao
    }

    /// Grava o veredicto com a data em `dir/oraculos/EV-NN.json`.
    pub(super) fn store(&mut self, dir: &Path, date: String) -> Result<()> {
        self.data = Some(date);
        let folder = dir.join(FOLDER);
        fs::create_dir_all(&folder)
            .with_context(|| format!("não foi possível criar {}", folder.display()))?;
        let path = folder.join(format!("{}.json", self.evidencia));
        let text = format!("{}\n", serde_json::to_string_pretty(&self.json())?);
        fs::write(&path, text)
            .with_context(|| format!("não foi possível gravar {}", path.display()))
    }

    /// Campos na ordem do contrato; o `label` e os problemas soltos ficam de fora.
    pub(crate) fn json(&self) -> Value {
        let items: Vec<Value> = self.itens.iter().map(Item::json).collect();
        let mut verdict = json!({
            "evidencia": self.evidencia,
            "arquivo": self.arquivo,
            "oraculo": self.oraculo.name(),
            "resultado": self.resultado.name(),
            "motivo": self.motivo,
            "conteudo": self.conteudo,
            "acompanhante": self.acompanhante,
            "definicao": self.definicao,
            "itens": items,
            "cli": self.cli,
        });
        if let Some(date) = &self.data {
            verdict["data"] = json!(date);
        }
        verdict
    }
}
