use std::process::ExitCode;

use clap::Parser;

use vostok::cli::{self, Cli};
use vostok::commands::quick::task_ref;

fn main() -> ExitCode {
    restore_default_sigpipe();
    let outcome = task_ref::expanded_args().and_then(|args| cli::run(Cli::parse_from(args)));
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if let Some(code) = vostok::commands::cycle::outcome::exit_status(&error) {
                return ExitCode::from(code);
            }
            eprintln!("Erro: {error:#}");
            ExitCode::FAILURE
        }
    }
}

/// Com a saída fechada (ex.: `vostok context load | head`), encerra em silêncio como as ferramentas de
/// linha de comando, em vez do pânico do `println!`.
#[cfg(unix)]
fn restore_default_sigpipe() {
    // SAFETY: troca o tratamento de um sinal antes de qualquer outra thread existir.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

#[cfg(not(unix))]
fn restore_default_sigpipe() {}
