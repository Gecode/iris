//! The Iris 1.0 comparison: `lark_compare.py` lowers each reader spec with the
//! Specification's Lark grammar to a stream of items, and the streams compare
//! here. The streams ignore layout, comments, separators, redundant
//! parentheses, how numbers and strings are spelled, and the names of
//! comprehension variables and `as` indices.
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{Batch, Difference, Failure, Located, ManifestDifference, Side, first_difference};

/// One lowered reader spec, or why the grammar rejects it.
#[derive(serde::Deserialize)]
#[serde(untagged)]
enum Lowered {
    Items { items: Vec<(usize, String)> },
    Failure { failure: String },
}

impl Lowered {
    fn stream(self) -> Result<Vec<Located<String>>, String> {
        match self {
            Self::Items { items } => Ok(items
                .into_iter()
                .map(|(line, item)| Located { item, line })
                .collect()),
            Self::Failure { failure } => Err(failure),
        }
    }
}

/// Lower every path in one uv process.
fn lower(paths: &[PathBuf], specification: &Path) -> Result<Vec<Lowered>, String> {
    let grammar = specification.join("grammar.lark");
    if !grammar.is_file() {
        return Err(format!("{}: grammar file not found", grammar.display()));
    }
    let request = serde_json::to_vec(paths).map_err(|error| error.to_string())?;
    let mut child = Command::new("uv")
        .args([
            "run",
            "--quiet",
            "--with",
            "lark==1.3.1",
            "python",
            "-I",
            "-c",
            include_str!("lark_compare.py"),
        ])
        .arg(&grammar)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("the 1.0 comparison requires uv: {error}"))?;
    let written = child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(&request);
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "{}: Lark comparison failed: {}",
            grammar.display(),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    written.map_err(|error| error.to_string())?;
    let lowered: Vec<Lowered> = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("invalid Lark comparison output: {error}"))?;
    if lowered.len() != paths.len() {
        return Err("the Lark comparison returned the wrong number of results".into());
    }
    Ok(lowered)
}

/// Returns the first difference between two Iris 1.0 reader specs, read with
/// `grammar.lark` in the Specification directory `specification`. An error
/// is a spec that cannot be read or recognized, or uv that cannot run.
pub fn compare_1_0(
    left: &Path,
    right: &Path,
    specification: &Path,
) -> Result<Option<Difference>, Failure> {
    let paths = [left.to_path_buf(), right.to_path_buf()];
    let lowered = lower(&paths, specification).map_err(|message| Failure {
        side: Side::Left,
        message,
    })?;
    let mut streams = lowered.into_iter().map(Lowered::stream);
    let left = streams
        .next()
        .expect("two results")
        .map_err(|message| Failure {
            side: Side::Left,
            message,
        })?;
    let right = streams
        .next()
        .expect("two results")
        .map_err(|message| Failure {
            side: Side::Right,
            message,
        })?;
    Ok(first_difference(&left, &right))
}

/// [`super::compare_manifest`] for Iris 1.0 reader specs, in one uv process.
pub fn compare_manifest_1_0(manifest: &Path, specification: &Path) -> Result<Batch, String> {
    let text =
        fs::read_to_string(manifest).map_err(|error| format!("{}: {error}", manifest.display()))?;
    let directory = manifest.parent().unwrap_or(Path::new(""));
    let mut batch = Batch::default();
    let mut pairs = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let mut fields = line.split('\t');
        let original = fields.next().unwrap_or_default();
        let printed = fields.next();
        if original.is_empty() || printed == Some("") || fields.next().is_some() {
            return Err(format!(
                "{}:{}: expected ORIGINAL, or ORIGINAL TAB PRINTED",
                manifest.display(),
                index + 1
            ));
        }
        let original = directory.join(original);
        if !original.is_file() {
            return Err(format!("{}: not a file", original.display()));
        }
        match printed {
            Some(printed) => pairs.push((original, directory.join(printed))),
            None => batch.skipped += 1,
        }
    }
    let paths: Vec<PathBuf> = pairs
        .iter()
        .flat_map(|(original, printed)| [original.clone(), printed.clone()])
        .collect();
    let mut lowered = lower(&paths, specification)?.into_iter();
    for (original, printed) in pairs {
        let left = lowered.next().expect("a result per path").stream();
        let right = lowered.next().expect("a result per path").stream();
        let left = left.map_err(|message| format!("{}: {message}", original.display()))?;
        batch.compared += 1;
        let message = if !printed.is_file() {
            Some("cannot read the printed spec".to_owned())
        } else {
            match right {
                Ok(right) => first_difference(&left, &right).map(|d| d.to_string()),
                Err(message) => Some(format!("the printed spec is rejected: {message}")),
            }
        };
        if let Some(message) = message {
            batch.differences.push(ManifestDifference {
                original,
                printed,
                message,
            });
        }
    }
    Ok(batch)
}
