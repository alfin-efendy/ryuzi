mod adapters;
mod domain;

use std::{env, process::ExitCode};

use adapters::input::cli::{self, Invocation};
use adapters::input::print;
use adapters::output::anthropic::Anthropic;

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match cli::parse(&args) {
        Ok(Invocation::Version { verbose }) => cli::answer(&cli::version(verbose)),
        Ok(Invocation::Help) => cli::answer(&cli::help()),
        Ok(Invocation::Print(options)) => print::run(
            options,
            Anthropic::from_env().map(|provider| move |prompt: &str| provider.reply(prompt)),
        ),
        Ok(Invocation::Unsupported) => cli::unsupported(),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
