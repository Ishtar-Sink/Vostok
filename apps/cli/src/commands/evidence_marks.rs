//! Marcas por item do Deve: na conferência: leitura do --marcas, do corpo do painel e da célula do conferencias.md, e a regra do aceite e da recusa (SPEC-105, RF-37, RF-38, RF-39).

use anyhow::{bail, Result};

use super::oracle::standing::APPROVED_TEXT;
use super::task::{ReviewAction, ReviewOrigin};

const NOTHING: &str = "; nada foi registrado";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    Ok,
    Failed,
    NotApplicable,
}

impl Mark {
    fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Failed => "falhou",
            Self::NotApplicable => "na",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [Self::Ok, Self::Failed, Self::NotApplicable]
            .into_iter()
            .find(|mark| mark.as_str() == text)
    }
}

/// Marca de cada item do `Deve:`, sempre em ordem de item e sem item repetido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Marks(Vec<(usize, Mark)>);

/// Número de item escrito de um jeito só: dígitos, sem sinal nem zero à esquerda.
fn item_number(text: &str) -> Option<usize> {
    let canonical = !text.starts_with('0') && text.bytes().all(|byte| byte.is_ascii_digit());
    canonical.then(|| text.parse().ok()).flatten()
}

fn collect(pairs: &[(&str, &str)]) -> std::result::Result<Marks, String> {
    let mut marks: Vec<(usize, Mark)> = Vec::new();
    for (item, mark) in pairs {
        let Some(number) = item_number(item) else {
            return Err(format!(
                "item inválido nas marcas: '{item}' (use o número do item do 'Deve:', a partir de 1){NOTHING}"
            ));
        };
        let Some(mark) = Mark::parse(mark) else {
            return Err(format!(
                "marca inválida no item {number}: '{mark}' (use ok, falhou ou na){NOTHING}"
            ));
        };
        if marks.iter().any(|(seen, _)| *seen == number) {
            return Err(format!("item {number} repetido nas marcas{NOTHING}"));
        }
        marks.push((number, mark));
    }
    marks.sort_by_key(|(item, _)| *item);
    Ok(Marks(marks))
}

fn listed(items: &[usize]) -> String {
    let items: Vec<String> = items.iter().map(usize::to_string).collect();
    items.join(", ")
}

impl Marks {
    /// Texto do `--marcas`: `1:ok,2:falhou,3:na`, com espaços livres em volta de `,` e `:`.
    pub(crate) fn parse_option(text: &str) -> std::result::Result<Self, String> {
        let mut pairs = Vec::new();
        for pair in text.split(',').map(str::trim) {
            let Some((item, mark)) = pair.split_once(':') else {
                return Err(format!(
                    "marcas fora do formato: '{pair}' (use item:marca separados por vírgula, como \"1:ok,2:falhou,3:na\"){NOTHING}"
                ));
            };
            pairs.push((item.trim(), mark.trim()));
        }
        collect(&pairs)
    }

    /// Célula "Marcas" do `conferencias.md`; `None` para a célula malformada.
    pub(crate) fn parse_cell(text: &str) -> Option<Self> {
        let pairs: Option<Vec<(&str, &str)>> = text
            .split_whitespace()
            .map(|pair| pair.split_once(':'))
            .collect();
        collect(&pairs?).ok()
    }

    /// Objeto `marcas` do corpo do painel; o objeto vazio vale nenhuma marca.
    #[cfg(feature = "painel")]
    pub(crate) fn from_json(
        value: &serde_json::Value,
    ) -> std::result::Result<Option<Self>, String> {
        let Some(object) = value.as_object() else {
            return Err(format!(
                "'marcas' fora do formato (use {{\"1\": \"ok\", \"2\": \"falhou\"}}){NOTHING}"
            ));
        };
        if object.is_empty() {
            return Ok(None);
        }
        let texts: Vec<(&str, String)> = object
            .iter()
            .map(|(item, mark)| {
                let text = mark.as_str().map(str::to_string);
                (item.as_str(), text.unwrap_or_else(|| mark.to_string()))
            })
            .collect();
        let pairs: Vec<(&str, &str)> = texts
            .iter()
            .map(|(item, mark)| (*item, mark.as_str()))
            .collect();
        collect(&pairs).map(Some)
    }

    pub(crate) fn cell(&self) -> String {
        let pairs: Vec<String> = self
            .0
            .iter()
            .map(|(item, mark)| format!("{item}:{}", mark.as_str()))
            .collect();
        pairs.join(" ")
    }

    fn with(&self, mark: Mark) -> Vec<usize> {
        self.0
            .iter()
            .filter(|(_, given)| *given == mark)
            .map(|(item, _)| *item)
            .collect()
    }
}

/// Marcas do `--marcas`, que vale só para uma evidência, em `--reviewed` ou em `--rejected`.
pub(crate) fn given_marks(
    option: Option<&str>,
    reviewed: &[String],
    rejected: Option<&str>,
) -> Result<Option<Marks>> {
    let Some(text) = option else {
        return Ok(None);
    };
    if reviewed.is_empty() && rejected.is_none() {
        bail!("--marcas vale só com --reviewed ou --rejected{NOTHING}");
    }
    if reviewed.len() > 1 {
        bail!("--marcas vale para uma evidência por vez; confira cada uma num comando{NOTHING}");
    }
    Marks::parse_option(text)
        .map(Some)
        .map_err(anyhow::Error::msg)
}

/// O que a regra das marcas precisa saber de uma conferência.
pub(crate) struct MarkCheck<'a> {
    pub marks: Option<&'a Marks>,
    pub action: ReviewAction,
    pub origin: ReviewOrigin,
    /// `<EV-NN> <arquivo>`, citado nas recusas.
    pub label: &'a str,
    /// Quantidade de itens do `Deve:` da evidência.
    pub must: usize,
    pub text: String,
}

fn missing_marks(label: &str, items: &[usize]) -> String {
    format!(
        "{label}: o aceite exige a marca de cada item do 'Deve:'; sem marca: {}; use --marcas \"1:ok,2:na\"{NOTHING}",
        listed(items)
    )
}

/// Recusa marcas numa evidência sem `Deve:` ou de um item que ele não tem.
fn known_items(marks: &Marks, label: &str, must: usize) -> std::result::Result<(), String> {
    if must == 0 {
        return Err(format!(
            "{label} não tem 'Deve:'; confira sem marcas{NOTHING}"
        ));
    }
    match marks.0.iter().find(|(item, _)| *item > must) {
        Some((item, _)) => Err(format!(
            "{label} não tem o item {item} no 'Deve:' (itens de 1 a {must}){NOTHING}"
        )),
        None => Ok(()),
    }
}

/// O aceite pede todos os itens marcados e nenhum com falha.
fn acceptable(marks: &Marks, label: &str, must: usize) -> std::result::Result<(), String> {
    let failed = marks.with(Mark::Failed);
    if !failed.is_empty() {
        return Err(format!(
            "{label}: aceite com falha nos itens: {}; recuse com --rejected e --motivo{NOTHING}",
            listed(&failed)
        ));
    }
    let missing: Vec<usize> = (1..=must)
        .filter(|item| marks.0.iter().all(|(marked, _)| marked != item))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(missing_marks(label, &missing))
}

fn rejection_text(failed: &[usize], text: String) -> String {
    match failed {
        [] => text,
        [item] => format!("Item {item} falhou: {text}"),
        items => format!("Itens {} falharam: {text}", listed(items)),
    }
}

/// Célula "Marcas" e motivo final da conferência, ou o motivo de não gravar nada.
pub(crate) fn settle(check: MarkCheck) -> std::result::Result<(String, String), String> {
    let MarkCheck {
        marks,
        action,
        origin,
        label,
        must,
        text,
    } = check;
    // a linha da máquina não leva palavra nem marca de quem pediu
    if origin == ReviewOrigin::Oraculo {
        return match marks {
            Some(_) => Err(format!(
                "{label}: a conferência é da máquina e não aceita marcas{NOTHING}"
            )),
            None => Ok((String::new(), APPROVED_TEXT.to_string())),
        };
    }
    let Some(marks) = marks else {
        let by_person = origin != ReviewOrigin::Autonoma;
        let needs_marks = action == ReviewAction::Accept && must > 0 && by_person;
        if needs_marks {
            return Err(missing_marks(label, &(1..=must).collect::<Vec<_>>()));
        }
        return Ok((String::new(), text));
    };
    if action == ReviewAction::Withdraw {
        return Err(format!("a retirada não aceita marcas{NOTHING}"));
    }
    known_items(marks, label, must)?;
    if action == ReviewAction::Accept {
        acceptable(marks, label, must)?;
        return Ok((marks.cell(), text));
    }
    let text = rejection_text(&marks.with(Mark::Failed), text);
    Ok((marks.cell(), text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(marks: Option<&Marks>, action: ReviewAction, origin: ReviewOrigin) -> MarkCheck<'_> {
        MarkCheck {
            marks,
            action,
            origin,
            label: "EV-01 saida.txt",
            must: 3,
            text: "motivo".to_string(),
        }
    }

    #[test]
    fn option_text_is_sorted_and_round_trips_through_the_cell() {
        let marks = Marks::parse_option("3:na, 1 : ok,2:falhou").unwrap();
        assert_eq!(marks.cell(), "1:ok 2:falhou 3:na");
        assert_eq!(Marks::parse_cell(&marks.cell()), Some(marks));
    }

    #[test]
    fn empty_cell_has_no_marks() {
        assert_eq!(Marks::parse_cell(""), Some(Marks(Vec::new())));
    }

    #[test]
    fn broken_cells_are_refused() {
        for cell in ["1:talvez", "1", "01:ok", "1:ok 1:na"] {
            assert_eq!(Marks::parse_cell(cell), None, "{cell}");
        }
    }

    #[test]
    fn withdraw_with_marks_is_refused() {
        let marks = Marks::parse_option("1:ok").unwrap();
        let settled = settle(check(
            Some(&marks),
            ReviewAction::Withdraw,
            ReviewOrigin::Painel,
        ));
        assert_eq!(
            settled,
            Err("a retirada não aceita marcas; nada foi registrado".to_string())
        );
    }

    #[test]
    fn autonomous_accept_goes_without_marks() {
        let settled = settle(check(None, ReviewAction::Accept, ReviewOrigin::Autonoma));
        assert_eq!(settled, Ok((String::new(), "motivo".to_string())));
        let from_chat = settle(check(None, ReviewAction::Accept, ReviewOrigin::Chat));
        assert!(
            from_chat
                .as_ref()
                .is_err_and(|error| error.contains("sem marca: 1, 2, 3")),
            "{from_chat:?}"
        );
    }

    #[test]
    fn machine_accept_has_its_own_text_and_no_marks() {
        let plain = settle(check(None, ReviewAction::Accept, ReviewOrigin::Oraculo));
        assert_eq!(
            plain,
            Ok((String::new(), "aprovada pela máquina".to_string()))
        );
        let marks = Marks::parse_option("1:ok,2:ok,3:ok").unwrap();
        let marked = settle(check(
            Some(&marks),
            ReviewAction::Accept,
            ReviewOrigin::Oraculo,
        ));
        let expected =
            "EV-01 saida.txt: a conferência é da máquina e não aceita marcas; nada foi registrado";
        assert_eq!(marked, Err(expected.to_string()));
    }

    #[cfg(feature = "painel")]
    #[test]
    fn empty_json_object_means_no_marks() {
        assert_eq!(Marks::from_json(&serde_json::json!({})), Ok(None));
        let given = Marks::from_json(&serde_json::json!({"2": "na", "1": "ok"}));
        assert_eq!(
            given.map(|marks| marks.map(|m| m.cell())),
            Ok(Some("1:ok 2:na".to_string()))
        );
    }
}
