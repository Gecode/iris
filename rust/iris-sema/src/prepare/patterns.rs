//! Whole-line patterns: literal text, blanks and captures.
use super::{
    Pattern, PatternItem, ReaderKind, Resolver, Target, readers::layout_tree, span,
    statements::Fields, tokens,
};
use crate::{Error, ErrorCode, names::RecordSources};
use gecode_iris_syntax::{DecodedString, DiagnosticCode, SyntaxKind as K, SyntaxNode};

/// The reader form of a capture.
fn capture_form(capture: &SyntaxNode) -> SyntaxNode {
    capture
        .children()
        .find(|child| child.kind() == K::Type)
        .and_then(|reader| reader.first_child())
        .expect("capture reader form")
}

impl Resolver<'_> {
    /// What is wrong with the text of a pattern, whatever its names denote:
    /// the parser's error, a capture whose reader takes no single token, or
    /// `rest` before the end.
    pub(super) fn pattern_fault(&self, node: &SyntaxNode) -> Option<Error> {
        let pattern = span(node);
        // The outer grammar accepts the spec, so only the errors of patterns
        // are left, in source order.
        let diagnostics = self.parsed.diagnostics();
        if let Ok(index) = diagnostics
            .binary_search_by_key(&pattern.start(), |diagnostic| diagnostic.range.start())
        {
            return Some(Error::from(&diagnostics[index]));
        }
        let mut rest = false;
        for child in node.children() {
            let message = match child.kind() {
                K::PatternText | K::Capture if rest => {
                    "only the last capture can read the rest of the line"
                }
                K::Capture => {
                    let form = capture_form(&child);
                    let text = form.to_string();
                    rest = form.kind() == K::BaseType && text.trim() == "rest";
                    // A capture takes a built-in token reader, a numeric
                    // range, `rest` or a named scalar reader.
                    let token_reader = match form.kind() {
                        K::BaseType => text.trim() != "raw",
                        kind => matches!(
                            kind,
                            K::Range | K::Decimal | K::Layouts | K::Vocabulary | K::TypeName
                        ),
                    };
                    if token_reader {
                        continue;
                    }
                    "a capture reads one token or the rest of the line"
                }
                _ => continue,
            };
            return Some(self.error(ErrorCode::Syntax(DiagnosticCode::Pattern), pattern, message));
        }
        None
    }
    /// Resolve a pattern in the innermost scope. Each named capture becomes
    /// a field of `target` and is bound for the captures after it.
    pub(super) fn pattern(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
    ) -> Result<Pattern, Error> {
        // The span walks the whole pattern, so it is computed once.
        let pattern_span = span(node);
        // The tree of a malformed pattern is incomplete, so the pattern has
        // no items and binds no name. `literal_error` holds its error, or
        // one that starts before it.
        if self.pattern_fault(node).is_some() {
            return Ok(Pattern {
                items: Vec::new(),
                span: pattern_span,
            });
        }
        let mut items = Vec::new();
        for child in node.children() {
            match child.kind() {
                K::PatternText => {
                    let text = literal_text(&child.to_string());
                    if let Some(PatternItem::Text(previous)) = items.last_mut() {
                        previous.push_str(&text);
                    } else {
                        items.push(PatternItem::Text(text));
                    }
                }
                K::PatternBlank => {
                    if !matches!(items.last(), Some(PatternItem::Blank { .. })) {
                        items.push(PatternItem::Blank { optional: false });
                    }
                }
                K::Capture => items.push(self.capture(&child, target)?),
                _ => {}
            }
        }
        while matches!(items.first(), Some(PatternItem::Blank { .. })) {
            items.remove(0);
        }
        while matches!(items.last(), Some(PatternItem::Blank { .. })) {
            items.pop();
        }
        let final_rest = |item: &PatternItem| {
            matches!(item, PatternItem::Capture { reader, .. }
                if matches!(reader.base().kind, ReaderKind::Rest))
        };
        if items.iter().rev().skip(1).any(final_rest) {
            return Err(self.error(
                ErrorCode::Syntax(DiagnosticCode::Pattern),
                pattern_span,
                "only the last capture can read the rest of the line",
            ));
        }
        for at in 0..items.len() {
            let colon = |item: Option<&PatternItem>, before: bool| match item {
                Some(PatternItem::Text(text)) if before => text.ends_with(':'),
                Some(PatternItem::Text(text)) => text.starts_with(':'),
                _ => false,
            };
            let beside_colon = colon(at.checked_sub(1).and_then(|i| items.get(i)), true)
                || colon(items.get(at + 1), false);
            if let PatternItem::Blank { optional } = &mut items[at] {
                *optional = beside_colon;
            }
        }
        Ok(Pattern {
            items,
            span: pattern_span,
        })
    }
    /// A capture of `pattern`, whose span its malformed captures select.
    fn capture(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
    ) -> Result<PatternItem, Error> {
        let name = tokens(node)
            .into_iter()
            .find(|token| token.kind() == K::Ident)
            .expect("capture name");
        let type_node = node
            .children()
            .find(|child| child.kind() == K::Type)
            .expect("capture reader");
        let discarded = name.text() == "_";
        if !discarded {
            self.declarable(&name, target)?;
        }
        let reader = self.reader(&type_node, super::LineContext::Bounded)?;
        if !matches!(
            reader.base().kind,
            ReaderKind::Int { .. }
                | ReaderKind::BigInt { .. }
                | ReaderKind::Float { .. }
                | ReaderKind::Decimal { .. }
                | ReaderKind::Word
                | ReaderKind::OneOf { .. }
                | ReaderKind::Layouts(_)
                | ReaderKind::Rest
        ) {
            return Err(self.error(
                ErrorCode::Type,
                reader.span,
                "a capture reads one token or the rest of the line",
            ));
        }
        let target = (!discarded).then(|| Target {
            name: name.text().into(),
            field: self.declare_field(
                &name,
                &reader.schema,
                reader.schema.clone(),
                layout_tree(&reader),
                RecordSources::default(),
                target,
            ),
        });
        Ok(PatternItem::Capture { reader, target })
    }
}
/// The literal text of a pattern's raw source text, with its escapes and
/// doubled braces decoded.
fn literal_text(raw: &str) -> String {
    DecodedString::new(&format!("\"{raw}\""))
        .text
        .replace("{{", "{")
        .replace("}}", "}")
}
