//! `vostok task subtask`: mostra as subtarefas e só muda o estado de cada uma quando a prova rodada
//! pela CLI vale (SPEC-116, RF-03 a RF-08).

mod checks;
pub mod definition;
pub(crate) mod gate;
pub(crate) mod out;
mod run;
pub(crate) mod status;
pub mod store;
mod verdict;

use std::path::PathBuf;

use anyhow::{anyhow, bail, Result};
use clap::{Args, Subcommand};

use crate::commands::cycle::outcome::StopKind;
use crate::commands::loops::subtask as loops;
use crate::commands::short_output::relative;
use crate::commands::task::{status_of, utc_now, Tasks};
use crate::harness::Harness;
use definition::{Proof, Subtask};
use out::{Ids, Report};
use run::Ran;
use status::TaskStage;
use store::{Progress, Record, Status};
use verdict::{Refusal, Verdict};

const RECORD_STEP: &str = "subtarefa";
const RECORD_RESULT: &str = "feita";
const EXECUTE: &str = "execute: ";

#[derive(Debug, Args)]
pub struct SubtaskArgs {
    #[arg(value_name = "SPEC_ID")]
    spec_id: String,
    #[arg(value_name = "TASK_ID")]
    task_id: String,
    /// Subtarefa da lista, como SUB-02.
    #[arg(value_name = "SUB_ID")]
    subtask_id: Option<String>,
    #[arg(long)]
    json: bool,
}

/// Subcomandos de `vostok task subtask`.
#[derive(Debug, Subcommand)]
pub enum SubtaskCommand {
    /// Mostra o estado de cada subtarefa e o próximo comando.
    Show(SubtaskArgs),
    /// Roda o teste da próxima subtarefa antes do código e grava a falha quando ela é do próprio teste.
    Red(SubtaskArgs),
    /// Roda o mesmo teste depois do código e, quando ele passa, marca a subtarefa como feita.
    Green(SubtaskArgs),
}

/// A prova roda antes ou depois do código.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Moment {
    Before,
    After,
}

impl Moment {
    fn verb(self) -> &'static str {
        match self {
            Moment::Before => "red",
            Moment::After => "green",
        }
    }
}

pub(crate) fn run(command: SubtaskCommand) -> Result<()> {
    match command {
        SubtaskCommand::Show(args) => Scene::open(&args)?.show(),
        SubtaskCommand::Red(args) => Scene::open(&args)?.prove(Moment::Before),
        SubtaskCommand::Green(args) => Scene::open(&args)?.prove(Moment::After),
    }
}

struct Scene<'a> {
    tasks: Tasks,
    file: PathBuf,
    ids: Ids,
    args: &'a SubtaskArgs,
}

/// O que impede a tarefa de ser trabalhada agora e o que fazer.
struct Obstacle {
    problem: String,
    fix: String,
}

impl<'a> Scene<'a> {
    fn open(args: &'a SubtaskArgs) -> Result<Self> {
        let tasks = Tasks::new(Harness::from_current_dir()?)?;
        let file = tasks.find_task(&args.spec_id, &args.task_id)?;
        Ok(Self {
            tasks,
            file,
            ids: Ids::new(&args.spec_id, &args.task_id),
            args,
        })
    }

    fn show(&self) -> Result<()> {
        let items = store::load(&self.file)?;
        let only = self.shown_position(&items)?;
        let next = match self.obstacle()? {
            Some(found) => found.fix.trim_start_matches(EXECUTE).to_string(),
            None if items.is_empty() => "seguir os passos do roteiro".to_string(),
            None => out::next_step(&items, &self.ids),
        };
        let report = Report {
            ids: &self.ids,
            items: &items,
            only,
            stop: None,
            next,
            task: TaskStage::read(&self.tasks, &self.file),
        };
        if !self.args.json {
            if items.is_empty() {
                println!("A tarefa {} não tem subtarefas.", self.ids.shown);
            } else {
                report.print_table();
            }
        }
        report.finish(self.args.json)
    }

    fn shown_position(&self, items: &[Progress]) -> Result<Option<usize>> {
        let Some(wanted) = &self.args.subtask_id else {
            return Ok(None);
        };
        let found = items.iter().position(|item| item.subtask.id == *wanted);
        found.map(Some).ok_or_else(|| {
            anyhow!(
                "{wanted} não existe em {}; veja a lista: {}",
                self.ids.shown,
                self.ids.command("show")
            )
        })
    }

    fn prove(&self, moment: Moment) -> Result<()> {
        let items = store::load(&self.file)?;
        if items.is_empty() {
            bail!(
                "a tarefa {} não tem subtarefas; siga os passos do roteiro",
                self.ids.shown
            );
        }
        if let Some(found) = self.obstacle()? {
            bail!("{}; {}", found.problem, found.fix);
        }
        let item = self.target(&items, moment)?;
        let root = self.tasks.project_root()?;
        let files = test_files(&item.subtask);
        let missing = run::missing_files(&root, files);
        if !missing.is_empty() {
            bail!(
                "o arquivo do teste não existe: {}; crie o teste ou ajuste 'Arquivos do teste'",
                missing.join(", ")
            );
        }
        let hash = match files {
            [] => None,
            files => Some(run::digest(&root, files)?),
        };
        let proof = &item.subtask.proof;
        let ran = run::execute(&root, proof.command())?;
        let mut current = self.unchanged_since(item)?;
        let verdict = match moment {
            Moment::Before => verdict::before(proof, &ran),
            Moment::After => verdict::after(&ran),
        };
        match verdict {
            Verdict::Accepted => self.accept(&mut current, moment, &ran, hash),
            Verdict::Refused(refusal) => self.refuse(&current, moment, &ran, &refusal),
        }
    }

    /// A subtarefa da vez, com o estado que o comando pede.
    fn target<'i>(&self, items: &'i [Progress], moment: Moment) -> Result<&'i Progress> {
        let Some(item) = store::next(items) else {
            bail!(
                "todas as subtarefas de {} estão feitas; execute: vostok task check {}",
                self.ids.shown,
                self.ids.args
            );
        };
        let id = &item.subtask.id;
        if let Some(wanted) = self.args.subtask_id.as_ref().filter(|wanted| *wanted != id) {
            let problem = match items.iter().find(|item| item.subtask.id == *wanted) {
                None => "não existe",
                Some(found) if found.record.status == Status::Done => "já está feita",
                Some(_) => "não é a próxima",
            };
            bail!(
                "{wanted} {problem}; a próxima é a {id}: {}",
                self.ids.command(moment.verb())
            );
        }
        if moment == Moment::After && item.record.status != Status::Red {
            bail!(
                "a falha da {id} ainda não foi confirmada; execute: {}",
                self.ids.command("red")
            );
        }
        Ok(item)
    }

    fn obstacle(&self) -> Result<Option<Obstacle>> {
        let Ids { shown, args, .. } = &self.ids;
        let status = status_of(&self.file);
        let found = |problem: String, fix: String| Ok(Some(Obstacle { problem, fix }));
        if status != self.tasks.status.in_progress {
            let problem = format!("a tarefa {shown} está com status '{status}'");
            return found(problem, self.way_to_run(&status));
        }
        if !self.tasks.has_baseline(&self.file)? {
            let problem = format!("o baseline de {shown} não foi coletado");
            return found(problem, format!("{EXECUTE}vostok task baseline {args}"));
        }
        if !self.tasks.hash_is_current(&self.file)? {
            let problem = format!("a tarefa {shown} tem edição sem registro");
            let fix = format!("{EXECUTE}vostok task adjust record-manual {args}");
            return found(problem, fix);
        }
        Ok(None)
    }

    /// O que leva a tarefa do status dela até a execução.
    fn way_to_run(&self, status: &str) -> String {
        let known = &self.tasks.status;
        let args = &self.ids.args;
        if status == known.approved {
            return format!("{EXECUTE}vostok task start {args}");
        }
        if status == known.queued {
            return format!("{EXECUTE}vostok task begin {args}");
        }
        if status == known.blocked {
            return format!("com a decisão do usuário, {EXECUTE}vostok task resume {args}");
        }
        if status == known.pending {
            return "peça a aprovação ao usuário (skill approve-task)".to_string();
        }
        if [&known.executed, &known.validating, &known.awaiting_review]
            .iter()
            .any(|one| *one == status)
        {
            return "reabra-a com um ajuste (skill adjust-task)".to_string();
        }
        "nada a fazer".to_string()
    }

    /// Relê o estado: outro comando ou um ajuste pode ter mudado a subtarefa durante a prova.
    fn unchanged_since(&self, before: &Progress) -> Result<Current> {
        let items = store::load(&self.file)?;
        let same = items.iter().position(|item| item.record == before.record);
        let index = same.ok_or_else(|| {
            anyhow!(
                "a {} mudou durante a execução; nada foi gravado; rode de novo",
                before.subtask.id
            )
        })?;
        Ok(Current { items, index })
    }

    fn accept(
        &self,
        current: &mut Current,
        moment: Moment,
        ran: &Ran,
        hash: Option<String>,
    ) -> Result<()> {
        let item = &mut current.items[current.index];
        let name = match moment {
            Moment::Before => run::BEFORE,
            Moment::After => run::AFTER,
        };
        run::save_output(&self.file, &item.record.definition, name, &ran.output)?;
        item.record = match moment {
            Moment::Before => failed_before(&item.record, ran.code, hash),
            Moment::After => passed_after(&item.record, ran.code, hash),
        };
        store::save(&self.file, &current.items)?;
        let item = current.item();
        loops::settled(&self.tasks.harness, self.ids.of(&item.subtask.id));
        if moment == Moment::After {
            let detail = format!("{}: {}", item.subtask.id, item.subtask.title);
            self.tasks
                .append_record_row(&self.file, RECORD_STEP, RECORD_RESULT, &detail)?;
        }
        if !self.args.json {
            println!("{}", self.headline(item, &accepted_text(item, moment)));
            if moment == Moment::After && item.record.test_changed {
                println!("Aviso: o arquivo do teste mudou depois da falha confirmada");
            }
            println!("{}", out::count_line(&current.items));
        }
        self.finish(current, None, out::next_step(&current.items, &self.ids))
    }

    /// Prova que rodou e não serve: guarda a saída à parte e não muda o estado.
    fn refuse(
        &self,
        current: &Current,
        moment: Moment,
        ran: &Ran,
        refusal: &Refusal,
    ) -> Result<()> {
        let item = current.item();
        let path = run::save_output(
            &self.file,
            &item.record.definition,
            run::REFUSED,
            &ran.output,
        )?;
        if !self.args.json {
            println!("{}", self.headline(item, &refusal.summary));
            if let Some(detail) = &refusal.detail {
                println!("{detail}");
            }
            print!("{}", out::tail(&ran.output));
            let root = self.tasks.project_root()?;
            println!("Saída completa: {}", relative(&path, &root));
        }
        let command = self.ids.command(moment.verb());
        let id = &item.subtask.id;
        let harness = &self.tasks.harness;
        let repeated = loops::refused(harness, self.ids.of(id), &item.record.definition);
        let Some(repeated) = repeated else {
            let next = format!("{} {command}", refusal.fix);
            return self.finish(current, Some((StopKind::Agent, refusal.reason)), next);
        };
        if !self.args.json {
            print!("{}", repeated.block);
        }
        let (reason, next) = out::repeated_texts(id, &repeated, &command);
        self.finish(current, Some((StopKind::User, &reason)), next)
    }

    fn headline(&self, item: &Progress, text: &str) -> String {
        format!("{}, {}: {text}", self.ids.shown, item.subtask.id)
    }

    fn finish(
        &self,
        current: &Current,
        stop: Option<(StopKind, &str)>,
        next: String,
    ) -> Result<()> {
        let report = Report {
            ids: &self.ids,
            items: &current.items,
            only: None,
            stop,
            next,
            task: TaskStage::read(&self.tasks, &self.file),
        };
        report.finish(self.args.json)
    }
}

/// O estado relido depois da prova e a posição da subtarefa provada.
struct Current {
    items: Vec<Progress>,
    index: usize,
}

impl Current {
    fn item(&self) -> &Progress {
        &self.items[self.index]
    }
}

fn test_files(subtask: &Subtask) -> &[String] {
    match &subtask.proof {
        Proof::Test { files, .. } => files,
        Proof::Check { .. } => &[],
    }
}

/// Falha confirmada, ou o resultado de antes da prova sem teste; o que havia de depois sai.
fn failed_before(record: &Record, code: i32, hash: Option<String>) -> Record {
    Record {
        status: Status::Red,
        definition: record.definition.clone(),
        before_exit: Some(code),
        before_at: Some(utc_now()),
        test_hash: hash,
        ..Record::default()
    }
}

fn passed_after(record: &Record, code: i32, hash: Option<String>) -> Record {
    Record {
        status: Status::Done,
        after_exit: Some(code),
        after_at: Some(utc_now()),
        test_changed: record.test_hash != hash,
        ..record.clone()
    }
}

fn accepted_text(item: &Progress, moment: Moment) -> String {
    let before = item.record.before_exit;
    let (text, code) = match (moment, &item.subtask.proof) {
        (Moment::After, _) => ("feita", item.record.after_exit),
        (Moment::Before, Proof::Test { .. }) => ("falha confirmada", before),
        (Moment::Before, _) if before == Some(0) => ("a prova já passava antes", before),
        (Moment::Before, _) => ("resultado de antes gravado", before),
    };
    format!("{text} (código de saída {})", code.unwrap_or_default())
}
