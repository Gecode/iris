//! How `check`, `read`, `list` and `gen` report a failure on standard error.
//!
//! Standard output carries only results, so diagnostics in either format go to
//! standard error, and `read --json` output stays a data document.
use clap::{Args, ValueEnum};
use gecode_iris_core::{HostError, Library};
use std::{
    fmt,
    io::{self, Write},
};

/// The `--error-format` option of the commands that report Iris errors. The
/// default, human-readable text, also serves commands without the option.
#[derive(Args, Default)]
pub(super) struct ErrorOutput {
    /// Print an Iris error as text with its code, or as a canonical error
    /// document on one line. Either goes to standard error. With json, a
    /// stop at a limit and a file that cannot be read print a stop document.
    #[arg(long = "error-format", value_enum, default_value_t = ErrorFormat::Human)]
    format: ErrorFormat,
}
#[derive(Clone, Copy, Default, ValueEnum)]
enum ErrorFormat {
    #[default]
    Human,
    Json,
}

/// Why a command failed.
pub(super) enum Failure {
    /// An Iris error, with its code and its text for people, which shows the
    /// reader-spec excerpt and, for a read-time error, the input excerpt.
    Language {
        error: gecode_iris_core::Error,
        text: String,
    },
    /// A stop of the command, which says nothing about the reader spec or the
    /// input. It has no code and prints as text or as a stop document.
    Stop { kind: StopKind, message: String },
    /// Any other failure, such as a view that cannot be generated. It prints
    /// as text in both formats.
    Other(String),
}

/// The kind of a stop, as the member `kind` of its document.
#[derive(Clone, Copy)]
pub(super) enum StopKind {
    /// A limit of the command or of this implementation.
    Resource,
    /// A file that cannot be read.
    Io,
}

impl ErrorOutput {
    /// Prints `failure` on standard error and returns the exit status of a
    /// failure, 1.
    pub(super) fn report(&self, failure: Failure) -> u8 {
        let report = match (failure, self.format) {
            (Failure::Language { error, text }, ErrorFormat::Human) => {
                with_code(&text, error.code.as_str())
            }
            (Failure::Language { error, .. }, ErrorFormat::Json) => {
                let document = error
                    .to_json()
                    .expect("an error document holds only strings and integers");
                String::from_utf8(document).expect("serde_json writes UTF-8")
            }
            (Failure::Stop { kind, message }, ErrorFormat::Json) => {
                let kind = match kind {
                    StopKind::Resource => "resource",
                    StopKind::Io => "io",
                };
                serde_json::json!({
                    "iris": "1.0",
                    "stop": {"kind": kind, "message": message},
                })
                .to_string()
            }
            (Failure::Stop { message, .. } | Failure::Other(message), _) => message,
        };
        print_diagnostic(report);
        1
    }
}

/// Prints the usage error `message` of `iris COMMAND` on standard error and
/// returns its exit status, 2. A usage error is found before any file is read.
pub(super) fn usage_error(command: &str, message: impl fmt::Display) -> u8 {
    print_diagnostic(format_args!("iris {command}: {message}"));
    2
}

/// Prints the line `message` on standard error. A diagnostic that cannot be
/// written, such as to a closed pipe, is lost: the exit status still reports
/// the failure.
pub(super) fn print_diagnostic(message: impl fmt::Display) {
    let _ = writeln!(io::stderr().lock(), "{message}");
}

/// Writes the result `output` of `iris COMMAND` to standard output and
/// returns the exit status: 0, or 1 when the output cannot be written, such
/// as to a closed pipe or a full disk.
pub(super) fn write_output(command: &str, output: &[u8]) -> u8 {
    let mut stdout = io::stdout().lock();
    match stdout.write_all(output).and_then(|()| stdout.flush()) {
        Ok(()) => 0,
        Err(error) => {
            print_diagnostic(format_args!("iris {command}: {error}"));
            1
        }
    }
}

/// The texts that a failure's excerpts come from: the reader spec's, and each
/// library's under its origin.
#[derive(Clone, Copy)]
pub(super) struct SpecTexts<'a> {
    pub(super) spec: &'a [u8],
    pub(super) libraries: &'a [Library],
}
impl<'a> SpecTexts<'a> {
    /// The text of the file named `origin`: a library's, or else the reader
    /// spec's.
    fn of(self, origin: Option<&str>) -> &'a [u8] {
        origin
            .and_then(|origin| {
                self.libraries
                    .iter()
                    .find(|library| library.origin() == origin)
            })
            .map_or(self.spec, |library| library.declaration().as_bytes())
    }
}

/// Appends `[CODE]` to the first line of an error's text, the line that names
/// its location and message.
fn with_code(text: &str, code: &str) -> String {
    match text.split_once('\n') {
        Some((header, rest)) => format!("{header} [{code}]\n{rest}"),
        None => format!("{text} [{code}]"),
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::io(error)
    }
}
impl From<serde_json::Error> for Failure {
    fn from(error: serde_json::Error) -> Self {
        Self::other(error)
    }
}
impl Failure {
    /// The failure of a reader spec that `source` holds, shown with its excerpt.
    pub(super) fn spec(error: &gecode_iris_sema::Error, source: &[u8]) -> Self {
        Self::Language {
            text: crate::render_error(error, source),
            error: gecode_iris_core::Error::from_spec(error),
        }
    }
    /// The failure of a reader spec or one of its libraries, shown with the
    /// excerpt of the file the error names.
    pub(super) fn of_spec(error: &gecode_iris_sema::Error, texts: SpecTexts<'_>) -> Self {
        Self::spec(error, texts.of(Some(&error.location.origin)))
    }
    /// The failure of an operation on the file named `subject`, shown with
    /// the excerpt of the reader spec or library that `check` would show,
    /// and with the input excerpt of a read-time error. An error that names
    /// no file, such as a selection that matches no instance, is prefixed
    /// with `subject`, as is a stop.
    pub(super) fn of_operation(
        failure: gecode_iris_core::Failure,
        texts: SpecTexts<'_>,
        subject: &str,
    ) -> Self {
        match failure {
            gecode_iris_core::Failure::Language(error) => {
                let origin = error
                    .spec_location()
                    .and_then(|location| location.origin.as_deref());
                let text = error.with_spec(texts.of(origin)).to_string();
                let text = if error.spec_location().is_none() && error.input_location().is_none() {
                    format!("{subject}: {text}")
                } else {
                    text
                };
                Self::Language { error, text }
            }
            gecode_iris_core::Failure::Host(stop) => {
                let kind = match &stop {
                    HostError::Io(_) | HostError::File { .. } => StopKind::Io,
                    _ => StopKind::Resource,
                };
                let message = format!("{subject}: {stop}");
                Self::Stop { kind, message }
            }
            other => Self::Other(format!("{subject}: {other}")),
        }
    }
    /// A stop at a limit.
    pub(super) fn resource(message: impl fmt::Display) -> Self {
        Self::Stop {
            kind: StopKind::Resource,
            message: message.to_string(),
        }
    }
    /// A file that cannot be read.
    pub(super) fn io(message: impl fmt::Display) -> Self {
        Self::Stop {
            kind: StopKind::Io,
            message: message.to_string(),
        }
    }
    pub(super) fn other(message: impl fmt::Display) -> Self {
        Self::Other(message.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::with_code;

    #[test]
    fn code_ends_the_first_line() {
        assert_eq!(
            with_code("a.iris:2: bad\n2 | x\n  | ^", "E-SPEC-TYPE"),
            "a.iris:2: bad [E-SPEC-TYPE]\n2 | x\n  | ^"
        );
        assert_eq!(
            with_code("a.iris: no parameter 'n'", "E-PARAM-UNKNOWN"),
            "a.iris: no parameter 'n' [E-PARAM-UNKNOWN]"
        );
    }
}
