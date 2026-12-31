//! O nível história entre a spec e a tarefa: completado na leitura do `hierarchy.yml` que ainda não o
//! traz e escrito em texto para o `vostok update` (SPEC-115, RF-01 e RF-02).

use crate::commands::project::{Hierarchy, Level};

const KIND: &str = "story";
const PREFIX: &str = "STO";
const DIR: &str = "tasks";
const SCOPE: &str = "parent";
const NEXT_KIND: &str = "task";

pub(crate) fn complete(mut hierarchy: Hierarchy) -> Hierarchy {
    let position = |kind: &str| {
        let mut levels = hierarchy.levels.iter();
        levels.position(|level| level.kind == kind)
    };
    if position(KIND).is_some() {
        return hierarchy;
    }
    let Some(index) = position(NEXT_KIND) else {
        return hierarchy;
    };
    let story = Level {
        kind: KIND.into(),
        prefix: PREFIX.into(),
        dir: DIR.into(),
        scope: SCOPE.into(),
    };
    hierarchy.levels.insert(index, story);
    hierarchy
}

/// O nível como item da lista `levels` do `hierarchy.yml`.
pub(crate) fn block() -> String {
    format!("  - kind: {KIND}\n    prefix: {PREFIX}\n    dir: {DIR}\n    scope: {SCOPE}\n")
}
