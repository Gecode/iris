//! `iris man-pages`: write a man page for `iris` and for each of its commands.
use super::diagnostics::print_diagnostic;
use clap::Args;
use clap_mangen::Man;
use std::{fs, io, path::Path, path::PathBuf};

#[derive(Args)]
pub struct Arguments {
    /// The directory to write the pages to, created if missing.
    directory: PathBuf,
}

/// Writes the pages of `command` and its subcommands, such as `iris.1` and
/// `iris-read.1`, replacing files of the same names.
pub fn run(arguments: Arguments, command: clap::Command) -> u8 {
    let directory = &arguments.directory;
    match write_pages(command, directory) {
        Ok(()) => 0,
        Err(error) => {
            print_diagnostic(format_args!(
                "iris man-pages: {}: {error}",
                directory.display()
            ));
            1
        }
    }
}

fn write_pages(command: clap::Command, directory: &Path) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let mut command = command.disable_help_subcommand(true);
    // Building names each subcommand `iris-NAME`, and gives `iris` its
    // `--version` option before the version is cleared below.
    command.build();
    write_page(command, directory)
}

/// Writes the page of `command` and those of its visible subcommands.
fn write_page(command: clap::Command, directory: &Path) -> io::Result<()> {
    for subcommand in command.get_subcommands().filter(|c| !c.is_hide_set()) {
        write_page(subcommand.clone(), directory)?;
    }
    // A page names no version, so the pages that a release archive carries
    // stay the same from one version to the next; `iris --version` names it.
    let page = Man::new(command.version(None::<&str>)).source("iris");
    let mut text = Vec::new();
    page.render(&mut text)?;
    fs::write(directory.join(page.get_filename()), text)
}
