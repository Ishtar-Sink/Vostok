//! Quem pode andar agora numa spec com histórias (SPEC-115, RF-14 a RF-18, CB-14 e RN-07). Portão,
//! ondas, detalhamento, início e próximo passo perguntam aqui, para darem a mesma resposta.

use std::collections::HashSet;

use anyhow::Result;

use crate::commands::task::{status_of, task_entries, task_id_of, Tasks};
use crate::harness::Harness;

use super::state::{Board, Member, Standing, State};

/// A história da vez de uma spec. Sem histórias, deixa tudo andar.
pub(crate) struct Turn {
    board: Option<Board>,
    /// Há tarefa aberta fora de todas as histórias.
    loose: bool,
}

/// A parada de quando só falta o usuário aceitar histórias.
pub(crate) struct Acceptance {
    pub(crate) reason: String,
    pub(crate) next: String,
}

impl Turn {
    pub(crate) fn load(harness: &Harness, spec_id: &str) -> Result<Self> {
        let tasks = Tasks::new(harness.clone())?;
        let board = Board::read(&tasks, spec_id)?;
        let loose = match &board {
            Some(board) => has_loose(&tasks, board)?,
            None => false,
        };
        Ok(Self { board, loose })
    }

    pub(crate) fn has_stories(&self) -> bool {
        self.board.is_some()
    }

    /// A parada do aceite: nenhuma história anda, e nada começado ficou por terminar.
    pub(crate) fn acceptance(&self) -> Option<Acceptance> {
        let board = self.board.as_ref()?;
        let mut open = board
            .stories
            .iter()
            .flat_map(|story| &story.members)
            .filter(|member| !member.closed);
        if self.loose
            || board.current.is_some()
            || !open.all(|member| member.parked || member.waits_closing || member.held_outside)
        {
            return None;
        }
        let ready: Vec<&str> = board
            .stories
            .iter()
            .filter(|story| story.state == State::Ready)
            .map(|story| story.record.id.as_str())
            .collect();
        let first = ready.first()?;
        let spec = &board.spec_id;
        let listed: Vec<String> = ready.iter().map(|id| format!("{spec}/{id}")).collect();
        Some(Acceptance {
            reason: format!("aguardando o aceite de {}", listed.join(", ")),
            next: format!("vostok story show {spec} {first}"),
        })
    }

    /// Falso só para a tarefa parada fora da vez ou presa a outra história: o que já começou termina.
    pub(crate) fn takes(&self, task: &str) -> bool {
        self.story_of(task).is_none_or(|(board, story, member)| {
            let has_turn = board.current.as_ref() == Some(&story.record.id);
            !member.parked || (has_turn && !member.held_outside)
        })
    }

    /// Por que a história da tarefa não é a que anda agora.
    pub(crate) fn outside(&self, task: &str) -> Option<String> {
        let (board, story, _) = self.story_of(task)?;
        let id = &story.record.id;
        if !story.waits_on.is_empty() {
            let waits_on = story.waits_on.join(", ");
            return Some(format!("a história {id} espera o aceite de {waits_on}"));
        }
        let current = board.current.as_ref().filter(|current| *current != id)?;
        Some(format!(
            "a história {id} não é a da vez; a vez é da {current}"
        ))
    }

    /// A história a olhar para saber quando a tarefa anda.
    pub(crate) fn points_to(&self, task: &str) -> Option<&str> {
        let (board, story, _) = self.story_of(task)?;
        let next = story.waits_on.first().or(board.current.as_ref());
        next.map(String::as_str)
    }

    fn story_of(&self, task: &str) -> Option<(&Board, &Standing, &Member)> {
        let board = self.board.as_ref()?;
        board.stories.iter().find_map(|story| {
            let member = story.members.iter().find(|member| member.id == task)?;
            Some((board, story, member))
        })
    }
}

fn has_loose(tasks: &Tasks, board: &Board) -> Result<bool> {
    let members = board.stories.iter().flat_map(|story| &story.members);
    let inside: HashSet<&str> = members.map(|member| member.id.as_str()).collect();
    let folders = task_entries(&tasks.tasks_root.join(&board.spec_id))?;
    Ok(folders.iter().any(|folder| {
        let is_inside = inside.contains(task_id_of(folder).as_str());
        !is_inside && !tasks.status.closed(&status_of(folder))
    }))
}
