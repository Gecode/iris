//! File operands of `check`, `read`, `list` and `gen`, where `-` stands for
//! standard input.
//!
//! Standard input can be read only once, so at most one operand of a command
//! may be `-`. Diagnostics and output name it `<stdin>`, as `iris fmt` does, or
//! the path that `--stdin-filepath` gives.
use super::diagnostics::Failure;
use clap::Args;
use std::{
    borrow::Cow,
    io::{self, Read},
    path::{Path, PathBuf},
};

/// The name of standard input when `--stdin-filepath` gives none, in every
/// command.
pub(super) const STDIN: &str = "<stdin>";

/// The `--stdin-filepath` option, and the rules for the operand `-`.
#[derive(Args)]
pub(super) struct Stdin {
    /// Name standard input PATH in diagnostics and output; requires the operand -.
    #[arg(long = "stdin-filepath", value_name = "PATH")]
    path: Option<PathBuf>,
}

/// Whether the operand `path` stands for standard input.
pub(super) fn is_stdin(path: &Path) -> bool {
    path.as_os_str() == "-"
}

impl Stdin {
    /// Checks that at most one of `operands` is `-`, and that one is when
    /// `--stdin-filepath` is given. A violation prints a usage error for
    /// `iris COMMAND` on standard error and returns its exit status, 2.
    pub(super) fn check_operands<'a>(
        &self,
        command: &str,
        operands: impl IntoIterator<Item = &'a Path>,
    ) -> Result<(), u8> {
        let count = operands.into_iter().filter(|path| is_stdin(path)).count();
        let message = match count {
            0 if self.path.is_some() => "--stdin-filepath requires the operand -",
            0 | 1 => return Ok(()),
            _ => "standard input can be read only once, so at most one operand may be -",
        };
        eprintln!("iris {command}: {message}");
        Err(2)
    }

    /// The name of the operand `path` in diagnostics and output.
    pub(super) fn name<'a>(&'a self, path: &'a Path) -> Cow<'a, str> {
        if !is_stdin(path) {
            return path.to_string_lossy();
        }
        self.path
            .as_deref()
            .map_or(Cow::Borrowed(STDIN), Path::to_string_lossy)
    }

    /// The bytes of the operand `path`: standard input for `-`, otherwise the
    /// file. A failure names the operand.
    pub(super) fn read(&self, path: &Path) -> Result<Vec<u8>, Failure> {
        let bytes = if is_stdin(path) {
            let mut bytes = Vec::new();
            io::stdin().read_to_end(&mut bytes).map(|_| bytes)
        } else {
            std::fs::read(path)
        };
        bytes.map_err(|error| Failure::other(format!("{}: {error}", self.name(path))))
    }
}
