//! Briefing do subagente (`vostok task brief`): regras, persona, roteiro e tarefa, em partes
//! quando passa do teto de saída.

use std::fs;

use anyhow::{bail, Result};

use super::{markdown_section, status_of, trim_newlines, TaskDoc, Tasks};
use crate::commands::quick::task_ref;
use crate::commands::story::brief as story_brief;
use crate::commands::subtask::{card, out, status::TaskStage, store};
use crate::output_budget::{print_parts, Parts};

/// Roteiro fixo do briefing; `<SPEC_ID>` e `<TASK_ID>` são trocados pelos IDs da tarefa.
const BRIEF_ROUTE: &str = "1. Confira no registro abaixo a linha `baseline` e não mude nada sem ela.
2. Leia os arquivos de \"Ler\" por busca e trecho (`grep -n`, `sed -n`), nunca inteiro um arquivo com mais de 400 linhas.
3. Implemente primeiro os testes pedidos e confirme que falham.
4. Siga os \"Passos\", mudando só os arquivos de \"Mudar\".
5. Grave em `vostok/work/tasks/<SPEC_ID>/<TASK_ID>/frases.json` uma frase em linguagem simples por trecho da diff, dizendo o que ele muda: `{\"<arquivo>\": {\"@@ -a,b +c,d @@\": \"frase\"}}`, chave sem o texto depois do segundo `@@`. Trechos, na raiz do projeto: `git diff --no-color --no-ext-diff --no-textconv --no-renames <baseline_commit> -- <arquivo>` (`baseline_commit` do estado da tarefa); fora do git, `git diff --no-color --no-ext-diff --no-textconv --no-index -- /dev/null <arquivo>`.
6. Verifique com `vostok task check <SPEC_ID> <TASK_ID>` até passar.
7. Sem commit, sem stage, sem `vostok task tests|regression|evidence|finish` (nem `vostok task evidence <SPEC_ID> <TASK_ID> --antecipada`, que é do Coordenador depois da onda), sem ler segredos.
8. Se um passo exigir algo fora da tarefa, pare e devolva a pergunta.
9. Devolva um bloco de até 5 linhas: `Resultado:`, `Arquivos:`, `Verificação:` (a última linha do `vostok task check`), `Em aberto:`.
";

/// Itens fixos de `# Regras` do briefing, antes dos `rules/...` da entrada `execute-task`.
const BRIEF_RULES: [&str; 3] = [
    "rules/agent/boundaries.md",
    "rules/project/security.md",
    "rules/project/language.md",
];

impl Tasks {
    /// Briefing do subagente: regras, persona, roteiro e tarefa com o registro de execução.
    pub(super) fn brief(&self, spec: &str, task: &str, parte: Option<u32>) -> Result<()> {
        let file = self.find_task(spec, task)?;
        let ids = task_ref::joined(spec, task, " ");
        let status = status_of(&file);
        let has_baseline = self.evidence_dir(&file)?.join("baseline").is_dir();
        if status == self.status.queued {
            bail!("a tarefa {task} está na fila; execute antes: vostok task begin {ids}");
        }
        if status != self.status.in_progress || !has_baseline {
            let hint = if has_baseline {
                String::new()
            } else {
                format!("; execute: vostok task baseline {ids}")
            };
            bail!("a tarefa {task} está com status '{status}'; o briefing só sai para tarefa '{}' com baseline coletado{hint}", self.status.in_progress);
        }
        let root = &self.harness.root;
        let map = fs::read_to_string(self.harness.config_file("context.yml"))?;
        let mut rules: Vec<String> = BRIEF_RULES.iter().map(|rule| rule.to_string()).collect();
        for entry in crate::commands::context::skill_entries(&map, "execute-task") {
            if entry.starts_with("rules/") && !rules.contains(&entry) {
                rules.push(entry);
            }
        }
        let mut text = String::from("# Regras\n");
        let mut sections = Vec::new();
        for rule in &rules {
            match fs::read_to_string(root.join(rule)) {
                Ok(content) => text.push_str(&format!("\n{}\n", content.trim_end())),
                Err(_) => eprintln!("Aviso: '{rule}' não encontrado em {}", root.display()),
            }
        }
        let persona = match TaskDoc::at(&file)
            .get("persona")
            .unwrap_or_default()
            .as_str()
        {
            "" | "-" | "null" => "desenvolvedor".to_string(),
            persona => persona.to_string(),
        };
        sections.push(std::mem::replace(&mut text, String::from("\n# Persona\n")));
        let persona_file = format!("personas/{persona}.md");
        match fs::read_to_string(root.join(&persona_file)) {
            Ok(content) => text.push_str(&format!("\n{}\n", content.trim_end())),
            Err(_) => eprintln!(
                "Aviso: '{persona_file}' não encontrado em {}",
                root.display()
            ),
        }
        let route = BRIEF_ROUTE
            .replace("<SPEC_ID>/<TASK_ID>", &task_ref::joined(spec, task, "/"))
            .replace("<SPEC_ID> <TASK_ID>", &ids);
        sections.push(text);
        sections.push(format!("\n# Roteiro\n\n{route}\n"));
        if let Some(story) = story_brief::block(&self.harness, spec, task)? {
            sections.push(format!("# História\n\n{story}\n\n"));
        }
        let subtasks = store::load(&file)?;
        let mut detail = self.load_text(spec, task)?;
        if store::next(&subtasks).is_some() {
            detail = card::without_steps(&detail);
        }
        sections.push(format!("# Tarefa\n\n{detail}"));
        let record = self.cfg("record_section")?;
        if let Some(section) = markdown_section(&TaskDoc::at(&file).text()?, &record) {
            sections.push(format!("\n## {record}\n{}\n", trim_newlines(&section)));
        }
        if let Some(block) =
            out::brief_block(&subtasks, &out::Ids::new(spec, task), TaskStage::Running)
        {
            sections.push(format!("\n{block}"));
        }
        print_parts(
            &Parts {
                title: &format!("# Briefing da {}", task_ref::joined(task, spec, " da ")),
                blocks: &sections,
                command: &format!("vostok task brief {ids}"),
            },
            parte,
        )
    }
}
