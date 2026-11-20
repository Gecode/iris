use crate::Error;
use gecode_iris_syntax::{Excerpt, FormatError, ParseError};

/// Keep reported coordinates in the header; locate the excerpt by raw span.
/// The excerpt and caret follow the policy of [`Excerpt`].
pub fn render_error(error: &Error, bytes: &[u8]) -> String {
    let mut header = String::new();
    for ch in error.to_string().chars() {
        if ch.is_control() {
            header.extend(ch.escape_default());
        } else {
            header.push(ch);
        }
    }
    format!(
        "{header}\n{}",
        render_excerpt(bytes, usize::from(error.range.start()))
    )
}

/// The two lines that show the reader-spec text `bytes` at byte `offset`: the
/// line holding it, after its line number, and a caret under the offset. The
/// excerpt and caret follow the policy of [`Excerpt`].
pub fn render_excerpt(bytes: &[u8], offset: usize) -> String {
    let offset = offset.min(bytes.len());
    let start = bytes[..offset]
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |p| p + 1);
    let line = bytes[..start].iter().filter(|&&b| b == b'\n').count() + 1;
    let excerpt = Excerpt::new(&bytes[start..], offset - start);
    let width = line.to_string().len();
    format!(
        "{line:>width$} | {}\n{:width$} | {:caret$}^",
        excerpt.text,
        "",
        "",
        caret = excerpt.caret
    )
}

/// Render syntax-only formatter failures with the same source excerpts as checking.
pub fn render_format_error(error: FormatError, bytes: &[u8], origin: &str) -> String {
    match error {
        FormatError::Source(ParseError::InvalidUtf8(diagnostic)) => {
            render_error(&crate::Error::from(&diagnostic), bytes)
        }
        FormatError::Syntax(diagnostics) => diagnostics
            .iter()
            .map(|diagnostic| render_error(&crate::Error::from(diagnostic), bytes))
            .collect::<Vec<_>>()
            .join("\n"),
        other => format!("{origin}: {other}"),
    }
}
