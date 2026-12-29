//! `# iris: library PATH`: host libraries for a reader spec, declared in
//! files beside it. They are loaded when a buffer is opened or its edits
//! settle, and every analysis, navigation request and sample read of that
//! buffer registers them in directive order. Requests never read files.
use crate::{
    diagnostic,
    document::{LineIndex, PositionEncoding, Positions},
    formatting,
    sample::Issue,
};
use gecode_iris_sema::{Error, Library};
use gecode_iris_syntax::TextRange;
use lsp_types::{
    Diagnostic, DiagnosticRelatedInformation, DiagnosticSeverity, Location, NumberOrString, Range,
};
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};

/// One `library` directive.
#[derive(Clone)]
pub(crate) struct LibraryDirective {
    pub range: TextRange,
    pub label: String,
    pub path: Option<PathBuf>,
    pub issues: Vec<Issue>,
}

/// The libraries of a buffer, in directive order, with where each came from.
#[derive(Clone, Default)]
pub(crate) struct Libraries {
    pub libraries: Arc<[Library]>,
    sources: Vec<Source>,
}
#[derive(Clone)]
struct Source {
    /// The directive that names the library.
    directive: TextRange,
    label: String,
    path: PathBuf,
}

/// What loading the directives of a buffer found.
pub(crate) struct Loaded {
    pub libraries: Libraries,
    /// One per problem: directive issues, unreadable files and failed
    /// declarations, in directive order.
    pub diagnostics: Vec<Diagnostic>,
    /// What hovering each directive shows.
    pub notes: Vec<(TextRange, String)>,
}

impl Libraries {
    /// The library whose failures name `origin`, with its directive. When
    /// directives name one file more than once, registration fails at the
    /// first copy that claims `iris` or repeats an earlier namespace.
    fn by_origin(&self, origin: &str) -> Option<(&Library, &Source)> {
        let fails = |index: usize, library: &Library| {
            library.namespace() == "iris"
                || self.libraries[..index]
                    .iter()
                    .any(|earlier| earlier.namespace() == library.namespace())
        };
        let named = || {
            self.libraries
                .iter()
                .zip(&self.sources)
                .enumerate()
                .filter(|(_, (library, _))| library.origin() == origin)
        };
        let (_, first) = named().next()?;
        Some(
            named()
                .find(|(index, (library, _))| fails(*index, library))
                .map_or(first, |(_, found)| found),
        )
    }
    /// The file of library `index` and `range` in its declaration.
    pub fn location(
        &self,
        index: usize,
        range: TextRange,
        encoding: PositionEncoding,
    ) -> Option<Location> {
        let library = self.libraries.get(index)?;
        let source = self.sources.get(index)?;
        Some(Location::new(
            formatting::file_uri(&source.path)?,
            text_range(library.declaration(), range, encoding),
        ))
    }
    /// A checker error that a library caused, such as a repeated namespace,
    /// shown at the directive that names the library with the original span
    /// as related information. `None` when no library has the error's
    /// origin.
    pub fn diagnostic(
        &self,
        error: &Error,
        positions: &Positions,
        encoding: PositionEncoding,
    ) -> Option<Diagnostic> {
        let (library, source) = self.by_origin(&error.location.origin)?;
        Some(declaration_error(
            error,
            &source.label,
            positions.range(source.directive),
            &source.path,
            library.declaration(),
            encoding,
        ))
    }
}

/// Read and parse the file of each directive whose path resolved. Files
/// larger than `limit` bytes are refused before they are read.
pub(crate) fn load(
    directives: &[LibraryDirective],
    positions: &Positions,
    encoding: PositionEncoding,
    limit: u64,
) -> Loaded {
    let mut libraries = Vec::new();
    let mut sources = Vec::new();
    let mut diagnostics = Vec::new();
    let mut notes = Vec::new();
    for directive in directives {
        let range = positions.range(directive.range);
        for issue in &directive.issues {
            diagnostics.push(Diagnostic {
                range,
                severity: Some(issue.severity),
                code: Some(NumberOrString::String("library-directive".into())),
                source: Some("iris".into()),
                message: format!("{}: {}", directive.label, issue.message),
                ..Diagnostic::default()
            });
        }
        let Some(path) = &directive.path else {
            notes.push((directive.range, issue_text(&directive.issues)));
            continue;
        };
        let bytes = match read(path, limit) {
            Ok(bytes) => bytes,
            Err(message) => {
                notes.push((directive.range, message.clone()));
                diagnostics.push(Diagnostic {
                    range,
                    severity: Some(DiagnosticSeverity::ERROR),
                    code: Some(NumberOrString::String("library-file".into())),
                    source: Some("iris".into()),
                    message: format!("{}: {message}", directive.label),
                    ..Diagnostic::default()
                });
                continue;
            }
        };
        match Library::parse(&bytes, &path.to_string_lossy()) {
            Ok(library) => {
                notes.push((
                    directive.range,
                    format!(
                        "library {} from {}: {} constants",
                        library.namespace(),
                        path.display(),
                        library.constants().len()
                    ),
                ));
                libraries.push(library);
                sources.push(Source {
                    directive: directive.range,
                    label: directive.label.clone(),
                    path: path.clone(),
                });
            }
            Err(error) => {
                let error = Error::from(error);
                notes.push((directive.range, error.message.clone()));
                diagnostics.push(declaration_error(
                    &error,
                    &directive.label,
                    range,
                    path,
                    &String::from_utf8_lossy(&bytes),
                    encoding,
                ));
            }
        }
    }
    Loaded {
        libraries: Libraries {
            libraries: libraries.into(),
            sources,
        },
        diagnostics,
        notes,
    }
}

fn issue_text(issues: &[Issue]) -> String {
    issues
        .iter()
        .map(|issue| issue.message.as_str())
        .collect::<Vec<_>>()
        .join("; ")
}

fn read(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let metadata = std::fs::metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("library is not a regular file".into());
    }
    let too_large = || format!("library is larger than the editor's limit of {limit} bytes");
    if metadata.len() > limit {
        return Err(too_large());
    }
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    // The file can grow after its metadata was read.
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > limit {
        return Err(too_large());
    }
    Ok(bytes)
}

/// A failure of a library's declaration, shown at its directive.
fn declaration_error(
    error: &Error,
    label: &str,
    directive: Range,
    path: &Path,
    declaration: &str,
    encoding: PositionEncoding,
) -> Diagnostic {
    let related = formatting::file_uri(path).map(|uri| {
        vec![DiagnosticRelatedInformation {
            location: Location::new(uri, text_range(declaration, error.range, encoding)),
            message: error.message.clone(),
        }]
    });
    Diagnostic {
        range: directive,
        related_information: related,
        message: format!("{label}: {}", error.message),
        ..diagnostic::checker_error(error, directive)
    }
}

/// `range` of `text` in the negotiated encoding, clamped to the text.
pub(crate) fn text_range(text: &str, range: TextRange, encoding: PositionEncoding) -> Range {
    let positions = Positions::new(text, &LineIndex::new(text), encoding);
    let clamp = |offset: usize| {
        let mut offset = offset.min(text.len());
        while !text.is_char_boundary(offset) {
            offset -= 1;
        }
        positions.at(gecode_iris_syntax::TextSize::new(offset as u32))
    };
    Range::new(
        clamp(usize::from(range.start())),
        clamp(usize::from(range.end())),
    )
}

/// Whether two library sets register the same declarations.
pub(crate) fn same(left: &Libraries, right: &Libraries) -> bool {
    left.libraries == right.libraries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_over_the_limit_are_refused_before_they_are_parsed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("limits.iris-library");
        std::fs::write(&path, "library Limits\nlet total = 3\n").unwrap();
        assert!(read(&path, 1 << 20).is_ok());
        let error = read(&path, 4).unwrap_err();
        assert!(error.contains("limit of 4 bytes"), "{error}");
        assert!(read(dir.path(), 1 << 20).is_err());
    }
}
