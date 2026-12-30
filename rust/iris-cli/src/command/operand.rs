//! How `check`, `read`, `list` and `gen` acquire their files: the reader spec,
//! the libraries and the inputs, where `-` stands for standard input.
//!
//! Standard input can be read only once, so at most one of a command's files
//! may be `-`. Diagnostics and output name it `<stdin>`, as `iris fmt` does, or
//! the path that `--stdin-filepath` gives. Every file is read whole, up to the
//! byte limit of `--max-file-bytes`.
use super::diagnostics::{Failure, usage_error};
use clap::Args;
use gecode_iris_core::Library;
use std::{
    borrow::Cow,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

/// The name of standard input when `--stdin-filepath` gives none, in every
/// command.
pub(super) const STDIN: &str = "<stdin>";

/// The default of `--max-file-bytes`: 64 MiB, the cap of the language
/// server's sample inputs.
const DEFAULT_MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// The options that say where a command's files come from and how large
/// they may be.
#[derive(Args)]
pub(super) struct Sources {
    /// Name standard input PATH in diagnostics and output; requires the operand -.
    #[arg(long = "stdin-filepath", value_name = "PATH")]
    path: Option<PathBuf>,
    /// Register the library declared in FILE before the spec's names resolve;
    /// repeat to register several in order. - reads standard input.
    #[arg(long = "library", value_name = "FILE")]
    libraries: Vec<PathBuf>,
    /// Refuse a reader spec, library or input longer than BYTES.
    #[arg(
        long = "max-file-bytes",
        value_name = "BYTES",
        default_value_t = DEFAULT_MAX_FILE_BYTES,
        value_parser = clap::value_parser!(u64).range(1..),
    )]
    max_file_bytes: u64,
}

/// Whether the operand `path` stands for standard input.
pub(super) fn is_stdin(path: &Path) -> bool {
    path.as_os_str() == "-"
}

impl Sources {
    /// Checks that at most one of `operands` and the libraries is `-`, and
    /// that one is when `--stdin-filepath` is given. A violation prints a
    /// usage error for `iris COMMAND` on standard error and returns its exit
    /// status, 2.
    pub(super) fn check_operands<'a>(
        &'a self,
        command: &str,
        operands: impl IntoIterator<Item = &'a Path>,
    ) -> Result<(), u8> {
        let count = operands
            .into_iter()
            .chain(self.libraries.iter().map(PathBuf::as_path))
            .filter(|path| is_stdin(path))
            .count();
        let message = match count {
            0 if self.path.is_some() => "--stdin-filepath requires the operand -",
            0 | 1 => return Ok(()),
            _ => "standard input can be read only once, so at most one operand may be -",
        };
        Err(usage_error(command, message))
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
    /// file. A failure, or more bytes than `--max-file-bytes` allows, names
    /// the operand.
    pub(super) fn read(&self, path: &Path) -> Result<Vec<u8>, Failure> {
        let limit = self.max_file_bytes;
        let bytes = if is_stdin(path) {
            read_at_most(io::stdin().lock(), limit)
        } else {
            File::open(path).and_then(|file| {
                // A regular file's size refuses it before any byte is read.
                match file.metadata() {
                    Ok(metadata) if metadata.is_file() && metadata.len() > limit => Ok(None),
                    _ => read_at_most(file, limit),
                }
            })
        };
        let name = self.name(path);
        match bytes {
            Ok(Some(bytes)) => Ok(bytes),
            Ok(None) => Err(Failure::resource(format!(
                "{name}: the file is longer than the limit of {limit} bytes \
                 (raise it with --max-file-bytes)"
            ))),
            Err(error) => Err(Failure::io(format!("{name}: {error}"))),
        }
    }

    /// The libraries of `--library`, read and parsed in order. A library
    /// that does not parse fails with its error, shown with its own excerpt.
    pub(super) fn libraries(&self) -> Result<Vec<Library>, Failure> {
        self.libraries
            .iter()
            .map(|path| {
                let bytes = self.read(path)?;
                Library::parse(&bytes, &self.name(path))
                    .map_err(|error| Failure::spec(&error.into(), &bytes))
            })
            .collect()
    }
}

/// The bytes of `reader`, or `None` when it holds more than `limit`.
fn read_at_most(reader: impl Read, limit: u64) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    Ok((u64::try_from(bytes.len()).unwrap_or(u64::MAX) <= limit).then_some(bytes))
}
