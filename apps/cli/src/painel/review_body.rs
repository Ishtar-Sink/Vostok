//! Corpo do POST de conferência de uma evidência: texto, sha256 e marcas (SPEC-105, RF-39).

use crate::commands::evidence_marks::Marks;

const INVALID: &str = "corpo inválido; envie {\"texto\": \"...\"}; nada foi registrado";

/// Campos do corpo JSON; corpo vazio vale `{}`.
#[derive(Debug, Default)]
pub(super) struct ReviewBody {
    pub text: String,
    pub sha256: Option<String>,
    pub marks: Option<Marks>,
}

impl ReviewBody {
    /// Erro com a mensagem da resposta 400: corpo fora de objeto ou campo fora do formato.
    pub(super) fn parse(body: &[u8]) -> Result<Self, String> {
        if body.iter().all(u8::is_ascii_whitespace) {
            return Ok(Self::default());
        }
        let value: serde_json::Value =
            serde_json::from_slice(body).map_err(|_| INVALID.to_string())?;
        let object = value.as_object().ok_or(INVALID)?;
        let field = |name: &str| match object.get(name) {
            None => Ok(None),
            Some(serde_json::Value::String(value)) => Ok(Some(value.clone())),
            Some(_) => Err(INVALID.to_string()),
        };
        Ok(Self {
            text: field("texto")?.unwrap_or_default(),
            sha256: field("sha256")?,
            marks: object
                .get("marcas")
                .map(Marks::from_json)
                .transpose()?
                .flatten(),
        })
    }
}
