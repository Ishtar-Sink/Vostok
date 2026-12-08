//! Comandos `task`: tarefas: aprovação, ajuste, execução e conclusão.
//! Reproduzem `load-task.sh`, `check-done.sh`, `approve-task.sh`, `adjust-task.sh`, `execute-task.sh`
//! e `finish-task.sh`, com as mesmas mensagens, recusas e códigos de saída (SPEC-005, RN-03).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Context, Result};
use clap::Subcommand;

use crate::commands::loops::{self, Counters, Loop, Observation, Scope, Signal, Target};
use crate::commands::rehearsal::{self, Finding, Record, Recorded};
use crate::evidence_reuse::{self, Entry, InputStamp, ReuseIndex};
use crate::harness::Harness;
use crate::models;
use crate::support::{
    condition_near, config_get, config_list, containing_line, evidence_subitem,
    evidence_subitem_errors, excerpt_holding, find_lines, frontmatter_get, frontmatter_lines,
    frontmatter_set, is_indented, markdown_section, markdown_subsection, render, sha256_hex,
    snippets_of, template_leftovers, unsearchable, yaml_escape, EvidenceFields,
    EVIDENCE_PROOF_FIELD, EVIDENCE_SHOWS_FIELD,
};

#[derive(Debug, Subcommand)]
pub enum TaskCommand {
    /// Imprime a seção de execução da tarefa.
    Load {
        spec_id: Option<String>,
        task_id: Option<String>,
        /// Imprime só um arquivo da tarefa: execucao, verificacao, criterios, executivo ou tecnico.
        #[arg(long)]
        part: Option<String>,
    },
    /// Imprime as tabelas das tarefas e das ondas de uma spec.
    Status { spec_id: Option<String> },
    /// Lista o estado das conferências das tarefas de uma spec.
    Reviews { ids: Vec<String> },
    /// Confere os critérios de conclusão.
    CheckDone {
        spec_id: Option<String>,
        task_id: Option<String>,
    },
    /// Marca critérios de conclusão comprovados, pelo número.
    MarkCriteria {
        spec_id: Option<String>,
        task_id: Option<String>,
        numbers: Vec<usize>,
    },
    /// Aprovação de tarefas.
    #[command(subcommand)]
    Approve(ApproveCommand),
    /// Ajustes de uma tarefa.
    #[command(subcommand)]
    Adjust(AdjustCommand),
    /// Muda as tarefas que precisam estar concluídas antes de esta fechar.
    #[command(subcommand, name = "closes-after")]
    ClosesAfter(ClosesAfterCommand),
    /// Muda as dependências de uma tarefa em execução, a pedido do usuário.
    #[command(subcommand)]
    Depends(DependsCommand),
    /// Muda título, descrição, rótulos, modelo ou tipo, sem nova aprovação.
    Set {
        spec_id: Option<String>,
        task_id: Option<String>,
        #[arg(long, allow_hyphen_values = true)]
        titulo: Option<String>,
        #[arg(long, allow_hyphen_values = true)]
        descricao: Option<String>,
        #[arg(long)]
        rotulos: Option<String>,
        #[arg(long)]
        modelo: Option<String>,
        #[arg(long)]
        tipo: Option<String>,
        #[arg(
            long,
            value_name = "ARQUIVO",
            conflicts_with_all = ["task_id", "titulo", "descricao", "rotulos", "modelo", "tipo"]
        )]
        de: Option<PathBuf>,
    },
    /// Inicia a execução.
    Start {
        spec_id: Option<String>,
        task_id: Option<String>,
        /// Modelo escolhido pelo Coordenador, gravado no registro de execução.
        #[arg(long, value_name = "MODELO")]
        model: Option<String>,
        /// Deixa a tarefa na fila, à espera do vostok task begin (onda com subagentes).
        #[arg(long)]
        fila: bool,
        /// Roda todos os comandos das evidências, sem copiar do índice de reaproveitamento.
        #[arg(long = "sem-reaproveitar")]
        sem_reaproveitar: bool,
    },
    /// Tira a tarefa da fila e a põe em execução.
    Begin {
        spec_id: Option<String>,
        task_id: Option<String>,
    },
    /// Coleta o baseline.
    Baseline {
        spec_id: Option<String>,
        task_id: Option<String>,
        /// Recoleta o baseline de uma tarefa em execução, com a decisão do usuário em --motivo.
        #[arg(long)]
        recoletar: bool,
        /// Motivo da recoleta, nas palavras do usuário.
        #[arg(
            long,
            value_name = "MOTIVO",
            allow_hyphen_values = true,
            requires = "recoletar"
        )]
        motivo: Option<String>,
        /// Roda todos os comandos das evidências, sem copiar do índice de reaproveitamento.
        #[arg(long = "sem-reaproveitar")]
        sem_reaproveitar: bool,
    },
    /// Imprime o briefing do subagente.
    Brief {
        spec_id: Option<String>,
        task_id: Option<String>,
    },
    /// Converte as tarefas da spec para o formato de pasta.
    Migrate { spec_id: Option<String> },
    /// Imprime o material para escrever o executivo e o técnico da tarefa.
    Describe {
        spec_id: Option<String>,
        task_id: Option<String>,
    },
    /// Executa a verificação sem registrar.
    Check {
        spec_id: Option<String>,
        task_id: Option<String>,
    },
    /// Executa a verificação.
    Tests {
        spec_id: Option<String>,
        task_id: Option<String>,
        /// Roda a Verificação mesmo com rodada válida.
        #[arg(long)]
        forcar: bool,
    },
    /// Compara com o baseline.
    Regression {
        spec_id: Option<String>,
        task_id: Option<String>,
    },
    /// Grava as evidências.
    Evidence {
        spec_id: Option<String>,
        task_id: Option<String>,
        /// Evidência conferida pelo usuário, de qualquer tipo, pelo ID (EV-NN) ou pelo arquivo relativo à pasta de evidências da tarefa.
        #[arg(long, value_name = "EV-NN|ARQUIVO")]
        reviewed: Vec<String>,
        /// Evidência rejeitada pelo usuário, pelo ID (EV-NN) ou pelo arquivo; exige --motivo e devolve a tarefa para in_progress, sem bloquear.
        #[arg(long, value_name = "EV-NN|ARQUIVO")]
        rejected: Option<String>,
        /// Retira a conferência ou a recusa de uma evidência, pelo ID (EV-NN) ou pelo arquivo; exige --motivo, sem ajuste nem retomada.
        #[arg(long, value_name = "EV-NN|ARQUIVO", conflicts_with_all = ["reviewed", "rejected", "antecipada"])]
        undo: Option<String>,
        /// Motivo da rejeição ou da retirada (obrigatório) ou aval da conferência (opcional), nas palavras do usuário.
        #[arg(long, value_name = "MOTIVO", allow_hyphen_values = true)]
        motivo: Option<String>,
        /// Origem da conferência: só autonoma, registrada pelo Coordenador sob o aval da própria spec com evidence_review: coordenador.
        #[arg(long, value_name = "ORIGEM", requires = "reviewed", conflicts_with_all = ["rejected", "undo", "antecipada"])]
        origem: Option<String>,
        /// Gera as evidências no fim da execução, sem mudar status nem resultados.
        #[arg(long, conflicts_with_all = ["reviewed", "rejected"])]
        antecipada: bool,
        /// Roda todos os comandos das evidências, sem copiar do índice de reaproveitamento.
        #[arg(long = "sem-reaproveitar")]
        sem_reaproveitar: bool,
    },
    /// Conclui a tarefa.
    Finish {
        spec_id: Option<String>,
        task_id: Option<String>,
    },
    /// Retoma uma tarefa bloqueada com a decisão do usuário.
    Resume {
        spec_id: Option<String>,
        task_id: Option<String>,
        #[arg(allow_hyphen_values = true)]
        decision: Option<String>,
        /// Números dos comandos da regressão cuja diferença o usuário aceitou (ex.: 1,2).
        #[arg(long, value_name = "N[,N...]")]
        accept_regression: Option<String>,
    },
    /// Persiste as evidências no projeto, sanitizadas, com o guia de interpretação.
    Persist {
        spec_id: Option<String>,
        task_id: Option<String>,
        /// Arquivo com dado sensível a redigir na cópia, relativo à pasta de evidências da tarefa.
        #[arg(long, value_name = "ARQUIVO")]
        redact: Vec<String>,
        /// Arquivo que não é copiado, por decisão do usuário.
        #[arg(long, value_name = "ARQUIVO")]
        exclude: Vec<String>,
        /// Arquivo com dado sensível copiado como está, por decisão do usuário.
        #[arg(long, value_name = "ARQUIVO")]
        accept: Vec<String>,
        /// Binário revisado, com quem revisou: agente ou usuário.
        #[arg(long, value_name = "ARQUIVO=QUEM")]
        reviewed: Vec<String>,
    },
    /// Reaproveita prints e vídeos de outras tarefas como baseline, com a decisão do usuário.
    #[command(subcommand)]
    Reuse(ReuseCommand),
    /// Ensaia as tarefas antes da revisão: roda Baseline, evidências e Verificação uma vez e aponta os achados.
    Rehearse {
        spec_id: Option<String>,
        task_ids: Vec<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum AdjustCommand {
    /// Registra edições feitas à mão.
    RecordManual {
        spec_id: Option<String>,
        task_id: Option<String>,
    },
    /// Valida, sem alterar nada.
    Validate {
        spec_id: Option<String>,
        task_id: Option<String>,
    },
    /// Registra o ajuste no histórico.
    Record {
        spec_id: Option<String>,
        task_id: Option<String>,
        #[arg(allow_hyphen_values = true)]
        summary: Option<String>,
        /// Ajuste aplicado a partir da revisão (origem revisor).
        #[arg(long)]
        revisor: bool,
        /// Ajuste aplicado a partir do ensaio (origem ensaio).
        #[arg(long, conflicts_with = "revisor")]
        ensaio: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum ClosesAfterCommand {
    /// Acrescenta uma tarefa que precisa estar concluída antes.
    Add {
        spec_id: Option<String>,
        task_id: Option<String>,
        target: Option<String>,
        #[arg(long = "motivo", allow_hyphen_values = true)]
        reason: Option<String>,
    },
    /// Tira uma tarefa da espera.
    Remove {
        spec_id: Option<String>,
        task_id: Option<String>,
        target: Option<String>,
        #[arg(long = "motivo", allow_hyphen_values = true)]
        reason: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum DependsCommand {
    /// Acrescenta uma dependência.
    Add {
        spec_id: Option<String>,
        task_id: Option<String>,
        dependency: Option<String>,
        #[arg(long = "motivo", allow_hyphen_values = true)]
        reason: Option<String>,
    },
    /// Tira uma dependência.
    Remove {
        spec_id: Option<String>,
        task_id: Option<String>,
        dependency: Option<String>,
        #[arg(long = "motivo", allow_hyphen_values = true)]
        reason: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum ApproveCommand {
    /// Lista as tarefas que podem ser aprovadas.
    Validate {
        spec_id: Option<String>,
        task_ids: Vec<String>,
        #[arg(long)]
        all: bool,
    },
    /// Aprova as tarefas, todas ou nenhuma.
    Approve {
        spec_id: Option<String>,
        task_ids: Vec<String>,
        #[arg(long)]
        all: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum ReuseCommand {
    /// Lista os prints e vídeos do índice com o mesmo comando das evidências da spec.
    Candidates { spec_id: Option<String> },
    /// Copia uma evidência do índice para o baseline da tarefa, com a decisão do usuário em --motivo.
    Apply {
        spec_id: Option<String>,
        task_id: Option<String>,
        file: Option<String>,
        #[arg(long = "de", num_args = 3, value_names = ["SPEC", "TASK", "EV-NN"])]
        de: Vec<String>,
        #[arg(long, value_name = "MOTIVO", allow_hyphen_values = true)]
        motivo: Option<String>,
    },
}

const REUSE_USAGE: &str = "Uso: vostok task reuse candidates <SPEC_ID> | apply <SPEC_ID> <TASK_ID> <arquivo> --de <SPEC> <TASK> <EV-NN> --motivo \"decisão\"";
const REHEARSE_USAGE: &str = "Uso: vostok task rehearse <SPEC_ID> [<TASK_ID>...]";
const BRIEF_USAGE: &str = "Uso: vostok task brief|check <SPEC_ID> <TASK_ID>";
const DESCRIBE_USAGE: &str = "Uso: vostok task describe <SPEC_ID> <TASK_ID>";
const MIGRATE_USAGE: &str = "Uso: vostok task migrate <SPEC_ID>";
const LOAD_USAGE: &str = "Uso: vostok task load <SPEC_ID> <TASK_ID>";
const CHECK_DONE_USAGE: &str = "Uso: vostok task check-done <SPEC_ID> <TASK_ID>";
const MARK_CRITERIA_USAGE: &str = "Uso: vostok task mark-criteria <SPEC_ID> <TASK_ID> <N...>";
const APPROVE_USAGE: &str =
    "Uso: vostok task approve validate|approve <SPEC_ID> <TASK_ID ...>|--all";
const ADJUST_USAGE: &str = "Uso: vostok task adjust record-manual <SPEC_ID> <TASK_ID> | validate <SPEC_ID> <TASK_ID> | record <SPEC_ID> <TASK_ID> \"resumo\"";
const BLOCKED_BY_PREFIX: &str = "- **Bloqueada por:** ";
const WAITING_ON_FIELD: &str = "waiting_on";
const WAITING_REASON_FIELD: &str = "waiting_reason";
const DEPENDS_USAGE: &str =
    "Uso: vostok task depends add|remove <SPEC_ID> <TASK_ID> <DEPENDENCIA> --motivo \"texto\"";
const SET_USAGE: &str = "Uso: vostok task set <SPEC_ID> <TASK_ID> [--titulo \"...\"] [--descricao \"...\"] [--rotulos \"a,b\"] [--modelo m] [--tipo t] | <SPEC_ID> --de <arquivo>";
/// Chaves aceitas no arquivo do lote do `vostok task set`.
const SET_BATCH_KEYS: [&str; 5] = ["titulo", "descricao", "rotulos", "modelo", "tipo"];
const CLOSES_AFTER_USAGE: &str =
    "Uso: vostok task closes-after add|remove <SPEC_ID> <TASK_ID> <TAREFA> --motivo \"texto\"";
const REVIEWS_USAGE: &str = "Uso: vostok task reviews [SPEC_ID] [TASK_ID...]";
const STATUS_USAGE: &str = "Uso: vostok task status <SPEC_ID>";
const EXECUTE_USAGE: &str = "Uso: vostok task start|baseline <SPEC_ID> <TASK_ID>";
const FINISH_USAGE: &str = "Uso: vostok task tests|regression|evidence|finish <SPEC_ID> <TASK_ID> | vostok task evidence <SPEC_ID> <TASK_ID> [--reviewed <ARQUIVO>]... [--origem autonoma] [--rejected <ARQUIVO> --motivo \"motivo\"] | vostok task resume <SPEC_ID> <TASK_ID> [--accept-regression <N[,N...]>] \"decisão\"";

/// Aceites de diferença de regressão, em `validation/regression/`: uma linha por aceite, com número,
/// SHA-256 da saída aceita, data, comando, decisão e código de saída aceito, separados por tabulação.
/// Linhas antigas, sem o código de saída, valem pelo hash.
const ACCEPTED_FILE: &str = "accepted";

const PERSIST_USAGE: &str = "Uso: vostok task persist <SPEC_ID> <TASK_ID> [--redact|--exclude|--accept <ARQUIVO>]... [--reviewed <ARQUIVO>=<agente|usuário>]...";
const PERSIST_TEMPLATE: &str = "task/persist-readme.md";
const PERSIST_ENTRY_MARKER: &str = "<!-- entrada -->\n";
const PERSIST_TRECHO_LABEL: &str = "- **Trecho que prova:** ";
const PERSIST_REVIEW_LABEL: &str = "- **Revisão:** ";
const REVIEWERS: [&str; 2] = ["agente", "usuário"];

/// Ações aceitas em "Mudar", as mesmas dos componentes afetados da spec.
const COMPONENT_ACTIONS: [&str; 3] = ["criar", "alterar", "remover"];
const CREATE_ACTION: &str = "criar";
const ALTER_ACTION: &str = "alterar";

/// Trap da "Verificação": registra o comando que falhou, já que muitos comandos de teste falham sem
/// imprimir nada.
const VERIFY_TRAP: &str = "trap 'echo \"comando com falha (código $?): $BASH_COMMAND\"' ERR";

/// Rótulo e tipo de evidência da verificação para projetos sem as chaves em `config/tasks.yml`.
const DEFAULT_VERIFY_LABEL: &str = "# evidência:";
const DEFAULT_EVIDENCE_FROM_VERIFY: &str = "automática, da verificação";
const DEFAULT_EVIDENCE_DIFF: &str = "diff";
const DEFAULT_EVIDENCE_EXPECT: &str = "Espera";
pub(super) const EVIDENCE_REQUIRES: &str = "Requer";
pub(super) const EVIDENCE_TIMEOUT: &str = "Tempo-limite";
pub(super) const EVIDENCE_DEPENDS: &str = "Depende";
const DEFAULT_EVIDENCE_BASELINE_TIMEOUT: u64 = 120;
/// Código gravado para uma evidência interrompida pelo tempo-limite, o mesmo do `timeout`.
const TIMEOUT_EXIT: i32 = 124;
const NOT_EXECUTED: &str = "não executada:";
/// Pasta da tarefa com as cópias do índice escolhidas pelo usuário antes do baseline (SPEC-075).
const REUSED_BASELINE_DIR: &str = "baseline-reaproveitado";
/// Subpasta do baseline das evidências quando `evidence_baseline_dir` não está configurado.
const DEFAULT_EVIDENCE_BASELINE_DIR: &str = "evidence";
const DEFAULT_EVIDENCE_PRINT: &str = "print";
const EXPECTED_CHANGE_MARK: &str = "(muda)";
const DEFAULT_REGRESSION_ALERT: [&str; 4] = ["FAILED", "error", "warning", "panicked"];
/// Extensões de "Mudar" que fazem da tarefa uma tarefa com interface, como na `approve-plan`.
const INTERFACE_EXTENSIONS: [&str; 7] =
    [".html", ".css", ".scss", ".tsx", ".jsx", ".vue", ".svelte"];
/// Extensões de imagem aceitas como print manual.
const IMAGE_EXTENSIONS: [&str; 5] = [".png", ".jpg", ".jpeg", ".webp", ".gif"];
/// Primeiras palavras de um comando que só lê arquivos: como evidência, não comprovam comportamento.
const READING_COMMANDS: [&str; 6] = ["grep", "sed", "cat", "head", "tail", "awk"];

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

pub fn run(command: TaskCommand) -> Result<()> {
    let tasks = Tasks::new(Harness::from_current_dir()?)?;
    match command {
        TaskCommand::ClosesAfter(command) => tasks.run_closes_after(command),
        TaskCommand::Depends(command) => tasks.run_depends(command),
        TaskCommand::Set {
            spec_id,
            task_id,
            titulo,
            descricao,
            rotulos,
            modelo,
            tipo,
            de,
        } => {
            let fields = TrivialFields {
                title: titulo,
                description: descricao,
                labels: rotulos.as_deref().map(label_list),
                model: modelo,
                kind: tipo,
            };
            tasks.run_set(spec_id, task_id, fields, de)
        }
        TaskCommand::Load {
            spec_id,
            task_id,
            part,
        } => {
            let (spec, task) = filled(spec_id, task_id, LOAD_USAGE)?;
            match part {
                Some(part) => tasks.load_part(&spec, &task, &part),
                None => tasks.load(&spec, &task),
            }
        }
        TaskCommand::Status { spec_id } => {
            let spec = spec_id
                .filter(|spec| !spec.is_empty())
                .ok_or_else(|| usage(STATUS_USAGE))?;
            print!("{}", tasks.status_report(&spec)?);
            Ok(())
        }
        TaskCommand::Reviews { ids } => tasks.run_reviews(&ids),
        TaskCommand::MarkCriteria {
            spec_id,
            task_id,
            numbers,
        } => {
            let (spec, task) = filled(spec_id, task_id, MARK_CRITERIA_USAGE)?;
            if numbers.is_empty() {
                return Err(usage(MARK_CRITERIA_USAGE));
            }
            tasks.mark_criteria(&spec, &task, &numbers)
        }
        TaskCommand::CheckDone { spec_id, task_id } => {
            let (spec, task) = filled(spec_id, task_id, CHECK_DONE_USAGE)?;
            println!("{}", tasks.check_done(&spec, &task)?);
            Ok(())
        }
        TaskCommand::Approve(command) => tasks.run_approve(command),
        TaskCommand::Adjust(command) => tasks.run_adjust(command),
        TaskCommand::Start {
            spec_id,
            task_id,
            model,
            fila,
            sem_reaproveitar,
        } => {
            let (spec, task) = given(spec_id, task_id, EXECUTE_USAGE)?;
            tasks.start(&spec, &task, model.as_deref(), fila, sem_reaproveitar)
        }
        TaskCommand::Begin { spec_id, task_id } => {
            let (spec, task) = given(spec_id, task_id, EXECUTE_USAGE)?;
            tasks.begin(&spec, &task)
        }
        TaskCommand::Baseline {
            spec_id,
            task_id,
            recoletar,
            motivo,
            sem_reaproveitar,
        } => {
            let (spec, task) = given(spec_id, task_id, EXECUTE_USAGE)?;
            if recoletar {
                tasks.recollect_baseline(&spec, &task, motivo.as_deref(), sem_reaproveitar)
            } else {
                tasks.baseline(&spec, &task, sem_reaproveitar)
            }
        }
        TaskCommand::Brief { spec_id, task_id } => {
            let (spec, task) = given(spec_id, task_id, BRIEF_USAGE)?;
            tasks.brief(&spec, &task)
        }
        TaskCommand::Migrate { spec_id } => {
            let spec = spec_id
                .filter(|spec| !spec.is_empty())
                .ok_or_else(|| usage(MIGRATE_USAGE))?;
            tasks.migrate(&spec)
        }
        TaskCommand::Describe { spec_id, task_id } => {
            let (spec, task) = given(spec_id, task_id, DESCRIBE_USAGE)?;
            tasks.describe(&spec, &task)
        }
        TaskCommand::Check { spec_id, task_id } => {
            let (spec, task) = given(spec_id, task_id, BRIEF_USAGE)?;
            tasks.check(&spec, &task)
        }
        TaskCommand::Tests {
            spec_id,
            task_id,
            forcar,
        } => {
            let (spec, task) = given(spec_id, task_id, FINISH_USAGE)?;
            tasks.tests(&spec, &task, forcar)
        }
        TaskCommand::Regression { spec_id, task_id } => {
            let (spec, task) = given(spec_id, task_id, FINISH_USAGE)?;
            tasks.regression(&spec, &task)
        }
        TaskCommand::Evidence {
            spec_id,
            task_id,
            reviewed,
            rejected,
            undo,
            motivo,
            origem,
            antecipada,
            sem_reaproveitar,
        } => {
            let (spec, task) = given(spec_id, task_id, FINISH_USAGE)?;
            if antecipada {
                return tasks.evidence_ahead(&spec, &task, sem_reaproveitar);
            }
            tasks.evidence(
                &spec,
                &task,
                &reviewed,
                rejected.as_deref(),
                undo.as_deref(),
                motivo.as_deref(),
                origem.as_deref(),
                sem_reaproveitar,
            )
        }
        TaskCommand::Finish { spec_id, task_id } => {
            let (spec, task) = given(spec_id, task_id, FINISH_USAGE)?;
            tasks.finish(&spec, &task)
        }
        TaskCommand::Resume {
            spec_id,
            task_id,
            decision,
            accept_regression,
        } => {
            let (spec, task) = given(spec_id, task_id, FINISH_USAGE)?;
            let decision = decision.ok_or_else(|| usage(FINISH_USAGE))?;
            tasks.resume(&spec, &task, &decision, accept_regression.as_deref())
        }
        TaskCommand::Persist {
            spec_id,
            task_id,
            redact,
            exclude,
            accept,
            reviewed,
        } => {
            let (spec, task) = given(spec_id, task_id, PERSIST_USAGE)?;
            let options = PersistOptions {
                redact,
                exclude,
                accept,
                reviewed,
            };
            tasks.persist(&spec, &task, &options)
        }
        TaskCommand::Reuse(command) => tasks.run_reuse(command),
        TaskCommand::Rehearse { spec_id, task_ids } => {
            let spec = spec_id
                .filter(|spec| !spec.is_empty())
                .ok_or_else(|| usage(REHEARSE_USAGE))?;
            tasks.rehearse(&spec, &task_ids)
        }
    }
}

/// Status de uma onda a partir dos status das suas tarefas.
fn wave_status(statuses: &[String], status: &Statuses) -> String {
    let any = |name: &String| statuses.contains(name);
    if statuses.iter().all(|s| *s == status.done) {
        status.done.clone()
    } else if any(&status.blocked) {
        status.blocked.clone()
    } else if any(&status.queued)
        || any(&status.in_progress)
        || any(&status.awaiting_review)
        || any(&status.executed)
        || any(&status.validating)
        || any(&status.done)
    {
        status.in_progress.clone()
    } else if statuses.iter().all(|s| *s == status.approved) {
        status.approved.clone()
    } else {
        status.pending.clone()
    }
}

fn usage(text: &'static str) -> anyhow::Error {
    anyhow::Error::msg(text)
}

/// IDs presentes, mesmo vazios: os scripts contam os argumentos.
fn given(
    spec: Option<String>,
    task: Option<String>,
    text: &'static str,
) -> Result<(String, String)> {
    spec.zip(task).ok_or_else(|| usage(text))
}

/// IDs presentes e não vazios.
fn filled(
    spec: Option<String>,
    task: Option<String>,
    text: &'static str,
) -> Result<(String, String)> {
    let non_empty = |value: Option<String>| value.filter(|value| !value.is_empty());
    given(non_empty(spec), non_empty(task), text)
}

/// Como a validação trata o nome de evidência com caminho.
#[derive(Clone, Copy, PartialEq)]
enum EvidenceNames {
    /// Recusa: a tarefa aprovada não é reescrita fora do ajuste (aprovação).
    Strict,
    /// Aceita o nome normalizável, que o `vostok task adjust record` troca pelo nome do arquivo.
    Normalizable,
}

/// Status configurados em `config/tasks.yml`.
struct Statuses {
    pending: String,
    approved: String,
    queued: String,
    in_progress: String,
    awaiting_review: String,
    executed: String,
    validating: String,
    blocked: String,
    done: String,
}

/// Tarefas do harness: configuração e caminhos.
struct Tasks {
    harness: Harness,
    tasks_root: PathBuf,
    status: Statuses,
}

impl Tasks {
    fn new(harness: Harness) -> Result<Self> {
        let tasks_root = harness.path("tasks")?;
        let config = harness.config_file("tasks.yml");
        let status = |name: &str| config_get(&config, &format!("status.{name}"));
        let status = Statuses {
            pending: status("pending")?,
            approved: status("approved")?,
            // Harness instalado antes dos status `queued` e `awaiting_review` não tem as chaves (SPEC-054).
            queued: status("queued").unwrap_or_else(|_| "queued".to_string()),
            in_progress: status("in_progress")?,
            awaiting_review: status("awaiting_review")
                .unwrap_or_else(|_| "awaiting_review".to_string()),
            // Harness instalado antes do status `executed` não tem a chave (SPEC-047).
            executed: status("executed").unwrap_or_else(|_| "executed".to_string()),
            validating: status("validating")?,
            blocked: status("blocked")?,
            done: status("done")?,
        };
        init_layout(&harness);
        Ok(Self {
            harness,
            tasks_root,
            status,
        })
    }

    fn cfg(&self, key: &str) -> Result<String> {
        config_get(&self.harness.config_file("tasks.yml"), key)
    }

    fn cfg_list(&self, key: &str) -> Result<Vec<String>> {
        config_list(&self.harness.config_file("tasks.yml"), key)
    }

    /// Subagentes ao mesmo tempo: `max_subagents` de 1 a 6; ausente vale 3, inválido vale 6 com aviso.
    fn max_subagents(&self) -> u32 {
        let Ok(value) = self.cfg("max_subagents") else {
            return 3;
        };
        match value.parse::<u32>() {
            Ok(n) if (1..=6).contains(&n) => n,
            _ => {
                eprintln!("Aviso: max_subagents '{value}' inválido em config/tasks.yml; use de 1 a 6. Vale 6.");
                6
            }
        }
    }

    /// `verification_reuse`: ausente (projetos antigos) vale `mudar`; inválido vale `mudar` com aviso.
    fn verification_reuse(&self) -> VerificationReuse {
        let Ok(value) = self.cfg("verification_reuse") else {
            return VerificationReuse::Mudar;
        };
        match value.as_str() {
            "mudar" => VerificationReuse::Mudar,
            "arvore" => VerificationReuse::Arvore,
            "nunca" => VerificationReuse::Nunca,
            _ => {
                eprintln!("Aviso: verification_reuse '{value}' inválido em config/tasks.yml; use mudar, arvore ou nunca. Vale mudar.");
                VerificationReuse::Mudar
            }
        }
    }

    /// `evidence_reuse`: ausente vale `ligado`; inválido vale `ligado` com aviso.
    fn evidence_reuse(&self) -> bool {
        let Ok(value) = self.cfg("evidence_reuse") else {
            return true;
        };
        match value.as_str() {
            "ligado" => true,
            "desligado" => false,
            _ => {
                eprintln!("Aviso: evidence_reuse '{value}' inválido em config/tasks.yml; use ligado ou desligado. Vale ligado.");
                true
            }
        }
    }

    /// Modo do reaproveitamento: desligado na configuração, só gravando com `--sem-reaproveitar`, ou
    /// copiando e gravando.
    fn reuse_mode(&self, skip: bool) -> ReuseMode {
        if !self.evidence_reuse() {
            ReuseMode::Off
        } else if skip {
            ReuseMode::RecordOnly
        } else {
            ReuseMode::Full
        }
    }

    /// Índice de reaproveitamento, na pasta de trabalho do harness.
    fn reuse_index(&self) -> ReuseIndex {
        ReuseIndex::at(self.tasks_root.parent().unwrap_or(&self.tasks_root))
    }

    /// Trechos de `regression_ignore`; sem a chave (projetos antigos), lista vazia.
    /// Hashes da conferência de uma evidência, com os tempos de `regression_ignore` fora do log.
    fn review_hashes(&self, bytes: &[u8]) -> ReviewHashes {
        ReviewHashes::of(bytes, &self.regression_ignore())
    }

    fn regression_ignore(&self) -> Vec<String> {
        self.cfg_list("regression_ignore")
            .unwrap_or_default()
            .into_iter()
            .filter(|item| !item.is_empty())
            .collect()
    }

    /// Trechos de `regression_alert`: uma linha nova com algum deles bloqueia o acréscimo. Sem a
    /// chave (projetos antigos), os textos padrão.
    fn regression_alert(&self) -> Vec<String> {
        match self.cfg_list("regression_alert") {
            Ok(items) => items.into_iter().filter(|item| !item.is_empty()).collect(),
            Err(_) => DEFAULT_REGRESSION_ALERT
                .iter()
                .map(|item| item.to_string())
                .collect(),
        }
    }

    /// Tempo-limite, em segundos, de cada evidência no baseline; sem a chave (projetos antigos) ou
    /// com valor inválido, o padrão.
    fn evidence_baseline_timeout(&self) -> u64 {
        self.cfg("evidence_baseline_timeout")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(DEFAULT_EVIDENCE_BASELINE_TIMEOUT)
    }

    /// Subpasta de `baseline/` com a saída das evidências automáticas; sem a chave (projetos
    /// antigos) ou vazia, nada é gravado nem comparado.
    fn evidence_baseline_dir(&self) -> Option<String> {
        self.cfg("evidence_baseline_dir")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    }

    /// Início da linha que rotula um comando da "Verificação" (`verify_label`).
    fn verify_label(&self) -> String {
        self.cfg("verify_label")
            .unwrap_or_else(|_| DEFAULT_VERIFY_LABEL.to_string())
    }

    /// Tipo da evidência copiada da saída de um rótulo (`evidence_from_verify`).
    fn evidence_from_verify(&self) -> String {
        self.cfg("evidence_from_verify")
            .unwrap_or_else(|_| DEFAULT_EVIDENCE_FROM_VERIFY.to_string())
    }

    /// Tipo da evidência que grava o diff de um caminho (`evidence_diff`).
    fn evidence_diff(&self) -> String {
        self.cfg("evidence_diff")
            .unwrap_or_else(|_| DEFAULT_EVIDENCE_DIFF.to_string())
    }

    /// Tipo da evidência gerada por um comando de print (`evidence_print`).
    fn evidence_print(&self) -> String {
        self.cfg("evidence_print")
            .unwrap_or_else(|_| DEFAULT_EVIDENCE_PRINT.to_string())
    }

    /// Texto esperado na saída de cada evidência, pelo subitem `evidence_expect_field`.
    fn evidence_expectations(&self, text: &str) -> HashMap<String, String> {
        let field = self
            .cfg("evidence_expect_field")
            .unwrap_or_else(|_| DEFAULT_EVIDENCE_EXPECT.to_string());
        evidence_subitem_values(text, &field, &self.evidence_from_verify())
            .into_iter()
            .map(|(name, value)| (name, value.trim_matches('`').to_string()))
            .filter(|(_, value)| !value.is_empty())
            .collect()
    }

    /// Tipos de evidência e o rótulo da "Verificação", com os valores padrão.
    fn evidence_kinds(&self) -> EvidenceKinds {
        EvidenceKinds::read(|key| self.cfg(key).ok())
    }

    /// Tipos de evidência com aval do usuário: `evidence_review_kinds`, em bloco ou em lista na
    /// linha; ausente vale todos os tipos e `[]` vale nenhum.
    fn review_kinds(&self) -> Vec<String> {
        review_kinds_of(&self.harness.config_file("tasks.yml"))
    }

    /// Itens de `evidence_review_kinds` que não são um tipo de evidência conhecido.
    fn unknown_review_kinds(&self) -> Vec<String> {
        let known = self.evidence_kinds().all();
        self.review_kinds()
            .into_iter()
            .filter(|kind| !known.contains(kind))
            .collect()
    }

    /// `(nome, comando)` das evidências automáticas de "Evidências", pela leitura do `evidence`.
    fn automatic_evidences(&self, content: &str) -> Result<Vec<(String, String)>> {
        let automatic = self.cfg("evidence_automatic")?;
        let text = self.subsection(content, "evidence_subsection")?;
        Ok(text
            .lines()
            .filter(|line| has_text(line) && !is_indented(line))
            .filter_map(evidence_item)
            .filter(|(name, kind, _)| *kind == automatic && is_valid_evidence_name(name))
            .filter_map(|(name, _, rest)| {
                let command = rest.strip_prefix('`')?.strip_suffix('`')?;
                (!command.is_empty()).then(|| (name.to_string(), command.to_string()))
            })
            .collect())
    }

    /// Subitens das evidências; sem `evidence_fields` na configuração, só o formato é conferido.
    /// O subitem do texto esperado vale mesmo sem estar em `evidence_optional_fields`, que o
    /// `vostok update` não completa em projetos antigos.
    /// Campo e limite do título das evidências; sem as chaves (projeto antigo) não há limite.
    fn evidence_title(&self) -> Option<(String, usize)> {
        let field = self.cfg("evidence_title_field").ok()?;
        let max = self.cfg("evidence_title_max").ok()?.trim().parse().ok()?;
        Some((field, max))
    }

    fn evidence_fields(&self) -> Option<EvidenceFields> {
        let mut optional = self
            .cfg_list("evidence_optional_fields")
            .unwrap_or_default();
        let expect = self
            .cfg("evidence_expect_field")
            .unwrap_or_else(|_| DEFAULT_EVIDENCE_EXPECT.to_string());
        for field in [
            expect,
            EVIDENCE_REQUIRES.to_string(),
            EVIDENCE_TIMEOUT.to_string(),
            EVIDENCE_DEPENDS.to_string(),
        ] {
            if !optional.contains(&field) {
                optional.push(field);
            }
        }
        Some(EvidenceFields {
            required: self.cfg_list("evidence_fields").ok()?,
            optional,
        })
    }

    fn spec_cfg(&self, key: &str) -> Result<String> {
        config_get(&self.harness.config_file("specs.yml"), key)
    }

    /// Raiz do projeto (`paths.root`), de onde os comandos da tarefa são executados.
    fn project_root(&self) -> Result<PathBuf> {
        let root = self.harness.path("root")?;
        crate::support::existing_dir(&root)
    }

    /// Caminho da tarefa: a pasta `TASK-NN/` com o estado, ou o arquivo único `TASK-NN.md`.
    fn task_file(&self, spec: &str, task: &str) -> PathBuf {
        let folder = self.tasks_root.join(spec).join(task);
        if is_task_folder(&folder) {
            folder
        } else {
            self.tasks_root.join(spec).join(format!("{task}.md"))
        }
    }

    /// Caminho da tarefa, sem validar os IDs (`load-task.sh` e `check-done.sh`).
    fn existing_task(&self, spec: &str, task: &str) -> Result<PathBuf> {
        let file = self.task_file(spec, task);
        if !file.exists() {
            bail!(
                "tarefa {task} da spec {spec} não encontrada: {}",
                file.display()
            );
        }
        task_entries(file.parent().unwrap_or(Path::new("")))?;
        TaskDoc::at(&file).check()?;
        Ok(file)
    }

    /// Caminho da tarefa. Falha se os IDs forem inválidos ou a tarefa não existir.
    fn find_task(&self, spec: &str, task: &str) -> Result<PathBuf> {
        if !is_spec_id(spec) {
            bail!("ID de spec inválido: '{spec}'");
        }
        self.check_task_id(task)?;
        let file = self.task_file(spec, task);
        if !file.exists() {
            bail!("tarefa {task} não encontrada em {spec}");
        }
        task_entries(file.parent().unwrap_or(Path::new("")))?;
        TaskDoc::at(&file).check()?;
        Ok(file)
    }

    fn check_task_id(&self, task: &str) -> Result<()> {
        let prefix = self.cfg("id.prefix")?;
        let valid = task
            .strip_prefix(&prefix)
            .and_then(|rest| rest.strip_prefix('-'))
            .is_some_and(is_number);
        if !valid {
            bail!("ID de tarefa inválido: '{task}'");
        }
        Ok(())
    }

    /// Texto de uma subseção de "Execução", sem as quebras de linha do fim. Vazio se ela não existir.
    fn subsection(&self, content: &str, key: &str) -> Result<String> {
        let text = markdown_subsection(content, &self.cfg("execution_section")?, &self.cfg(key)?);
        Ok(trim_newlines(&text.unwrap_or_default()).to_string())
    }

    fn evidence_dir(&self, file: &Path) -> Result<PathBuf> {
        if is_task_folder(file) {
            return Ok(file.join(&layout().evidence_dir));
        }
        Ok(file
            .parent()
            .unwrap_or(Path::new(""))
            .join(self.cfg("evidence_dir")?)
            .join(task_id_of(file)))
    }

    /// Título da seção de histórico de ajustes, lido da primeira linha do template da seção.
    fn history_heading(&self) -> Result<String> {
        let template = self
            .harness
            .path("templates")?
            .join(self.spec_cfg("sections_dir")?)
            .join(format!(
                "{}.md",
                self.spec_cfg("adjustment_history_section")?
            ));
        let content = read(&template)?;
        let first = content.lines().next().unwrap_or("");
        Ok(first.strip_prefix("## ").unwrap_or(first).to_string())
    }

    // --- load e check-done ---

    fn load(&self, spec: &str, task: &str) -> Result<()> {
        print!("{}", self.load_text(spec, task)?);
        Ok(())
    }

    /// Imprime um arquivo da tarefa; no arquivo único, a subseção equivalente.
    fn load_part(&self, spec: &str, task: &str, part: &str) -> Result<()> {
        let file = self.existing_task(spec, task)?;
        let doc = TaskDoc::at(&file);
        let name = doc
            .part_file(part)
            .ok_or_else(|| anyhow!("parte inválida: '{part}'; use {}", TASK_PARTS.join(", ")))?;
        let text = part_text(&doc, name)?.ok_or_else(|| {
            anyhow!(
                "a tarefa {task} não tem a parte '{part}': {}",
                file.display()
            )
        })?;
        println!("{}", text.trim_matches('\n'));
        Ok(())
    }

    fn load_text(&self, spec: &str, task: &str) -> Result<String> {
        let file = self.existing_task(spec, task)?;
        let section = self.cfg("execution_section")?;
        let content = TaskDoc::at(&file).text()?;
        let front_matter = frontmatter_lines(&content)
            .ok_or_else(|| anyhow!("a tarefa {task} não tem front-matter: {}", file.display()))?;
        let execution = markdown_section(&content, &section).ok_or_else(|| {
            anyhow!(
                "a tarefa {task} não tem a seção '## {section}': {}",
                file.display()
            )
        })?;
        let profile = models::task_profile(&self.harness, &file);
        let info = models::for_profile(&self.harness, &profile)?;
        if info.tool.is_none() {
            eprintln!("{}", models::tool_warning());
        }
        Ok(format!(
            "---\n{}\n---\n\n## Modelo\n\n- Perfil: {}\n- Descrição: {}\n- Ferramenta: {}\n- Apelido de reserva: {}\n\n## {section}\n{}\n",
            trim_newlines(&front_matter.join("\n")),
            info.profile,
            info.description,
            info.tool.as_deref().unwrap_or("não configurada"),
            info.model,
            trim_newlines(&execution)
        ))
    }

    /// Briefing do subagente: regras, persona, roteiro e tarefa com o registro de execução.
    fn brief(&self, spec: &str, task: &str) -> Result<()> {
        let file = self.find_task(spec, task)?;
        let status = status_of(&file);
        let has_baseline = self.evidence_dir(&file)?.join("baseline").is_dir();
        if status == self.status.queued {
            bail!("a tarefa {task} está na fila; execute antes: vostok task begin {spec} {task}");
        }
        if status != self.status.in_progress || !has_baseline {
            let hint = if has_baseline {
                String::new()
            } else {
                format!("; execute: vostok task baseline {spec} {task}")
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
        text.push_str("\n# Persona\n");
        let persona_file = format!("personas/{persona}.md");
        match fs::read_to_string(root.join(&persona_file)) {
            Ok(content) => text.push_str(&format!("\n{}\n", content.trim_end())),
            Err(_) => eprintln!(
                "Aviso: '{persona_file}' não encontrado em {}",
                root.display()
            ),
        }
        let route = BRIEF_ROUTE
            .replace("<SPEC_ID>", spec)
            .replace("<TASK_ID>", task);
        text.push_str(&format!("\n# Roteiro\n\n{route}\n# Tarefa\n\n"));
        text.push_str(&self.load_text(spec, task)?);
        let record = self.cfg("record_section")?;
        if let Some(section) = markdown_section(&TaskDoc::at(&file).text()?, &record) {
            text.push_str(&format!("\n## {record}\n{}\n", trim_newlines(&section)));
        }
        print!("{text}");
        Ok(())
    }

    /// Material do executivo e do técnico: a instrução, o que a tarefa pedia, o diff resumido dos
    /// caminhos de "Mudar", as evidências com o resultado e o registro.
    fn describe(&self, spec: &str, task: &str) -> Result<()> {
        let file = self.find_task(spec, task)?;
        let status = status_of(&file);
        let described = [
            &self.status.in_progress,
            &self.status.awaiting_review,
            &self.status.executed,
            &self.status.validating,
        ];
        if !described.contains(&&status) {
            bail!(
                "a tarefa {task} está com status '{status}'; a descrição só sai para tarefa '{}', '{}', '{}' ou '{}'",
                self.status.in_progress,
                self.status.awaiting_review,
                self.status.executed,
                self.status.validating
            );
        }
        let doc = TaskDoc::at(&file);
        let layout = layout();
        let content = doc.text()?;
        let field = |key: &str| {
            let value = doc.get(key).unwrap_or_default();
            if matches!(value.as_str(), "" | "-" | "null") {
                "-".to_string()
            } else {
                value
            }
        };
        let (executive, technical) = if doc.folder() {
            (
                format!("`{}`", layout.executive),
                format!("`{}`", layout.technical),
            )
        } else {
            (
                format!("a subseção \"{}\"", layout.executive_heading),
                format!("a subseção \"{}\"", layout.technical_heading),
            )
        };
        let guide = DESCRIBE_GUIDE
            .replace("<EXECUTIVE>", &executive)
            .replace("<TECHNICAL>", &technical);
        let mut text = format!(
            "# Instrução\n\n{guide}\n\n# {task}: {}\n\n{}\n\n## {}\n\n{}\n",
            field("title"),
            field("description"),
            layout.execution,
            trim_newlines(&part_text(&doc, &layout.execution)?.unwrap_or_default())
        );
        let root = self.project_root()?;
        let diff_base = DiffBase::of(file_baseline_commit(&file), &root);
        text.push_str("\n## Arquivos de Mudar\n\n");
        for (action, path) in change_items(&self.subsection(&content, "change_subsection")?) {
            text.push_str(&format!(
                "- `{path}` ({action}): {}\n",
                path_stat(&path, &root, &diff_base.rev)
            ));
        }
        text.push_str(&format!(
            "\n## Evidências\n\n- Testes: {}\n- Regressão: {}\n- Evidências: {}\n",
            field("tests_result"),
            field("regression_result"),
            field("evidence_result")
        ));
        let dir = self.evidence_dir(&file)?;
        let evidences = self.subsection(&content, "evidence_subsection")?;
        for (name, kind, _) in evidences
            .lines()
            .filter(|line| has_text(line) && !is_indented(line))
            .filter_map(evidence_item)
        {
            let state = if dir.join(name).exists() {
                "gravada"
            } else {
                "ausente"
            };
            text.push_str(&format!("- `{name}` ({kind}): {state}\n"));
        }
        let record = part_text(&doc, &layout.record)?.unwrap_or_default();
        text.push_str(&format!("\n{}\n", trim_newlines(&record)));
        print!("{text}");
        Ok(())
    }

    /// Estado de conferência de cada evidência da tarefa, em pasta ou em arquivo único.
    fn evidence_review_list(&self, file: &Path) -> Result<Vec<ReviewState>> {
        let content = self.review_content(file)?;
        let reviews = self.reviews(file, &content)?;
        let review_kinds = self.review_kinds();
        let evidence_dir = self.evidence_dir(file)?;
        Ok(self
            .evidence_entries(&content)?
            .into_iter()
            .map(|entry| {
                let hashes = fs::read(evidence_dir.join(&entry.name))
                    .ok()
                    .filter(|_| is_valid_evidence_name(&entry.name))
                    .map(|bytes| self.review_hashes(&bytes));
                let sha256 = hashes
                    .as_ref()
                    .map(|hashes| hashes.current.clone())
                    .unwrap_or_default();
                let (status, reason, reviewed_at, origin) = match &hashes {
                    _ if !review_kinds.contains(&entry.kind) => {
                        ("sem aval", String::new(), String::new(), String::new())
                    }
                    Some(hashes) => review_status(&reviews, &entry.name, hashes),
                    None => ("não gerada", String::new(), String::new(), String::new()),
                };
                ReviewState {
                    name: entry.name,
                    kind: entry.kind,
                    status,
                    reason,
                    reviewed_at,
                    origin,
                    sha256,
                }
            })
            .collect())
    }

    /// Texto com a verificação e o registro, as únicas partes que a conferência lê; na pasta, o
    /// painel funciona mesmo sem os outros arquivos da tarefa.
    fn review_content(&self, file: &Path) -> Result<String> {
        if !is_task_folder(file) {
            return read(file);
        }
        let layout = layout();
        let verification = fs::read_to_string(file.join(&layout.verification))?;
        let record = fs::read_to_string(file.join(&layout.record))?;
        Ok(format!(
            "## {}\n\n{}\n\n{}\n",
            self.cfg("execution_section")?,
            verification.trim_end(),
            record
        ))
    }

    /// Specs com ao menos uma tarefa esperando conferência, em ordem.
    fn running_specs(&self) -> Result<Vec<String>> {
        let mut specs = Vec::new();
        if !self.tasks_root.is_dir() {
            return Ok(specs);
        }
        for entry in fs::read_dir(&self.tasks_root)?.filter_map(|entry| entry.ok()) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_spec_id(&name) && !self.reviewing_tasks(&entry.path())?.is_empty() {
                specs.push(name);
            }
        }
        specs.sort();
        Ok(specs)
    }

    /// Tarefas da pasta da spec em execução, executadas ou em validação.
    fn reviewing_tasks(&self, dir: &Path) -> Result<Vec<PathBuf>> {
        Ok(task_entries(dir)?
            .into_iter()
            .filter(|file| self.reviewing_status(file))
            .collect())
    }

    fn reviewing_status(&self, file: &Path) -> bool {
        let status = status_of(file);
        [
            &self.status.queued,
            &self.status.in_progress,
            &self.status.awaiting_review,
            &self.status.executed,
            &self.status.validating,
        ]
        .contains(&&status)
    }

    fn run_reviews(&self, ids: &[String]) -> Result<()> {
        let (spec, tasks) = match ids.split_first() {
            Some((first, rest)) if is_spec_id(first) => (Some(first.clone()), rest),
            _ => (None, ids),
        };
        if tasks.iter().any(|task| self.check_task_id(task).is_err()) {
            return Err(usage(REVIEWS_USAGE));
        }
        let spec = match spec {
            Some(spec) => spec,
            None => {
                let mut running = self.running_specs()?;
                match running.len() {
                    0 => {
                        println!("Nenhuma tarefa aguardando conferência.");
                        return Ok(());
                    }
                    1 => running.remove(0),
                    _ => {
                        eprintln!(
                            "Mais de uma spec em execução; informe uma: {}",
                            running.join(", ")
                        );
                        std::process::exit(2);
                    }
                }
            }
        };
        print!("{}", self.reviews_report(&spec, tasks)?);
        Ok(())
    }

    /// Tabela das conferências de cada tarefa do lote: as citadas, ou as que esperam conferência.
    fn reviews_report(&self, spec: &str, tasks: &[String]) -> Result<String> {
        let dir = self.tasks_root.join(spec);
        let files = if tasks.is_empty() {
            self.reviewing_tasks(&dir)?
        } else {
            tasks
                .iter()
                .map(|task| self.find_task(spec, task))
                .collect::<Result<Vec<_>>>()?
        };
        let review_kinds = self.review_kinds();
        let mut text = format!(
            "### Conferências da {spec}\n\n| Tarefa | Status | A conferir | Não geradas | Aceitas | Recusadas |\n|---|---|---|---|---|---|\n"
        );
        for file in &files {
            let (mut pending, mut missing, mut accepted, mut rejected) =
                (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            let waiting = self.reviewing_status(file);
            let states = if waiting {
                self.evidence_review_list(file)?
            } else {
                Vec::new()
            };
            for (index, state) in states.iter().enumerate() {
                if !review_kinds.contains(&state.kind) {
                    continue;
                }
                let id = format!("EV-{:02}", index + 1);
                match state.status {
                    "conferida" => accepted.push(format!("{id} ({})", state.origin)),
                    "recusada" => {
                        rejected.push(format!("{id} ({}): {}", state.origin, state.reason))
                    }
                    "não gerada" => missing.push(id),
                    _ => pending.push(id),
                }
            }
            let column = |items: Vec<String>| {
                if items.is_empty() {
                    "-".to_string()
                } else {
                    items.join(", ")
                }
            };
            text.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                task_id_of(file),
                status_of(file),
                column(pending),
                column(missing),
                column(accepted),
                column(rejected)
            ));
        }
        let mut rows = String::new();
        for file in &files {
            if !is_task_folder(file) {
                continue;
            }
            for review in crate::commands::review::diff_reviews(file)? {
                let count = |severity: &str| {
                    review
                        .findings
                        .iter()
                        .filter(|finding| finding.severity == severity)
                        .count()
                };
                let blocking = review.findings.iter().filter(|f| f.severity == "bloqueia");
                let undecided = blocking.clone().filter(|f| f.decision.is_none()).count();
                let to_fix = blocking
                    .filter(|f| {
                        f.decision
                            .as_deref()
                            .is_some_and(|d| d.starts_with("corrigir"))
                    })
                    .count();
                rows.push_str(&format!(
                    "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
                    task_id_of(file),
                    review.persona,
                    review.round,
                    count("bloqueia"),
                    count("recomenda"),
                    count("observa"),
                    undecided,
                    to_fix
                ));
            }
        }
        if !rows.is_empty() {
            text.push_str(&format!(
                "\n### Revisão da diff da {spec}\n\n| Tarefa | Persona | Rodada | Bloqueia | Recomenda | Observa | Sem decisão | A corrigir |\n|---|---|---|---|---|---|---|---|\n{rows}"
            ));
        }
        Ok(text)
    }

    fn status_report(&self, spec: &str) -> Result<String> {
        if !is_spec_id(spec) {
            bail!("ID de spec inválido: '{spec}'");
        }
        let dir = self.tasks_root.join(spec);
        let prefix = format!("{}-", self.cfg("id.prefix")?);
        let files: Vec<PathBuf> = if dir.is_dir() {
            task_entries(&dir)?
                .into_iter()
                .filter(|file| task_id_of(file).starts_with(&prefix))
                .collect()
        } else {
            Vec::new()
        };
        if files.is_empty() {
            bail!("a spec {spec} não tem tarefas em {}", dir.display());
        }
        let field = |file: &Path, key: &str| {
            let value = TaskDoc::at(file).get(key).unwrap_or_default();
            if matches!(value.as_str(), "" | "-" | "null") {
                "-".to_string()
            } else {
                value
            }
        };
        let graph: Vec<(String, Vec<String>)> = files
            .iter()
            .map(|file| (task_id_of(file), dependencies_of(file)))
            .collect();
        let computed = crate::commands::plan::waves(&graph);
        let mut text = format!(
            "### Tarefas da {spec}\n\n| ID | Título | Persona | Perfil | Modelo | Onda | Status |\n|---|---|---|---|---|---|---|\n"
        );
        let mut waves: Vec<(String, String, String)> = Vec::new();
        for file in &files {
            let id = task_id_of(file);
            let profile = models::task_profile(&self.harness, file);
            let status = status_of(file);
            let model = match field(file, "model").as_str() {
                "-" if status == self.status.pending || status == self.status.approved => {
                    models::for_profile(&self.harness, &profile)?.model
                }
                "-" => "-".to_string(),
                model => model.to_string(),
            };
            let wave = match field(file, "wave").as_str() {
                "-" => computed
                    .get(&id)
                    .map_or("-".to_string(), |wave| wave.to_string()),
                wave => wave.to_string(),
            };
            text.push_str(&format!(
                "| {id} | {} | {} | {profile} | {model} | {wave} | {status} |\n",
                escape_pipes(&TaskDoc::at(file).get("title").unwrap_or_default()),
                escape_pipes(&field(file, "persona")),
            ));
            waves.push((wave, id, status));
        }
        if models::harness_tool(&self.harness).is_none() {
            eprintln!("{}", models::tool_warning());
        }
        let mut keys: Vec<String> = waves.iter().map(|(wave, _, _)| wave.clone()).collect();
        keys.sort_by_key(|wave| wave.parse::<u64>().map_or((1, 0), |n| (0, n)));
        keys.dedup();
        text.push_str(&format!(
            "\n### Ondas da {spec}\n\n| Onda | Tarefas | Status |\n|---|---|---|\n"
        ));
        for key in keys {
            let members: Vec<&(String, String, String)> =
                waves.iter().filter(|(wave, _, _)| *wave == key).collect();
            let ids: Vec<&str> = members.iter().map(|(_, id, _)| id.as_str()).collect();
            let statuses: Vec<String> = members.iter().map(|(_, _, s)| s.clone()).collect();
            text.push_str(&format!(
                "| {key} | {} | {} |\n",
                ids.join(", "),
                wave_status(&statuses, &self.status)
            ));
        }
        text.push_str(&self.waits_table(spec, &files));
        text.push_str(&format!(
            "\nSubagentes ao mesmo tempo: {}\n",
            self.max_subagents()
        ));
        Ok(text)
    }

    fn waits_table(&self, spec: &str, files: &[PathBuf]) -> String {
        let mut rows = String::new();
        for file in files {
            let id = task_id_of(file);
            if status_of(file) != self.status.done {
                let pending: Vec<String> = closes_after_of(file)
                    .into_iter()
                    .filter_map(|closing| {
                        let closing_file = self.task_file(spec, &closing);
                        if !closing_file.exists() {
                            return Some(format!("{closing} (não existe)"));
                        }
                        let status = status_of(&closing_file);
                        (status != self.status.done).then(|| format!("{closing} ({status})"))
                    })
                    .collect();
                if !pending.is_empty() {
                    rows.push_str(&format!(
                        "| {id} | fechamento | {} | - |\n",
                        pending.join(", ")
                    ));
                }
            }
            let waiting = waiting_of(file);
            if !waiting.is_empty() {
                let reason = TaskDoc::at(file)
                    .get(WAITING_REASON_FIELD)
                    .unwrap_or_default();
                let reason = match reason.as_str() {
                    "" | "-" | "null" => "-".to_string(),
                    reason => escape_pipes(reason),
                };
                rows.push_str(&format!(
                    "| {id} | dependência | {} | {reason} |\n",
                    waiting.join(", ")
                ));
            }
        }
        if rows.is_empty() {
            return rows;
        }
        format!(
            "\n### Esperas da {spec}\n\n| Tarefa | Espera | Tarefas | Motivo |\n|---|---|---|---|\n{rows}"
        )
    }

    /// Marca `[x]` nos critérios de conclusão pedidos, contados de 1, e mantém o hash da tarefa em
    /// dia quando ele já estava: a marca não vira edição manual (SPEC-061).
    fn mark_criteria(&self, spec: &str, task: &str, numbers: &[usize]) -> Result<()> {
        let file = self.existing_task(spec, task)?;
        let status = status_of(&file);
        let running = [
            &self.status.in_progress,
            &self.status.awaiting_review,
            &self.status.executed,
            &self.status.validating,
            &self.status.blocked,
        ];
        if !running.contains(&&status) {
            bail!("a tarefa {task} está com status '{status}'; só tarefa em execução tem critérios marcados; nada foi alterado");
        }
        let target = if is_task_folder(&file) {
            file.join(&layout().criteria)
        } else {
            file.clone()
        };
        let heading = format!("### {}", self.cfg("done_subsection")?);
        let text = read(&target)?;
        let (marked, total) = mark_checkboxes(&text, &heading, numbers);
        if let Some(missing) = numbers
            .iter()
            .find(|number| **number == 0 || **number > total)
        {
            bail!("critério {missing} não existe em {task}; critérios válidos: 1 a {total}; nada foi alterado");
        }
        let listed: Vec<String> = numbers.iter().map(usize::to_string).collect();
        let listed = listed.join(", ");
        if marked != text {
            let was_current = self.hash_is_current(&file)?;
            write(&target, &marked)?;
            if was_current {
                self.store_hash(&file)?;
            }
            self.record_step(&file, "critérios", "marcados", &listed)?;
        }
        println!("Critérios marcados em {task}: {listed}.");
        Ok(())
    }

    fn check_done(&self, spec: &str, task: &str) -> Result<String> {
        let file = self.existing_task(spec, task)?;
        let sub = self.cfg("done_subsection")?;
        let content = TaskDoc::at(&file).text()?;
        let text = markdown_subsection(&content, &self.cfg("execution_section")?, &sub)
            .ok_or_else(|| {
                anyhow!(
                    "a tarefa {task} não tem a subseção '### {sub}': {}",
                    file.display()
                )
            })?;
        let total = text
            .lines()
            .filter(|line| line.starts_with("- [ ] ") || line.starts_with("- [x] "))
            .count();
        if total == 0 {
            bail!("a tarefa {task} não tem critérios de conclusão em '### {sub}'");
        }
        let pending: Vec<&str> = text
            .lines()
            .filter(|line| line.starts_with("- [ ] "))
            .collect();
        if !pending.is_empty() {
            bail!(
                "a tarefa {task} tem critérios de conclusão sem marcar; confira a comprovação de cada um e marque [x]:\n{}",
                pending.join("\n")
            );
        }
        Ok(format!(
            "Todos os {total} critérios de conclusão de {task} estão marcados."
        ))
    }

    // --- approve ---

    fn run_approve(&self, command: ApproveCommand) -> Result<()> {
        let (spec, ids, all, apply) = match command {
            ApproveCommand::Validate {
                spec_id,
                task_ids,
                all,
            } => (spec_id, task_ids, all, false),
            ApproveCommand::Approve {
                spec_id,
                task_ids,
                all,
            } => (spec_id, task_ids, all, true),
        };
        let spec = spec
            .filter(|spec| !spec.is_empty())
            .ok_or_else(|| usage(APPROVE_USAGE))?;
        let files = self.selected_tasks(&spec, &ids, all)?;
        let problems = self.approval_problems(&spec, &files)?;
        if !problems.is_empty() {
            let unchanged = if apply { "; nenhuma foi alterada" } else { "" };
            bail!(
                "as tarefas de {spec} não podem ser aprovadas{unchanged}:\n{}",
                problems.join("\n")
            );
        }
        if apply {
            self.approve(&files)?;
            println!("Tarefas de {spec} aprovadas:");
        } else {
            println!("Tarefas de {spec} que podem ser aprovadas:");
        }
        for file in &files {
            println!("- {}", task_id_of(file));
        }
        for file in &files {
            self.print_dashdash_warnings(file)?;
        }
        self.print_timeout_exceptions(&files)?;
        Ok(())
    }

    /// Evidências com `Tempo-limite:` acima do padrão (ou 0, sem limite): a exceção que o usuário
    /// aprova com a tarefa.
    fn print_timeout_exceptions(&self, files: &[PathBuf]) -> Result<()> {
        let default = self.evidence_baseline_timeout();
        let mut lines = Vec::new();
        for file in files {
            let text = self.subsection(&TaskDoc::at(file).text()?, "evidence_subsection")?;
            let mut timeouts: Vec<(String, u64)> =
                evidence_timeouts(&text, &self.evidence_from_verify())
                    .into_iter()
                    .filter_map(|(name, seconds)| Some((name, seconds?)))
                    .filter(|(_, seconds)| *seconds == 0 || *seconds > default)
                    .collect();
            timeouts.sort();
            for (name, seconds) in timeouts {
                let limit = if seconds == 0 {
                    "sem tempo-limite".to_string()
                } else {
                    format!("com tempo-limite de {seconds} s")
                };
                lines.push(format!(
                    "- {}: {name} {limit} (padrão {default} s)",
                    task_id_of(file)
                ));
            }
        }
        if !lines.is_empty() {
            println!(
                "Evidências com tempo-limite acima do padrão no baseline, aprovadas com a tarefa:"
            );
            println!("{}", lines.join("\n"));
        }
        Ok(())
    }

    /// Avisos dos comandos da "Verificação" com argumentos depois de `--` (RF-02); não recusam.
    fn print_dashdash_warnings(&self, file: &Path) -> Result<()> {
        let block =
            verify_block(&self.subsection(&TaskDoc::at(file).text()?, "verify_subsection")?);
        for command in dashdash_commands(&block) {
            println!("{}", dashdash_warning(&task_id_of(file), &command));
        }
        for command in grep_pipefail_commands(&block) {
            println!("{}", grep_pipefail_warning(&task_id_of(file), &command));
        }
        Ok(())
    }

    fn selected_tasks(&self, spec: &str, ids: &[String], all: bool) -> Result<Vec<PathBuf>> {
        if !is_spec_id(spec) {
            bail!("ID de spec inválido: '{spec}'");
        }
        let dir = self.tasks_root.join(spec);
        if !dir.is_dir() {
            bail!("a spec {spec} não tem tarefas em {}", dir.display());
        }
        if all {
            if !ids.is_empty() {
                bail!("use --all ou TASK_IDs, não os dois");
            }
            let pending: Vec<PathBuf> = task_entries(&dir)?
                .into_iter()
                .filter(|file| status_of(file) == self.status.pending)
                .collect();
            if pending.is_empty() {
                bail!(
                    "a spec {spec} não tem tarefas com status '{}'",
                    self.status.pending
                );
            }
            return Ok(pending);
        }
        if ids.is_empty() {
            bail!("informe as tarefas a aprovar ou --all (só com pedido explícito de aprovar todas)\n{APPROVE_USAGE}");
        }
        let mut files: Vec<PathBuf> = Vec::new();
        for id in ids {
            self.check_task_id(id)?;
            let file = self.task_file(spec, id);
            if !file.exists() {
                bail!("tarefa {id} não encontrada em {spec}");
            }
            if !files.contains(&file) {
                files.push(file);
            }
        }
        Ok(files)
    }

    fn approval_problems(&self, spec: &str, files: &[PathBuf]) -> Result<Vec<String>> {
        let mut problems = Vec::new();
        for file in files {
            let id = task_id_of(file);
            let status = status_of(file);
            if status != self.status.pending {
                problems.push(format!(
                    "{id}: status '{status}'; só tarefas com status '{}' são aprovadas",
                    self.status.pending
                ));
                continue;
            }
            if !self.hash_is_current(file)? {
                problems.push(format!(
                    "{id}: edição manual sem registro; registre-a com: vostok task adjust record-manual {spec} {id}"
                ));
            }
            problems.extend(self.errors_of(spec, file, EvidenceNames::Strict)?);
        }
        Ok(problems)
    }

    fn approve(&self, files: &[PathBuf]) -> Result<()> {
        let now = utc_now();
        let hash_field = self.spec_cfg("content_hash_field")?;
        let approved_at = self.spec_cfg("approved_at_field")?;
        let approved_hash = self.spec_cfg("approved_hash_field")?;
        for file in files {
            TaskDoc::at(file).set("status", &self.status.approved)?;
            TaskDoc::at(file).put(&approved_at, &now)?;
            TaskDoc::at(file).put(&approved_hash, &TaskDoc::at(file).get(&hash_field)?)?;
            self.store_structure_hash(file)?;
        }
        Ok(())
    }

    // --- adjust ---

    fn run_reuse(&self, command: ReuseCommand) -> Result<()> {
        match command {
            ReuseCommand::Candidates { spec_id } => {
                let spec = spec_id
                    .filter(|spec| !spec.is_empty())
                    .ok_or_else(|| usage(REUSE_USAGE))?;
                print!("{}", self.reuse_candidates_report(&spec)?);
                Ok(())
            }
            ReuseCommand::Apply {
                spec_id,
                task_id,
                file,
                de,
                motivo,
            } => {
                let filled = |value: Option<String>| value.filter(|value| !value.is_empty());
                let (Some(spec), Some(task), Some(file)) =
                    (filled(spec_id), filled(task_id), filled(file))
                else {
                    return Err(usage(REUSE_USAGE));
                };
                if de.len() != 3 {
                    return Err(usage(REUSE_USAGE));
                }
                self.reuse_apply(
                    &spec,
                    &task,
                    &file,
                    [&de[0], &de[1], &de[2]],
                    motivo.as_deref(),
                )
            }
        }
    }

    fn run_adjust(&self, command: AdjustCommand) -> Result<()> {
        match command {
            AdjustCommand::RecordManual { spec_id, task_id } => {
                let (spec, task) = given(spec_id, task_id, ADJUST_USAGE)?;
                self.record_manual(&spec, &task)
            }
            AdjustCommand::Validate { spec_id, task_id } => {
                let (spec, task) = given(spec_id, task_id, ADJUST_USAGE)?;
                self.validate(&spec, &task)
            }
            AdjustCommand::Record {
                spec_id,
                task_id,
                summary,
                revisor,
                ensaio,
            } => {
                let (spec, task) = given(spec_id, task_id, ADJUST_USAGE)?;
                let summary = summary.ok_or_else(|| usage(ADJUST_USAGE))?;
                self.record(&spec, &task, &summary, revisor, ensaio)
            }
        }
    }

    /// Caminho de uma tarefa que pode ser ajustada: qualquer status menos `done`.
    fn adjustable_task(&self, spec: &str, task: &str) -> Result<PathBuf> {
        let file = self.find_task(spec, task)?;
        let status = status_of(&file);
        let adjustable = [
            &self.status.pending,
            &self.status.approved,
            &self.status.queued,
            &self.status.in_progress,
            &self.status.awaiting_review,
            &self.status.executed,
            &self.status.validating,
            &self.status.blocked,
        ];
        if !adjustable.contains(&&status) {
            bail!(
                "a tarefa {task} está com status '{status}'; tarefas com status '{}' não são ajustadas",
                self.status.done
            );
        }
        Ok(file)
    }

    fn record_manual(&self, spec: &str, task: &str) -> Result<()> {
        let file = self.adjustable_task(spec, task)?;
        if self.hash_is_current(&file)? {
            println!("Nenhuma edição manual.");
            return Ok(());
        }
        let summary = self.manual_summary(&file)?;
        let origin = self.spec_cfg("adjustment_origins.manual")?;
        let count = self.record_adjustment(&file, &origin, &summary)?;
        println!("Ajuste manual {count} registrado em {task}: {summary}");
        self.drop_approval(&file, task)?;
        self.restart_after_adjustment(&file, task, &summary, count)?;
        let loops = self.adjustment_loops(spec, task, &file)?;
        let errors = self.errors_of(spec, &file, EvidenceNames::Normalizable)?;
        if !errors.is_empty() {
            println!("Problemas de validação:\n{}", errors.join("\n"));
        }
        print!(
            "{}",
            loops::block_for(&self.harness, &Scope::Spec(spec.to_string()), &loops)
        );
        Ok(())
    }

    fn validate(&self, spec: &str, task: &str) -> Result<()> {
        let file = self.adjustable_task(spec, task)?;
        if TaskDoc::at(&file).restore_record(&self.harness)? {
            println!("{task}: registro.md restaurado pelo template");
        }
        let errors = self.errors_of(spec, &file, EvidenceNames::Normalizable)?;
        let scope = Scope::Spec(spec.to_string());
        let key = loops::counter_key(Signal::RejectedValidation, &Target::Spec(spec.to_string()));
        let mut counters = Counters::open(&self.harness, &scope);
        if !errors.is_empty() {
            let count = counters.streak(&key, "recusada");
            counters.save();
            let found = loops::observe(
                &self.harness,
                &scope,
                Observation {
                    signal: Signal::RejectedValidation,
                    target: Target::Spec(spec.to_string()),
                    signature: loops::signature(&["validacao-recusada", spec]),
                    count,
                    detail: format!("{count} validações recusadas seguidas; a última em {task}"),
                },
            );
            print!(
                "{}",
                loops::block_for(
                    &self.harness,
                    &scope,
                    &found.into_iter().collect::<Vec<_>>()
                )
            );
            bail!("a tarefa {task} tem problemas:\n{}", errors.join("\n"));
        }
        counters.reset(&key);
        counters.save();
        print_renames(
            "Nomes de evidência com caminho, trocados pelo nome do arquivo no vostok task adjust record (nada foi alterado):",
            &self.evidence_renames(&file)?.1,
        );
        println!("Tarefa {task} válida: {}", file.display());
        self.print_dashdash_warnings(&file)?;
        for warning in falha_problems(&self.evidence_entries(&TaskDoc::at(&file).text()?)?).1 {
            println!("{warning}");
        }
        self.print_baseline_failures(&file)
    }

    /// Avisa a `Falha` que já aparece na saída gravada no baseline, antes da mudança.
    fn print_baseline_failures(&self, file: &Path) -> Result<()> {
        let Some(sub) = self.evidence_baseline_dir() else {
            return Ok(());
        };
        let baseline = self.evidence_dir(file)?.join("baseline").join(sub);
        if !baseline.is_dir() {
            return Ok(());
        }
        let entries = self.evidence_entries(&TaskDoc::at(file).text()?)?;
        for line in snippet_warnings(
            &entries,
            &baseline,
            Which::FalhaOnly,
            &self.evidence_print(),
        ) {
            println!("{line}");
        }
        Ok(())
    }

    fn record(
        &self,
        spec: &str,
        task: &str,
        summary: &str,
        revisor: bool,
        ensaio: bool,
    ) -> Result<()> {
        let summary = clean_summary(summary)?;
        let file = self.adjustable_task(spec, task)?;
        let errors = self.errors_of(spec, &file, EvidenceNames::Normalizable)?;
        if !errors.is_empty() {
            bail!(
                "a tarefa {task} tem problemas; nenhum ajuste registrado:\n{}",
                errors.join("\n")
            );
        }
        // O nome com caminho vira o nome do arquivo antes do registro, que grava o hash.
        let (content, renames) = self.evidence_renames(&file)?;
        if !renames.is_empty() {
            TaskDoc::at(&file).write_text(&content)?;
        }
        print_renames(
            "Nomes de evidência com caminho trocados pelo nome do arquivo:",
            &renames,
        );
        let origin = if ensaio {
            self.spec_cfg("adjustment_origins.rehearsal")
                .unwrap_or_else(|_| "ensaio".to_string())
        } else if revisor {
            self.spec_cfg("adjustment_origins.reviewer")
                .unwrap_or_else(|_| "revisor".to_string())
        } else {
            self.spec_cfg("adjustment_origins.agent")?
        };
        let count = self.record_adjustment(&file, &origin, &summary)?;
        println!("Ajuste {count} registrado em {task}: {}", file.display());
        self.drop_approval(&file, task)?;
        let loops = self.adjustment_loops(spec, task, &file)?;
        let result = self.restart_after_adjustment(&file, task, &summary, count);
        print!(
            "{}",
            loops::block_for(&self.harness, &Scope::Spec(spec.to_string()), &loops)
        );
        result
    }

    /// Voltas do número de ajustes da tarefa e do achado do revisor que volta (RF-04).
    fn adjustment_loops(&self, spec: &str, task: &str, file: &Path) -> Result<Vec<Loop>> {
        let rows = adjustment_rows(&TaskDoc::at(file).text()?, &self.history_heading()?);
        let scope = Scope::Spec(spec.to_string());
        let mut counts: Vec<(String, usize)> = Vec::new();
        for (origin, _) in &rows {
            match counts.iter_mut().find(|(name, _)| name == origin) {
                Some((_, n)) => *n += 1,
                None => counts.push((origin.clone(), 1)),
            }
        }
        let by_origin = counts
            .iter()
            .map(|(origin, n)| format!("{origin} {n}"))
            .collect::<Vec<_>>()
            .join(", ");
        let mut loops = Vec::new();
        let total = Observation {
            signal: Signal::TaskAdjustments,
            target: Target::Task(task.to_string()),
            signature: loops::signature(&[spec, task]),
            count: rows.len() as u32,
            detail: format!("por origem: {by_origin}"),
        };
        loops.extend(loops::observe(&self.harness, &scope, total));
        let reviewer = self
            .spec_cfg("adjustment_origins.reviewer")
            .unwrap_or_else(|_| "revisor".to_string());
        if let Some((origin, summary)) = rows.last() {
            if *origin == reviewer {
                let signature = finding_signature(task, summary);
                let times = rows
                    .iter()
                    .filter(|(o, s)| *o == reviewer && finding_signature(task, s) == signature)
                    .count();
                if times >= 2 {
                    loops.extend(loops::record(
                        &self.harness,
                        &scope,
                        Observation {
                            signal: Signal::TaskAdjustments,
                            target: Target::Task(task.to_string()),
                            signature,
                            count: times as u32,
                            detail: format!("achado reaberto: {summary}"),
                        },
                    ));
                }
            }
        }
        Ok(loops)
    }

    /// Devolve uma tarefa aprovada para pending e avisa. Não faz nada nas demais.
    fn drop_approval(&self, file: &Path, task: &str) -> Result<()> {
        if status_of(file) != self.status.approved {
            return Ok(());
        }
        if self.has_baseline(file)? {
            println!(
                "Ajuste em tarefa já iniciada: {task} continua '{}', com a aprovação mantida.",
                self.status.approved
            );
            return Ok(());
        }
        TaskDoc::at(file).set("status", &self.status.pending)?;
        TaskDoc::at(file).put(&self.spec_cfg("approved_at_field")?, "null")?;
        TaskDoc::at(file).put(&self.spec_cfg("approved_hash_field")?, "null")?;
        println!(
            "Aprovação de {task} derrubada: o status voltou para '{}'; aprove-a de novo antes de executar.",
            self.status.pending
        );
        Ok(())
    }

    /// Reinicia a execução e acerta as conferências pelo que o ajuste mudou nas evidências: a previsão
    /// vem da cópia da Verificação anterior, que é regravada por último.
    fn restart_after_adjustment(
        &self,
        file: &Path,
        task: &str,
        summary: &str,
        count: u64,
    ) -> Result<()> {
        let running = self.is_running(&status_of(file));
        let forecast = if running {
            self.adjustment_forecast(file)?
        } else {
            Vec::new()
        };
        self.restart_after_task_adjustment(file, task, summary)?;
        if !forecast.is_empty() {
            println!("{}", forecast_line(&forecast));
            self.apply_forecast(file, &forecast, count)?;
        }
        if running && self.has_baseline(file)? {
            self.save_previous_verification(file)?;
        }
        self.store_structure_hash(file)?;
        Ok(())
    }

    /// Texto da "Verificação" e das evidências de agora: o arquivo de verificação da pasta ou a
    /// seção de Execução do arquivo único.
    fn verification_text(&self, file: &Path) -> Result<String> {
        if is_task_folder(file) {
            return read(&file.join(&layout().verification));
        }
        let content = TaskDoc::at(file).text()?;
        Ok(markdown_section(&content, &self.cfg("execution_section")?).unwrap_or_default())
    }

    fn previous_verification_path(&self, file: &Path) -> Result<PathBuf> {
        Ok(self
            .evidence_dir(file)?
            .join("baseline")
            .join(&layout().verification))
    }

    /// Guarda a Verificação de agora no baseline, para o próximo ajuste dizer o que mudou nas evidências.
    fn save_previous_verification(&self, file: &Path) -> Result<()> {
        let path = self.previous_verification_path(file)?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        write(&path, &self.verification_text(file)?)
    }

    /// Texto no formato de uma tarefa, com a seção de Execução, para ler as evidências de uma cópia.
    fn execution_text(&self, verification: &str) -> Result<String> {
        Ok(format!(
            "## {}\n\n{verification}\n",
            self.cfg("execution_section")?
        ))
    }

    /// Comando de cada evidência: o da própria linha ou o do rótulo na "Verificação".
    fn evidence_commands(
        &self,
        content: &str,
        entries: &[EvidenceEntry],
    ) -> Result<HashMap<String, String>> {
        let block = verify_block(&self.subsection(content, "verify_subsection")?);
        let labeled: HashMap<String, String> = labeled_commands(&block, &self.verify_label())
            .into_iter()
            .collect();
        Ok(entries
            .iter()
            .map(|entry| {
                let command = labeled
                    .get(&entry.name)
                    .cloned()
                    .unwrap_or_else(|| entry.rest.clone());
                (entry.name.clone(), command)
            })
            .collect())
    }

    /// O que o ajuste faz com a conferência de cada evidência conferida, comparando a cópia da
    /// Verificação anterior com a de agora. Sem a cópia (tarefa antiga), não há previsão.
    fn adjustment_forecast(&self, file: &Path) -> Result<Vec<EvidenceFate>> {
        let path = self.previous_verification_path(file)?;
        if !path.is_file() {
            return Ok(Vec::new());
        }
        let before_text = self.execution_text(&read(&path)?)?;
        let after_text = self.execution_text(&self.verification_text(file)?)?;
        let before = self.evidence_entries(&before_text)?;
        let after = self.evidence_entries(&after_text)?;
        let before_commands = self.evidence_commands(&before_text, &before)?;
        let after_commands = self.evidence_commands(&after_text, &after)?;
        let reviews = self.reviews(file, &TaskDoc::at(file).text()?)?;
        let mut forecast = Vec::new();
        for (index, old) in before.iter().enumerate() {
            let reviewed = current_review(&reviews, &old.name)
                .is_some_and(|record| record.mark == ReviewMark::Accepted);
            if !reviewed {
                continue;
            }
            let id = evidence_id(index);
            let name = old.name.clone();
            let Some((position, new)) = after
                .iter()
                .enumerate()
                .find(|(_, entry)| entry.name == old.name)
            else {
                forecast.push(EvidenceFate::Dropped {
                    id,
                    name,
                    reason: "evidência removida",
                });
                continue;
            };
            if new.kind != old.kind {
                forecast.push(EvidenceFate::Dropped {
                    id,
                    name,
                    reason: "tipo mudou",
                });
            } else if after_commands.get(&name) != before_commands.get(&name) {
                forecast.push(EvidenceFate::Dropped {
                    id,
                    name,
                    reason: "comando mudou",
                });
            } else {
                forecast.push(EvidenceFate::Kept {
                    id: evidence_id(position),
                    name,
                    snippet_changed: SNIPPET_FIELDS
                        .iter()
                        .any(|field| old.fields.get(*field) != new.fields.get(*field)),
                });
            }
        }
        Ok(forecast)
    }

    /// Tira do `conferencias.md` a conferência derrubada e marca a mantida sob o trecho anterior. A
    /// tarefa em arquivo único não tem o arquivo e fica só com a previsão.
    fn apply_forecast(&self, file: &Path, forecast: &[EvidenceFate], count: u64) -> Result<()> {
        if !is_task_folder(file) || !file.join(REVIEWS_FILE).is_file() {
            return Ok(());
        }
        let mut records = parse_reviews(&read(&file.join(REVIEWS_FILE))?, &task_id_of(file));
        let mut changed = false;
        for fate in forecast {
            match fate {
                EvidenceFate::Dropped { id, name, reason } => {
                    let before = records.len();
                    records.retain(|record| record.name != *name);
                    if records.len() < before {
                        changed = true;
                        self.record_step(
                            file,
                            "conferência",
                            "ajuste",
                            &format!("{id} derrubada: {reason}"),
                        )?;
                    }
                }
                EvidenceFate::Kept {
                    name,
                    snippet_changed: true,
                    ..
                } => {
                    for record in records.iter_mut().filter(|record| {
                        record.name == *name && record.mark == ReviewMark::Accepted
                    }) {
                        record.text = mark_previous_snippet(&record.text, count);
                        changed = true;
                    }
                }
                EvidenceFate::Kept { .. } => {}
            }
        }
        if changed {
            write_reviews(file, &records)?;
        }
        Ok(())
    }

    /// Devolve uma tarefa em execução para in_progress, com tentativas e resultados zerados, mantendo o
    /// baseline e a aprovação. Não faz nada nas demais.
    fn restart_execution(&self, file: &Path, task: &str, summary: &str) -> Result<()> {
        if !self.is_running(&status_of(file)) {
            return Ok(());
        }
        let tested = self.tested_code(file)?;
        if tested != TestedCode::Same {
            return self.reset_execution(file, task, summary, tested == TestedCode::CodeChanged);
        }
        let in_progress = self.running_status(file);
        TaskDoc::at(file).set("status", &in_progress)?;
        TaskDoc::at(file).set("attempts", "0")?;
        TaskDoc::at(file).set("evidence_result", "null")?;
        self.record_step(
            file,
            "ajuste",
            &in_progress,
            &format!("{summary}; testes mantidos"),
        )?;
        println!(
            "Ajuste em execução: {task} voltou para '{in_progress}'; testes e regressão mantidos (Verificação igual)."
        );
        Ok(())
    }

    /// Status da tarefa em execução depois de um ajuste: a tarefa na fila ainda não começou e
    /// continua na fila.
    fn running_status(&self, file: &Path) -> String {
        if status_of(file) == self.status.queued {
            self.status.queued.clone()
        } else {
            self.status.in_progress.clone()
        }
    }

    fn reset_execution(
        &self,
        file: &Path,
        task: &str,
        summary: &str,
        code_changed: bool,
    ) -> Result<()> {
        let in_progress = self.running_status(file);
        TaskDoc::at(file).set("status", &in_progress)?;
        reset_results(file)?;
        self.record_step(file, "ajuste", &in_progress, summary)?;
        let code_changed = if code_changed {
            "; o código de \"Mudar\" mudou depois dos testes"
        } else {
            ""
        };
        println!(
            "Ajuste em execução: {task} voltou para '{in_progress}', com tentativas e resultados zerados e o baseline mantido{code_changed}."
        );
        Ok(())
    }

    /// Ajuste leve: a estrutura da tarefa (tudo menos as evidências e os pares rotulados) e o
    /// código de "Mudar" são os mesmos dos testes aprovados. `None` na tarefa sem a impressão da
    /// estrutura, aprovada antes da SPEC-075.
    fn light_adjustment(&self, file: &Path) -> Result<Option<bool>> {
        let doc = TaskDoc::at(file);
        let Some(structure) = recorded_hash(&doc, "structure_hash") else {
            return Ok(None);
        };
        // O `reset_results` não apaga o `tests_code_hash`: sem testes aprovados, não há o que manter.
        if doc.get("tests_result").unwrap_or_default() != "passed" {
            return Ok(Some(false));
        }
        if structure != self.structure_hash(&doc.text()?)? {
            return Ok(Some(false));
        }
        let code = self.code_fingerprint(file)?;
        Ok(Some(
            recorded_hash(&doc, "tests_code_hash").is_some_and(|tested| tested == code),
        ))
    }

    fn keep_tests_after_light_adjustment(
        &self,
        file: &Path,
        task: &str,
        summary: &str,
    ) -> Result<()> {
        let in_progress = self.running_status(file);
        TaskDoc::at(file).set("status", &in_progress)?;
        TaskDoc::at(file).set("evidence_result", "null")?;
        self.record_step(
            file,
            "ajuste",
            &in_progress,
            &format!("ajuste leve: {summary}"),
        )?;
        println!("Ajuste em execução: {task} voltou para '{in_progress}'.");
        println!("Ajuste leve: testes e regressão mantidos.");
        Ok(())
    }

    fn restart_after_task_adjustment(&self, file: &Path, task: &str, summary: &str) -> Result<()> {
        if !self.is_running(&status_of(file)) {
            return Ok(());
        }
        match self.light_adjustment(file)? {
            None => self.restart_execution(file, task, summary),
            Some(true) => self.keep_tests_after_light_adjustment(file, task, summary),
            Some(false) => {
                let code_changed = self.code_changed_after_tests(file)?;
                self.reset_execution(file, task, summary, code_changed)
            }
        }
    }

    /// Compara o que os testes aprovados testaram com a Verificação, o Baseline e o código de
    /// "Mudar" de agora. Sem testes aprovados ou sem as impressões (tarefa antiga), nada é mantido.
    fn tested_code(&self, file: &Path) -> Result<TestedCode> {
        let doc = TaskDoc::at(file);
        if doc.get("tests_result").unwrap_or_default() != "passed" {
            return Ok(TestedCode::Unknown);
        }
        let (Some(code), Some(checks)) = (
            recorded_hash(&doc, "tests_code_hash"),
            recorded_hash(&doc, "tests_checks_hash"),
        ) else {
            return Ok(TestedCode::Unknown);
        };
        if checks != self.checks_hash(&doc.text()?)? {
            return Ok(TestedCode::ChecksChanged);
        }
        if code != self.code_fingerprint(file)? {
            return Ok(TestedCode::CodeChanged);
        }
        Ok(TestedCode::Same)
    }

    /// Testes aprovados de um código de "Mudar" diferente do atual. Sem a impressão (tarefa antiga),
    /// não há o que comparar.
    fn code_changed_after_tests(&self, file: &Path) -> Result<bool> {
        let doc = TaskDoc::at(file);
        if doc.get("tests_result").unwrap_or_default() != "passed" {
            return Ok(false);
        }
        match recorded_hash(&doc, "tests_code_hash") {
            Some(code) => Ok(code != self.code_fingerprint(file)?),
            None => Ok(false),
        }
    }

    /// Impressão do código (formato 2): a impressão dos itens de "Mudar", lidos da raiz do projeto.
    fn code_fingerprint(&self, file: &Path) -> Result<String> {
        let content = TaskDoc::at(file).text()?;
        let paths: Vec<String> = change_items(&self.subsection(&content, "change_subsection")?)
            .into_iter()
            .map(|(_, path)| path)
            .collect();
        self.paths_fingerprint(paths)
    }

    /// Impressão (formato 2) dos caminhos citados, em ordem e sem repetidos.
    fn paths_fingerprint(&self, paths: Vec<String>) -> Result<String> {
        Ok(self.cited_inputs(paths)?.fingerprint)
    }

    /// Impressão (formato 2) das entradas de uma evidência: a árvore do projeto sem `Depende:`,
    /// senão os caminhos dele.
    fn inputs_fingerprint(&self, depends: &[String]) -> Result<String> {
        Ok(self.inputs_print(depends)?.fingerprint)
    }

    /// Impressão das entradas e os arquivos lidos: a árvore sem `Depende:`, senão os caminhos dele.
    pub(super) fn inputs_print(&self, depends: &[String]) -> Result<InputsPrint> {
        if depends.is_empty() {
            self.tree_inputs()
        } else {
            self.cited_inputs(depends.to_vec())
        }
    }

    /// Itens dos caminhos citados: o arquivo citado conta mesmo ignorado e o link citado é seguido
    /// uma vez; a pasta conta com os arquivos não ignorados, e a pasta ignorada é percorrida no
    /// disco sem as pastas pesadas, com um aviso. Fora do git, as pastas são percorridas no disco.
    fn cited_inputs(&self, paths: Vec<String>) -> Result<InputsPrint> {
        let root = self.project_root()?;
        let mut paths: Vec<String> = paths.iter().map(|path| normalized_cited(path)).collect();
        paths.sort();
        paths.dedup();
        let git = inside_git(&root);
        let mut items = BTreeMap::new();
        let mut listed_dirs = Vec::new();
        for path in paths {
            let full = root.join(&path);
            let Ok(metadata) = fs::symlink_metadata(&full) else {
                items.insert(path, ItemRead::Cited);
                continue;
            };
            if metadata.file_type().is_symlink() {
                let points_to_dir = fs::metadata(&full).is_ok_and(|target| target.is_dir());
                items.insert(path.clone(), ItemRead::Cited);
                if points_to_dir {
                    walk_files(&root, &path, &mut items, &mut Vec::new())?;
                }
            } else if !metadata.is_dir() {
                items.insert(path, ItemRead::Cited);
            } else if !git {
                walk_files(&root, &path, &mut items, &mut Vec::new())?;
            } else if git_ignored(&root, &path) {
                let mut skipped = Vec::new();
                walk_files(&root, &path, &mut items, &mut skipped)?;
                if !skipped.is_empty() {
                    eprintln!(
                        "Aviso: a pasta {path} está no .gitignore e foi percorrida sem {}.",
                        skipped.join(", ")
                    );
                }
            } else {
                listed_dirs.push(path);
            }
        }
        if !listed_dirs.is_empty() {
            let mut args = vec![
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
                "--",
            ];
            args.extend(listed_dirs.iter().map(String::as_str));
            let entries = git_listing(&root, &args).unwrap_or_default();
            add_git_entries(&root, "", entries, &mut items);
        }
        self.drop_listed_work_items(&root, &mut items);
        Ok(print_items(&root, &items))
    }

    /// SHA-256 do Baseline seguido da Verificação, sem as Evidências, que um ajuste pode mudar
    /// sem mudar o que foi testado.
    fn checks_hash(&self, content: &str) -> Result<String> {
        let text = format!(
            "{}\n{}",
            self.subsection(content, "baseline_subsection")?,
            self.subsection(content, "verify_subsection")?
        );
        Ok(sha256_hex(text.as_bytes()))
    }

    /// Impressão da estrutura: a seção de Execução sem a subseção de evidências, sem os pares
    /// rotulados da Verificação e com os critérios desmarcados (RF-01).
    fn structure_hash(&self, content: &str) -> Result<String> {
        let section =
            markdown_section(content, &self.cfg("execution_section")?).unwrap_or_default();
        let evidence = format!("### {}", self.cfg("evidence_subsection")?);
        let verify = format!("### {}", self.cfg("verify_subsection")?);
        let label = self.verify_label();
        let mut parts: Vec<(String, Vec<&str>)> = vec![(String::new(), Vec::new())];
        let mut in_code = false;
        for line in section.lines() {
            if line.trim_start().starts_with("```") {
                in_code = !in_code;
            } else if !in_code && line.starts_with("### ") {
                parts.push((line.trim_end().to_string(), vec![line]));
                continue;
            }
            if let Some((_, lines)) = parts.last_mut() {
                lines.push(line);
            }
        }
        let kept: Vec<String> = parts
            .into_iter()
            .filter(|(title, _)| *title != evidence)
            .map(|(title, lines)| {
                let text = lines.join("\n");
                if title == verify {
                    without_labeled_pairs(&text, &label)
                } else {
                    text
                }
            })
            .collect();
        Ok(sha256_hex(unchecked(&kept.join("\n")).as_bytes()))
    }

    /// SHA-256 do Baseline seguido da Verificação sem os pares rotulados (RF-04).
    fn core_hash(&self, content: &str) -> Result<String> {
        let text = format!(
            "{}\n{}",
            self.subsection(content, "baseline_subsection")?,
            without_labeled_pairs(
                &self.subsection(content, "verify_subsection")?,
                &self.verify_label()
            )
        );
        Ok(sha256_hex(text.as_bytes()))
    }

    fn store_structure_hash(&self, file: &Path) -> Result<()> {
        let hash = self.structure_hash(&TaskDoc::at(file).text()?)?;
        TaskDoc::at(file).put("structure_hash", &hash)
    }

    /// Impressão da árvore do projeto (formato 2).
    fn tree_fingerprint(&self) -> Result<String> {
        Ok(self.tree_inputs()?.fingerprint)
    }

    /// Itens da árvore do projeto: os arquivos versionados e os não ignorados, fora da pasta de
    /// trabalho do harness, que muda a cada comando da tarefa. Fora do git, todos os arquivos, sem
    /// as pastas pesadas.
    fn tree_inputs(&self) -> Result<InputsPrint> {
        let root = self.project_root()?;
        let mut items = BTreeMap::new();
        if inside_git(&root) {
            let entries = git_listing(
                &root,
                &[
                    "ls-files",
                    "-z",
                    "--cached",
                    "--others",
                    "--exclude-standard",
                ],
            )
            .unwrap_or_default();
            add_git_entries(&root, "", entries, &mut items);
        } else {
            walk_files(&root, "", &mut items, &mut Vec::new())?;
        }
        self.drop_listed_work_items(&root, &mut items);
        Ok(print_items(&root, &items))
    }

    /// Tira os itens listados dentro da pasta de trabalho do harness; os citados ficam.
    fn drop_listed_work_items(&self, root: &Path, items: &mut BTreeMap<String, ItemRead>) {
        let Some(work) = self.work_dir_relative(root) else {
            return;
        };
        let inside = format!("{work}/");
        items.retain(|path, read| {
            matches!(read, ItemRead::Cited) || (*path != work && !path.starts_with(&inside))
        });
    }

    /// Pasta de trabalho do harness (a que contém as tarefas), relativa à raiz do projeto.
    fn work_dir_relative(&self, root: &Path) -> Option<String> {
        work_dir_of(&self.tasks_root, root)
    }

    fn run_code_hash(&self, file: &Path, reuse: VerificationReuse) -> Result<String> {
        match reuse {
            VerificationReuse::Arvore => self.tree_fingerprint(),
            _ => self.code_fingerprint(file),
        }
    }

    fn run_record_path(&self, file: &Path) -> Result<PathBuf> {
        Ok(self.evidence_dir(file)?.join("validation/run.yml"))
    }

    /// Grava a rodada da Verificação que passou, para reaproveitamento; com `nunca`, apaga a que
    /// houver e devolve `false`.
    fn record_run(&self, file: &Path, source: &str) -> Result<bool> {
        let reuse = self.verification_reuse();
        if reuse == VerificationReuse::Nunca {
            self.forget_run(file)?;
            return Ok(false);
        }
        let root = self.project_root()?;
        let commit =
            git_text(&root, &["rev-parse", "--short", "HEAD"]).unwrap_or_else(|| "-".into());
        let text = TaskDoc::at(file).text()?;
        let labels: Vec<String> = labeled_commands(
            &verify_block(&self.subsection(&text, "verify_subsection")?),
            &self.verify_label(),
        )
        .into_iter()
        .map(|(name, command)| format!("  {name}: {}\n", sha256_hex(command.as_bytes())))
        .collect();
        let labels = if labels.is_empty() {
            "labels: {}\n".to_string()
        } else {
            format!("labels:\n{}", labels.concat())
        };
        let record = format!(
            "source: {source}\nat: {}\nexit_code: 0\ncommit: {commit}\nreuse: {}\nchecks_hash: {}\ncode_hash: {}\ncore_hash: {}\n{labels}",
            utc_now(),
            reuse.as_str(),
            self.checks_hash(&text)?,
            self.run_code_hash(file, reuse)?,
            self.core_hash(&text)?
        );
        let path = self.run_record_path(file)?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&path, record)?;
        Ok(true)
    }

    /// A última rodada que passou, quando a impressão dela é igual à calculada agora (RN-01).
    fn valid_run(&self, file: &Path) -> Result<Option<ValidRun>> {
        let reuse = self.verification_reuse();
        if reuse == VerificationReuse::Nunca {
            return Ok(None);
        }
        let Ok(record) = fs::read_to_string(self.run_record_path(file)?) else {
            return Ok(None);
        };
        let field = |key: &str| {
            record
                .lines()
                .find_map(|line| line.strip_prefix(&format!("{key}: ")))
                .unwrap_or_default()
                .trim()
                .to_string()
        };
        if field("exit_code") != "0" || field("reuse") != reuse.as_str() {
            return Ok(None);
        }
        if field("checks_hash") != self.checks_hash(&TaskDoc::at(file).text()?)?
            || field("code_hash") != self.run_code_hash(file, reuse)?
        {
            return Ok(None);
        }
        Ok(Some(ValidRun {
            source: field("source"),
            at: field("at"),
            compared: match reuse {
                VerificationReuse::Arvore => "árvore",
                _ => "Mudar",
            },
        }))
    }

    /// Grava o resultado da rodada válida como o de testes que passaram, sem rodar a Verificação
    /// nem contar tentativa (RF-04, RN-04).
    fn reuse_run(&self, file: &Path, task: &str, run: &ValidRun) -> Result<()> {
        let validation = self.evidence_dir(file)?.join("validation");
        let source = validation.join(format!("{}.out", run.source));
        let target = validation.join("tests.out");
        if source != target && source.is_file() {
            fs::copy(&source, &target)?;
        }
        TaskDoc::at(file).set("status", &self.status.validating)?;
        TaskDoc::at(file).set("tests_result", "passed")?;
        let checks = self.checks_hash(&TaskDoc::at(file).text()?)?;
        TaskDoc::at(file).put("tests_code_hash", &self.code_fingerprint(file)?)?;
        TaskDoc::at(file).put("tests_checks_hash", &checks)?;
        TaskDoc::at(file).put("core_hash", &self.core_hash(&TaskDoc::at(file).text()?)?)?;
        let detail = format!(
            "testes reaproveitados da rodada de {} (Verificação, Baseline e {} iguais)",
            run.at, run.compared
        );
        self.record_step(file, "testes", "passed", &detail)?;
        println!(
            "Testes de {task} reaproveitados da rodada de {} (Verificação, Baseline e {} iguais).",
            run.at, run.compared
        );
        Ok(())
    }

    /// A rodada que passou com o mesmo núcleo da Verificação e o mesmo código: só os rótulos
    /// novos ou mudados desde ela precisam rodar (RF-04). Rodada antiga, sem `core_hash`, não vale.
    fn label_run(&self, file: &Path) -> Result<Option<LabelRun>> {
        let reuse = self.verification_reuse();
        if reuse == VerificationReuse::Nunca {
            return Ok(None);
        }
        let Ok(record) = fs::read_to_string(self.run_record_path(file)?) else {
            return Ok(None);
        };
        let field = |key: &str| record_field(&record, key);
        if field("exit_code") != "0" || field("reuse") != reuse.as_str() {
            return Ok(None);
        }
        let text = TaskDoc::at(file).text()?;
        let core = field("core_hash");
        if core.is_empty()
            || core != self.core_hash(&text)?
            || field("code_hash") != self.run_code_hash(file, reuse)?
        {
            return Ok(None);
        }
        let Some(labels) = recorded_labels(&record) else {
            return Ok(None);
        };
        let changed = labeled_commands(
            &verify_block(&self.subsection(&text, "verify_subsection")?),
            &self.verify_label(),
        )
        .into_iter()
        .filter(|(name, command)| labels.get(name) != Some(&sha256_hex(command.as_bytes())))
        .collect();
        Ok(Some(LabelRun {
            source: field("source"),
            at: field("at"),
            changed,
        }))
    }

    /// Roda só os rótulos novos ou mudados e grava o resultado como o de testes que passaram,
    /// mantendo as saídas dos rótulos que não mudaram.
    fn rerun_labels(&self, file: &Path, task: &str, run: LabelRun) -> Result<()> {
        let validation = self.evidence_dir(file)?.join("validation");
        if !run.changed.is_empty() {
            let verify_dir = self.verify_dir(file)?;
            fs::create_dir_all(&verify_dir)?;
            for (name, _) in &run.changed {
                let output = verify_dir.join(name);
                if output.exists() {
                    fs::remove_file(output)?;
                }
            }
            let label = self.verify_label();
            let block = run
                .changed
                .iter()
                .map(|(name, command)| format!("{label} {name}\n{command}"))
                .collect::<Vec<String>>()
                .join("\n");
            let block = labeled_block(
                &block,
                &verify_labels(&block, &label),
                &fs::canonicalize(&verify_dir)?,
            );
            let (code, path) = self.run_verification(file, &block, "labels.out")?;
            if code != 0 {
                return self.fail_tests(file, task, code, &path);
            }
        }
        let source = validation.join(format!("{}.out", run.source));
        let target = validation.join("tests.out");
        if source != target && source.is_file() {
            fs::copy(&source, &target)?;
        }
        TaskDoc::at(file).set("status", &self.status.validating)?;
        TaskDoc::at(file).set("tests_result", "passed")?;
        let text = TaskDoc::at(file).text()?;
        TaskDoc::at(file).put("tests_code_hash", &self.code_fingerprint(file)?)?;
        TaskDoc::at(file).put("tests_checks_hash", &self.checks_hash(&text)?)?;
        TaskDoc::at(file).put("core_hash", &self.core_hash(&text)?)?;
        self.record_run(file, "tests")?;
        let names = if run.changed.is_empty() {
            "nenhum".to_string()
        } else {
            run.changed
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<&str>>()
                .join(", ")
        };
        self.record_step(
            file,
            "testes",
            "passed",
            &format!(
                "testes reaproveitados da rodada de {}; rótulos rodados: {names}",
                run.at
            ),
        )?;
        println!(
            "Testes de {task} reaproveitados da rodada de {}; rodados só os rótulos novos ou mudados: {names}.",
            run.at
        );
        Ok(())
    }

    fn forget_run(&self, file: &Path) -> Result<()> {
        let path = self.run_record_path(file)?;
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    /// Status de execução: in_progress, executed, validating e blocked.
    fn is_running(&self, status: &str) -> bool {
        [
            &self.status.queued,
            &self.status.in_progress,
            &self.status.awaiting_review,
            &self.status.executed,
            &self.status.validating,
            &self.status.blocked,
        ]
        .contains(&&status.to_string())
    }

    // --- start e baseline ---

    fn has_baseline(&self, file: &Path) -> Result<bool> {
        Ok(self.evidence_dir(file)?.join("baseline").is_dir())
    }

    fn start(
        &self,
        spec: &str,
        task: &str,
        model: Option<&str>,
        fila: bool,
        skip_reuse: bool,
    ) -> Result<()> {
        let model = match model.map(str::trim) {
            Some(value) if value.is_empty() || value.contains(['\n', '\r']) => {
                bail!("informe o modelo em --model")
            }
            other => other,
        };
        let file = self.find_task(spec, task)?;
        // Tarefa aprovada que já tem baseline saiu de uma espera: recomeça de onde parou.
        let restart = status_of(&file) == self.status.approved && self.has_baseline(&file)?;
        let mut blockers = self.start_blockers(spec, task, &file, restart)?;
        if blockers.is_empty() && !restart {
            blockers = self.created_conflicts(&file)?;
        }
        if !blockers.is_empty() {
            bail!(
                "a tarefa {task} não pode ser iniciada; nada foi alterado:\n{}",
                blockers.join("\n")
            );
        }
        if restart {
            return self.restart_task(&file, task, model, fila);
        }
        // O status muda antes da coleta, que pode demorar; se a coleta falhar, a tarefa continua
        // no status sem baseline, e o `vostok task baseline` coleta de novo.
        let status = self.start_status(fila);
        TaskDoc::at(&file).set("status", status)?;
        let approved_at = TaskDoc::at(&file)
            .get("approved_at")
            .unwrap_or_else(|_| "?".into());
        let mut detail = format!("aprovada em {approved_at}");
        if let Some(model) = model {
            TaskDoc::at(&file).put("model", model)?;
            detail.push_str(&format!("; modelo: {model}"));
        }
        self.record_step(&file, "início", status, &detail)?;
        TaskDoc::at(&file).store_document_hashes()?;
        let place = if fila { "na fila" } else { "em execução" };
        println!("Tarefa {task} {place}: status '{status}'. Coletando o baseline:");
        let mode = self.reuse_mode(skip_reuse);
        let (dir, baseline_detail, reused) =
            self.collect_baseline(&file, task, mode, !skip_reuse)?;
        self.record_step(&file, "baseline", "coletado", &baseline_detail)?;
        self.record_reused(&file, &reused)?;
        println!(
            "Baseline de {task} coletado em {}: {baseline_detail}",
            dir.display()
        );
        Ok(())
    }

    /// Status do início: em execução, ou na fila com `--fila`, à espera do `vostok task begin`.
    fn start_status(&self, fila: bool) -> &str {
        if fila {
            &self.status.queued
        } else {
            &self.status.in_progress
        }
    }

    /// Recomeça a tarefa desbloqueada: mantém o baseline, os hashes dos documentos e a aprovação.
    fn restart_task(&self, file: &Path, task: &str, model: Option<&str>, fila: bool) -> Result<()> {
        let status = self.start_status(fila);
        TaskDoc::at(file).set("status", status)?;
        let mut detail = String::from("baseline mantido");
        if let Some(model) = model {
            TaskDoc::at(file).put("model", model)?;
            detail.push_str(&format!("; modelo: {model}"));
        }
        self.record_step(file, "recomeço", status, &detail)?;
        let place = if fila { "na fila" } else { "em execução" };
        println!("Tarefa {task} recomeçada {place}: status '{status}', com o baseline mantido.");
        Ok(())
    }

    /// Tira da fila a tarefa que começa de fato a ser executada.
    fn begin(&self, spec: &str, task: &str) -> Result<()> {
        let file = self.find_task(spec, task)?;
        let status = status_of(&file);
        let queued = &self.status.queued;
        if status != *queued {
            bail!("a tarefa {task} está com status '{status}'; só tarefa '{queued}' sai da fila com vostok task begin; nada foi alterado");
        }
        let in_progress = &self.status.in_progress;
        TaskDoc::at(&file).set("status", in_progress)?;
        self.record_step(&file, "começo", in_progress, "saiu da fila")?;
        println!("Tarefa {task} em execução: status '{in_progress}'.");
        Ok(())
    }

    fn start_blockers(
        &self,
        spec: &str,
        task: &str,
        file: &Path,
        restart: bool,
    ) -> Result<Vec<String>> {
        let status = status_of(file);
        let approved = &self.status.approved;
        if status != *approved {
            return Ok(vec![format!(
                "a tarefa {task} está com status '{status}'; só tarefas com status '{approved}' são executadas. Peça a aprovação ao usuário (skill approve-task)"
            )]);
        }
        let mut blockers = Vec::new();
        let approved_hash = TaskDoc::at(file)
            .get(&self.spec_cfg("approved_hash_field")?)
            .unwrap_or_default();
        if restart {
            if !self.hash_is_current(file)? {
                blockers.push(format!(
                    "a tarefa {task} mudou depois do último ajuste registrado; registre o ajuste (vostok task adjust record-manual) antes de recomeçar"
                ));
            }
        } else if approved_hash != self.task_hash(file)? {
            blockers.push(format!(
                "a tarefa {task} mudou depois da aprovação; registre o ajuste (skill adjust-task) e peça a aprovação de novo"
            ));
        }
        let evidence = self.subsection(&TaskDoc::at(file).text()?, "evidence_subsection")?;
        for problem in evidence
            .lines()
            .filter(|line| !is_indented(line))
            .filter_map(evidence_name_problem)
        {
            blockers.push(format!(
                "{problem}; ajuste a tarefa (skill adjust-task) e peça a aprovação de novo"
            ));
        }
        for dependency in dependencies_of(file) {
            let dependency_file = self.task_file(spec, &dependency);
            if !dependency_file.exists() {
                blockers.push(format!("a dependência {dependency} não existe em {spec}"));
                continue;
            }
            let dependency_status = status_of(&dependency_file);
            if dependency_status != self.status.done {
                blockers.push(format!(
                    "a dependência {dependency} está com status '{dependency_status}'; ela precisa estar '{}' antes",
                    self.status.done
                ));
            }
        }
        Ok(blockers)
    }

    fn baseline(&self, spec: &str, task: &str, skip_reuse: bool) -> Result<()> {
        let file = self.find_task(spec, task)?;
        let status = status_of(&file);
        let (queued, in_progress) = (&self.status.queued, &self.status.in_progress);
        if status != *queued && status != *in_progress {
            bail!("a tarefa {task} está com status '{status}'; o baseline só é coletado com status '{queued}' ou '{in_progress}' (vostok task start)");
        }
        let conflicts = self.created_conflicts(&file)?;
        if !conflicts.is_empty() {
            bail!("{}", conflicts.join("\n"));
        }
        let mode = self.reuse_mode(skip_reuse);
        let (dir, detail, reused) = self.collect_baseline(&file, task, mode, !skip_reuse)?;
        self.record_step(&file, "baseline", "coletado", &detail)?;
        self.record_reused(&file, &reused)?;
        println!("Baseline de {task} coletado em {}: {detail}", dir.display());
        Ok(())
    }

    /// Recoleta o baseline em execução; o anterior fica em `baseline-anterior-N`.
    fn recollect_baseline(
        &self,
        spec: &str,
        task: &str,
        reason: Option<&str>,
        skip_reuse: bool,
    ) -> Result<()> {
        let reason = normalized_reason(reason.unwrap_or_default());
        if reason.is_empty() {
            bail!("informe o motivo da recoleta em --motivo, com a decisão do usuário; nada foi alterado");
        }
        let file = self.find_task(spec, task)?;
        let status = status_of(&file);
        if !self.is_running(&status) {
            bail!(
                "a tarefa {task} está com status '{status}'; só tarefas com status '{}', '{}', '{}', '{}', '{}' ou '{}' têm o baseline recoletado; nada foi alterado",
                self.status.queued,
                self.status.in_progress,
                self.status.awaiting_review,
                self.status.executed,
                self.status.validating,
                self.status.blocked
            );
        }
        let waiting = waiting_of(&file);
        if !waiting.is_empty() {
            bail!(
                "a tarefa {task} espera {}; o baseline é recoletado depois do recomeço (vostok task start); nada foi alterado",
                waiting.join(", ")
            );
        }
        let evidence = self.evidence_dir(&file)?;
        let current = evidence.join("baseline");
        if !current.is_dir() {
            bail!("o baseline de {task} não foi coletado; execute: vostok task baseline {spec} {task}");
        }
        let number = (1..)
            .find(|n| !evidence.join(format!("baseline-anterior-{n}")).exists())
            .unwrap_or(1);
        let previous = evidence.join(format!("baseline-anterior-{number}"));
        fs::rename(&current, &previous)?;
        let mode = self.reuse_mode(skip_reuse);
        let (dir, detail, reused) = match self.collect_baseline(&file, task, mode, false) {
            Ok(collected) => collected,
            Err(error) => {
                fs::rename(&previous, &current)?;
                return Err(error);
            }
        };
        let new_status = if status == self.status.blocked {
            self.status.validating.clone()
        } else {
            status
        };
        let doc = TaskDoc::at(&file);
        doc.set("status", &new_status)?;
        doc.set("regression_result", "null")?;
        doc.set("attempts", "0")?;
        clear_regression_outputs(&evidence.join("validation/regression"))?;
        self.record_step(
            &file,
            "recoleta",
            &new_status,
            &format!("baseline anterior em baseline-anterior-{number}: {reason}; {detail}"),
        )?;
        self.record_reused(&file, &reused)?;
        println!(
            "Baseline de {task} recoletado em {}: {detail}. Anterior guardado em {}. Status: '{new_status}'.",
            dir.display(),
            previous.display()
        );
        Ok(())
    }

    /// Avisa a cópia do índice, grava no histórico e leva a conferência da origem.
    fn announce_reuse(&self, file: &Path, index: usize, name: &str, entry: &Entry) -> Result<()> {
        println!(
            "- [evidência {name}] reaproveitada de {} {} {} (chave {})",
            entry.spec,
            entry.task,
            entry.evidence_id,
            &entry.key[..entry.key.len().min(8)]
        );
        self.record_step(
            file,
            "reaproveitada",
            &status_of(file),
            &reuse_detail(name, entry),
        )?;
        self.carry_review(file, &evidence_id(index), name, entry)?;
        Ok(())
    }

    /// Registra no histórico cada evidência copiada do índice no baseline.
    fn record_reused(&self, file: &Path, reused: &[String]) -> Result<()> {
        for detail in reused {
            self.record_step(file, "reaproveitada", &status_of(file), detail)?;
        }
        Ok(())
    }

    /// Grava no índice de reaproveitamento as evidências que passaram; um erro só avisa.
    fn record_candidates(&self, file: &Path, candidates: Vec<ReuseCandidate>) {
        if candidates.is_empty() {
            return;
        }
        let index = self.reuse_index();
        for candidate in candidates {
            let entry = Entry {
                key: candidate.key,
                command_hash: evidence_reuse::command_hash(&candidate.command),
                depends: candidate.depends,
                inputs: candidate.inputs,
                content_sha256: sha256_hex(&candidate.content),
                kind: candidate.kind,
                exit_code: candidate.exit_code,
                spec: spec_of(file),
                task: task_id_of(file),
                evidence_id: candidate.evidence_id,
                date: utc_now(),
            };
            if let Err(error) = index.record(entry, &candidate.content) {
                eprintln!(
                    "Aviso: a evidência {} não foi gravada no índice de reaproveitamento: {error}",
                    candidate.name
                );
            }
        }
    }

    /// Entrada e conteúdo da chave no índice; um índice inválido só avisa e a evidência roda.
    fn reuse_lookup(&self, name: &str, key: &str) -> Option<(Entry, Vec<u8>)> {
        match self.reuse_index().lookup(key) {
            Ok(found) => found,
            Err(error) => {
                eprintln!("Aviso: {error}; a evidência {name} roda sem reaproveitar.");
                None
            }
        }
    }

    /// Caminhos do `Depende:` (ordenados, sem repetidos) e impressão das entradas de cada evidência;
    /// a da árvore do projeto é calculada uma vez só.
    fn reuse_inputs(&self, text: &str, names: &[String]) -> Result<HashMap<String, ReuseInput>> {
        let dependencies = evidence_dependencies(text, &self.evidence_from_verify());
        let root = self.project_root()?;
        let mut tree: Option<(String, Vec<InputStamp>)> = None;
        let mut inputs = HashMap::new();
        for name in names {
            let mut depends = dependencies.get(name).cloned().unwrap_or_default();
            depends.sort();
            depends.dedup();
            let (fingerprint, stamps) = if depends.is_empty() {
                match &tree {
                    Some(found) => found.clone(),
                    None => {
                        let print = self.inputs_print(&depends)?;
                        let found = (
                            print.fingerprint,
                            evidence_reuse::stamps(&root, &print.files),
                        );
                        tree = Some(found.clone());
                        found
                    }
                }
            } else {
                let print = self.inputs_print(&depends)?;
                let stamps = evidence_reuse::stamps(&root, &print.files);
                (print.fingerprint, stamps)
            };
            inputs.insert(
                name.clone(),
                ReuseInput {
                    depends,
                    fingerprint,
                    stamps,
                },
            );
        }
        Ok(inputs)
    }

    /// Leva a conferência aceita da evidência de origem quando o arquivo copiado tem o mesmo hash
    /// (RN-03); devolve `true` se gravou.
    fn carry_review(&self, file: &Path, id: &str, name: &str, entry: &Entry) -> Result<bool> {
        if !is_task_folder(file) {
            return Ok(false);
        }
        let active = self.tasks_root.join(&entry.spec).join(&entry.task);
        let origin_dir = if active.join(REVIEWS_FILE).is_file() {
            active
        } else {
            self.harness
                .path("archive")?
                .join(&entry.spec)
                .join("tasks")
                .join(&entry.task)
        };
        let Ok(text) = fs::read_to_string(origin_dir.join(REVIEWS_FILE)) else {
            return Ok(false);
        };
        let Some(origin) = parse_reviews(&text, &entry.task)
            .into_iter()
            .find(|record| record.id == entry.evidence_id && record.mark == ReviewMark::Accepted)
        else {
            return Ok(false);
        };
        let dir = self.evidence_dir(file)?;
        if !self
            .review_hashes(&fs::read(dir.join(name))?)
            .matches(&origin.hash)
        {
            return Ok(false);
        }
        let source = format!("{} {} {}", entry.spec, entry.task, entry.evidence_id);
        let record = ReviewRecord {
            id: id.to_string(),
            name: name.to_string(),
            mark: ReviewMark::Accepted,
            hash: origin.hash,
            date: utc_now(),
            origin: ReviewOrigin::Reaproveitada.as_str().to_string(),
            text: format!("reaproveitada de {source}"),
        };
        let mut records = self.reviews(file, &TaskDoc::at(file).text()?)?;
        match records.iter().position(|other| other.name == record.name) {
            Some(position) => records[position] = record,
            None => records.push(record),
        }
        write_reviews(file, &records)?;
        self.record_step(
            file,
            "conferência",
            "usuário",
            &format!("{id} reaproveitada de {source}"),
        )?;
        Ok(true)
    }

    /// Mensagens dos caminhos que a tarefa cria e que já existem no projeto.
    fn created_conflicts(&self, file: &Path) -> Result<Vec<String>> {
        let root = self.project_root()?;
        Ok(self
            .created_paths(file)?
            .into_iter()
            .filter(|path| root.join(path).exists())
            .map(|path| {
                format!(
                    "'{path}' já existe, mas a tarefa o cria: o estado anterior já foi alterado; restaure o estado anterior antes de coletar o baseline"
                )
            })
            .collect())
    }

    /// Executa e grava o baseline; não grava registro nem status.
    fn collect_baseline(
        &self,
        file: &Path,
        task: &str,
        mode: ReuseMode,
        use_rehearsal: bool,
    ) -> Result<(PathBuf, String, Vec<String>)> {
        let dir = self.evidence_dir(file)?.join("baseline");
        if dir.exists() {
            bail!(
                "o baseline de {task} já foi coletado em {}; ele não é sobrescrito",
                dir.display()
            );
        }
        let content = TaskDoc::at(file).text()?;
        let commands = self.baseline_commands(&content)?;
        if commands.is_empty() {
            bail!("a tarefa {task} não tem comandos em 'Baseline'");
        }
        let root = self.project_root()?;
        let rehearsal = if use_rehearsal {
            self.start_rehearsal(file)?
        } else {
            None
        };
        let mut from_rehearsal = 0;
        // Os resultados são gravados juntos no fim: ou o baseline existe inteiro, ou não existe.
        let mut results = Vec::new();
        for (index, command) in commands.iter().enumerate() {
            if let Some((dir, record, Some(tree))) = &rehearsal {
                if let Some(saved) = rehearsed_output(
                    dir,
                    record,
                    tree,
                    rehearsal::BASELINE,
                    &format!("{:02}", index + 1),
                    command,
                ) {
                    println!("- [{}] {command} (do ensaio)", index + 1);
                    results.push(saved);
                    from_rehearsal += 1;
                    continue;
                }
            }
            println!("- [{}] {command}", index + 1);
            results.push(recorded_run(command, &root)?);
        }
        // Evidências automáticas: a saída de antes da mudança; o código de saída não impede a coleta.
        let mut evidences = Vec::new();
        let mut reused: Vec<String> = Vec::new();
        let mut candidates: Vec<ReuseCandidate> = Vec::new();
        if let Some(evidence_dir) = self.evidence_baseline_dir() {
            let text = self.subsection(&content, "evidence_subsection")?;
            let from_verify = self.evidence_from_verify();
            let requirements = evidence_requirements(&text, &from_verify);
            let timeouts = evidence_timeouts(&text, &from_verify);
            let default_timeout = self.evidence_baseline_timeout();
            let automatic = self.automatic_evidences(&content)?;
            let entries = parse_evidence_entries(&text, &from_verify);
            let expectations = self.evidence_expectations(&text);
            let inputs = if mode == ReuseMode::Off {
                HashMap::new()
            } else {
                let names: Vec<String> = automatic.iter().map(|(name, _)| name.clone()).collect();
                self.reuse_inputs(&text, &names)?
            };
            for (name, command) in automatic {
                let missing = requirements
                    .get(&name)
                    .and_then(|paths| paths.iter().find(|path| !root.join(path).exists()));
                if let Some(path) = missing {
                    let reason = format!("{NOT_EXECUTED} {path} ainda não existe");
                    println!("- [evidência {name}] {reason}");
                    let record = format!("$ {command}\nexit: 1\n{reason}\n").into_bytes();
                    evidences.push((evidence_dir.clone(), name, record));
                    continue;
                }
                if let Some((dir, record, Some(tree))) = &rehearsal {
                    if let Some((_, bytes)) =
                        rehearsed_output(dir, record, tree, rehearsal::EVIDENCE, &name, &command)
                    {
                        println!("- [evidência {name}] do ensaio");
                        from_rehearsal += 1;
                        evidences.push((evidence_dir.clone(), name, bytes));
                        continue;
                    }
                }
                let input = inputs.get(&name);
                let key =
                    input.map(|input| evidence_reuse::reuse_key(&command, &input.fingerprint));
                let position = entries
                    .iter()
                    .position(|entry| entry.name == name)
                    .unwrap_or_default();
                if let (true, Some(key)) = (mode.reads(), &key) {
                    if let Some((entry, bytes)) = self.reuse_lookup(&name, key) {
                        let mut record =
                            format!("$ {command}\nexit: {}\n", entry.exit_code).into_bytes();
                        record.extend_from_slice(&bytes);
                        println!(
                            "- [evidência {name}] reaproveitada de {} {} {} (chave {})",
                            entry.spec,
                            entry.task,
                            entry.evidence_id,
                            &entry.key[..entry.key.len().min(8)]
                        );
                        reused.push(reuse_detail(&name, &entry));
                        evidences.push((evidence_dir.clone(), name, record));
                        continue;
                    }
                }
                let seconds = timeouts
                    .get(&name)
                    .copied()
                    .flatten()
                    .unwrap_or(default_timeout);
                if seconds == default_timeout {
                    println!("- [evidência {name}] {command}");
                } else {
                    println!("- [evidência {name}] {command} (tempo-limite {seconds} s)");
                }
                let record = recorded_run_with_timeout(&command, &root, seconds)?;
                if let (true, Some(key), Some(input)) = (mode.writes(), key, input) {
                    let output = record
                        .splitn(3, |byte| *byte == b'\n')
                        .nth(2)
                        .unwrap_or_default()
                        .to_vec();
                    let expected = expectations.get(&name).is_none_or(|expected| {
                        String::from_utf8_lossy(&output).contains(expected.as_str())
                    });
                    let falha = entries
                        .get(position)
                        .filter(|entry| entry.name == name)
                        .is_some_and(|entry| falha_found(entry, &output));
                    if recorded_exit_code(&record) == Some(0)
                        && expected
                        && !falha
                        && !input_changed(&root, &name, input)
                    {
                        candidates.push(ReuseCandidate {
                            name: name.clone(),
                            kind: "log".to_string(),
                            command: command.clone(),
                            key,
                            depends: input.depends.clone(),
                            inputs: input.fingerprint.clone(),
                            exit_code: 0,
                            content: output,
                            evidence_id: evidence_id(position),
                        });
                    }
                }
                evidences.push((evidence_dir.clone(), name, record));
            }
        }
        fs::create_dir_all(&dir)?;
        for (index, (_, output)) in results.iter().enumerate() {
            fs::write(dir.join(output_name(index + 1)), output)?;
        }
        for (evidence_dir, name, output) in &evidences {
            let target = dir.join(evidence_dir);
            fs::create_dir_all(&target)?;
            fs::write(target.join(name), output)?;
        }
        self.record_candidates(file, candidates);
        let moved = self.move_reused_baseline(file, &dir)?;
        let codes = results
            .iter()
            .map(|(code, _)| code.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        if let Some(sha) = git_text(&root, &["rev-parse", "--verify", "HEAD"]) {
            TaskDoc::at(file).put(BASELINE_COMMIT_KEY, &sha)?;
            TaskDoc::at(file).put(
                BASELINE_DIRTY_KEY,
                &baseline_dirty_value(&crate::changes::dirty_files(&root)?),
            )?;
        }
        self.save_previous_verification(file)?;
        let mut detail = format!("{} comando(s); códigos de saída: {codes}", commands.len());
        if !evidences.is_empty() {
            detail.push_str(&format!(
                "; {} evidência(s) automática(s) gravada(s) para comparação",
                evidences.len()
            ));
        }
        if moved > 0 {
            detail.push_str(&format!(
                "; {moved} evidência(s) reaproveitada(s) movida(s) para o baseline"
            ));
        }
        match &rehearsal {
            Some((_, _, Some(_))) => {
                detail.push_str(&format!("; {from_rehearsal} comando(s) do ensaio"));
            }
            Some((_, _, None)) => detail.push_str("; ensaio descartado: a árvore mudou"),
            None => {}
        }
        Ok((dir, detail, reused))
    }

    // --- reuse: candidatas de baseline de imagem ---

    /// Move as cópias escolhidas em `baseline-reaproveitado/` para o baseline das evidências.
    fn move_reused_baseline(&self, file: &Path, baseline: &Path) -> Result<usize> {
        let reused = self.evidence_dir(file)?.join(REUSED_BASELINE_DIR);
        if !reused.is_dir() {
            return Ok(0);
        }
        let target = baseline.join(
            self.evidence_baseline_dir()
                .unwrap_or_else(|| DEFAULT_EVIDENCE_BASELINE_DIR.to_string()),
        );
        fs::create_dir_all(&target)?;
        let mut names: Vec<_> = fs::read_dir(&reused)?
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().is_file())
            .map(|entry| entry.file_name())
            .collect();
        names.sort();
        for name in &names {
            fs::rename(reused.join(name), target.join(name))?;
        }
        fs::remove_dir(&reused)?;
        Ok(names.len())
    }

    /// Comandos das evidências `(print)` da tarefa, pelo nome.
    fn print_commands(&self, file: &Path) -> Result<Vec<(String, String)>> {
        let print = self.evidence_print();
        Ok(self
            .evidence_entries(&TaskDoc::at(file).text()?)?
            .into_iter()
            .filter(|entry| entry.kind == print)
            .filter_map(|entry| {
                let command = entry.rest.strip_prefix('`')?.strip_suffix('`')?.to_string();
                (!command.is_empty()).then_some((entry.name, command))
            })
            .collect())
    }

    /// Entradas do índice com o mesmo comando, de imagem ou vídeo e de outra tarefa, em ordem.
    fn image_candidates(&self, file: &Path, command: &str) -> Result<Vec<Entry>> {
        let (spec, task) = (spec_of(file), task_id_of(file));
        let mut entries: Vec<Entry> = self
            .reuse_index()
            .by_command(&evidence_reuse::command_hash(command))?
            .into_iter()
            .filter(|entry| entry.kind != "log" && !(entry.spec == spec && entry.task == task))
            .collect();
        entries.sort_by(|a, b| {
            (&a.spec, &a.task, &a.evidence_id).cmp(&(&b.spec, &b.task, &b.evidence_id))
        });
        Ok(entries)
    }

    /// Tabela das candidatas de baseline de imagem das tarefas da spec sem baseline (RF-16).
    fn reuse_candidates_report(&self, spec: &str) -> Result<String> {
        if !self.evidence_reuse() {
            return Ok(
                "Reaproveitamento desligado em config/tasks.yml (evidence_reuse).\n".to_string(),
            );
        }
        if !is_spec_id(spec) {
            bail!("ID de spec inválido: '{spec}'");
        }
        let dir = self.tasks_root.join(spec);
        let prefix = format!("{}-", self.cfg("id.prefix")?);
        let files: Vec<PathBuf> = if dir.is_dir() {
            task_entries(&dir)?
                .into_iter()
                .filter(|file| task_id_of(file).starts_with(&prefix))
                .collect()
        } else {
            Vec::new()
        };
        if files.is_empty() {
            bail!("a spec {spec} não tem tarefas em {}", dir.display());
        }
        let mut tree: Option<String> = None;
        let mut rows = Vec::new();
        for file in &files {
            if self.has_baseline(file)? {
                continue;
            }
            for (name, command) in self.print_commands(file)? {
                for entry in self.image_candidates(file, &command)? {
                    let current = if entry.depends.is_empty() {
                        match &tree {
                            Some(fingerprint) => fingerprint.clone(),
                            None => {
                                let fingerprint = self.tree_fingerprint()?;
                                tree = Some(fingerprint.clone());
                                fingerprint
                            }
                        }
                    } else {
                        self.inputs_fingerprint(&entry.depends)?
                    };
                    let inputs = if current == entry.inputs {
                        "iguais"
                    } else {
                        "mudaram"
                    };
                    let date: String = entry.date.chars().take(10).collect();
                    rows.push(format!(
                        "| {} | {name} | {} {} {} | {date} | {inputs} |",
                        task_id_of(file),
                        entry.spec,
                        entry.task,
                        entry.evidence_id
                    ));
                }
            }
        }
        if rows.is_empty() {
            return Ok("Nenhuma evidência para reaproveitar.\n".to_string());
        }
        Ok(format!(
            "### Candidatas de baseline da {spec}\n\n| Tarefa | Evidência | Origem | Data | Entradas |\n|---|---|---|---|---|\n{}\n\nReaproveitar: vostok task reuse apply {spec} <TASK_ID> <arquivo> --de <SPEC> <TASK> <EV-NN> --motivo \"<decisão do usuário>\"\n",
            rows.join("\n")
        ))
    }

    /// Copia a candidata escolhida pelo usuário para `baseline-reaproveitado/` da tarefa (RF-17).
    fn reuse_apply(
        &self,
        spec: &str,
        task: &str,
        name: &str,
        origin: [&str; 3],
        reason: Option<&str>,
    ) -> Result<()> {
        if !self.evidence_reuse() {
            bail!("o reaproveitamento está desligado em config/tasks.yml (evidence_reuse); nada foi copiado");
        }
        let reason = normalized_reason(reason.unwrap_or_default());
        if reason.is_empty() {
            bail!("informe em --motivo a decisão do usuário; nada foi copiado");
        }
        let file = self.find_task(spec, task)?;
        if self.has_baseline(&file)? {
            bail!("o baseline de {task} já foi coletado; o reaproveitamento vale só antes do vostok task start; nada foi copiado");
        }
        let Some((_, command)) = self
            .print_commands(&file)?
            .into_iter()
            .find(|(evidence, _)| evidence == name)
        else {
            bail!(
                "'{name}' não é uma evidência ({}) da tarefa {task}; nada foi copiado",
                self.evidence_print()
            );
        };
        let source = origin.join(" ");
        let Some(entry) = self
            .image_candidates(&file, &command)?
            .into_iter()
            .find(|entry| {
                [
                    entry.spec.as_str(),
                    entry.task.as_str(),
                    entry.evidence_id.as_str(),
                ] == origin
            })
        else {
            bail!("{source} não é candidata para {name}; veja vostok task reuse candidates {spec}; nada foi copiado");
        };
        let Some((entry, bytes)) = self.reuse_index().lookup(&entry.key)? else {
            bail!("a cópia de {source} no índice não está íntegra; nada foi copiado");
        };
        let dir = self.evidence_dir(&file)?.join(REUSED_BASELINE_DIR);
        fs::create_dir_all(&dir)?;
        let target = dir.join(name);
        fs::write(&target, &bytes)?;
        let key = &entry.key[..entry.key.len().min(8)];
        self.record_step(
            &file,
            "reaproveitada",
            &status_of(&file),
            &format!("{name} de {source} (chave {key}); motivo: {reason}"),
        )?;
        println!("- [evidência {name}] reaproveitada de {source} (chave {key})");
        println!(
            "Baseline de {name} gravado em {}; o vostok task start o move para o baseline das evidências.",
            target.display()
        );
        Ok(())
    }

    /// Motivo de cada comando de "Baseline" com mudança esperada, na ordem dos comandos.
    fn baseline_reasons(&self, content: &str) -> Result<Vec<Option<String>>> {
        Ok(self
            .subsection(content, "baseline_subsection")?
            .lines()
            .filter(|line| baseline_command(line).is_some())
            .map(|line| expected_change(line).map(|(_, reason)| reason.to_string()))
            .collect())
    }

    // --- rehearse: ensaio antes da aprovação (SPEC-077) ---

    /// Pasta do ensaio: `ensaio/` na tarefa em pasta, `evidence/<TASK_ID>/ensaio/` no arquivo único.
    fn rehearsal_dir(&self, file: &Path) -> Result<PathBuf> {
        if is_task_folder(file) {
            return Ok(file.join(rehearsal::DIR));
        }
        Ok(self.evidence_dir(file)?.join(rehearsal::DIR))
    }

    /// O ensaio gravado da tarefa e, quando a árvore do projeto é a do ensaio, essa impressão.
    fn start_rehearsal(
        &self,
        file: &Path,
    ) -> Result<Option<(PathBuf, rehearsal::Record, Option<String>)>> {
        let dir = self.rehearsal_dir(file)?;
        let Some(record) = rehearsal::read(&dir) else {
            return Ok(None);
        };
        let tree = self.tree_fingerprint()?;
        let same = (tree == record.tree_fingerprint).then_some(tree);
        Ok(Some((dir, record, same)))
    }

    /// A tarefa já passou do `vostok task start`: status fora de pending e approved ou baseline coletado.
    fn rehearsal_started(&self, file: &Path) -> Result<bool> {
        let status = status_of(file);
        Ok(
            (status != self.status.pending && status != self.status.approved)
                || self.has_baseline(file)?,
        )
    }

    /// Roda uma vez o Baseline, as evidências automáticas e a Verificação de cada tarefa ainda não
    /// iniciada, grava a pasta `ensaio/` e imprime a tabela de achados.
    fn rehearse(&self, spec: &str, task_ids: &[String]) -> Result<()> {
        if !rehearsal::enabled(&self.harness.config_file("main.yml"))? {
            println!("{}", rehearsal::DISABLED);
            return Ok(());
        }
        if !is_spec_id(spec) {
            bail!("ID de spec inválido: '{spec}'");
        }
        let spec_dir = self.tasks_root.join(spec);
        let mut files: Vec<PathBuf> = Vec::new();
        if task_ids.is_empty() {
            let prefix = format!("{}-", self.cfg("id.prefix")?);
            if spec_dir.is_dir() {
                for file in task_entries(&spec_dir)? {
                    let id = task_id_of(&file);
                    if !id.starts_with(&prefix) || status_of(&file) == self.status.done {
                        continue;
                    }
                    if self.rehearsal_started(&file)? {
                        eprintln!(
                            "- {id}: já iniciada (status '{}'); fora do ensaio",
                            status_of(&file)
                        );
                        continue;
                    }
                    files.push(file);
                }
            }
            if files.is_empty() {
                bail!("a {spec} não tem tarefas para ensaiar antes do vostok task start");
            }
        } else {
            for task in task_ids {
                let file = self.find_task(spec, task)?;
                if !files.contains(&file) {
                    files.push(file);
                }
            }
            for file in &files {
                if self.rehearsal_started(file)? {
                    bail!(
                        "a tarefa {} já foi iniciada (status '{}'); o ensaio vale só antes do vostok task start; nenhum comando foi rodado",
                        task_id_of(file),
                        status_of(file)
                    );
                }
            }
        }
        let mut created_elsewhere: Vec<String> = Vec::new();
        if spec_dir.is_dir() {
            let prefix = format!("{}-", self.cfg("id.prefix")?);
            for file in task_entries(&spec_dir)? {
                if task_id_of(&file).starts_with(&prefix) {
                    created_elsewhere.extend(self.created_paths(&file)?);
                }
            }
        }
        let tree = self.tree_fingerprint()?;
        let mut all: Vec<Finding> = Vec::new();
        for file in &files {
            let task = task_id_of(file);
            all.extend(self.rehearse_task(file, &task, &tree, &created_elsewhere)?);
        }
        print!("{}", rehearsal::table(&all));
        Ok(())
    }

    fn rehearse_task(
        &self,
        file: &Path,
        task: &str,
        tree: &str,
        created_elsewhere: &[String],
    ) -> Result<Vec<Finding>> {
        let content = TaskDoc::at(file).text()?;
        let root = self.project_root()?;
        let mut found: Vec<Finding> = Vec::new();
        let mut outputs: Vec<(String, Vec<u8>)> = Vec::new();
        let mut commands: Vec<Recorded> = Vec::new();
        let changes = change_items(&self.subsection(&content, "change_subsection")?);
        let created = created_of(&changes);
        // 1. Caminhos `alterar` de "Mudar".
        let elsewhere: Vec<String> = created_elsewhere
            .iter()
            .filter(|path| !created.contains(path))
            .cloned()
            .collect();
        found.extend(rehearsal::missing_alter(task, &root, &changes, &elsewhere));
        // 2. Baseline.
        let ignore = self.regression_ignore();
        let folders: Vec<String> = parent_folders(&created)
            .into_iter()
            .filter(|folder| root.join(folder).exists())
            .collect();
        for (index, command) in self.baseline_commands(&content)?.iter().enumerate() {
            let number = index + 1;
            eprintln!("- [{task} baseline {number}] {command}");
            let (code, output) = shell_output(command, &root)?;
            let place = format!("Baseline [{number}]");
            found.extend(rehearsal::unstable_baseline(
                task, &place, command, &output, &ignore,
            ));
            found.extend(rehearsal::measures_delivery(
                task, &place, command, &created, &folders,
            ));
            let file_name = format!("{}/{}", rehearsal::BASELINE, output_name(number));
            let mut record = format!("$ {command}\nexit: {code}\n").into_bytes();
            record.extend(&output);
            outputs.push((file_name.clone(), record));
            commands.push(Recorded {
                kind: rehearsal::BASELINE.to_string(),
                name: format!("{number:02}"),
                command: command.clone(),
                key: evidence_reuse::reuse_key(command, tree),
                exit_code: code,
                file: file_name,
            });
        }
        // 3. Evidências automáticas e 4. comandos rotulados da Verificação.
        let text = self.subsection(&content, "evidence_subsection")?;
        let from_verify = self.evidence_from_verify();
        let requirements = evidence_requirements(&text, &from_verify);
        let dependencies = evidence_dependencies(&text, &from_verify);
        let timeouts = evidence_timeouts(&text, &from_verify);
        let default_timeout = self.evidence_baseline_timeout();
        let entries = parse_evidence_entries(&text, &from_verify);
        let falha_of = |name: &str| {
            entries
                .iter()
                .find(|entry| entry.name == name)
                .and_then(|entry| entry.fields.get("Falha").cloned())
        };
        let mut jobs: Vec<(&str, String, String)> = Vec::new();
        for (name, command) in self.automatic_evidences(&content)? {
            jobs.push((rehearsal::EVIDENCE, name, command));
        }
        let block = verify_block(&self.subsection(&content, "verify_subsection")?);
        for (name, command) in labeled_commands(&block, &self.verify_label()) {
            jobs.push((rehearsal::VERIFICATION, name, command));
        }
        for (kind, name, command) in jobs {
            let label = if kind == rehearsal::EVIDENCE {
                "evidência"
            } else {
                "verificação"
            };
            let place = if kind == rehearsal::EVIDENCE {
                format!("Evidência {name}")
            } else {
                format!("Verificação {name}")
            };
            let missing = requirements
                .get(&name)
                .into_iter()
                .chain(dependencies.get(&name))
                .flatten()
                .find(|path| !root.join(path).exists());
            if let Some(path) = missing {
                found.push(rehearsal::not_run(task, &place, path));
                continue;
            }
            eprintln!("- [{task} {label} {name}] {command}");
            let seconds = timeouts
                .get(&name)
                .copied()
                .flatten()
                .unwrap_or(default_timeout);
            let (code, output, shown) = if kind == rehearsal::EVIDENCE {
                let (code, output) = run_with_timeout(&command, &root, seconds)?;
                (code, output, command.clone())
            } else {
                let script = format!("set -eo pipefail\n{command}");
                let (code, output) = run_with_timeout(&script, &root, seconds)?;
                (code, output, command.replace('\n', " "))
            };
            if let Some(falha) = falha_of(&name) {
                found.extend(rehearsal::falha_in_output(
                    task, &place, &falha, &output, code,
                ));
            }
            found.extend(rehearsal::failed_exit(task, &place, code, &output));
            if kind == rehearsal::VERIFICATION {
                found.extend(rehearsal::already_passes(task, &place, code));
            }
            let file_name = format!("evidencias/{name}");
            let mut record = format!("$ {shown}\nexit: {code}\n").into_bytes();
            record.extend(&output);
            outputs.push((file_name.clone(), record));
            commands.push(Recorded {
                kind: kind.to_string(),
                name: name.clone(),
                command: command.clone(),
                key: evidence_reuse::reuse_key(&command, tree),
                exit_code: code,
                file: file_name,
            });
        }
        // 5. Pasta do ensaio.
        let record = Record {
            task: task.to_string(),
            tree_fingerprint: tree.to_string(),
            date: utc_now(),
            commands,
        };
        let dir = self.rehearsal_dir(file)?;
        rehearsal::write(&dir, &record, &outputs, &rehearsal::table(&found))?;
        eprintln!("Ensaio de {task} gravado em {}", dir.display());
        Ok(found)
    }

    /// Comandos de "Baseline", sem os acentos graves.
    fn baseline_commands(&self, content: &str) -> Result<Vec<String>> {
        Ok(self
            .subsection(content, "baseline_subsection")?
            .lines()
            .filter_map(baseline_command)
            .map(str::to_string)
            .collect())
    }

    // --- tests, regression e evidence ---

    /// Recusa tarefa fora de in_progress, executed e validating; a bloqueada só volta pelo resume.
    fn require_running(&self, file: &Path, task: &str) -> Result<()> {
        let status = status_of(file);
        if status == self.status.blocked {
            bail!("a tarefa {task} está bloqueada; mostre as falhas ao usuário e, com a decisão dele, execute: vostok task resume");
        }
        if status == self.status.queued {
            let spec = TaskDoc::at(file)
                .get("spec")
                .unwrap_or_else(|_| "<SPEC_ID>".into());
            bail!("a tarefa {task} está na fila; execute antes: vostok task begin {spec} {task}");
        }
        let validated = [
            &self.status.in_progress,
            &self.status.awaiting_review,
            &self.status.executed,
            &self.status.validating,
        ];
        if !validated.contains(&&status) {
            bail!(
                "a tarefa {task} está com status '{status}'; só tarefas com status '{}', '{}', '{}' ou '{}' são validadas",
                self.status.in_progress,
                self.status.awaiting_review,
                self.status.executed,
                self.status.validating
            );
        }
        Ok(())
    }

    /// Saída gravada de cada comando rotulado, pelo texto do comando, só com os testes aprovados.
    fn labeled_outputs(&self, file: &Path, content: &str) -> Result<HashMap<String, Vec<u8>>> {
        let mut outputs = HashMap::new();
        if TaskDoc::at(file).get("tests_result").unwrap_or_default() != "passed" {
            return Ok(outputs);
        }
        let block = verify_block(&self.subsection(content, "verify_subsection")?);
        let dir = self.verify_dir(file)?;
        for (name, command) in labeled_commands(&block, &self.verify_label()) {
            if let Ok(output) = fs::read(dir.join(&name)) {
                outputs.insert(command, output);
            }
        }
        Ok(outputs)
    }

    /// Pasta com a saída de cada comando rotulado da "Verificação".
    fn verify_dir(&self, file: &Path) -> Result<PathBuf> {
        Ok(self.evidence_dir(file)?.join("validation/verify"))
    }

    /// Apaga as saídas de rótulos anteriores e devolve o bloco que grava a saída de cada comando
    /// rotulado em `validation/verify/`; a pasta só é criada quando há rótulo.
    fn block_recording_labels(&self, file: &Path, block: &str) -> Result<String> {
        let verify_dir = self.verify_dir(file)?;
        if verify_dir.exists() {
            fs::remove_dir_all(&verify_dir)?;
        }
        let labels = verify_labels(block, &self.verify_label());
        if labels.is_empty() {
            return Ok(block.to_string());
        }
        fs::create_dir_all(&verify_dir)?;
        Ok(labeled_block(
            block,
            &labels,
            &fs::canonicalize(&verify_dir)?,
        ))
    }

    /// Executa o bloco da "Verificação" e grava a saída em `validation/<name>`.
    fn run_verification(&self, file: &Path, block: &str, name: &str) -> Result<(i32, PathBuf)> {
        let dir = self.evidence_dir(file)?.join("validation");
        fs::create_dir_all(&dir)?;
        let output_path = dir.join(name);
        let output = File::create(&output_path)?;
        let status = Command::new("bash")
            .arg("-c")
            .arg(format!("set -eo pipefail; {VERIFY_TRAP}\n{block}"))
            .current_dir(self.project_root()?)
            .stdin(Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(output)
            .status()
            .context("não foi possível executar o bash")?;
        Ok((exit_code(status), output_path))
    }

    /// Executa a verificação sem mudar o front-matter nem o registro.
    fn check(&self, spec: &str, task: &str) -> Result<()> {
        let file = self.find_task(spec, task)?;
        self.require_running(&file, task)?;
        let block =
            verify_block(&self.subsection(&TaskDoc::at(&file).text()?, "verify_subsection")?);
        if !has_text(&block) {
            bail!(
                "a tarefa {task} não tem um bloco `bash` em '{}'",
                self.cfg("verify_subsection")?
            );
        }
        let block = self.block_recording_labels(&file, &block)?;
        let (code, path) = self.run_verification(&file, &block, "check.out")?;
        if code == 0 {
            if self.record_run(&file, "check")? {
                println!(
                    "Verificação de {task} passou (saída em {}); rodada gravada para reaproveitamento.",
                    path.display()
                );
            } else {
                println!("Verificação de {task} passou (saída em {})", path.display());
            }
            return Ok(());
        }
        self.forget_run(&file)?;
        println!(
            "Verificação de {task} falhou (código {code}); últimas linhas ({}):",
            path.display()
        );
        print!("{}", indented_tail(&fs::read(&path)?, 30));
        bail!("a verificação de {task} falhou; corrija e rode de novo")
    }

    fn tests(&self, spec: &str, task: &str, force: bool) -> Result<()> {
        let file = self.find_task(spec, task)?;
        self.require_running(&file, task)?;
        if !self.evidence_dir(&file)?.join("baseline").is_dir() {
            bail!("o baseline de {task} não foi coletado; execute: vostok task baseline {spec} {task}");
        }
        let block =
            verify_block(&self.subsection(&TaskDoc::at(&file).text()?, "verify_subsection")?);
        if !has_text(&block) {
            bail!(
                "a tarefa {task} não tem um bloco `bash` em '{}'",
                self.cfg("verify_subsection")?
            );
        }
        if !force {
            if let Some(run) = self.valid_run(&file)? {
                return self.reuse_run(&file, task, &run);
            }
            if let Some(run) = self.label_run(&file)? {
                return self.rerun_labels(&file, task, run);
            }
        }
        let block = self.block_recording_labels(&file, &block)?;
        let (code, output_path) = self.run_verification(&file, &block, "tests.out")?;
        let validating = &self.status.validating;

        if code == 0 {
            TaskDoc::at(&file).set("status", validating)?;
            TaskDoc::at(&file).set("tests_result", "passed")?;
            let checks = self.checks_hash(&TaskDoc::at(&file).text()?)?;
            TaskDoc::at(&file).put("tests_code_hash", &self.code_fingerprint(&file)?)?;
            TaskDoc::at(&file).put("tests_checks_hash", &checks)?;
            TaskDoc::at(&file).put("core_hash", &self.core_hash(&TaskDoc::at(&file).text()?)?)?;
            self.record_run(&file, "tests")?;
            self.record_step(
                &file,
                "testes",
                "passed",
                "Verificação sem falhas; saída em validation/tests.out",
            )?;
            println!(
                "Testes de {task} passaram. Saída: {}",
                output_path.display()
            );
            return Ok(());
        }

        self.fail_tests(&file, task, code, &output_path)
    }

    fn fail_tests(&self, file: &Path, task: &str, code: i32, output_path: &Path) -> Result<()> {
        self.forget_run(file)?;
        let attempts = number_or_zero(&TaskDoc::at(file).get("attempts").unwrap_or_default()) + 1;
        let max_attempts = number_or_zero(&self.cfg("max_attempts")?);
        TaskDoc::at(file).set("tests_result", "failed")?;
        TaskDoc::at(file).put("tests_code_hash", "null")?;
        TaskDoc::at(file).put("tests_checks_hash", "null")?;
        TaskDoc::at(file).put("core_hash", "null")?;
        TaskDoc::at(file).set("regression_result", "null")?;
        TaskDoc::at(file).set("evidence_result", "null")?;
        TaskDoc::at(file).set("attempts", &attempts.to_string())?;
        println!(
            "Testes de {task} falharam (código de saída {code}), tentativa {attempts} de {max_attempts}. Últimas linhas da saída ({}):",
            output_path.display()
        );
        print!("{}", indented_tail(&fs::read(output_path)?, 30));
        if attempts >= max_attempts {
            TaskDoc::at(file).set("status", &self.status.blocked)?;
            let detail = format!("tentativa {attempts} de {max_attempts}; bloqueada");
            self.record_step(file, "testes", "failed", &detail)?;
            bail!("a tarefa {task} ficou bloqueada depois de {attempts} tentativas. PARE: responda com o template `blocker`, mostrando as falhas, e aguarde a decisão do usuário");
        }
        TaskDoc::at(file).set("status", &self.status.validating)?;
        let detail = format!("tentativa {attempts} de {max_attempts}");
        self.record_step(file, "testes", "failed", &detail)?;
        bail!("os testes de {task} falharam; corrija e execute vostok task tests de novo")
    }

    fn regression(&self, spec: &str, task: &str) -> Result<()> {
        let file = self.find_task(spec, task)?;
        self.require_running(&file, task)?;
        let evidence = self.evidence_dir(&file)?;
        let base = evidence.join("baseline");
        if !base.is_dir() {
            bail!("o baseline de {task} não foi coletado; execute: vostok task baseline {spec} {task}");
        }
        let content = TaskDoc::at(&file).text()?;
        let commands = self.baseline_commands(&content)?;
        let reasons = self.baseline_reasons(&content)?;
        let reused = self.labeled_outputs(&file, &content)?;
        let dir = evidence.join("validation/regression");
        clear_regression_outputs(&dir)?;
        let accepted = latest_acceptances(&dir);
        let mut ignore = self.regression_ignore();
        let created = self.created_paths(&file)?;
        ignore.extend(created.clone());

        let root = self.project_root()?;
        let mut delivery = created;
        delivery.extend(untracked_folders(&root, &delivery.clone()));
        let mut ignored = String::new();
        let mut ignored_count = 0;
        let mut changed = String::new();
        let mut equal = 0;
        let mut accepted_count = 0;
        let alerts = self.regression_alert();
        let mut grown = String::new();
        let mut grown_count = 0;
        let mut expected_changes = String::new();
        let mut expected_count = 0;
        for (index, command) in commands.iter().enumerate() {
            let number = index + 1;
            let name = output_name(number);
            // Comando idêntico a um rotulado da Verificação aprovada: usa a saída já gravada.
            let (code, output) = match reused.get(command.trim()) {
                Some(saved) => {
                    let mut record = format!("$ {command}\nexit: 0\n").into_bytes();
                    record.extend_from_slice(saved);
                    (0, record)
                }
                None => recorded_run(command, &root)?,
            };
            let current = dir.join(&name);
            fs::write(&current, &output)?;
            if let Some(path) = delivery.iter().find(|path| cites_path(command, path)) {
                ignored_count += 1;
                ignored.push_str(&format!(
                    "- [{number}] {command}: ignorado, mede a entrega da tarefa ('{path}')\n"
                ));
                continue;
            }
            let previous = base.join(&name);
            match fs::read(&previous) {
                Err(_) => changed.push_str(&format!("- {command}: sem resultado no baseline\n")),
                Ok(expected)
                    if without_ignored(&expected, &ignore) == without_ignored(&output, &ignore) =>
                {
                    equal += 1
                }
                Ok(_)
                    if accepted
                        .get(&number)
                        .is_some_and(|item| item.covers(code, &output, &ignore)) =>
                {
                    accepted_count += 1
                }
                Ok(_) if reasons.get(index).is_some_and(Option::is_some) => {
                    fs::write(
                        dir.join(diff_name(number)),
                        diff_output(&previous, &current),
                    )?;
                    expected_count += 1;
                    let reason = reasons[index].as_deref().unwrap_or_default();
                    expected_changes
                        .push_str(&format!("- [{number}] {command}: muda ({reason})\n"));
                }
                Ok(expected) => match added_lines(
                    &without_ignored(&expected, &ignore),
                    &without_ignored(&output, &ignore),
                ) {
                    Some(added) => match added.iter().find(|line| has_alert(line, &alerts)) {
                        None => {
                            grown_count += 1;
                            grown.push_str(&format!(
                                "- [{number}] {command}: acréscimo de {} linha(s)\n",
                                added.len()
                            ));
                        }
                        Some(line) => {
                            fs::write(
                                dir.join(diff_name(number)),
                                diff_output(&previous, &current),
                            )?;
                            changed.push_str(&format!(
                                "- [{number}] {command}\nlinha nova com alerta: {line}\n"
                            ));
                        }
                    },
                    None => {
                        fs::write(
                            dir.join(diff_name(number)),
                            diff_output(&previous, &current),
                        )?;
                        changed.push_str(&format!(
                            "- [{number}] {command}\n{}\n",
                            diff_excerpt(&previous, &current)
                        ));
                    }
                },
            }
        }
        for previous in files_with_extension(&base, "out")? {
            if !dir.join(previous.file_name().unwrap_or_default()).exists() {
                let content = fs::read_to_string(&previous).unwrap_or_default();
                let first = content.lines().next().unwrap_or("");
                changed.push_str(&format!(
                    "- {}: comando do baseline que não existe mais\n",
                    first.strip_prefix("$ ").unwrap_or(first)
                ));
            }
        }

        if changed.is_empty() {
            TaskDoc::at(&file).set("status", &self.status.validating)?;
            TaskDoc::at(&file).set("regression_result", "passed")?;
            let mut detail = if accepted_count == 0 {
                format!("{equal} comando(s) iguais ao baseline")
            } else {
                format!("{equal} igual(is) ao baseline, {accepted_count} aceito(s) pelo usuário")
            };
            if grown_count > 0 {
                detail.push_str(&format!("; {grown_count} com acréscimo"));
            }
            if expected_count > 0 {
                detail.push_str(&format!("; {expected_count} mudança(s) esperada(s)"));
            }
            if ignored_count > 0 {
                detail.push_str(&format!(
                    "; {ignored_count} ignorado(s) por medir a entrega"
                ));
            }
            self.record_step(&file, "regressão", "passed", &detail)?;
            println!("Sem regressão em {task}: {detail}.");
            print!("{grown}{expected_changes}{ignored}");
            return Ok(());
        }
        TaskDoc::at(&file).set("regression_result", "failed")?;
        TaskDoc::at(&file).set("status", &self.status.blocked)?;
        self.record_step(
            &file,
            "regressão",
            "failed",
            "comandos diferentes do baseline; bloqueada",
        )?;
        print!(
            "{ignored}Comandos com resultado diferente do baseline (saídas em {}):\n{changed}Para aceitar uma diferença como esperada, com a decisão do usuário: vostok task resume {spec} {task} --accept-regression <N> \"decisão\"\n",
            dir.display()
        );
        bail!("a tarefa {task} ficou bloqueada por regressão. PARE: responda com o template `blocker`, mostrando os comandos, e aguarde a decisão do usuário")
    }

    /// Confere se a conferência autônoma é permitida: a própria spec sob o aval, a conferência das
    /// evidências entregue ao coordenador e a tarefa em pasta (RF-11, CB-11).
    fn require_autonomous_review(&self, file: &Path, spec: &str, origem: &str) -> Result<()> {
        if origem != "autonoma" {
            bail!("origem inválida: {origem}; a única aceita é autonoma. Nada foi registrado.");
        }
        crate::commands::decision::require_autonomy(
            &self.harness,
            spec,
            "a conferência não foi registrada",
        )?;
        let review = config_get(&self.harness.config_file("autonomy.yml"), "evidence_review")
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "usuario".to_string());
        if review != "coordenador" {
            bail!("a conferência autônoma exige evidence_review: coordenador em config/autonomy.yml (hoje: {review}); a conferência não foi registrada.");
        }
        if !TaskDoc::at(file).folder() {
            bail!("a origem autonoma exige a tarefa em pasta; a conferência não foi registrada.");
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn evidence(
        &self,
        spec: &str,
        task: &str,
        reviewed: &[String],
        rejected: Option<&str>,
        undo: Option<&str>,
        motivo: Option<&str>,
        origem: Option<&str>,
        skip_reuse: bool,
    ) -> Result<()> {
        let file = self.find_task(spec, task)?;
        self.require_running(&file, task)?;
        if let Some(origem) = origem {
            self.require_autonomous_review(&file, spec, origem)?;
        }
        let review_origin = if origem.is_some() {
            ReviewOrigin::Autonoma
        } else {
            ReviewOrigin::Chat
        };
        let known = self.evidence_kinds().all();
        for kind in self.unknown_review_kinds() {
            println!("{}", review_kind_warning(&kind, &known));
        }
        let dir = self.evidence_dir(&file)?;
        let content = TaskDoc::at(&file).text()?;
        let text = motivo.unwrap_or_default();
        if let Some(given) = undo {
            return self.print_review(&ReviewRequest {
                spec,
                task,
                evidence: given,
                action: ReviewAction::Withdraw,
                text,
                origin: ReviewOrigin::Chat,
                expected_hash: None,
            });
        }
        if let Some(name) = rejected {
            if !reviewed.is_empty() {
                bail!("use --reviewed e --rejected em chamadas separadas; nada foi registrado");
            }
            return self.print_review(&ReviewRequest {
                spec,
                task,
                evidence: name,
                action: ReviewAction::Reject,
                text,
                origin: ReviewOrigin::Chat,
                expected_hash: None,
            });
        }
        for given in reviewed {
            let (_, name) = self.resolve_evidence(&content, task, given)?;
            self.reviewable(&content, &dir, &name)?;
        }
        if !reviewed.is_empty() {
            for given in reviewed {
                self.record_review(&ReviewRequest {
                    spec,
                    task,
                    evidence: given,
                    action: ReviewAction::Accept,
                    text,
                    origin: review_origin,
                    expected_hash: None,
                })?;
            }
            return self.print_lines(&self.review_outcome(&file, spec, task, &dir)?);
        }
        let text = self.subsection(&content, "evidence_subsection")?;
        let items: Vec<&str> = text
            .lines()
            .filter(|line| has_text(line) && !is_indented(line))
            .collect();
        let none = self.cfg("evidence_none")?;

        let trimmed: Vec<&str> = items.iter().map(|line| line.trim()).collect();
        if trimmed.join("\n") == none {
            TaskDoc::at(&file).set("evidence_result", "passed")?;
            self.record_step(&file, "evidências", "passed", &none)?;
            println!("Evidências de {task}: {none} Resultado: passed.");
            return Ok(());
        }

        let Generated {
            same,
            missing,
            failed,
            kept,
            changed,
            ..
        } = self.generate_evidences(
            &file,
            &content,
            &dir,
            reviewed,
            false,
            self.reuse_mode(skip_reuse),
        )?;
        if !failed.is_empty() {
            self.record_step(&file, "evidências", "erro", "evidência automática com erro")?;
            bail!("evidências automáticas de {task} com erro; corrija e execute vostok task evidence de novo:\n{failed}");
        }
        print_kept_and_changed(&kept, &changed);
        let record = TaskDoc::at(&file).text()?;
        let reviews = self.reviews(&file, &record)?;
        let entries = self.evidence_entries(&record)?;
        let review_kinds = self.review_kinds();
        let mut unreviewed: Vec<String> = Vec::new();
        for (index, entry) in entries.iter().enumerate() {
            let path = dir.join(&entry.name);
            if !review_kinds.contains(&entry.kind) || !path.is_file() {
                continue;
            }
            if !review_is_valid(
                &reviews,
                &entry.name,
                &self.review_hashes(&fs::read(&path)?),
            ) {
                unreviewed.push(evidence_line(index, &entry.name, &path, ""));
            }
        }
        if !unreviewed.is_empty() {
            TaskDoc::at(&file).set("evidence_result", "pending")?;
            self.record_step(
                &file,
                "evidências",
                "pending",
                &with_kept("evidência sem conferência humana", &kept, &changed),
            )?;
            println!("Evidências sem conferência humana; mostre cada uma ao usuário e, com a resposta dele, execute vostok task evidence {spec} {task} --reviewed <EV-NN|arquivo>:");
            for line in unreviewed {
                println!("{line}");
            }
            print_same_as_baseline(&same);
            return Ok(());
        }
        if !missing.is_empty() {
            TaskDoc::at(&file).set("evidence_result", "pending")?;
            self.record_step(
                &file,
                "evidências",
                "pending",
                &with_kept("evidência manual sem arquivo", &kept, &changed),
            )?;
            print!("Evidências manuais de {task} sem arquivo; peça ao usuário para anexá-las e execute vostok task evidence de novo:\n{missing}");
            print_same_as_baseline(&same);
            return Ok(());
        }
        TaskDoc::at(&file).set("evidence_result", "passed")?;
        let folder = dir
            .strip_prefix(file.parent().unwrap_or(Path::new("")))
            .unwrap_or(&dir)
            .to_string_lossy();
        let mut detail = format!("{} evidência(s) em {folder}/", items.len());
        if !same.is_empty() {
            let names: Vec<&str> = same.iter().map(|(name, _)| name.as_str()).collect();
            detail.push_str(&format!(
                "; {} igual(is) ao baseline: {}",
                same.len(),
                names.join(", ")
            ));
        }
        self.record_step(
            &file,
            "evidências",
            "passed",
            &with_kept(&detail, &kept, &changed),
        )?;
        println!(
            "Evidências de {task} gravadas em {}: {} item(ns). Resultado: passed.",
            dir.display(),
            items.len()
        );
        print_same_as_baseline(&same);
        Ok(())
    }

    /// Depois de gravar conferências, recalcula o resultado sem gerar nem apagar evidências: só
    /// muda `evidence_result` quando ele está `pending`, que é o estado da finalização. Devolve as
    /// linhas que o comando mostra.
    fn review_outcome(
        &self,
        file: &Path,
        spec: &str,
        task: &str,
        dir: &Path,
    ) -> Result<Vec<String>> {
        let record = TaskDoc::at(file).text()?;
        let reviews = self.reviews(file, &record)?;
        let review_kinds = self.review_kinds();
        let manual = self.cfg("evidence_manual")?;
        let mut unreviewed: Vec<String> = Vec::new();
        let mut missing: Vec<String> = Vec::new();
        let mut total = 0;
        for (index, entry) in self.evidence_entries(&record)?.iter().enumerate() {
            total += 1;
            let path = dir.join(&entry.name);
            if entry.kind == manual && !fs::metadata(&path).is_ok_and(|meta| meta.len() > 0) {
                missing.push(evidence_line(index, &entry.name, &path, &entry.rest));
            }
            if review_kinds.contains(&entry.kind)
                && path.is_file()
                && !review_is_valid(
                    &reviews,
                    &entry.name,
                    &self.review_hashes(&fs::read(&path)?),
                )
            {
                unreviewed.push(evidence_line(index, &entry.name, &path, ""));
            }
        }
        let pending = TaskDoc::at(file).get("evidence_result")? == "pending";
        if pending && unreviewed.is_empty() && missing.is_empty() {
            TaskDoc::at(file).set("evidence_result", "passed")?;
            let folder = dir
                .strip_prefix(file.parent().unwrap_or(Path::new("")))
                .unwrap_or(dir)
                .to_string_lossy();
            self.record_step(
                file,
                "evidências",
                "passed",
                &format!("{total} evidência(s) em {folder}/"),
            )?;
            return Ok(vec![
                "Conferência registrada. Resultado: passed.".to_string()
            ]);
        }
        let mut lines: Vec<String> = Vec::new();
        if pending {
            TaskDoc::at(file).set("evidence_result", "pending")?;
        } else {
            lines.push("Conferência registrada; resultados sem mudança.".to_string());
        }
        if !unreviewed.is_empty() {
            lines.push(format!("Evidências sem conferência humana; mostre cada uma ao usuário e, com a resposta dele, execute vostok task evidence {spec} {task} --reviewed <EV-NN|arquivo>:"));
            lines.extend(unreviewed);
        }
        if !missing.is_empty() {
            lines.push(format!("Evidências manuais de {task} sem arquivo; peça ao usuário para anexá-las e execute vostok task evidence de novo:\n{}", missing.join("\n")));
        }
        Ok(lines)
    }

    fn print_lines(&self, lines: &[String]) -> Result<()> {
        for line in lines {
            println!("{line}");
        }
        Ok(())
    }

    fn print_review(&self, request: &ReviewRequest) -> Result<()> {
        let outcome = self.review(request)?;
        self.print_lines(&outcome.messages)
    }

    /// Gera as evidências com a tarefa em execução, sem mudar os resultados, lista o que falta o
    /// usuário conferir e deixa a tarefa aguardando conferência ou pronta para finalizar.
    fn evidence_ahead(&self, spec: &str, task: &str, skip_reuse: bool) -> Result<()> {
        let file = self.find_task(spec, task)?;
        let status = status_of(&file);
        let running = [
            &self.status.in_progress,
            &self.status.awaiting_review,
            &self.status.executed,
        ];
        if !running.contains(&&status) {
            bail!(
                "a tarefa {task} está com status '{status}'; vostok task evidence --antecipada só roda com a tarefa em execução ({}, {} ou {}); nada foi gerado",
                self.status.in_progress,
                self.status.awaiting_review,
                self.status.executed
            );
        }
        let dir = self.evidence_dir(&file)?;
        let content = TaskDoc::at(&file).text()?;
        let text = self.subsection(&content, "evidence_subsection")?;
        let none = self.cfg("evidence_none")?;
        if text.trim() == none {
            self.record_step(
                &file,
                "evidências antecipadas",
                "geradas",
                "0 evidências; a conferir: -",
            )?;
            println!("Evidências antecipadas de {task}: {none}");
            return self.settle_reviews(&file, task, "sem evidências a gerar");
        }
        let mode = self.reuse_mode(skip_reuse);
        let generated = self.generate_evidences(&file, &content, &dir, &[], true, mode)?;
        if !generated.failed.is_empty() {
            bail!(
                "evidências antecipadas de {task} com erro; nada mudou nos resultados:\n{}",
                generated.failed
            );
        }
        let entries = self.evidence_entries(&content)?;
        let reviews = self.reviews(&file, &content)?;
        let review_kinds = self.review_kinds();
        let mut pending: Vec<String> = Vec::new();
        let mut pending_labels: Vec<String> = Vec::new();
        for (index, entry) in entries.iter().enumerate() {
            let path = dir.join(&entry.name);
            if review_kinds.contains(&entry.kind)
                && path.is_file()
                && !review_is_valid(
                    &reviews,
                    &entry.name,
                    &self.review_hashes(&fs::read(&path)?),
                )
            {
                pending.push(evidence_line(index, &entry.name, &path, ""));
                pending_labels.push(format!("{} {}", evidence_id(index), entry.name));
            }
        }
        println!(
            "Evidências antecipadas de {task}: {} gerada(s).",
            entries.len()
        );
        if let Some(at) = &generated.reused_at {
            println!("Evidências da verificação geradas da rodada de {at}, sem rodar os comandos rotulados.");
        }
        print_kept_and_changed(&generated.kept, &generated.changed);
        let warnings = snippet_warnings(
            &entries,
            &dir,
            Which::TrechoAndFalha,
            &self.evidence_print(),
        );
        for line in &warnings {
            println!("{line}");
        }
        if let Some(at) = &generated.reused_at {
            if warnings
                .iter()
                .any(|line| line.contains("Trecho não apareceu"))
            {
                println!("As evidências vieram da rodada de {at}: se mudou o que a Verificação lê, rode vostok task check {spec} {task} de novo.");
            }
        }
        if !pending.is_empty() {
            println!("Evidências a conferir (mostre ao usuário e, com a resposta dele, execute vostok task evidence {spec} {task} --reviewed <EV-NN|arquivo> ou --rejected <EV-NN|arquivo> --motivo \"...\"):");
            for line in &pending {
                println!("{line}");
            }
        }
        if !generated.missing.is_empty() {
            print!("Evidências manuais sem arquivo:\n{}", generated.missing);
        }
        let listed = if pending_labels.is_empty() {
            "-".to_string()
        } else {
            pending_labels.join(", ")
        };
        self.record_step(
            &file,
            "evidências antecipadas",
            "geradas",
            &format!("{} evidências; a conferir: {listed}", entries.len()),
        )?;
        self.settle_reviews(&file, task, "evidências antecipadas geradas sem erro")
    }

    /// Evidências que ainda pedem o usuário: as de `review_kinds` geradas e sem conferência válida e
    /// as manuais sem arquivo.
    fn pending_reviews(&self, file: &Path) -> Result<usize> {
        let content = TaskDoc::at(file).text()?;
        let dir = self.evidence_dir(file)?;
        let reviews = self.reviews(file, &content)?;
        let review_kinds = self.review_kinds();
        let manual = self.cfg("evidence_manual")?;
        let mut pending = 0;
        for entry in self.evidence_entries(&content)? {
            let path = dir.join(&entry.name);
            let unreviewed = review_kinds.contains(&entry.kind)
                && path.is_file()
                && !review_is_valid(
                    &reviews,
                    &entry.name,
                    &self.review_hashes(&fs::read(&path)?),
                );
            let missing_manual = entry.kind == manual && !path.is_file();
            if unreviewed || missing_manual {
                pending += 1;
            }
        }
        Ok(pending)
    }

    /// Deixa a tarefa aguardando conferência quando falta o usuário conferir algo; senão, pronta
    /// para finalizar.
    fn settle_reviews(&self, file: &Path, task: &str, detail: &str) -> Result<()> {
        if self.pending_reviews(file)? == 0 {
            return self.mark_executed(file, task, detail);
        }
        let awaiting = &self.status.awaiting_review;
        TaskDoc::at(file).set("status", awaiting)?;
        self.record_step(file, "execução", awaiting, detail)?;
        println!("Tarefa {task} aguardando conferência: status '{awaiting}'.");
        Ok(())
    }

    /// Grava a tarefa como pronta para finalizar: nada falta conferir.
    fn mark_executed(&self, file: &Path, task: &str, detail: &str) -> Result<()> {
        let executed = &self.status.executed;
        TaskDoc::at(file).set("status", executed)?;
        self.record_step(file, "execução", executed, detail)?;
        println!("Tarefa {task} pronta para finalizar: status '{executed}'.");
        Ok(())
    }

    /// Roda só o comando rotulado de uma evidência da verificação e grava a saída como log.
    fn run_labeled_ahead(
        &self,
        name: &str,
        command: &str,
        target: &Path,
        root: &Path,
        outputs: &mut Vec<(String, Vec<u8>)>,
        failed: &mut String,
    ) -> Result<()> {
        if target.exists() {
            fs::remove_file(target)?;
        }
        if command.is_empty() {
            failed.push_str(&format!(
                "- {name}: a evidência {name} não tem comando rotulado na Verificação\n"
            ));
            return Ok(());
        }
        let (code, output) = shell_output(command, root)?;
        if code != 0 {
            failed.push_str(&format!(
                "- {name}: `{command}` terminou com erro\n{}\n",
                trim_newlines(&indented_tail(&output, 5))
            ));
            return Ok(());
        }
        let mut log = log_header(command, code, root);
        log.extend_from_slice(&output);
        fs::write(target, log)?;
        outputs.push((name.to_string(), output));
        Ok(())
    }

    /// Gera cada evidência do texto de "Evidências". Com `ahead`, a que vem da verificação roda só o
    /// comando rotulado, em vez de copiar a saída do `tests`; a de conferência válida é mantida.
    fn generate_evidences(
        &self,
        file: &Path,
        content: &str,
        dir: &Path,
        reviewed: &[String],
        ahead: bool,
        mode: ReuseMode,
    ) -> Result<Generated> {
        let text = self.subsection(content, "evidence_subsection")?;
        let items: Vec<&str> = text
            .lines()
            .filter(|line| has_text(line) && !is_indented(line))
            .collect();
        let automatic = self.cfg("evidence_automatic")?;
        let manual = self.cfg("evidence_manual")?;
        fs::create_dir_all(dir)?;
        let root = self.project_root()?;
        let ignore = self.regression_ignore();
        let baseline_dir = self
            .evidence_baseline_dir()
            .map(|sub| dir.join("baseline").join(sub));
        let mut same: Vec<(String, String)> = Vec::new();
        let mut missing = String::new();
        let mut failed = String::new();
        let from_verify = self.evidence_from_verify();
        let diff = self.evidence_diff();
        let print = self.evidence_print();
        let expectations = self.evidence_expectations(&text);
        let block = verify_block(&self.subsection(content, "verify_subsection")?);
        let labeled: HashMap<String, String> = labeled_commands(&block, &self.verify_label())
            .into_iter()
            .collect();
        // Saída de cada evidência gravada, sem o cabeçalho, para conferir o texto esperado.
        let mut outputs: Vec<(String, Vec<u8>)> = Vec::new();
        let rows = self.record_rows(content)?;
        let reviews = self.reviews(file, content)?;
        let valid_run = if ahead { self.valid_run(file)? } else { None };
        let run_outputs = match &valid_run {
            Some(_) => Some(self.verify_dir(file)?),
            None => None,
        };
        let mut reused_at: Option<String> = None;
        let entries = parse_evidence_entries(&text, &from_verify);
        let inputs = if mode == ReuseMode::Off {
            HashMap::new()
        } else {
            let names: Vec<String> = entries
                .iter()
                .filter(|entry| entry.kind == automatic || entry.kind == print)
                .map(|entry| entry.name.clone())
                .collect();
            self.reuse_inputs(&text, &names)?
        };
        let mut candidates: Vec<ReuseCandidate> = Vec::new();
        for (index, item) in items.iter().enumerate() {
            if let Some(name) = evidence_name(item, &from_verify) {
                match self.review_kept(&rows, &reviews, dir, &evidence_id(index), name)? {
                    Some(true) => continue,
                    Some(false) => {
                        failed.push_str(&format!(
                            "- {name}: conferida, mas o arquivo {} está vazio; apague-o para gerar de novo\n",
                            dir.join(name).display()
                        ));
                        continue;
                    }
                    None => {}
                }
            }
            if let Some(name) = evidence_name(item, &from_verify) {
                if reviewed.iter().any(|approved| approved == name) {
                    continue;
                }
            }
            if let Some(name) = verify_evidence_name(item, &from_verify) {
                if !is_valid_evidence_name(name) {
                    bail!("nome de evidência inválido: '{name}'");
                }
                let command = labeled.get(name).map_or("", String::as_str);
                let recorded = run_outputs
                    .as_ref()
                    .map(|dir| dir.join(name))
                    .filter(|path| path.is_file());
                if let (true, Some(recorded)) = (ahead, recorded) {
                    let output = fs::read(&recorded)?;
                    let mut log = log_header(command, 0, &root);
                    log.extend_from_slice(&output);
                    fs::write(dir.join(name), log)?;
                    outputs.push((name.to_string(), output));
                    reused_at = valid_run.as_ref().map(|run| run.at.clone());
                    continue;
                }
                if ahead {
                    self.run_labeled_ahead(
                        name,
                        command,
                        &dir.join(name),
                        &root,
                        &mut outputs,
                        &mut failed,
                    )?;
                    continue;
                }
                match self.copy_verify_output(file, name, command, &root)? {
                    Some(output) => outputs.push((name.to_string(), output)),
                    None => failed.push_str(&format!(
                        "- {name}: a evidência {name} vem da verificação; execute vostok task tests\n"
                    )),
                }
                continue;
            }
            let (name, kind, rest) = evidence_item(item)
                .ok_or_else(|| anyhow!("item de evidência fora do formato: {item}"))?;
            if !is_valid_evidence_name(name) {
                bail!("nome de evidência inválido: '{name}'");
            }
            let target = dir.join(name);
            if kind == print {
                let command = rest
                    .strip_prefix('`')
                    .and_then(|rest| rest.strip_suffix('`'))
                    .filter(|command| !command.is_empty())
                    .ok_or_else(|| anyhow!("print sem comando: {item}"))?;
                let input = inputs.get(name);
                let key = input.map(|input| evidence_reuse::reuse_key(command, &input.fingerprint));
                if let (true, Some(key)) = (mode.reads(), &key) {
                    if let Some((entry, bytes)) = self.reuse_lookup(name, key) {
                        fs::write(&target, &bytes)?;
                        self.announce_reuse(file, index, name, &entry)?;
                        continue;
                    }
                }
                if target.exists() {
                    fs::remove_file(&target)?;
                }
                let (code, output) =
                    shell_output_with(command, &root, &[("VOSTOK_EVIDENCE", dir)])?;
                if code == 0 && mode.writes() {
                    if let (Some(key), Some(input)) = (key, input) {
                        let content = fs::read(&target).unwrap_or_default();
                        if !content.is_empty() && !input_changed(&root, name, input) {
                            candidates.push(ReuseCandidate {
                                name: name.to_string(),
                                kind: index_kind(kind, name, &print).to_string(),
                                command: command.to_string(),
                                key,
                                depends: input.depends.clone(),
                                inputs: input.fingerprint.clone(),
                                exit_code: 0,
                                content,
                                evidence_id: evidence_id(index),
                            });
                        }
                    }
                }
                if code != 0 {
                    failed.push_str(&format!(
                        "- {name}: `{command}` terminou com erro\n{}\n",
                        trim_newlines(&indented_tail(&output, 5))
                    ));
                } else if !fs::metadata(&target).is_ok_and(|meta| meta.len() > 0) {
                    failed.push_str(&format!(
                        "- {name}: o comando não gerou a imagem em {}\n",
                        target.display()
                    ));
                }
            } else if kind == diff {
                let path = rest
                    .strip_prefix('`')
                    .and_then(|rest| rest.strip_suffix('`'))
                    .filter(|path| !path.is_empty())
                    .ok_or_else(|| anyhow!("evidência diff sem caminho: {item}"))?;
                let base = DiffBase::of(file_baseline_commit(file), &root);
                if let Some(note) = &base.note {
                    println!("Aviso: {note}");
                }
                match path_diff(path, &root, &base)? {
                    Ok((command, output)) => {
                        let mut log = log_header(&command, 0, &root);
                        log.extend_from_slice(&output);
                        fs::write(&target, log)?;
                        outputs.push((name.to_string(), output));
                    }
                    Err(problem) => {
                        failed.push_str(&format!("- {name}: {problem}\n"));
                        if target.exists() {
                            fs::remove_file(&target)?;
                        }
                    }
                }
            } else if kind == automatic {
                let command = rest
                    .strip_prefix('`')
                    .and_then(|rest| rest.strip_suffix('`'))
                    .filter(|command| !command.is_empty())
                    .ok_or_else(|| anyhow!("evidência automática sem comando: {item}"))?;
                let input = inputs.get(name);
                let key = input.map(|input| evidence_reuse::reuse_key(command, &input.fingerprint));
                if let (true, Some(key)) = (mode.reads(), &key) {
                    if let Some((entry, bytes)) = self.reuse_lookup(name, key) {
                        if same_as_baseline(baseline_dir.as_ref(), name, &bytes, &ignore) {
                            same.push((name.to_string(), command.to_string()));
                        }
                        let mut log = log_header(command, entry.exit_code, &root);
                        log.extend_from_slice(&bytes);
                        fs::write(&target, log)?;
                        outputs.push((name.to_string(), bytes));
                        self.announce_reuse(file, index, name, &entry)?;
                        continue;
                    }
                }
                // A saída só vira evidência se o comando terminar sem erro; com erro, ela vai para a mensagem.
                let (code, output) = shell_output(command, &root)?;
                if code == 0 {
                    if same_as_baseline(baseline_dir.as_ref(), name, &output, &ignore) {
                        same.push((name.to_string(), command.to_string()));
                    }
                    if let (true, Some(key), Some(input)) = (mode.writes(), key, input) {
                        if !input_changed(&root, name, input) {
                            candidates.push(ReuseCandidate {
                                name: name.to_string(),
                                kind: index_kind(kind, name, &print).to_string(),
                                command: command.to_string(),
                                key,
                                depends: input.depends.clone(),
                                inputs: input.fingerprint.clone(),
                                exit_code: 0,
                                content: output.clone(),
                                evidence_id: evidence_id(index),
                            });
                        }
                    }
                    let mut log = log_header(command, code, &root);
                    log.extend_from_slice(&output);
                    fs::write(&target, log)?;
                    outputs.push((name.to_string(), output));
                } else {
                    failed.push_str(&format!(
                        "- {name}: `{command}` terminou com erro\n{}\n",
                        trim_newlines(&indented_tail(&output, 5))
                    ));
                    if target.exists() {
                        fs::remove_file(&target)?;
                    }
                }
            } else if kind == manual && !fs::metadata(&target).is_ok_and(|meta| meta.len() > 0) {
                missing.push_str(&evidence_line(index, name, &target, rest));
                missing.push('\n');
            }
        }

        for (name, output) in &outputs {
            if let Some(expected) = expectations.get(name) {
                if !String::from_utf8_lossy(output).contains(expected.as_str()) {
                    failed.push_str(&format!(
                        "- {name}: texto esperado não encontrado: {expected}\n"
                    ));
                }
            }
        }
        candidates.retain(|candidate| {
            if candidate.kind != "log" {
                return true;
            }
            let expected = expectations.get(&candidate.name).is_none_or(|expected| {
                String::from_utf8_lossy(&candidate.content).contains(expected.as_str())
            });
            let falha = entries
                .iter()
                .find(|entry| entry.name == candidate.name)
                .is_some_and(|entry| falha_found(entry, &candidate.content));
            expected && !falha
        });
        self.record_candidates(file, candidates);
        // As conferências levadas de evidências copiadas entram na conta das mantidas.
        let reviews = self.reviews(file, content)?;
        let (kept, changed) = self.reviews_after_generation(content, dir, &reviews)?;
        self.clear_changed_rejections(file, dir, &reviews)?;
        Ok(Generated {
            same,
            missing,
            failed,
            kept,
            changed,
            reused_at,
        })
    }

    /// Evidências com conferência ou rejeição no registro, separadas pela saída atual: as aceitas
    /// com o mesmo hash continuam conferidas; as de hash diferente voltam a pedir conferência (RF-10).
    fn reviews_after_generation(
        &self,
        content: &str,
        dir: &Path,
        reviews: &[ReviewRecord],
    ) -> Result<(Vec<String>, Vec<String>)> {
        let mut kept: Vec<String> = Vec::new();
        let mut changed: Vec<String> = Vec::new();
        for (index, entry) in self.evidence_entries(content)?.iter().enumerate() {
            let path = dir.join(&entry.name);
            if !path.is_file() {
                continue;
            }
            let Some(review) = current_review(reviews, &entry.name) else {
                continue;
            };
            let label = format!("{} {}", evidence_id(index), entry.name);
            let same = self.review_hashes(&fs::read(&path)?).matches(&review.hash);
            if same && review.mark == ReviewMark::Accepted {
                kept.push(label);
            } else if !same {
                changed.push(label);
            }
        }
        Ok((kept, changed))
    }

    /// Tira de `rejected_evidences` os arquivos que saíram de "Evidências" e marca como removida a
    /// conferência deles no `conferencias.md`, sem o ID atual (SPEC-061).
    fn retire_orphans(&self, file: &Path) -> Result<()> {
        let content = TaskDoc::at(file).text()?;
        let names: Vec<String> = self
            .evidence_entries(&content)?
            .into_iter()
            .map(|entry| entry.name)
            .collect();
        let rejected = rejected_of(file);
        let kept: Vec<String> = rejected
            .iter()
            .filter(|name| names.contains(name))
            .cloned()
            .collect();
        if kept.len() != rejected.len() {
            write_rejected(file, &kept)?;
        }
        if !is_task_folder(file) || !file.join(REVIEWS_FILE).is_file() {
            return Ok(());
        }
        let mut records = parse_reviews(&read(&file.join(REVIEWS_FILE))?, &task_id_of(file));
        let mut changed = false;
        for record in records
            .iter_mut()
            .filter(|record| !names.contains(&record.name) && record.id != REMOVED_ID)
        {
            record.id = REMOVED_ID.to_string();
            record.mark = ReviewMark::Removed;
            changed = true;
        }
        if changed {
            write_reviews(file, &records)?;
        }
        Ok(())
    }

    /// Tira de `rejected_evidences` a evidência gerada com saída diferente da recusada (RF-09); a que
    /// não foi gerada continua recusada.
    fn clear_changed_rejections(
        &self,
        file: &Path,
        dir: &Path,
        reviews: &[ReviewRecord],
    ) -> Result<()> {
        self.retire_orphans(file)?;
        let rejected = rejected_of(file);
        let mut pending: Vec<String> = Vec::new();
        for name in &rejected {
            let path = dir.join(name);
            let still = !path.is_file()
                || current_review(reviews, name)
                    .filter(|record| record.mark == ReviewMark::Rejected)
                    .is_some_and(|record| {
                        self.review_hashes(&fs::read(&path).unwrap_or_default())
                            .matches(&record.hash)
                    });
            if still {
                pending.push(name.clone());
            }
        }
        if pending.len() != rejected.len() {
            write_rejected(file, &pending)?;
        }
        Ok(())
    }

    /// Bytes da evidência `name` que o usuário confere ou rejeita; recusa o que não é evidência da
    /// tarefa, não foi gerado ou está vazio.
    fn reviewable(&self, content: &str, dir: &Path, name: &str) -> Result<Vec<u8>> {
        if !self
            .evidence_entries(content)?
            .iter()
            .any(|entry| entry.name == name)
        {
            bail!("'{name}' não é uma evidência desta tarefa; nada foi registrado");
        }
        let path = dir.join(name);
        if !path.is_file() {
            bail!("'{name}' ainda não foi gerada; nada foi registrado");
        }
        let bytes = fs::read(&path)?;
        if bytes.is_empty() {
            bail!("'{name}' está vazia; nada foi registrado");
        }
        Ok(bytes)
    }

    /// ID e arquivo da evidência que o usuário citou, pelo ID (`EV-NN`) ou pelo arquivo.
    fn resolve_evidence(&self, content: &str, task: &str, given: &str) -> Result<(String, String)> {
        let entries = self.evidence_entries(content)?;
        if is_evidence_id(given) {
            if let Some((index, entry)) = entries
                .iter()
                .enumerate()
                .find(|(index, _)| evidence_id(*index) == given)
            {
                return Ok((evidence_id(index), entry.name.clone()));
            }
            let valid: Vec<String> = entries
                .iter()
                .enumerate()
                .map(|(index, entry)| format!("{} {}", evidence_id(index), entry.name))
                .collect();
            bail!(
                "'{given}' não é um ID de evidência de {task}; IDs válidos: {}; nada foi registrado",
                valid.join(", ")
            );
        }
        match entries.iter().position(|entry| entry.name == given) {
            Some(index) => Ok((evidence_id(index), given.to_string())),
            None => bail!("'{given}' não é uma evidência desta tarefa; nada foi registrado"),
        }
    }

    /// Grava a decisão do usuário sobre uma evidência. Na tarefa em pasta, troca a linha dela no
    /// `conferencias.md` (levando as conferências antigas do registro na primeira gravação) e deixa no
    /// registro só a linha curta; no arquivo único, grava como sempre no registro. A recusa devolve a
    /// tarefa para `in_progress`, sem bloquear nem contar tentativa (RF-09, RN-03); a retirada não
    /// muda ajuste, retomada, tentativa nem resultado (RF-06, RN-02).
    fn apply_review(
        &self,
        file: &Path,
        record: ReviewRecord,
        hashes: &ReviewHashes,
    ) -> Result<ReviewRecord> {
        let doc = TaskDoc::at(file);
        let in_progress = &self.status.in_progress;
        if record.mark == ReviewMark::Rejected {
            doc.set("evidence_result", "failed")?;
            doc.set("status", in_progress)?;
        }
        if doc.folder() {
            let mut records = self.reviews(file, &doc.text()?)?;
            match records.iter().position(|other| other.name == record.name) {
                Some(position) => records[position] = record.clone(),
                None => records.push(record.clone()),
            }
            write_reviews(file, &records)?;
            let author = if record.origin == ReviewOrigin::Autonoma.as_str() {
                "coordenador"
            } else {
                "usuário"
            };
            self.record_step(
                file,
                "conferência",
                author,
                &review_line(&record.id, record.mark, &record.origin),
            )?;
        } else {
            match record.mark {
                ReviewMark::Accepted => self.record_step(
                    file,
                    "conferência",
                    "usuário",
                    &evidence_review(&record.id, &record.name, hashes, &record.text),
                )?,
                ReviewMark::Rejected => self.record_step(
                    file,
                    "rejeição",
                    in_progress,
                    &evidence_rejection(&record.id, &record.name, hashes, &record.text),
                )?,
                ReviewMark::Withdrawn | ReviewMark::Removed => self.record_step(
                    file,
                    WITHDRAWN_STEP,
                    "usuário",
                    &format!("{} {}: \"{}\"", record.id, record.name, record.text),
                )?,
            }
        }
        let mut rejected = rejected_of(file);
        let before = rejected.len();
        rejected.retain(|name| name != &record.name);
        if record.mark == ReviewMark::Rejected {
            rejected.push(record.name.clone());
        }
        if record.mark == ReviewMark::Rejected || rejected.len() != before {
            write_rejected(file, &rejected)?;
        }
        self.settle_after_review(file, record.mark)?;
        Ok(record)
    }

    /// A última conferência deixa a tarefa pronta para finalizar; a retirada numa tarefa pronta a
    /// devolve à conferência. A recusa já voltou a tarefa para `in_progress`.
    fn settle_after_review(&self, file: &Path, mark: ReviewMark) -> Result<()> {
        let doc = TaskDoc::at(file);
        let status = status_of(file);
        let (awaiting, executed) = (&self.status.awaiting_review, &self.status.executed);
        let target = match mark {
            ReviewMark::Accepted if status == *awaiting && self.pending_reviews(file)? == 0 => {
                Some((executed, "última evidência conferida"))
            }
            ReviewMark::Withdrawn if status == *executed && self.pending_reviews(file)? > 0 => {
                Some((awaiting, "conferência retirada"))
            }
            _ => None,
        };
        if let Some((next, detail)) = target {
            doc.set("status", next)?;
            self.record_step(file, "execução", next, detail)?;
        }
        Ok(())
    }

    /// Conferir, recusar ou retirar uma evidência, sem imprimir nada: o comando e o painel usam esta
    /// função (DEC-006). Devolve o registro gravado e a pasta da tarefa.
    fn record_review(
        &self,
        request: &ReviewRequest,
    ) -> Result<(PathBuf, ReviewRecord, Option<ReviewRecord>), ReviewError> {
        let (spec, task) = (request.spec, request.task);
        let file = self
            .find_task(spec, task)
            .map_err(|error| ReviewError::TaskNotFound(error.to_string()))?;
        self.require_running(&file, task)
            .map_err(|error| ReviewError::Closed(error.to_string()))?;
        let text = normalized_reason(request.text);
        if text.is_empty() && request.action != ReviewAction::Accept {
            return Err(ReviewError::MissingText(request.action));
        }
        let content = TaskDoc::at(&file).text()?;
        let dir = self.evidence_dir(&file)?;
        let (id, name) = self
            .resolve_evidence(&content, task, request.evidence)
            .map_err(|error| ReviewError::UnknownEvidence(error.to_string()))?;
        let label = format!("{id} {name}");
        let reviews = self.reviews(&file, &content)?;
        let previous = current_review(&reviews, &name).cloned();
        let bytes = match self.reviewable(&content, &dir, &name) {
            Ok(bytes) => Some(bytes),
            Err(_) if request.action == ReviewAction::Withdraw => None,
            Err(error) => return Err(ReviewError::NotReviewable(error.to_string())),
        };
        let hashes = bytes.as_deref().map(|bytes| self.review_hashes(bytes));
        if let (Some(expected), Some(hashes)) = (request.expected_hash, &hashes) {
            if !hashes.matches(expected) {
                return Err(ReviewError::Changed(label));
            }
        }
        if request.action == ReviewAction::Withdraw && previous.is_none() {
            return Err(ReviewError::NothingToWithdraw(label));
        }
        let hashes = hashes.unwrap_or_else(|| {
            let hash = previous.as_ref().map(|record| record.hash.clone());
            ReviewHashes::recorded(hash.unwrap_or_default())
        });
        let mark = match request.action {
            ReviewAction::Accept => ReviewMark::Accepted,
            ReviewAction::Reject => ReviewMark::Rejected,
            ReviewAction::Withdraw => ReviewMark::Withdrawn,
        };
        let record = ReviewRecord {
            id,
            name,
            mark,
            hash: hashes.current.clone(),
            date: utc_now(),
            origin: request.origin.as_str().to_string(),
            text,
        };
        let record = self.apply_review(&file, record, &hashes)?;
        Ok((file, record, previous))
    }

    /// `record_review` mais as linhas que o comando mostra ao usuário.
    fn review(&self, request: &ReviewRequest) -> Result<ReviewOutcome, ReviewError> {
        let (file, record, previous) = self.record_review(request)?;
        let (spec, task) = (request.spec, request.task);
        let messages = match record.mark {
            ReviewMark::Accepted => {
                let dir = self.evidence_dir(&file)?;
                self.review_outcome(&file, spec, task, &dir)?
            }
            ReviewMark::Rejected => {
                let content = TaskDoc::at(&file).text()?;
                let entries = self.evidence_entries(&content)?;
                let pending: Vec<String> = rejected_of(&file)
                    .iter()
                    .map(|rejected| evidence_label(&entries, rejected))
                    .collect();
                vec![format!(
                    "Evidência {} {} recusada: {}. Tarefa {task} em '{}'; recusas pendentes: {}. Corrija o que cada motivo aponta e gere as evidências de novo com vostok task evidence {spec} {task} --antecipada.",
                    record.id,
                    record.name,
                    record.text,
                    self.status.in_progress,
                    pending.join(", ")
                )]
            }
            ReviewMark::Withdrawn | ReviewMark::Removed => {
                let kind = match previous {
                    Some(previous) if previous.mark == ReviewMark::Rejected => "Recusa",
                    _ => "Conferência",
                };
                vec![format!(
                    "{kind} de {} {} retirada: {}. A evidência volta a pedir conferência; mostre-a ao usuário de novo.",
                    record.id, record.name, record.text
                )]
            }
        };
        let task_status = status_of(&file);
        Ok(ReviewOutcome {
            record,
            task_status,
            messages,
        })
    }

    /// Conferências gravadas no registro antigo (`registro.md`), uma por evidência com decisão vigente.
    fn legacy_reviews(&self, content: &str) -> Result<Vec<ReviewRecord>> {
        let rows = self.record_rows(content)?;
        let mut records = Vec::new();
        for (index, entry) in self.evidence_entries(content)?.iter().enumerate() {
            let Some((row, review)) = last_review(&rows, &entry.name) else {
                continue;
            };
            records.push(ReviewRecord {
                id: evidence_id(index),
                name: entry.name.clone(),
                mark: if review.accepted {
                    ReviewMark::Accepted
                } else {
                    ReviewMark::Rejected
                },
                hash: review.hash,
                date: row.date.clone(),
                origin: "chat".to_string(),
                text: review_note(row),
            });
        }
        Ok(records)
    }

    /// Conferências da tarefa: as do `conferencias.md` na tarefa em pasta que já o tem; senão, as do
    /// registro antigo.
    fn reviews(&self, file: &Path, content: &str) -> Result<Vec<ReviewRecord>> {
        if is_task_folder(file) && file.join(REVIEWS_FILE).is_file() {
            let text = read(&file.join(REVIEWS_FILE))?;
            return Ok(parse_reviews(&text, &task_id_of(file)));
        }
        self.legacy_reviews(content)
    }

    /// Linhas do "Registro de execução" de `content`, na ordem.
    fn record_rows(&self, content: &str) -> Result<Vec<RecordRow>> {
        let section = self.cfg("record_section")?;
        Ok(markdown_section(content, &section)
            .map(|text| text.lines().filter_map(record_row).collect())
            .unwrap_or_default())
    }

    /// Evidência mantida sem gerar de novo (SPEC-046): a última conferência dela é aceita, com o hash
    /// atual e depois da última mudança da tarefa (ajuste ou retomada; a recusa de outra evidência não
    /// conta, para não gerar de novo as conferidas a cada recusa). `Some(true)` se o
    /// arquivo tem conteúdo, `Some(false)` se está vazio, `None` se ela é gerada de novo.
    fn review_kept(
        &self,
        rows: &[RecordRow],
        reviews: &[ReviewRecord],
        dir: &Path,
        id: &str,
        name: &str,
    ) -> Result<Option<bool>> {
        let path = dir.join(name);
        if !is_valid_evidence_name(name) || !path.is_file() {
            return Ok(None);
        }
        let Some(review) = current_review(reviews, name) else {
            return Ok(None);
        };
        let Some(index) = review_position(rows, id, name) else {
            return Ok(None);
        };
        let changed_at = rows
            .iter()
            .rposition(|row| matches!(row.step.as_str(), "ajuste" | "retomada"));
        let bytes = fs::read(&path)?;
        let kept = review.mark == ReviewMark::Accepted
            && changed_at.is_none_or(|changed_at| index > changed_at)
            && self.review_hashes(&bytes).matches(&review.hash);
        Ok(kept.then_some(!bytes.is_empty()))
    }

    /// Grava na evidência, como log do comando rotulado, a saída do rótulo `name` gravada pelo
    /// `tests`, que só vale com os testes aprovados (RN-04), e devolve a saída. Sem ela, apaga a
    /// evidência antiga e devolve `None`.
    fn copy_verify_output(
        &self,
        file: &Path,
        name: &str,
        command: &str,
        root: &Path,
    ) -> Result<Option<Vec<u8>>> {
        let target = self.evidence_dir(file)?.join(name);
        let tests_passed = TaskDoc::at(file).get("tests_result").unwrap_or_default() == "passed";
        let output = self.verify_dir(file)?.join(name);
        if tests_passed && output.is_file() {
            let output = fs::read(&output)?;
            let mut log = log_header(command, 0, root);
            log.extend_from_slice(&output);
            fs::write(&target, log)?;
            return Ok(Some(output));
        }
        if target.exists() {
            fs::remove_file(&target)?;
        }
        Ok(None)
    }

    // --- finish e resume ---

    /// Uma recusa do `finish` por evidência recusada sem nova geração, com o motivo (RF-11).
    fn rejection_problems(
        &self,
        spec: &str,
        task: &str,
        file: &Path,
    ) -> Result<Vec<(&'static str, String, String)>> {
        let rejected = rejected_of(file);
        if rejected.is_empty() {
            return Ok(Vec::new());
        }
        let content = TaskDoc::at(file).text()?;
        let reviews = self.reviews(file, &content)?;
        let entries = self.evidence_entries(&content)?;
        let running = [
            &self.status.in_progress,
            &self.status.awaiting_review,
            &self.status.executed,
        ];
        let next = if running.contains(&&status_of(file)) {
            format!("vostok task evidence {spec} {task} --antecipada")
        } else {
            format!("vostok task evidence {spec} {task}")
        };
        Ok(rejected
            .iter()
            .filter(|name| entries.iter().any(|entry| &entry.name == *name))
            .map(|name| {
                let label = evidence_label(&entries, name);
                let reason = current_review(&reviews, name)
                    .filter(|record| record.mark == ReviewMark::Rejected)
                    .map_or("", |record| record.text.as_str());
                (
                    "recusas",
                    format!("{label} recusada pelo usuário: {reason}"),
                    next.clone(),
                )
            })
            .collect())
    }

    /// Recusas do `finish` por achado da revisão da diff que bloqueia, sem decisão ou a corrigir.
    fn diff_review_problems(
        &self,
        spec: &str,
        task: &str,
        file: &Path,
    ) -> Result<Vec<(&'static str, String, String)>> {
        if !is_task_folder(file) {
            return Ok(Vec::new());
        }
        let maps = crate::commands::review::review_maps(&self.harness)?;
        let mut problems = Vec::new();
        for review in crate::commands::review::diff_reviews(file)? {
            let blocks = maps
                .diff_reviewers
                .iter()
                .any(|reviewer| reviewer.name == review.persona && reviewer.bloqueia);
            if !blocks {
                continue;
            }
            let persona = &review.persona;
            for finding in review.findings.iter().filter(|f| f.severity == "bloqueia") {
                match finding.decision.as_deref() {
                    None => problems.push((
                        "revisão da diff",
                        format!(
                            "achado {} de {persona} (bloqueia) sem decisão",
                            finding.number
                        ),
                        format!(
                            "vostok review decide diff {spec} {task} --persona {persona} {} corrigir|aceitar|nova-tarefa --motivo \"<palavras do usuário>\"",
                            finding.number
                        ),
                    )),
                    Some(decision) if decision.starts_with("corrigir") => problems.push((
                        "revisão da diff",
                        format!(
                            "achado {} de {persona} marcado para corrigir aguarda a nova rodada",
                            finding.number
                        ),
                        format!(
                            "vostok review brief diff {spec} {task} --persona {persona} --rodada {}",
                            review.round + 1
                        ),
                    )),
                    Some(_) => {}
                }
            }
        }
        Ok(problems)
    }

    /// Impedimentos do `finish` na ordem fixa: nome, detalhe e próximo comando.
    fn finish_problems(
        &self,
        spec: &str,
        task: &str,
        file: &Path,
    ) -> Result<Vec<(&'static str, String, String)>> {
        let mut problems: Vec<(&'static str, String, String)> = Vec::new();
        let results = [
            ("testes", "tests_result", "tests"),
            ("regressão", "regression_result", "regression"),
            ("evidências", "evidence_result", "evidence"),
        ];
        for (name, key, command) in results {
            let value = TaskDoc::at(file).get(key).unwrap_or_default();
            if value == "passed" {
                continue;
            }
            let mut next = format!("vostok task {command} {spec} {task}");
            if key == "evidence_result" && value == "pending" {
                next.push_str(" --reviewed <arquivo>");
            }
            problems.push((name, format!("{key} '{value}'"), next));
        }
        if self.code_changed_after_tests(file)? {
            problems.push((
                "testes",
                "o código de \"Mudar\" mudou depois dos testes".into(),
                format!("vostok task tests {spec} {task}"),
            ));
        }
        problems.extend(self.rejection_problems(spec, task, file)?);
        problems.extend(self.diff_review_problems(spec, task, file)?);
        if let Err(error) = self.check_done(spec, task) {
            let text = error.to_string();
            let (first, rest) = text.split_once('\n').unwrap_or((&text, ""));
            let mut detail = first.trim_end_matches(':').to_string();
            for line in rest.lines() {
                detail.push_str(&format!("\n   {line}"));
            }
            problems.push((
                "critérios",
                detail,
                format!("vostok task check-done {spec} {task}"),
            ));
        }
        let persist = format!("vostok task persist {spec} {task}");
        for problem in self.persist_problems(spec, task, file)? {
            problems.push(("persistência", problem, persist.clone()));
        }
        let doc = TaskDoc::at(file);
        if doc.folder() {
            let describe = format!("vostok task describe {spec} {task}");
            for (key, name) in layout().document_files() {
                let text = read(&doc.part(name))?;
                if !template_leftovers(&text).is_empty() {
                    problems.push(("documentos", format!("o documento {name} de {task} ainda está no template; escreva-o a partir de vostok task describe"), describe.clone()));
                } else if doc.get(key).ok().as_deref() == Some(sha256_hex(text.as_bytes()).as_str())
                {
                    problems.push(("documentos", format!("o documento {name} de {task} não foi enriquecido desde o início; enriqueça-o a partir de vostok task describe"), describe.clone()));
                }
            }
        }
        let done = &self.status.done;
        for id in closes_after_of(file) {
            if !self.task_file(spec, &id).exists() {
                problems.push((
                    "espera de fechamento",
                    format!("{id} não existe em {spec}"),
                    format!("corrija closes_after de {task}"),
                ));
            } else if status_of(&self.task_file(spec, &id)) != *done {
                problems.push((
                    "espera de fechamento",
                    format!("{id} não está {done}"),
                    format!("conclua {id} antes"),
                ));
            }
        }
        Ok(problems)
    }

    fn run_closes_after(&self, command: ClosesAfterCommand) -> Result<()> {
        let (add, spec_id, task_id, target, reason) = match command {
            ClosesAfterCommand::Add {
                spec_id,
                task_id,
                target,
                reason,
            } => (true, spec_id, task_id, target, reason),
            ClosesAfterCommand::Remove {
                spec_id,
                task_id,
                target,
                reason,
            } => (false, spec_id, task_id, target, reason),
        };
        let (spec, task) = filled(spec_id, task_id, CLOSES_AFTER_USAGE)?;
        let target = target
            .filter(|id| !id.is_empty())
            .ok_or_else(|| usage(CLOSES_AFTER_USAGE))?;
        let reason = clean_summary(&reason.ok_or_else(|| usage(CLOSES_AFTER_USAGE))?)?;
        self.change_closes_after(&spec, &task, &target, &reason, add)
    }

    fn change_closes_after(
        &self,
        spec: &str,
        task: &str,
        target: &str,
        reason: &str,
        add: bool,
    ) -> Result<()> {
        let file = self.find_task(spec, task)?;
        self.check_task_id(target)?;
        let status = status_of(&file);
        if status == self.status.done {
            bail!("a tarefa {task} está com status '{status}'; closes_after não muda em tarefa concluída");
        }
        if target == task {
            bail!("a tarefa {task} não pode fechar depois dela mesma; nada foi gravado");
        }
        if !self.task_file(spec, target).exists() {
            bail!("a tarefa {target} não existe em {spec}; nada foi gravado");
        }
        let mut list = closes_after_of(&file);
        let listed = list.iter().any(|id| id == target);
        if add && listed {
            bail!("a tarefa {task} já fecha depois de {target}; nada foi gravado");
        }
        if !add && !listed {
            bail!("a tarefa {task} não fecha depois de {target}; nada foi gravado");
        }
        if add {
            list.push(target.to_string());
        } else {
            list.retain(|id| id != target);
        }
        let doc = TaskDoc::at(&file);
        doc.put("closes_after", &format!("[{}]", list.join(", ")))?;
        let action = if add { "acrescentada" } else { "retirada" };
        self.record_step(
            &file,
            "ajuste",
            &status,
            &format!("fecha depois de {target} {action}: {reason}"),
        )?;
        if self.is_running(&status) {
            doc.set("evidence_result", "null")?;
        }
        println!("Tarefa {task}: fecha depois de {target} {action}.");
        Ok(())
    }

    // --- set ---

    fn run_set(
        &self,
        spec_id: Option<String>,
        task_id: Option<String>,
        fields: TrivialFields,
        batch: Option<PathBuf>,
    ) -> Result<()> {
        let spec = spec_id
            .filter(|spec| !spec.is_empty())
            .ok_or_else(|| usage(SET_USAGE))?;
        let batch = match batch {
            Some(path) => read_set_batch(&path)?,
            None => {
                let task = task_id
                    .filter(|task| !task.is_empty())
                    .ok_or_else(|| usage(SET_USAGE))?;
                if fields.is_empty() {
                    return Err(usage(SET_USAGE));
                }
                vec![(task, fields)]
            }
        };
        self.set_fields(&spec, &batch)
    }

    /// Valida o lote inteiro antes de gravar a primeira tarefa: tudo ou nada (RF-07).
    fn set_fields(&self, spec: &str, batch: &[(String, TrivialFields)]) -> Result<()> {
        let types = if batch.iter().any(|(_, fields)| fields.kind.is_some()) {
            self.cfg_list("task_types")?
        } else {
            Vec::new()
        };
        let mut problems = Vec::new();
        let mut files = Vec::new();
        for (task, fields) in batch {
            let file = match self
                .check_task_id(task)
                .and_then(|()| self.adjustable_task(spec, task))
            {
                Ok(file) => file,
                Err(error) => {
                    problems.push(error.to_string());
                    continue;
                }
            };
            if !self.hash_is_current(&file)? {
                problems.push(format!(
                    "a tarefa {task} tem edição sem registro; registre-a antes (vostok task adjust record-manual {spec} {task})"
                ));
            }
            problems.extend(field_problems(task, fields, &types));
            files.push(file);
        }
        if !problems.is_empty() {
            bail!("{}\nnada foi gravado", problems.join("\n"));
        }
        let origin = self.spec_cfg("adjustment_origins.agent")?;
        for ((task, fields), file) in batch.iter().zip(&files) {
            self.apply_fields(task, fields, file, &origin)?;
        }
        Ok(())
    }

    /// Grava só os campos que mudaram, com uma linha no histórico; não mexe na aprovação (RF-05).
    fn apply_fields(
        &self,
        task: &str,
        fields: &TrivialFields,
        file: &Path,
        origin: &str,
    ) -> Result<()> {
        let changes = field_changes(&TaskDoc::at(file), fields);
        if changes.is_empty() {
            println!("{task}: nenhum campo mudou");
            return Ok(());
        }
        for change in &changes {
            TaskDoc::at(file).put(change.key, &change.stored)?;
        }
        let summary: Vec<String> = changes.iter().map(FieldChange::describe).collect();
        self.record_adjustment(file, origin, &summary.join("; "))?;
        for line in &summary {
            println!("{task}: {line}");
        }
        Ok(())
    }

    // --- depends ---

    fn run_depends(&self, command: DependsCommand) -> Result<()> {
        let (add, spec_id, task_id, dependency, reason) = match command {
            DependsCommand::Add {
                spec_id,
                task_id,
                dependency,
                reason,
            } => (true, spec_id, task_id, dependency, reason),
            DependsCommand::Remove {
                spec_id,
                task_id,
                dependency,
                reason,
            } => (false, spec_id, task_id, dependency, reason),
        };
        let (spec, task) = filled(spec_id, task_id, DEPENDS_USAGE)?;
        let dependency = dependency
            .filter(|id| !id.is_empty())
            .ok_or_else(|| usage(DEPENDS_USAGE))?;
        let reason = clean_summary(&reason.ok_or_else(|| usage(DEPENDS_USAGE))?)?;
        self.change_dependency(&spec, &task, &dependency, &reason, add)
    }

    fn change_dependency(
        &self,
        spec: &str,
        task: &str,
        dependency: &str,
        reason: &str,
        add: bool,
    ) -> Result<()> {
        let file = self.find_task(spec, task)?;
        self.check_task_id(dependency)?;
        self.require_dependency_status(&file, task)?;
        if !self.hash_is_current(&file)? {
            bail!(
                "a tarefa {task} tem edição sem registro; registre-a antes (vostok task adjust record-manual {spec} {task})"
            );
        }
        let mut dependencies = dependencies_of(&file);
        if add {
            self.check_new_dependency(spec, task, dependency, &dependencies)?;
            dependencies.push(dependency.to_string());
        } else {
            let before = dependencies.len();
            dependencies.retain(|id| id != dependency);
            if dependencies.len() == before {
                bail!("a tarefa {task} não depende de {dependency}; nada foi gravado");
            }
        }
        let approved = status_of(&file) == self.status.approved;
        let saved = self.stored_state(&file)?;
        write_dependencies(&file, &dependencies)?;
        let errors = self.errors_of(spec, &file, EvidenceNames::Normalizable)?;
        if !errors.is_empty() {
            self.restore_state(&file, &saved)?;
            bail!(
                "a tarefa {task} ficaria com problemas; nada foi gravado:\n{}",
                errors.join("\n")
            );
        }
        let summary = if add {
            format!("dependência {dependency} acrescentada: {reason}")
        } else {
            format!("dependência {dependency} retirada: {reason}")
        };
        let origin = self.spec_cfg("adjustment_origins.agent")?;
        let count = self.record_adjustment(&file, &origin, &summary)?;
        if approved {
            let approved_hash = self.spec_cfg("approved_hash_field")?;
            TaskDoc::at(&file).put(&approved_hash, &self.task_hash(&file)?)?;
        }
        self.recompute_waves(spec)?;
        println!("Ajuste {count} registrado em {task}: {summary}");
        self.settle_adjustment(spec, &file, task, &summary, add.then_some(reason))
    }

    /// A dependência muda em tarefa pendente, aprovada, em execução, em validação ou bloqueada por dependência.
    fn require_dependency_status(&self, file: &Path, task: &str) -> Result<()> {
        let status = status_of(file);
        let blocked = status == self.status.blocked;
        if [
            &self.status.pending,
            &self.status.approved,
            &self.status.queued,
            &self.status.in_progress,
            &self.status.awaiting_review,
            &self.status.executed,
            &self.status.validating,
        ]
        .contains(&&status)
        {
            return Ok(());
        }
        if blocked && !waiting_of(file).is_empty() {
            return Ok(());
        }
        if blocked {
            bail!("a tarefa {task} está bloqueada por falha; decida o bloqueio antes (vostok task resume), para os dois motivos não se misturarem");
        }
        bail!("a tarefa {task} está com status '{status}'; a dependência não muda em tarefa concluída");
    }

    /// Recalcula a onda das tarefas pendentes e aprovadas da spec; só o campo `wave` muda, sem tocar
    /// nos hashes (o front-matter fica fora do hash de conteúdo, e regravá-lo esconderia uma edição
    /// manual sem registro).
    fn recompute_waves(&self, spec: &str) -> Result<()> {
        let dir = self.tasks_root.join(spec);
        let prefix = format!("{}-", self.cfg("id.prefix")?);
        let files: Vec<PathBuf> = task_entries(&dir)?
            .into_iter()
            .filter(|file| task_id_of(file).starts_with(&prefix))
            .collect();
        let graph: Vec<(String, Vec<String>)> = files
            .iter()
            .map(|file| (task_id_of(file), dependencies_of(file)))
            .collect();
        let computed = crate::commands::plan::waves(&graph);
        for file in &files {
            let status = status_of(file);
            if status != self.status.pending && status != self.status.approved {
                continue;
            }
            let Some(wave) = computed.get(&task_id_of(file)) else {
                continue;
            };
            let wave = wave.to_string();
            if TaskDoc::at(file).get("wave").unwrap_or_default() != wave {
                TaskDoc::at(file).put("wave", &wave)?;
            }
        }
        Ok(())
    }

    fn check_new_dependency(
        &self,
        spec: &str,
        task: &str,
        dependency: &str,
        dependencies: &[String],
    ) -> Result<()> {
        if dependency == task {
            bail!("ciclo: {task} não pode depender dela mesma; nada foi gravado");
        }
        let dependency_file = self.task_file(spec, dependency);
        if !dependency_file.exists() {
            bail!("a dependência {dependency} não existe em {spec}: só vale dependência entre tarefas da mesma spec; nada foi gravado");
        }
        if dependencies.iter().any(|id| id == dependency) {
            bail!("a tarefa {task} já depende de {dependency}; nada foi gravado");
        }
        let mut seen = HashSet::new();
        let mut pending = vec![dependency.to_string()];
        while let Some(id) = pending.pop() {
            if id == task {
                bail!("ciclo: {dependency} já depende de {task}, direta ou indiretamente; nada foi gravado");
            }
            if seen.insert(id.clone()) {
                pending.extend(dependencies_of(&self.task_file(spec, &id)));
            }
        }
        Ok(())
    }

    /// Texto do estado (`estado.yml` da pasta ou o arquivo único) para desfazer uma gravação.
    fn stored_state(&self, file: &Path) -> Result<String> {
        let doc = TaskDoc::at(file);
        if doc.folder() {
            read(&doc.part(&layout().state))
        } else {
            read(file)
        }
    }

    fn restore_state(&self, file: &Path, saved: &str) -> Result<()> {
        let doc = TaskDoc::at(file);
        if doc.folder() {
            write(&doc.part(&layout().state), saved)?;
            return doc.write_readme();
        }
        write(file, saved)
    }

    /// Dependências da tarefa que ainda não foram concluídas.
    fn pending_dependencies(&self, spec: &str, file: &Path) -> Vec<String> {
        dependencies_of(file)
            .into_iter()
            .filter(|id| {
                let dependency = self.task_file(spec, id);
                !dependency.exists() || status_of(&dependency) != self.status.done
            })
            .collect()
    }

    /// Devolve a tarefa em espera a approved, mantendo a aprovação. Não grava o hash, para uma edição
    /// sem registro feita durante a espera continuar aparecendo.
    fn release_waiting(&self, file: &Path, task: &str, detail: &str) -> Result<()> {
        let approved = &self.status.approved;
        TaskDoc::at(file).set("status", approved)?;
        write_waiting(file, &[], "")?;
        self.append_record_row(file, "desbloqueio", approved, detail)?;
        println!("Tarefa {task} desbloqueada: status '{approved}'.");
        Ok(())
    }

    /// Libera as tarefas em espera da `finished` e mantém bloqueadas as que ainda esperam outra.
    fn release_dependents(&self, file: &Path, finished: &str) -> Result<()> {
        for other in task_entries(file.parent().unwrap_or(Path::new("")))? {
            let waiting = waiting_of(&other);
            if !waiting.iter().any(|id| id == finished) {
                continue;
            }
            let id = task_id_of(&other);
            let rest: Vec<String> = waiting.into_iter().filter(|dep| dep != finished).collect();
            if rest.is_empty() {
                self.release_waiting(&other, &id, &format!("{finished} concluída"))?;
                continue;
            }
            let reason = TaskDoc::at(&other)
                .get(WAITING_REASON_FIELD)
                .unwrap_or_default();
            write_waiting(&other, &rest, &reason)?;
            println!(
                "Tarefa {id} continua bloqueada: espera {}.",
                rest.join(", ")
            );
        }
        Ok(())
    }

    /// Depois de um ajuste de dependência: bloqueia a tarefa que ficou com dependência pendente ou
    /// reinicia a execução.
    fn settle_adjustment(
        &self,
        spec: &str,
        file: &Path,
        task: &str,
        summary: &str,
        reason: Option<&str>,
    ) -> Result<()> {
        if !self.is_running(&status_of(file)) {
            return Ok(());
        }
        let waiting = waiting_of(file);
        let pending = self.pending_dependencies(spec, file);
        if pending.is_empty() && waiting.is_empty() {
            return self.restart_execution(file, task, summary);
        }
        reset_results(file)?;
        if pending.is_empty() {
            self.record_step(file, "ajuste", &self.status.approved, summary)?;
            return self.release_waiting(file, task, "sem dependência pendente depois do ajuste");
        }
        let blocked = &self.status.blocked;
        TaskDoc::at(file).set("status", blocked)?;
        self.record_step(file, "ajuste", blocked, summary)?;
        let current = TaskDoc::at(file)
            .get(WAITING_REASON_FIELD)
            .unwrap_or_default();
        let reason = reason
            .map(str::to_string)
            .or_else(|| Some(current).filter(|text| !text.is_empty()))
            .unwrap_or_else(|| summary.to_string());
        write_waiting(file, &pending, &reason)?;
        if pending != waiting {
            self.record_step(
                file,
                "bloqueio",
                blocked,
                &format!("espera {}: {reason}", pending.join(", ")),
            )?;
        }
        println!("Tarefa {task} bloqueada: espera {}.", pending.join(", "));
        Ok(())
    }

    fn finish(&self, spec: &str, task: &str) -> Result<()> {
        let file = self.find_task(spec, task)?;
        self.require_running(&file, task)?;
        let problems = self.finish_problems(spec, task, &file)?;
        if !problems.is_empty() {
            bail!("{}", refusal_message(task, &problems));
        }
        if is_task_folder(&file) {
            let mut changes = crate::changes::report(&self.harness, spec, task)?;
            changes["frozen"] = serde_json::Value::Bool(true);
            let frozen = file.join("mudancas.json");
            fs::write(
                &frozen,
                format!("{}\n", serde_json::to_string_pretty(&changes)?),
            )
            .with_context(|| format!("não foi possível gravar {}", frozen.display()))?;
        }

        let done = &self.status.done;
        TaskDoc::at(&file).set("status", done)?;
        self.record_step(
            &file,
            "conclusão",
            done,
            "testes, regressão e evidências passed; critérios de conclusão marcados",
        )?;
        println!("Tarefa {task} concluída: status '{done}'.");
        self.release_dependents(&file, task)?;
        if self.wave_finished(&file)? {
            if let Some(block) = self.build_space_block() {
                println!("\n{block}");
            }
        }

        let unfinished: Vec<String> = task_entries(file.parent().unwrap_or(Path::new("")))?
            .iter()
            .filter(|other| status_of(other) != *done)
            .map(|other| task_id_of(other))
            .collect();
        if !unfinished.is_empty() {
            println!(
                "Tarefas de {spec} ainda não concluídas: {}",
                unfinished.join(" ")
            );
            return Ok(());
        }
        let implemented = self.spec_cfg("status.implemented")?;
        let spec_file = self.refined_spec(spec)?.ok_or_else(|| {
            anyhow!("a tarefa foi concluída, mas a spec {spec} não foi encontrada para marcar como '{implemented}'")
        })?;
        frontmatter_set(&spec_file, "status", &implemented)?;
        frontmatter_put(&spec_file, "updated_at", &utc_now())?;
        crate::commands::spec::record_status(&spec_file, &implemented)?;
        println!("Todas as tarefas de {spec} concluídas: spec marcada como '{implemented}'.");
        Ok(())
    }

    /// Verdadeiro quando todas as tarefas da onda de `file` estão concluídas.
    fn wave_finished(&self, file: &Path) -> Result<bool> {
        let wave = TaskDoc::at(file).get("wave").unwrap_or_default();
        let done = &self.status.done;
        Ok(task_entries(file.parent().unwrap_or(Path::new("")))?
            .iter()
            .filter(|other| TaskDoc::at(other).get("wave").unwrap_or_default() == wave)
            .all(|other| status_of(other) == *done))
    }

    /// Aviso do espaço de build acima do limite; uma falha na medição nunca barra a conclusão.
    fn build_space_block(&self) -> Option<String> {
        use crate::commands::build::{human, measure, table};
        let measure = measure(&self.harness).ok().filter(|m| m.over())?;
        Some(format!(
            "## Espaço de build\n\n{}\n\nTotal: {} de {}. Sugestão: vostok build clean --maiores\nPara não limpar automaticamente, peça uma regra do projeto (skill adjust-rules).",
            table(&measure),
            human(measure.total),
            measure.limit_text()
        ))
    }

    /// Spec refinada com o `id` informado no front-matter.
    fn refined_spec(&self, spec: &str) -> Result<Option<PathBuf>> {
        let dir = self
            .harness
            .path("specs")?
            .join(self.spec_cfg("refined_dir")?);
        Ok(markdown_files(&dir)
            .unwrap_or_default()
            .into_iter()
            .find(|file| frontmatter_get(file, "id").is_ok_and(|id| id == spec)))
    }

    fn resume(&self, spec: &str, task: &str, decision: &str, accept: Option<&str>) -> Result<()> {
        let file = self.find_task(spec, task)?;
        let status = status_of(&file);
        let blocked = &self.status.blocked;
        if status != *blocked {
            bail!("a tarefa {task} está com status '{status}'; só tarefas com status '{blocked}' são retomadas");
        }
        let decision = trim_lines(decision);
        if decision.is_empty() {
            bail!("informe a decisão do usuário");
        }
        if decision.contains('\n') {
            bail!("a decisão não pode ter quebra de linha");
        }
        let dir = self.evidence_dir(&file)?.join("validation/regression");
        let acceptances = match accept {
            Some(list) => regression_acceptances(&dir, task, list, &decision)?,
            None => Vec::new(),
        };

        let mut detail = format!("decisão do usuário: {decision}");
        if !acceptances.is_empty() {
            let mut accepted = fs::read_to_string(dir.join(ACCEPTED_FILE)).unwrap_or_default();
            for item in &acceptances {
                fs::copy(
                    dir.join(diff_name(item.number)),
                    dir.join(accepted_diff_name(item.number)),
                )?;
                accepted.push_str(&item.line);
            }
            fs::write(dir.join(ACCEPTED_FILE), accepted)?;
            let numbers: Vec<String> = acceptances
                .iter()
                .map(|item| item.number.to_string())
                .collect();
            detail.push_str(&format!("; aceito(s): {}", numbers.join(", ")));
        }
        let validating = &self.status.validating;
        TaskDoc::at(&file).set("status", validating)?;
        if acceptances.is_empty() {
            reset_results(&file)?;
            self.record_step(&file, "retomada", validating, &detail)?;
            println!("Tarefa {task} retomada: status '{validating}', tentativas e resultados zerados. Aplique a decisão e valide de novo, começando por vostok task tests.");
            return Ok(());
        }
        // O aceite não muda código nem testes: testes e evidências continuam valendo.
        TaskDoc::at(&file).set("attempts", "0")?;
        TaskDoc::at(&file).set("regression_result", "null")?;
        self.record_step(&file, "retomada", validating, &detail)?;
        println!("Tarefa {task} retomada: status '{validating}', diferença aceita. Execute vostok task regression e, com ela aprovada, vostok task finish.");
        Ok(())
    }

    // --- Persistência das evidências no projeto ---

    fn persist_settings(&self) -> Option<PersistSettings> {
        let dir = self.cfg("persist_dir").ok().filter(|dir| !dir.is_empty())?;
        let readme = self
            .cfg("persist_readme")
            .ok()
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "README.md".to_string());
        let max_mb = self
            .cfg("persist_max_mb")
            .ok()
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(10.0);
        Some(PersistSettings {
            dir,
            readme,
            max_mb,
        })
    }

    /// Evidências de "Evidências" com os subitens de cada uma.
    fn evidence_entries(&self, content: &str) -> Result<Vec<EvidenceEntry>> {
        let text = self.subsection(content, "evidence_subsection")?;
        Ok(parse_evidence_entries(&text, &self.evidence_from_verify()))
    }

    fn persist(&self, spec: &str, task: &str, options: &PersistOptions) -> Result<()> {
        let file = self.find_task(spec, task)?;
        let status = status_of(&file);
        let (validating, done) = (&self.status.validating, &self.status.done);
        if status != *validating && status != *done {
            bail!("a tarefa {task} está com status '{status}'; só tarefas com status '{validating}' ou '{done}' têm as evidências persistidas");
        }
        let Some(settings) = self.persist_settings() else {
            bail!("a persistência está desligada: defina persist_dir em config/tasks.yml (ex.: docs/evidencias/<SPEC>/<TASK>)");
        };
        let root = self.project_root()?;
        let target = settings.target(&root, spec, task);
        let source = self.evidence_dir(&file)?;
        let content = TaskDoc::at(&file).text()?;
        let evidences = self.evidence_entries(&content)?;

        let mut files: Vec<String> = Vec::new();
        for evidence in &evidences {
            if !source.join(&evidence.name).is_file() {
                bail!(
                    "evidência {} não encontrada em {}; execute vostok task evidence {spec} {task}",
                    evidence.name,
                    source.display()
                );
            }
            files.push(evidence.name.clone());
        }
        for dir in ["baseline", "validation"] {
            files.extend(relative_files(&source, &source.join(dir))?);
        }
        let decisions = persist_decisions(options, &files)?;
        let reviews = persist_reviews(&options.reviewed, &files)?;

        let limit = (settings.max_mb * 1_048_576.0) as u64;
        let mut copies: Vec<(String, PersistCopy)> = Vec::new();
        let mut findings = String::new();
        for name in &files {
            let path = source.join(name);
            let bytes = fs::read(&path)
                .with_context(|| format!("não foi possível ler {}", path.display()))?;
            let decision = decisions.get(name.as_str()).copied();
            let copy = if bytes.len() as u64 > limit {
                PersistCopy::Large {
                    size: bytes.len() as u64,
                    hash: sha256_hex(&bytes),
                    origin: relative_to(&path, &root),
                }
            } else if decision == Some(PersistDecision::Exclude) {
                PersistCopy::Excluded
            } else if let Some(text) = text_content(&bytes) {
                let text = home_to_tilde(text);
                let found = sensitive_spans(&text);
                match decision {
                    Some(PersistDecision::Redact) => PersistCopy::Text {
                        content: redact_spans(&text, &found),
                        note: Some("dado sensível redigido por decisão do usuário"),
                    },
                    Some(PersistDecision::Accept) => PersistCopy::Text {
                        content: text,
                        note: Some("dado sensível mantido por decisão do usuário"),
                    },
                    _ => {
                        for span in &found {
                            findings.push_str(&format!(
                                "- {name}:{}: {}\n",
                                span.line,
                                span.kind.label()
                            ));
                        }
                        PersistCopy::Text {
                            content: text,
                            note: None,
                        }
                    }
                }
            } else {
                PersistCopy::Binary(bytes)
            };
            copies.push((name.clone(), copy));
        }
        if !findings.is_empty() {
            bail!("dado sensível nas evidências de {task}; nada foi copiado. PARE: mostre os achados ao usuário e, com a decisão dele, execute de novo com --redact, --exclude ou --accept para cada arquivo:\n{findings}");
        }

        let readme_path = target.join(&settings.readme);
        let previous = fs::read_to_string(&readme_path).unwrap_or_default();
        if target.exists() {
            let mut allowed: HashSet<String> = files.iter().cloned().collect();
            allowed.insert(settings.readme.clone());
            let foreign: Vec<String> = relative_files(&target, &target)?
                .into_iter()
                .filter(|name| !allowed.contains(name))
                .collect();
            if !foreign.is_empty() {
                bail!(
                    "a pasta {} tem arquivos que não vieram do vostok task persist; nada foi alterado:\n- {}",
                    target.display(),
                    foreign.join("\n- ")
                );
            }
            fs::remove_dir_all(&target)?;
        }
        fs::create_dir_all(&target)?;
        let mut copied = 0;
        for (name, copy) in &copies {
            let destination = target.join(name);
            let bytes: &[u8] = match copy {
                PersistCopy::Text { content, .. } => content.as_bytes(),
                PersistCopy::Binary(bytes) => bytes,
                PersistCopy::Excluded | PersistCopy::Large { .. } => continue,
            };
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&destination, bytes)?;
            copied += 1;
        }

        let guide =
            self.persist_guide(spec, task, &file, &evidences, &copies, &reviews, &previous)?;
        fs::write(&readme_path, &guide)?;

        let skipped = copies.len() - copied;
        println!(
            "Evidências de {task} persistidas em {}: {copied} arquivo(s) copiado(s){}.",
            relative_to(&target, &root),
            if skipped > 0 {
                format!(
                    ", {skipped} não copiado(s) (excluídos ou acima de {} MB)",
                    settings.max_mb
                )
            } else {
                String::new()
            }
        );
        let pending: Vec<&str> = copies
            .iter()
            .filter(|(name, copy)| {
                matches!(copy, PersistCopy::Binary(_))
                    && !reviews.contains_key(name.as_str())
                    && !previous_review_done(&previous, name)
            })
            .map(|(name, _)| name.as_str())
            .collect();
        if !pending.is_empty() {
            println!("Binários sem revisão: revise cada um e execute de novo com --reviewed <arquivo>=<agente|usuário>:\n- {}", pending.join("\n- "));
        }
        let leftovers = template_leftovers(&guide).len();
        if leftovers > 0 {
            println!(
                "Complete o guia {}: {leftovers} campo(s) a preencher (trechos que provam e campos que faltam na tarefa).",
                relative_to(&readme_path, &root)
            );
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn persist_guide(
        &self,
        spec: &str,
        task: &str,
        file: &Path,
        evidences: &[EvidenceEntry],
        copies: &[(String, PersistCopy)],
        reviews: &HashMap<&str, &str>,
        previous: &str,
    ) -> Result<String> {
        let template_path = self.harness.path("templates")?.join(PERSIST_TEMPLATE);
        let template = read(&template_path)?;
        let template = strip_leading_comment(&template);
        let (top, entry) = template.split_once(PERSIST_ENTRY_MARKER).ok_or_else(|| {
            anyhow!(
                "template sem o marcador de entrada: {}",
                template_path.display()
            )
        })?;
        let today = &utc_now()[..10];
        let note_of = |name: &str| -> String {
            match copies
                .iter()
                .find(|(copied, _)| copied == name)
                .map(|(_, copy)| copy)
            {
                Some(PersistCopy::Text {
                    note: Some(note), ..
                }) => format!(" ({note})"),
                Some(PersistCopy::Excluded) => {
                    " (não copiado: excluído por decisão do usuário)".to_string()
                }
                Some(PersistCopy::Large { size, hash, origin }) => format!(
                    " (não copiado: {}, SHA-256 `{hash}`, original em `{origin}`)",
                    human_size(*size)
                ),
                _ => String::new(),
            }
        };

        let regression = self.evidence_dir(file)?.join("validation/regression");
        let accepted = accepted_regressions(&regression);
        let accepted_text = if accepted.is_empty() {
            "nenhuma.".to_string()
        } else {
            accepted
                .iter()
                .map(|item| {
                    format!(
                        "\n  - `{}`: {} ([diff](validation/regression/{}))",
                        item.command,
                        item.decision,
                        accepted_diff_name(item.number)
                    )
                })
                .collect()
        };
        let evidence_names: HashSet<&str> = evidences.iter().map(|e| e.name.as_str()).collect();
        let support: Vec<String> = copies
            .iter()
            .filter(|(name, _)| !evidence_names.contains(name.as_str()))
            .map(|(name, copy)| match copy {
                PersistCopy::Text { .. } | PersistCopy::Binary(_) => {
                    format!("- [{name}]({name}){}", note_of(name))
                }
                _ => format!("- {name}{}", note_of(name)),
            })
            .collect();
        let title = TaskDoc::at(file).get("title").unwrap_or_default();
        let mut values: HashMap<&str, String> = HashMap::from([
            ("TASK_ID", task.to_string()),
            ("TASK_TITLE", title),
            ("SPEC_ID", spec.to_string()),
            ("DATE", today.to_string()),
            (
                "TESTS_RESULT",
                TaskDoc::at(file).get("tests_result").unwrap_or_default(),
            ),
            (
                "REGRESSION_RESULT",
                TaskDoc::at(file)
                    .get("regression_result")
                    .unwrap_or_default(),
            ),
            ("ACCEPTED", accepted_text),
            ("SUPPORT_FILES", support.join("\n")),
        ]);
        let mut guide = render_known(top, &values);

        let automatic = self.cfg("evidence_automatic")?;
        for evidence in evidences {
            let field = |name: &str, missing: &str| {
                evidence
                    .fields
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| missing.to_string())
            };
            let copy = copies
                .iter()
                .find(|(name, _)| *name == evidence.name)
                .map(|(_, copy)| copy);
            let file_text = match copy {
                Some(PersistCopy::Text { .. } | PersistCopy::Binary(_)) => {
                    format!("[{0}]({0}){1}", evidence.name, note_of(&evidence.name))
                }
                _ => format!("{}{}", evidence.name, note_of(&evidence.name)),
            };
            let command = if evidence.kind == automatic {
                evidence.rest.clone()
            } else {
                format!("evidência manual: {}", evidence.rest)
            };
            let review = match copy {
                Some(PersistCopy::Binary(_)) => match reviews.get(evidence.name.as_str()) {
                    Some(who) => format!("revisado pelo {who} em {today}, sem dado sensível."),
                    None => previous_value(previous, &evidence.name, PERSIST_REVIEW_LABEL)
                        .unwrap_or_else(|| "#{REVISAO}".to_string()),
                },
                Some(PersistCopy::Text { .. }) => {
                    "texto conferido automaticamente; caminhos pessoais trocados por `~`."
                        .to_string()
                }
                _ => "não copiado.".to_string(),
            };
            values = HashMap::from([
                ("NAME", evidence.name.clone()),
                (
                    "PROVA",
                    evidence
                        .fields
                        .get(EVIDENCE_SHOWS_FIELD)
                        .or_else(|| evidence.fields.get(EVIDENCE_PROOF_FIELD))
                        .cloned()
                        .unwrap_or_else(|| "#{PROVA}".to_string()),
                ),
                ("COMMAND", command),
                ("FILE", file_text),
                ("TRECHO_ESPERADO", field("Trecho", "#{TRECHO_ESPERADO}")),
                (
                    "TRECHO",
                    previous_value(previous, &evidence.name, PERSIST_TRECHO_LABEL)
                        .unwrap_or_else(|| "#{TRECHO}".to_string()),
                ),
                ("FALHA", field("Falha", "#{FALHA}")),
                ("ARTEFATO", field("Artefato", "não se aplica.")),
                ("REVISAO", review),
            ]);
            guide.push_str(&render_known(entry, &values));
        }
        Ok(guide)
    }

    /// Problemas da persistência que impedem a conclusão; vazio com a persistência desligada.
    fn persist_problems(&self, spec: &str, task: &str, file: &Path) -> Result<Vec<String>> {
        let Some(settings) = self.persist_settings() else {
            return Ok(Vec::new());
        };
        let target = settings.target(&self.project_root()?, spec, task);
        let readme = target.join(&settings.readme);
        let Ok(guide) = fs::read_to_string(&readme) else {
            return Ok(vec![format!(
                "evidências não persistidas: falta {}; execute vostok task persist {spec} {task}",
                readme.display()
            )]);
        };
        let mut problems = Vec::new();
        for evidence in self.evidence_entries(&TaskDoc::at(file).text()?)? {
            if !guide
                .lines()
                .any(|line| line == format!("## {}", evidence.name))
            {
                problems.push(format!(
                    "o guia {} não tem a entrada da evidência {}",
                    settings.readme, evidence.name
                ));
            }
        }
        for (line, text) in template_leftovers(&guide) {
            problems.push(format!(
                "o guia {} tem campo a preencher: linha {line}: {text}",
                settings.readme
            ));
        }
        Ok(problems)
    }

    // --- Migração para o formato de pasta ---

    /// Converte as tarefas `TASK-NN.md` da spec em pastas `TASK-NN/`, com as evidências dentro.
    /// Tudo ou nada: as pastas são montadas à parte e só entram no lugar depois de todas prontas.
    fn migrate(&self, spec: &str) -> Result<()> {
        if !is_spec_id(spec) {
            bail!("ID de spec inválido: '{spec}'");
        }
        let dir = self.tasks_root.join(spec);
        if !dir.is_dir() {
            bail!(
                "a spec {spec} não tem tarefas em {}; só specs em andamento são migradas",
                dir.display()
            );
        }
        let files = task_entries(&dir)?;
        if files.iter().all(|file| is_task_folder(file)) {
            println!("A spec {spec} já está no formato de pasta; nada mudou.");
            return Ok(());
        }
        for file in &files {
            let stored = TaskDoc::at(file)
                .get(&self.spec_cfg("content_hash_field")?)
                .unwrap_or_default();
            if !matches!(stored.as_str(), "" | "null" | "-") && stored != self.task_hash(file)? {
                bail!(
                    "a tarefa {} tem edição manual sem registro; registre o ajuste (skill adjust-task) antes de migrar; nada foi migrado",
                    task_id_of(file)
                );
            }
        }
        let staging = dir.join(MIGRATION_DIR);
        if staging.exists() {
            fs::remove_dir_all(&staging)?;
        }
        let staged = files
            .iter()
            .map(|file| self.stage_folder(file, &staging))
            .collect::<Result<Vec<PathBuf>>>();
        let staged = match staged {
            Ok(staged) => staged,
            Err(error) => {
                let _ = fs::remove_dir_all(&staging);
                return Err(error.context("nada foi migrado"));
            }
        };
        let evidence_root = dir.join(self.cfg("evidence_dir")?);
        for (file, folder) in files.iter().zip(&staged) {
            let task = task_id_of(file);
            let evidence = evidence_root.join(&task);
            if evidence.is_dir() {
                fs::rename(&evidence, folder.join(&layout().evidence_dir))?;
            }
            fs::remove_file(file)?;
            fs::rename(folder, dir.join(&task))?;
        }
        fs::remove_dir(&staging)?;
        if evidence_root.is_dir() && fs::read_dir(&evidence_root)?.next().is_none() {
            fs::remove_dir(&evidence_root)?;
        }
        println!(
            "Spec {spec} migrada para o formato de pasta: {} tarefa(s).",
            files.len()
        );
        Ok(())
    }

    /// Monta a pasta da tarefa em `staging`: o front-matter vira o estado, cada trecho vai para o
    /// seu arquivo e o card dá lugar ao `README.md`. A aprovação que valia continua valendo.
    fn stage_folder(&self, file: &Path, staging: &Path) -> Result<PathBuf> {
        let layout = layout();
        let task = task_id_of(file);
        let content = read(file)?;
        let mut state: Vec<String> = frontmatter_lines(&content)
            .ok_or_else(|| anyhow!("a tarefa {task} não tem front-matter: {}", file.display()))?
            .into_iter()
            .map(str::to_string)
            .collect();
        let approved_field = self.spec_cfg("approved_hash_field")?;
        let approved = TaskDoc::at(file).get(&approved_field).unwrap_or_default();
        let hash_field = self.spec_cfg("content_hash_field")?;
        let never_hashed = matches!(
            TaskDoc::at(file)
                .get(&hash_field)
                .unwrap_or_default()
                .as_str(),
            "" | "null" | "-"
        );
        let still_approved = approved == self.content_hash(&content)?;
        let description = content
            .lines()
            .find_map(|line| line.trim().strip_prefix(CARD_DESCRIPTION))
            .unwrap_or_default();
        upsert_line(
            &mut state,
            "description",
            &format!("\"{}\"", yaml_escape(description.trim())),
        );
        let folder = staging.join(&task);
        fs::create_dir_all(&folder)
            .with_context(|| format!("não foi possível criar {}", folder.display()))?;
        write(
            &folder.join(&layout.state),
            &format!("{}\n", state.join("\n")),
        )?;
        let parts = split_task_text(&content);
        for name in [
            &layout.execution,
            &layout.verification,
            &layout.criteria,
            &layout.executive,
            &layout.technical,
            &layout.record,
        ] {
            let text = parts
                .iter()
                .find_map(|(part, text)| (part == name).then_some(text.as_str()))
                .unwrap_or_default();
            write(
                &folder.join(name),
                &format!("{}\n", text.trim_matches('\n')),
            )?;
        }
        self.record_step(&folder, "migração", "pasta", "formato antigo convertido")?;
        let doc = TaskDoc::at(&folder);
        if still_approved {
            doc.put(&approved_field, &self.task_hash(&folder)?)?;
        }
        // Sem hash no formato antigo, a tarefa segue à espera do registro da edição manual.
        if never_hashed {
            doc.put(&hash_field, "null")?;
            for (key, _) in layout.hashed_files() {
                doc.put(key, "null")?;
            }
        }
        Ok(folder)
    }

    // --- Hash, registro de execução e histórico de ajustes ---

    /// Hash do conteúdo depois do front-matter. Em tarefas, sem o "Registro de execução", escrito só
    /// pelos scripts: gravar uma linha nele não muda o hash.
    fn content_hash(&self, content: &str) -> Result<String> {
        let record = self.cfg("record_section")?;
        let has_record = markdown_section(content, &record).is_some();
        let record_heading = format!("## {record}");
        let mut in_code = false;
        let mut skipping = false;
        let mut body = String::new();
        for line in body_lines(content) {
            if has_record {
                if is_fence(line) {
                    in_code = !in_code;
                }
                if !in_code && line.starts_with("## ") {
                    skipping = line == record_heading;
                }
                if skipping {
                    continue;
                }
            }
            body.push_str(line);
            body.push('\n');
        }
        Ok(sha256_hex(body.as_bytes()))
    }

    /// Hash de aprovação e de edição manual: na pasta, só os arquivos de execução (o executivo e o
    /// técnico ficam fora); no arquivo único, o conteúdo sem o registro de execução.
    fn task_hash(&self, file: &Path) -> Result<String> {
        let doc = TaskDoc::at(file);
        if doc.folder() {
            doc.check()?;
            return doc.execution_hash();
        }
        self.content_hash(&doc.text()?)
    }

    fn hash_is_current(&self, file: &Path) -> Result<bool> {
        let doc = TaskDoc::at(file);
        let stored = doc
            .get(&self.spec_cfg("content_hash_field")?)
            .unwrap_or_default();
        Ok(stored == self.task_hash(file)? && !(doc.folder() && doc.state_edited()?))
    }

    fn store_hash(&self, file: &Path) -> Result<()> {
        let doc = TaskDoc::at(file);
        let field = self.spec_cfg("content_hash_field")?;
        if doc.folder() {
            return doc.store_hashes(&field);
        }
        doc.put(&field, &self.task_hash(file)?)
    }

    /// Acrescenta uma linha ao "Registro de execução" e grava o hash do conteúdo.
    fn record_step(&self, file: &Path, step: &str, result: &str, detail: &str) -> Result<()> {
        self.append_record_row(file, step, result, detail)?;
        self.store_hash(file)
    }

    /// Acrescenta uma linha ao "Registro de execução" sem gravar o hash, para uma edição feita durante
    /// a espera continuar aparecendo.
    fn append_record_row(&self, file: &Path, step: &str, result: &str, detail: &str) -> Result<()> {
        let section = self.cfg("record_section")?;
        let content = TaskDoc::at(file).text()?;
        let count = markdown_section(&content, &section)
            .map(|text| text.lines().filter(|line| is_numbered_row(line)).count())
            .unwrap_or(0);
        let row = format!(
            "| {} | {} | {} | {} | {} |",
            count + 1,
            &utc_now()[..10],
            escape_pipes(step),
            escape_pipes(result),
            escape_pipes(detail)
        );
        let updated = insert_table_row(&content, &format!("## {section}"), &row, false)
            .ok_or_else(|| anyhow!("seção '## {section}' sem a tabela; nada registrado"))?;
        TaskDoc::at(file).write_text(&updated)
    }

    /// Registra um ajuste: linha no histórico, contagem, datas e, por último, o hash. Devolve o número.
    fn record_adjustment(&self, file: &Path, origin: &str, summary: &str) -> Result<u64> {
        let count = number_or_zero(&TaskDoc::at(file).get("adjustments").unwrap_or_default()) + 1;
        let now = utc_now();
        let heading = self.history_heading()?;
        let row = format!(
            "| {count} | {} | {origin} | {} |",
            &now[..10],
            escape_pipes(summary)
        );
        let updated = insert_table_row(
            &TaskDoc::at(file).text()?,
            &format!("## {heading}"),
            &row,
            true,
        )
        .ok_or_else(|| anyhow!("seção ausente: '## {heading}'; nenhum ajuste registrado"))?;
        TaskDoc::at(file).write_text(&updated)?;
        TaskDoc::at(file).put("adjustments", &count.to_string())?;
        TaskDoc::at(file).put("adjusted_at", &now)?;
        TaskDoc::at(file).put("updated_at", &now)?;
        self.retire_orphans(file)?;
        self.store_hash(file)?;
        if TaskDoc::at(file).folder() {
            TaskDoc::at(file).refresh_state_hash()?;
        }
        Ok(count)
    }

    /// Resumo de um ajuste manual, com as seções alteradas desde o último commit quando houver.
    fn manual_summary(&self, file: &Path) -> Result<String> {
        let summary = self.spec_cfg("manual_adjustment_summary")?;
        let doc = TaskDoc::at(file);
        let sections = if doc.folder() {
            doc.edited_files()?.join(", ")
        } else {
            changed_sections(file, &self.history_heading()?)?
        };
        Ok(if sections.is_empty() {
            summary
        } else {
            format!("{summary}: {sections}")
        })
    }

    // --- Validação da tarefa ---

    /// Problemas da tarefa, prefixados pelo ID. A cobertura é a da própria tarefa, que não muda aqui.
    fn errors_of(&self, spec: &str, file: &Path, names: EvidenceNames) -> Result<Vec<String>> {
        let upstream = upstream_paths(&self.tasks_root.join(spec), &task_id_of(file), |file| {
            self.created_paths(file)
        })?;
        self.task_errors(file, &upstream, names)
    }

    fn task_errors(
        &self,
        file: &Path,
        upstream: &HashSet<String>,
        names: EvidenceNames,
    ) -> Result<Vec<String>> {
        let id = task_id_of(file);
        let content = TaskDoc::at(file).text()?;
        // Na tarefa em pasta, o card é gerado, e o executivo e o técnico são conferidos nos arquivos.
        let folder = is_task_folder(file);
        let checked = if folder {
            before_section(&content, &self.cfg("description_section")?)
        } else {
            content.clone()
        };
        let mut errors: Vec<String> = template_leftovers(&checked)
            .into_iter()
            .map(|(line, text)| format!("variável sem preencher: {line}:{text}"))
            .collect();
        errors.extend(self.fixed_section_errors(&content)?);
        errors.extend(self.subsection_errors(&content, folder)?);
        if folder {
            let doc = TaskDoc::at(file);
            for name in [&layout().executive, &layout().technical] {
                if !template_leftovers(&read(&doc.part(name))?).is_empty() {
                    errors.push(format!(
                        "o documento {name} de {id} ainda está no template; escreva-o com o que a tarefa vai fazer"
                    ));
                }
            }
        } else {
            errors.extend(self.description_errors(&content)?);
        }
        let running = self.is_running(&status_of(file));
        errors.extend(self.change_errors(&content, upstream, running)?);
        errors.extend(self.done_errors(&content)?);
        let created = if running {
            Vec::new()
        } else {
            self.created_paths(file)?
        };
        let folders = new_folders(&self.project_root()?, &created);
        errors.extend(self.baseline_errors(&content, &created, &folders)?);
        errors.extend(self.evidence_errors(&content, names)?);
        Ok(errors
            .into_iter()
            .map(|error| format!("{id}: {error}"))
            .collect())
    }

    /// Seções escritas só pelos scripts: precisam existir com a tabela, para receber as linhas.
    fn fixed_section_errors(&self, content: &str) -> Result<Vec<String>> {
        let mut errors = Vec::new();
        for section in [self.cfg("record_section")?, self.history_heading()?] {
            match markdown_section(content, &section) {
                None => errors.push(format!("seção ausente: '## {section}'")),
                Some(text) if !text.lines().any(|line| line.starts_with('|')) => {
                    errors.push(format!("a seção '## {section}' está sem a tabela"))
                }
                Some(_) => {}
            }
        }
        Ok(errors)
    }

    /// Subseções obrigatórias; na tarefa em pasta, só as de execução (a descrição é escrita depois).
    fn subsection_errors(&self, content: &str, folder: bool) -> Result<Vec<String>> {
        let mut errors = Vec::new();
        let kinds: &[&str] = if folder {
            &["execution"]
        } else {
            &["execution", "description"]
        };
        for kind in kinds {
            let section = self.cfg(&format!("{kind}_section"))?;
            for sub in self.cfg_list(&format!("{kind}_subsections"))? {
                match markdown_subsection(content, &section, &sub) {
                    None => errors.push(format!("subseção ausente: '### {sub}'")),
                    Some(text) if !has_text(&text) => {
                        errors.push(format!("a subseção '{sub}' está vazia"))
                    }
                    Some(_) => {}
                }
            }
        }
        Ok(errors)
    }

    fn description_errors(&self, content: &str) -> Result<Vec<String>> {
        let mut errors = Vec::new();
        let section = self.cfg("description_section")?;
        let max = number_or_zero(&self.cfg("executive_summary_max_lines")?);
        let lines = markdown_subsection(
            content,
            &section,
            &self.cfg("executive_summary_subsection")?,
        )
        .map_or(0, |text| text.lines().filter(|line| has_text(line)).count());
        if lines as u64 > max {
            errors.push(format!(
                "o resumo executivo tem {lines} linhas (máximo: {max})"
            ));
        }
        let card = markdown_subsection(content, &section, &self.cfg("card_subsection")?)
            .unwrap_or_default();
        for field in self.cfg_list("card_fields")? {
            if !card.contains(&format!("- **{field}:**")) {
                errors.push(format!("campo do card ausente: '{field}'"));
            }
        }
        Ok(errors)
    }

    /// Arquivos a mudar, com a ação coerente com a existência do caminho. Um caminho criado por uma
    /// tarefa de que esta depende conta como existente. Em execução (`running`), `criar` e `remover`
    /// não são conferidos: a própria tarefa já pode ter criado ou removido o caminho.
    fn change_errors(
        &self,
        content: &str,
        upstream: &HashSet<String>,
        running: bool,
    ) -> Result<Vec<String>> {
        let root = self.project_root()?;
        let items = change_items(&self.subsection(content, "change_subsection")?);
        let mut errors = Vec::new();
        for (action, path) in &items {
            if !COMPONENT_ACTIONS.contains(&action.as_str()) {
                errors.push(format!(
                    "ação inválida para '{path}': '{action}' (use: {})",
                    COMPONENT_ACTIONS.join(" ")
                ));
                continue;
            }
            if running && action != ALTER_ACTION {
                continue;
            }
            let exists = Path::new(&format!("{}/{path}", root.display())).exists();
            if action == CREATE_ACTION && exists {
                errors.push(format!("'{path}' já existe; use a ação 'alterar'"));
            } else if action != CREATE_ACTION && !exists && !upstream.contains(path) {
                errors.push(format!("'{path}' não existe nem é criado por uma tarefa de que ela depende; use a ação 'criar' ou corrija o caminho"));
            }
        }
        if items.is_empty() {
            errors.push(format!(
                "'{}' sem nenhum item no formato: - `caminho` (ação): motivo",
                self.cfg("change_subsection")?
            ));
        }
        Ok(errors)
    }

    /// Critérios de conclusão: um checkbox por critério, seguido da forma de comprová-lo numa citação
    /// recuada ("  > Como comprovar: ...").
    fn done_errors(&self, content: &str) -> Result<Vec<String>> {
        let sub = self.cfg("done_subsection")?;
        let label = format!("{}:", self.cfg("done_proof_label")?);
        let text = self.subsection(content, "done_subsection")?;
        let mut errors = Vec::new();
        let mut criterion = "";
        let mut proven = true;
        let mut count = 0;
        for item in text.lines().filter(|line| has_text(line)) {
            if is_checkbox(item) {
                if !proven {
                    errors.push(format!("'{sub}' com critério sem '{label}': {criterion}"));
                }
                criterion = item;
                proven = false;
                count += 1;
            } else if let Some(proof) = quoted(item)
                .and_then(|quote| quote.strip_prefix(label.as_str()))
                .filter(|_| !criterion.is_empty())
            {
                proven |= has_text(proof);
            } else {
                errors.push(format!("'{sub}' com linha fora do formato: {item}"));
            }
        }
        if !proven {
            errors.push(format!("'{sub}' com critério sem '{label}': {criterion}"));
        }
        if count == 0 && !text.is_empty() {
            errors.push(format!(
                "'{sub}' sem nenhum critério no formato de checkbox: - [ ] critério"
            ));
        }
        Ok(errors)
    }

    /// Cada item de "Baseline" é um comando no formato "- `comando`", e há ao menos um.
    fn baseline_errors(
        &self,
        content: &str,
        created: &[String],
        folders: &[String],
    ) -> Result<Vec<String>> {
        let text = self.subsection(content, "baseline_subsection")?;
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let sub = self.cfg("baseline_subsection")?;
        let mut errors = Vec::new();
        let mut count = 0;
        for item in text.lines().filter(|line| has_text(line)) {
            if is_baseline_item(item) {
                count += 1;
                if expected_change(item).is_some_and(|(_, reason)| reason.is_empty()) {
                    errors.push(format!("'{sub}' com item (muda) sem motivo: {item}"));
                }
                if let Some(command) = baseline_command(item) {
                    errors.extend(delivery_errors(&sub, command, created, folders));
                }
            } else {
                errors.push(format!(
                    "'{sub}' com item fora do formato: {item} (use: - `comando`)"
                ));
            }
        }
        if count == 0 {
            errors.push(format!("'{sub}' sem nenhum item no formato: - `comando`"));
        }
        Ok(errors)
    }

    /// Itens de "Evidências": "- `arquivo` (automática): `comando`", "- `arquivo` (manual): descrição"
    /// ou o texto único de `evidence_none`. No ajuste, o nome com caminho normalizável é aceito.
    fn evidence_errors(&self, content: &str, names: EvidenceNames) -> Result<Vec<String>> {
        let text = self.subsection(content, "evidence_subsection")?;
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let sub = self.cfg("evidence_subsection")?;
        let automatic = self.cfg("evidence_automatic")?;
        let manual = self.cfg("evidence_manual")?;
        let none = self.cfg("evidence_none")?;
        let filled_lines: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        if filled_lines.join("\n") == none {
            return Ok(Vec::new());
        }
        let mut errors = Vec::new();
        let mut count = 0;
        // Nome final de cada item, com o nome escrito quando ele tem caminho.
        let mut finals: Vec<(&str, Option<&str>)> = Vec::new();
        let kinds = self.evidence_kinds();
        for item in text
            .lines()
            .filter(|line| has_text(line) && !is_indented(line))
        {
            if let Some(name) = new_kind_name(item, &kinds) {
                count += 1;
                finals.push((name, None));
                if !is_valid_evidence_name(name) {
                    errors.push(format!("'{sub}' com nome de evidência inválido: `{name}` (o nome é só o nome do arquivo, sem caminho, sem começar por '.' e diferente de 'baseline' e 'validation'): {item}"));
                }
            } else if is_automatic_evidence(item, &automatic) || is_manual_evidence(item, &manual) {
                count += 1;
                let name = evidence_item(item).map_or("", |(name, _, _)| name);
                match normalized_evidence_name(item) {
                    Some(normalized) if names == EvidenceNames::Normalizable => {
                        finals.push((normalized, Some(name)))
                    }
                    _ => {
                        finals.push((name, None));
                        errors.extend(
                            evidence_name_problem(item)
                                .map(|problem| format!("'{sub}' com {problem}")),
                        );
                    }
                }
            } else {
                errors.push(format!("'{sub}' com item fora do formato: {item} (use: - `arquivo` ({automatic}): `comando`, - `arquivo` ({}), - `arquivo` ({}): `caminho`, - `arquivo` ({}): `comando` ou - `arquivo` ({manual}): descrição)", kinds.from_verify, kinds.diff, kinds.print));
            }
        }
        let entries = parse_evidence_entries(&text, &self.evidence_from_verify());
        errors.extend(
            falha_problems(&entries)
                .0
                .into_iter()
                .map(|problem| format!("'{sub}' com {problem}")),
        );
        let block = verify_block(&self.subsection(content, "verify_subsection")?);
        let items = change_items(&self.subsection(content, "change_subsection")?);
        let created = created_of(&items);
        let changed: Vec<String> = items.into_iter().map(|(_, path)| path).collect();
        errors.extend(evidence_rule_errors(
            &kinds,
            &sub,
            &self.cfg("verify_subsection")?,
            &text,
            &block,
            &changed,
            &created,
        ));
        let root = self.project_root()?;
        errors.extend(depends_errors(
            &sub,
            &text,
            &self.evidence_from_verify(),
            &root,
            self.work_dir_relative(&root).as_deref(),
        ));
        if count == 0 {
            errors.push(format!(
                "'{sub}' sem nenhum item no formato e sem o texto '{none}'"
            ));
        }
        errors.extend(
            repeated_evidence_names(&finals)
                .into_iter()
                .map(|error| format!("'{sub}' com {error}")),
        );
        let fields = self.evidence_fields();
        errors.extend(evidence_subitem_errors(&text, &sub, fields.as_ref(), false));
        if let Some((field, max)) = self.evidence_title() {
            errors.extend(evidence_title_errors(&text, &sub, &field, max));
        }
        Ok(errors)
    }

    /// Tarefa com o nome de evidência com caminho trocado pelo nome do arquivo, e os avisos.
    fn evidence_renames(&self, file: &Path) -> Result<(String, Vec<String>)> {
        Ok(renamed_evidence(
            &TaskDoc::at(file).text()?,
            &self.cfg("execution_section")?,
            &self.cfg("evidence_subsection")?,
            &task_id_of(file),
        ))
    }

    /// Caminhos que a tarefa cria ("Mudar" com a ação `criar`).
    fn created_paths(&self, file: &Path) -> Result<Vec<String>> {
        let content = TaskDoc::at(file).text()?;
        Ok(created_of(&change_items(
            &self.subsection(&content, "change_subsection")?,
        )))
    }
}

// --- Leitura da tarefa ---

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("não foi possível ler {}", path.display()))
}

fn write(path: &Path, content: &str) -> Result<()> {
    fs::write(path, content).with_context(|| format!("não foi possível gravar {}", path.display()))
}

fn task_id_of(file: &Path) -> String {
    file.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Pasta onde `vostok task migrate` monta as tarefas antes de pô-las no lugar.
const MIGRATION_DIR: &str = ".migracao";

/// Início da linha do card com a descrição da tarefa.
const CARD_DESCRIPTION: &str = "- **Descrição:** ";

/// Instrução do `vostok task describe`.
const DESCRIBE_GUIDE: &str = "Escreva <EXECUTIVE> para quem não é técnico: o que a tarefa entregou e por que importa, sem código. Escreva <TECHNICAL> para quem mantém o código: o que mudou em cada arquivo, as decisões e como foi verificado. Descreva o que foi feito, a partir do material abaixo, sem copiar os passos.";

/// Partes que `vostok task load --part` aceita.
const TASK_PARTS: [&str; 5] = [
    "execucao",
    "verificacao",
    "criterios",
    "executivo",
    "tecnico",
];

/// Campo do estado com o hash do próprio `estado.yml`, sem esta linha.
const STATE_HASH_KEY: &str = "state_hash";

/// Nomes dos arquivos e das seções da tarefa em pasta, lidos de `config/tasks.yml` na criação de
/// `Tasks`; sem as chaves (projetos antigos), os nomes do contrato.
pub(crate) struct TaskLayout {
    pub(crate) state: String,
    pub(crate) execution: String,
    pub(crate) verification: String,
    pub(crate) criteria: String,
    pub(crate) executive: String,
    pub(crate) technical: String,
    pub(crate) record: String,
    pub(crate) readme: String,
    /// Conteúdo do template do `README.md` da tarefa; vazio sem o template, e então o README não é gerado.
    pub(crate) readme_template: String,
    record_section: String,
    card_heading: String,
    pub(crate) evidence_dir: String,
    pub(crate) execution_section: String,
    pub(crate) description_section: String,
    pub(crate) executive_heading: String,
    pub(crate) technical_heading: String,
}

impl TaskLayout {
    fn read(config: &Path) -> Self {
        let get = |key: &str, default: &str| {
            config_get(config, key)
                .ok()
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| default.to_string())
        };
        Self {
            state: get("task_files.state", "estado.yml"),
            execution: get("task_files.execution", "execucao.md"),
            verification: get("task_files.verification", "verificacao.md"),
            criteria: get("task_files.criteria", "criterios.md"),
            executive: get("task_files.executive", "executivo.md"),
            technical: get("task_files.technical", "tecnico.md"),
            record: get("task_files.record", "registro.md"),
            readme: get("task_files.readme", "README.md"),
            readme_template: String::new(),
            evidence_dir: get("task_evidence_dir", "evidencias"),
            execution_section: get("execution_section", "Execução"),
            description_section: get("description_section", "Descrição"),
            executive_heading: get("executive_summary_subsection", "Resumo executivo"),
            technical_heading: get("technical_details_subsection", "Detalhes técnicos"),
            record_section: get("record_section", "Registro de execução"),
            card_heading: get("card_subsection", "Card"),
        }
    }

    /// Arquivos de execução, na ordem em que entram no texto da tarefa.
    fn execution_files(&self) -> [&str; 3] {
        [&self.execution, &self.verification, &self.criteria]
    }

    /// Campo do estado com o hash de cada documento no início da tarefa, e o arquivo.
    fn document_files(&self) -> [(&'static str, &str); 2] {
        [
            ("executive_hash", &self.executive),
            ("technical_hash", &self.technical),
        ]
    }

    /// Campo do estado que guarda o hash de cada arquivo de execução.
    fn hashed_files(&self) -> [(&'static str, &str); 3] {
        [
            ("execution_hash", &self.execution),
            ("verification_hash", &self.verification),
            ("criteria_hash", &self.criteria),
        ]
    }
}

static TASK_LAYOUT: std::sync::OnceLock<TaskLayout> = std::sync::OnceLock::new();

/// Fixa os nomes dos arquivos da tarefa e o template do README, lidos da configuração do harness.
pub(crate) fn init_layout(harness: &Harness) {
    let config = harness.config_file("tasks.yml");
    let mut layout = TaskLayout::read(&config);
    layout.readme_template = harness
        .path("templates")
        .ok()
        .map(|templates| templates.join(task_template_dir(&config)))
        .and_then(|dir| fs::read_to_string(dir.join(layout.readme.to_lowercase())).ok())
        .unwrap_or_default();
    let _ = TASK_LAYOUT.set(layout);
}

/// Pasta dos templates da tarefa em pasta, relativa a `paths.templates`.
pub(crate) fn task_template_dir(config: &Path) -> String {
    config_get(config, "task_folder_template_dir")
        .ok()
        .filter(|dir| !dir.is_empty())
        .unwrap_or_else(|| "task".to_string())
}

/// Template do `registro.md` da tarefa em pasta.
fn record_template(harness: &Harness) -> Result<String> {
    let config = harness.config_file("tasks.yml");
    let template = harness
        .path("templates")?
        .join(task_template_dir(&config))
        .join(layout().record.to_lowercase());
    fs::read_to_string(&template)
        .with_context(|| format!("template não encontrado: {}", template.display()))
}

/// Linha separadora de tabela markdown (`|---|:--:|`).
fn is_table_separator(line: &str) -> bool {
    line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

pub(crate) fn layout() -> &'static TaskLayout {
    TASK_LAYOUT.get_or_init(|| TaskLayout::read(Path::new("")))
}

/// Pasta de tarefa no formato novo: tem o arquivo de estado.
pub(crate) fn is_task_folder(path: &Path) -> bool {
    path.join(&layout().state).is_file()
}

/// Uma tarefa no disco. Os comandos leem e gravam o estado, o texto e o registro de uma tarefa só
/// por aqui. No arquivo único `TASK-NN.md`, o estado é o front-matter. Na pasta `TASK-NN/`, o estado
/// fica em `estado.yml`, o registro e o histórico em `registro.md`, e o texto é montado dos arquivos
/// com os mesmos títulos do arquivo único, para os comandos lerem os dois formatos igual.
pub(crate) struct TaskDoc<'a> {
    file: &'a Path,
}

impl<'a> TaskDoc<'a> {
    pub(crate) fn at(file: &'a Path) -> Self {
        Self { file }
    }

    pub(crate) fn folder(&self) -> bool {
        is_task_folder(self.file)
    }

    pub(crate) fn part(&self, name: &str) -> PathBuf {
        self.file.join(name)
    }

    /// Recusa a pasta sem algum arquivo de execução ou sem o registro.
    pub(crate) fn check(&self) -> Result<()> {
        if !self.folder() {
            return Ok(());
        }
        let layout = layout();
        for name in layout
            .execution_files()
            .into_iter()
            .chain([layout.record.as_str()])
        {
            if !self.part(name).is_file() {
                bail!(
                    "a tarefa {} não tem o arquivo {name}: {}",
                    task_id_of(self.file),
                    self.part(name).display()
                );
            }
        }
        Ok(())
    }

    /// Valor de um campo do estado.
    pub(crate) fn get(&self, key: &str) -> Result<String> {
        if !self.folder() {
            return frontmatter_get(self.file, key);
        }
        let path = self.part(&layout().state);
        let prefix = format!("{key}:");
        read(&path)?
            .lines()
            .find_map(|line| line.strip_prefix(&prefix).map(state_value))
            .ok_or_else(|| anyhow!("Chave '{key}' não encontrada em {}", path.display()))
    }

    /// Grava um campo existente do estado.
    fn set(&self, key: &str, value: &str) -> Result<()> {
        if !self.folder() {
            return frontmatter_set(self.file, key, value);
        }
        self.get(key)?;
        self.put(key, value)
    }

    /// Grava um campo do estado, acrescentando-o se ainda não existir. Com o `state_hash` em dia, ele
    /// acompanha a gravação; com uma edição manual pendente, fica como está para ela aparecer.
    fn put(&self, key: &str, value: &str) -> Result<()> {
        if !self.folder() {
            return frontmatter_put(self.file, key, value);
        }
        let path = self.part(&layout().state);
        let in_sync = self.state_in_sync()?;
        let mut lines = state_lines(&read(&path)?);
        upsert_line(&mut lines, key, value);
        if in_sync {
            let digest = state_digest(&lines);
            upsert_line(&mut lines, STATE_HASH_KEY, &digest);
        }
        write(&path, &format!("{}\n", lines.join("\n")))?;
        self.write_readme()
    }

    /// Grava os hashes da tarefa em pasta: o de aprovação, o de cada arquivo de execução e o do
    /// estado. A edição manual do estado ainda não registrada não é apagada.
    pub(crate) fn store_hashes(&self, content_hash_field: &str) -> Result<()> {
        self.put(content_hash_field, &self.execution_hash()?)?;
        for (key, name) in layout().hashed_files() {
            self.put(key, &self.part_hash(name)?)?;
        }
        if !self.state_edited()? {
            self.refresh_state_hash()?;
        }
        Ok(())
    }

    /// Refaz o `README.md` da tarefa pelo template: estado, links dos arquivos e card, com os
    /// critérios de `criterios.md`. Sem o template ou sem os arquivos de execução, não grava nada.
    fn write_readme(&self) -> Result<()> {
        let layout = layout();
        if layout.readme_template.is_empty() || self.check().is_err() {
            return Ok(());
        }
        let field = |key: &str| {
            let value = self.get(key).unwrap_or_default();
            if matches!(value.as_str(), "" | "null") {
                "-".to_string()
            } else {
                value
            }
        };
        let list = |key: &str| {
            let value = self.get(key).unwrap_or_default().replace(['[', ']'], "");
            if value.trim().is_empty() {
                "-".to_string()
            } else {
                value
            }
        };
        let profile = match field("profile").as_str() {
            "-" => field("effort"),
            profile => profile.to_string(),
        };
        let criteria: Vec<String> = read(&self.part(&layout.criteria))?
            .lines()
            .filter(|line| line.starts_with("- ["))
            .map(|line| format!("  {line}"))
            .collect();
        let criteria = if criteria.is_empty() {
            "  - -".to_string()
        } else {
            criteria.join("\n")
        };
        let values = HashMap::from([
            ("TASK_ID", task_id_of(self.file)),
            ("SPEC_ID", field("spec")),
            ("TASK_TITLE", field("title")),
            ("TASK_STATUS", field("status")),
            ("TASK_WAVE", field("wave")),
            ("TASK_DEPENDS", list("depends_on")),
            ("TASK_BLOCKED_BY", list("depends_on")),
            ("TASK_TYPE", field("type")),
            ("TASK_PROFILE", profile),
            ("TASK_LABELS", list("labels")),
            ("TASK_CARD_DESCRIPTION", field("description")),
            ("TASK_CARD_CRITERIA", criteria),
        ]);
        let text = format!("{}\n", render(&layout.readme_template, &values).trim_end());
        let path = self.part(&layout.readme);
        if read(&path).unwrap_or_default() != text {
            write(&path, &text)?;
        }
        Ok(())
    }

    /// Grava no estado o hash do executivo e do técnico, para o `finish` exigir que mudem. Sem
    /// efeito no arquivo único.
    fn store_document_hashes(&self) -> Result<()> {
        if !self.folder() {
            return Ok(());
        }
        for (key, name) in layout().document_files() {
            self.put(key, &self.part_hash(name)?)?;
        }
        Ok(())
    }

    /// Grava o `state_hash` do estado como está.
    fn refresh_state_hash(&self) -> Result<()> {
        let path = self.part(&layout().state);
        let mut lines = state_lines(&read(&path)?);
        let digest = state_digest(&lines);
        upsert_line(&mut lines, STATE_HASH_KEY, &digest);
        write(&path, &format!("{}\n", lines.join("\n")))
    }

    /// `estado.yml` bate com o `state_hash` gravado; sem ele, nunca foi conferido.
    fn state_in_sync(&self) -> Result<bool> {
        Ok(self
            .stored_state_hash()?
            .is_some_and(|stored| stored == self.current_state_hash()))
    }

    /// `estado.yml` mudou desde o último `state_hash` gravado.
    fn state_edited(&self) -> Result<bool> {
        Ok(self
            .stored_state_hash()?
            .is_some_and(|stored| stored != self.current_state_hash()))
    }

    fn stored_state_hash(&self) -> Result<Option<String>> {
        Ok(self
            .get(STATE_HASH_KEY)
            .ok()
            .filter(|value| !matches!(value.as_str(), "" | "null" | "-")))
    }

    fn current_state_hash(&self) -> String {
        let text = read(&self.part(&layout().state)).unwrap_or_default();
        state_digest(&state_lines(&text))
    }

    /// Hash dos arquivos de execução juntos, na ordem; é o hash de aprovação e de edição manual.
    fn execution_hash(&self) -> Result<String> {
        let mut bytes = Vec::new();
        for name in layout().execution_files() {
            bytes.extend(self.part_bytes(name)?);
        }
        Ok(sha256_hex(&bytes))
    }

    fn part_hash(&self, name: &str) -> Result<String> {
        Ok(sha256_hex(&self.part_bytes(name)?))
    }

    fn part_bytes(&self, name: &str) -> Result<Vec<u8>> {
        let path = self.part(name);
        fs::read(&path).with_context(|| format!("não foi possível ler {}", path.display()))
    }

    /// Arquivos de execução cujo hash gravado no estado não bate com o conteúdo, e o `estado.yml`
    /// se ele mudou. Arquivo sem hash gravado nunca foi conferido e fica de fora.
    fn edited_files(&self) -> Result<Vec<String>> {
        let mut edited = Vec::new();
        for (key, name) in layout().hashed_files() {
            let stored = self.get(key).unwrap_or_default();
            if !matches!(stored.as_str(), "" | "null" | "-") && stored != self.part_hash(name)? {
                edited.push(name.to_string());
            }
        }
        if self.state_edited()? {
            edited.push(layout().state.clone());
        }
        Ok(edited)
    }

    /// Nome do arquivo de uma parte (`execucao`, `verificacao`, `criterios`, `executivo`, `tecnico`).
    fn part_file(&self, part: &str) -> Option<&'static str> {
        let layout = layout();
        match part {
            "execucao" => Some(&layout.execution),
            "verificacao" => Some(&layout.verification),
            "criterios" => Some(&layout.criteria),
            "executivo" => Some(&layout.executive),
            "tecnico" => Some(&layout.technical),
            _ => None,
        }
        .map(String::as_str)
    }

    /// Texto da tarefa, com as seções que os comandos leem.
    /// Regrava pelo template o registro vazio, ausente ou sem alguma das seções do template, desde
    /// que ele não tenha nenhuma linha de dados; devolve se gravou. Um registro com histórico nunca é
    /// sobrescrito.
    pub(crate) fn restore_record(&self, harness: &Harness) -> Result<bool> {
        if !self.folder() {
            return Ok(false);
        }
        let template = &record_template(harness)?;
        let path = self.part(&layout().record);
        let current = fs::read_to_string(&path).unwrap_or_default();
        let template_lines: HashSet<&str> = template.lines().map(str::trim).collect();
        let has_all_sections = template
            .lines()
            .filter(|line| line.starts_with("## "))
            .all(|heading| current.lines().any(|line| line.trim() == heading.trim()));
        let has_data_row = current.lines().map(str::trim).any(|line| {
            line.starts_with('|') && !is_table_separator(line) && !template_lines.contains(line)
        });
        if has_all_sections || has_data_row {
            return Ok(false);
        }
        fs::write(&path, template)
            .with_context(|| format!("não foi possível gravar {}", path.display()))?;
        Ok(true)
    }

    pub(crate) fn text(&self) -> Result<String> {
        if !self.folder() {
            return read(self.file);
        }
        self.check()?;
        let layout = layout();
        let part = |name: &str| -> Result<String> {
            Ok(trim_newlines(&read(&self.part(name))?).to_string())
        };
        let optional =
            |name: &str| trim_newlines(&read(&self.part(name)).unwrap_or_default()).to_string();
        let state = part(&layout.state)?;
        let title = self.get("title").unwrap_or_default();
        Ok(format!(
            "---\n{state}\n---\n\n# {}: {title}\n\n## {}\n\n{}\n\n{}\n\n{}\n\n## {}\n\n### {}\n\n{}\n\n### {}\n\n{}\n\n{}\n",
            task_id_of(self.file),
            layout.execution_section,
            part(&layout.execution)?,
            part(&layout.verification)?,
            part(&layout.criteria)?,
            layout.description_section,
            layout.executive_heading,
            optional(&layout.executive),
            layout.technical_heading,
            optional(&layout.technical),
            part(&layout.record)?,
        ))
    }

    /// Regrava o texto da tarefa (registro, histórico ou nomes de evidência). Na pasta, cada
    /// trecho volta ao seu arquivo, e só os arquivos que mudaram são gravados.
    pub(crate) fn write_text(&self, content: &str) -> Result<()> {
        if !self.folder() {
            return write(self.file, content);
        }
        let layout = layout();
        for (name, text) in split_task_text(content) {
            // Os comandos nunca escrevem o executivo nem o técnico: regravá-los só poderia estragá-los.
            if name == layout.executive || name == layout.technical {
                continue;
            }
            let path = self.part(&name);
            let current = read(&path).unwrap_or_default();
            let text = text.trim_matches('\n');
            if current.trim_matches('\n') != text {
                write(&path, &format!("{text}\n"))?;
            }
        }
        Ok(())
    }
}

fn state_lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_string).collect()
}

/// Troca o valor da chave, ou a acrescenta no fim se ainda não existir.
fn upsert_line(lines: &mut Vec<String>, key: &str, value: &str) {
    let prefix = format!("{key}:");
    let line = format!("{key}: {value}");
    match lines.iter_mut().find(|line| line.starts_with(&prefix)) {
        Some(found) => *found = line,
        None => lines.push(line),
    }
}

/// Hash do estado sem a linha do próprio hash.
fn state_digest(lines: &[String]) -> String {
    let prefix = format!("{STATE_HASH_KEY}:");
    let body: String = lines
        .iter()
        .filter(|line| !line.starts_with(&prefix))
        .map(|line| format!("{line}\n"))
        .collect();
    sha256_hex(body.as_bytes())
}

/// Valor de uma linha `chave: valor` do estado, sem aspas, como no front-matter.
fn state_value(rest: &str) -> String {
    let value = rest.trim();
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        return value[1..value.len() - 1]
            .replace("\\\"", "\"")
            .replace("\\\\", "\\");
    }
    value.trim_matches('\'').to_string()
}

/// Divide o texto montado por `TaskDoc::text` de volta nos arquivos da pasta, pelos títulos.
pub(crate) fn split_task_text(content: &str) -> Vec<(String, String)> {
    let layout = layout();
    let file_of = |heading: &str| -> Option<&str> {
        match heading {
            "Ler" | "Mudar" | "Passos" => Some(&layout.execution),
            "Baseline" | "Verificação" | "Evidências" => Some(&layout.verification),
            "Concluída quando" => Some(&layout.criteria),
            _ if heading == layout.executive_heading => Some(&layout.executive),
            _ if heading == layout.technical_heading => Some(&layout.technical),
            _ => None,
        }
    };
    let mut parts: Vec<(String, String)> = Vec::new();
    let mut current: Option<String> = None;
    let mut in_code = false;
    let mut in_front_matter = false;
    for (index, line) in content.lines().enumerate() {
        if index == 0 && line == "---" {
            in_front_matter = true;
            continue;
        }
        if in_front_matter {
            in_front_matter = line != "---";
            continue;
        }
        if is_fence(line) {
            in_code = !in_code;
        }
        let in_document = current
            .as_deref()
            .is_some_and(|name| name == layout.executive || name == layout.technical);
        // O executivo e o técnico são texto livre: só o título do registro, o do card (arquivo
        // único) ou, no executivo, o do técnico encerram o documento; os demais títulos ficam nele.
        let subsection = line.strip_prefix("### ").map(str::trim);
        let ends_document = line
            .strip_prefix("## ")
            .is_some_and(|heading| heading.trim() == layout.record_section)
            || subsection == Some(layout.card_heading.as_str())
            || (current.as_deref() == Some(layout.executive.as_str())
                && subsection == Some(layout.technical_heading.as_str()));
        if !in_code && !(in_document && !ends_document) {
            if let Some(heading) = line.strip_prefix("### ") {
                current = file_of(heading.trim()).map(str::to_string);
                // Executivo e técnico guardam só o texto, sem o título.
                if current
                    .as_deref()
                    .is_some_and(|name| name == layout.executive || name == layout.technical)
                {
                    parts.push((current.clone().unwrap_or_default(), String::new()));
                    continue;
                }
            } else if let Some(heading) = line.strip_prefix("## ") {
                // Depois da execução e da descrição, tudo é registro e histórico.
                let heading = heading.trim();
                current = (heading != layout.execution_section
                    && heading != layout.description_section)
                    .then(|| layout.record.clone());
            } else if line.starts_with("# ") {
                current = None;
            }
        }
        let Some(name) = &current else { continue };
        match parts.iter_mut().rev().find(|(part, _)| part == name) {
            Some((_, text)) => {
                text.push_str(line);
                text.push('\n');
            }
            None => parts.push((name.clone(), format!("{line}\n"))),
        }
    }
    parts
}

/// Texto antes da seção `## <title>`; o texto inteiro se ela não existir.
pub(crate) fn before_section(content: &str, title: &str) -> String {
    let heading = format!("\n## {title}\n");
    content.find(&heading).map_or_else(
        || content.to_string(),
        |index| content[..index + 1].to_string(),
    )
}

/// Tarefas de uma spec afetadas por uma reaprovação, por tratamento.
#[derive(Default)]
pub(crate) struct ChangedTasks {
    pub(crate) redo: Vec<String>,
    pub(crate) adjusted: Vec<String>,
    pub(crate) done: Vec<String>,
    pub(crate) done_only: Vec<String>,
    pub(crate) uncovered: Vec<String>,
}

/// Trata as tarefas que cobrem os IDs mudados: `pending` e `approved` voltam a detalhar, as em
/// execução ganham um ajuste e as `done` só são listadas.
pub(crate) fn apply_changed_ids(
    harness: &Harness,
    spec: &str,
    changed: &[String],
) -> Result<ChangedTasks> {
    let tasks = Tasks::new(harness.clone())?;
    let dir = tasks.tasks_root.join(spec);
    let mut result = ChangedTasks::default();
    if !dir.is_dir() {
        result.uncovered = changed.to_vec();
        return Ok(result);
    }
    let prefix = format!("{}-", tasks.cfg("id.prefix")?);
    let mut covered_by_done: Vec<&String> = Vec::new();
    let mut covered_by_other: Vec<&String> = Vec::new();
    for file in task_entries(&dir)? {
        let id = task_id_of(&file);
        if !id.starts_with(&prefix) {
            continue;
        }
        let covered: Vec<String> =
            inline_list(&TaskDoc::at(&file).get("covers").unwrap_or_default())
                .into_iter()
                .filter(|covered_id| changed.contains(covered_id))
                .collect();
        if covered.is_empty() {
            continue;
        }
        let status = status_of(&file);
        let bucket = if status == tasks.status.done {
            &mut covered_by_done
        } else {
            &mut covered_by_other
        };
        bucket.extend(changed.iter().filter(|id| covered.contains(id)));
        if status == tasks.status.done {
            result.done.push(id);
        } else if status == tasks.status.pending {
            result.redo.push(id);
        } else if status == tasks.status.approved {
            tasks.drop_approval(&file, &id)?;
            result.redo.push(id);
        } else if tasks.is_running(&status) {
            let origin = tasks.spec_cfg("adjustment_origins.agent")?;
            let summary = format!("spec {spec} ajustada: {}", covered.join(", "));
            tasks.record_adjustment(&file, &origin, &summary)?;
            tasks.restart_execution(&file, &id, &summary)?;
            result.adjusted.push(id);
        }
    }
    for id in changed {
        if covered_by_other.contains(&id) {
            continue;
        }
        if covered_by_done.contains(&id) {
            result.done_only.push(id.clone());
        } else {
            result.uncovered.push(id.clone());
        }
    }
    Ok(result)
}

/// Tarefas de uma pasta de spec, em ordem alfabética: arquivos `TASK-NN.md` ou pastas `TASK-NN/`.
/// Recusa a spec com os dois formatos.
pub(crate) fn task_entries(dir: &Path) -> Result<Vec<PathBuf>> {
    let files = markdown_files(dir)?;
    let mut folders: Vec<PathBuf> = fs::read_dir(dir)
        .with_context(|| format!("não foi possível ler {}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| is_task_folder(path))
        .collect();
    if !files.is_empty() && !folders.is_empty() {
        let spec = dir.file_name().unwrap_or_default().to_string_lossy();
        bail!("a spec {spec} tem tarefas nos dois formatos; execute: vostok task migrate {spec}");
    }
    if folders.is_empty() {
        return Ok(files);
    }
    folders.sort();
    Ok(folders)
}

/// Texto com `[x]` nos itens de número pedido da seção `heading` e o total de itens dela.
fn mark_checkboxes(text: &str, heading: &str, numbers: &[usize]) -> (String, usize) {
    let mut inside = false;
    let mut count = 0;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            if line.starts_with('#') {
                inside = line.trim_end() == heading;
                return line.to_string();
            }
            let open = line.starts_with("- [ ] ");
            if !inside || !(open || line.starts_with("- [x] ")) {
                return line.to_string();
            }
            count += 1;
            if open && numbers.contains(&count) {
                format!("- [x] {}", &line["- [ ] ".len()..])
            } else {
                line.to_string()
            }
        })
        .collect();
    let mut marked = lines.join("\n");
    if text.ends_with('\n') {
        marked.push('\n');
    }
    (marked, count)
}

/// Campo do estado com os arquivos das evidências recusadas que esperam nova geração (RF-09).
const REJECTED_FIELD: &str = "rejected_evidences";

/// Evidências recusadas pendentes; vazio nas tarefas sem o campo.
fn rejected_of(file: &Path) -> Vec<String> {
    id_list(file, REJECTED_FIELD)
}

/// Grava as recusas pendentes, acrescentando o campo nas tarefas antigas.
fn write_rejected(file: &Path, names: &[String]) -> Result<()> {
    TaskDoc::at(file).put(REJECTED_FIELD, &format!("[{}]", names.join(", ")))
}

fn status_of(file: &Path) -> String {
    TaskDoc::at(file).get("status").unwrap_or_default()
}

/// Conferência C6 da etapa `finish-task` na condução autônoma: a spec tem tarefas e nenhuma está
/// bloqueada nem com `tests_result`, `regression_result` ou `evidence_result` igual a `failed`.
pub(crate) fn finish_gate(harness: &Harness, spec: &str) -> Result<()> {
    let tasks = Tasks::new(Harness {
        root: harness.root.clone(),
    })?;
    let dir = tasks.tasks_root.join(spec);
    if !dir.is_dir() {
        bail!("a spec {spec} não tem tarefas");
    }
    let mut problems = Vec::new();
    for file in task_entries(&dir)? {
        let id = if file.is_dir() {
            file.file_name()
        } else {
            file.file_stem()
        }
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
        let doc = TaskDoc::at(&file);
        if status_of(&file) == tasks.status.blocked {
            problems.push(format!("{id} bloqueada"));
        }
        for field in ["tests_result", "regression_result", "evidence_result"] {
            if doc.get(field).unwrap_or_default() == "failed" {
                problems.push(format!("{id} com {field} failed"));
            }
        }
    }
    if !problems.is_empty() {
        bail!("{}", problems.join("; "));
    }
    Ok(())
}

/// Lista de IDs de um campo do estado (`chave: [TASK-01, TASK-02]`).
fn id_list(file: &Path, key: &str) -> Vec<String> {
    TaskDoc::at(file)
        .get(key)
        .unwrap_or_default()
        .replace(['[', ']'], "")
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .collect()
}

/// Dependências do front-matter (`depends_on: [TASK-01, TASK-02]`).
fn dependencies_of(file: &Path) -> Vec<String> {
    id_list(file, "depends_on")
}

/// Tarefas que precisam estar concluídas antes desta (`closes_after: [TASK-02]`).
fn closes_after_of(file: &Path) -> Vec<String> {
    id_list(file, "closes_after")
}

/// Dependências de que a tarefa bloqueada espera.
fn waiting_of(file: &Path) -> Vec<String> {
    id_list(file, WAITING_ON_FIELD)
}

fn write_dependencies(file: &Path, dependencies: &[String]) -> Result<()> {
    let doc = TaskDoc::at(file);
    doc.put("depends_on", &format!("[{}]", dependencies.join(", ")))?;
    if doc.folder() {
        return Ok(());
    }
    let blocked_by = if dependencies.is_empty() {
        "-".to_string()
    } else {
        dependencies.join(", ")
    };
    let content = read(file)?;
    let updated: Vec<String> = content
        .split('\n')
        .map(|line| match line.starts_with(BLOCKED_BY_PREFIX) {
            true => format!("{BLOCKED_BY_PREFIX}{blocked_by}"),
            false => line.to_string(),
        })
        .collect();
    write(file, &updated.join("\n"))
}

fn write_waiting(file: &Path, waiting: &[String], reason: &str) -> Result<()> {
    TaskDoc::at(file).put(WAITING_ON_FIELD, &format!("[{}]", waiting.join(", ")))?;
    TaskDoc::at(file).put(
        WAITING_REASON_FIELD,
        &format!("\"{}\"", yaml_escape(reason)),
    )
}

fn refusal_message(task: &str, problems: &[(&str, String, String)]) -> String {
    let mut message = format!(
        "a tarefa {task} não pode ser concluída; nada foi alterado. Resolva nesta ordem:\n"
    );
    for (index, (name, detail, next)) in problems.iter().enumerate() {
        let (first, extra) = match detail.split_once('\n') {
            Some((first, extra)) => (first, format!("{extra}\n")),
            None => (detail.as_str(), String::new()),
        };
        message.push_str(&format!(
            "{}. {name}: {first} -> {next}\n{extra}",
            index + 1
        ));
    }
    message
}

/// O que os testes aprovados testaram, comparado com a tarefa de agora.
#[derive(PartialEq)]
enum TestedCode {
    /// Sem testes aprovados ou sem as impressões gravadas.
    Unknown,
    ChecksChanged,
    CodeChanged,
    Same,
}

/// Rodada gravada em `validation/run.yml` cuja impressão bate com a atual.
struct ValidRun {
    source: String,
    at: String,
    /// O que entrou na impressão do código, para a mensagem: "Mudar" ou "árvore".
    compared: &'static str,
}

/// Rodada gravada com o mesmo núcleo da Verificação e os rótulos que mudaram desde ela.
struct LabelRun {
    source: String,
    at: String,
    /// `(arquivo, comando)` dos rótulos novos ou com o comando mudado.
    changed: Vec<(String, String)>,
}

/// O que a impressão da rodada da Verificação compara (`verification_reuse`).
#[derive(Clone, Copy, PartialEq)]
enum VerificationReuse {
    Mudar,
    Arvore,
    Nunca,
}

impl VerificationReuse {
    fn as_str(self) -> &'static str {
        match self {
            VerificationReuse::Mudar => "mudar",
            VerificationReuse::Arvore => "arvore",
            VerificationReuse::Nunca => "nunca",
        }
    }
}

/// Hash gravado num campo do estado; ausente ou `null` quando o campo falta.
fn recorded_hash(doc: &TaskDoc, key: &str) -> Option<String> {
    doc.get(key)
        .ok()
        .filter(|value| !value.is_empty() && value != "null")
}

/// A saída da evidência é igual à gravada no baseline, sem os trechos de `regression_ignore`.
fn same_as_baseline(
    baseline_dir: Option<&PathBuf>,
    name: &str,
    output: &[u8],
    ignore: &[String],
) -> bool {
    let Some(recorded) = baseline_dir.and_then(|base| fs::read(base.join(name)).ok()) else {
        return false;
    };
    let before = recorded
        .splitn(3, |byte| *byte == b'\n')
        .nth(2)
        .unwrap_or_default();
    recorded_exit_code(&recorded) == Some(0)
        && !before.starts_with(NOT_EXECUTED.as_bytes())
        && recorded_exit_code(&recorded) != Some(TIMEOUT_EXIT)
        && without_ignored(before, ignore) == without_ignored(output, ignore)
}

/// Tipo da evidência no índice: `log` para a automática; `video` ou `print` para o print.
fn index_kind(kind: &str, name: &str, print: &str) -> &'static str {
    if kind != print {
        return "log";
    }
    let lower = name.to_lowercase();
    if [".webm", ".mp4", ".mov"]
        .iter()
        .any(|extension| lower.ends_with(extension))
    {
        "video"
    } else {
        "print"
    }
}

/// A `Falha` da evidência aparece na saída.
fn falha_found(entry: &EvidenceEntry, output: &[u8]) -> bool {
    let text = String::from_utf8_lossy(output);
    let falha = entry.fields.get("Falha").map_or("", String::as_str);
    snippets_of(falha)
        .iter()
        .filter(|snippet| unsearchable(snippet).is_empty())
        .any(|snippet| !find_lines(&text, snippet).is_empty())
}

/// Spec da tarefa: a pasta pai da pasta `TASK-NN/` ou do arquivo `TASK-NN.md`.
fn spec_of(file: &Path) -> String {
    file.parent()
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Linha do histórico de uma evidência copiada do índice.
fn reuse_detail(name: &str, entry: &Entry) -> String {
    format!(
        "{name} de {} {} {} (chave {})",
        entry.spec,
        entry.task,
        entry.evidence_id,
        &entry.key[..entry.key.len().min(8)]
    )
}

/// Entradas de uma evidência: os caminhos do `Depende:`, a impressão e os carimbos tirados logo
/// depois dela, para acusar a entrada que muda durante a rodada.
struct ReuseInput {
    depends: Vec<String>,
    fingerprint: String,
    stamps: Vec<InputStamp>,
}

/// Avisa e devolve `true` quando uma entrada da evidência mudou desde o carimbo; a evidência segue
/// gravada, mas fica fora do índice.
fn input_changed(root: &Path, name: &str, input: &ReuseInput) -> bool {
    match evidence_reuse::changed_input(root, &input.stamps) {
        Some(path) => {
            eprintln!(
                "Aviso: a entrada {path} da evidência {name} mudou durante a rodada; a evidência foi gravada, mas fica fora do índice de reaproveitamento."
            );
            true
        }
        None => false,
    }
}

/// Evidência que passou e vai para o índice de reaproveitamento.
struct ReuseCandidate {
    name: String,
    kind: String,
    command: String,
    key: String,
    depends: Vec<String>,
    inputs: String,
    exit_code: i32,
    content: Vec<u8>,
    evidence_id: String,
}

/// Pasta de trabalho do harness (a pai de `tasks_root`), relativa à raiz do projeto.
pub(super) fn work_dir_of(tasks_root: &Path, root: &Path) -> Option<String> {
    let work = fs::canonicalize(tasks_root.parent()?).ok()?;
    let root = fs::canonicalize(root).ok()?;
    let relative = work.strip_prefix(root).ok()?;
    Some(relative.to_string_lossy().replace('\\', "/"))
}

/// Reaproveitamento das evidências pela chave: desligado, só gravando no índice ou completo.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ReuseMode {
    Off,
    RecordOnly,
    Full,
}

impl ReuseMode {
    fn reads(self) -> bool {
        self == ReuseMode::Full
    }

    fn writes(self) -> bool {
        self != ReuseMode::Off
    }
}

/// Pastas pesadas que não entram quando a impressão percorre o disco em vez de listar pelo git.
const HEAVY_DIRS: [&str; 3] = [".git", "node_modules", "target"];
/// Prefixo da impressão das entradas; uma impressão sem ele (formato antigo) nunca é reaproveitada.
const FINGERPRINT_VERSION: &str = "v2:";
/// Tamanho do bloco lido de cada arquivo, para a memória não crescer com o tamanho dele.
const READ_BLOCK: usize = 64 * 1024;

/// Impressão das entradas e os caminhos, relativos à raiz, dos itens resumidos que existiam.
pub struct InputsPrint {
    pub fingerprint: String,
    pub files: Vec<String>,
}

/// Como um item entrou na impressão: listado de uma pasta (o link não é seguido) ou citado
/// diretamente (o link é seguido uma vez).
enum ItemRead {
    Listed,
    Cited,
}

/// Saída de um comando `git` sem erro, separada por `\0`, sem os itens vazios.
fn git_listing(dir: &Path, args: &[&str]) -> Option<Vec<String>> {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    output.status.success().then(|| {
        String::from_utf8_lossy(&output.stdout)
            .split('\0')
            .filter(|item| !item.is_empty())
            .map(str::to_string)
            .collect()
    })
}

fn inside_git(root: &Path) -> bool {
    git_text(root, &["rev-parse", "--is-inside-work-tree"]).as_deref() == Some("true")
}

fn git_ignored(root: &Path, path: &str) -> bool {
    Command::new("git")
        .args(["check-ignore", "-q", "--no-index", "--", path])
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Percorre `dir` no disco sem seguir links; as pastas de `HEAVY_DIRS` ficam de fora e vão para
/// `skipped`, com o caminho relativo à raiz.
fn walk_files(
    root: &Path,
    dir: &str,
    items: &mut BTreeMap<String, ItemRead>,
    skipped: &mut Vec<String>,
) -> Result<()> {
    let full = root.join(dir);
    let prefix = match dir {
        "" | "." => String::new(),
        _ => format!("{}/", dir.trim_end_matches('/')),
    };
    for entry in fs::read_dir(&full)
        .with_context(|| format!("não foi possível ler {}", full.display()))?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let relative = format!("{prefix}{name}");
        let Ok(metadata) = fs::symlink_metadata(root.join(&relative)) else {
            continue;
        };
        if metadata.is_dir() {
            if HEAVY_DIRS.contains(&name.as_str()) {
                skipped.push(relative);
            } else {
                walk_files(root, &relative, items, skipped)?;
            }
        } else {
            items.insert(relative, ItemRead::Listed);
        }
    }
    Ok(())
}

/// Junta os caminhos listados pelo git; um submódulo ou repositório aninhado entra com os arquivos
/// listados pelo git dele, e o submódulo não inicializado fica de fora.
fn add_git_entries(
    root: &Path,
    prefix: &str,
    entries: Vec<String>,
    items: &mut BTreeMap<String, ItemRead>,
) {
    for entry in entries {
        let path = format!("{prefix}{}", entry.trim_end_matches('/'));
        let full = root.join(&path);
        if !fs::symlink_metadata(&full).is_ok_and(|metadata| metadata.is_dir()) {
            items.insert(path, ItemRead::Listed);
            continue;
        }
        if !full.join(".git").exists() {
            continue;
        }
        let nested = git_listing(
            &full,
            &[
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ],
        )
        .unwrap_or_default();
        add_git_entries(root, &format!("{path}/"), nested, items);
    }
}

fn feed_path(hasher: &mut blake3::Hasher, kind: &[u8], path: &str) {
    hasher.update(kind);
    hasher.update(path.as_bytes());
    hasher.update(b"\0");
}

fn feed_missing(hasher: &mut blake3::Hasher, path: &str) {
    feed_path(hasher, b"a", path);
}

#[cfg(unix)]
fn link_text_bytes(target: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    target.as_os_str().as_bytes().to_vec()
}

#[cfg(not(unix))]
fn link_text_bytes(target: &Path) -> Vec<u8> {
    target.to_string_lossy().into_owned().into_bytes()
}

/// Resume um item pelo tipo, caminho, tamanho e conteúdo; o link conta pelo texto do destino.
fn feed_item(
    hasher: &mut blake3::Hasher,
    root: &Path,
    path: &str,
    read: &ItemRead,
    files: &mut Vec<String>,
) {
    let full = root.join(path);
    let Ok(metadata) = fs::symlink_metadata(&full) else {
        feed_missing(hasher, path);
        return;
    };
    if metadata.file_type().is_symlink() {
        let text = fs::read_link(&full)
            .map(|target| link_text_bytes(&target))
            .unwrap_or_default();
        feed_path(hasher, b"l", path);
        hasher.update(&(text.len() as u64).to_le_bytes());
        hasher.update(&text);
        if matches!(read, ItemRead::Cited)
            && fs::metadata(&full).is_ok_and(|target| target.is_file())
        {
            feed_file(hasher, &full, path);
        }
    } else if metadata.is_file() {
        feed_file(hasher, &full, path);
    }
    files.push(path.to_string());
}

/// Resume o arquivo lido em blocos; se a leitura falhar ou vier curta, completa com zeros até o
/// tamanho e marca o caminho como ausente, para a impressão não coincidir com a do arquivo íntegro.
fn feed_file(hasher: &mut blake3::Hasher, full: &Path, path: &str) {
    let size = fs::metadata(full)
        .map(|metadata| metadata.len())
        .unwrap_or(0);
    feed_path(hasher, b"f", path);
    hasher.update(&size.to_le_bytes());
    let mut read_total: u64 = 0;
    let mut failed = false;
    match File::open(full) {
        Ok(file) => {
            let mut reader = file.take(size);
            let mut buffer = vec![0u8; READ_BLOCK];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(count) => {
                        hasher.update(&buffer[..count]);
                        read_total += count as u64;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => {
                        failed = true;
                        break;
                    }
                }
            }
        }
        Err(_) => failed = true,
    }
    if failed || read_total < size {
        let zeros = [0u8; READ_BLOCK];
        let mut missing = size - read_total;
        while missing > 0 {
            let count = missing.min(READ_BLOCK as u64) as usize;
            hasher.update(&zeros[..count]);
            missing -= count as u64;
        }
        feed_missing(hasher, path);
    }
}

fn print_items(root: &Path, items: &BTreeMap<String, ItemRead>) -> InputsPrint {
    let mut hasher = blake3::Hasher::new();
    let mut files = Vec::new();
    for (path, read) in items {
        feed_item(&mut hasher, root, path, read, &mut files);
    }
    InputsPrint {
        fingerprint: format!("{FINGERPRINT_VERSION}{}", hasher.finalize().to_hex()),
        files,
    }
}

fn reset_results(file: &Path) -> Result<()> {
    TaskDoc::at(file).set("attempts", "0")?;
    for key in ["tests_result", "regression_result", "evidence_result"] {
        TaskDoc::at(file).set(key, "null")?;
    }
    Ok(())
}

/// Arquivos `.md` visíveis de uma pasta, em ordem alfabética.
fn markdown_files(dir: &Path) -> Result<Vec<PathBuf>> {
    files_with_extension(dir, "md")
}

fn files_with_extension(dir: &Path, extension: &str) -> Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .with_context(|| format!("não foi possível ler {}", dir.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path.extension().is_some_and(|ext| ext == extension)
                && !path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with('.'))
        })
        .collect();
    files.sort();
    Ok(files)
}

/// Caminhos criados pelas tarefas de que `id` depende, direta ou indiretamente.
fn upstream_paths(
    dir: &Path,
    id: &str,
    created_paths: impl Fn(&Path) -> Result<Vec<String>>,
) -> Result<HashSet<String>> {
    let mut dependencies: HashMap<String, Vec<String>> = HashMap::new();
    let mut created: HashMap<String, Vec<String>> = HashMap::new();
    for file in task_entries(dir)? {
        let task = task_id_of(&file);
        dependencies.insert(task.clone(), dependencies_of(&file));
        created.insert(task, created_paths(&file)?);
    }
    let mut paths = HashSet::new();
    let mut seen = HashSet::new();
    let mut pending = dependencies.get(id).cloned().unwrap_or_default();
    while let Some(task) = pending.pop() {
        if !seen.insert(task.clone()) {
            continue;
        }
        paths.extend(created.get(&task).into_iter().flatten().cloned());
        pending.extend(dependencies.get(&task).into_iter().flatten().cloned());
    }
    Ok(paths)
}

/// Linhas do conteúdo depois do front-matter, sem `\r`. Sem front-matter, todas as linhas.
fn body_lines(content: &str) -> Vec<&str> {
    let mut inside = false;
    let mut lines = Vec::new();
    for (index, line) in content.lines().enumerate() {
        let line = line.trim_end_matches('\r');
        if index == 0 && line == "---" {
            inside = true;
        } else if inside && line == "---" {
            inside = false;
        } else if !inside {
            lines.push(line);
        }
    }
    lines
}

fn is_fence(line: &str) -> bool {
    line.trim_start_matches([' ', '\t']).starts_with("```")
}

/// Acrescenta `row` depois da última linha de tabela da seção `heading`; com `after_heading`, uma seção
/// sem tabela recebe a linha logo depois do título. Devolve `None` se não houver onde inserir.
fn insert_table_row(
    content: &str,
    heading: &str,
    row: &str,
    after_heading: bool,
) -> Option<String> {
    let raw_lines = raw_lines(content);
    let mut in_code = false;
    let mut inside = false;
    let mut anchor = None;
    for (index, raw) in raw_lines.iter().enumerate() {
        let line = raw.trim_end_matches('\r');
        if is_fence(line) {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        if line == heading {
            inside = true;
            if after_heading {
                anchor = Some(index);
            }
            continue;
        }
        if inside && line.starts_with("## ") {
            inside = false;
        }
        if inside && line.starts_with('|') {
            anchor = Some(index);
        }
    }
    let anchor = anchor?;
    let mut out = String::new();
    for (index, raw) in raw_lines.iter().enumerate() {
        out.push_str(raw);
        out.push('\n');
        if index == anchor {
            out.push_str(row);
            out.push('\n');
        }
    }
    Some(out)
}

/// Linhas como o awk as lê: separadas por `\n`, mantendo o `\r`.
fn raw_lines(content: &str) -> Vec<&str> {
    let content = content.strip_suffix('\n').unwrap_or(content);
    if content.is_empty() {
        Vec::new()
    } else {
        content.split('\n').collect()
    }
}

/// Como `frontmatter_set`, mas acrescenta a chave no fim do front-matter se ela não existir.
fn frontmatter_put(file: &Path, key: &str, value: &str) -> Result<()> {
    let content = read(file)?;
    let prefix = format!("{key}:");
    let lines = frontmatter_lines(&content)
        .ok_or_else(|| anyhow!("Front-matter não encontrado em {}", file.display()))?;
    if lines.iter().any(|line| line.starts_with(&prefix)) {
        return frontmatter_set(file, key, value);
    }
    let mut out = String::new();
    let mut inside = false;
    for (index, raw) in raw_lines(&content).into_iter().enumerate() {
        let line = raw.trim_end_matches('\r');
        if index == 0 && line == "---" {
            inside = true;
        } else if inside && line == "---" {
            out.push_str(&format!("{key}: {value}\n"));
            inside = false;
        }
        out.push_str(raw);
        out.push('\n');
    }
    write(file, &out)
}

/// Seções (`## `) com linhas alteradas desde o último commit, separadas por vírgula. Vazio se o arquivo
/// não estiver versionado no git ou não tiver alterações.
fn changed_sections(file: &Path, skip_heading: &str) -> Result<String> {
    let dir = file.parent().unwrap_or(Path::new("."));
    let base = file.file_name().unwrap_or_default();
    let tracked = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["ls-files", "--error-unmatch", "--"])
        .arg(base)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !tracked {
        return Ok(String::new());
    }
    let diff = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["diff", "-U0", "HEAD", "--"])
        .arg(base)
        .stderr(Stdio::null())
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default();
    let changed: HashSet<usize> = diff.lines().filter_map(hunk_start).collect();
    if changed.is_empty() {
        return Ok(String::new());
    }

    let mut sections: Vec<&str> = Vec::new();
    let mut in_front_matter = false;
    let mut in_code = false;
    let mut heading = "";
    let content = TaskDoc::at(file).text()?;
    for (index, line) in content.lines().enumerate() {
        let line = line.trim_end_matches('\r');
        if index == 0 && line == "---" {
            in_front_matter = true;
            continue;
        }
        if in_front_matter {
            in_front_matter = line != "---";
            continue;
        }
        if is_fence(line) {
            in_code = !in_code;
        }
        if !in_code {
            if let Some(title) = line.strip_prefix("## ") {
                heading = title;
            }
        }
        let counts = changed.contains(&(index + 1))
            && !heading.is_empty()
            && heading != skip_heading
            && !sections.contains(&heading);
        if counts {
            sections.push(heading);
        }
    }
    Ok(sections.join(", "))
}

/// Linha inicial do lado novo de um cabeçalho de hunk (`@@ -a,b +N,M @@`).
fn hunk_start(line: &str) -> Option<usize> {
    let rest = line.strip_prefix("@@ -")?;
    let (old, rest) = rest.split_once(' ')?;
    if old.is_empty() || !old.chars().all(|c| c.is_ascii_digit() || c == ',') {
        return None;
    }
    let digits: String = rest
        .strip_prefix('+')?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

// --- Formatos dos itens ---

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

fn number_or_zero(text: &str) -> u64 {
    if is_number(text) {
        text.parse().unwrap_or(0)
    } else {
        0
    }
}

fn is_spec_id(id: &str) -> bool {
    id.split_once('-').is_some_and(|(prefix, number)| {
        !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_uppercase()) && is_number(number)
    })
}

fn has_text(text: &str) -> bool {
    text.chars().any(|c| !c.is_whitespace())
}

fn trim_newlines(text: &str) -> &str {
    text.trim_end_matches('\n')
}

/// Remove os espaços das pontas de cada linha, como `sed` nos scripts, e as quebras de linha do fim.
fn trim_lines(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').map(str::trim).collect();
    trim_newlines(&lines.join("\n")).to_string()
}

fn clean_summary(summary: &str) -> Result<String> {
    let summary = trim_lines(summary);
    if summary.is_empty() {
        bail!("o resumo do ajuste está vazio");
    }
    if summary.contains('\n') {
        bail!("o resumo não pode ter quebra de linha; separe os itens com '; '");
    }
    Ok(summary)
}

/// Campos que o `vostok task set` muda sem nova aprovação (SPEC-080); `None` deixa o campo como está.
#[derive(Default)]
struct TrivialFields {
    title: Option<String>,
    description: Option<String>,
    labels: Option<Vec<String>>,
    model: Option<String>,
    kind: Option<String>,
}

impl TrivialFields {
    fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.description.is_none()
            && self.labels.is_none()
            && self.model.is_none()
            && self.kind.is_none()
    }
}

/// Um campo mudado: o rótulo da saída, a chave do estado, os valores mostrados e o valor gravado.
struct FieldChange {
    label: &'static str,
    key: &'static str,
    before: String,
    after: String,
    stored: String,
}

impl FieldChange {
    fn describe(&self) -> String {
        format!(
            "{}: {} → {}",
            self.label,
            shown_value(&self.before),
            shown_value(&self.after)
        )
    }
}

fn shown_value(value: &str) -> &str {
    if matches!(value, "" | "null") {
        "-"
    } else {
        value
    }
}

/// Itens de uma lista `a, b` ou `[a, b]`, aparados e sem os vazios (CB-11).
fn label_list(text: &str) -> Vec<String> {
    let text = text.trim();
    let text = text.strip_prefix('[').unwrap_or(text);
    let text = text.strip_suffix(']').unwrap_or(text);
    text.split(',')
        .map(state_value)
        .filter(|item| !item.is_empty())
        .collect()
}

fn field_problems(task: &str, fields: &TrivialFields, types: &[String]) -> Vec<String> {
    let mut problems = Vec::new();
    let texts = [
        (&fields.title, "o título", "vazio"),
        (&fields.description, "a descrição", "vazia"),
        (&fields.model, "o modelo", "vazio"),
    ];
    for (value, name, empty) in texts {
        if value
            .as_deref()
            .is_some_and(|value| value.trim().is_empty() || value.contains(['\n', '\r']))
        {
            problems.push(format!(
                "{name} de {task} não pode ser {empty} nem ter quebra de linha"
            ));
        }
    }
    if let Some(kind) = fields.kind.as_ref().filter(|kind| !types.contains(kind)) {
        problems.push(format!(
            "o tipo '{kind}' de {task} não é aceito; use: {}",
            types.join(", ")
        ));
    }
    problems
}

/// Compara os campos pedidos com o estado e devolve só os que mudam, na ordem da saída (RN-04).
fn field_changes(doc: &TaskDoc, fields: &TrivialFields) -> Vec<FieldChange> {
    [
        text_change(doc, &fields.title, "título", "title", true),
        text_change(doc, &fields.description, "descrição", "description", true),
        labels_change(doc, &fields.labels),
        text_change(doc, &fields.model, "modelo", "model", false),
        text_change(doc, &fields.kind, "tipo", "type", false),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn text_change(
    doc: &TaskDoc,
    value: &Option<String>,
    label: &'static str,
    key: &'static str,
    quoted: bool,
) -> Option<FieldChange> {
    let after = value.as_deref()?.trim();
    let before = doc.get(key).unwrap_or_default();
    (before != after).then(|| FieldChange {
        label,
        key,
        before,
        after: after.to_string(),
        stored: if quoted {
            format!("\"{}\"", yaml_escape(after))
        } else {
            after.to_string()
        },
    })
}

fn labels_change(doc: &TaskDoc, labels: &Option<Vec<String>>) -> Option<FieldChange> {
    let labels = labels.as_ref()?;
    let before = label_list(&doc.get("labels").unwrap_or_default());
    (&before != labels).then(|| FieldChange {
        label: "rótulos",
        key: "labels",
        before: before.join(", "),
        after: labels.join(", "),
        stored: format!("[{}]", labels.join(", ")),
    })
}

/// Lê o arquivo do lote: `TASK-NN:` sem recuo abre a tarefa e as linhas recuadas `chave: valor` dão
/// os campos; linhas vazias e comentários `#` são ignorados.
fn read_set_batch(path: &Path) -> Result<Vec<(String, TrivialFields)>> {
    let shown = path.display();
    let content = fs::read_to_string(path)
        .map_err(|error| anyhow!("não foi possível ler o arquivo do lote {shown}: {error}"))?;
    let mut batch: Vec<(String, TrivialFields)> = Vec::new();
    for (index, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let number = index + 1;
        let outside = || {
            anyhow!(
                "{shown}, linha {number}: fora do formato do lote; use 'TASK-NN:' e, recuadas, as chaves {}",
                SET_BATCH_KEYS.join(", ")
            )
        };
        if !line.starts_with([' ', '\t']) {
            let task = trimmed
                .strip_suffix(':')
                .filter(|task| !task.is_empty() && !task.contains([' ', ':']))
                .ok_or_else(outside)?;
            batch.push((task.to_string(), TrivialFields::default()));
            continue;
        }
        let (key, value) = trimmed.split_once(':').ok_or_else(outside)?;
        let fields = &mut batch.last_mut().ok_or_else(outside)?.1;
        match key.trim() {
            "titulo" => fields.title = Some(state_value(value)),
            "descricao" => fields.description = Some(state_value(value)),
            "rotulos" => fields.labels = Some(label_list(value)),
            "modelo" => fields.model = Some(state_value(value)),
            "tipo" => fields.kind = Some(state_value(value)),
            other => bail!(
                "{shown}, linha {number}: chave '{other}' desconhecida; use: {}",
                SET_BATCH_KEYS.join(", ")
            ),
        }
    }
    if batch.is_empty() {
        bail!("{shown}: nenhuma tarefa no lote");
    }
    if let Some((task, _)) = batch.iter().find(|(_, fields)| fields.is_empty()) {
        bail!("{shown}: a tarefa {task} não tem campo para mudar");
    }
    Ok(batch)
}

fn escape_pipes(text: &str) -> String {
    text.replace('|', "\\|")
}

fn is_numbered_row(line: &str) -> bool {
    line.strip_prefix("| ")
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

/// Trecho entre crases no começo do texto (sem crases dentro) e o resto depois da crase de fechamento.
fn quoted_name(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix('`')?;
    let end = rest.find('`')?;
    (end > 0).then(|| (&rest[..end], &rest[end + 1..]))
}

/// Item de "Mudar" no formato "- `caminho` (ação): motivo", como (ação, caminho).
fn change_items(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(crate::changes::change_item)
        .collect()
}

fn is_baseline_item(line: &str) -> bool {
    expected_change(line).is_some()
        || line
            .strip_prefix("- ")
            .and_then(quoted_name)
            .is_some_and(|(_, rest)| rest.is_empty())
}

/// Item de "Baseline" com mudança esperada (`` - `comando` (muda): motivo ``): o comando e o
/// motivo, vazio quando falta.
pub(super) fn expected_change(line: &str) -> Option<(&str, &str)> {
    let (command, rest) = line
        .strip_prefix("- `")?
        .split_once(&format!("` {EXPECTED_CHANGE_MARK}"))?;
    if command.is_empty() {
        return None;
    }
    let reason = match rest.strip_prefix(':') {
        Some(reason) => reason.trim(),
        None if rest.trim().is_empty() => "",
        None => return None,
    };
    Some((command, reason))
}

/// Um erro por caminho `criar` citado no comando de "Baseline" e por pasta nova citada: o baseline
/// mede o que a tarefa não pode quebrar, não a entrega.
pub(super) fn delivery_errors(
    sub: &str,
    command: &str,
    created: &[String],
    folders: &[String],
) -> Vec<String> {
    let cited: Vec<&String> = created
        .iter()
        .filter(|path| cites_path(command, path))
        .collect();
    let mut errors: Vec<String> = cited
        .iter()
        .map(|path| {
            format!("'{sub}' com comando que cita '{path}', que a tarefa cria; o baseline mede o que a tarefa não pode quebrar, não a entrega: {command}")
        })
        .collect();
    errors.extend(
        folders
            .iter()
            .filter(|folder| cites_path(command, folder))
            .filter(|folder| !cited.iter().any(|path| path.starts_with(&format!("{folder}/"))))
            .map(|folder| {
                format!("'{sub}' com comando que cita '{folder}', pasta que a tarefa cria; o baseline mede o que a tarefa não pode quebrar, não a entrega: {command}")
            }),
    );
    errors
}

fn is_name_char(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '-' | '.' | '/')
}

/// O comando cita o caminho inteiro, sem estar colado a outro nome de arquivo ou pasta.
pub(super) fn cites_path(command: &str, path: &str) -> bool {
    let path = path.trim_end_matches('/');
    if path.is_empty() {
        return false;
    }
    command.match_indices(path).any(|(start, found)| {
        let before = command[..start].chars().next_back();
        let mut after = command[start + found.len()..].chars();
        let ends = match after.next() {
            None => true,
            Some('/') => after.next().is_none_or(|next| !is_name_char(next)),
            Some(next) => !is_name_char(next),
        };
        before.is_none_or(|character| !is_name_char(character)) && ends
    })
}

/// Pastas-pai dos caminhos `criar`, sem repetição e em ordem, de `a/b/c.rs`: `a` e `a/b`.
pub(super) fn parent_folders(created: &[String]) -> Vec<String> {
    let mut folders: Vec<String> = Vec::new();
    for path in created {
        let parts: Vec<&str> = path.trim_end_matches('/').split('/').collect();
        for end in 1..parts.len() {
            let folder = parts[..end].join("/");
            if !folders.contains(&folder) {
                folders.push(folder);
            }
        }
    }
    folders
}

/// Pastas-pai dos caminhos `criar` que ainda não existem sob a raiz do projeto.
pub(super) fn new_folders(root: &Path, created: &[String]) -> Vec<String> {
    parent_folders(created)
        .into_iter()
        .filter(|folder| !root.join(folder).exists())
        .collect()
}

/// Pastas-pai dos caminhos `criar` sem nenhum arquivo rastreado no `HEAD`; fora do git, nenhuma.
fn untracked_folders(root: &Path, created: &[String]) -> Vec<String> {
    let inside = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .is_ok_and(|output| output.status.success());
    if !inside {
        return Vec::new();
    }
    parent_folders(created)
        .into_iter()
        .filter(|folder| {
            Command::new("git")
                .arg("-C")
                .arg(root)
                .args(["ls-tree", "-r", "--name-only", "HEAD", "--", folder])
                .output()
                .map(|output| !output.status.success() || output.stdout.is_empty())
                .unwrap_or(false)
        })
        .collect()
}

/// Comando de um item de "Baseline" ("- `comando`"); o comando pode ter crases.
fn baseline_command(line: &str) -> Option<&str> {
    if let Some((command, _)) = expected_change(line) {
        return Some(command);
    }
    line.strip_prefix("- `")?
        .strip_suffix('`')
        .filter(|command| !command.is_empty())
}

fn evidence_kind_and_rest<'a>(line: &'a str, kind: &str) -> Option<&'a str> {
    let (_, rest) = quoted_name(line.strip_prefix("- ")?)?;
    rest.strip_prefix(" (")?
        .strip_prefix(kind)?
        .strip_prefix("): ")
}

fn is_automatic_evidence(line: &str, automatic: &str) -> bool {
    evidence_kind_and_rest(line, automatic)
        .and_then(quoted_name)
        .is_some_and(|(_, rest)| rest.is_empty())
}

fn is_manual_evidence(line: &str, manual: &str) -> bool {
    evidence_kind_and_rest(line, manual)
        .is_some_and(|rest| rest.starts_with(|c: char| !c.is_whitespace()))
}

/// Item de "Evidências" no formato "- `arquivo` (tipo): resto", como (arquivo, tipo, resto).
/// Nome de evidência válido: só o nome do arquivo, fora das pastas da execução.
fn is_valid_evidence_name(name: &str) -> bool {
    !name.contains('/') && !name.starts_with('.') && name != "baseline" && name != "validation"
}

/// Problema do nome de um item de "Evidências", pelo mesmo critério do `vostok task evidence`.
pub(crate) fn evidence_name_problem(item: &str) -> Option<String> {
    let (name, _, _) = evidence_item(item)?;
    (!is_valid_evidence_name(name)).then(|| {
        format!("nome de evidência inválido: `{name}` (o nome é só o nome do arquivo, sem caminho, sem começar por '.' e diferente de 'baseline' e 'validation'): {item}")
    })
}

/// Nome normalizado de um item com caminho: o texto depois da última `/`, se for válido
/// (caminho terminado em `/` não tem nome de arquivo).
pub(crate) fn normalized_evidence_name(item: &str) -> Option<&str> {
    let (name, _, _) = evidence_item(item)?;
    let (_, file) = name.rsplit_once('/')?;
    (!file.is_empty() && is_valid_evidence_name(file)).then_some(file)
}

/// Nomes repetidos depois de tirar o caminho, dados os pares (nome final, nome escrito com
/// caminho). Dois itens com o mesmo nome gravariam o mesmo arquivo: não há troca segura. Só conta
/// quando ao menos um deles tinha caminho.
pub(crate) fn repeated_evidence_names(finals: &[(&str, Option<&str>)]) -> Vec<String> {
    let mut errors = Vec::new();
    let mut reported = HashSet::new();
    for (name, _) in finals {
        let same: Vec<_> = finals.iter().filter(|(other, _)| other == name).collect();
        if same.len() > 1
            && same.iter().any(|(_, written)| written.is_some())
            && reported.insert(*name)
        {
            let items: Vec<String> = same
                .iter()
                .map(|(final_name, written)| format!("`{}`", written.unwrap_or(final_name)))
                .collect();
            errors.push(format!(
                "nome de evidência repetido depois de tirar o caminho: `{name}` ({})",
                items.join(", ")
            ));
        }
    }
    errors
}

/// Conteúdo com o nome de evidência com caminho trocado pelo nome do arquivo, e um aviso
/// `TASK-NN: antigo → novo` por troca. Só o nome muda; o resto do item e os subitens ficam.
pub(crate) fn renamed_evidence(
    content: &str,
    execution: &str,
    evidence: &str,
    id: &str,
) -> (String, Vec<String>) {
    let (execution, evidence) = (format!("## {execution}"), format!("### {evidence}"));
    let mut warnings = Vec::new();
    let (mut in_execution, mut in_evidence) = (false, false);
    let mut lines = Vec::new();
    for line in content.split('\n') {
        if line.starts_with("## ") {
            in_execution = line.trim_end() == execution;
            in_evidence = false;
        } else if line.starts_with('#') {
            in_evidence = in_execution && line.trim_end() == evidence;
        }
        let renamed = (in_evidence && !is_indented(line))
            .then(|| Some((evidence_item(line)?.0, normalized_evidence_name(line)?)))
            .flatten();
        match renamed {
            Some((old, new)) => {
                warnings.push(format!("{id}: {old} → {new}"));
                lines.push(line.replacen(&format!("`{old}`"), &format!("`{new}`"), 1));
            }
            None => lines.push(line.to_string()),
        }
    }
    (lines.join("\n"), warnings)
}

/// Aviso das evidências automáticas com a mesma saída do baseline; nada quando não há nenhuma.
fn print_same_as_baseline(same: &[(String, String)]) {
    if same.is_empty() {
        return;
    }
    println!(
        "Aviso: evidência(s) com a mesma saída do baseline, que não comprovam a mudança da tarefa:"
    );
    for (name, command) in same {
        println!("- {name}: `{command}`");
    }
}

/// Avisos das trocas de nome de evidência, depois do cabeçalho; nada quando não há troca.
fn print_renames(header: &str, renames: &[String]) {
    if renames.is_empty() {
        return;
    }
    println!("{header}");
    for rename in renames {
        println!("- {rename}");
    }
}

pub(crate) fn evidence_item(line: &str) -> Option<(&str, &str, &str)> {
    let (name, rest) = quoted_name(line.strip_prefix("- ")?)?;
    let rest = rest.strip_prefix(" (")?;
    let end = rest.find(')')?;
    let kind = &rest[..end];
    let rest = rest[end + 1..].strip_prefix(": ")?;
    (!kind.is_empty() && !rest.is_empty()).then_some((name, kind, rest))
}

fn is_checkbox(line: &str) -> bool {
    ["- [ ] ", "- [x] "].iter().any(|prefix| {
        line.strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with(|c: char| !c.is_whitespace()))
    })
}

/// Texto de uma citação recuada ("  > texto").
fn quoted(line: &str) -> Option<&str> {
    let rest = line.trim_start();
    (rest.len() < line.len())
        .then_some(rest)?
        .strip_prefix("> ")
}

/// Nome de uma evidência da verificação ("- `arquivo` (tipo)"), sem comando.
fn verify_evidence_name<'a>(line: &'a str, from_verify: &str) -> Option<&'a str> {
    let (name, rest) = quoted_name(line.strip_prefix("- ")?)?;
    let kind = rest.strip_prefix(" (")?.strip_suffix(')')?;
    (kind == from_verify).then_some(name)
}

/// Tipos de evidência e o rótulo da "Verificação" lidos de `config/tasks.yml`.
pub(super) struct EvidenceKinds {
    automatic: String,
    manual: String,
    label: String,
    from_verify: String,
    diff: String,
    print: String,
}

impl EvidenceKinds {
    /// Lê as chaves por `get`; a chave ausente (projeto antigo) fica com o valor padrão.
    pub(super) fn read(get: impl Fn(&str) -> Option<String>) -> Self {
        let value = |key: &str, default: &str| get(key).unwrap_or_else(|| default.to_string());
        Self {
            automatic: value("evidence_automatic", "automática"),
            manual: value("evidence_manual", "manual"),
            label: value("verify_label", DEFAULT_VERIFY_LABEL),
            from_verify: value("evidence_from_verify", DEFAULT_EVIDENCE_FROM_VERIFY),
            diff: value("evidence_diff", DEFAULT_EVIDENCE_DIFF),
            print: value("evidence_print", DEFAULT_EVIDENCE_PRINT),
        }
    }

    /// Os cinco tipos que podem pedir aval.
    fn all(&self) -> Vec<String> {
        [
            &self.automatic,
            &self.from_verify,
            &self.diff,
            &self.manual,
            &self.print,
        ]
        .map(String::clone)
        .to_vec()
    }
}

/// Tipos de evidência com aval do usuário no `tasks.yml` dado: `evidence_review_kinds`, em bloco
/// ou em lista na linha; ausente vale todos os tipos e `[]` vale nenhum. A finalização usa a mesma regra.
pub(crate) fn review_kinds_of(config: &Path) -> Vec<String> {
    if let Some(inline) = config_get(config, "evidence_review_kinds")
        .ok()
        .filter(|value| value.starts_with('[') && value.ends_with(']'))
    {
        return inline_list(&inline);
    }
    config_list(config, "evidence_review_kinds")
        .unwrap_or_else(|_| EvidenceKinds::read(|key| config_get(config, key).ok()).all())
}

/// Itens de uma lista na linha (`[a, "b, c", d]`): separa por vírgula fora de aspas duplas.
fn inline_list(value: &str) -> Vec<String> {
    let inner = value.trim().trim_start_matches('[').trim_end_matches(']');
    let mut items = Vec::new();
    let mut item = String::new();
    let mut quoted = false;
    for character in inner.chars() {
        match character {
            '"' => quoted = !quoted,
            ',' if !quoted => items.push(std::mem::take(&mut item)),
            _ => item.push(character),
        }
    }
    items.push(item);
    items
        .into_iter()
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

/// Aviso de um tipo desconhecido em `evidence_review_kinds`.
fn review_kind_warning(kind: &str, known: &[String]) -> String {
    format!(
        "Aviso: evidence_review_kinds: tipo '{kind}' desconhecido, ignorado; tipos válidos: {}",
        known.join(", ")
    )
}

/// Caminhos com a ação `criar` de "Mudar".
pub(super) fn created_of(items: &[(String, String)]) -> Vec<String> {
    items
        .iter()
        .filter(|(action, _)| action == CREATE_ACTION)
        .map(|(_, path)| path.clone())
        .collect()
}

/// Valor do subitem `field` de cada evidência, pelo nome da evidência, sem os espaços das pontas.
fn evidence_subitem_values(text: &str, field: &str, from_verify: &str) -> HashMap<String, String> {
    let mut current: Option<String> = None;
    let mut values = HashMap::new();
    for line in text.lines().filter(|line| has_text(line)) {
        if !is_indented(line) {
            current = verify_evidence_name(line, from_verify)
                .or_else(|| evidence_item(line).map(|(name, _, _)| name))
                .map(str::to_string);
            continue;
        }
        let value = line
            .trim()
            .strip_prefix("- ")
            .and_then(|rest| rest.strip_prefix(field))
            .and_then(|rest| rest.strip_prefix(": "))
            .map(str::trim);
        if let (Some(name), Some(value)) = (&current, value) {
            values.insert(name.clone(), value.to_string());
        }
    }
    values
}

/// `Tempo-limite:` de cada evidência: `Some(segundos)` com um número, `None` com outro texto.
pub(super) fn evidence_timeouts(text: &str, from_verify: &str) -> HashMap<String, Option<u64>> {
    evidence_subitem_values(text, EVIDENCE_TIMEOUT, from_verify)
        .into_iter()
        .map(|(name, value)| (name, value.trim_matches('`').trim().parse().ok()))
        .collect()
}

/// Caminhos de `Requer:` de cada evidência: os trechos entre crases, separados por vírgula.
pub(super) fn evidence_requirements(text: &str, from_verify: &str) -> HashMap<String, Vec<String>> {
    evidence_paths(text, EVIDENCE_REQUIRES, from_verify)
}

/// Caminhos de `Depende:` de cada evidência: os trechos entre crases, separados por vírgula.
pub(super) fn evidence_dependencies(text: &str, from_verify: &str) -> HashMap<String, Vec<String>> {
    evidence_paths(text, EVIDENCE_DEPENDS, from_verify)
}

/// Problemas dos caminhos de `Depende:`: fora do projeto, na pasta de trabalho do harness ou
/// ausentes, por evidência em ordem de nome e por caminho na ordem escrita.
pub(super) fn depends_errors(
    sub: &str,
    evidence: &str,
    from_verify: &str,
    root: &Path,
    work: Option<&str>,
) -> Vec<String> {
    let mut depends: Vec<(String, Vec<String>)> = evidence_dependencies(evidence, from_verify)
        .into_iter()
        .collect();
    depends.sort();
    let mut errors = Vec::new();
    for (name, paths) in depends {
        for path in paths {
            let normalized = crate::support::lexical(Path::new(&path))
                .to_string_lossy()
                .replace('\\', "/");
            let problem = if Path::new(&path).is_absolute() || normalized.starts_with("..") {
                Some("fica fora do projeto")
            } else if work.is_some_and(|work| {
                normalized == work || normalized.starts_with(&format!("{work}/"))
            }) {
                Some("fica na pasta de trabalho do harness")
            } else if !root.join(&path).exists() {
                Some("não existe no projeto")
            } else {
                None
            };
            if let Some(problem) = problem {
                errors.push(format!(
                    "'{sub}': a evidência {name} depende de '{path}', que {problem}"
                ));
            }
        }
    }
    errors
}

/// Caminhos do subitem `field` de cada evidência: os trechos entre crases, separados por vírgula.
fn evidence_paths(text: &str, field: &str, from_verify: &str) -> HashMap<String, Vec<String>> {
    evidence_subitem_values(text, field, from_verify)
        .into_iter()
        .map(|(name, value)| {
            let paths = value
                .split(',')
                .map(|path| path.trim().trim_matches('`').trim().to_string())
                .filter(|path| !path.is_empty())
                .collect();
            (name, paths)
        })
        .collect()
}

/// Nome de um item dos tipos da SPEC-020: da verificação, `diff` ou `print`.
pub(super) fn new_kind_name<'a>(item: &'a str, kinds: &EvidenceKinds) -> Option<&'a str> {
    verify_evidence_name(item, &kinds.from_verify).or_else(|| {
        (is_diff_evidence(item, &kinds.diff) || is_print_evidence(item, &kinds.print))
            .then(|| evidence_item(item).map(|(name, _, _)| name))
            .flatten()
    })
}

/// Regras das evidências que dependem do resto da tarefa: a leitura de um caminho de "Mudar", o
/// print em tarefa com interface e os rótulos da "Verificação" contra as evidências da verificação.
pub(super) fn evidence_rule_errors(
    kinds: &EvidenceKinds,
    sub: &str,
    verify: &str,
    evidence: &str,
    block: &str,
    changed: &[String],
    created: &[String],
) -> Vec<String> {
    let mut errors = Vec::new();
    let mut requirements: Vec<_> = evidence_requirements(evidence, &kinds.from_verify)
        .into_iter()
        .collect();
    requirements.sort();
    for (name, paths) in requirements {
        for path in paths.iter().filter(|path| !created.contains(path)) {
            errors.push(format!(
                "'{sub}': a evidência {name} requer '{path}', que não é criado pela tarefa"
            ));
        }
    }
    let mut timeouts: Vec<_> = evidence_timeouts(evidence, &kinds.from_verify)
        .into_iter()
        .filter(|(_, seconds)| seconds.is_none())
        .map(|(name, _)| name)
        .collect();
    timeouts.sort();
    for name in timeouts {
        errors.push(format!(
            "'{sub}': a evidência {name} tem {EVIDENCE_TIMEOUT} que não é um número de segundos"
        ));
    }
    let mut has_image = false;
    let mut verify_names = Vec::new();
    for item in evidence
        .lines()
        .filter(|line| has_text(line) && !is_indented(line))
    {
        if let Some(name) = verify_evidence_name(item, &kinds.from_verify) {
            verify_names.push(name);
        } else if is_print_evidence(item, &kinds.print) {
            has_image = true;
        } else if is_manual_evidence(item, &kinds.manual) {
            has_image |= evidence_item(item).is_some_and(|(name, _, _)| {
                IMAGE_EXTENSIONS
                    .iter()
                    .any(|ext| name.to_lowercase().ends_with(ext))
            });
        } else if is_automatic_evidence(item, &kinds.automatic) {
            let Some((name, _, rest)) = evidence_item(item) else {
                continue;
            };
            if let Some(path) = read_of_changed_path(rest.trim_matches('`'), changed) {
                errors.push(format!("'{sub}': a evidência {name} só lê '{path}', que a tarefa muda; use - `{name}.diff` ({}): `{path}` ou uma evidência de comportamento", kinds.diff));
            }
        }
    }
    let interface = changed
        .iter()
        .any(|path| INTERFACE_EXTENSIONS.iter().any(|ext| path.ends_with(ext)));
    if interface && !has_image {
        errors.push(format!("'{sub}': tarefa com interface sem print; inclua - `tela.png` ({}): `comando` ou uma evidência manual de imagem", kinds.print));
    }
    errors.extend(label_errors(kinds, verify, block, &verify_names));
    errors
}

/// Rótulos da "Verificação" conferidos contra as evidências da verificação: cada rótulo tem
/// nome válido, um comando logo abaixo, não se repete e tem a sua evidência, e cada evidência
/// da verificação tem o seu rótulo.
fn label_errors(
    kinds: &EvidenceKinds,
    verify: &str,
    block: &str,
    verify_names: &[&str],
) -> Vec<String> {
    let label = &kinds.label;
    let from_verify = &kinds.from_verify;
    let labels = verify_labels(block, label);
    let mut errors = Vec::new();
    let mut seen = HashSet::new();
    for VerifyLabel {
        name,
        command_lines,
        ..
    } in &labels
    {
        let written = format!("`{label} {name}`");
        if name.is_empty() {
            errors.push(format!(
                "'{verify}' com rótulo `{label}` sem o nome do arquivo"
            ));
            continue;
        }
        if !is_valid_evidence_name(name) {
            errors.push(format!("'{verify}' com rótulo {written} com nome de arquivo inválido (só o nome do arquivo, sem caminho)"));
        }
        if *command_lines == 0 {
            errors.push(format!(
                "'{verify}' com rótulo {written} sem comando na linha seguinte"
            ));
        }
        if !seen.insert(name.as_str()) {
            errors.push(format!("'{verify}' com rótulo {written} repetido"));
        } else if !verify_names.contains(&name.as_str()) {
            errors.push(format!(
                "'{verify}' com rótulo {written} sem a evidência `{name}` ({from_verify})"
            ));
        }
    }
    for name in verify_names {
        if !labels.iter().any(|label| label.name == *name) {
            errors.push(format!(
                "evidência `{name}` ({from_verify}) sem o rótulo `{label} {name}` na '{verify}'"
            ));
        }
    }
    errors
}

/// Comandos da "Verificação" que passam argumentos depois de `--` para um script de `pnpm`, `npm`
/// ou `yarn`, em que o filtro costuma ser ignorado; no `cargo`, o `--` é o certo.
pub(super) fn dashdash_commands(block: &str) -> Vec<String> {
    block
        .lines()
        .map(str::trim)
        .filter(|line| {
            let first = line.split_whitespace().next().unwrap_or("");
            ["pnpm", "npm", "yarn"].contains(&first)
                && line
                    .split_once(" -- ")
                    .is_some_and(|(_, rest)| has_text(rest))
        })
        .map(str::to_string)
        .collect()
}

/// Erros dos títulos de evidência acima do limite; o título ausente não é erro aqui.
pub(super) fn evidence_title_errors(
    text: &str,
    section: &str,
    field: &str,
    max: usize,
) -> Vec<String> {
    let mut errors = Vec::new();
    let mut item = "";
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        if !is_indented(line) {
            item = line;
            continue;
        }
        if let Some((name, value)) = evidence_subitem(line) {
            let count = value.trim().chars().count();
            if name == field && count > max {
                errors.push(format!(
                    "'{section}' com '{field}' de mais de {max} caracteres ({count}): {item}"
                ));
            }
        }
    }
    errors
}

/// Aviso de um comando de `dashdash_commands`.
pub(super) fn dashdash_warning(task: &str, command: &str) -> String {
    format!("Aviso: {task}: o comando '{command}' passa argumentos depois de '--' para o script; confira se o filtro é aplicado")
}

/// Comandos da "Verificação" com um `grep` que, sem ocorrência, derruba o bloco sob `pipefail`:
/// numa substituição `$(...)` ou antes de `| wc -l`, sem `|| true`. O `grep` que só filtra a saída
/// de outro comando fica de fora, porque vem depois do pipe.
pub(super) fn grep_pipefail_commands(block: &str) -> Vec<String> {
    block
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.contains("|| true"))
        .filter(|line| {
            line.find("grep ").is_some_and(|at| {
                let (before, after) = line.split_at(at);
                after.contains('|') && (before.contains("$(") || after.contains("| wc -l"))
            })
        })
        .map(str::to_string)
        .collect()
}

/// Aviso de um comando de `grep_pipefail_commands`.
pub(super) fn grep_pipefail_warning(task: &str, command: &str) -> String {
    format!("Aviso: {task}: o comando '{command}' sai com erro sob pipefail quando o grep não acha nada; acrescente '|| true' ou use 'grep -c'")
}

/// Item "- `arquivo` (print): `comando`".
fn is_print_evidence(line: &str, print: &str) -> bool {
    evidence_kind_and_rest(line, print)
        .and_then(quoted_name)
        .is_some_and(|(_, rest)| rest.is_empty())
}

/// Nome de um item de "Evidências", o da verificação (`from_verify`) ou o de qualquer outro tipo.
fn evidence_name<'a>(line: &'a str, from_verify: &str) -> Option<&'a str> {
    verify_evidence_name(line, from_verify).or_else(|| evidence_item(line).map(|(name, _, _)| name))
}

/// ID da evidência pela posição do item em "Evidências": `EV-01`, `EV-02`...
fn evidence_id(index: usize) -> String {
    format!("EV-{:02}", index + 1)
}

/// `EV-NN arquivo` pela posição do item em "Evidências"; só o arquivo se ele saiu da lista.
fn evidence_label(entries: &[EvidenceEntry], name: &str) -> String {
    match entries.iter().position(|entry| entry.name == name) {
        Some(index) => format!("{} {name}", evidence_id(index)),
        None => name.to_string(),
    }
}

/// `EV-` seguido só de dígitos, ao menos um.
fn is_evidence_id(text: &str) -> bool {
    text.strip_prefix("EV-")
        .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
}

/// Item de lista de evidências: `- EV-NN arquivo (caminho)`, com `: descrição` quando há.
fn evidence_line(index: usize, name: &str, path: &Path, description: &str) -> String {
    let line = format!("- {} {name} ({})", evidence_id(index), path.display());
    if description.is_empty() {
        line
    } else {
        format!("{line}: {description}")
    }
}

/// Linha do registro que marca a conferência de uma evidência pelo usuário; o SHA-256 do arquivo
/// faz a conferência valer só para o arquivo conferido.
fn evidence_review(id: &str, name: &str, hashes: &ReviewHashes, reason: &str) -> String {
    let line = format!(
        "{id} {name} conferida pelo usuário (sha256 {})",
        hashes.current
    );
    if reason.is_empty() {
        line
    } else {
        format!("{line}: {reason}")
    }
}

/// Passo do registro que retira a conferência ou a recusa de uma evidência.
const WITHDRAWN_STEP: &str = "conferência retirada";

/// Evidência cuja conferência foi retirada, pela linha `EV-NN <nome>: "<motivo>"`.
fn withdrawal_of(row: &RecordRow) -> Option<&str> {
    if row.step != WITHDRAWN_STEP {
        return None;
    }
    let (_, rest) = row.detail.split_once(' ')?;
    rest.split_once(": \"").map(|(name, _)| name)
}

/// Linha do registro de uma evidência rejeitada pelo usuário, com o motivo depois dos dois pontos.
fn evidence_rejection(id: &str, name: &str, hashes: &ReviewHashes, reason: &str) -> String {
    format!(
        "{id} {name} rejeitada pelo usuário (sha256 {}): {reason}",
        hashes.current
    )
}

/// Motivo da rejeição numa linha só, sem espaços sobrando.
fn normalized_reason(reason: &str) -> String {
    reason.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Arquivo da tarefa em pasta com uma linha por evidência conferida, recusada ou retirada.
const REVIEWS_FILE: &str = "conferencias.md";

/// ID da conferência de um arquivo que saiu de "Evidências" (RF-05 da SPEC-061).
const REMOVED_ID: &str = "-";
const REVIEWS_HEADER: &str =
    "| ID | Arquivo | Estado | sha256 | Data | Origem | Texto |\n|---|---|---|---|---|---|---|\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReviewAction {
    Accept,
    Reject,
    Withdraw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReviewOrigin {
    Chat,
    // Construída pelo servidor do painel (TASK-03).
    #[allow(dead_code)]
    Painel,
    /// Levada da evidência de origem copiada do índice de reaproveitamento (SPEC-075).
    Reaproveitada,
    /// Conferida pelo Coordenador sob o aval (SPEC-082).
    Autonoma,
}

impl ReviewOrigin {
    fn as_str(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Painel => "painel",
            Self::Reaproveitada => "reaproveitada",
            Self::Autonoma => "autonoma",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReviewMark {
    Accepted,
    Rejected,
    Withdrawn,
    /// Conferência de um arquivo que saiu de "Evidências": fica no histórico e não conta.
    Removed,
}

impl ReviewMark {
    fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "conferida",
            Self::Rejected => "recusada",
            Self::Withdrawn => "retirada",
            Self::Removed => "removida",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [
            Self::Accepted,
            Self::Rejected,
            Self::Withdrawn,
            Self::Removed,
        ]
        .into_iter()
        .find(|mark| mark.as_str() == text)
    }
}

/// Uma linha do `conferencias.md`: a decisão do usuário sobre uma evidência.
#[derive(Debug, Clone)]
pub(crate) struct ReviewRecord {
    pub id: String,
    pub name: String,
    pub mark: ReviewMark,
    pub hash: String,
    pub date: String,
    pub origin: String,
    pub text: String,
}

/// Pedido de conferência, recusa ou retirada de uma evidência; `evidence` é `EV-NN` ou o arquivo.
pub(crate) struct ReviewRequest<'a> {
    pub spec: &'a str,
    pub task: &'a str,
    pub evidence: &'a str,
    pub action: ReviewAction,
    pub text: &'a str,
    pub origin: ReviewOrigin,
    pub expected_hash: Option<&'a str>,
}

pub(crate) struct ReviewOutcome {
    // Lidos só pelo servidor do painel (TASK-03).
    #[allow(dead_code)]
    pub record: ReviewRecord,
    #[allow(dead_code)]
    pub task_status: String,
    pub messages: Vec<String>,
}

#[derive(Debug)]
pub(crate) enum ReviewError {
    MissingText(ReviewAction),
    TaskNotFound(String),
    UnknownEvidence(String),
    NotReviewable(String),
    Changed(String),
    Closed(String),
    NothingToWithdraw(String),
    Other(anyhow::Error),
}

impl std::fmt::Display for ReviewError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingText(ReviewAction::Withdraw) => {
                write!(
                    formatter,
                    "informe o motivo da retirada em --motivo; nada foi registrado"
                )
            }
            Self::MissingText(_) => {
                write!(
                    formatter,
                    "informe o motivo da rejeição em --motivo; nada foi registrado"
                )
            }
            Self::Changed(label) => {
                write!(
                    formatter,
                    "{label} mudou depois de aberta; confira de novo; nada foi registrado"
                )
            }
            Self::NothingToWithdraw(label) => write!(
                formatter,
                "{label} não tem conferência nem recusa para retirar; nada foi registrado"
            ),
            Self::TaskNotFound(message)
            | Self::UnknownEvidence(message)
            | Self::NotReviewable(message)
            | Self::Closed(message) => write!(formatter, "{message}"),
            Self::Other(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for ReviewError {}

impl From<anyhow::Error> for ReviewError {
    fn from(error: anyhow::Error) -> Self {
        Self::Other(error)
    }
}

/// Hashes com que uma linha de conferência ou rejeição vale para a evidência atual.
struct ReviewHashes {
    /// Oito primeiros dígitos do SHA-256 de `review_content`, gravado nas linhas novas (RF-08).
    current: String,
    /// Do arquivo inteiro, gravado pelas versões anteriores e ainda aceito (RNF-03).
    legacy: String,
}

impl ReviewHashes {
    fn of(bytes: &[u8], ignore: &[String]) -> Self {
        Self {
            current: sha256_hex(&review_content(bytes, ignore))[..8].to_string(),
            legacy: sha256_hex(bytes)[..8].to_string(),
        }
    }

    fn matches(&self, hash: &str) -> bool {
        hash == self.current || hash == self.legacy
    }

    /// Hashes de uma conferência já gravada, quando o arquivo da evidência não existe mais.
    fn recorded(hash: String) -> Self {
        Self {
            legacy: hash.clone(),
            current: hash,
        }
    }
}

/// Bytes que a conferência compara: o log (`$ comando` e cabeçalho até a linha em branco) sem as
/// linhas `# data: ` e `# commit: ` e sem as linhas da saída com um trecho de `regression_ignore`
/// (tempos e durações), que mudam a cada geração sem mudar o resultado; prints, vídeos e manuais
/// como estão.
fn review_content(bytes: &[u8], ignore: &[String]) -> Vec<u8> {
    let Some(end) = bytes
        .starts_with(b"$ ")
        .then(|| bytes.windows(2).position(|pair| pair == b"\n\n"))
        .flatten()
    else {
        return bytes.to_vec();
    };
    let mut content: Vec<u8> = bytes[..end]
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.starts_with(b"# data: ") && !line.starts_with(b"# commit: "))
        .collect::<Vec<_>>()
        .join(&b'\n');
    content.extend_from_slice(&without_ignored(&bytes[end..], ignore));
    content
}

/// Linha do "Registro de execução" com as colunas que a conferência lê.
struct RecordRow {
    date: String,
    step: String,
    detail: String,
}

/// Conferência (aceita ou rejeitada) de uma evidência, como está no registro.
struct Review {
    name: String,
    accepted: bool,
    hash: String,
}

fn record_row(line: &str) -> Option<RecordRow> {
    if !is_numbered_row(line) {
        return None;
    }
    let cells = record_cells(line);
    let [_, date, step, _, detail, ..] = cells.as_slice() else {
        return None;
    };
    Some(RecordRow {
        date: date.clone(),
        step: step.clone(),
        detail: detail.clone(),
    })
}

/// Origem e resumo de cada linha numerada do histórico de ajustes, na ordem da tabela.
fn adjustment_rows(content: &str, heading: &str) -> Vec<(String, String)> {
    markdown_section(content, heading)
        .unwrap_or_default()
        .lines()
        .filter(|line| is_numbered_row(line))
        .filter_map(|line| {
            let cells = record_cells(line);
            (cells.len() >= 4).then(|| (cells[2].clone(), cells[3].clone()))
        })
        .collect()
}

/// Assinatura de um achado do revisor, pela tarefa e pelo texto do resumo.
fn finding_signature(task: &str, summary: &str) -> String {
    loops::signature(&[task, "revisor", summary])
}

/// Células de uma linha de tabela, com `\|` lido como `|`.
fn record_cells(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let inner = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let mut cells = Vec::new();
    let mut cell = String::new();
    for character in inner.chars() {
        if character == '|' && !cell.ends_with('\\') {
            cells.push(cell.trim().replace("\\|", "|"));
            cell.clear();
        } else {
            cell.push(character);
        }
    }
    cells.push(cell.trim().replace("\\|", "|"));
    cells
}

/// Conferência ou rejeição de uma evidência, pelas formas `EV-NN <nome> conferida ...`,
/// `EV-NN <nome> rejeitada ...`, `evidência <nome> conferida ...` e a antiga `print <nome> conferido ...`, que continua lida.
fn review_of(row: &RecordRow) -> Option<Review> {
    let rest = row
        .detail
        .strip_prefix("evidência ")
        .or_else(|| row.detail.strip_prefix("print "))
        .or_else(|| {
            let (id, rest) = row.detail.split_once(' ')?;
            is_evidence_id(id).then_some(rest)
        })?;
    let (name, tail) = rest.split_once(' ')?;
    let (accepted, hash) = match row.step.as_str() {
        "conferência" => (
            true,
            [
                "conferida pelo usuário (sha256 ",
                "conferido pelo usuário (sha256 ",
            ]
            .iter()
            .find_map(|prefix| tail.strip_prefix(prefix))?,
        ),
        "rejeição" => (false, tail.strip_prefix("rejeitada pelo usuário (sha256 ")?),
        _ => return None,
    };
    Some(Review {
        name: name.to_string(),
        accepted,
        hash: hash.split(')').next()?.to_string(),
    })
}

/// Última conferência ou rejeição de `name` no registro, com a linha dela.
fn last_review<'a>(rows: &'a [RecordRow], name: &str) -> Option<(&'a RecordRow, Review)> {
    for row in rows.iter().rev() {
        if withdrawal_of(row) == Some(name) {
            return None;
        }
        if let Some(review) = review_of(row).filter(|review| review.name == name) {
            return Some((row, review));
        }
    }
    None
}

/// Conferência válida de `name`: o registro vigente dele é uma aceitação com o hash dos bytes
/// atuais, também depois de ajuste e retomada; a recusa posterior vence (RN-02).
fn review_is_valid(reviews: &[ReviewRecord], name: &str, hashes: &ReviewHashes) -> bool {
    current_review(reviews, name)
        .is_some_and(|record| record.mark == ReviewMark::Accepted && hashes.matches(&record.hash))
}

/// Registro vigente de `name`: o que não foi retirado.
fn current_review<'a>(reviews: &'a [ReviewRecord], name: &str) -> Option<&'a ReviewRecord> {
    reviews
        .iter()
        .find(|record| record.name == name && record.mark != ReviewMark::Withdrawn)
}

/// Índice da última linha de conferência do registro dessa evidência, pelo ID ou pelo arquivo.
fn review_position(rows: &[RecordRow], id: &str, name: &str) -> Option<usize> {
    let prefix = format!("{id} ");
    rows.iter().rposition(|row| {
        row.step == "conferência"
            && (row.detail.starts_with(&prefix)
                || review_of(row).is_some_and(|review| review.name == name))
    })
}

/// Subitens das evidências cuja mudança deixa a conferência dada sob o trecho anterior.
const SNIPPET_FIELDS: [&str; 2] = ["Trecho", "Falha"];
const PREVIOUS_SNIPPET_MARK: &str = "conferida sob o trecho anterior";

/// O que um ajuste faz com a conferência de uma evidência.
enum EvidenceFate {
    Kept {
        id: String,
        name: String,
        snippet_changed: bool,
    },
    Dropped {
        id: String,
        name: String,
        reason: &'static str,
    },
}

/// A linha `Conferências:` do ajuste, com um item por evidência conferida.
fn forecast_line(forecast: &[EvidenceFate]) -> String {
    let items: Vec<String> = forecast
        .iter()
        .map(|fate| match fate {
            EvidenceFate::Kept { id, name, .. } => {
                format!("{id} {name} mantida se a saída não mudar")
            }
            EvidenceFate::Dropped { id, name, reason } => {
                format!("{id} {name} derrubada ({reason})")
            }
        })
        .collect();
    format!("Conferências: {}.", items.join("; "))
}

/// Texto de uma conferência sem a marca de um ajuste anterior, que é trocada e nunca acumulada.
fn without_previous_snippet_mark(text: &str) -> &str {
    let Some(start) = text.rfind(PREVIOUS_SNIPPET_MARK) else {
        return text;
    };
    let tail = &text[start + PREVIOUS_SNIPPET_MARK.len()..];
    let is_mark = tail
        .strip_prefix(" (ajuste ")
        .and_then(|rest| rest.strip_suffix(')'))
        .is_some_and(|number| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()));
    if !is_mark {
        return text;
    }
    let before = &text[..start];
    before.strip_suffix(" · ").unwrap_or(before)
}

fn mark_previous_snippet(text: &str, adjustment: u64) -> String {
    let base = without_previous_snippet_mark(text);
    let mark = format!("{PREVIOUS_SNIPPET_MARK} (ajuste {adjustment})");
    if base.is_empty() {
        mark
    } else {
        format!("{base} · {mark}")
    }
}

fn write_reviews(task_dir: &Path, records: &[ReviewRecord]) -> Result<()> {
    let mut text = REVIEWS_HEADER.to_string();
    for record in records {
        text.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} |\n",
            escape_pipes(&record.id),
            escape_pipes(&record.name),
            record.mark.as_str(),
            escape_pipes(&record.hash),
            escape_pipes(&record.date),
            escape_pipes(&record.origin),
            escape_pipes(&record.text)
        ));
    }
    let temporary = task_dir.join(format!("{REVIEWS_FILE}.tmp"));
    write(&temporary, &text)?;
    fs::rename(&temporary, task_dir.join(REVIEWS_FILE))
        .with_context(|| format!("não foi possível gravar {REVIEWS_FILE}"))
}

fn review_line(id: &str, mark: ReviewMark, origin: &str) -> String {
    if origin == "autonoma" {
        return format!("{id} {} na condução autônoma", mark.as_str());
    }
    format!("{id} {} no {origin}", mark.as_str())
}

fn is_review_hash(text: &str) -> bool {
    (8..=64).contains(&text.len()) && text.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

fn starts_with_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 10
        && bytes[..10]
            .iter()
            .enumerate()
            .all(|(index, byte)| match index {
                4 | 7 => *byte == b'-',
                _ => byte.is_ascii_digit(),
            })
}

fn parse_review_line(line: &str) -> Option<ReviewRecord> {
    let cells = record_cells(line);
    let [id, name, mark, hash, date, origin, text] = cells.as_slice() else {
        return None;
    };
    if !(is_evidence_id(id) || id == REMOVED_ID)
        || !is_valid_evidence_name(name)
        || !is_review_hash(hash)
        || !starts_with_date(date)
        || !(matches!(origin.as_str(), "chat" | "painel" | "autonoma")
            || origin == ReviewOrigin::Reaproveitada.as_str())
    {
        return None;
    }
    Some(ReviewRecord {
        id: id.clone(),
        name: name.clone(),
        mark: ReviewMark::parse(mark)?,
        hash: hash.clone(),
        date: date.clone(),
        origin: origin.clone(),
        text: text.clone(),
    })
}

/// Registros do `conferencias.md`; a linha inválida é ignorada com um aviso (CB-08) e, para o mesmo
/// arquivo, vale a última linha válida.
fn parse_reviews(text: &str, task: &str) -> Vec<ReviewRecord> {
    let mut records: Vec<ReviewRecord> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if !line.starts_with('|') || line.starts_with("| ID |") || line.starts_with("|---") {
            continue;
        }
        let Some(record) = parse_review_line(line) else {
            eprintln!(
                "Aviso: {REVIEWS_FILE} de {task}, linha {} inválida, ignorada: {line}",
                index + 1
            );
            continue;
        };
        match records.iter().position(|other| other.name == record.name) {
            Some(position) => records[position] = record,
            None => records.push(record),
        }
    }
    records
}

/// Motivo de uma linha de rejeição, depois de `): `.
fn rejection_reason(row: &RecordRow) -> &str {
    row.detail
        .split_once("): ")
        .map_or("", |(_, reason)| reason)
}

/// Palavras do usuário numa linha de conferência ou rejeição: o texto depois de `): `, sem as aspas que o envolvem.
fn review_note(row: &RecordRow) -> String {
    let note = rejection_reason(row).trim();
    note.strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .unwrap_or(note)
        .to_string()
}

/// Estado de conferência de uma evidência, como o painel o mostra (RF-28).
// Sem a feature `painel`, só o comando `reviews` lê parte dos campos.
#[cfg_attr(not(feature = "painel"), allow(dead_code))]
pub(crate) struct ReviewState {
    pub name: String,
    pub kind: String,
    pub status: &'static str,
    pub reason: String,
    pub reviewed_at: String,
    /// `chat` ou `painel`, do `conferencias.md`; vazio sem conferência válida.
    pub origin: String,
    /// Hash atual da conferência (`ReviewHashes::current`), que o painel manda de volta no POST
    /// para o 409 de arquivo que mudou (CB-06); vazio sem arquivo.
    pub sha256: String,
}

/// Estado de `name` pelo registro vigente com o hash dos bytes atuais; sem registro válido fica
/// `a conferir`.
fn review_status(
    reviews: &[ReviewRecord],
    name: &str,
    hashes: &ReviewHashes,
) -> (&'static str, String, String, String) {
    match current_review(reviews, name) {
        Some(record) if record.mark == ReviewMark::Accepted && hashes.matches(&record.hash) => (
            "conferida",
            record.text.clone(),
            record.date.clone(),
            record.origin.clone(),
        ),
        Some(record) if hashes.matches(&record.hash) => (
            "recusada",
            record.text.clone(),
            record.date.clone(),
            record.origin.clone(),
        ),
        _ => ("a conferir", String::new(), String::new(), String::new()),
    }
}

#[cfg(feature = "painel")]
#[allow(dead_code)]
/// Confere, recusa ou retira uma evidência para o servidor do painel, com a mesma função do comando.
pub(crate) fn review_evidence(
    harness: &Path,
    request: &ReviewRequest,
) -> Result<ReviewOutcome, ReviewError> {
    let tasks = Tasks::new(Harness {
        root: harness.to_path_buf(),
    })?;
    tasks.review(request)
}

#[cfg(feature = "painel")]
/// Estado de conferência de cada evidência da tarefa em pasta; erro de leitura devolve lista vazia.
pub(crate) fn evidence_review_states(harness: &Path, task_dir: &Path) -> Vec<ReviewState> {
    review_states(harness, task_dir).unwrap_or_default()
}

#[cfg(feature = "painel")]
fn review_states(harness: &Path, task_dir: &Path) -> Result<Vec<ReviewState>> {
    let tasks = Tasks::new(Harness {
        root: harness.to_path_buf(),
    })?;
    tasks.evidence_review_list(task_dir)
}

/// Detalhe da linha `evidências` do registro, com as conferências mantidas e as que mudaram.
fn with_kept(detail: &str, kept: &[String], changed: &[String]) -> String {
    let mut text = detail.to_string();
    if !kept.is_empty() {
        text.push_str(&format!("; conferida(s) mantida(s): {}", kept.join(", ")));
    }
    if !changed.is_empty() {
        text.push_str(&format!("; mudou: {}", changed.join(", ")));
    }
    text
}

/// Linha da geração com as conferências mantidas (hash igual) e as que voltaram a pedir
/// conferência (mudou), se houver alguma (RF-10).
fn print_kept_and_changed(kept: &[String], changed: &[String]) {
    if kept.is_empty() && changed.is_empty() {
        return;
    }
    let listed = |items: &[String]| {
        if items.is_empty() {
            "-".to_string()
        } else {
            items.join(", ")
        }
    };
    println!(
        "Conferências mantidas (hash igual): {}; a conferir de novo (mudou): {}",
        listed(kept),
        listed(changed)
    );
}

/// Item "- `arquivo` (diff): `caminho`".
fn is_diff_evidence(line: &str, diff: &str) -> bool {
    evidence_kind_and_rest(line, diff)
        .and_then(quoted_name)
        .is_some_and(|(_, rest)| rest.is_empty())
}

/// Caminho de "Mudar" que um comando de leitura (`grep`, `sed`, `cat`...) cita, se houver.
fn read_of_changed_path<'a>(command: &str, changed: &'a [String]) -> Option<&'a str> {
    let first = command.split_whitespace().next()?;
    if !READING_COMMANDS.contains(&first) {
        return None;
    }
    changed
        .iter()
        .find(|path| cites_path(command, path))
        .map(String::as_str)
}

/// Cabeçalho do log de uma evidência: o comando, a data, o commit (com a marca de mudanças não
/// commitadas) e o código de saída, seguido de uma linha em branco.
fn log_header(command: &str, code: i32, root: &Path) -> Vec<u8> {
    let commit = git_text(root, &["rev-parse", "--short", "HEAD"]).map_or_else(
        || "-".to_string(),
        |hash| {
            let dirty =
                git_text(root, &["status", "--porcelain"]).is_some_and(|out| !out.is_empty());
            if dirty {
                format!("{hash} (com mudanças não commitadas)")
            } else {
                hash
            }
        },
    );
    format!(
        "$ {command}\n# data: {}\n# commit: {commit}\n# código de saída: {code}\n\n",
        utc_now()
    )
    .into_bytes()
}

/// Caminho citado sem `./` inicial nem `/` final; o vazio é a raiz.
fn normalized_cited(path: &str) -> String {
    let mut path = path;
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    let path = path.trim_end_matches('/');
    if path.is_empty() {
        ".".to_string()
    } else {
        path.to_string()
    }
}

/// Saída de um comando `git` sem erro, sem os espaços das pontas.
fn git_text(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Chave do estado com o commit em que o baseline foi coletado.
const BASELINE_COMMIT_KEY: &str = "baseline_commit";

/// Chave do estado com os arquivos já alterados no início da tarefa e o hash de cada um.
const BASELINE_DIRTY_KEY: &str = "baseline_dirty";

/// Lista `[caminho=hash, ...]` do estado; caminhos com `,`, `[` ou `]` não cabem nesse formato.
fn baseline_dirty_value(files: &[(String, String)]) -> String {
    let items: Vec<String> = files
        .iter()
        .filter(|(path, _)| !path.contains([',', '[', ']']))
        .map(|(path, hash)| format!("{path}={hash}"))
        .collect();
    format!("[{}]", items.join(", "))
}

/// Commit do baseline gravado na tarefa, se houver.
fn file_baseline_commit(file: &Path) -> Option<String> {
    TaskDoc::at(file)
        .get(BASELINE_COMMIT_KEY)
        .ok()
        .filter(|sha| !sha.is_empty() && sha != "null" && sha != "-")
}

/// Base do diff de uma evidência: o commit do baseline quando ele existe; senão, o `HEAD`.
struct DiffBase {
    rev: String,
    /// Aviso quando o commit gravado não existe mais.
    note: Option<String>,
    /// A tarefa tem o commit do baseline gravado.
    recorded: bool,
}

impl DiffBase {
    fn of(recorded: Option<String>, root: &Path) -> Self {
        match recorded {
            Some(sha)
                if git_text(root, &["cat-file", "-e", &format!("{sha}^{{commit}}")]).is_some() =>
            {
                Self {
                    rev: sha,
                    note: None,
                    recorded: true,
                }
            }
            Some(sha) => Self {
                rev: "HEAD".to_string(),
                note: Some(format!(
                    "commit do baseline não encontrado ({}); diff contra o HEAD",
                    &sha[..sha.len().min(7)]
                )),
                recorded: true,
            },
            None => Self {
                rev: "HEAD".to_string(),
                note: None,
                recorded: false,
            },
        }
    }
}

/// Resumo do diff de `path` contra a base (o commit do baseline ou o `HEAD`) (a última linha do `git diff --stat`), ou por que
/// não há resumo.
fn path_stat(path: &str, root: &Path, rev: &str) -> String {
    if git_text(root, &["rev-parse", "--is-inside-work-tree"]).is_none() {
        return "fora de um repositório git".to_string();
    }
    if git_text(root, &["ls-files", "--error-unmatch", "--", path]).is_none() {
        return if root.join(path).exists() {
            "novo, ainda não rastreado".to_string()
        } else {
            "não existe".to_string()
        };
    }
    match git_text(root, &["diff", "--stat", rev, "--", path]) {
        Some(stat) if !stat.is_empty() => {
            stat.lines().last().unwrap_or_default().trim().to_string()
        }
        Some(_) => "sem alteração".to_string(),
        None => "sem diff".to_string(),
    }
}

/// Texto de um arquivo da tarefa; no arquivo único, as subseções equivalentes. `None` quando falta.
fn part_text(doc: &TaskDoc, name: &str) -> Result<Option<String>> {
    if doc.folder() {
        return Ok(Some(read(&doc.part(name))?));
    }
    Ok(split_task_text(&doc.text()?)
        .into_iter()
        .find_map(|(file_name, text)| (file_name == name).then_some(text)))
}

/// Diff de `path` contra o `HEAD`, ou do conteúdo inteiro quando o arquivo não é rastreado: o
/// comando usado e a saída, ou o problema que impede o diff.
fn path_diff(
    path: &str,
    root: &Path,
    base: &DiffBase,
) -> Result<std::result::Result<(String, Vec<u8>), String>> {
    if git_text(root, &["rev-parse", "--is-inside-work-tree"]).is_none() {
        return Ok(Err(format!(
            "fora de um repositório git; sem diff de {path}"
        )));
    }
    let tracked = git_text(root, &["ls-files", "--error-unmatch", "--", path]).is_some();
    let command = if tracked {
        format!("git diff {} -- {}", base.rev, shell_quoted(path))
    } else {
        format!("git diff --no-index -- /dev/null {}", shell_quoted(path))
    };
    // Com `--no-index`, o código 1 indica que há diferença.
    let (code, output) = shell_output(&command, root)?;
    if code > 1 || (tracked && code != 0) {
        return Ok(Err(format!(
            "`{command}` terminou com erro (código {code})"
        )));
    }
    if output.is_empty() {
        if !base.recorded {
            return Ok(Err(format!(
                "sem diferença em {path} contra o HEAD; o arquivo pode ter sido commitado depois do baseline, e esta tarefa começou antes de o vostok gravar o commit do baseline: ajuste a evidência para uma automática com git diff <commit-anterior> -- {path}"
            )));
        }
        return Ok(Err(format!("sem diferença em {path}")));
    }
    Ok(Ok((command, output)))
}

/// Rótulo da "Verificação": o nome do arquivo, o índice da linha do rótulo no bloco e quantas
/// linhas tem o comando logo abaixo (zero quando não há comando).
struct VerifyLabel {
    name: String,
    line: usize,
    command_lines: usize,
}

/// Texto sem os pares de rótulo e comando; o rótulo sem comando fica.
fn without_labeled_pairs(text: &str, label: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut dropped = vec![false; lines.len()];
    for (index, line) in lines.iter().enumerate() {
        if !line.trim().starts_with(label) {
            continue;
        }
        let count = command_lines_after(&lines, index);
        if count > 0 {
            dropped[index..=index + count].fill(true);
        }
    }
    lines
        .iter()
        .zip(dropped)
        .filter(|(_, dropped)| !dropped)
        .map(|(line, _)| *line)
        .collect::<Vec<&str>>()
        .join("\n")
}

/// Critérios desmarcados, para a marca feita na execução não mudar a estrutura da tarefa.
fn unchecked(text: &str) -> String {
    text.lines()
        .map(|line| match line.strip_prefix("- [x] ") {
            Some(rest) => format!("- [ ] {rest}"),
            None => line.to_string(),
        })
        .collect::<Vec<String>>()
        .join("\n")
}

/// Valor de um campo de uma linha do `run.yml`; vazio quando falta.
fn record_field(record: &str, key: &str) -> String {
    record
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key}: ")))
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// O hash do comando de cada rótulo gravado no `run.yml`; `None` na rodada sem o bloco `labels`.
fn recorded_labels(record: &str) -> Option<HashMap<String, String>> {
    let mut lines = record.lines();
    loop {
        match lines.next()? {
            "labels: {}" => return Some(HashMap::new()),
            "labels:" => break,
            _ => {}
        }
    }
    Some(
        lines
            .take_while(|line| line.starts_with("  "))
            .filter_map(|line| {
                let (name, hash) = line.trim_start().split_once(": ")?;
                Some((name.to_string(), hash.to_string()))
            })
            .collect(),
    )
}

/// Rótulos do bloco: a linha que começa por `label` liga o comando da linha seguinte, que
/// continua enquanto a linha termina em `\`.
fn verify_labels(block: &str, label: &str) -> Vec<VerifyLabel> {
    let lines: Vec<&str> = block.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            let name = line.trim().strip_prefix(label)?.trim();
            Some(VerifyLabel {
                name: name.to_string(),
                line: index,
                command_lines: command_lines_after(&lines, index),
            })
        })
        .collect()
}

/// `(arquivo, comando)` de cada rótulo com comando; um comando em várias linhas não é reaproveitado
/// pela regressão, cujos comandos têm uma linha só, e fica com as linhas unidas por `\n`.
fn labeled_commands(block: &str, label: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = block.lines().collect();
    verify_labels(block, label)
        .into_iter()
        .filter(|item| item.command_lines > 0 && is_valid_evidence_name(&item.name))
        .map(|item| {
            let command = lines[item.line + 1..=item.line + item.command_lines].join("\n");
            (item.name, command.trim().to_string())
        })
        .collect()
}

/// Linhas do comando que começa logo depois de `index`; zero se a linha seguinte estiver vazia,
/// for comentário ou não existir.
fn command_lines_after(lines: &[&str], index: usize) -> usize {
    let starts = lines
        .get(index + 1)
        .is_some_and(|line| has_text(line) && !line.trim_start().starts_with('#'));
    if !starts {
        return 0;
    }
    let mut count = 0;
    for line in &lines[index + 1..] {
        count += 1;
        if !line.trim_end().ends_with('\\') {
            break;
        }
    }
    count
}

/// Bloco com a saída de cada comando rotulado gravada também em `dir/<arquivo>`. O pipe para o
/// `tee` mantém a ordem da saída e, com o `pipefail`, o código de saída do comando; o trap dentro
/// do grupo registra o comando que falhou, já que fora dele o `$BASH_COMMAND` seria o `tee`.
fn labeled_block(block: &str, labels: &[VerifyLabel], dir: &Path) -> String {
    let mut lines: Vec<String> = block.lines().map(str::to_string).collect();
    for label in labels {
        if label.command_lines == 0 || label.name.is_empty() || !is_valid_evidence_name(&label.name)
        {
            continue;
        }
        let first = label.line + 1;
        let last = label.line + label.command_lines;
        let target = shell_quoted(&dir.join(&label.name).to_string_lossy());
        lines[first] = format!("{{ {VERIFY_TRAP}; {}", lines[first]);
        // O fechamento vai na linha seguinte para valer mesmo com um comentário no fim do comando.
        lines[last] = format!("{}\n}} 2>&1 | tee {target}", lines[last]);
    }
    lines.join("\n")
}

/// Texto entre aspas simples para o shell.
fn shell_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Comandos do primeiro bloco `bash` do texto.
pub(super) fn verify_block(text: &str) -> String {
    let mut inside = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        if !inside
            && line
                .strip_prefix("```bash")
                .is_some_and(|rest| rest.trim().is_empty())
        {
            inside = true;
        } else if inside
            && line
                .strip_prefix("```")
                .is_some_and(|rest| rest.trim().is_empty())
        {
            break;
        } else if inside {
            lines.push(line);
        }
    }
    trim_newlines(&lines.join("\n")).to_string()
}

// --- Execução de comandos ---

fn output_name(number: usize) -> String {
    format!("{number:02}.out")
}

fn diff_name(number: usize) -> String {
    format!("{number:02}.diff")
}

/// Cópia do diff aceito, preservada entre execuções da regressão para o documento de evidências.
pub fn accepted_diff_name(number: usize) -> String {
    format!("accepted-{number:02}.diff")
}

/// Remove só as saídas e os diffs da última regressão (`NN.out`, `NN.diff`), preservando os aceites.
fn clear_regression_outputs(dir: &Path) -> Result<()> {
    if !dir.is_dir() {
        fs::create_dir_all(dir)?;
        return Ok(());
    }
    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        let numbered = path.file_stem().is_some_and(|stem| {
            stem.to_string_lossy()
                .bytes()
                .all(|byte| byte.is_ascii_digit())
        });
        let output = path
            .extension()
            .is_some_and(|ext| ext == "out" || ext == "diff");
        if path.is_file() && numbered && output {
            fs::remove_file(&path)?;
        }
    }
    Ok(())
}

/// Um aceite de diferença de regressão, lido do arquivo `accepted`.
pub struct AcceptedRegression {
    pub number: usize,
    pub hash: String,
    pub date: String,
    pub command: String,
    pub decision: String,
    /// Código de saída aceito; `None` nas linhas antigas, que valem pelo hash.
    pub exit_code: Option<i32>,
}

impl AcceptedRegression {
    /// O aceite cobre a saída atual: pelo código de saída, quando gravado; senão, pelo hash da saída
    /// inteira (como foi gravado) ou da saída sem as linhas ignoradas.
    fn covers(&self, code: i32, output: &[u8], ignore: &[String]) -> bool {
        match self.exit_code {
            Some(accepted) => accepted == code,
            None => {
                self.hash == sha256_hex(output)
                    || self.hash == sha256_hex(&without_ignored(output, ignore))
            }
        }
    }
}

/// Aceites gravados em `dir/accepted`, na ordem do arquivo. O código de saída é o último campo,
/// opcional; numa linha antiga com tabulação na decisão, um último campo não numérico volta à decisão.
pub fn accepted_regressions(dir: &Path) -> Vec<AcceptedRegression> {
    fs::read_to_string(dir.join(ACCEPTED_FILE))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let mut fields = line.splitn(6, '\t');
            let number = fields.next()?.parse().ok()?;
            let hash = fields.next()?.to_string();
            let date = fields.next()?.to_string();
            let command = fields.next()?.to_string();
            let mut decision = fields.next()?.to_string();
            let exit_code = match fields.next() {
                None => None,
                Some(last) => match last.parse() {
                    Ok(code) => Some(code),
                    Err(_) => {
                        decision = format!("{decision}\t{last}");
                        None
                    }
                },
            };
            Some(AcceptedRegression {
                number,
                hash,
                date,
                command,
                decision,
                exit_code,
            })
        })
        .collect()
}

/// Aceite por comando; o mais recente de um número vale.
fn latest_acceptances(dir: &Path) -> HashMap<usize, AcceptedRegression> {
    accepted_regressions(dir)
        .into_iter()
        .map(|item| (item.number, item))
        .collect()
}

/// Linhas novas de uma saída que só cresceu: as duas primeiras linhas (`$ comando` e `exit: N`)
/// iguais e as linhas de antes presentes na saída atual, na mesma ordem. `None` quando algo de
/// antes sumiu, mudou ou trocou de ordem.
fn added_lines(expected: &[u8], current: &[u8]) -> Option<Vec<String>> {
    let expected = String::from_utf8_lossy(expected);
    let current = String::from_utf8_lossy(current);
    let before: Vec<&str> = expected.lines().collect();
    let after: Vec<&str> = current.lines().collect();
    if before.len() < 2 || after.len() < 2 || before[..2] != after[..2] {
        return None;
    }
    let mut pending = before[2..].iter().peekable();
    let mut added = Vec::new();
    for line in &after[2..] {
        if pending.peek() == Some(&line) {
            pending.next();
        } else {
            added.push(line.to_string());
        }
    }
    pending.peek().is_none().then_some(added)
}

/// A linha contém algum texto de alerta, sem diferenciar maiúsculas.
fn has_alert(line: &str, alerts: &[String]) -> bool {
    let line = line.to_lowercase();
    alerts
        .iter()
        .any(|alert| line.contains(&alert.to_lowercase()))
}

/// Saída sem as linhas que contêm algum dos trechos; sem trechos, a saída inteira.
fn without_ignored(output: &[u8], ignore: &[String]) -> Vec<u8> {
    if ignore.is_empty() {
        return output.to_vec();
    }
    output
        .split_inclusive(|byte| *byte == b'\n')
        .filter(|line| {
            let text = String::from_utf8_lossy(line);
            !ignore.iter().any(|snippet| text.contains(snippet.as_str()))
        })
        .flatten()
        .copied()
        .collect()
}

/// Código de saída gravado por `recorded_run` na segunda linha da saída (`exit: N`).
fn recorded_exit_code(output: &[u8]) -> Option<i32> {
    String::from_utf8_lossy(output)
        .lines()
        .nth(1)
        .and_then(|line| line.strip_prefix("exit: "))
        .and_then(|code| code.trim().parse().ok())
}

struct Acceptance {
    number: usize,
    line: String,
}

/// Confere os números de `--accept-regression` contra a última regressão e monta as linhas do
/// arquivo `accepted`, sem gravar nada.
fn regression_acceptances(
    dir: &Path,
    task: &str,
    list: &str,
    decision: &str,
) -> Result<Vec<Acceptance>> {
    let mut acceptances: Vec<Acceptance> = Vec::new();
    for item in list.split(',').map(str::trim) {
        let number: usize = match item.parse() {
            Ok(number) if number > 0 => number,
            _ => bail!("número inválido em --accept-regression: '{item}'"),
        };
        if acceptances.iter().any(|accepted| accepted.number == number) {
            continue;
        }
        if !dir.join(diff_name(number)).is_file() {
            bail!("o comando {number} não divergiu na última regressão de {task}; não há diferença a aceitar. Nada foi alterado");
        }
        let output = fs::read(dir.join(output_name(number))).map_err(|_| {
            anyhow!("não há saída gravada do comando {number} na última regressão de {task}. Nada foi alterado")
        })?;
        let first = String::from_utf8_lossy(&output)
            .lines()
            .next()
            .unwrap_or("")
            .to_string();
        let command = first.strip_prefix("$ ").unwrap_or(&first).to_string();
        let code = recorded_exit_code(&output).ok_or_else(|| {
            anyhow!(
                "a saída gravada do comando {number} não tem a linha 'exit: N'. Nada foi alterado"
            )
        })?;
        acceptances.push(Acceptance {
            number,
            line: format!(
                "{number}\t{}\t{}\t{}\t{}\t{code}\n",
                sha256_hex(&output),
                utc_now(),
                command.replace('\t', " "),
                decision.replace('\t', " ")
            ),
        });
    }
    Ok(acceptances)
}

/// Executa um comando com `bash -c` a partir de `dir` e devolve o código de saída e a saída, com
/// stdout e stderr juntos na ordem em que foram escritos.
fn shell_output(command: &str, dir: &Path) -> Result<(i32, Vec<u8>)> {
    shell_output_with(command, dir, &[])
}

/// Como `shell_output`, com variáveis de ambiente a mais.
fn shell_output_with(command: &str, dir: &Path, vars: &[(&str, &Path)]) -> Result<(i32, Vec<u8>)> {
    let (mut reader, writer) = std::io::pipe()?;
    let mut child = Command::new("bash")
        .arg("-c")
        .arg(command)
        .current_dir(dir)
        .envs(vars.iter().map(|(key, value)| (*key, *value)))
        .stdin(Stdio::null())
        .stdout(writer.try_clone()?)
        .stderr(writer)
        .spawn()
        .context("não foi possível executar o bash")?;
    let mut output = Vec::new();
    reader.read_to_end(&mut output)?;
    Ok((exit_code(child.wait()?), output))
}

/// Como `shell_output`, interrompendo o comando, com os processos que ele abriu, depois de
/// `seconds` segundos (0 sem limite): o código e a saída até ali, seguida de `interrompida após N s`.
fn run_with_timeout(script: &str, dir: &Path, seconds: u64) -> Result<(i32, Vec<u8>)> {
    if seconds == 0 {
        return shell_output(script, dir);
    }
    let (mut reader, writer) = std::io::pipe()?;
    let mut builder = Command::new("bash");
    builder
        .arg("-c")
        .arg(script)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(writer.try_clone()?)
        .stderr(writer);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        builder.process_group(0);
    }
    let mut child = builder
        .spawn()
        .context("não foi possível executar o bash")?;
    drop(builder);
    let reading = std::thread::spawn(move || {
        let mut output = Vec::new();
        let _ = reader.read_to_end(&mut output);
        output
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    let mut status = None;
    while std::time::Instant::now() < deadline {
        if let Some(done) = child.try_wait()? {
            status = Some(done);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let (code, interrupted) = match status {
        Some(done) => (exit_code(done), false),
        None => {
            stop_process_group(&mut child);
            child.wait()?;
            (TIMEOUT_EXIT, true)
        }
    };
    let mut output = reading.join().unwrap_or_default();
    if interrupted {
        if !output.is_empty() && !output.ends_with(b"\n") {
            output.push(b'\n');
        }
        output.extend_from_slice(format!("interrompida após {seconds} s\n").as_bytes());
    }
    Ok((code, output))
}

/// Como `recorded_run`, interrompendo o comando, com os processos que ele abriu, depois de
/// `seconds` segundos (0 sem limite): a saída até ali, seguida de `interrompida após N s`.
fn recorded_run_with_timeout(command: &str, dir: &Path, seconds: u64) -> Result<Vec<u8>> {
    if seconds == 0 {
        return Ok(recorded_run(command, dir)?.1);
    }
    let (code, output) = run_with_timeout(command, dir, seconds)?;
    let mut record = format!("$ {command}\nexit: {code}\n").into_bytes();
    record.extend(output);
    Ok(record)
}

/// Encerra o grupo de processos do comando: TERM, e KILL no que sobrar.
#[cfg(unix)]
fn stop_process_group(child: &mut std::process::Child) {
    let group = format!("-{}", child.id());
    let signal = |name: &str| {
        let _ = Command::new("kill")
            .args([name, "--", &group])
            .stderr(Stdio::null())
            .status();
    };
    signal("-TERM");
    for _ in 0..20 {
        if matches!(child.try_wait(), Ok(Some(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    signal("-KILL");
}

#[cfg(not(unix))]
fn stop_process_group(child: &mut std::process::Child) {
    let _ = child.kill();
}

/// Saída gravada no ensaio para o comando, quando a chave é a da árvore atual e o arquivo existe.
fn rehearsed_output(
    dir: &Path,
    record: &Record,
    tree: &str,
    kind: &str,
    name: &str,
    command: &str,
) -> Option<(i32, Vec<u8>)> {
    let saved = record.find(kind, name, command)?;
    if saved.key != evidence_reuse::reuse_key(command, tree) {
        return None;
    }
    let bytes = fs::read(dir.join(&saved.file)).ok()?;
    Some((saved.exit_code, bytes))
}

/// Executa um comando e devolve o código de saída e o registro no formato do baseline: o comando, o
/// código de saída e a saída.
fn recorded_run(command: &str, dir: &Path) -> Result<(i32, Vec<u8>)> {
    let (code, output) = shell_output(command, dir)?;
    let mut record = format!("$ {command}\nexit: {code}\n").into_bytes();
    record.extend(output);
    Ok((code, record))
}

#[cfg(unix)]
fn exit_code(status: ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .unwrap_or(1)
}

#[cfg(not(unix))]
fn exit_code(status: ExitStatus) -> i32 {
    status.code().unwrap_or(1)
}

/// Últimas `count` linhas da saída, recuadas em quatro espaços.
fn indented_tail(output: &[u8], count: usize) -> String {
    let text = String::from_utf8_lossy(output);
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    lines[lines.len().saturating_sub(count)..]
        .iter()
        .map(|line| format!("    {line}"))
        .collect()
}

struct PersistSettings {
    dir: String,
    readme: String,
    max_mb: f64,
}

impl PersistSettings {
    fn target(&self, root: &Path, spec: &str, task: &str) -> PathBuf {
        root.join(self.dir.replace("<SPEC>", spec).replace("<TASK>", task))
    }
}

struct PersistOptions {
    redact: Vec<String>,
    exclude: Vec<String>,
    accept: Vec<String>,
    reviewed: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PersistDecision {
    Redact,
    Exclude,
    Accept,
}

enum PersistCopy {
    Text {
        content: String,
        note: Option<&'static str>,
    },
    Binary(Vec<u8>),
    Excluded,
    Large {
        size: u64,
        hash: String,
        origin: String,
    },
}

/// Resultado da geração das evidências de uma tarefa.
struct Generated {
    same: Vec<(String, String)>,
    missing: String,
    failed: String,
    kept: Vec<String>,
    changed: Vec<String>,
    reused_at: Option<String>,
}

/// Evidências do texto de "Evidências" com os subitens de cada uma.
pub(crate) fn parse_evidence_entries(text: &str, from_verify: &str) -> Vec<EvidenceEntry> {
    let mut entries: Vec<EvidenceEntry> = Vec::new();
    for line in text.lines().filter(|line| has_text(line)) {
        if let Some((field, value)) = evidence_subitem(line) {
            if let Some(entry) = entries.last_mut() {
                entry.fields.insert(field.to_string(), value.to_string());
            }
        } else if let Some(name) = verify_evidence_name(line, from_verify) {
            entries.push(EvidenceEntry {
                name: name.to_string(),
                kind: from_verify.to_string(),
                rest: String::new(),
                fields: HashMap::new(),
            });
        } else if let Some((name, kind, rest)) = evidence_item(line) {
            entries.push(EvidenceEntry {
                name: name.to_string(),
                kind: kind.to_string(),
                rest: rest.to_string(),
                fields: HashMap::new(),
            });
        }
    }
    entries
}

/// Quais subitens a busca olha: o `Trecho` e a `Falha` na saída nova, ou só a `Falha` na saída
/// gravada antes da mudança.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Which {
    TrechoAndFalha,
    FalhaOnly,
}

const BINARY_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "mp4", "webm"];
const VIDEO_EXTENSION: &str = "mov";

fn is_searchable_file(name: &str) -> bool {
    let extension = Path::new(name)
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    extension != VIDEO_EXTENSION && !BINARY_EXTENSIONS.contains(&extension.as_str())
}

/// Linhas de aviso da busca do `Trecho` e da `Falha` no texto de cada evidência de `dir`. Prints,
/// binários e arquivos ausentes ficam de fora; nunca recusa.
pub(crate) fn snippet_warnings(
    entries: &[EvidenceEntry],
    dir: &Path,
    which: Which,
    print: &str,
) -> Vec<String> {
    let mut lines = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let Ok(log) = fs::read_to_string(dir.join(&entry.name)) else {
            continue;
        };
        if entry.kind == print || !is_searchable_file(&entry.name) {
            continue;
        }
        let mut found = Vec::new();
        for (field, is_trecho) in [("Trecho", true), ("Falha", false)] {
            if is_trecho && which == Which::FalhaOnly {
                continue;
            }
            for text in entry
                .fields
                .get(field)
                .map(|v| snippets_of(v))
                .unwrap_or_default()
            {
                let reason = unsearchable(&text);
                let matches = !find_lines(&log, &text).is_empty();
                if !reason.is_empty() {
                    if which == Which::TrechoAndFalha {
                        found.push(format!("- {field} não dá para buscar: `{text}` ({reason})"));
                    }
                } else if is_trecho && !matches {
                    found.push(match containing_line(&log, &text) {
                        Some((index, line)) => {
                            let shown: String = line.chars().take(80).collect();
                            format!("- Trecho não apareceu: `{text}`; aparece só dentro de um texto maior na linha {} (`{shown}`); use `{text}...` ou o texto com o valor", index + 1)
                        }
                        None => format!("- Trecho não apareceu: `{text}`"),
                    });
                } else if !is_trecho && matches {
                    found.push(match which {
                        Which::TrechoAndFalha => format!("- Falha apareceu: `{text}`"),
                        Which::FalhaOnly => format!("- `{text}`"),
                    });
                }
            }
        }
        if found.is_empty() {
            continue;
        }
        lines.push(match which {
            Which::TrechoAndFalha => {
                format!("Trecho e Falha de {} {}:", evidence_id(index), entry.name)
            }
            Which::FalhaOnly => format!(
                "Falha que já aparece no baseline de {} {}:",
                evidence_id(index),
                entry.name
            ),
        });
        lines.extend(found);
    }
    lines
}

/// O `=` ou `:` em que um texto buscável termina, quando o valor viria depois dele.
fn value_expected_after(text: &str) -> Option<char> {
    if !unsearchable(text).is_empty() {
        return None;
    }
    text.trim_end()
        .chars()
        .next_back()
        .filter(|c| matches!(c, '=' | ':'))
}

/// Erros e avisos da `Falha` de cada evidência: o texto que já está no `Trecho` recusa; a condição
/// sobre o valor só avisa.
pub(crate) fn falha_problems(entries: &[EvidenceEntry]) -> (Vec<String>, Vec<String>) {
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    for (index, entry) in entries.iter().enumerate() {
        let trecho = entry.fields.get("Trecho").map_or("", String::as_str);
        let falha = entry.fields.get("Falha").map_or("", String::as_str);
        let id = format!("{} {}", evidence_id(index), entry.name);
        for text in snippets_of(trecho) {
            if let Some(end) = value_expected_after(&text) {
                errors.push(format!("{id}: o Trecho cita `{text}`, que termina em '{end}'; a busca exige palavra inteira e não acha o texto seguido de um valor; use `{text}...` ou o texto com o valor"));
            }
        }
        for text in snippets_of(falha) {
            if !unsearchable(&text).is_empty() {
                continue;
            }
            if let Some(end) = value_expected_after(&text) {
                errors.push(format!("{id}: a Falha cita `{text}`, que termina em '{end}' e nunca acusaria; escreva entre crases o valor errado literal"));
                continue;
            }
            if let Some(excerpt) = excerpt_holding(trecho, &text) {
                errors.push(format!("{id}: a Falha cita `{text}`, que está no Trecho (`{excerpt}`); o Trecho passando faz a Falha sempre acusar"));
            } else if let Some(word) = condition_near(falha, &text) {
                warnings.push(format!("{id}: a Falha tem condição junto de `{text}` (\"{word}\"); escreva entre crases o valor errado literal ou deixe a condição fora das crases"));
            }
        }
    }
    (errors, warnings)
}

pub(crate) struct EvidenceEntry {
    name: String,
    kind: String,
    rest: String,
    fields: HashMap<String, String>,
}

/// Decisões do usuário por arquivo; um arquivo desconhecido ou com duas decisões é recusado.
fn persist_decisions<'a>(
    options: &'a PersistOptions,
    files: &[String],
) -> Result<HashMap<&'a str, PersistDecision>> {
    let mut decisions = HashMap::new();
    for (names, decision) in [
        (&options.redact, PersistDecision::Redact),
        (&options.exclude, PersistDecision::Exclude),
        (&options.accept, PersistDecision::Accept),
    ] {
        for name in names {
            if !files.contains(name) {
                bail!("arquivo '{name}' não está entre as evidências da tarefa");
            }
            if decisions.insert(name.as_str(), decision).is_some() {
                bail!("o arquivo '{name}' tem mais de uma decisão");
            }
        }
    }
    Ok(decisions)
}

/// Revisões de binários (`arquivo=agente` ou `arquivo=usuário`).
fn persist_reviews<'a>(
    reviewed: &'a [String],
    files: &[String],
) -> Result<HashMap<&'a str, &'a str>> {
    let mut reviews = HashMap::new();
    for item in reviewed {
        let Some((name, who)) = item.split_once('=') else {
            bail!("revisão fora do formato: '{item}' (use <arquivo>=<agente|usuário>)");
        };
        if !REVIEWERS.contains(&who) {
            bail!("revisão com revisor inválido: '{who}' (use agente ou usuário)");
        }
        if !files.iter().any(|file| file == name) {
            bail!("arquivo '{name}' não está entre as evidências da tarefa");
        }
        reviews.insert(name, who);
    }
    Ok(reviews)
}

/// Arquivos de `dir`, recursivamente, com o caminho relativo a `base`, em ordem.
fn relative_files(base: &Path, dir: &Path) -> Result<Vec<String>> {
    let mut found = Vec::new();
    if !dir.is_dir() {
        return Ok(found);
    }
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in fs::read_dir(&current)?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if let Ok(relative) = path.strip_prefix(base) {
                found.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found.sort();
    Ok(found)
}

fn relative_to(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

/// Conteúdo de texto: UTF-8 sem byte nulo.
fn text_content(bytes: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(bytes).ok()?;
    (!text.contains('\0')).then_some(text)
}

/// Troca `/Users/<usuário>` e `/home/<usuário>` por `~`.
fn home_to_tilde(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    'scan: while !rest.is_empty() {
        for prefix in ["/Users/", "/home/"] {
            if let Some(after) = rest.strip_prefix(prefix) {
                let boundary = out
                    .chars()
                    .last()
                    .is_none_or(|c| !(c.is_alphanumeric() || "_.-/~".contains(c)));
                let user_len = after
                    .find(|c: char| c == '/' || c.is_whitespace() || "\"'`:),;".contains(c))
                    .unwrap_or(after.len());
                if boundary && user_len > 0 {
                    out.push('~');
                    rest = &after[user_len..];
                    continue 'scan;
                }
            }
        }
        let ch = rest.chars().next().unwrap_or_default();
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SensitiveKind {
    Secret,
    Ip,
    Email,
    Cpf,
}

impl SensitiveKind {
    fn label(self) -> &'static str {
        match self {
            SensitiveKind::Secret => "segredo",
            SensitiveKind::Ip => "IP",
            SensitiveKind::Email => "e-mail",
            SensitiveKind::Cpf => "CPF",
        }
    }
}

#[derive(Debug)]
struct SensitiveSpan {
    line: usize,
    /// Posição em bytes no texto inteiro.
    start: usize,
    end: usize,
    kind: SensitiveKind,
}

const SECRET_PREFIXES: [&str; 11] = [
    "sk-",
    "sk_live_",
    "ghp_",
    "gho_",
    "ghs_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "AIza",
];
const SECRET_KEYS: [&str; 8] = [
    "password", "passwd", "senha", "secret", "api_key", "apikey", "api-key", "token",
];

/// Trechos com segredo, IP (exceto loopback e 0.0.0.0), e-mail ou CPF.
fn sensitive_spans(text: &str) -> Vec<SensitiveSpan> {
    let mut spans = Vec::new();
    let mut offset = 0;
    for (index, line) in text.split_inclusive('\n').enumerate() {
        let words = words_of(line);
        for (position, &(start, word)) in words.iter().enumerate() {
            let previous = position
                .checked_sub(1)
                .map(|p| words[p].1.to_ascii_lowercase());
            let key_value = word
                .split_once(['=', ':'])
                .filter(|(key, value)| is_secret_key(key) && value.len() >= 6);
            let kind = if is_secret_token(word)
                || previous.as_deref() == Some("bearer") && word.len() >= 8
                || previous
                    .as_deref()
                    .is_some_and(|key| key.strip_suffix([':', '=']).is_some_and(is_secret_key))
                    && word.len() >= 6
            {
                Some((start, word.len(), SensitiveKind::Secret))
            } else if let Some((key, value)) = key_value {
                Some((start + key.len() + 1, value.len(), SensitiveKind::Secret))
            } else if is_email(word) {
                Some((start, word.len(), SensitiveKind::Email))
            } else if is_cpf(word) {
                Some((start, word.len(), SensitiveKind::Cpf))
            } else {
                ip_in(word).map(|(at, len)| (start + at, len, SensitiveKind::Ip))
            };
            if let Some((start, len, kind)) = kind {
                spans.push(SensitiveSpan {
                    line: index + 1,
                    start: offset + start,
                    end: offset + start + len,
                    kind,
                });
            }
        }
        offset += line.len();
    }
    spans
}

/// Palavras da linha, sem pontuação nas pontas, com a posição em bytes.
fn words_of(line: &str) -> Vec<(usize, &str)> {
    let mut words = Vec::new();
    let mut start = None;
    for (index, ch) in line.char_indices().chain([(line.len(), ' ')]) {
        if ch.is_whitespace() {
            if let Some(begin) = start.take() {
                let raw: &str = &line[begin..index];
                let trimmed = raw.trim_start_matches(['"', '\'', '`', '(', '[', '<']);
                let lead = raw.len() - trimmed.len();
                let trimmed =
                    trimmed.trim_end_matches(['"', '\'', '`', ')', ']', '>', ',', ';', '.']);
                if !trimmed.is_empty() {
                    words.push((begin + lead, trimmed));
                }
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }
    words
}

fn is_secret_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    SECRET_KEYS.iter().any(|name| key.ends_with(name))
}

fn is_secret_token(word: &str) -> bool {
    SECRET_PREFIXES.iter().any(|prefix| {
        word.strip_prefix(prefix).is_some_and(|rest| {
            rest.len() >= 16
                && rest
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
    })
}

fn is_email(word: &str) -> bool {
    let Some((local, domain)) = word.split_once('@') else {
        return false;
    };
    let valid = |c: char| c.is_ascii_alphanumeric() || "._%+-".contains(c);
    !local.is_empty()
        && local.chars().all(valid)
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

fn is_cpf(word: &str) -> bool {
    let bytes = word.as_bytes();
    bytes.len() == 14
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            3 | 7 => *byte == b'.',
            11 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}

/// IPv4 na palavra (aceita porta e máscara depois), exceto loopback e 0.0.0.0.
fn ip_in(word: &str) -> Option<(usize, usize)> {
    let candidate = word.split([':', '/']).next()?;
    let octets: Vec<&str> = candidate.split('.').collect();
    let valid = octets.len() == 4
        && octets.iter().all(|octet| {
            !octet.is_empty()
                && octet.len() <= 3
                && octet.chars().all(|c| c.is_ascii_digit())
                && octet.parse::<u16>().is_ok_and(|value| value <= 255)
        });
    let excluded = candidate.starts_with("127.") || candidate == "0.0.0.0";
    (valid && !excluded).then_some((0, candidate.len()))
}

fn redact_spans(text: &str, spans: &[SensitiveSpan]) -> String {
    let mut sorted: Vec<&SensitiveSpan> = spans.iter().collect();
    sorted.sort_by_key(|span| span.start);
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    for span in sorted {
        if span.start < cursor {
            continue;
        }
        out.push_str(&text[cursor..span.start]);
        out.push_str("[REDIGIDO]");
        cursor = span.end;
    }
    out.push_str(&text[cursor..]);
    out
}

fn strip_leading_comment(template: &str) -> &str {
    if let Some(rest) = template.strip_prefix("<!--") {
        if let Some(end) = rest.find("-->") {
            return rest[end + 3..].trim_start_matches('\n');
        }
    }
    template
}

/// Substitui as variáveis conhecidas numa passada só; as desconhecidas ficam no texto.
fn render_known(template: &str, values: &HashMap<&str, String>) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("#{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find('}') {
            Some(end) if values.contains_key(&after[..end]) => {
                out.push_str(&values[&after[..end]]);
                rest = &after[end + 1..];
            }
            _ => {
                out.push_str("#{");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Valor já preenchido de um campo da entrada `## <nome>` do guia anterior.
fn previous_value(guide: &str, name: &str, label: &str) -> Option<String> {
    let heading = format!("## {name}");
    let mut inside = false;
    for line in guide.lines() {
        if line.starts_with("## ") {
            inside = line == heading;
        } else if inside {
            if let Some(value) = line.strip_prefix(label) {
                let filled = !value.trim().is_empty() && template_leftovers(value).is_empty();
                return filled.then(|| value.to_string());
            }
        }
    }
    None
}

fn previous_review_done(guide: &str, name: &str) -> bool {
    previous_value(guide, name, PERSIST_REVIEW_LABEL).is_some()
}

fn human_size(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_048_576.0)
}

/// Saída completa do `diff` entre o baseline e a nova saída.
fn diff_output(previous: &Path, current: &Path) -> Vec<u8> {
    Command::new("diff")
        .arg(previous)
        .arg(current)
        .output()
        .map(|output| output.stdout)
        .unwrap_or_default()
}

/// Linhas 2 a 12 do `diff` entre o baseline e a nova saída, recuadas em quatro espaços.
fn diff_excerpt(previous: &Path, current: &Path) -> String {
    let output = Command::new("diff")
        .arg(previous)
        .arg(current)
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default();
    output
        .lines()
        .skip(1)
        .take(11)
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

// --- Data ---

/// Data e hora UTC atuais no formato `AAAA-MM-DDTHH:MM:SSZ`.
fn utc_now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let (year, month, day) = civil_from_days((seconds / 86_400) as i64);
    let time = seconds % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        time / 3_600,
        time % 3_600 / 60,
        time % 60
    )
}

/// Data civil de um número de dias desde 1970-01-01 (algoritmo de Howard Hinnant).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = (if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    }) as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_match_known_days() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_727), (2026, 10, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }

    #[test]
    fn wave_status_follows_the_task_statuses() {
        let status = Statuses {
            pending: "pending".into(),
            approved: "approved".into(),
            queued: "queued".into(),
            in_progress: "in_progress".into(),
            awaiting_review: "awaiting_review".into(),
            executed: "executed".into(),
            validating: "validating".into(),
            blocked: "blocked".into(),
            done: "done".into(),
        };
        let of = |list: &[&str]| {
            let list: Vec<String> = list.iter().map(|s| s.to_string()).collect();
            wave_status(&list, &status)
        };
        assert_eq!(of(&["done", "done"]), "done");
        assert_eq!(of(&["done", "blocked", "pending"]), "blocked");
        assert_eq!(of(&["approved", "in_progress"]), "in_progress");
        assert_eq!(of(&["approved", "validating"]), "in_progress");
        assert_eq!(of(&["approved", "executed"]), "in_progress");
        assert_eq!(of(&["approved", "queued"]), "in_progress");
        assert_eq!(of(&["approved", "awaiting_review"]), "in_progress");
        assert_eq!(of(&["done", "pending"]), "in_progress");
        assert_eq!(of(&["approved", "approved"]), "approved");
        assert_eq!(of(&["approved", "pending"]), "pending");
        assert_eq!(of(&["pending", "pending"]), "pending");
    }

    #[test]
    fn spec_ids_need_uppercase_prefix_and_number() {
        assert!(is_spec_id("SPEC-005"));
        assert!(!is_spec_id("../SPEC-005"));
        assert!(!is_spec_id("spec-005"));
        assert!(!is_spec_id("SPEC-"));
        assert!(!is_spec_id("SPEC-1-2"));
    }

    #[test]
    fn change_items_require_path_and_lowercase_action() {
        let text = "- `a.rs` (criar): novo\n- `b.rs` (Alterar): x\n- b.rs (alterar): x\n- `c.rs` (remover)";
        assert_eq!(
            change_items(text),
            vec![
                ("criar".to_string(), "a.rs".to_string()),
                ("remover".to_string(), "c.rs".to_string())
            ]
        );
    }

    #[test]
    fn baseline_items_and_commands() {
        assert!(is_baseline_item("- `true`"));
        assert!(!is_baseline_item("- `a` b"));
        assert!(!is_baseline_item("- ``"));
        assert_eq!(baseline_command("- `echo `x``"), Some("echo `x`"));
        assert_eq!(baseline_command("- ``"), None);
        assert_eq!(
            expected_change("- `wc -l` (muda): passa de 5 para 6"),
            Some(("wc -l", "passa de 5 para 6"))
        );
        assert_eq!(expected_change("- `wc -l` (muda)"), Some(("wc -l", "")));
        assert_eq!(expected_change("- `wc -l` (muda) x"), None);
        assert_eq!(baseline_command("- `wc -l` (muda): motivo"), Some("wc -l"));
    }

    #[test]
    fn evidence_items_follow_the_formats() {
        assert!(is_automatic_evidence(
            "- `a.txt` (automática): `ls`",
            "automática"
        ));
        assert!(!is_automatic_evidence(
            "- `a.txt` (automática): ls",
            "automática"
        ));
        assert!(is_manual_evidence("- `a.png` (manual): print", "manual"));
        assert!(!is_manual_evidence("- `a.png` (manual):  print", "manual"));
        assert_eq!(evidence_item("- `a` (x): resto"), Some(("a", "x", "resto")));
        assert_eq!(evidence_item("- `a` (): resto"), None);
    }

    #[test]
    fn checkboxes_and_quotes() {
        assert!(is_checkbox("- [ ] critério"));
        assert!(is_checkbox("- [x] critério"));
        assert!(!is_checkbox("- [ ]  critério"));
        assert_eq!(quoted("  > Como comprovar: x"), Some("Como comprovar: x"));
        assert_eq!(quoted("> sem recuo"), None);
    }

    #[test]
    fn rows_are_inserted_after_the_section_table() {
        let content = "## A\n\n| # |\n|---|\n| 1 |\n\n## B\n| x |\n";
        assert_eq!(
            insert_table_row(content, "## A", "| 2 |", false).unwrap(),
            "## A\n\n| # |\n|---|\n| 1 |\n| 2 |\n\n## B\n| x |\n"
        );
        assert_eq!(
            insert_table_row("## A\n\ntexto\n", "## A", "| 1 |", false),
            None
        );
        assert_eq!(
            insert_table_row("## A\n", "## A", "| 1 |", true).unwrap(),
            "## A\n| 1 |\n"
        );
    }

    #[test]
    fn summaries_are_trimmed_and_single_line() {
        assert_eq!(clean_summary("  ajuste  ").unwrap(), "ajuste");
        assert!(clean_summary(" \n ").is_err());
        assert!(clean_summary("a\nb").is_err());
    }

    #[test]
    fn hunk_headers_give_the_new_start_line() {
        assert_eq!(hunk_start("@@ -3,2 +5,4 @@ x"), Some(5));
        assert_eq!(hunk_start("@@ -3 +7 @@"), Some(7));
        assert_eq!(hunk_start("+linha"), None);
    }

    #[test]
    fn tails_keep_the_last_lines_indented() {
        assert_eq!(indented_tail(b"a\nb\nc\n", 2), "    b\n    c\n");
        assert_eq!(indented_tail(b"", 5), "");
    }

    #[test]
    fn verify_block_takes_the_first_bash_block() {
        let text = "texto\n```bash\ntrue\nfalse\n```\n```bash\nnao\n```";
        assert_eq!(verify_block(text), "true\nfalse");
        assert_eq!(verify_block("sem bloco"), "");
    }
}
