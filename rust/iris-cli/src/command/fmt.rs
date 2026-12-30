use super::diagnostics::{print_diagnostic, usage_error};
use gecode_iris_sema::render_format_error;
use gecode_iris_syntax::{FormatOptions, LanguageVersion};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

#[derive(clap::Args)]
pub struct Arguments {
    /// Files or directories to format; use - alone for standard input.
    #[arg(required = true, num_args = 1..)]
    paths: Vec<PathBuf>,
    /// Leave files unchanged and exit 1 if formatting is needed.
    #[arg(long)]
    check: bool,
    /// Print a unified diff instead of writing files.
    #[arg(long)]
    diff: bool,
    /// Use this path for standard input's .editorconfig lookup.
    #[arg(long, value_name = "PATH")]
    stdin_filepath: Option<PathBuf>,
}

pub fn run(arguments: Arguments) -> u8 {
    let has_stdin = arguments.paths.iter().any(|path| path == Path::new("-"));
    if (has_stdin && arguments.paths.len() != 1)
        || (!has_stdin && arguments.stdin_filepath.is_some())
    {
        return usage_error(
            "fmt",
            "- must be the only operand; --stdin-filepath requires -",
        );
    }
    let mut stdout = io::stdout().lock();
    let mut success = true;
    if has_stdin {
        let origin = arguments
            .stdin_filepath
            .as_deref()
            .unwrap_or(Path::new(super::operand::STDIN));
        let result = (|| {
            let mut bytes = Vec::new();
            io::stdin()
                .read_to_end(&mut bytes)
                .map_err(|error| error.to_string())?;
            format_source(
                &bytes,
                origin,
                arguments.stdin_filepath.as_deref(),
                true,
                &arguments,
                &mut stdout,
            )
        })();
        success = report(origin, result);
    } else {
        for path in &arguments.paths {
            success &= format_operand(path, &arguments, &mut stdout);
        }
    }
    if let Err(error) = stdout.flush() {
        print_diagnostic(format_args!("iris fmt: {error}"));
        success = false;
    }
    u8::from(!success)
}

/// Format an explicit operand. A symbolic link is followed, so the file or
/// directory it names is formatted and a changed file is written in place of
/// that target, not of the link.
fn format_operand(path: &Path, arguments: &Arguments, stdout: &mut impl Write) -> bool {
    let target = match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => match fs::canonicalize(path) {
            Ok(target) => target,
            Err(error) => return report(path, Err(error.to_string())),
        },
        _ => path.to_path_buf(),
    };
    format_path(path, &target, arguments, stdout)
}

/// Format the file or directory at `target`, which `path` names in
/// messages. A symbolic link met in a directory is skipped.
fn format_path(path: &Path, target: &Path, arguments: &Arguments, stdout: &mut impl Write) -> bool {
    let result = (|| {
        let kind = fs::symlink_metadata(target)
            .map_err(|error| error.to_string())?
            .file_type();
        if kind.is_dir() {
            let mut success = true;
            let mut entries = Vec::new();
            for entry in fs::read_dir(target).map_err(|error| error.to_string())? {
                match entry {
                    Ok(entry) => entries.push(entry.file_name()),
                    Err(error) => success &= report(path, Err(error.to_string())),
                }
            }
            entries.sort();
            for name in entries {
                let (path, target) = (path.join(&name), target.join(&name));
                // symlink_metadata in the recursive call skips symbolic links.
                // Explicit file operands need not have the .iris suffix.
                if target.is_dir() || name.as_encoded_bytes().ends_with(b".iris") {
                    success &= format_path(&path, &target, arguments, stdout);
                }
            }
            return Ok(success);
        }
        if kind.is_symlink() {
            return Ok(true);
        }
        if !kind.is_file() {
            return Err("not a regular file or directory".into());
        }
        let bytes = fs::read(target).map_err(|error| error.to_string())?;
        format_source(&bytes, path, Some(target), false, arguments, stdout)
    })();
    report(path, result)
}

fn report(path: &Path, result: Result<bool, String>) -> bool {
    match result {
        Ok(success) => success,
        Err(error) => {
            print_diagnostic(format_args!("{}: {error}", path.display()));
            false
        }
    }
}

fn format_source(
    bytes: &[u8],
    origin: &Path,
    config_path: Option<&Path>,
    is_stdin: bool,
    arguments: &Arguments,
    stdout: &mut impl Write,
) -> Result<bool, String> {
    let options = match config_path {
        Some(path) => FormatOptions::for_path(path)?,
        None => FormatOptions::default(),
    };
    let origin_text = origin.to_string_lossy();
    let formatted = match gecode_iris_syntax::format(
        bytes,
        &origin_text,
        LanguageVersion::SUPPORTED,
        options,
    ) {
        Ok(formatted) => formatted,
        Err(error) => {
            print_diagnostic(render_format_error(error, bytes, &origin_text));
            return Ok(false);
        }
    };
    let changed = formatted.as_bytes() != bytes;
    if arguments.diff {
        if changed {
            let source = std::str::from_utf8(bytes).expect("formatter validated UTF-8");
            let diff = similar::TextDiff::from_lines(source, &formatted);
            write!(
                stdout,
                "{}",
                // A tab ends each header file name, so patch reads names with spaces.
                diff.unified_diff().header(
                    &format!("{origin_text}\toriginal"),
                    &format!("{origin_text}\tformatted")
                )
            )
            .map_err(|error| error.to_string())?;
        }
    } else if !arguments.check {
        if is_stdin {
            stdout
                .write_all(formatted.as_bytes())
                .map_err(|error| error.to_string())?;
        } else if changed {
            let target = config_path.expect("a file to write");
            replace_file(target, formatted.as_bytes()).map_err(|error| error.to_string())?;
        }
    }
    if arguments.check && changed {
        print_diagnostic(format_args!("{}: would reformat", origin.display()));
    }
    Ok(!(arguments.check && changed))
}

/// Writes `contents` to a sibling temporary file and renames it over `path`,
/// so a failed write leaves the original file intact. A read-only file is
/// left alone, since the rename would replace it.
fn replace_file(path: &Path, contents: &[u8]) -> io::Result<()> {
    let permissions = fs::metadata(path)?.permissions();
    if permissions.readonly() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "the file is read-only",
        ));
    }
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(format!(".iris-fmt-{}.tmp", std::process::id()));
    let temporary = path.with_file_name(name);
    // Created outside the cleanup scope: an existing file of the same name is
    // someone else's and must survive the failure.
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| {
        file.write_all(contents)?;
        file.sync_all()?;
        fs::set_permissions(&temporary, permissions)?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}
