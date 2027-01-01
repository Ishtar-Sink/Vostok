//! Bloco "Sob o aval" do context load: uma linha por aval ativo e as instruções comuns às skills (TASK-05).

use std::fs;

use super::record::{Level, Record, Target};
use super::{level_story, rule, store};
use crate::commands::quick::task_ref::{is_quick_id, joined};
use crate::commands::{project, spec, task};
use crate::harness::Harness;
use crate::support::config_get;

const TITLE: &str = "# Sob o aval";
const ETAPA_MARK: &str = "{etapa}";
const ETAPA_UNKNOWN: &str = "<skill>";
const BOUNDARY: &str = "O aval vale só para a {id}; qualquer outro item segue os portões normais e o agente pergunta antes de agir nele.";

const INSTRUCTIONS: &str = r#"Cada aval acima vale só para o item citado na linha. Nas skills com a seção "Sob o aval", siga os itens abaixo; <SPEC_ID> é a spec que a skill toca: a própria spec no aval de spec, a spec da tarefa no aval de tarefa e a spec filha no aval de projeto. Sem este bloco, não há aval ativo, e a skill segue como nas regras dela.

1. Antes de seguir sem o pedido ou a resposta do usuário, execute `vostok spec autonomy status <SPEC_ID>` com o ID da spec que esta skill toca, nunca o de outra spec achada na fila ou na lista de candidatas. Só o código 0 libera. Com o código 1 ou com o aviso de que a regra mudou, pergunte como hoje, com o template `question`. O aval de outra spec nunca conta, nem o da spec que estava em condução.
2. Com o código 0, confira para a decisão cada checagem de `config/autonomy.yml`. Com todas verdadeiras, registre a decisão antes de agir, com `vostok decision log <SPEC_ID> "<decisão>" --checks <checagens> --etapa {etapa} --fonte "<fonte>"`, e siga sem perguntar. A fonte é o ID da spec, da regra ou da memória que sustenta a decisão, ou a citação da mensagem do usuário (C1). Numa decisão com efeito externo, acrescente `--efeito <efeito>`, com o nome do efeito em `external_effects`. Com alguma falsa, pergunte como hoje, com o template `question`. A recusa do `decision log` (fonte ausente, efeito desligado, validação da etapa falhando ou limite de decisões atingido) vale como checagem falsa: não siga e pergunte.
3. Depois de mudar o status da spec, execute de novo `vostok spec autonomy status <SPEC_ID>`. Com o código 1, a spec chegou ao `ate` ou o aval foi revogado: **PARE** e responda com o relatório das decisões.
4. Diante de trabalho de outra spec (uma spec criada durante a condução, a próxima da fila ou uma dependência), **PARE** e pergunte com o template `question`, sem começar nenhuma ação nela: o aval vale só para a spec que o recebeu.
5. Pedido do usuário para parar: execute `vostok spec autonomy revoke <SPEC_ID> --motivo "<palavras do usuário>"` e siga sem o aval.
6. Achado do revisor com "Muda o escopo" igual a `sim`: tente cumprir o critério da spec ajustando só as tarefas (ou o plano, antes de elas existirem), nunca a spec, e registre o ajuste como decisão. Se a saída exigir mudar a spec, **PARE** e pergunte com o template `question`: sob o aval, a spec nunca muda sem o usuário.
7. O relatório das decisões lista cada linha de `work/decisoes/<SPEC_ID>.md`, com as checagens, a fonte, os commits feitos sob o aval e o que ficou pendente.
8. Na condução, aprovar, finalizar e commitar são do `vostok conduct run <ID>`: a CLI confere o aval, registra as decisões em `work/decisoes/` e commita, inclusive a última onda. Não registre de novo com `decision log` o que o comando fez nem commite esses arquivos por outro caminho, salvo quando a linha `Próximo:` dele pedir."#;

const QUICK_NOTE: &str = "Na tarefa avulsa, <SPEC_ID> é o próprio QT-NNN: confira o aval com `vostok conduct status QT-NNN` e revogue com `vostok conduct revoke QT-NNN`; os comandos `vostok spec autonomy` não a aceitam.";

type Entry = (Level, String, String);

/// Bloco com uma linha por aval ativo e as instruções comuns; `None` sem aval ativo.
pub fn render(harness: &Harness, skill: Option<&str>) -> Option<String> {
    let entries = active(harness);
    if entries.is_empty() {
        return None;
    }
    let has_quick = entries.iter().any(|(_, id, _)| is_quick_id(id));
    let mut block = format!("\n{TITLE}\n\n");
    for (_, _, line) in entries {
        block.push_str(&line);
        block.push('\n');
    }
    block.push('\n');
    block.push_str(&INSTRUCTIONS.replace(ETAPA_MARK, skill.unwrap_or(ETAPA_UNKNOWN)));
    if has_quick {
        block.push_str(&format!("\n\n{QUICK_NOTE}"));
    }
    Some(block)
}

/// IDs dos itens com aval ativo, na ordem projeto, spec, história, tarefa.
pub fn active_ids(harness: &Harness) -> Vec<String> {
    active(harness).into_iter().map(|(_, id, _)| id).collect()
}

fn rank(level: Level) -> u8 {
    match level {
        Level::Project => 0,
        Level::Spec => 1,
        Level::Story => 2,
        Level::Task => 3,
    }
}

fn active(harness: &Harness) -> Vec<Entry> {
    let mut entries = spec_lines(harness);
    entries.extend(project_lines(harness));
    entries.extend(task_lines(harness));
    entries.sort_by(|a, b| (rank(a.0), &a.1).cmp(&(rank(b.0), &b.1)));
    entries
}

fn boundary(id: &str) -> String {
    BOUNDARY.replace("{id}", id)
}

fn spec_lines(harness: &Harness) -> Vec<Entry> {
    spec::active_autonomies(harness)
        .into_iter()
        .map(|(id, autonomy, decisions)| {
            let line = format!(
                "- {id}: nível spec, desde {}, até {}, dado em {}. Decisões registradas: {decisions}. {} Confira com `vostok spec autonomy status {id}`.",
                autonomy.desde,
                autonomy.ate,
                autonomy.data,
                boundary(&id)
            );
            (Level::Spec, id, line)
        })
        .collect()
}

fn project_lines(harness: &Harness) -> Vec<Entry> {
    project::project_ids(harness)
        .into_iter()
        .filter_map(|id| record_line(harness, Target::Project(id)))
        .collect()
}

fn task_lines(harness: &Harness) -> Vec<Entry> {
    task_targets(harness)
        .into_iter()
        .filter_map(|target| record_line(harness, target))
        .collect()
}

fn sorted_entries(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let Ok(read) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<_> = read.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    paths
}

/// Histórias, tarefas em pasta e em arquivo único de cada spec, e as avulsas, sem ler o aval.
fn task_targets(harness: &Harness) -> Vec<Target> {
    task::init_layout(harness);
    let (Ok(root), Ok(prefix)) = (
        harness.path("tasks"),
        config_get(&harness.config_file("tasks.yml"), "id.prefix"),
    ) else {
        return Vec::new();
    };
    let file_prefix = format!("{prefix}-");
    let mut targets = Vec::new();
    for spec_dir in sorted_entries(&root)
        .into_iter()
        .filter(|path| path.is_dir())
    {
        let spec = name_of(&spec_dir);
        if is_quick_id(&spec) {
            targets.push(Target::Task {
                spec: spec.clone(),
                task: spec,
            });
            continue;
        }
        targets.extend(level_story::targets(harness, &spec));
        for path in sorted_entries(&spec_dir) {
            let name = name_of(&path);
            let task = match path.is_dir() && task::is_task_folder(&path) {
                true => name,
                false => match name.strip_suffix(".md") {
                    Some(id) if path.is_file() && name.starts_with(&file_prefix) => id.to_string(),
                    _ => continue,
                },
            };
            targets.push(Target::Task {
                spec: spec.clone(),
                task,
            });
        }
    }
    targets
}

fn name_of(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn record_line(harness: &Harness, target: Target) -> Option<Entry> {
    let level = target.level();
    let id = target.id();
    let label = level_label(level);
    let line = match store::load(harness, &target) {
        Ok(Some(record)) if is_active(harness, &record) => format!(
            "- {id}: nível {label}, desde {}, até {}, dado em {}. {} Confira com `{}`.",
            record.desde,
            record.ate,
            record.data,
            boundary(&id),
            check_command(&target)
        ),
        Ok(_) => return None,
        Err(error) => format!(
            "- {id}: nível {label}, aval ilegível ({error:#}). Não libera nada: pergunte ao usuário com o template `question`."
        ),
    };
    Some((level, id, line))
}

/// O aval vale: não foi revogado e a regra gravada ainda é a de hoje (o projeto não grava regra).
fn is_active(harness: &Harness, record: &Record) -> bool {
    if record.is_revoked() {
        return false;
    }
    let project_without_rule = record.target.level() == Level::Project && record.regra.is_empty();
    project_without_rule || rule::matches(harness, &record.regra)
}

fn level_label(level: Level) -> &'static str {
    match level {
        Level::Project => "projeto",
        Level::Spec => "spec",
        Level::Story => "história",
        Level::Task => "tarefa",
    }
}

fn check_command(target: &Target) -> String {
    match target {
        Target::Project(_) => "vostok spec autonomy status <SPEC_ID>".to_string(),
        Target::Spec(id) => format!("vostok spec autonomy status {id}"),
        Target::Story { spec, story } => {
            format!("vostok conduct status {}", joined(spec, story, "/"))
        }
        Target::Task { spec, task } => {
            format!("vostok conduct status {}", joined(spec, task, "/"))
        }
    }
}
