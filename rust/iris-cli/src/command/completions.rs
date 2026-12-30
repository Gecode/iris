//! `iris completions`: print a shell's completion script for `iris`.
use super::diagnostics::write_output;
use clap::Args;
use clap_complete::Shell;

#[derive(Args)]
pub struct Arguments {
    /// The shell that runs the script.
    shell: Shell,
}

/// Prints the completion script of `command` for the chosen shell.
pub fn run(arguments: Arguments, mut command: clap::Command) -> u8 {
    let mut script = Vec::new();
    clap_complete::generate(arguments.shell, &mut command, "iris", &mut script);
    write_output("completions", &script)
}
