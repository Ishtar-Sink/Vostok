//! Busca de dado pessoal e de segredo num relato ou numa sugestão antes de publicar (SPEC-114).

use std::net::{Ipv4Addr, Ipv6Addr};

use anyhow::Result;

use crate::commands::cycle::outcome::{Outcome, StopKind};
use crate::commands::report_new::system_info;

const PATH_PREFIXES: [&str; 4] = ["/home/", "/Users/", "\\Users\\", "/root/"];
const EXAMPLE_DOMAINS: [&str; 3] = ["example.com", "example.org", "example.net"];
const DOCUMENTATION_NETWORKS: [[u8; 3]; 3] = [[192, 0, 2], [198, 51, 100], [203, 0, 113]];
const TOKEN_PREFIXES: [&str; 13] = [
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "sk-",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "AIza",
    "eyJ",
];
const MIN_TOKEN_LEN: usize = 16;
const MIN_MACHINE_LEN: usize = 3;

#[derive(Debug, Clone, Copy)]
enum Kind {
    PersonalPath,
    Email,
    Ip,
    Token,
    Key,
    MachineName,
}

impl Kind {
    fn label_and_hint(self) -> (&'static str, &'static str) {
        match self {
            Kind::PersonalPath => ("caminho pessoal", "use /caminho/do/projeto"),
            Kind::Email => ("e-mail", "use usuario@example.com"),
            Kind::Ip => ("IP", "use 192.0.2.10"),
            Kind::Token => ("token", "use ***"),
            Kind::Key => ("chave", "use ***"),
            Kind::MachineName => ("nome da máquina", "use ***"),
        }
    }
}

/// Recusa o conteúdo com achados, citando linha e tipo e nunca o trecho achado.
pub(crate) fn ensure_clean(content: &str, file: &str, check_command: &str) -> Result<()> {
    let machine = system_info("-n")?;
    let findings = scan(content, &machine);
    if findings.is_empty() {
        return Ok(());
    }
    println!("Dado pessoal no arquivo {file}; nada foi alterado:");
    for (line, kind) in findings {
        let (label, hint) = kind.label_and_hint();
        println!("- linha {line}: {label} ({hint})");
    }
    Outcome::new(format!(
        "trocar os achados por exemplos neutros e rodar {check_command} {file}"
    ))
    .stopped(StopKind::Agent, "o arquivo tem dado pessoal ou segredo")
    .finish(false)
}

fn scan(content: &str, machine: &str) -> Vec<(usize, Kind)> {
    let mut findings = Vec::new();
    for (index, line) in content.lines().enumerate() {
        let detected = [
            (has_personal_path(line), Kind::PersonalPath),
            (has_email(line), Kind::Email),
            (has_ipv4(line) || has_ipv6(line), Kind::Ip),
            (has_token(line), Kind::Token),
            (has_private_key(line), Kind::Key),
            (has_machine_name(line, machine), Kind::MachineName),
        ];
        let found = detected.into_iter().filter(|(found, _)| *found);
        findings.extend(found.map(|(_, kind)| (index + 1, kind)));
    }
    findings
}

fn has_personal_path(line: &str) -> bool {
    PATH_PREFIXES.iter().any(|prefix| {
        line.match_indices(prefix).any(|(start, _)| {
            line[start + prefix.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
        })
    })
}

fn has_email(line: &str) -> bool {
    let is_local = |c: char| c.is_ascii_alphanumeric() || "._%+-".contains(c);
    let is_domain = |c: char| c.is_ascii_alphanumeric() || ".-".contains(c);
    line.match_indices('@').any(|(at, _)| {
        let after = &line[at + 1..];
        let end = after.find(|c| !is_domain(c)).unwrap_or(after.len());
        line[..at].ends_with(is_local) && is_real_domain(after[..end].trim_end_matches('.'))
    })
}

fn is_real_domain(domain: &str) -> bool {
    let Some((_, suffix)) = domain.rsplit_once('.') else {
        return false;
    };
    suffix.len() >= 2
        && suffix.chars().all(|c| c.is_ascii_alphabetic())
        && !EXAMPLE_DOMAINS
            .iter()
            .any(|example| domain.eq_ignore_ascii_case(example))
}

/// Sequências máximas de caracteres aceitos, com o texto antes e depois de cada uma.
fn runs<'a>(
    line: &'a str,
    accepts: impl Fn(char) -> bool + 'a,
) -> impl Iterator<Item = (&'a str, &'a str, &'a str)> + 'a {
    let mut position = 0;
    std::iter::from_fn(move || {
        let start = position + line[position..].find(&accepts)?;
        let rest = &line[start..];
        let end = start + rest.find(|c| !accepts(c)).unwrap_or(rest.len());
        position = end;
        Some((&line[..start], &line[start..end], &line[end..]))
    })
}

fn has_ipv4(line: &str) -> bool {
    runs(line, |c| c.is_ascii_digit() || c == '.').any(|(before, run, after)| {
        let Ok(address) = run.trim_matches('.').parse::<Ipv4Addr>() else {
            return false;
        };
        !before.ends_with(char::is_alphanumeric)
            && !after.starts_with(char::is_alphabetic)
            && !is_version_suffix(after)
            && !is_example_address(address)
    })
}

/// `-` seguido de letra é sufixo de versão de kernel, não de IP.
fn is_version_suffix(after: &str) -> bool {
    after
        .strip_prefix('-')
        .is_some_and(|rest| rest.starts_with(char::is_alphabetic))
}

fn is_example_address(address: Ipv4Addr) -> bool {
    let [first, second, third, _] = address.octets();
    address == Ipv4Addr::LOCALHOST || DOCUMENTATION_NETWORKS.contains(&[first, second, third])
}

fn has_ipv6(line: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    runs(line, |c| c.is_ascii_hexdigit() || c == ':').any(|(before, run, after)| {
        run.chars().any(|c| c.is_ascii_digit())
            && run.parse::<Ipv6Addr>().is_ok()
            && !before.ends_with(is_word)
            && !after.starts_with(is_word)
    })
}

fn has_token(line: &str) -> bool {
    let is_token = |c: char| c.is_ascii_alphanumeric() || "_-".contains(c);
    TOKEN_PREFIXES.iter().any(|prefix| {
        line.match_indices(prefix).any(|(start, _)| {
            let rest = &line[start + prefix.len()..];
            let length = rest.find(|c| !is_token(c)).unwrap_or(rest.len());
            length >= MIN_TOKEN_LEN && !line[..start].ends_with(char::is_alphanumeric)
        })
    })
}

fn has_private_key(line: &str) -> bool {
    line.contains("-----BEGIN ") && line.contains("PRIVATE KEY-----")
}

fn has_machine_name(line: &str, machine: &str) -> bool {
    let short = machine.split('.').next().unwrap_or(machine);
    let line = line.to_lowercase();
    [machine, short]
        .iter()
        .map(|name| name.to_lowercase())
        .filter(|name| name.len() >= MIN_MACHINE_LEN && name != "localhost")
        .any(|name| has_whole_word(&line, &name))
}

fn has_whole_word(line: &str, word: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || "-_".contains(c);
    line.match_indices(word).any(|(start, _)| {
        !line[..start].ends_with(is_word) && !line[start + word.len()..].starts_with(is_word)
    })
}
