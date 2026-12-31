//! vostok task promote: leva a tarefa avulsa a um rascunho de spec (SPEC-108, RF-11, RF-12).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};

use crate::commands::quick::{document, task_ref, PROMOTED_STATUS};
use crate::commands::spec::{self, Specs};
use crate::commands::subtask::definition::SUBTASKS;
use crate::commands::task::{layout, status_of, TaskDoc, Tasks};
use crate::commands::task_detail::is_placeholder_body;
use crate::harness::Harness;
use crate::support::{config_get, config_set, frontmatter_get, markdown_subsection};

const CONTEXT: &str = "## Contexto";
const NOT_FILLED: &str = "Não preenchido na avulsa.";
const STEPS: &str = "Passos";
const RECORD_STEP: &str = "promoção";
const SEQUENCE: &str = "specs";
const FENCE: &str = "```";

struct Words {
    reason: String,
    pedido: String,
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn words(reason: &str, pedido: Option<&str>) -> Result<Words> {
    let reason = one_line(reason);
    if reason.is_empty() {
        bail!("a promoção precisa do porquê em --reason; nada foi criado");
    }
    let pedido = one_line(pedido.unwrap_or_default());
    if pedido.is_empty() {
        bail!("a promoção precisa das palavras do usuário em --pedido; nada foi criado");
    }
    Ok(Words { reason, pedido })
}

fn open(tasks: &Tasks, id: &str) -> Result<PathBuf> {
    if !task_ref::is_quick_id(id) {
        bail!("'{id}' não é uma tarefa avulsa; use o ID QT-NNN; nada foi criado");
    }
    let folder = tasks.find_task(id, id)?;
    let status = status_of(&folder);
    if status == PROMOTED_STATUS || tasks.status.closed(&status) {
        bail!("a {id} está {status}; tarefa concluída, cancelada ou promovida não é promovida; nada foi criado");
    }
    Ok(folder)
}

/// Desce os títulos do texto para baixo dos `###` do rascunho; os blocos de código ficam como estão.
fn demoted(text: &str) -> String {
    let mut in_code = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            if line.trim_start().starts_with(FENCE) {
                in_code = !in_code;
            }
            if !in_code && line.starts_with('#') {
                format!("###{line}")
            } else {
                line.to_string()
            }
        })
        .collect();
    lines.join("\n")
}

fn filled(text: Option<&str>) -> String {
    match text.filter(|text| !text.trim().is_empty() && !is_placeholder_body(text)) {
        Some(text) => demoted(text.trim_matches('\n').trim_end()),
        None => NOT_FILLED.to_string(),
    }
}

fn context_of(tasks: &Tasks, folder: &Path, id: &str, reason: &str) -> Result<String> {
    let readme = fs::read_to_string(folder.join(&layout().readme)).unwrap_or_default();
    let (request, done_when) = document::sections(&readme).ok_or_else(|| {
        anyhow!("o README.md de {id} não tem 'Pedido' e 'Pronto quando'; restaure os títulos; nada foi criado")
    })?;
    let config = tasks.harness.config_file("tasks.yml");
    let setting =
        |key: &str, default: &str| config_get(&config, key).unwrap_or_else(|_| default.to_string());
    let execution = setting("execution_section", "Execução");
    let change = setting("change_subsection", "Mudar");
    let text = TaskDoc::at(folder).text()?;
    let changes = markdown_subsection(&text, &execution, &change);
    let steps = markdown_subsection(&text, &execution, STEPS);
    let subtasks = markdown_subsection(&text, &execution, SUBTASKS);
    let mut parts = vec![
        ("Pedido", Some(request)),
        ("Pronto quando", Some(done_when)),
        ("Mudar", changes.as_deref()),
        (STEPS, steps.as_deref()),
    ];
    if subtasks.is_some() {
        parts.push((SUBTASKS, subtasks.as_deref()));
    }
    let mut context = format!("Promovida da tarefa avulsa {id}. Motivo: {reason}");
    for (title, body) in parts {
        context.push_str(&format!("\n\n### {title}\n\n{}", filled(body)));
    }
    Ok(context)
}

fn with_context(draft: &str, context: &str) -> String {
    let lines: Vec<&str> = draft.lines().collect();
    let Some(start) = lines.iter().position(|line| *line == CONTEXT) else {
        return format!("{}\n\n{CONTEXT}\n\n{context}\n", draft.trim_end());
    };
    let body = &lines[start + 1..];
    let next = body
        .iter()
        .position(|line| line.starts_with("## "))
        .unwrap_or(body.len());
    let before = lines[..=start].join("\n");
    let after = body[next..].join("\n");
    format!(
        "{}\n",
        format!("{before}\n\n{context}\n\n{after}").trim_end()
    )
}

fn write_draft(file: &Path, id: &str, context: &str) -> Result<String> {
    let draft = fs::read_to_string(file)?;
    crate::safe_write::write(file, with_context(&draft, context))?;
    spec::frontmatter_put(file, "promoted_from", id)?;
    frontmatter_get(file, "id")
}

fn mark(tasks: &Tasks, folder: &Path, spec_id: &str, words: &Words) -> Result<()> {
    let detail = format!(
        "{spec_id}; motivo: {}; pedido: {}",
        words.reason, words.pedido
    );
    TaskDoc::at(folder).put("promoted_to", spec_id)?;
    tasks.append_record_row(folder, RECORD_STEP, PROMOTED_STATUS, &detail)?;
    TaskDoc::at(folder).put("status", PROMOTED_STATUS)
}

/// O que volta como era quando a promoção falha no meio.
struct Before {
    sequences: PathBuf,
    sequence: String,
    files: Vec<(PathBuf, Vec<u8>)>,
}

impl Before {
    fn read(tasks: &Tasks, folder: &Path) -> Result<Self> {
        let sequences = tasks.harness.config_file("sequences.yml");
        let layout = layout();
        let files = [&layout.state, &layout.record, &layout.readme]
            .into_iter()
            .map(|name| folder.join(name))
            .map(|path| fs::read(&path).map(|content| (path, content)))
            .collect::<std::io::Result<_>>()?;
        Ok(Self {
            sequence: config_get(&sequences, SEQUENCE)?,
            sequences,
            files,
        })
    }

    fn restore(&self, draft: &Path) -> Result<()> {
        fs::remove_file(draft)?;
        config_set(&self.sequences, SEQUENCE, &self.sequence)?;
        for (path, content) in &self.files {
            crate::safe_write::write(path, content)?;
        }
        Ok(())
    }
}

fn create_and_mark(tasks: &Tasks, folder: &Path, context: &str, words: &Words) -> Result<String> {
    let title = TaskDoc::at(folder).get("title")?;
    let before = Before::read(tasks, folder)?;
    let specs = Specs {
        harness: tasks.harness.clone(),
    };
    let draft = spec::create_new(&specs, title)?;
    let promoted = write_draft(&draft, &task_ref::spec_of(folder), context)
        .and_then(|spec_id| mark(tasks, folder, &spec_id, words).map(|()| spec_id));
    if promoted.is_err() {
        before.restore(&draft).with_context(|| {
            format!(
                "a promoção falhou e não foi desfeita por inteiro; confira {}",
                draft.display()
            )
        })?;
    }
    promoted.context("a promoção falhou: o rascunho foi removido e nada mudou")
}

pub(crate) fn run(id: &str, reason: &str, pedido: Option<&str>) -> Result<()> {
    let words = words(reason, pedido)?;
    let tasks = Tasks::new(Harness::from_current_dir()?)?;
    let folder = open(&tasks, id)?;
    let context = context_of(&tasks, &folder, id, &words.reason)?;
    let spec_id = create_and_mark(&tasks, &folder, &context, &words)?;
    println!("Promovida: {id} → {spec_id}");
    crate::commands::cycle::announce(&format!(
        "refinar o rascunho da {spec_id} com a skill refine-spec"
    ));
    Ok(())
}
