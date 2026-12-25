//! Leitor e gravador do subconjunto de YAML do arquivo de perguntas (SPEC-105): mapas e listas em
//! bloco, mapas e listas em linha, textos entre aspas, bloco literal `|` e comentários.
//! Todo escalar vira texto.

use anyhow::{anyhow, bail, Result};
use serde_json::{Map, Value};

pub use super::emit::emit;

struct Line<'a> {
    number: usize,
    indent: usize,
    text: &'a str,
    raw: &'a str,
}

struct Parser<'a> {
    lines: Vec<Line<'a>>,
    pos: usize,
}

/// Lê o documento: um mapa em bloco ou uma lista em bloco.
pub fn parse(text: &str) -> Result<Value> {
    let mut parser = Parser {
        lines: split_lines(text)?,
        pos: 0,
    };
    if parser.peek().is_none() {
        return Ok(Value::Object(Map::new()));
    }
    let indent = parser.peek().map_or(0, |line| line.indent);
    let value = parser.block(indent)?;
    if let Some(line) = parser.peek() {
        bail!("linha {}: esperado \"chave: valor\"", line.number);
    }
    Ok(value)
}

fn split_lines(text: &str) -> Result<Vec<Line<'_>>> {
    let mut lines = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let raw = raw.trim_end();
        let number = index + 1;
        let body = raw.trim_start_matches(' ');
        if body.starts_with('\t') {
            bail!("linha {number}: tabulação não é aceita; use espaços");
        }
        lines.push(Line {
            number,
            indent: raw.len() - body.len(),
            text: body,
            raw,
        });
    }
    Ok(lines)
}

impl<'a> Parser<'a> {
    /// Próxima linha com conteúdo, sem consumir; pula as em branco e as de comentário.
    fn peek(&mut self) -> Option<&Line<'a>> {
        while self
            .lines
            .get(self.pos)
            .is_some_and(|line| line.text.is_empty() || line.text.starts_with('#'))
        {
            self.pos += 1;
        }
        self.lines.get(self.pos)
    }

    fn block(&mut self, indent: usize) -> Result<Value> {
        let is_list = self.peek().is_some_and(|line| is_item(line.text));
        if is_list {
            self.list(indent)
        } else {
            self.map(indent)
        }
    }

    fn map(&mut self, indent: usize) -> Result<Value> {
        let mut map = Map::new();
        while let Some(line) = self.peek() {
            if line.indent < indent {
                break;
            }
            let (number, text) = (line.number, line.text);
            if line.indent > indent || is_item(text) {
                bail!("linha {number}: esperado \"chave: valor\"");
            }
            let Some(colon) = find_colon(text) else {
                bail!("linha {number}: esperado \"chave: valor\"");
            };
            let key = text[..colon].trim().to_string();
            if map.contains_key(&key) {
                bail!("linha {number}: chave repetida {key}");
            }
            let rest = text[colon + 1..].trim();
            self.pos += 1;
            let value = self.value_of(rest, indent, number)?;
            map.insert(key, value);
        }
        Ok(Value::Object(map))
    }

    fn list(&mut self, indent: usize) -> Result<Value> {
        let mut items = Vec::new();
        while let Some(line) = self.peek() {
            if line.indent != indent || !is_item(line.text) {
                break;
            }
            let number = line.number;
            let after = line.text[1..].trim_start();
            let column = indent + line.text.len() - after.len();
            if !after.is_empty() && is_map_entry(after) {
                let pos = self.pos;
                self.lines[pos].indent = column;
                self.lines[pos].text = after;
                items.push(self.map(column)?);
                continue;
            }
            self.pos += 1;
            items.push(self.value_of(after, indent, number)?);
        }
        Ok(Value::Array(items))
    }

    /// Valor que vem depois de `chave:` ou de `- `, na linha `number`.
    fn value_of(&mut self, rest: &str, indent: usize, number: usize) -> Result<Value> {
        let rest = strip_comment(rest);
        if rest == "|" {
            return Ok(Value::String(self.literal(indent)));
        }
        if !rest.is_empty() {
            return scalar(rest, number);
        }
        match self.peek() {
            Some(next) if next.indent > indent => {
                let child = next.indent;
                self.block(child)
            }
            _ => Ok(Value::String(String::new())),
        }
    }

    /// Bloco literal: as linhas recuadas abaixo, juntas por `\n`, sem `\n` final.
    fn literal(&mut self, indent: usize) -> String {
        let mut body: Vec<&str> = Vec::new();
        let mut block_indent = None;
        while let Some(line) = self.lines.get(self.pos) {
            let blank = line.text.is_empty();
            if !blank && line.indent <= indent {
                break;
            }
            let strip = *block_indent.get_or_insert(line.indent);
            body.push(if blank {
                ""
            } else {
                line.raw.get(strip..).unwrap_or(line.text)
            });
            self.pos += 1;
        }
        while body.last() == Some(&"") {
            body.pop();
        }
        body.join("\n")
    }
}

fn is_item(text: &str) -> bool {
    text == "-" || text.starts_with("- ")
}

fn is_map_entry(text: &str) -> bool {
    !text.starts_with(['"', '\'', '[', '{']) && find_colon(text).is_some()
}

/// Posição do `:` que separa a chave: o primeiro seguido de espaço ou do fim.
fn find_colon(text: &str) -> Option<usize> {
    text.char_indices().find_map(|(at, c)| {
        let after = text[at + c.len_utf8()..].chars().next();
        (c == ':' && after.is_none_or(|next| next == ' ')).then_some(at)
    })
}

/// Tira o ` #` e o que vem depois, salvo dentro de aspas.
fn strip_comment(text: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut previous = ' ';
    for (at, c) in text.char_indices() {
        match quote {
            Some(_) if escaped => escaped = false,
            Some('"') if c == '\\' => escaped = true,
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if (c == '"' || c == '\'') && previous == ' ' => quote = Some(c),
            None if c == '#' && previous == ' ' => return text[..at].trim(),
            None => {}
        }
        previous = c;
    }
    text.trim()
}

fn scalar(text: &str, number: usize) -> Result<Value> {
    if !text.starts_with(['"', '\'', '[', '{']) {
        return Ok(Value::String(text.to_string()));
    }
    let chars: Vec<char> = text.chars().collect();
    let mut flow = Flow {
        chars: &chars,
        at: 0,
        number,
    };
    let value = flow.value()?;
    flow.skip_spaces();
    let rest: String = chars[flow.at..].iter().collect();
    if !rest.is_empty() && !rest.starts_with('#') {
        bail!("linha {number}: texto depois do valor: {rest}");
    }
    Ok(value)
}

struct Flow<'a> {
    chars: &'a [char],
    at: usize,
    number: usize,
}

impl Flow<'_> {
    fn skip_spaces(&mut self) {
        while self.chars.get(self.at) == Some(&' ') {
            self.at += 1;
        }
    }

    fn fail(&self, what: &str) -> anyhow::Error {
        anyhow!("linha {}: {what}", self.number)
    }

    fn value(&mut self) -> Result<Value> {
        self.skip_spaces();
        match self.chars.get(self.at) {
            Some('"') => self.double_quoted().map(Value::String),
            Some('\'') => self.single_quoted().map(Value::String),
            Some('[') => self.list(),
            Some('{') => self.map(),
            _ => Ok(Value::String(self.plain(&[',', ']', '}']))),
        }
    }

    fn plain(&mut self, stops: &[char]) -> String {
        let start = self.at;
        while self.chars.get(self.at).is_some_and(|c| !stops.contains(c)) {
            self.at += 1;
        }
        self.chars[start..self.at]
            .iter()
            .collect::<String>()
            .trim()
            .to_string()
    }

    fn double_quoted(&mut self) -> Result<String> {
        self.at += 1;
        let mut out = String::new();
        while let Some(&c) = self.chars.get(self.at) {
            self.at += 1;
            match c {
                '"' => return Ok(out),
                '\\' => {
                    let escaped = self.chars.get(self.at).copied();
                    self.at += 1;
                    out.push(match escaped {
                        Some('n') => '\n',
                        Some('t') => '\t',
                        Some('r') => '\r',
                        Some(other) => other,
                        None => return Err(self.fail("aspas sem fechar")),
                    });
                }
                other => out.push(other),
            }
        }
        Err(self.fail("aspas sem fechar"))
    }

    fn single_quoted(&mut self) -> Result<String> {
        self.at += 1;
        let mut out = String::new();
        while let Some(&c) = self.chars.get(self.at) {
            self.at += 1;
            if c != '\'' {
                out.push(c);
            } else if self.chars.get(self.at) == Some(&'\'') {
                out.push('\'');
                self.at += 1;
            } else {
                return Ok(out);
            }
        }
        Err(self.fail("aspas sem fechar"))
    }

    fn list(&mut self) -> Result<Value> {
        self.at += 1;
        let mut items = Vec::new();
        loop {
            self.skip_spaces();
            match self.chars.get(self.at) {
                Some(']') => break,
                None => return Err(self.fail("lista em linha sem fechar")),
                _ => {}
            }
            items.push(self.value()?);
            self.skip_spaces();
            if self.chars.get(self.at) == Some(&',') {
                self.at += 1;
            }
        }
        self.at += 1;
        Ok(Value::Array(items))
    }

    fn map(&mut self) -> Result<Value> {
        self.at += 1;
        let mut map = Map::new();
        loop {
            self.skip_spaces();
            match self.chars.get(self.at) {
                Some('}') => break,
                None => return Err(self.fail("mapa em linha sem fechar")),
                _ => {}
            }
            let key = self.plain(&[':', ',', '}']);
            if self.chars.get(self.at) != Some(&':') {
                return Err(self.fail("esperado \"chave: valor\""));
            }
            self.at += 1;
            if map.contains_key(&key) {
                return Err(self.fail(&format!("chave repetida {key}")));
            }
            let value = self.value()?;
            map.insert(key, value);
            self.skip_spaces();
            if self.chars.get(self.at) == Some(&',') {
                self.at += 1;
            }
        }
        self.at += 1;
        Ok(Value::Object(map))
    }
}
