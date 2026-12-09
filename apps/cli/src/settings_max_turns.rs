//! Validação do mapa `models.max_turns` ao salvar nas configurações (SPEC-124, RF-06).

use crate::models::{parse_turns, MAX_TURNS, MIN_TURNS};

const KEY: &str = "models.max_turns";

/// Cada persona do mapa precisa de um inteiro de `MIN_TURNS` a `MAX_TURNS`; outras chaves passam.
pub fn check(key: &str, text: &str) -> Result<(), String> {
    if key != KEY {
        return Ok(());
    }
    for line in text
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
    {
        let Some((persona, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.split(" #").next().unwrap_or("").trim();
        let value = value.trim_matches(|c| c == '"' || c == '\'');
        if value.is_empty() || parse_turns(value).is_some() {
            continue;
        }
        return Err(format!(
            "max_turns.{}: o valor deve ser um número inteiro de {MIN_TURNS} a {MAX_TURNS}",
            persona.trim()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_keys_are_not_checked() {
        assert_eq!(check("models.overrides", "qa: abc"), Ok(()));
    }

    #[test]
    fn valid_map_passes_and_comments_are_skipped() {
        assert_eq!(check(KEY, "# qa: abc\nqa: 30\nrevisor: 500 # alto"), Ok(()));
    }

    #[test]
    fn invalid_value_names_the_persona_and_the_range() {
        for bad in ["abc", "0", "-5", "501"] {
            let error = check(KEY, &format!("revisor: 30\nqa: {bad}")).unwrap_err();
            assert_eq!(
                error, "max_turns.qa: o valor deve ser um número inteiro de 1 a 500",
                "{bad}"
            );
        }
    }
}
