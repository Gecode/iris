//! Directive parsing and one immutable buffer's sample reads. No syntax nodes
//! cross threads.
use crate::{
    document::{Document, PositionEncoding, Positions},
    formatting,
    libraries::LibraryDirective,
};
use gecode_iris_core::{
    CancellationToken, Failure, HostError, Library, Params, ReadOptions, Selector, Spec, record,
    summary,
};
use gecode_iris_syntax::{SyntaxKind, SyntaxNode, TextRange, TextSize};
use lsp_types::{
    Diagnostic, DiagnosticRelatedInformation, DiagnosticSeverity, Hover, HoverContents, InlayHint,
    InlayHintLabel, InlayHintTooltip, Location, MarkupContent, MarkupKind, NumberOrString,
    Position, Range, Uri,
};
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};

/// The editor's finite limits on the work of a sample read and the bytes of
/// the files it reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Limits {
    /// The work budget of one sample read.
    pub work: u64,
    /// The largest sample file read.
    pub sample_bytes: u64,
    /// The largest library declaration read.
    pub library_bytes: u64,
}
pub(crate) const DEFAULT_LIMITS: Limits = Limits {
    work: 10_000_000,
    sample_bytes: 64 << 20,
    library_bytes: 1 << 20,
};

/// The instance a sample directive selects, as the directive spells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Selection {
    /// `index=N`: the zero-based instance number.
    Index(u64),
    /// `key=K`: an int key when the instances' key is an int, else a string.
    Key(String),
}

#[derive(Clone)]
pub(crate) struct Directive {
    pub range: TextRange,
    pub end: TextSize,
    pub label: String,
    pub path: Option<PathBuf>,
    pub params: Params,
    pub selection: Option<Selection>,
    issues: Vec<Issue>,
}
#[derive(Clone)]
pub(crate) struct Issue {
    pub severity: DiagnosticSeverity,
    pub message: String,
}
/// The `# iris:` directives of a buffer, by command.
#[derive(Default)]
pub(crate) struct Directives {
    pub samples: Vec<Directive>,
    pub libraries: Vec<LibraryDirective>,
}
#[derive(Default)]
pub(crate) struct Samples {
    pub directives: Vec<Directive>,
    pub outcomes: Vec<Outcome>,
    pub cancellation: Option<CancellationToken>,
    pub checker: Vec<Diagnostic>,
    /// The diagnostics of `library` directives.
    pub libraries: Vec<Diagnostic>,
    /// What hovering each `library` directive shows.
    pub library_notes: Vec<(TextRange, String)>,
    /// The diagnostics last published without sample outcomes, or `None`
    /// before the first publication.
    pub shown: Option<Vec<Diagnostic>>,
}
#[derive(Clone)]
pub(crate) enum Outcome {
    Pending,
    Success { preview: String, hint: String },
    Failed(Diagnostic),
}
impl Samples {
    pub fn cancel(&mut self) -> bool {
        if let Some(token) = self.cancellation.take() {
            token.cancel();
        }
        let had_hints = self
            .outcomes
            .iter()
            .any(|o| matches!(o, Outcome::Success { .. }));
        self.outcomes.clear();
        self.directives.clear();
        self.checker.clear();
        self.libraries.clear();
        self.library_notes.clear();
        had_hints
    }
    pub fn diagnostics(&self, positions: &Positions) -> Vec<Diagnostic> {
        let mut diagnostics = self.checker.clone();
        diagnostics.extend(self.libraries.iter().cloned());
        for (index, directive) in self.directives.iter().enumerate() {
            diagnostics.extend(directive.issues.iter().map(|issue| Diagnostic {
                range: positions.range(directive.range),
                severity: Some(issue.severity),
                code: Some(NumberOrString::String("sample-directive".into())),
                source: Some("iris".into()),
                message: format!("{}: {}", directive.label, issue.message),
                ..Diagnostic::default()
            }));
            if let Some(Outcome::Failed(error)) = self.outcomes.get(index) {
                diagnostics.push(error.clone());
            }
        }
        diagnostics
    }
    pub fn hover(&self, offset: TextSize, positions: &Positions, markdown: bool) -> Option<Hover> {
        if let Some((range, note)) = self
            .library_notes
            .iter()
            .find(|(range, _)| range.contains(offset))
        {
            return Some(Hover {
                contents: HoverContents::Markup(markup(note.clone(), markdown)),
                range: Some(positions.range(*range)),
            });
        }
        let (index, directive) = self
            .directives
            .iter()
            .enumerate()
            .find(|(_, d)| d.range.contains(offset))?;
        let text = match self.outcomes.get(index) {
            Some(Outcome::Success { preview, .. }) => preview.clone(),
            Some(Outcome::Failed(error)) => error.message.clone(),
            _ if directive.path.is_none() => directive
                .issues
                .iter()
                .map(|issue| issue.message.as_str())
                .collect::<Vec<_>>()
                .join("; "),
            _ => format!("Reading {} …", directive.label),
        };
        Some(Hover {
            contents: HoverContents::Markup(markup(text, markdown)),
            range: Some(positions.range(directive.range)),
        })
    }
    pub fn hints(&self, range: TextRange, positions: &Positions, markdown: bool) -> Vec<InlayHint> {
        self.directives
            .iter()
            .zip(&self.outcomes)
            .filter_map(|(directive, outcome)| {
                let Outcome::Success { preview, hint } = outcome else {
                    return None;
                };
                range.contains_inclusive(directive.end).then(|| InlayHint {
                    position: positions.at(directive.end),
                    label: InlayHintLabel::String(hint.clone()),
                    kind: None,
                    tooltip: Some(InlayHintTooltip::MarkupContent(markup(
                        preview.clone(),
                        markdown,
                    ))),
                    padding_left: Some(true),
                    padding_right: None,
                    text_edits: None,
                    data: None,
                })
            })
            .collect()
    }
}
fn markup(text: String, markdown: bool) -> MarkupContent {
    if !markdown {
        return MarkupContent {
            kind: MarkupKind::PlainText,
            value: text,
        };
    }
    let mut longest = 0;
    let mut run = 0;
    for b in text.bytes() {
        if b == b'`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat(3.max(longest + 1));
    MarkupContent {
        kind: MarkupKind::Markdown,
        value: format!("{fence}\n{text}\n{fence}"),
    }
}

#[derive(Default)]
struct ParseWork {
    #[cfg(test)]
    visits: usize,
}
impl ParseWork {
    #[inline]
    fn visit(&mut self, _count: usize) {
        #[cfg(test)]
        {
            self.visits += _count;
        }
    }
}

pub(crate) fn parse(root: SyntaxNode, uri: &Uri, positions: &Positions) -> Directives {
    parse_counted(root, uri, positions, &mut ParseWork::default())
}
fn parse_counted(
    root: SyntaxNode,
    uri: &Uri,
    positions: &Positions,
    work: &mut ParseWork,
) -> Directives {
    let mut directives = Directives::default();
    for element in root.descendants_with_tokens() {
        work.visit(1);
        let Some(token) = element.into_token() else {
            continue;
        };
        if token.kind() != SyntaxKind::Comment {
            continue;
        }
        work.visit(token.text().len());
        let raw = token.text().trim_end_matches(['\r', '\n']);
        let Some(text) = raw
            .strip_prefix('#')
            .map(|s| s.trim_start_matches([' ', '\t']))
            .and_then(|s| s.strip_prefix("iris:"))
        else {
            continue;
        };
        let range = TextRange::new(
            token.text_range().start(),
            token.text_range().start() + TextSize::try_from(raw.len()).expect("token length"),
        );
        let line = positions.at(range.start()).line + 1;
        parse_line(text, range, line, uri, work, &mut directives);
    }
    directives
}
fn label_part(text: &str, scalars: usize) -> String {
    let mut chars = text.chars();
    let mut label: String = chars.by_ref().take(scalars).collect();
    if chars.next().is_some() {
        label.pop();
        label.push('…');
    }
    label
}

fn parse_line(
    text: &str,
    range: TextRange,
    line: u32,
    uri: &Uri,
    work: &mut ParseWork,
    directives: &mut Directives,
) {
    let mut directive = Directive {
        range,
        end: range.end(),
        label: format!("sample (directive line {line})"),
        path: None,
        params: Params::new(),
        selection: None,
        issues: Vec::new(),
    };
    let words = match words(text, work) {
        Ok(words) => words,
        Err(message) => {
            directive.error(message);
            directives.samples.push(directive);
            return;
        }
    };
    match words.first().map(String::as_str) {
        Some("sample") => {}
        Some("library") => {
            directives
                .libraries
                .push(library_directive(&words, range, line, uri));
            return;
        }
        _ => {
            directive.warning("unknown directive command");
            directives.samples.push(directive);
            return;
        }
    }
    let Some(path) = words.get(1).filter(|p| !p.is_empty()) else {
        directive.error("sample requires a nonempty relative PATH");
        directives.samples.push(directive);
        return;
    };
    let mut label = format!("sample {}", label_part(path, 80));
    match resolve("sample", path, uri) {
        Ok(path) => directive.path = Some(path),
        Err(message) => directive.error(&message),
    }
    let mut index = 2;
    let mut unknown = false;
    while index < words.len() {
        work.visit(1);
        let word = &words[index];
        if let Some(number) = word.strip_prefix("index=") {
            match number.parse() {
                Ok(number) => directive.select(Selection::Index(number)),
                Err(_) => directive.error("index= requires a zero-based instance number"),
            }
        } else if let Some(key) = word.strip_prefix("key=") {
            if key.is_empty() {
                directive.error("key= requires a nonempty key");
            } else {
                directive.select(Selection::Key(key.into()));
            }
        } else if word == "instance" || word.starts_with("instance=") {
            directive.error("instance= is not a selector; use index=N (zero-based) or key=K");
        } else if word == "param" {
            index += 1;
            match words.get(index).and_then(|s| s.split_once('=')) {
                Some((name, value)) if !name.is_empty() => directive.params.set(name, value),
                _ => directive.error("param requires NAME=VALUE with a nonempty name"),
            }
        } else {
            unknown = true;
        }
        index += 1;
    }
    if unknown {
        directive.warning("unknown words in sample directive");
    }
    match &directive.selection {
        Some(Selection::Index(number)) => label.push_str(&format!(" index={number}")),
        Some(Selection::Key(key)) => label.push_str(&format!(" key={}", label_part(key, 30))),
        None => {}
    }
    directive.label = format!("{} (directive line {line})", summary::short_text(&label));
    if directive
        .issues
        .iter()
        .any(|i| i.severity == DiagnosticSeverity::ERROR)
    {
        directive.path = None;
    }
    directives.samples.push(directive);
}

/// `library PATH`, with no other words.
fn library_directive(words: &[String], range: TextRange, line: u32, uri: &Uri) -> LibraryDirective {
    let mut directive = LibraryDirective {
        range,
        label: format!("library (directive line {line})"),
        path: None,
        issues: Vec::new(),
    };
    let mut error = |message: &str| {
        directive.issues.push(Issue {
            severity: DiagnosticSeverity::ERROR,
            message: bounded(message, 1024),
        })
    };
    match words.get(1).filter(|path| !path.is_empty()) {
        None => error("library requires a nonempty relative PATH"),
        Some(path) => match resolve("library", path, uri) {
            Ok(resolved) => {
                if words.len() > 2 {
                    error("library takes only a PATH");
                } else {
                    directive.path = Some(resolved);
                }
                directive.label = format!(
                    "{} (directive line {line})",
                    summary::short_text(&format!("library {}", label_part(path, 80)))
                );
            }
            Err(message) => error(&message),
        },
    }
    directive
}

/// `path` relative to the directory of the reader spec at `uri`.
fn resolve(command: &str, path: &str, uri: &Uri) -> Result<PathBuf, String> {
    let relative = Path::new(path);
    if relative.has_root()
        || relative
            .components()
            .any(|c| matches!(c, std::path::Component::Prefix(_)))
        || path.contains('\0')
    {
        return Err(format!("{command} PATH must be a valid relative path"));
    }
    if !uri
        .scheme()
        .is_some_and(|s| s.as_str().eq_ignore_ascii_case("file"))
    {
        return Err(format!(
            "{command} requires a local file URI for the reader spec"
        ));
    }
    let base = formatting::file_path(uri).map_err(|error| error.message)?;
    let parent = base
        .parent()
        .ok_or_else(|| "reader spec has no parent directory".to_owned())?;
    Ok(parent.join(relative))
}
impl Directive {
    fn error(&mut self, message: &str) {
        self.issues.push(Issue {
            severity: DiagnosticSeverity::ERROR,
            message: bounded(message, 1024),
        });
    }
    fn warning(&mut self, message: &str) {
        self.issues.push(Issue {
            severity: DiagnosticSeverity::WARNING,
            message: message.into(),
        });
    }
    fn select(&mut self, selection: Selection) {
        if self.selection.is_some() {
            self.error("a sample selects one instance: give index= or key= once");
        } else {
            self.selection = Some(selection);
        }
    }
}
/// Double quotes delimit components; backslashes are literal, with no shell expansion.
fn words(text: &str, work: &mut ParseWork) -> Result<Vec<String>, &'static str> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut started = false;
    for character in text.chars() {
        work.visit(character.len_utf8());
        if character == '"' {
            quoted = !quoted;
            started = true;
        } else if matches!(character, ' ' | '\t') && !quoted {
            if started {
                words.push(std::mem::take(&mut word));
                started = false;
            }
        } else {
            word.push(character);
            started = true;
        }
    }
    if quoted {
        return Err("unterminated double quote in directive");
    }
    if started {
        words.push(word);
    }
    Ok(words)
}

#[derive(Clone)]
pub(crate) struct Identity {
    pub uri: Uri,
    pub version: i32,
    pub generation: u64,
    pub cancellation: CancellationToken,
}
pub(crate) struct Job {
    pub identity: Identity,
    pub source: String,
    pub directives: Vec<Directive>,
    pub libraries: Arc<[Library]>,
    pub limits: Limits,
    pub encoding: PositionEncoding,
}
pub(crate) struct Batch {
    pub identity: Identity,
    pub outputs: Option<Vec<ReadOutput>>,
}
pub(crate) enum ReadOutput {
    Skipped,
    Success {
        preview: String,
        hint: String,
    },
    /// A failed read, with the input locations to relate to it.
    Failed {
        failure: Failure,
        related: Vec<Related>,
    },
    FileError(String),
    /// A read stopped at one of the editor's limits.
    Limit(String),
}
/// A location in the sample file, in the negotiated encoding.
pub(crate) struct Related {
    pub path: PathBuf,
    pub range: Range,
    pub message: String,
}

pub(crate) fn execute(job: Job) -> Batch {
    let outputs = read_job(&job);
    Batch {
        identity: job.identity,
        outputs,
    }
}
fn read_job(job: &Job) -> Option<Vec<ReadOutput>> {
    let token = &job.identity.cancellation;
    if token.is_cancelled() {
        return None;
    }
    let spec = Spec::parse_with_libraries(
        job.source.as_bytes(),
        job.identity.uri.as_str(),
        &job.libraries,
    );
    if token.is_cancelled() {
        return None;
    }
    let spec = match spec {
        Ok(spec) => spec,
        Err(failure) => {
            return Some(vec![ReadOutput::Failed {
                failure,
                related: Vec::new(),
            }]);
        }
    };
    let mut outputs = Vec::with_capacity(job.directives.len());
    for directive in &job.directives {
        if token.is_cancelled() {
            return None;
        }
        let Some(path) = &directive.path else {
            outputs.push(ReadOutput::Skipped);
            continue;
        };
        let input = match acquire(path, token, job.limits.sample_bytes) {
            Ok(bytes) => bytes,
            Err(Acquire::TooLarge) => {
                outputs.push(ReadOutput::Limit(format!(
                    "the sample is larger than the editor's limit of {} bytes",
                    job.limits.sample_bytes
                )));
                continue;
            }
            Err(Acquire::Io(error)) => {
                if token.is_cancelled() {
                    return None;
                }
                outputs.push(ReadOutput::FileError(error.to_string()));
                continue;
            }
        };
        if token.is_cancelled() {
            return None;
        }
        let options = ReadOptions {
            max_work: Some(job.limits.work),
            cancellation: Some(token.clone()),
        };
        let origin = path.to_string_lossy();
        let result = match &directive.selection {
            None => spec.read_with_options(&input, &origin, &directive.params, &options),
            Some(selection) => spec.read_instance(
                &input,
                &origin,
                &directive.params,
                &selector(&spec, selection),
                &options,
            ),
        };
        let output = match result {
            Ok(data) => {
                if token.is_cancelled() {
                    return None;
                }
                let preview =
                    summary::preview(&directive.label, spec.format_name().as_deref(), &data);
                let record::Schema::Record(fields) = data.record().expect("reader data").schema()
                else {
                    unreachable!("reader root has a record schema")
                };
                let hint =
                    summary::short_text(&format!("{}: {} fields", directive.label, fields.len()))
                        .replace(['\r', '\n', '\t'], " ");
                ReadOutput::Success { preview, hint }
            }
            Err(Failure::Host(HostError::Cancelled)) => return None,
            Err(Failure::Host(HostError::ResourceLimit)) => ReadOutput::Limit(format!(
                "the read stopped at the editor's work limit of {} steps",
                job.limits.work
            )),
            Err(failure) => {
                let related = related(&failure, path, &input, job.encoding);
                ReadOutput::Failed { failure, related }
            }
        };
        if token.is_cancelled() {
            return None;
        }
        outputs.push(output);
    }
    Some(outputs)
}

/// The selector of `selection`, with a key typed as the instances' key.
fn selector(spec: &Spec, selection: &Selection) -> Selector {
    match selection {
        Selection::Index(index) => Selector::Index(*index),
        Selection::Key(key) => spec.key_selector(key),
    }
}

/// The input of a failed read and of up to eight enclosing values, as
/// locations in the sample file.
fn related(
    failure: &Failure,
    path: &Path,
    input: &[u8],
    encoding: PositionEncoding,
) -> Vec<Related> {
    let Failure::Language(error) = failure else {
        return Vec::new();
    };
    let mut related = Vec::new();
    if let Some(span) = error.input_span() {
        related.push(Related {
            path: path.into(),
            range: input_range(input, &span.bytes, encoding),
            message: "the input of the failure".into(),
        });
    }
    for witness in error.context_witnesses().iter().take(8) {
        if let Some(span) = &witness.input_span {
            related.push(Related {
                path: path.into(),
                range: input_range(input, &span.bytes, encoding),
                message: format!("inside {}", witness_path(&witness.path)),
            });
        }
    }
    related
}

fn witness_path(path: &[gecode_iris_core::PathElement]) -> String {
    let mut text = String::new();
    for part in path.iter().take(32) {
        match part {
            gecode_iris_core::PathElement::Field(name) => {
                if !text.is_empty() {
                    text.push('.');
                }
                text.push_str(&bounded(name, 100));
            }
            gecode_iris_core::PathElement::Index(index) => text.push_str(&format!("[{index}]")),
        }
    }
    if path.len() > 32 {
        text.push_str(" …");
    }
    text
}

/// The range of `bytes` of `input`, whose lines end at CR, LF or CRLF, in
/// the negotiated encoding. Invalid UTF-8 counts as replacement characters.
fn input_range(input: &[u8], bytes: &std::ops::Range<usize>, encoding: PositionEncoding) -> Range {
    let start = bytes.start.min(input.len());
    let end = bytes.end.clamp(start, input.len());
    let position = |offset: usize| {
        let mut line = 0;
        let mut line_start = 0;
        let mut at = 0;
        while at < offset {
            match input[at] {
                b'\n' => {
                    line += 1;
                    line_start = at + 1;
                }
                b'\r' if input.get(at + 1) != Some(&b'\n') => {
                    line += 1;
                    line_start = at + 1;
                }
                _ => {}
            }
            at += 1;
        }
        let prefix = String::from_utf8_lossy(&input[line_start..offset]);
        let character = match encoding {
            PositionEncoding::Utf8 => prefix.len(),
            PositionEncoding::Utf16 => prefix.encode_utf16().count(),
        };
        Position::new(line, character as u32)
    };
    Range::new(position(start), position(end))
}

enum Acquire {
    Io(std::io::Error),
    TooLarge,
}
fn acquire(path: &Path, token: &CancellationToken, limit: u64) -> Result<Vec<u8>, Acquire> {
    // Refuse devices/FIFOs before opening. OS metadata/open/read can still block.
    let metadata = std::fs::metadata(path).map_err(Acquire::Io)?;
    if !metadata.is_file() {
        return Err(Acquire::Io(std::io::Error::other(
            "sample is not a regular file",
        )));
    }
    if metadata.len() > limit {
        return Err(Acquire::TooLarge);
    }
    let mut file = std::fs::File::open(path).map_err(Acquire::Io)?;
    if !file.metadata().map_err(Acquire::Io)?.is_file() {
        return Err(Acquire::Io(std::io::Error::other(
            "sample is not a regular file",
        )));
    }
    let mut bytes = Vec::new();
    let mut chunk = [0; 64 * 1024];
    loop {
        if token.is_cancelled() {
            return Err(Acquire::Io(std::io::Error::other("sample read cancelled")));
        }
        let count = file.read(&mut chunk).map_err(Acquire::Io)?;
        if count == 0 {
            return Ok(bytes);
        }
        // The file can grow after its metadata was read.
        if (bytes.len() + count) as u64 > limit {
            return Err(Acquire::TooLarge);
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
}

pub(crate) fn install(document: &mut Document, outputs: Vec<ReadOutput>, positions: &Positions) {
    document.samples.outcomes = outputs
        .into_iter()
        .zip(&document.samples.directives)
        .map(|(output, directive)| match output {
            ReadOutput::Skipped => Outcome::Pending,
            ReadOutput::Success { preview, hint } => Outcome::Success { preview, hint },
            ReadOutput::Failed { failure, related } => {
                let related = related
                    .into_iter()
                    .filter_map(|related| {
                        Some(DiagnosticRelatedInformation {
                            location: Location::new(
                                formatting::file_uri(&related.path)?,
                                related.range,
                            ),
                            message: related.message,
                        })
                    })
                    .collect();
                Outcome::Failed(crate::diagnostic::sample_failure(
                    &failure,
                    directive,
                    &document.source,
                    &document.lines,
                    positions,
                    related,
                ))
            }
            ReadOutput::FileError(message) => Outcome::Failed(crate::diagnostic::sample_file(
                &message, directive, positions,
            )),
            ReadOutput::Limit(message) => Outcome::Failed(crate::diagnostic::sample_limit(
                &message, directive, positions,
            )),
        })
        .collect();
}

pub(crate) fn bounded(text: &str, bytes: usize) -> String {
    // Inspect at most bytes+one scalar; never count the unbounded suffix.
    let mut out = String::new();
    for c in text.chars() {
        if out.len() + c.len_utf8() > bytes.saturating_sub(3) {
            out.push('…');
            break;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{LineIndex, PositionEncoding};

    /// The URI of a reader spec, and a library beside it.
    const READER: &str = if cfg!(windows) {
        "file:///C:/tmp/reader.iris"
    } else {
        "file:///tmp/reader.iris"
    };
    const LIBRARY: &str = if cfg!(windows) {
        "C:\\tmp\\lib.iris-library"
    } else {
        "/tmp/lib.iris-library"
    };

    fn directives(source: &str) -> Directives {
        let parsed = gecode_iris_syntax::parse(
            source.as_bytes(),
            "spec",
            gecode_iris_syntax::LanguageVersion::V1_0,
        )
        .unwrap();
        let positions = Positions::new(source, &LineIndex::new(source), PositionEncoding::Utf16);
        let uri = READER.parse().unwrap();
        parse(parsed.syntax(), &uri, &positions)
    }

    #[test]
    fn directive_traversal_and_tokenizing_scale_linearly() {
        let measure = |n: usize| {
            let source = format!(
                "let label=\"{}\" x:int\n{}",
                "a".repeat(n * 32),
                "# iris: sample \"with spaces\" index=2 param p=3 unknown\n".repeat(n)
            );
            let parsed = gecode_iris_syntax::parse(
                source.as_bytes(),
                "spec",
                gecode_iris_syntax::LanguageVersion::V1_0,
            )
            .unwrap();
            let positions =
                Positions::new(&source, &LineIndex::new(&source), PositionEncoding::Utf16);
            let uri = READER.parse().unwrap();
            let mut work = ParseWork::default();
            let directives = parse_counted(parsed.syntax(), &uri, &positions, &mut work);
            assert_eq!(directives.samples.len(), n);
            (source.len(), work.visits)
        };
        let (small_bytes, small) = measure(128);
        let (large_bytes, large) = measure(512);
        assert!(large_bytes >= small_bytes * 3);
        assert!(large <= small * 6, "{small} -> {large}");
    }
    #[test]
    fn quoted_components_preserve_backslashes_and_empty_parameter_values() {
        let mut work = ParseWork::default();
        assert_eq!(
            words(r#"sample "a\b c" key="named item" param p="""#, &mut work).unwrap(),
            ["sample", "a\\b c", "key=named item", "param", "p="]
        );
        let markup = markup("``` injected ```".into(), true);
        assert!(markup.value.starts_with("````\n"));
    }
    #[test]
    fn samples_select_by_index_or_key_and_name_the_replacement_of_instance() {
        let found = directives(
            "# iris: sample a index=2\n# iris: sample b key=ft06\n# iris: sample c instance=2\n# iris: sample d index=1 key=x\n# iris: library lib.iris-library\n",
        );
        let [a, b, c, d] = &found.samples[..] else {
            panic!("four samples")
        };
        assert_eq!(a.selection, Some(Selection::Index(2)));
        assert!(a.label.starts_with("sample a index=2"));
        assert_eq!(b.selection, Some(Selection::Key("ft06".into())));
        assert!(c.path.is_none());
        assert!(
            c.issues[0]
                .message
                .contains("index=N (zero-based) or key=K")
        );
        assert!(d.path.is_none());
        assert_eq!(found.libraries.len(), 1);
        assert_eq!(found.libraries[0].path.as_deref(), Some(Path::new(LIBRARY)));
    }
    #[test]
    fn default_limits_are_finite() {
        assert_eq!(
            DEFAULT_LIMITS,
            Limits {
                work: 10_000_000,
                sample_bytes: 64 * 1024 * 1024,
                library_bytes: 1024 * 1024,
            }
        );
    }
    #[test]
    fn input_ranges_count_lines_and_negotiated_units() {
        let input = "a\r\nbé😀x\ry".as_bytes();
        let x = input.iter().position(|&byte| byte == b'x').unwrap();
        assert_eq!(
            input_range(input, &(x..x + 1), PositionEncoding::Utf16),
            Range::new(Position::new(1, 4), Position::new(1, 5))
        );
        assert_eq!(
            input_range(input, &(x..x + 1), PositionEncoding::Utf8),
            Range::new(Position::new(1, 7), Position::new(1, 8))
        );
        let y = input.len() - 1;
        assert_eq!(
            input_range(input, &(y..y + 1), PositionEncoding::Utf16).start,
            Position::new(2, 0)
        );
    }
}
