//! Versão publicada do vostok, com o sufixo das versões de teste, e a ordem entre elas.

/// Parte do sufixo: em `beta.1`, um texto e um número.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Identifier {
    Number(u64),
    Text(String),
}

/// A ordem dos campos é a da comparação: os números, a versão de teste antes da oficial e o sufixo.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReleaseVersion {
    numbers: Vec<u64>,
    stable: bool,
    suffix: Vec<Identifier>,
}

const NUMBER_COUNT: usize = 3;

impl ReleaseVersion {
    /// Lê `X.Y.Z` ou `X.Y.Z-sufixo`; `None` para qualquer outro texto.
    pub fn parse(text: &str) -> Option<Self> {
        let (core, suffix) = split_suffix(text);
        let numbers: Vec<u64> = core.split('.').map(number).collect::<Option<_>>()?;
        let complete = numbers.len() == NUMBER_COUNT && suffix != Some("");
        complete.then(|| Self::new(numbers, suffix))
    }

    /// Lê qualquer texto, com 0 no lugar da parte que não é número.
    pub fn lenient(text: &str) -> Self {
        let (core, suffix) = split_suffix(text);
        let numbers = core.split('.').map(|part| number(part).unwrap_or(0));
        Self::new(numbers.collect(), suffix)
    }

    fn new(numbers: Vec<u64>, suffix: Option<&str>) -> Self {
        Self {
            numbers,
            stable: suffix.is_none(),
            suffix: suffix.map(identifiers).unwrap_or_default(),
        }
    }
}

fn split_suffix(text: &str) -> (&str, Option<&str>) {
    match text.split_once('-') {
        Some((core, suffix)) => (core, Some(suffix)),
        None => (text, None),
    }
}

fn identifiers(suffix: &str) -> Vec<Identifier> {
    suffix
        .split('.')
        .map(|part| {
            number(part).map_or_else(|| Identifier::Text(part.to_string()), Identifier::Number)
        })
        .collect()
}

/// `parse` sozinho aceitaria o sinal de `+1`.
fn number(part: &str) -> Option<u64> {
    let digits = part.chars().all(|c| c.is_ascii_digit());
    digits.then(|| part.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::ReleaseVersion;

    fn parsed(text: &str) -> ReleaseVersion {
        ReleaseVersion::parse(text).expect("versão válida")
    }

    #[test]
    fn beta_comes_before_the_stable_version() {
        assert!(parsed("0.21.0") < parsed("1.0.0-beta.1"));
        assert!(parsed("1.0.0-beta.1") < parsed("1.0.0"));
        assert!(ReleaseVersion::lenient("1.0.0-beta.1") < ReleaseVersion::lenient("1.0.0"));
    }

    #[test]
    fn beta_numbers_are_compared_as_numbers() {
        assert!(parsed("1.0.0-beta.2") < parsed("1.0.0-beta.10"));
        assert!(parsed("1.0.0-beta.10") < parsed("1.0.0-rc.1"));
        assert!(parsed("1.0.0-beta") < parsed("1.0.0-beta.1"));
    }

    #[test]
    fn beta_with_an_incomplete_number_is_refused() {
        for text in [
            "1.0-beta.1",
            "1.0.0.0-beta.1",
            "1.0.x-beta.1",
            "1.0.0-",
            "+1.0.0",
        ] {
            assert_eq!(ReleaseVersion::parse(text), None, "{text}");
        }
    }
}
