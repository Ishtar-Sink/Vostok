//! POST de conferência de uma evidência: aceitar, recusar, bloquear ou retirar a decisão (DEC-006;
//! SPEC-135, RF-09).

use super::post_guard::{trusted_request, write_guard, PostHeaders};
use super::review_body::ReviewBody;
use super::{json, json_string, not_found, safe_segment, text, Painel, Reply, Session};
use crate::commands::task::{
    review_evidence, ReviewAction, ReviewError, ReviewMark, ReviewOrigin, ReviewOutcome,
    ReviewRequest,
};

/// POST de conferência: só `/api/tarefas/<SPEC>/<TASK>/evidencias/<EV-NN>/aceitar|recusar|bloquear|retirar`,
/// com o token da sessão e `Host` e `Origin` do próprio painel; grava pela mesma função do
/// `vostok task evidence`, com a origem `painel`.
pub(super) fn review_post(
    painel: &Painel,
    session: &Session,
    url: &str,
    headers: &PostHeaders,
    body: &[u8],
) -> Reply {
    let path = url.split('?').next().unwrap_or_default();
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let (spec, task, evidence, action) = match parts.as_slice() {
        ["api", "tarefas", spec, task, "evidencias", evidence, action] => {
            let action = match *action {
                "aceitar" => ReviewAction::Accept,
                "recusar" => ReviewAction::Reject,
                "bloquear" => ReviewAction::Block,
                "retirar" => ReviewAction::Withdraw,
                _ => return text(405, "método não permitido"),
            };
            (*spec, *task, *evidence, action)
        }
        _ => return text(405, "método não permitido"),
    };
    if !trusted_request(session, headers) {
        return text(403, "token ou origem recusados; nada foi registrado");
    }
    if !known_ids(spec, task, evidence) {
        return not_found();
    }
    let review = match ReviewBody::parse(body) {
        Ok(review) => review,
        Err(message) => return text(400, &message),
    };
    let request = ReviewRequest {
        spec,
        task,
        evidence,
        action,
        text: &review.text,
        marks: review.marks.as_ref(),
        origin: ReviewOrigin::Painel,
        expected_hash: review.sha256.as_deref(),
    };
    let result = {
        let _guard = write_guard();
        review_evidence(&painel.root, &request)
    };
    match result {
        Ok(outcome) => json(review_json(&outcome)),
        Err(ReviewError::MissingText(_)) => text(400, "informe o texto; nada foi registrado"),
        Err(error @ ReviewError::InvalidMarks(_)) => text(400, &error.to_string()),
        Err(error @ (ReviewError::TaskNotFound(_) | ReviewError::UnknownEvidence(_))) => {
            text(404, &error.to_string())
        }
        Err(
            error @ (ReviewError::NotReviewable(_)
            | ReviewError::Changed(_)
            | ReviewError::Closed(_)
            | ReviewError::NothingToWithdraw(_)),
        ) => text(409, &error.to_string()),
        Err(error @ ReviewError::Other(_)) => text(500, &error.to_string()),
    }
}

/// Os três IDs da rota têm a forma esperada; o que não existe é recusado por quem lê a tarefa.
pub(super) fn known_ids(spec: &str, task: &str, evidence: &str) -> bool {
    let evidence_id = evidence
        .strip_prefix("EV-")
        .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()));
    safe_segment(spec).is_ok() && safe_segment(task).is_ok() && evidence_id
}

fn review_json(outcome: &ReviewOutcome) -> String {
    let record = &outcome.record;
    let status = match record.mark {
        ReviewMark::Accepted => "conferida",
        ReviewMark::Rejected => "recusada",
        ReviewMark::Blocked => "bloqueada",
        ReviewMark::Withdrawn | ReviewMark::Removed => "a conferir",
    };
    format!(
        "{{\"id\":{},\"name\":{},\"status\":{},\"reason\":{},\"reviewed_at\":{},\"origin\":{},\"task_status\":{},\"sha256\":{}}}",
        json_string(&record.id),
        json_string(&record.name),
        json_string(status),
        json_string(&record.text),
        json_string(&record.date),
        json_string(&record.origin),
        json_string(&outcome.task_status),
        json_string(&record.hash),
    )
}
