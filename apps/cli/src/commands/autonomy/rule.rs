//! Regra de confiança do aval: o hash normalizado de `config/autonomy.yml`.

use std::fs;

use crate::harness::Harness;
use crate::support::sha256_hex;

/// Regra gravada no aval quando o projeto não tem `config/autonomy.yml`.
pub const DEFAULT_RULE: &str = "padrao";
const RULE_FILE: &str = "autonomy.yml";

/// Corta o comentário: o primeiro `#` fora de aspas, no início da linha ou depois de um espaço.
fn strip_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut previous: Option<char> = None;
    for (index, c) in line.char_indices() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '#' && previous.is_none_or(char::is_whitespace) => {
                return &line[..index];
            }
            None => {}
        }
        previous = Some(c);
    }
    line
}

/// Conteúdo da regra sem CRLF, comentários, espaços no fim e linhas em branco; a indentação fica.
pub fn normalized(content: &str) -> String {
    content
        .split('\n')
        .map(|line| strip_comment(line.trim_end_matches('\r')).trim_end())
        .filter(|line| !line.is_empty())
        .map(|line| format!("{line}\n"))
        .collect()
}

/// Impressão da regra de confiança: o SHA-256 do conteúdo normalizado, ou `padrao` sem o arquivo.
pub fn hash(harness: &Harness) -> String {
    match fs::read(harness.config_file(RULE_FILE)) {
        Ok(bytes) => sha256_hex(normalized(&String::from_utf8_lossy(&bytes)).as_bytes()),
        Err(_) => DEFAULT_RULE.to_string(),
    }
}

/// A regra gravada no aval ainda vale: aceita o hash normalizado e o hash bruto das versões
/// publicadas, que gravavam o SHA-256 do arquivo inteiro.
pub fn matches(harness: &Harness, recorded: &str) -> bool {
    let Ok(bytes) = fs::read(harness.config_file(RULE_FILE)) else {
        return recorded == DEFAULT_RULE;
    };
    recorded == sha256_hex(&bytes)
        || recorded == sha256_hex(normalized(&String::from_utf8_lossy(&bytes)).as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    const RULE: &str = "# Regra de confiança.\nchecks:\n  C1: \"vem do usuário # não é comentário\"\nevidence_review: usuario\nmax_decisions: 0\n";

    struct Fixture {
        _root: TempDir,
        harness: Harness,
    }

    fn fixture(content: Option<&str>) -> Fixture {
        let root = TempDir::new().unwrap();
        fs::create_dir_all(root.path().join("config")).unwrap();
        if let Some(content) = content {
            fs::write(root.path().join("config/autonomy.yml"), content).unwrap();
        }
        let harness = Harness {
            root: root.path().to_path_buf(),
        };
        Fixture {
            _root: root,
            harness,
        }
    }

    fn rewrite(fixture: &Fixture, content: &str) {
        fs::write(fixture.harness.config_file("autonomy.yml"), content).unwrap();
    }

    #[test]
    fn normalized_ignores_crlf_comments_and_blank_lines() {
        let content = "a: 1\r\n# c\n\nb: \"x # y\"  # fim\n  c: 2   \n";
        assert_eq!(normalized(content), "a: 1\nb: \"x # y\"\n  c: 2\n");
    }

    #[test]
    fn hash_is_the_same_after_crlf_comment_and_blank_line() {
        let fixture = fixture(Some(RULE));
        let before = hash(&fixture.harness);
        let changed = format!("{}# nota\n\n\n", RULE.replace('\n', "\r\n"));
        rewrite(&fixture, &changed);
        assert_eq!(hash(&fixture.harness), before);
        assert_eq!(before.len(), 64, "{before}");
        assert!(before.chars().all(|c| c.is_ascii_hexdigit()), "{before}");
    }

    #[test]
    fn hash_changes_when_a_value_changes() {
        let fixture = fixture(Some(RULE));
        let before = hash(&fixture.harness);
        rewrite(
            &fixture,
            &RULE.replace("evidence_review: usuario", "evidence_review: coordenador"),
        );
        assert_ne!(hash(&fixture.harness), before);
    }

    #[test]
    fn matches_accepts_the_raw_hash_of_published_versions() {
        let fixture = fixture(Some(RULE));
        let raw = sha256_hex(&fs::read(fixture.harness.config_file("autonomy.yml")).unwrap());
        assert_ne!(raw, hash(&fixture.harness));
        assert!(matches(&fixture.harness, &raw));
    }

    #[test]
    fn matches_accepts_the_normalized_hash() {
        let fixture = fixture(Some(RULE));
        assert!(matches(&fixture.harness, &hash(&fixture.harness)));
    }

    #[test]
    fn matches_refuses_another_hash() {
        let fixture = fixture(Some(RULE));
        assert!(!matches(&fixture.harness, "abc"));
    }

    #[test]
    fn without_the_file_only_the_default_rule_matches() {
        let fixture = fixture(None);
        assert_eq!(hash(&fixture.harness), "padrao");
        assert!(matches(&fixture.harness, "padrao"));
        assert!(!matches(&fixture.harness, &sha256_hex(b"")));
    }
}
