//! Formatação de linha dos documentos finais: `código` e **negrito** (SPEC-129, RF-04).

/// Toma o lugar dos `*` de dentro do código enquanto o negrito é procurado; é um caractere de uso
/// privado do Unicode, que não aparece em texto escrito.
const CODE_ASTERISK: &str = "\u{E000}";

/// `código` e **negrito** de um texto já escapado. Crase sem par fica como está.
pub(crate) fn inline(text: &str) -> String {
    let parts: Vec<&str> = text.split('`').collect();
    if parts.len().is_multiple_of(2) {
        return bold(text);
    }
    let masked: String = parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            if index % 2 == 0 {
                part.to_string()
            } else {
                format!("<code>{}</code>", part.replace('*', CODE_ASTERISK))
            }
        })
        .collect();
    bold(&masked).replace(CODE_ASTERISK, "*")
}

/// `**negrito**` de um texto já escapado.
fn bold(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((start, end)) = bold_span(rest) {
        out.push_str(&rest[..start]);
        out.push_str("<strong>");
        out.push_str(&rest[start + 2..end]);
        out.push_str("</strong>");
        rest = &rest[end + 2..];
    }
    out.push_str(rest);
    out
}

/// Posição do primeiro `**texto**` sem `*` dentro: início do `**` de abertura e do de fechamento.
fn bold_span(text: &str) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    (0..bytes.len().saturating_sub(1)).find_map(|start| {
        if &bytes[start..start + 2] != b"**" {
            return None;
        }
        let close = start + 2 + bytes[start + 2..].iter().position(|b| *b == b'*')?;
        (close > start + 2 && bytes.get(close + 1) == Some(&b'*')).then_some((start, close))
    })
}
