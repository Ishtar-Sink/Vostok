//! Recusa do commit cru no hook pre-bash (SPEC-106 RF-23).

/// Palavras do comando de shell por comando simples, com os alvos de redirecionamento de saída
/// em `redirects`; aspas e `\` agrupam sem expandir variáveis.
#[derive(Default)]
pub(super) struct Simple {
    pub(super) words: Vec<String>,
    pub(super) redirects: Vec<String>,
}

fn flush(word: &mut String, started: &mut bool, mode: &mut u8, current: &mut Simple) {
    if *started {
        let text = std::mem::take(word);
        match *mode {
            1 => current.redirects.push(text),
            2 => {}
            _ => current.words.push(text),
        }
        *mode = 0;
        *started = false;
    }
}

pub(super) fn simple_commands(command: &str) -> Vec<Simple> {
    let chars: Vec<char> = command.chars().collect();
    let mut out = Vec::new();
    let mut current = Simple::default();
    let mut word = String::new();
    let mut started = false;
    // 0 = palavra comum, 1 = alvo de saída, 2 = origem de entrada (descartada)
    let mut mode: u8 = 0;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        match c {
            '\'' => {
                started = true;
                while i < chars.len() && chars[i] != '\'' {
                    word.push(chars[i]);
                    i += 1;
                }
                i += 1;
            }
            '"' => {
                started = true;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                    }
                    word.push(chars[i]);
                    i += 1;
                }
                i += 1;
            }
            '\\' => {
                started = true;
                if i < chars.len() {
                    if chars[i] != '\n' {
                        word.push(chars[i]);
                    }
                    i += 1;
                }
            }
            '>' | '<' => {
                if c == '>' && started && word.chars().all(|d| d.is_ascii_digit()) {
                    word.clear();
                    started = false;
                } else {
                    flush(&mut word, &mut started, &mut mode, &mut current);
                }
                if c == '<' {
                    mode = 2;
                } else if chars.get(i) == Some(&'&') {
                    i += 1;
                    while chars
                        .get(i)
                        .is_some_and(|d| d.is_ascii_digit() || *d == '-')
                    {
                        i += 1;
                    }
                } else {
                    if chars.get(i) == Some(&'>') {
                        i += 1;
                    }
                    mode = 1;
                }
            }
            '&' if chars.get(i) == Some(&'>') => {
                flush(&mut word, &mut started, &mut mode, &mut current);
                i += 1;
                if chars.get(i) == Some(&'>') {
                    i += 1;
                }
                mode = 1;
            }
            ';' | '&' | '|' | '\n' => {
                flush(&mut word, &mut started, &mut mode, &mut current);
                if matches!(chars.get(i), Some('&' | '|')) && c != ';' && c != '\n' {
                    i += 1;
                }
                mode = 0;
                out.push(std::mem::take(&mut current));
            }
            c if c.is_whitespace() => flush(&mut word, &mut started, &mut mode, &mut current),
            c => {
                started = true;
                word.push(c);
            }
        }
    }
    flush(&mut word, &mut started, &mut mode, &mut current);
    out.push(current);
    out
}

pub(super) const COMMIT_RULE: &str = "commit-cru";
const GIT_OPTIONS_WITH_VALUE: [&str; 6] = [
    "-C",
    "-c",
    "--git-dir",
    "--work-tree",
    "--namespace",
    "--config-env",
];
const COMMIT_SUBCOMMANDS: [&str; 2] = ["commit", "commit-tree"];

/// Subcomando de commit cru do git que `command` executa, em qualquer comando simples da cadeia.
pub(super) fn raw_commit(command: &str) -> Option<String> {
    simple_commands(command)
        .iter()
        .filter_map(|simple| {
            let words: Vec<String> = simple
                .words
                .iter()
                .skip_while(|word| word.contains('=') && !word.starts_with('-'))
                .cloned()
                .collect();
            let program = words.first()?.rsplit('/').next()?;
            if program != "git" {
                return None;
            }
            git_subcommand(&words[1..]).map(str::to_owned)
        })
        .find(|sub| COMMIT_SUBCOMMANDS.contains(&sub.as_str()))
}

fn git_subcommand(words: &[String]) -> Option<&str> {
    let mut iter = words.iter();
    while let Some(word) = iter.next() {
        if GIT_OPTIONS_WITH_VALUE.contains(&word.as_str()) {
            iter.next();
        } else if !word.starts_with('-') {
            return Some(word);
        }
    }
    None
}

pub(super) fn commit_reason(subcommand: &str) -> String {
    format!("Recusado pelo vostok: `git {subcommand}` cru ([approve-commit-05]). Só o `vostok commit commit` commita; peça o commit pela skill approve-commit.")
}
