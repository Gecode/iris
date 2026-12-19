//! Literals: expected tokens, `line of` lines and whole-line patterns.
//!
//! A pattern first matches the structure of the trimmed line, then converts
//! its captures from left to right, so a capture's bounds can use the
//! captures before it.
use super::{Evaluated, Execution, PathPart, Selection};
use crate::Failure;
use gecode_iris_sema::prepare::{Pattern, PatternItem, Reader, ReaderKind as R, Target};
use gecode_iris_syntax::TextRange;
use std::ops::Range;

impl<'a> Execution<'a> {
    /// Consume one token equal to `text`.
    pub(super) fn expect(&mut self, text: &str, span: TextRange) -> Result<(), Failure> {
        let Some(token) = self.cursor.next_token()? else {
            return Err(self.cursor_error("E-INPUT-MISSING", "expected a literal token", span));
        };
        if &self.cursor.bytes[token.clone()] != text.as_bytes() {
            return Err(self.input_error(
                "E-INPUT-LITERAL",
                "the token does not match the expected literal",
                span,
                token,
            ));
        }
        self.cursor.offset = token.end;
        Ok(())
    }
    /// Consume one line of copies of `symbol` after trimming its padding.
    pub(super) fn line_of(
        &mut self,
        keyword: TextRange,
        symbol: char,
        span: TextRange,
    ) -> Result<(), Failure> {
        self.begin_line(keyword)?;
        let line = self.cursor.trimmed_rest();
        let text = super::scalar::text(&self.cursor, line.clone());
        if text.is_empty() || text.chars().any(|c| c != symbol) {
            return Err(self.input_error(
                "E-INPUT-LITERAL",
                "the line does not match the repeated character",
                span,
                line,
            ));
        }
        self.cursor.offset = self.cursor.rest_of_line().end;
        self.end_line(keyword)
    }
    /// Match one line against `pattern`, writing its captures to the
    /// fields of the record `column` and binding them in the innermost scope.
    pub(super) fn pattern(
        &mut self,
        keyword: TextRange,
        pattern: &'a Pattern,
        column: usize,
    ) -> Result<(), Failure> {
        self.begin_line(keyword)?;
        let line = self.cursor.trimmed_rest();
        let Some(captures) = self.structure(&pattern.items, line.clone())? else {
            return Err(self.input_error(
                "E-INPUT-LITERAL",
                "the line does not match the pattern",
                pattern.span,
                line,
            ));
        };
        self.captures(pattern, captures, column)?;
        self.cursor.offset = self.cursor.rest_of_line().end;
        self.end_line(keyword)
    }
    /// Convert the `captures` of `pattern` from left to right, writing them
    /// to the fields of the record `column` and binding them in the
    /// innermost scope.
    pub(super) fn captures(
        &mut self,
        pattern: &'a Pattern,
        captures: Vec<Range<usize>>,
        column: usize,
    ) -> Result<(), Failure> {
        for ((reader, target), bytes) in capture_readers(pattern).zip(captures) {
            self.charge()?;
            let reader = reader.base();
            match target {
                Some(target) => {
                    self.path.push(PathPart::Field(&target.name));
                    let limits = self.limits(reader)?;
                    let value = self.convert(reader, &limits, bytes.clone())?;
                    self.path.pop();
                    let field = self.record_field(column, target.field);
                    let row = self.columns[field].len();
                    self.store(field, value, bytes);
                    self.bindings
                        .push(Evaluated::Stored(Selection::new(field, row)));
                }
                None => {
                    let limits = self.limits(reader)?;
                    self.convert(reader, &limits, bytes)?;
                }
            }
        }
        Ok(())
    }
    /// The capture slices of an item matching `pattern` by spelling alone,
    /// as a choice tests its branches, or `None`.
    pub(super) fn spelled(
        &mut self,
        pattern: &Pattern,
        item: Range<usize>,
    ) -> Result<Option<Vec<Range<usize>>>, Failure> {
        let Some(captures) = self.structure(&pattern.items, item)? else {
            return Ok(None);
        };
        let spelled = capture_readers(pattern)
            .zip(&captures)
            .all(|((reader, _), bytes)| self.spells(reader.base(), bytes.clone()));
        Ok(spelled.then_some(captures))
    }
    /// The capture slices of a line matching `items`, or `None`.
    fn structure(
        &mut self,
        items: &[PatternItem],
        line: Range<usize>,
    ) -> Result<Option<Vec<Range<usize>>>, Failure> {
        let bytes = &self.cursor.bytes[..line.end];
        let blanks = |mut at: usize| {
            while at < line.end && matches!(bytes[at], b' ' | b'\t') {
                at += 1;
            }
            at
        };
        let mut at = line.start;
        let mut captures = Vec::new();
        for (index, item) in items.iter().enumerate() {
            self.cursor.charge()?;
            match item {
                PatternItem::Text(text) => {
                    for piece in text.split_inclusive(':') {
                        let (literal, colon) = match piece.strip_suffix(':') {
                            Some(literal) => (literal, true),
                            None => (piece, false),
                        };
                        if !bytes[at..].starts_with(literal.as_bytes()) {
                            return Ok(None);
                        }
                        at += literal.len();
                        if colon {
                            at = blanks(at);
                            if bytes.get(at) != Some(&b':') {
                                return Ok(None);
                            }
                            at = blanks(at + 1);
                        }
                    }
                }
                PatternItem::Blank { optional } => {
                    let end = blanks(at);
                    if end == at && !optional {
                        return Ok(None);
                    }
                    at = end;
                }
                PatternItem::Capture { reader, .. } => {
                    if matches!(reader.base().kind, R::Rest) {
                        captures.push(at..line.end);
                        at = line.end;
                        continue;
                    }
                    let mut end = at;
                    while end < line.end && !matches!(bytes[end], b' ' | b'\t') {
                        end += 1;
                    }
                    if let Some(PatternItem::Text(text)) = items.get(index + 1) {
                        let first = text.chars().next().expect("nonempty text");
                        let mut delimiter = [0; 4];
                        let delimiter = first.encode_utf8(&mut delimiter).as_bytes();
                        match bytes[at..end]
                            .windows(delimiter.len())
                            .position(|window| window == delimiter)
                        {
                            Some(offset) => end = at + offset,
                            None => return Ok(None),
                        }
                    }
                    if end == at {
                        return Ok(None);
                    }
                    captures.push(at..end);
                    at = end;
                }
            }
        }
        Ok((at == line.end).then_some(captures))
    }
}
/// The reader and target of each capture of `pattern`, in order.
fn capture_readers(pattern: &Pattern) -> impl Iterator<Item = (&Reader, &Option<Target>)> {
    pattern.items.iter().filter_map(|item| match item {
        PatternItem::Capture { reader, target } => Some((&**reader, target)),
        _ => None,
    })
}
