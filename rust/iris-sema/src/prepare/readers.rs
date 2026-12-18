//! Readers: scalars, repetitions, matrices, lines, records and named
//! readers, and the static input start of each.
use super::{
    Adjustment, Constant, Count, Expression, InputStart, LineContext, Reader, ReaderKind, Resolver,
    RowBoundary, Schema, Statement, keyword, scope::Entry, span, tokens,
};
use crate::{Error, ErrorCode};
use gecode_iris_syntax::{DecodedString, SyntaxKind as K, SyntaxNode, TextRange};
use std::sync::Arc;

impl Resolver<'_> {
    /// Resolve the reader of a `Type` node, or a reader node itself.
    pub(super) fn reader(
        &mut self,
        node: &SyntaxNode,
        context: LineContext,
    ) -> Result<Reader, Error> {
        let (node, adjustment) = if node.kind() == K::Type {
            let mut children = node.children();
            (
                children.next().expect("reader in a type"),
                children.find(|child| child.kind() == K::Adjustment),
            )
        } else {
            (node.clone(), None)
        };
        let reader_span = span(&node);
        let (kind, schema) = match node.kind() {
            K::BaseType => match node.to_string().trim() {
                "int" => (self.int(None, adjustment.as_ref())?, Schema::Int),
                "word" => (ReaderKind::Word, Schema::String),
                "rest" => {
                    self.inside_line(reader_span, context)?;
                    (ReaderKind::Rest, Schema::String)
                }
                "raw" => {
                    self.inside_line(reader_span, context)?;
                    (ReaderKind::Raw, Schema::String)
                }
                _ => return Err(self.unsupported(reader_span, "this reader")),
            },
            K::Range => (self.int(Some(&node), adjustment.as_ref())?, Schema::Int),
            K::Vocabulary => (self.vocabulary(&node)?, Schema::String),
            K::TypeName => {
                let name = tokens(&node.first_child().expect("type name"))[0].clone();
                return self.named(name.text(), name.text_range(), context);
            }
            K::ArrayReader => return self.repeat(&node, context),
            K::Matrix => return self.matrix(&node, context),
            K::LineReader => return self.line_reader(&node, context),
            K::Block => {
                let block = self.record(&node, context)?;
                let schema = Schema::Record(block.fields.clone());
                (ReaderKind::Record(block), schema)
            }
            _ => return Err(self.unsupported(reader_span, "this reader")),
        };
        Ok(Reader {
            kind,
            schema,
            span: reader_span,
        })
    }
    /// Fail unless a reader of a line's remainder is inside a bounded line.
    fn inside_line(&self, span: TextRange, context: LineContext) -> Result<(), Error> {
        if context == LineContext::Unbounded {
            return Err(self.error(ErrorCode::Context, span, "this reader needs a bounded line"));
        }
        Ok(())
    }
    /// An int reader, bounded by `range` when there is one.
    fn int(
        &mut self,
        range: Option<&SyntaxNode>,
        adjustment: Option<&SyntaxNode>,
    ) -> Result<ReaderKind, Error> {
        let (mut lower, mut upper, mut exclusive) = (None, None, false);
        if let Some(range) = range {
            let operator = tokens(range)[0].clone();
            exclusive = operator.text() == "..<";
            for bound in range.children() {
                let expression = self.expression(&bound)?;
                self.require(&expression, &Schema::Int)?;
                if span(&bound).start() < operator.text_range().start() {
                    lower = Some(expression);
                } else {
                    upper = Some(expression);
                }
            }
        }
        let adjustment = match adjustment {
            Some(node) => {
                let amount = self.expression(&node.first_child().expect("adjustment amount"))?;
                self.require(&amount, &Schema::Int)?;
                Some(Adjustment {
                    amount,
                    keyword: tokens(node)[0].text_range(),
                })
            }
            None => None,
        };
        Ok(ReaderKind::Int {
            lower,
            upper,
            exclusive,
            adjustment,
        })
    }
    /// `one of "a" | "b"`: distinct words read as text.
    fn vocabulary(&self, node: &SyntaxNode) -> Result<ReaderKind, Error> {
        if let Some(indices) = keyword(node, "as") {
            return Err(self.deferred(indices, "reading a vocabulary as indices", "v1-026"));
        }
        let labels = node
            .children()
            .find(|child| child.kind() == K::Labels)
            .expect("vocabulary words");
        let mut words: Vec<String> = Vec::new();
        for token in tokens(&labels)
            .into_iter()
            .filter(|t| t.kind() == K::String)
        {
            let word = DecodedString::new(token.text()).text;
            if words.contains(&word) {
                return Err(self.error(
                    ErrorCode::NameConflict,
                    token.text_range(),
                    "this word is already in the vocabulary",
                ));
            }
            words.push(word);
        }
        Ok(ReaderKind::OneOf(words))
    }
    /// A named reader, expanded for this use in the view of its definition.
    fn named(
        &mut self,
        name: &str,
        use_span: TextRange,
        context: LineContext,
    ) -> Result<Reader, Error> {
        match self.scopes.lookup(name) {
            None => Err(self.error(ErrorCode::Name, use_span, "unknown reader")),
            Some((_, Entry::Value { .. })) => {
                Err(self.error(ErrorCode::Type, use_span, "a value is not a reader"))
            }
            Some((_, Entry::Type(index))) => {
                let index = *index;
                self.expand(index, context, use_span)
            }
        }
    }
    pub(super) fn expand(
        &mut self,
        index: usize,
        context: LineContext,
        use_span: TextRange,
    ) -> Result<Reader, Error> {
        let inner = match self.scopes.expansion(index, context) {
            Some(inner) => inner,
            None => {
                let node = self.scopes.definition(index).node.clone();
                let saved = self.scopes.enter_definition(index);
                let resolved = self.reader(&node, context);
                self.scopes.leave_definition(saved);
                let inner = Arc::new(resolved?);
                self.scopes.remember(index, context, inner.clone());
                inner
            }
        };
        Ok(Reader {
            schema: inner.schema.clone(),
            kind: ReaderKind::Named(inner),
            span: use_span,
        })
    }
    /// A matrix of int cells. Packed layouts are not implemented yet.
    fn matrix(&mut self, node: &SyntaxNode, context: LineContext) -> Result<Reader, Error> {
        let mut dimensions = node
            .children()
            .find(|child| child.kind() == K::Dimension)
            .expect("matrix dimensions")
            .children();
        let mut dimension = |resolver: &mut Self| -> Result<Expression, Error> {
            let size = resolver.expression(&dimensions.next().expect("matrix dimension"))?;
            resolver.require(&size, &Schema::Int)?;
            Ok(size)
        };
        let rows = dimension(self)?;
        let columns = dimension(self)?;
        if let Some(layout) = node.children().find(|child| child.kind() == K::Layout) {
            return Err(self.unsupported(span(&layout), "a packed matrix layout"));
        }
        let boundary = match (keyword(node, "strict"), keyword(node, "wrapped")) {
            (Some(keyword), _) => RowBoundary::Strict { keyword },
            (_, Some(keyword)) => RowBoundary::Wrapped { keyword },
            (None, None) => RowBoundary::Free,
        };
        if let RowBoundary::Strict { keyword } | RowBoundary::Wrapped { keyword } = boundary {
            self.line_boundary(keyword, context)?;
        }
        let element_node = node
            .children()
            .find(|child| child.kind() == K::Type)
            .expect("matrix element");
        let element = self.reader(&element_node, context)?;
        if !matches!(element.base().kind, ReaderKind::Int { .. }) {
            return Err(self.error(ErrorCode::Type, element.span, "a matrix reads int cells"));
        }
        Ok(Reader {
            schema: Schema::Matrix(Box::new(element.schema.clone())),
            kind: ReaderKind::Matrix {
                rows,
                columns,
                element: Box::new(element),
                boundary,
            },
            span: span(node),
        })
    }
    fn line_reader(&mut self, node: &SyntaxNode, context: LineContext) -> Result<Reader, Error> {
        let keyword = keyword(node, "line").expect("line keyword");
        self.line_boundary(keyword, context)?;
        let child = node.children().next().expect("line contents");
        if child.kind() == K::Pattern {
            self.scopes.push();
            let mut fields = self.new_fields();
            let pattern = self.pattern(&child, &mut fields.target())?;
            self.scopes.pop();
            return Ok(Reader {
                kind: ReaderKind::Pattern { keyword, pattern },
                schema: Schema::Record(fields.into_fields()),
                span: span(node),
            });
        }
        let element = self.reader(&child, LineContext::Bounded)?;
        Ok(Reader {
            schema: element.schema.clone(),
            kind: ReaderKind::Line {
                keyword,
                element: Box::new(element),
            },
            span: span(node),
        })
    }
    fn repeat(&mut self, node: &SyntaxNode, context: LineContext) -> Result<Reader, Error> {
        let children: Vec<_> = node.children().collect();
        let (element_node, head) = children.split_last().expect("element reader");
        let words = tokens(node);
        let brackets = TextRange::new(
            words[0].text_range().start(),
            words
                .iter()
                .find(|token| token.text() == "]")
                .expect("closing bracket")
                .text_range()
                .end(),
        );
        let index = words
            .iter()
            .position(|token| token.text() == "as")
            .map(|at| words[at + 1].clone());
        let count = match head.first() {
            None => None,
            Some(until) if until.kind() == K::Until => None,
            Some(range) if range.kind() == K::Range => {
                Some(Count::Read(Box::new(self.reader(range, context)?)))
            }
            Some(expression) => {
                let count = self.expression(expression)?;
                self.require(&count, &Schema::Int)?;
                Some(Count::Evaluated(count))
            }
        };
        if let Some(name) = &index {
            self.bindable(name)?;
            self.scopes.push();
            self.scopes.bind_value(name.text(), Schema::Int);
        }
        let element = self.reader(element_node, context);
        if index.is_some() {
            self.scopes.pop();
        }
        let element = element?;
        let count = match (count, head.first()) {
            (Some(count), _) => count,
            (None, Some(until)) => self.until(until, &element, context)?,
            (None, None) => {
                if matches!(element.base().kind, ReaderKind::Raw | ReaderKind::Rest) {
                    return Err(self.error(
                        ErrorCode::Context,
                        element.span,
                        "an open repetition cannot read the whole line",
                    ));
                }
                let Some(start) = start(&element) else {
                    return Err(self.error(
                        ErrorCode::Context,
                        brackets,
                        "an open repetition needs an element that reads input",
                    ));
                };
                Count::Open { start, brackets }
            }
        };
        Ok(Reader {
            schema: Schema::Array(Box::new(element.schema.clone())),
            kind: ReaderKind::Repeat {
                count,
                index: index.is_some(),
                element: Box::new(element),
            },
            span: span(node),
        })
    }
    /// `[until blank]`, `[until blank or eof]` or `[until sentinel]`.
    fn until(
        &self,
        node: &SyntaxNode,
        element: &Reader,
        context: LineContext,
    ) -> Result<Count, Error> {
        let keyword = tokens(node)[0].text_range();
        let Some(value) = node.children().next() else {
            if self.settings.ignore_blank_lines || context == LineContext::Bounded {
                return Err(self.error(
                    ErrorCode::Context,
                    keyword,
                    "a blank line cannot delimit here",
                ));
            }
            if !matches!(start(element), Some(InputStart::Line { .. })) {
                return Err(self.error(
                    ErrorCode::Context,
                    keyword,
                    "a blank-delimited repetition reads whole lines",
                ));
            }
            return Ok(Count::UntilBlank {
                or_eof: keyword_in(node, "eof"),
                keyword,
            });
        };
        let value = self.constant(&value)?;
        let matches = matches!(
            (&value, &element.base().kind),
            (Constant::Int(_), ReaderKind::Int { .. }) | (Constant::String(_), ReaderKind::Word)
        );
        if !matches {
            return Err(self.error(
                ErrorCode::Type,
                element.span,
                "the sentinel does not match the element reader",
            ));
        }
        Ok(Count::Sentinel { value, keyword })
    }
    /// An int or string literal, such as a sentinel or a default.
    pub(super) fn constant(&self, node: &SyntaxNode) -> Result<Constant, Error> {
        let (negative, literal) = if node.kind() == K::Unary {
            (true, node.first_child().expect("negated literal"))
        } else {
            (false, node.clone())
        };
        let token = tokens(&literal)[0].clone();
        match token.kind() {
            K::String if !negative => Ok(Constant::String(DecodedString::new(token.text()).text)),
            K::Integer => {
                let text = if negative {
                    format!("-{}", token.text())
                } else {
                    token.text().into()
                };
                text.parse().map(Constant::Int).map_err(|_| {
                    self.error(
                        ErrorCode::Syntax(gecode_iris_syntax::DiagnosticCode::Number),
                        span(node),
                        "integer is outside the signed 64-bit range",
                    )
                })
            }
            _ => Err(self.error(
                ErrorCode::Type,
                span(node),
                "expected an int or a string literal",
            )),
        }
    }
}
/// The schema a successful read of `reader` delivers: its declared schema
/// with the fields its blocks' checks guarantee made required.
pub(super) fn public(reader: &Reader) -> Schema {
    match &reader.kind {
        ReaderKind::Record(block) => Schema::Record(block.public.clone()),
        ReaderKind::Repeat { element, .. } => Schema::Array(Box::new(public(element))),
        ReaderKind::Line { element, .. } => public(element),
        ReaderKind::Named(inner) => public(inner),
        _ => reader.schema.clone(),
    }
}
/// Whether `node` has a direct token spelled `text`.
fn keyword_in(node: &SyntaxNode, text: &str) -> bool {
    keyword(node, text).is_some()
}
/// The first input operation of `reader`, if it reads any input.
pub(super) fn start(reader: &Reader) -> Option<InputStart> {
    match &reader.kind {
        ReaderKind::Int { .. }
        | ReaderKind::Word
        | ReaderKind::OneOf(_)
        | ReaderKind::Rest
        | ReaderKind::Raw => Some(InputStart::Token),
        ReaderKind::Repeat { count, element, .. } => match count {
            Count::Evaluated(_) | Count::UntilBlank { .. } => start(element),
            Count::Read(_) | Count::Sentinel { .. } => Some(InputStart::Token),
            Count::Open { start, .. } => Some(*start),
        },
        ReaderKind::Matrix { boundary, .. } => match boundary {
            RowBoundary::Free => Some(InputStart::Token),
            RowBoundary::Strict { keyword } | RowBoundary::Wrapped { keyword } => {
                Some(InputStart::Line { keyword: *keyword })
            }
        },
        ReaderKind::Line { keyword, .. } | ReaderKind::Pattern { keyword, .. } => {
            Some(InputStart::Line { keyword: *keyword })
        }
        ReaderKind::Record(block) => {
            block
                .statements
                .iter()
                .find_map(|statement| match statement {
                    Statement::Read { reader, .. } | Statement::Inline { reader, .. } => {
                        start(reader)
                    }
                    Statement::Expect { .. } => Some(InputStart::Token),
                    Statement::LineOf { keyword, .. } | Statement::SkipBlankLines { keyword } => {
                        Some(InputStart::Line { keyword: *keyword })
                    }
                    Statement::Sections(sections) => Some(InputStart::Line {
                        keyword: sections.keyword,
                    }),
                    Statement::Compute { .. } | Statement::Check { .. } => None,
                })
        }
        ReaderKind::Named(inner) => start(inner),
    }
}
