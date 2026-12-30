//! The `iris` command line, run from arguments to an exit status.
use clap::{CommandFactory, Parser, Subcommand};
use std::{
    ffi::OsString,
    io::{self, Write},
    panic, thread,
};
mod check;
mod completions;
mod conformance;
mod diagnostics;
mod fmt;
mod generate;
mod list;
mod man_pages;
mod operand;
mod read;
#[derive(Parser)]
#[command(
    name = "iris",
    version = format!("{} (languages: {})", env!("CARGO_PKG_VERSION"), gecode_iris_syntax::LanguageVersion::SUPPORTED.as_str()),
    about = "Read inputs, check and format Iris reader specs, and run conformance cases"
)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Read input and print a summary, plain record JSON or MiniZinc data.
    Read(read::Arguments),
    /// List the instances of each input with their keys and rejections.
    List(list::Arguments),
    /// Check a reader spec without reading input.
    Check(check::Arguments),
    /// Format reader specs in place, or preview changes.
    Fmt(fmt::Arguments),
    /// Generate code from a reader spec.
    Gen(generate::Arguments),
    /// Serve the Iris language server over stdio.
    Lsp,
    /// Run conformance cases against an implementation driver.
    Conformance(conformance::Arguments),
    /// Print a shell completion script.
    Completions(completions::Arguments),
    /// Write man pages for iris and its commands to a directory.
    ManPages(man_pages::Arguments),
}

/// The stack of the thread that runs a command. It holds the deepest reader
/// spec that [`gecode_iris_syntax::MAX_NESTING`] admits, whatever the stack of
/// the caller: a debug build does not fit the 1 MiB that the main thread has
/// on Windows.
const STACK_BYTES: usize = 8 << 20;

/// Runs the `iris` command line on `args` and returns its exit status.
///
/// The first argument is the program name, which help and usage messages
/// show, as in a process's own arguments. Output goes to the process's
/// standard output and error, and standard output is flushed before the
/// function returns. Usage errors return 2, failures 1, and success 0.
///
/// The command runs on a thread of its own with a stack of 8 MiB. A panic
/// there continues in the caller.
pub fn run<I, T>(args: I) -> u8
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let status = match Arguments::try_parse_from(args) {
        Ok(arguments) => on_large_stack(|| dispatch(arguments.command)),
        Err(error) => {
            // Help and version print to standard output, other errors to standard error.
            let _ = error.print();
            u8::try_from(error.exit_code()).unwrap_or(2)
        }
    };
    // A process flushes standard output at exit; a library caller may not exit.
    let _ = io::stdout().flush();
    status
}

/// The status of `command`, run on a thread with a stack of [`STACK_BYTES`].
fn on_large_stack(command: impl FnOnce() -> u8 + Send) -> u8 {
    thread::scope(|scope| {
        let builder = thread::Builder::new().stack_size(STACK_BYTES);
        match builder.spawn_scoped(scope, command) {
            Ok(thread) => thread
                .join()
                .unwrap_or_else(|payload| panic::resume_unwind(payload)),
            Err(error) => {
                diagnostics::print_diagnostic(format_args!("iris: cannot start a thread: {error}"));
                1
            }
        }
    })
}

fn dispatch(command: Command) -> u8 {
    match command {
        Command::Conformance(arguments) => conformance::run(arguments),
        Command::Read(arguments) => read::run(arguments),
        Command::List(arguments) => list::run(arguments),
        Command::Check(arguments) => check::run(arguments),
        Command::Fmt(arguments) => fmt::run(arguments),
        Command::Gen(arguments) => generate::run(arguments),
        Command::Completions(arguments) => completions::run(arguments, Arguments::command()),
        Command::ManPages(arguments) => man_pages::run(arguments, Arguments::command()),
        Command::Lsp => match gecode_iris_lsp::run_stdio() {
            Ok(()) => 0,
            Err(error) => {
                diagnostics::print_diagnostic(format_args!("iris lsp: {error}"));
                1
            }
        },
    }
}
