//! Testes unitários das marcas por item da conferência.

use super::*;

fn check(marks: Option<&Marks>, action: ReviewAction, origin: ReviewOrigin) -> MarkCheck<'_> {
    MarkCheck {
        marks,
        action,
        origin,
        label: "EV-01 saida.txt",
        items: MarkItems {
            before: 0,
            must: 3,
            edges: 0,
        },
        text: "motivo".to_string(),
        manual: true,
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

const ONE_OF_EACH: MarkItems = MarkItems {
    before: 1,
    must: 1,
    edges: 1,
};

fn settled(
    marks: &str,
    action: ReviewAction,
    items: MarkItems,
) -> std::result::Result<(String, String), String> {
    let marks = Marks::parse_option(marks).unwrap();
    let check = check(Some(&marks), action, ReviewOrigin::Chat);
    settle(MarkCheck { items, ..check })
}

fn assert_refused(marks: &str, items: MarkItems, message: &str) {
    let result = settled(marks, ReviewAction::Accept, items);
    assert!(
        result.as_ref().is_err_and(|error| error.contains(message)),
        "{marks}: {result:?}"
    );
}

#[test]
fn cell_orders_must_before_and_edges() {
    let marks = Marks::parse_option("B1:bloqueado, A1:falhou,2:na,1:ok").unwrap();
    assert_eq!(marks.cell(), "1:ok 2:na A1:falhou B1:bloqueado");
    assert_eq!(Marks::parse_cell(&marks.cell()), Some(marks));
}

#[test]
fn broken_item_keys_are_refused() {
    for key in ["A0", "A01", "C1", "a1", "A", "B"] {
        let error = Marks::parse_option(&format!("{key}:ok")).unwrap_err();
        assert!(
            error.starts_with(&format!("item inválido nas marcas: '{key}'")),
            "{error}"
        );
    }
    assert_eq!(
        Marks::parse_option("B1:ok,B1:na"),
        Err("item B1 repetido nas marcas; nada foi registrado".to_string())
    );
}

#[test]
fn accept_requires_must_and_edges_but_not_before() {
    assert_refused("1:ok", ONE_OF_EACH, "sem marca: B1");
    for (given, cell) in [
        ("1:ok,B1:na", "1:ok B1:na"),
        ("1:ok,A1:falhou,B1:ok", "1:ok A1:falhou B1:ok"),
    ] {
        let expected = Ok((cell.to_string(), "motivo".to_string()));
        assert_eq!(settled(given, ReviewAction::Accept, ONE_OF_EACH), expected);
    }
}

#[test]
fn accept_refuses_failed_edge_and_any_blocked() {
    assert_refused(
        "1:ok,B1:falhou",
        ONE_OF_EACH,
        "aceite com falha nos itens: B1;",
    );
    for (marks, item) in [
        ("1:ok,A1:bloqueado,B1:ok", "A1"),
        ("1:bloqueado,B1:ok", "1"),
        ("1:ok,B1:bloqueado", "B1"),
    ] {
        let message = format!("aceite com bloqueio nos itens: {item};");
        assert_refused(marks, ONE_OF_EACH, &message);
    }
}

#[test]
fn item_of_a_missing_list_is_refused() {
    let only_must = MarkItems {
        before: 0,
        must: 1,
        edges: 0,
    };
    assert_refused("1:ok,B1:ok", only_must, "não tem 'Bordas:' em lista");
    let two_edges = MarkItems {
        edges: 2,
        ..only_must
    };
    assert_refused(
        "1:ok,B3:ok",
        two_edges,
        "não tem o item B3 no 'Bordas:' (itens de B1 a B2)",
    );
}

#[test]
fn rejection_cites_failed_must_and_edges_only() {
    let result = settled(
        "1:falhou,A1:falhou,B1:falhou",
        ReviewAction::Reject,
        ONE_OF_EACH,
    );
    assert_eq!(
        result.map(|(_, text)| text),
        Ok("Itens 1, B1 falharam: motivo".to_string())
    );
}

#[test]
fn rejection_with_only_blocks_is_refused_in_a_manual_case() {
    let marks = Marks::parse_option("1:ok,B1:bloqueado").unwrap();
    let rejected = |manual| {
        let check = check(Some(&marks), ReviewAction::Reject, ReviewOrigin::Chat);
        settle(MarkCheck {
            items: ONE_OF_EACH,
            manual,
            ..check
        })
    };
    let refusal = rejected(true).unwrap_err();
    assert!(
        refusal.contains("use --blocked com as mesmas marcas"),
        "{refusal}"
    );
    let expected = ("1:ok B1:bloqueado".to_string(), "motivo".to_string());
    assert_eq!(rejected(false), Ok(expected));
}
