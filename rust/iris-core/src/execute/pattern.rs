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
        self.charge_bytes(captures.iter().map(ExactSizeIterator::len).sum())?;
        let spelled = capture_readers(pattern)
            .zip(&captures)
            .all(|((reader, _), bytes)| self.spells(reader.base(), bytes.clone()));
        Ok(spelled.then_some(captures))
    }
    /// The capture slices of a line matching `items`, or `None`, charged by
    /// the bytes each item scans, since a choice matches the same line
    /// against each of its branches.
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
                        self.charge_bytes(literal.len())?;
                        if !bytes[at..].starts_with(literal.as_bytes()) {
                            return Ok(None);
                        }
                        at += literal.len();
                        if colon {
                            let end = blanks(at);
                            self.charge_bytes(end - at)?;
                            at = end;
                            if bytes.get(at) != Some(&b':') {
                                return Ok(None);
                            }
                            let end = blanks(at + 1);
                            self.charge_bytes(end - at)?;
                            at = end;
                        }
                    }
                }
                PatternItem::Blank { optional } => {
                    let end = blanks(at);
                    self.charge_bytes(end - at)?;
                    // The blank before a final `rest` matches zero when the
                    // rest is empty.
                    let empty_rest = at == line.end
                        && matches!(items.get(index + 1), Some(PatternItem::Capture { reader, .. })
                            if matches!(reader.base().kind, R::Rest));
                    if end == at && !optional && !empty_rest {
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
                    self.charge_bytes(end - at)?;
                    // Literal text right after the capture ends it at the
                    // first scalar of that text, which the token must hold.
                    // Optional blanks and then a colon end it at the token's
                    // first colon, if it holds one.
                    let delimiter = match (items.get(index + 1), items.get(index + 2)) {
                        (Some(PatternItem::Text(text)), _) => {
                            Some((text.chars().next().expect("nonempty text"), true))
                        }
                        (
                            Some(PatternItem::Blank { optional: true }),
                            Some(PatternItem::Text(text)),
                        ) if text.starts_with(':') => Some((':', false)),
                        _ => None,
                    };
                    if let Some((first, required)) = delimiter {
                        let mut delimiter = [0; 4];
                        let delimiter = first.encode_utf8(&mut delimiter).as_bytes();
                        self.charge_bytes(end - at)?;
                        match bytes[at..end]
                            .windows(delimiter.len())
                            .position(|window| window == delimiter)
                        {
                            Some(offset) => end = at + offset,
                            None if required => return Ok(None),
                            None => {}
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
