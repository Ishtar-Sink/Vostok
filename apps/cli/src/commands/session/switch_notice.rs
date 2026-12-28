//! Frase pronta para a próxima sessão, aviso de troca e aviso do teto de contexto (RF-15 a RF-19).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::{json, Value};

use super::switch_points::{self, Point};
use super::{context_size, state_dir};
use crate::commands::autonomy::context_block::active_ids;
use crate::commands::autonomy::level::Standing;
use crate::commands::autonomy::record::Target;
use crate::commands::autonomy::{scope, store};
use crate::commands::metrics::load_config;
use crate::commands::project;
use crate::commands::quick::task_ref::is_quick_id;
use crate::harness::Harness;
use crate::support::sha256_hex;

const CEILING_DIR: &str = "ceiling";
const POINTS_DIR: &str = "points";
const MARKER_NAME_LEN: usize = 16;
const THOUSAND: u64 = 1000;

/// Frase que a pessoa cola na sessão nova, citando o item com aval quando há.
pub fn resume_phrase(id: Option<&str>) -> String {
    match id {
        Some(id) => format!("Continue a condução da {id} de onde parou."),
        None => "Continue o trabalho de onde parou.".to_string(),
    }
}

/// Aviso do teto, uma vez por ultrapassagem; `None` sem medida, abaixo do teto ou já avisado.
pub fn ceiling_notice(harness: &Harness, transcript: &Path) -> Option<String> {
    let tokens = context_size::of_transcript(transcript)?;
    let ceiling = load_config(harness).alarms.coordinator_context;
    let marker = marker_path(harness, transcript);
    if tokens <= ceiling {
        if let Ok(marker) = marker {
            rearm(&marker);
        }
        return None;
    }
    if marker.as_ref().is_ok_and(|marker| marker.exists()) {
        return None;
    }
    if let Err(error) = marker.and_then(|marker| write_state(&marker, &tokens.to_string())) {
        eprintln!("Aviso: o aviso do teto não foi anotado e pode se repetir: {error:#}");
    }
    let ids = active_ids(harness);
    Some(format!(
        "Contexto em {} mil tokens, acima do teto de {} mil. Para uma sessão mais barata, abra outra e cole: \"{}\"",
        tokens / THOUSAND,
        ceiling / THOUSAND,
        resume_phrase(ids.first().map(String::as_str))
    ))
}

fn marker_path(harness: &Harness, transcript: &Path) -> Result<PathBuf> {
    let hash = sha256_hex(transcript.to_string_lossy().as_bytes());
    Ok(state_dir(harness)?
        .join(CEILING_DIR)
        .join(&hash[..MARKER_NAME_LEN]))
}

fn rearm(marker: &Path) {
    if !marker.is_file() {
        return;
    }
    if let Err(error) = fs::remove_file(marker) {
        eprintln!("Aviso: o aviso do teto não foi rearmado: {error}");
    }
}

fn write_state(path: &Path, content: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("não criou {}", dir.display()))?;
    }
    fs::write(path, content).with_context(|| format!("não gravou {}", path.display()))
}

/// Aviso de um ponto em que o trabalho pode seguir numa sessão nova.
#[derive(Debug, Clone)]
pub struct Switch {
    pub point: String,
    pub headline: String,
    pub tokens: Option<u64>,
    pub ceiling: u64,
    pub phrase: Option<String>,
}

impl Switch {
    pub fn text(&self) -> String {
        let size = match self.tokens {
            Some(tokens) => format!("{} mil tokens", tokens / THOUSAND),
            None => "tamanho não medido".to_string(),
        };
        let line = match &self.phrase {
            Some(phrase) => format!("Para continuar numa sessão nova, cole: \"{phrase}\""),
            None => "O próximo trabalho pode começar numa sessão nova.".to_string(),
        };
        format!(
            "## Troca de sessão\n{} Contexto: {size} (teto: {} mil).\n{line}",
            self.headline,
            self.ceiling / THOUSAND
        )
    }

    pub fn json(&self) -> Value {
        json!({
            "ponto": self.point,
            "contexto": self.tokens,
            "teto": self.ceiling,
            "frase": self.phrase,
        })
    }
}

fn measured(harness: &Harness, point: String, headline: String, phrase: Option<String>) -> Switch {
    Switch {
        point,
        headline,
        tokens: super::noted_transcript(harness)
            .and_then(|path| context_size::of_transcript(&path)),
        ceiling: load_config(harness).alarms.coordinator_context,
        phrase,
    }
}

fn conduct_phrase(target: &Target) -> String {
    match target {
        Target::Project(id) => format!("Continue a condução do {id} de onde parou."),
        _ => resume_phrase(Some(&target.id())),
    }
}

/// Os pontos ainda não avisados neste aval, que ficam anotados como avisados.
fn unseen<'a>(harness: &Harness, aval: &str, points: &'a [Point]) -> Vec<&'a Point> {
    let hash = sha256_hex(aval.as_bytes());
    let file = state_dir(harness).map(|dir| dir.join(POINTS_DIR).join(&hash[..MARKER_NAME_LEN]));
    let mut noted = match &file {
        Ok(file) => fs::read_to_string(file).unwrap_or_default(),
        Err(_) => String::new(),
    };
    let found: Vec<&Point> = points
        .iter()
        .filter(|point| !noted.lines().any(|line| line == point.key()))
        .collect();
    if found.is_empty() {
        return found;
    }
    for point in &found {
        noted.push_str(&format!("{}\n", point.key()));
    }
    if let Err(error) = file.and_then(|file| write_state(&file, &noted)) {
        eprintln!("Aviso: o ponto de troca não foi anotado e pode se repetir: {error:#}");
    }
    found
}

/// O ponto mais novo alcançado desde o aval e ainda não avisado.
pub fn reached(harness: &Harness, target: &Target, arrived: bool) -> Option<Switch> {
    let record = store::load(harness, target).ok()??;
    // O fim no destino também é gravado como revogação, e a última onda ainda precisa do aviso.
    if record.is_revoked() && !arrived {
        return None;
    }
    let points = switch_points::since(harness, target, &record.data);
    let aval = format!("{}|{}", target.id(), record.data);
    let point = *unseen(harness, &aval, &points).last()?;
    let phrase = match scope::effective_standing(harness, target) {
        Ok(Standing::Active) => conduct_phrase(target),
        _ => resume_phrase(None),
    };
    Some(measured(
        harness,
        point.name(),
        point.headline(),
        Some(phrase),
    ))
}

/// Aviso da spec arquivada; sem projeto, não há próximo trabalho a citar (CB-19).
pub fn print_archived(harness: &Harness, id: &str) {
    if is_quick_id(id) {
        return;
    }
    let phrase = project::parent_of(harness, id).map(|parent| {
        let target = Target::Project(parent);
        match scope::effective_standing(harness, &target) {
            Ok(Standing::Active) => conduct_phrase(&target),
            _ => resume_phrase(None),
        }
    });
    let headline = format!("{id} arquivada.");
    let switch = measured(harness, "arquivada".to_string(), headline, phrase);
    println!("\n{}", switch.text());
}
