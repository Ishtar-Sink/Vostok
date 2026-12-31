//! Decide se o resultado da prova vale, sem ler nem gravar nada (SPEC-116, RN-04 a RN-09).

use super::definition::Proof;
use super::run::Ran;
use crate::support::strip_ansi;

const NOT_RUNNABLE: [i32; 2] = [126, 127];
/// 128 mais HUP, INT, KILL e TERM, que vêm de fora. Aborto e acesso inválido são falhas do teste.
const INTERRUPTED: [i32; 4] = [129, 130, 137, 143];
/// Começo da linha em que o executor avisa que o filtro não achou testes.
const FILTER_LABELS: [&str; 2] = ["filter:", "pattern:"];
const CITED_LIMIT: usize = 5;
const EXTENSION_MAX: usize = 5;
const CAUSES: &str = "Causas prováveis: o filtro não encontra o teste; o teste não exercita o comportamento novo; o código já foi escrito";
const NOT_CONFIRMED: &str = "a falha antes do código não foi confirmada";

#[derive(Debug, PartialEq)]
pub(super) enum Verdict {
    Accepted,
    Refused(Refusal),
}

/// `fix` é o começo da linha `Próximo:`; o comando a rodar vem depois dele.
#[derive(Debug, PartialEq)]
pub(super) struct Refusal {
    pub(super) summary: String,
    pub(super) detail: Option<String>,
    pub(super) reason: &'static str,
    pub(super) fix: &'static str,
}

/// Resultado de antes do código: o teste precisa falhar por causa dele mesmo.
pub(super) fn before(proof: &Proof, ran: &Ran) -> Verdict {
    if let Some(refusal) = not_finished(ran) {
        return Verdict::Refused(refusal);
    }
    let Proof::Test {
        command,
        files,
        expected,
    } = proof
    else {
        return Verdict::Accepted;
    };
    if ran.code == 0 {
        return Verdict::Refused(Refusal {
            summary: "o teste já passa antes do código".to_string(),
            detail: Some(CAUSES.to_string()),
            reason: NOT_CONFIRMED,
            fix: "corrigir o teste ou desfazer o código e rodar",
        });
    }
    let lines = own_lines(&ran.output, command);
    let refusal = match expected {
        Some(text) => without_expected(&lines, text, ran.code),
        None => without_citation(&lines, files, ran.code),
    };
    refusal.map_or(Verdict::Accepted, Verdict::Refused)
}

/// Resultado de depois do código: a mesma prova precisa passar.
pub(super) fn after(ran: &Ran) -> Verdict {
    if ran.code == 0 {
        return Verdict::Accepted;
    }
    Verdict::Refused(not_finished(ran).unwrap_or_else(|| Refusal {
        summary: with_code("ainda falha", ran.code),
        detail: None,
        reason: "a subtarefa continua aberta",
        fix: "corrigir o código e rodar",
    }))
}

fn with_code(text: &str, code: i32) -> String {
    format!("{text} (código de saída {code})")
}

fn not_finished(ran: &Ran) -> Option<Refusal> {
    if NOT_RUNNABLE.contains(&ran.code) {
        return Some(Refusal {
            summary: with_code("o comando não existe ou não tem permissão", ran.code),
            detail: None,
            reason: "a prova não chegou a rodar",
            fix: "corrigir o ambiente ou ajustar o comando da subtarefa e rodar",
        });
    }
    INTERRUPTED.contains(&ran.code).then(|| Refusal {
        summary: with_code("a prova foi interrompida", ran.code),
        detail: None,
        reason: "a prova não terminou",
        fix: "rodar de novo",
    })
}

fn without_expected(lines: &[String], text: &str, code: i32) -> Option<Refusal> {
    if lines.iter().any(|line| line.contains(text)) {
        return None;
    }
    Some(Refusal {
        summary: with_code(&format!("a saída não traz a falha esperada `{text}`"), code),
        detail: None,
        reason: NOT_CONFIRMED,
        fix: "corrigir o teste ou ajustar 'Falha esperada:' e rodar",
    })
}

fn without_citation(lines: &[String], files: &[String], code: i32) -> Option<Refusal> {
    let cited = |file: &String| lines.iter().any(|line| cites(line, file));
    if files.iter().any(cited) {
        return None;
    }
    let mut others = cited_files(lines).join(", ");
    if others.is_empty() {
        others = "nenhum".to_string();
    }
    Some(Refusal {
        summary: with_code("a falha não cita o arquivo do teste", code),
        detail: Some(format!("Arquivos citados: {others}")),
        reason: NOT_CONFIRMED,
        fix: "corrigir o que impede o teste de rodar ou declarar 'Falha esperada:' com um ajuste e rodar",
    })
}

/// Linhas da saída sem as cores e sem as que só repetem o comando.
fn own_lines(output: &str, command: &str) -> Vec<String> {
    let command = single_spaced(command);
    strip_ansi(output)
        .lines()
        .filter(|line| !repeats(line, &command))
        .map(String::from)
        .collect()
}

fn single_spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A linha só mostra o que foi rodado: o comando, um trecho dele, o que ele chama com os mesmos
/// argumentos ou o filtro que o executor recebeu.
fn repeats(line: &str, command: &str) -> bool {
    let is_prompt = |c: char| matches!(c, '$' | '>' | '+');
    let line = line.trim_start();
    let shown = single_spaced(line.trim_start_matches(|c: char| c.is_whitespace() || is_prompt(c)));
    if !command.contains(' ') {
        return shown == command;
    }
    let same_end = shown.rsplit(' ').next() == command.rsplit(' ').next();
    let is_filter = |label: &&str| shown.to_lowercase().starts_with(*label);
    shown.contains(command)
        || (shown.contains(' ') && command.contains(&shown))
        || (line.starts_with(is_prompt) && same_end)
        || FILTER_LABELS.iter().any(is_filter)
}

/// O caminho declarado aparece inteiro na linha, ou um pedaço dela é o fim dele.
fn cites(line: &str, declared: &str) -> bool {
    let line = line.replace('\\', "/");
    let declared = declared.trim_start_matches("./");
    let whole = line
        .match_indices(declared)
        .any(|(start, _)| is_bounded(&line, start, start + declared.len()));
    whole || tokens(&line).any(|token| declared.ends_with(&format!("/{token}")))
}

fn is_bounded(line: &str, start: usize, end: usize) -> bool {
    let part_of_name = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.');
    let before = line[..start].chars().next_back();
    let mut after = line[end..].chars();
    let ends = match after.next() {
        // Ponto final de frase, e não o começo de outra extensão.
        Some('.') => !after.next().is_some_and(char::is_alphanumeric),
        Some(c) => c != '/' && !part_of_name(c),
        None => true,
    };
    ends && !before.is_some_and(part_of_name)
}

/// Pedaços da linha que podem ser um caminho.
fn tokens(line: &str) -> impl Iterator<Item = &str> {
    let separates = |c: char| c.is_whitespace() || "\"'`()[],;:=<>|".contains(c);
    line.split(separates)
        .map(|token| token.trim_start_matches("./").trim_end_matches('.'))
        .filter(|token| !token.is_empty())
}

fn cited_files(lines: &[String]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for line in lines {
        let line = line.replace('\\', "/");
        for token in tokens(&line).filter(|token| is_file_path(token)) {
            if !found.iter().any(|known| known == token) {
                found.push(token.to_string());
            }
        }
    }
    found.truncate(CITED_LIMIT);
    found
}

fn is_file_path(token: &str) -> bool {
    let extension = token
        .rsplit_once('.')
        .map_or("", |(_, extension)| extension);
    token.contains('/')
        && !token.starts_with("//")
        && (1..=EXTENSION_MAX).contains(&extension.len())
        && extension.chars().all(|c| c.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMAND: &str = "cargo test --test a tests/a.rs";

    fn proof(expected: Option<&str>) -> Proof {
        Proof::Test {
            command: COMMAND.to_string(),
            files: vec!["apps/cli/tests/a.rs".to_string()],
            expected: expected.map(String::from),
        }
    }

    fn verdict(expected: Option<&str>, code: i32, output: &str) -> Verdict {
        let output = output.to_string();
        before(&proof(expected), &Ran { code, output })
    }

    #[track_caller]
    fn refused(verdict: Verdict) -> Refusal {
        match verdict {
            Verdict::Refused(refusal) => refusal,
            Verdict::Accepted => panic!("a falha foi aceita"),
        }
    }

    #[test]
    fn cited_accepts_the_path_or_its_end() {
        for line in [
            "  --> apps/cli/tests/a.rs:3:5",
            "at /home/x/proj/apps/cli/tests/a.rs:3",
            "  --> tests/a.rs:3:5",
            "thread 'x' panicked at ./tests/a.rs:3:5:",
            "File \"tests\\a.rs\", line 3",
            "falha em (tests/a.rs).",
            "a.rs: erro",
        ] {
            assert_eq!(verdict(None, 101, line), Verdict::Accepted, "{line}");
        }
    }

    #[test]
    fn cited_ignores_look_alike_names() {
        for line in [
            "xapps/cli/tests/a.rsx",
            "apps/cli/tests/a.rs.bak",
            "xtests/a.rs",
            "tests/a.rsx",
            "outra/tests/a.rs",
            "tests/a.rs/b",
        ] {
            let refusal = refused(verdict(None, 101, line));
            assert_eq!(
                refusal.summary, "a falha não cita o arquivo do teste (código de saída 101)",
                "{line}"
            );
        }
        let long =
            "src/a.rs src/b.rs src/a.rs src/c.rs src/d.rs src/e.rs src/f.rs https://x.y/z.rs";
        assert_eq!(
            refused(verdict(None, 1, long)).detail.as_deref(),
            Some("Arquivos citados: src/a.rs, src/b.rs, src/c.rs, src/d.rs, src/e.rs")
        );
        assert_eq!(
            refused(verdict(None, 1, "erro sem caminho"))
                .detail
                .as_deref(),
            Some("Arquivos citados: nenhum")
        );
    }

    #[test]
    fn cited_ignores_colors_and_the_repeated_command() {
        let colored = "\u{1b}[31mtests/\u{1b}[1ma.rs\u{1b}[0m:3";
        assert_eq!(verdict(None, 1, colored), Verdict::Accepted);
        for line in [
            COMMAND.to_string(),
            format!("$ {COMMAND}"),
            "\u{1b}[2m+ cargo  test --test a   tests/a.rs\u{1b}[0m".to_string(),
            format!("> projeto@1.0 {COMMAND}"),
            "> a tests/a.rs".to_string(),
            "> vitest run tests/a.rs".to_string(),
            " filter:  tests/a.rs".to_string(),
            "Pattern: tests/a.rs - 0 matches".to_string(),
        ] {
            refused(verdict(None, 1, &line));
            let output = format!("{line}\ntests/a.rs:3: falhou");
            assert_eq!(verdict(None, 1, &output), Verdict::Accepted, "{line}");
        }
    }

    #[test]
    fn one_word_command_is_repeated_only_by_the_same_line() {
        let proof = Proof::Test {
            command: "./tests/a.sh".to_string(),
            files: vec!["tests/a.sh".to_string()],
            expected: None,
        };
        let verdict = |output: &str| {
            let output = output.to_string();
            before(&proof, &Ran { code: 1, output })
        };
        refused(verdict("+ ./tests/a.sh"));
        let failed = "./tests/a.sh: line 3: falhou";
        assert_eq!(verdict(failed), Verdict::Accepted);
    }

    #[test]
    fn check_proof_also_refuses_unfinished_runs() {
        let check = Proof::Check {
            command: COMMAND.to_string(),
            reason: "texto".to_string(),
        };
        for code in INTERRUPTED.into_iter().chain(NOT_RUNNABLE) {
            let ran = Ran {
                code,
                output: String::new(),
            };
            let stop = if NOT_RUNNABLE.contains(&code) {
                "a prova não chegou a rodar"
            } else {
                "a prova não terminou"
            };
            assert_eq!(refused(before(&check, &ran)).reason, stop, "{code}");
            assert_eq!(refused(after(&ran)).reason, stop, "{code}");
        }
    }

    #[test]
    fn expected_text_in_the_repeated_command_does_not_count() {
        let expected = Some("tests/a.rs");
        let refusal = refused(verdict(expected, 1, &format!("$ {COMMAND}\nerro")));
        assert_eq!(
            refusal.summary,
            "a saída não traz a falha esperada `tests/a.rs` (código de saída 1)"
        );
        let found = "erro: tests/a.rs";
        assert_eq!(verdict(expected, 1, found), Verdict::Accepted);
    }

    #[test]
    fn interrupted_codes_are_not_crashes() {
        for code in INTERRUPTED {
            let refusal = refused(verdict(None, code, "tests/a.rs"));
            assert_eq!(refusal.reason, "a prova não terminou", "{code}");
        }
        for code in NOT_RUNNABLE {
            let refusal = refused(verdict(None, code, "tests/a.rs"));
            assert_eq!(refusal.reason, "a prova não chegou a rodar", "{code}");
        }
        for code in [1, 101, 134, 139] {
            assert_eq!(
                verdict(None, code, "tests/a.rs"),
                Verdict::Accepted,
                "{code}"
            );
        }
    }
}
