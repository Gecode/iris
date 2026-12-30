use super::{C, Check, K, PResult, Parser, Stream};
use crate::lexer::{decode_string, is_name, lex};
use crate::shown_text;
use std::ops::Range;

struct PatternItem {
    range: Range<usize>,
    kind: PatternItemKind,
}
enum PatternItemKind {
    Text,
    Blank,
    Capture {
        name: Range<usize>,
        capture_type: Range<usize>,
    },
}

impl Parser<'_> {
    /// Parse a pattern. To the grammar of the reader spec it is a complete
    /// string, so a malformed one is recorded and parsing goes on after it;
    /// only a nesting stop fails.
    pub(super) fn pattern(&mut self) -> PResult {
        if self.kind() != Some(K::String) {
            return self.fail(C::Syntax, "expected a line pattern (a string)");
        }
        self.trivia();
        let token = self.token().expect("pattern string").clone();
        let (decoded, boundaries) = decode_string(&self.stream.text[token.range.clone()]);
        let offsets: Vec<usize> = boundaries
            .into_iter()
            .map(|offset| self.stream.raw_offset(token.range.start + offset))
            .collect();
        let raw = self.stream.raw_range(token.range.clone());
        // Inside a capture the quotes are escaped, so they take two bytes.
        let last = token.range.end - 1;
        let open = self
            .stream
            .raw_range(token.range.start..token.range.start + 1);
        let close = self.stream.raw_range(last..token.range.end);
        self.start(K::Pattern);
        self.raw_token(K::Quote, open);
        // Complete structural validation precedes every capture's sub-lexer.
        match scan_pattern(&decoded) {
            Err(message) => {
                self.diagnostic_at(C::Pattern, message, &token);
                self.start(K::Error);
                self.raw_token(
                    K::PatternToken,
                    offsets[0]..*offsets.last().expect("nonempty boundary map"),
                );
                self.finish();
            }
            Ok(items) => {
                let first = self.diagnostics.len();
                for item in items {
                    // A failure has left its diagnostic.
                    let _ = self.pattern_item(item, &decoded, &offsets, token.line);
                }
                self.malformed_captures(first, raw.clone(), token.line);
            }
        }
        self.raw_token(K::Quote, close);
        self.finish();
        self.stream.pos += 1;
        if self.stopped { Err(()) } else { Ok(()) }
    }
    fn pattern_item(
        &mut self,
        item: PatternItem,
        decoded: &str,
        offsets: &[usize],
        line: usize,
    ) -> PResult {
        let mut valid = true;
        match item.kind {
            PatternItemKind::Text | PatternItemKind::Blank => {
                let kind = match item.kind {
                    PatternItemKind::Text => K::PatternText,
                    _ => K::PatternBlank,
                };
                self.start(kind);
                self.pattern_leaf(K::PatternToken, item.range, offsets);
                self.finish();
            }
            PatternItemKind::Capture { name, capture_type } => {
                self.start(K::Capture);
                self.pattern_leaf(K::Punct, item.range.start..name.start, offsets);
                self.pattern_leaf(K::Ident, name.clone(), offsets);
                self.pattern_leaf(K::Punct, name.end..capture_type.start, offsets);
                if self
                    .capture_type(
                        &decoded[capture_type.clone()],
                        &offsets[capture_type.start..=capture_type.end],
                        line,
                    )
                    .is_err()
                {
                    valid = false;
                }
                self.pattern_leaf(K::Punct, capture_type.end..item.range.end, offsets);
                self.finish();
            }
        }
        if valid { Ok(()) } else { Err(()) }
    }
    /// A malformed capture is invalid capture syntax: the diagnostics from
    /// `first` on select the entire quoted pattern at `raw` on `line`.
    fn malformed_captures(&mut self, first: usize, raw: Range<usize>, line: usize) {
        let range = crate::diagnostic::text_range(raw.start, raw.end);
        let column = self.source[..raw.start]
            .rsplit('\n')
            .next()
            .unwrap_or("")
            .len()
            + 1;
        // A nesting stop stays a stop.
        for diagnostic in &mut self.diagnostics[first..] {
            if diagnostic.code == C::Nesting {
                continue;
            }
            diagnostic.code = C::Pattern;
            diagnostic.range = range;
            diagnostic.location.line = line;
            diagnostic.location.column = Some(column);
        }
        for check in &mut self.checks {
            if matches!(check.kind, Check::Diagnostic(index)
                if index >= first && self.diagnostics[index].code != C::Nesting)
            {
                check.target = range.start();
                check.range = range;
                check.location.line = line;
            }
        }
    }
    fn pattern_leaf(&mut self, kind: K, range: Range<usize>, offsets: &[usize]) {
        if !range.is_empty() {
            self.raw_token(kind, offsets[range.start]..offsets[range.end]);
        }
    }
    fn capture_type(&mut self, text: &str, offsets: &[usize], line: usize) -> PResult {
        let mut lexed = lex(text, self.origin.clone());
        for token in &mut lexed.tokens {
            token.line += line - 1;
        }
        for mut diagnostic in lexed.diagnostics {
            let start = usize::from(diagnostic.range.start());
            let end = usize::from(diagnostic.range.end());
            diagnostic.range = crate::diagnostic::text_range(offsets[start], offsets[end]);
            diagnostic.location.line += line - 1;
            diagnostic.phase = crate::DiagnosticPhase::Parsing;
            self.checks.push(crate::ParseCheck {
                kind: Check::Diagnostic(self.diagnostics.len()),
                target: diagnostic.range.start(),
                owner: self.owner,
                range: diagnostic.range,
                location: diagnostic.location.clone(),
            });
            self.diagnostics.push(diagnostic);
        }
        let mut stream = Stream::new(text.into(), lexed.tokens);
        stream.raw_offsets = Some(offsets.to_vec());
        stream.eof_line += line - 1;
        let outer = std::mem::replace(&mut self.stream, stream);
        let result = if self.eof() {
            self.report(
                C::Pattern,
                "a capture needs a type after ':'".into(),
                offsets[text.len()]..offsets[text.len()],
                line,
            );
            Err(())
        } else {
            let target = self.raw_position();
            self.read_type().and_then(|_| {
                // A line break would start a statement, which has no place here.
                if self.eof() && !self.at_break() {
                    self.checkpoint(Check::CaptureForm, target);
                    Ok(())
                } else {
                    self.fail(
                        C::Pattern,
                        format!(
                            "expected the end of the capture type '{}'",
                            shown_text(text)
                        ),
                    )
                }
            })
        };
        self.rest();
        self.stream = outer;
        result
    }
}

/// Splits a decoded pattern into literal text, runs of spaces and tabs, and
/// captures `{name:T}`. `{{` and `}}` are literal braces within text.
fn scan_pattern(text: &str) -> Result<Vec<PatternItem>, String> {
    let invalid = |problem: &str| format!("{problem} in pattern \"{}\"", shown_text(text));
    let mut items: Vec<PatternItem> = Vec::new();
    let mut offset = 0;
    while offset < text.len() {
        let start = offset;
        let rest = &text[offset..];
        let kind = if rest.starts_with([' ', '\t']) {
            offset += rest.len() - rest.trim_start_matches([' ', '\t']).len();
            PatternItemKind::Blank
        } else if rest.starts_with('{') && !rest.starts_with("{{") {
            let end = offset
                + rest
                    .find('}')
                    .ok_or_else(|| invalid("unterminated capture"))?;
            let Some(colon) = text[offset..end].find(':') else {
                return Err(invalid("a capture needs a type after ':'"));
            };
            let name = offset + 1..offset + colon;
            if !is_name(&text[name.clone()]) {
                return Err(invalid(&format!(
                    "capture name '{}' is not a name",
                    shown_text(&text[name.clone()])
                )));
            }
            if items
                .last()
                .is_some_and(|item| matches!(item.kind, PatternItemKind::Capture { .. }))
            {
                return Err(invalid("adjacent captures"));
            }
            offset = end + 1;
            PatternItemKind::Capture {
                capture_type: name.end + 1..end,
                name,
            }
        } else {
            while offset < text.len() && !text[offset..].starts_with([' ', '\t']) {
                let rest = &text[offset..];
                if rest.starts_with("{{") || rest.starts_with("}}") {
                    offset += 2;
                } else if rest.starts_with('{') {
                    break;
                } else if rest.starts_with('}') {
                    return Err(invalid("a literal '}' must be written '}}'"));
                } else {
                    offset += rest.chars().next().expect("not EOF").len_utf8();
                }
            }
            PatternItemKind::Text
        };
        items.push(PatternItem {
            range: start..offset,
            kind,
        });
    }
    Ok(items)
}
