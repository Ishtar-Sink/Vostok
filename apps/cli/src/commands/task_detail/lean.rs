//! Roteiro da tarefa do fluxo novo: decisões, limite de código e limites do detalhamento (SPEC-130).

use std::fs;
use std::path::Path;

use anyhow::{bail, Result};

use crate::commands::cycle::proof;
use crate::commands::subtask::definition;
use crate::commands::task::{is_task_folder, layout, TaskDoc};
use crate::commands::task_documents::{self, DECISIONS};
use crate::commands::task_flow::is_lean;
use crate::harness::Harness;
use crate::support::{config_get, markdown_subsection};

const DEFAULT_CODE_MAX_LINES: usize = 15;
const KEY_CODE_MAX_LINES: &str = "detail_code_max_lines";
const FENCE: &str = "```";
const LIMITS: &str = "## Limites do detalhamento\n\n- Não monte a solução: escreva decisões, assinaturas, regras e casos de teste, sem o código completo.\n- Não repita testes em laço.\n- Não faça teste de carga.\n- Rode um teste curto só para tirar uma dúvida citada em `Decisões`.\n\n";
const SPLIT: &str = "## Divisão em subtarefas\n\n- Divida só a tarefa com mais de um ciclo de teste (teste que falha, código, teste que passa), em duas ou mais subtarefas; com um ciclo só, não escreva a subseção.\n- Formato, em `### Subtarefas`, depois de `Passos` no `execucao.md`: `- SUB-01: título` e, recuados, `Descrição:` (obrigatória, logo depois do título, uma linha de até 300 caracteres que diz o que muda para quem usa), `Teste:`, `Arquivos do teste:`, `Falha esperada:` (opcional) e `Passos:`. Sem teste possível: `Prova:`, `Motivo:` e `Passos:`. Valores entre crases, menos os de `Descrição:`, `Motivo:` e `Passos:`.\n- Cada passo fica em uma subtarefa só, e os comandos não se repetem.\n- Ordem na execução, por subtarefa: escrever o teste, `vostok task subtask red`, escrever o código, `vostok task subtask green --delivery \"<frase>\"` (a frase diz o que a subtarefa entregou). Com `Prova:`, o `red` roda antes de mudar qualquer arquivo e não precisa falhar.\n\n";

/// Bloco de código do roteiro: a linha da abertura e quantas linhas ele tem dentro.
struct CodeBlock {
    line: usize,
    size: usize,
}

/// Erros dos critérios e das subtarefas e, na tarefa do fluxo novo, das decisões e do tamanho dos blocos de código.
pub(crate) fn detail_errors(
    harness: &Harness,
    file: &Path,
    content: &str,
    label_end: &str,
) -> Result<Vec<String>> {
    let mut errors = proof::done_errors(harness, content, label_end)?;
    errors.extend(definition::errors(file, content)?);
    if is_lean(file)? {
        errors.extend(decision_error(content));
        errors.extend(code_errors(harness, file)?);
    }
    Ok(errors)
}

fn decision_error(content: &str) -> Option<String> {
    match markdown_subsection(content, &layout().execution_section, DECISIONS) {
        None => Some(format!("subseção ausente: '### {DECISIONS}'")),
        Some(text) if text.trim().is_empty() => {
            Some(format!("a subseção '{DECISIONS}' está vazia"))
        }
        Some(_) => None,
    }
}

fn code_limit(harness: &Harness) -> Result<usize> {
    let value =
        config_get(&harness.config_file("tasks.yml"), KEY_CODE_MAX_LINES).unwrap_or_default();
    if value.is_empty() {
        return Ok(DEFAULT_CODE_MAX_LINES);
    }
    match value.parse() {
        Ok(limit) => Ok(limit),
        Err(_) => bail!("valor inválido de {KEY_CODE_MAX_LINES} em tasks.yml: '{value}'; use um número inteiro (0 desliga)"),
    }
}

/// Blocos na ordem do texto; o que fica sem fechar conta até o fim.
fn code_blocks(text: &str) -> Vec<CodeBlock> {
    let mut blocks = Vec::new();
    let mut open: Option<CodeBlock> = None;
    for (index, line) in text.lines().enumerate() {
        let fence = line.trim_start().starts_with(FENCE);
        match &mut open {
            Some(_) if fence => blocks.extend(open.take()),
            Some(block) => block.size += 1,
            None if fence => {
                open = Some(CodeBlock {
                    line: index + 1,
                    size: 0,
                })
            }
            None => {}
        }
    }
    blocks.extend(open);
    blocks
}

/// Lê o arquivo do disco para o número da linha ser o que a pessoa vê nele.
fn code_errors(harness: &Harness, file: &Path) -> Result<Vec<String>> {
    let max = code_limit(harness)?;
    if max == 0 {
        return Ok(Vec::new());
    }
    let name = &layout().execution;
    let text = fs::read_to_string(file.join(name))?;
    Ok(code_blocks(&text)
        .into_iter()
        .filter(|block| block.size > max)
        .map(|block| {
            format!(
                "o bloco de código da linha {} do {name} tem {} linhas (máximo: {max}); deixe a regra ou a assinatura em '{DECISIONS}' e tire o código",
                block.line, block.size
            )
        })
        .collect())
}

/// Limites que o brief mostra a quem detalha a tarefa do fluxo novo.
pub(super) fn limits_block(file: &Path) -> Result<&'static str> {
    Ok(if is_lean(file)? { LIMITS } else { "" })
}

/// Regra da divisão em subtarefas; o arquivo único fica sem ela porque recusa a subseção.
pub(super) fn split_block(file: &Path) -> &'static str {
    if is_task_folder(file) {
        SPLIT
    } else {
        ""
    }
}

/// Decisões e arquivos de uma dependência do fluxo novo: o bastante para a próxima tarefa, sem o texto técnico inteiro.
pub(super) fn dependency_context(harness: &Harness, file: &Path) -> Result<Option<String>> {
    if !is_lean(file)? {
        return Ok(None);
    }
    let title = config_get(&harness.config_file("tasks.yml"), "change_subsection")?;
    let execution = fs::read_to_string(file.join(&layout().execution)).unwrap_or_default();
    let content = TaskDoc::at(file).text()?;
    let changes = markdown_subsection(&content, &layout().execution_section, &title);
    let parts = [
        (DECISIONS, task_documents::decisions(&execution)),
        (title.as_str(), changes.map(|text| text.trim().to_string())),
    ];
    let shown: Vec<String> = parts
        .into_iter()
        .filter_map(|(title, text)| text.map(|text| format!("{title}:\n{text}")))
        .collect();
    Ok(Some(shown.join("\n\n")))
}
