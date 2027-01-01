//! `vostok task subtask`: mostra as subtarefas e só muda o estado de cada uma quando a prova rodada
//! pela CLI vale (SPEC-116, RF-03 a RF-08).

pub(crate) mod card;
mod checks;
pub mod definition;
mod delivery;
pub(crate) mod gate;
mod obstacle;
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
use crate::commands::task::Tasks;
use crate::harness::Harness;
use definition::{Proof, Subtask};
use obstacle::Obstacle;
use out::{Ids, Report};
use run::Ran;
use status::TaskStage;
use store::{failed_before, passed_after, Progress, Status};
use verdict::{Refusal, Verdict};

const RECORD_STEP: &str = "subtarefa";
const RECORD_RESULT: &str = "feita";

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

#[derive(Debug, Args)]
pub struct GreenArgs {
    #[command(flatten)]
    args: SubtaskArgs,
    /// Uma frase, de até 200 caracteres, do que a subtarefa entregou.
    #[arg(long)]
    delivery: Option<String>,
}

/// Subcomandos de `vostok task subtask`.
#[derive(Debug, Subcommand)]
pub enum SubtaskCommand {
    /// Mostra o estado de cada subtarefa e o próximo comando.
    Show(SubtaskArgs),
    /// Roda o teste da próxima subtarefa antes do código e grava a falha quando ela é do próprio teste.
    Red(SubtaskArgs),
    /// Roda o mesmo teste depois do código e, quando ele passa, marca a subtarefa como feita.
    Green(GreenArgs),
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
        SubtaskCommand::Green(green) => {
            let mut scene = Scene::open(&green.args)?;
            scene.delivery = green.delivery.as_deref();
            scene.prove(Moment::After)
        }
    }
}

struct Scene<'a> {
    tasks: Tasks,
    file: PathBuf,
    ids: Ids,
    args: &'a SubtaskArgs,
    delivery: Option<&'a str>,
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
            delivery: None,
        })
    }

    fn show(&self) -> Result<()> {
        let items = store::load(&self.file)?;
        let only = self.shown_position(&items)?;
        let next = match self.obstacle()? {
            Some(found) => found.fix.trim_start_matches(obstacle::EXECUTE).to_string(),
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
            following: None,
        };
        if !self.args.json {
            if items.is_empty() {
                println!("A tarefa {} não tem subtarefas.", self.ids.shown);
            } else if let Some(index) = only {
                println!("{}\n", card::card(&items, index, report.task));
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
        let delivery = match moment {
            Moment::Before => None,
            Moment::After => {
                let command = self.ids.command(moment.verb());
                let id = &item.subtask.id;
                Some(delivery::checked(self.delivery, id, &command)?)
            }
        };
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
            Verdict::Accepted => {
                let proven = Proven {
                    ran,
                    hash,
                    delivery,
                };
                self.accept(&mut current, moment, proven)
            }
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
        obstacle::find(&self.tasks, &self.file, &self.ids)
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
        Ok(Current {
            items,
            index,
            following: None,
        })
    }

    fn accept(&self, current: &mut Current, moment: Moment, proven: Proven) -> Result<()> {
        let Proven {
            ran,
            hash,
            delivery,
        } = proven;
        let item = &mut current.items[current.index];
        let name = match moment {
            Moment::Before => run::BEFORE,
            Moment::After => run::AFTER,
        };
        run::save_output(&self.file, &item.record.definition, name, &ran.output)?;
        item.record = match moment {
            Moment::Before => failed_before(&item.record, ran.code, hash),
            Moment::After => passed_after(&item.record, ran.code, hash, delivery),
        };
        store::save(&self.file, &current.items)?;
        if moment == Moment::After {
            current.following = out::position_of_next(&current.items);
        }
        let item = current.item();
        loops::settled(&self.tasks.harness, self.ids.of(&item.subtask.id));
        if moment == Moment::After {
            let detail = format!("{}: {}", item.subtask.id, item.subtask.title);
            self.tasks
                .append_record_row(&self.file, RECORD_STEP, RECORD_RESULT, &detail)?;
        }
        if !self.args.json {
            let text = out::accepted_text(item, moment == Moment::After);
            println!("{}", self.headline(item, &text));
            if moment == Moment::After && item.record.test_changed {
                println!("Aviso: o arquivo do teste mudou depois da falha confirmada");
            }
            println!("{}", out::count_line(&current.items));
            self.print_following(current);
        }
        self.finish(current, None, out::next_step(&current.items, &self.ids))
    }

    fn print_following(&self, current: &Current) {
        if let Some(index) = current.following {
            let stage = TaskStage::read(&self.tasks, &self.file);
            println!("\n{}\n", card::card(&current.items, index, stage));
        }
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
            following: current.following,
        };
        report.finish(self.args.json)
    }
}

/// O que a prova aceita deixa para gravar.
struct Proven {
    ran: Ran,
    hash: Option<String>,
    delivery: Option<String>,
}

/// O estado relido depois da prova e a posição da subtarefa provada.
struct Current {
    items: Vec<Progress>,
    index: usize,
    following: Option<usize>,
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
