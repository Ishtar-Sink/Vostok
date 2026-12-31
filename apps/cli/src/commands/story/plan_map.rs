//! A seção "Histórias" do plano: leitura do mapa e dos critérios, escrita da proposta e a coluna
//! "Depende de" (SPEC-115, RF-04, RF-06 e RF-07).

use std::ops::Range;

use crate::commands::plan::id_list;
use crate::support::{markdown_cell, markdown_subsection, markdown_table_rows};

use super::waves::depends_of;

pub(crate) const HEADING: &str = "Histórias";
pub(crate) const CRITERIA_HEADING: &str = "Critérios das histórias";
const TASKS_HEADING: &str = "Tarefas";
pub(crate) const ID_PREFIX: &str = "STO";
const EMPTY: &str = "-";
const DEPENDS_CELL: usize = 5;
/// Colunas das duas tabelas da seção.
const COLUMNS: usize = 5;
/// O cabeçalho da tabela e a linha separadora.
const TABLE_HEAD_LINES: usize = 2;

#[derive(Clone)]
pub(crate) struct Story {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) value: String,
    pub(crate) tasks: Vec<String>,
    pub(crate) depends: String,
}

pub(crate) struct Criterion {
    pub(crate) story: String,
    pub(crate) given: String,
    pub(crate) when: String,
    pub(crate) then: String,
    pub(crate) tests: Vec<String>,
}

/// O ID da história na linha `position` do mapa, a partir de 1.
pub(crate) fn story_id(position: usize) -> String {
    format!("{ID_PREFIX}-{position:02}")
}

/// Linhas do mapa; `None` no plano sem a seção.
pub(crate) fn rows(plan: &str) -> Option<Vec<Story>> {
    let lines: Vec<&str> = plan.split('\n').collect();
    let map = map_lines(&lines)?;
    Some(
        map.into_iter()
            .map(|index| story(lines[index]))
            .filter(|story| story.id != EMPTY)
            .collect(),
    )
}

fn story(row: &str) -> Story {
    Story {
        id: markdown_cell(row, 1),
        title: markdown_cell(row, 2),
        value: markdown_cell(row, 3),
        tasks: id_list(&markdown_cell(row, 4)),
        depends: markdown_cell(row, DEPENDS_CELL),
    }
}

pub(crate) fn criteria(plan: &str) -> Vec<Criterion> {
    let text = markdown_subsection(plan, HEADING, CRITERIA_HEADING).unwrap_or_default();
    markdown_table_rows(&text)
        .iter()
        .map(|row| Criterion {
            story: markdown_cell(row, 1),
            given: markdown_cell(row, 2),
            when: markdown_cell(row, 3),
            then: markdown_cell(row, 4),
            tests: id_list(&markdown_cell(row, 5)),
        })
        .filter(|criterion| criterion.story != EMPTY)
        .collect()
}

/// Linhas das duas tabelas com colunas a mais ou a menos, que seriam lidas na célula errada.
pub(crate) fn malformed(plan: &str) -> Vec<String> {
    let lines: Vec<&str> = plan.split('\n').collect();
    let map = map_lines(&lines).unwrap_or_default();
    let criteria = markdown_subsection(plan, HEADING, CRITERIA_HEADING).unwrap_or_default();
    let criteria = markdown_table_rows(&criteria);
    map.into_iter()
        .map(|index| lines[index])
        .chain(criteria.iter().map(|row| row.as_ref()))
        .map(|row| (row.trim_end(), row.matches('|').count().saturating_sub(1)))
        .filter(|(_, columns)| *columns != COLUMNS)
        .map(|(row, columns)| {
            format!(
                "linha da seção \"{HEADING}\" com {columns} colunas (esperado {COLUMNS}): {row}"
            )
        })
        .collect()
}

/// Tarefas de cada história, na ordem do mapa; vazio no plano sem a seção.
pub(crate) fn groups(plan: &str) -> Vec<Vec<String>> {
    let stories = rows(plan).unwrap_or_default();
    stories.into_iter().map(|story| story.tasks).collect()
}

/// "Depende de" de cada história: as outras de que as tarefas dela dependem, na ordem do mapa.
pub(crate) fn depends_column(stories: &[Story], tasks: &[(String, Vec<String>)]) -> Vec<String> {
    stories
        .iter()
        .map(|story| {
            let needed: Vec<&String> = tasks
                .iter()
                .filter(|(id, _)| story.tasks.contains(id))
                .flat_map(|(_, depends)| depends)
                .collect();
            let others: Vec<&str> = stories
                .iter()
                .filter(|other| other.id != story.id)
                .filter(|other| needed.iter().any(|id| other.tasks.contains(id)))
                .map(|other| other.id.as_str())
                .collect();
            if others.is_empty() {
                EMPTY.to_string()
            } else {
                others.join(", ")
            }
        })
        .collect()
}

/// O plano com a coluna "Depende de" calculada; sem a seção, devolve o plano como veio.
pub(crate) fn with_depends(plan: &str) -> String {
    let lines: Vec<&str> = plan.split('\n').collect();
    let Some(map) = map_lines(&lines) else {
        return plan.to_string();
    };
    let stories: Vec<Story> = map.iter().map(|index| story(lines[*index])).collect();
    let column = depends_column(&stories, &depends_of(plan));
    let mut result: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
    for (index, value) in map.into_iter().zip(column) {
        let mut cells: Vec<&str> = lines[index].split('|').collect();
        let value = format!(" {value} ");
        if let Some(cell) = cells.get_mut(DEPENDS_CELL) {
            *cell = &value;
        }
        result[index] = cells.join("|");
    }
    result.join("\n")
}

/// Texto da seção, com título, valor e critérios por preencher.
pub(crate) fn render(groups: &[Vec<String>]) -> String {
    let map: String = (1..)
        .zip(groups)
        .map(|(position, tasks)| {
            let id = story_id(position);
            format!("| {id} | - | - | {} | - |\n", tasks.join(", "))
        })
        .collect();
    let criteria: String = (1..=groups.len())
        .map(|position| format!("| {} | - | - | - | - |\n", story_id(position)))
        .collect();
    format!("## {HEADING}\n\nA ordem das linhas é a ordem de valor.\n\n| ID | Título | Valor | Tarefas | Depende de |\n|---|---|---|---|---|\n{map}\n### {CRITERIA_HEADING}\n\n| História | Dado | Quando | Então | Testes |\n|---|---|---|---|---|\n{criteria}")
}

/// O plano sem a seção "Histórias".
pub(crate) fn without_section(plan: &str) -> String {
    let mut lines: Vec<&str> = plan.split('\n').collect();
    if let Some(section) = section_range(&lines, HEADING) {
        lines.drain(section);
    }
    lines.join("\n")
}

/// O plano com `section` depois de "Tarefas", no lugar da que houver.
pub(crate) fn with_section(plan: &str, section: &str) -> String {
    let mut lines: Vec<&str> = plan.split('\n').collect();
    if let Some(old) = section_range(&lines, HEADING) {
        lines.drain(old);
    }
    let end = section_range(&lines, TASKS_HEADING).map_or(lines.len(), |range| range.end);
    let before = lines[..end].join("\n");
    let after = lines[end..].join("\n");
    let head = format!("{}\n\n{}\n", before.trim_end(), section.trim_end());
    if after.is_empty() {
        head
    } else {
        format!("{head}\n{after}")
    }
}

/// Índices das linhas de dados do mapa, a tabela da seção antes da primeira subseção.
fn map_lines(lines: &[&str]) -> Option<Vec<usize>> {
    let range = section_range(lines, HEADING)?;
    let section = &lines[range.clone()];
    let end = section.iter().position(|line| line.starts_with("### "));
    let table: Vec<usize> = (range.start..range.start + end.unwrap_or(section.len()))
        .filter(|index| lines[*index].starts_with('|'))
        .collect();
    Some(table.into_iter().skip(TABLE_HEAD_LINES).collect())
}

/// Linhas da seção `## {title}`, com o título; ignora títulos dentro de bloco de código.
fn section_range(lines: &[&str], title: &str) -> Option<Range<usize>> {
    let mut in_code = false;
    let mut titles = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
        } else if !in_code && line.starts_with("## ") {
            titles.push(index);
        }
    }
    let heading = format!("## {title}");
    let found = titles
        .iter()
        .position(|index| lines[*index].trim_end() == heading)?;
    let end = titles.get(found + 1).copied().unwrap_or(lines.len());
    Some(titles[found]..end)
}
