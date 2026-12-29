//! `iris gen`: generate code from a reader spec.
use super::{
    check::load_spec,
    diagnostics::{ErrorOutput, Failure},
    operand::{STDIN, Sources},
};
use crate::CheckedSpec;
use clap::{
    Arg, Args, Command as ClapCommand, Subcommand,
    builder::{PossibleValue, PossibleValuesParser, TypedValueParser},
    error::{ContextKind, ContextValue, Error, ErrorKind},
};
use gecode_iris_gen::{Language, ViewError, builder_code, view_code_from};
use std::ffi::OsStr;
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Args)]
#[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
pub(super) struct Arguments {
    #[command(subcommand)]
    command: Option<Command>,
    /// The language of the generated views.
    #[arg(long, required = true, value_parser = ViewLanguageParser)]
    lang: Option<Language>,
    /// Generate typed record views and handles for this reader spec. Use - for standard input.
    #[arg(required = true)]
    spec: Option<PathBuf>,
    #[command(flatten)]
    stdin: Sources,
}

#[derive(Subcommand)]
enum Command {
    /// Generate a builder program that prints the reader spec (Rust, Python, TypeScript, C++ and Java for Iris 1.0).
    Builder {
        /// The language of the program.
        #[arg(long, value_parser = language_parser())]
        lang: Language,
        /// The reader spec; - reads standard input.
        spec: PathBuf,
        #[command(flatten)]
        stdin: Sources,
    },
}

/// A parser whose values are the languages that have a builder backend.
fn language_parser() -> impl TypedValueParser<Value = Language> {
    PossibleValuesParser::new(Language::ALL.iter().map(|language| language.name())).map(|name| {
        name.parse()
            .expect("the possible values are the languages' names")
    })
}

/// A parser whose values are the languages that have a view printer. Another
/// language with a builder backend gets an error that says so.
#[derive(Clone)]
struct ViewLanguageParser;

impl TypedValueParser for ViewLanguageParser {
    type Value = Language;

    fn parse_ref(
        &self,
        command: &ClapCommand,
        argument: Option<&Arg>,
        value: &OsStr,
    ) -> Result<Language, Error> {
        let name = value.to_string_lossy();
        match name.parse::<Language>() {
            Ok(language) if language.has_view() => Ok(language),
            Ok(language) => {
                let message = format!("{} views are not implemented yet", language.name());
                Err(Error::raw(ErrorKind::InvalidValue, message).with_cmd(command))
            }
            Err(_) => {
                let mut error = Error::new(ErrorKind::InvalidValue).with_cmd(command);
                if let Some(argument) = argument {
                    let argument = ContextValue::String(argument.to_string());
                    error.insert(ContextKind::InvalidArg, argument);
                }
                error.insert(ContextKind::InvalidValue, ContextValue::String(name.into()));
                let valid = view_languages().map(|language| language.name().to_owned());
                error.insert(
                    ContextKind::ValidValue,
                    ContextValue::Strings(valid.collect()),
                );
                Err(error)
            }
        }
    }

    fn possible_values(&self) -> Option<Box<dyn Iterator<Item = PossibleValue> + '_>> {
        Some(Box::new(
            view_languages().map(|language| PossibleValue::new(language.name())),
        ))
    }
}

fn view_languages() -> impl Iterator<Item = Language> {
    Language::ALL
        .iter()
        .copied()
        .filter(|language| language.has_view())
}

pub(super) fn run(arguments: Arguments) -> u8 {
    match (arguments.command, arguments.lang, arguments.spec) {
        (Some(Command::Builder { lang, spec, stdin }), _, _) => {
            print_code(&spec, &stdin, |checked| {
                builder_code(&checked.parsed, &checked.analysis, lang)
            })
        }
        (None, Some(lang), Some(spec)) => {
            // The file's name names a C++ header's namespace.
            let name = arguments.stdin.name(&spec).into_owned();
            let origin = if name == STDIN { "-" } else { name.as_str() };
            print_code(&spec, &arguments.stdin, |checked| {
                view_code_from(&checked.parsed, &checked.analysis, lang, origin)
            })
        }
        (None, _, _) => unreachable!("clap requires --lang and SPEC without a subcommand"),
    }
}

/// Prints what `generate` makes of the spec at `path`, or on standard input
/// for `-`, once the spec is checked.
fn print_code(
    path: &Path,
    stdin: &Sources,
    generate: impl FnOnce(&CheckedSpec) -> Result<String, ViewError>,
) -> u8 {
    if let Err(status) = stdin.check_operands("gen", [path]) {
        return status;
    }
    let code = match generated_code(path, stdin, generate) {
        Ok(code) => code,
        Err(failure) => return ErrorOutput::default().report(failure),
    };
    match io::stdout().write_all(code.as_bytes()) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("iris gen: {error}");
            1
        }
    }
}
fn generated_code(
    path: &Path,
    stdin: &Sources,
    generate: impl FnOnce(&CheckedSpec) -> Result<String, ViewError>,
) -> Result<String, Failure> {
    let (checked, source) = load_spec(path, stdin)?;
    generate(&checked).map_err(|error| match error {
        ViewError::Spec(error) => Failure::spec(&error, &source),
        other => Failure::other(format!("iris gen: {other}")),
    })
}
