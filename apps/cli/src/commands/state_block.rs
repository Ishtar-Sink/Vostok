//! Troca de um bloco do `estado.yml` com o `state_hash` em dia; o aval e a subtarefa gravam por aqui.

use super::task;

pub(crate) fn is_key_line(line: &str, key: &str) -> bool {
    line.strip_prefix(key)
        .is_some_and(|rest| rest == ":" || rest.starts_with(": "))
}

/// Índice logo depois das linhas recuadas que seguem a chave em `start`.
pub(crate) fn indented_end(lines: &[String], start: usize) -> usize {
    start
        + 1
        + lines[start + 1..]
            .iter()
            .take_while(|line| line.starts_with(' '))
            .count()
}

pub(crate) fn joined(lines: &[String]) -> String {
    format!("{}\n", lines.join("\n"))
}

/// Troca o bloco de `key` (inclusive `key: null`); sem ele, insere antes da chave `before` ou no fim.
pub(crate) fn replace_block(
    lines: &mut Vec<String>,
    key: &str,
    block: &[String],
    before: Option<&str>,
) {
    let range = match lines.iter().position(|line| is_key_line(line, key)) {
        Some(start) => start..indented_end(lines, start),
        None => {
            let at = before
                .and_then(|key| lines.iter().position(|line| is_key_line(line, key)))
                .unwrap_or(lines.len());
            at..at
        }
    };
    lines.splice(range, block.iter().cloned());
}

/// Estado da tarefa com o bloco gravado. O `state_hash` só é refeito quando já batia: com uma edição
/// manual pendente, ele fica como está para ela continuar aparecendo.
pub(crate) fn with_task_block(content: &str, key: &str, block: &[String]) -> String {
    let mut lines: Vec<String> = content.lines().map(String::from).collect();
    let hash_prefix = format!("{}:", task::STATE_HASH_KEY);
    let in_sync = lines
        .iter()
        .find_map(|line| line.strip_prefix(&hash_prefix))
        .is_some_and(|hash| hash.trim() == task::state_digest(&lines));
    replace_block(&mut lines, key, block, Some(task::STATE_HASH_KEY));
    if in_sync {
        let digest = task::state_digest(&lines);
        if let Some(line) = lines.iter_mut().find(|line| line.starts_with(&hash_prefix)) {
            *line = format!("{hash_prefix} {digest}");
        }
    }
    joined(&lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(String::from).collect()
    }

    fn synced(body: &str) -> String {
        format!("{body}state_hash: {}\n", task::state_digest(&lines(body)))
    }

    fn block() -> Vec<String> {
        lines("notes:\n  - id: A")
    }

    #[test]
    fn block_goes_before_the_hash_and_the_hash_is_redone() {
        let updated = with_task_block(
            &synced("id: TASK-01\nstatus: done\nwave: 1\n"),
            "notes",
            &block(),
        );
        assert_eq!(
            updated,
            synced("id: TASK-01\nstatus: done\nwave: 1\nnotes:\n  - id: A\n")
        );
    }

    #[test]
    fn block_is_replaced_in_place() {
        let before = synced("id: TASK-01\nnotes:\n  - id: B\n  - id: C\nwave: 1\n");
        assert_eq!(
            with_task_block(&before, "notes", &block()),
            synced("id: TASK-01\nnotes:\n  - id: A\nwave: 1\n")
        );
    }

    #[test]
    fn pending_manual_edit_keeps_the_old_hash() {
        assert_eq!(
            with_task_block("id: TASK-01\nstate_hash: 0000\n", "notes", &block()),
            "id: TASK-01\nnotes:\n  - id: A\nstate_hash: 0000\n"
        );
    }
}
