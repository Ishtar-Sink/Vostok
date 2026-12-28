//! Tipos do veredicto de uma evidência, na ordem do contrato da SPEC-110.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::{json, Value};

use super::definition::{self, Class, Oracle, ORACLE_FIELD};
use super::{hash_of, read_optional};
use crate::commands::task::EvidenceEntry;
#[cfg(feature = "painel")]
use crate::commands::task::Tasks;

/// Pasta dos veredictos, dentro da pasta das evidências.
pub(super) const FOLDER: &str = "oraculos";
/// Campos do veredicto que mudam quando a evidência ou o que ela promete muda.
#[cfg(feature = "painel")]
const COMPARED: [&str; 4] = ["arquivo", "conteudo", "acompanhante", "definicao"];
const NO_COMPANION: &str = "print sem acompanhante";
const DECLARED_HUMAN: &str = "Oráculo: humano";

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

/// O que o `EV-NN.json` diz da última geração.
pub(super) struct Stored {
    arquivo: String,
    resultado: String,
    definicao: String,
    acompanhante: Option<String>,
}

impl Stored {
    /// Arquivo ausente ou ilegível não sustenta aprovação nenhuma.
    pub(super) fn read(dir: &Path, id: &str) -> Result<Option<Stored>> {
        let path = dir.join(FOLDER).join(format!("{id}.json"));
        let Some(bytes) = read_optional(&path)? else {
            return Ok(None);
        };
        let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
            return Ok(None);
        };
        let field = |name: &str| value[name].as_str().map(str::to_string);
        Ok(Some(Stored {
            arquivo: field("arquivo").unwrap_or_default(),
            resultado: field("resultado").unwrap_or_default(),
            definicao: field("definicao").unwrap_or_default(),
            acompanhante: field("acompanhante"),
        }))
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

    /// Por que a máquina não decide a evidência com resultado `humano`.
    pub(super) fn human_reason(&self, entry: &EvidenceEntry) -> &'static str {
        if [Class::Video.label(), Class::Manual.label()].contains(&self.label) {
            self.label
        } else if entry.fields.contains_key(ORACLE_FIELD) {
            DECLARED_HUMAN
        } else {
            NO_COMPANION
        }
    }

    /// A aprovação gravada foi dada a esta mesma definição e a este mesmo acompanhante. O
    /// `conteudo` fica de fora porque muda com a data no cabeçalho do log.
    pub(super) fn still_holds(&self, stored: &Stored) -> bool {
        self.resultado == Status::Passou
            && stored.resultado == Status::Passou.name()
            && stored.arquivo == self.arquivo
            && stored.definicao == self.definicao
            && stored.acompanhante == self.acompanhante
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

/// O veredicto gravado, para o painel: `None` se ele falta, está ilegível ou a evidência mudou depois.
#[cfg(feature = "painel")]
pub(crate) fn shown(tasks: &Tasks, dir: &Path, id: &str, entry: &EvidenceEntry) -> Option<Value> {
    let bytes = read_optional(&dir.join(FOLDER).join(format!("{id}.json"))).ok()??;
    let stored: Value = serde_json::from_slice(&bytes).ok()?;
    let current = super::verdict_of(tasks, dir, id, entry).ok()?.json();
    if COMPARED.iter().any(|key| stored[*key] != current[*key]) {
        return None;
    }
    Some(json!({
        "resultado": stored["resultado"],
        "oraculo": stored["oraculo"],
        "itens": stored["itens"],
    }))
}
