//! Estado de cada pergunta (pendente, respondida, bloqueada, não se aplica ou rever), calculado
//! da dependência e das respostas gravadas.

use super::store::Question;

const OTHER: &str = "outro";
const OTHER_LABEL: &str = "Outro";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Pending,
    Answered,
    Blocked,
    NotApplicable,
    Review,
}

impl State {
    pub fn key(self) -> &'static str {
        match self {
            State::Pending => "pendente",
            State::Answered => "respondida",
            State::Blocked => "bloqueada",
            State::NotApplicable => "nao_se_aplica",
            State::Review => "rever",
        }
    }

    /// Pendente ou para rever: o que o formulário ainda pede ao usuário; é a regra de isUnresolved em questions-rules.ts.
    pub fn is_open(self) -> bool {
        matches!(self, State::Pending | State::Review)
    }
}

pub struct Status {
    pub state: State,
    pub reason: String,
}

impl Status {
    fn new(state: State, reason: String) -> Status {
        Status { state, reason }
    }
}

/// A marca da resposta vigente: a opção, ou `outro: <texto>` na resposta livre.
pub fn answer_mark(question: &Question) -> Option<String> {
    let reply = question.replies.last()?;
    if reply.opcao == OTHER {
        return Some(format!("{OTHER}: {}", reply.texto));
    }
    Some(reply.opcao.clone())
}

pub fn statuses(questions: &[Question]) -> Vec<Status> {
    (0..questions.len())
        .map(|index| status_of(questions, index, 0))
        .collect()
}

/// Os IDs das perguntas pendentes, em ordem; o primeiro é a próxima a responder.
pub fn pending_ids<'a>(questions: &'a [Question], statuses: &[Status]) -> Vec<&'a str> {
    questions
        .iter()
        .zip(statuses)
        .filter(|(_, status)| status.state == State::Pending)
        .map(|(question, _)| question.id.as_str())
        .collect()
}

/// Quantas perguntas estão em aberto (pendentes ou para rever).
pub fn open_count(statuses: &[Status]) -> usize {
    statuses
        .iter()
        .filter(|status| status.state.is_open())
        .count()
}

fn status_of(questions: &[Question], index: usize, depth: usize) -> Status {
    let question = &questions[index];
    let answered = !question.replies.is_empty();
    let Some(dependency) = &question.draft.depende else {
        return match answered {
            true => Status::new(State::Answered, String::new()),
            false => Status::new(State::Pending, String::new()),
        };
    };
    let origin_index = questions
        .iter()
        .position(|candidate| candidate.id == dependency.pergunta);
    let Some(origin_index) = origin_index.filter(|_| depth <= questions.len()) else {
        return Status::new(State::Blocked, reason_missing(&dependency.pergunta));
    };
    let origin = &questions[origin_index];
    if status_of(questions, origin_index, depth + 1).state == State::NotApplicable {
        return Status::new(State::NotApplicable, reason_origin_skipped(&origin.id));
    }
    let Some(mark) = answer_mark(origin) else {
        return Status::new(State::Blocked, reason_waiting(&origin.id));
    };
    if let Some(wanted) = &dependency.opcao {
        let current = current_option(origin);
        if &current != wanted {
            let reason = reason_other_option(&origin.id, &option_label(&current), wanted);
            return Status::new(State::NotApplicable, reason);
        }
    }
    let Some(reply) = question.replies.last() else {
        return Status::new(State::Pending, String::new());
    };
    match reply.base == mark {
        true => Status::new(State::Answered, String::new()),
        false => Status::new(
            State::Review,
            reason_changed(&origin.id, &reply.base, &mark),
        ),
    }
}

fn current_option(origin: &Question) -> String {
    origin
        .replies
        .last()
        .map(|reply| reply.opcao.clone())
        .unwrap_or_default()
}

fn option_label(option: &str) -> String {
    match option == OTHER {
        true => OTHER_LABEL.to_string(),
        false => option.to_string(),
    }
}

fn reason_missing(origin: &str) -> String {
    format!("a pergunta de origem {origin} não existe ou forma um ciclo")
}

fn reason_origin_skipped(origin: &str) -> String {
    format!("a {origin} não se aplica")
}

fn reason_waiting(origin: &str) -> String {
    format!("espera a resposta da {origin}")
}

fn reason_other_option(origin: &str, current: &str, wanted: &str) -> String {
    format!("a {origin} foi respondida com {current}, e esta pergunta só vale com {wanted}")
}

fn reason_changed(origin: &str, base: &str, mark: &str) -> String {
    format!("a {origin} mudou de {base} para {mark}")
}
