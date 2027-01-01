//! A parada da condução quando só falta o usuário aceitar histórias (SPEC-115, RF-24).

use anyhow::Result;

use super::level::Standing;
use super::record::Target;
use super::run_gates::Context;
use super::{level_story, run_stops, scope};
use crate::commands::cycle::outcome::{Outcome, StopKind};
use crate::commands::story::turn::{Acceptance, Turn};
use crate::harness::Harness;
use crate::support::exit_failure;

/// O aceite que falta no item da condução. O erro de leitura não chega aqui: já é o motivo da parada.
pub(super) fn of(context: &Context) -> Option<Acceptance> {
    find(context.harness, context.target).ok().flatten()
}

fn find(harness: &Harness, target: &Target) -> Result<Option<Acceptance>> {
    // O aval da história termina antes do aceite, que ele não cobre.
    if let Target::Story { spec, story } = target {
        return level_story::acceptance(harness, spec, story);
    }
    let is_active = |target: &Target| -> Result<bool> {
        Ok(scope::effective_standing(harness, target)? == Standing::Active)
    };
    if !is_active(target)? {
        return Ok(None);
    }
    let spec = match target {
        Target::Task { .. } | Target::Story { .. } => return Ok(None),
        Target::Spec(id) => id.clone(),
        Target::Project(id) => {
            let child = run_stops::open_child(harness, target, id)?;
            let Some(child) = child else {
                return Ok(None);
            };
            if !is_active(&Target::Spec(child.clone()))? {
                return Ok(None);
            }
            child
        }
    };
    Ok(Turn::load(harness, &spec)?.acceptance())
}

/// Imprime a parada: a do aceite sai com 4 e o comando que mostra a história; as outras, com 1.
pub(super) fn emit(harness: &Harness, target: &Target, reason: &str) -> Result<()> {
    if let Some(accept) = find(harness, target).ok().flatten() {
        let reason = match target {
            Target::Story { .. } => accept.reason,
            _ => reason.to_string(),
        };
        return Outcome::new(accept.next)
            .stopped(StopKind::User, reason)
            .finish(false);
    }
    println!("Parar: {reason}");
    exit_failure()
}
