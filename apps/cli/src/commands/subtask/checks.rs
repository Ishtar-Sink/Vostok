//! Itens da subseção "Subtarefas" e a conferência de cada um (SPEC-116, RF-02).

use std::collections::BTreeSet;
use std::path::{Component, Path};

use super::definition::{Proof, Section, Subtask, STEPS};

const DESCRIPTION: &str = "Descrição";
const TEST: &str = "Teste";
const CHECK: &str = "Prova";
const FILES: &str = "Arquivos do teste";
const EXPECTED: &str = "Falha esperada";
const REASON: &str = "Motivo";
const FIELDS: [&str; 7] = [DESCRIPTION, TEST, CHECK, FILES, EXPECTED, REASON, STEPS];
const ITEM_START: &str = "- SUB";
const MIN_SUBTASKS: usize = 2;
const MAX_DESCRIPTION: usize = 300;

pub(super) struct Problem {
    pub(super) line: usize,
    subtask: Option<String>,
    text: String,
}

impl Problem {
    pub(super) fn of_list(line: usize, text: impl Into<String>) -> Self {
        Self {
            line,
            subtask: None,
            text: text.into(),
        }
    }

    pub(super) fn message(&self, file: &str) -> String {
        let owner = self.subtask.as_ref().map(|id| format!("{id}: "));
        let owner = owner.unwrap_or_default();
        format!("{file}, linha {}: {owner}{}", self.line, self.text)
    }
}

struct Field {
    name: String,
    value: String,
    line: usize,
}

pub(super) struct Item {
    id: String,
    title: String,
    line: usize,
    fields: Vec<Field>,
}

impl Item {
    fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|field| field.name == name)
    }

    /// Campo da prova, quando há exatamente um dos dois.
    fn proof(&self) -> Option<&Field> {
        match (self.field(TEST), self.field(CHECK)) {
            (Some(field), None) | (None, Some(field)) => Some(field),
            _ => None,
        }
    }

    fn steps(&self) -> Option<Vec<u32>> {
        let numbers = self.field(STEPS)?.value.split(',');
        numbers.map(|number| number.trim().parse().ok()).collect()
    }

    fn problem(&self, line: usize, text: impl Into<String>) -> Problem {
        Problem {
            line,
            subtask: Some(self.id.clone()),
            text: text.into(),
        }
    }

    pub(super) fn subtask(&self) -> Option<Subtask> {
        let field = self.proof()?;
        let command = quoted(&field.value)?.to_string();
        let proof = if field.name == TEST {
            Proof::Test {
                command,
                files: file_list(&self.field(FILES)?.value)?,
                expected: self
                    .field(EXPECTED)
                    .and_then(|field| quoted(&field.value))
                    .map(String::from),
            }
        } else {
            Proof::Check {
                command,
                reason: self.field(REASON)?.value.clone(),
            }
        };
        Some(Subtask {
            id: self.id.clone(),
            title: self.title.clone(),
            description: self
                .field(DESCRIPTION)
                .map(|field| field.value.clone())
                .unwrap_or_default(),
            proof,
            steps: self.steps()?,
            step_texts: Vec::new(),
            line: self.line,
        })
    }
}

fn quoted(value: &str) -> Option<&str> {
    let inner = value.strip_prefix('`')?.strip_suffix('`')?;
    (!inner.trim().is_empty()).then_some(inner)
}

fn quoted_word(value: &str) -> Option<&str> {
    quoted(value).filter(|inner| !inner.contains('`'))
}

fn file_list(value: &str) -> Option<Vec<String>> {
    let paths = value.split(',').map(|path| quoted_word(path.trim()));
    paths.map(|path| path.map(String::from)).collect()
}

fn split_field(line: &str) -> Option<(&str, &str)> {
    let body = line.starts_with([' ', '\t']).then(|| line.trim())?;
    let (name, value) = body.strip_prefix("- ")?.split_once(':')?;
    Some((name.trim(), value.trim()))
}

/// Itens da lista na ordem do texto, com um problema por linha solta.
pub(super) fn read_items(section: &Section) -> (Vec<Item>, Vec<Problem>) {
    let mut items: Vec<Item> = Vec::new();
    let mut problems = Vec::new();
    for &(line, text) in &section.lines {
        if text.trim().is_empty() {
            continue;
        }
        if text.starts_with(ITEM_START) {
            let body = &text[2..];
            let (id, title) = body.split_once(':').unwrap_or((body, ""));
            items.push(Item {
                id: id.trim().to_string(),
                title: title.trim().to_string(),
                line,
                fields: Vec::new(),
            });
            continue;
        }
        match (items.last_mut(), split_field(text)) {
            (Some(item), Some((name, value))) => item.fields.push(Field {
                name: name.to_string(),
                value: value.to_string(),
                line,
            }),
            (item, _) => problems.push(loose_line(line, item.as_deref())),
        }
    }
    (items, problems)
}

fn loose_line(line: usize, item: Option<&Item>) -> Problem {
    let last = item.and_then(|item| item.fields.last());
    let text = if last.is_some_and(|field| field.name == DESCRIPTION) {
        "'Descrição' precisa caber numa linha só; junte o texto numa linha"
    } else {
        "linha fora do formato; escreva '- SUB-NN: título' ou um campo recuado '- Campo: valor'"
    };
    Problem {
        line,
        subtask: item.map(|item| item.id.clone()),
        text: text.into(),
    }
}

fn check_description(item: &Item) -> Option<Problem> {
    let (position, field) = item
        .fields
        .iter()
        .enumerate()
        .find(|(_, field)| field.name == DESCRIPTION)?;
    let length = field.value.chars().count();
    let text = if length == 0 {
        format!("'Descrição' vazia; escreva uma frase de até {MAX_DESCRIPTION} caracteres")
    } else if length > MAX_DESCRIPTION {
        format!("'Descrição' tem {length} caracteres (máximo: {MAX_DESCRIPTION}); encurte a frase")
    } else if position > 0 {
        "'Descrição' vem logo depois do título; mova o campo para o começo do item".to_string()
    } else {
        return None;
    };
    Some(item.problem(field.line, text))
}

/// Só a validação cobra o campo; a leitura aceita a lista sem ele.
pub(super) fn missing_descriptions(items: &[Item]) -> Vec<Problem> {
    let text =
        "sem 'Descrição'; acrescente '- Descrição: o que muda para quem usa' logo depois do título";
    items
        .iter()
        .filter(|item| item.field(DESCRIPTION).is_none())
        .map(|item| item.problem(item.line, text))
        .collect()
}

fn check_names(items: &[Item]) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let expected = format!("SUB-{:02}", index + 1);
        if item.id != expected {
            let text =
                format!("o ID esperado aqui é {expected}; numere a partir de SUB-01, sem pular");
            problems.push(item.problem(item.line, text));
        }
        if item.title.is_empty() {
            problems.push(item.problem(item.line, "título vazio; escreva '- SUB-NN: título'"));
        }
        let mut seen = BTreeSet::new();
        for field in &item.fields {
            let name = &field.name;
            if !FIELDS.contains(&name.as_str()) {
                let text = format!("campo '{name}' desconhecido; use Descrição, Teste, Prova, Arquivos do teste, Falha esperada, Motivo ou Passos");
                problems.push(item.problem(field.line, text));
            } else if !seen.insert(name) {
                let text = format!("campo '{name}' repetido; deixe um só");
                problems.push(item.problem(field.line, text));
            }
        }
    }
    problems
}

fn check_proof(item: &Item) -> Vec<Problem> {
    let Some(proof) = item.proof() else {
        let text = if item.field(TEST).is_some() {
            "tem 'Teste' e 'Prova'; deixe só um"
        } else {
            "sem 'Teste' nem 'Prova'; acrescente um dos dois"
        };
        return vec![item.problem(item.line, text)];
    };
    let misplaced: &[&str] = if proof.name == TEST {
        &[REASON]
    } else {
        &[FILES, EXPECTED]
    };
    let mut problems = Vec::from_iter(missing_companion(item, proof));
    for field in misplaced.iter().filter_map(|name| item.field(name)) {
        let text = format!(
            "'{}' não vale com '{}'; tire o campo",
            field.name, proof.name
        );
        problems.push(item.problem(field.line, text));
    }
    problems.extend(check_values(item, proof, misplaced));
    problems
}

/// O campo que a prova exige ao lado dela: os arquivos do teste ou o motivo.
fn missing_companion(item: &Item, proof: &Field) -> Option<Problem> {
    if proof.name == TEST {
        let text = "sem 'Arquivos do teste'; acrescente o campo com os caminhos entre crases";
        return item
            .field(FILES)
            .is_none()
            .then(|| item.problem(item.line, text));
    }
    let reason = item.field(REASON);
    let line = reason.map_or(item.line, |field| field.line);
    reason
        .is_none_or(|field| field.value.is_empty())
        .then(|| item.problem(line, "sem 'Motivo'; diga por que não há teste possível"))
}

fn check_values(item: &Item, proof: &Field, misplaced: &[&str]) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut unquoted = |field: &Field| {
        let text = format!(
            "'{}' precisa de valor entre crases, numa linha só",
            field.name
        );
        problems.push(item.problem(field.line, text));
    };
    let used = |name: &str| item.field(name).filter(|_| !misplaced.contains(&name));
    if quoted(&proof.value).is_none() {
        unquoted(proof);
    }
    if let Some(field) = used(EXPECTED).filter(|field| quoted_word(&field.value).is_none()) {
        unquoted(field);
    }
    let files = used(FILES).map(|field| (field, file_list(&field.value)));
    if let Some((field, None)) = &files {
        unquoted(field);
    }
    if quoted(&proof.value).is_some_and(|command| command.contains('`')) {
        let text = format!(
            "o comando de '{}' tem crase no meio; use $(...) no lugar das crases",
            proof.name
        );
        problems.push(item.problem(proof.line, text));
    }
    if let Some((field, Some(paths))) = &files {
        for path in paths.iter().filter(|path| leaves_the_project(path)) {
            let text = format!(
                "o arquivo '{path}' sai do projeto; use o caminho a partir da raiz do projeto"
            );
            problems.push(item.problem(field.line, text));
        }
    }
    problems
}

fn leaves_the_project(path: &str) -> bool {
    let path = Path::new(path);
    path.has_root() || path.components().any(|part| part == Component::ParentDir)
}

fn check_commands(items: &[Item]) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut seen: Vec<(&str, &str)> = Vec::new();
    for item in items {
        let Some((field, command)) = item
            .proof()
            .and_then(|field| Some((field, quoted(&field.value)?)))
        else {
            continue;
        };
        match seen.iter().find(|(known, _)| *known == command) {
            Some((_, owner)) => {
                let text = format!(
                    "o comando é igual ao da {owner}; use um comando mais específico em cada uma"
                );
                problems.push(item.problem(field.line, text));
            }
            None => seen.push((command, &item.id)),
        }
    }
    problems
}

/// Problemas dos passos de um item, na ordem: inexistente, repetido e já usado por outro.
fn step_problems(steps: &[u32], listed: &BTreeSet<u32>, owners: &[(u32, &str)]) -> Vec<String> {
    let mut found: [Vec<String>; 3] = Default::default();
    for (index, step) in steps.iter().enumerate() {
        if !listed.contains(step) {
            found[0].push(format!(
                "o passo {step} não existe em 'Passos'; use um número da lista"
            ));
        } else if steps[..index].contains(step) {
            found[1].push(format!("o passo {step} está repetido; cite-o uma vez"));
        } else if let Some((_, owner)) = owners.iter().find(|(known, _)| known == step) {
            found[2].push(format!(
                "o passo {step} já está na {owner}; deixe-o em uma só"
            ));
        }
    }
    found.concat()
}

/// Sem `listed`, só a escrita do campo é conferida: a falta de "Passos" já é acusada por outra validação.
fn check_steps(items: &[Item], heading: usize, listed: Option<&BTreeSet<u32>>) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut owners: Vec<(u32, &str)> = Vec::new();
    for item in items {
        let line = item.field(STEPS).map_or(item.line, |field| field.line);
        let Some(steps) = item.steps() else {
            let text = "'Passos' sem números separados por vírgula; escreva '- Passos: 1, 2'";
            problems.push(item.problem(line, text));
            continue;
        };
        if let Some(listed) = listed {
            let found = step_problems(&steps, listed, &owners);
            problems.extend(found.into_iter().map(|text| item.problem(line, text)));
        }
        owners.extend(steps.iter().map(|step| (*step, item.id.as_str())));
    }
    let owned = |step: &u32| owners.iter().any(|(known, _)| known == step);
    let missing = listed.into_iter().flatten().filter(|step| !owned(step));
    problems.extend(missing.map(|step| {
        Problem::of_list(heading, format!("o passo {step} não está em nenhuma subtarefa; acrescente-o aos 'Passos' de uma delas"))
    }));
    problems
}

/// Todos os problemas da lista. No empate de linha vale a ordem em que são achados.
pub(super) fn check(
    items: &[Item],
    heading: usize,
    listed: Option<&BTreeSet<u32>>,
) -> Vec<Problem> {
    let mut problems = Vec::new();
    if items.len() < MIN_SUBTASKS {
        let text = "a subseção 'Subtarefas' tem menos de duas subtarefas; divida em duas ou mais ou remova a subseção";
        problems.push(Problem::of_list(heading, text));
    }
    problems.extend(check_names(items));
    problems.extend(items.iter().filter_map(check_description));
    problems.extend(items.iter().flat_map(check_proof));
    problems.extend(check_commands(items));
    problems.extend(check_steps(items, heading, listed));
    problems
}
