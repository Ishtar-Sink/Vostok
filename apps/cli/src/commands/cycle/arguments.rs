use anyhow::Result;

pub(crate) fn usage(text: &'static str) -> anyhow::Error {
    anyhow::Error::msg(text)
}

/// IDs presentes, mesmo vazios: os scripts contam os argumentos.
pub(crate) fn given(
    spec: Option<String>,
    task: Option<String>,
    text: &'static str,
) -> Result<(String, String)> {
    spec.zip(task).ok_or_else(|| usage(text))
}

/// IDs presentes e não vazios.
pub(crate) fn filled(
    spec: Option<String>,
    task: Option<String>,
    text: &'static str,
) -> Result<(String, String)> {
    let non_empty = |value: Option<String>| value.filter(|value| !value.is_empty());
    given(non_empty(spec), non_empty(task), text)
}
