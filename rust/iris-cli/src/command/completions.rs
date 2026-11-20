//! `iris completions`: print a shell's completion script for `iris`.
use clap::Args;
use clap_complete::Shell;
use std::io::{self, Write};

#[derive(Args)]
pub struct Arguments {
    /// The shell that runs the script.
    shell: Shell,
}

/// Prints the completion script of `command` for the chosen shell.
pub fn run(arguments: Arguments, mut command: clap::Command) -> u8 {
    let mut script = Vec::new();
    clap_complete::generate(arguments.shell, &mut command, "iris", &mut script);
    match io::stdout().lock().write_all(&script) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("iris completions: {error}");
            1
        }
    }
}
