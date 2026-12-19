//! Readers: scalars, repetitions, matrices, lines, records and named
//! readers, and the static input start of each.
use super::{
    Adjustment, CellOrder, ChoiceScope, Constant, Count, Expression, ExpressionKind, InputStart,
    KeyedRows, LayoutTable, Limit, LineContext, MatrixLayout, Reader, ReaderKind, Resolver,
    RowBoundary, Schema, Statement, Traversal, Triangle, VariantArm, keyword, scope::Entry, span,
    tokens,
};
use crate::{Error, ErrorCode};
use gecode_iris_syntax::{DecodedString, SyntaxKind as K, SyntaxNode, TextRange, TextSize};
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
                "int" => (
                    self.int(None, None, false, adjustment.as_ref())?,
                    Schema::Int,
                ),
                "float" => (
                    ReaderKind::Float {
                        lower: None,
                        upper: None,
                        exclusive: false,
                    },
                    Schema::Float,
                ),
                "bigint" => (
                    ReaderKind::BigInt {
                        lower: None,
                        upper: None,
                        exclusive: false,
                    },
                    Schema::BigInt,
                ),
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
            K::Range => self.range(&node, adjustment.as_ref())?,
            K::Decimal => self.decimal(&node)?,
            K::Vocabulary => self.vocabulary(&node)?,
            K::Alphabet => {
                self.inside_line(reader_span, context)?;
                self.characters(&node)?
            }
            K::Layouts => (
                ReaderKind::Layouts(Arc::new(self.layouts(&node)?)),
                Schema::String,
            ),
            K::Conditional => return self.conditional(&node, context),
            K::Keyed => return self.keyed_rows(&node, context),
            K::TypeName => {
                let name = tokens(&node.first_child().expect("type name"))[0].clone();
                return self.named(name.text(), name.text_range(), context);
            }
            K::ArrayReader => return self.repeat(&node, context),
            K::Matrix => return self.matrix(&node, context),
            K::LineReader => return self.line_reader(&node, context),
            K::Choice => return self.choice(&node, context),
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
    /// A numeric range: an int, bigint or float reader, as the common type
    /// of its bounds says.
    fn range(
        &mut self,
        range: &SyntaxNode,
        adjustment: Option<&SyntaxNode>,
    ) -> Result<(ReaderKind, Schema), Error> {
        let operator = tokens(range)[0].clone();
        let exclusive = operator.text() == "..<";
        let (mut lower, mut upper) = (None, None);
        for bound in range.children() {
            let expression = self.expression(&bound)?;
            if span(&bound).start() < operator.text_range().start() {
                lower = Some(expression);
            } else {
                upper = Some(expression);
            }
        }
        let schemas: Vec<_> = [&lower, &upper]
            .into_iter()
            .flatten()
            .map(|bound| bound.schema.operand().clone())
            .collect();
        let schema = match schemas.as_slice() {
            [schema @ (Schema::Int | Schema::BigInt | Schema::Float)] => schema.clone(),
            [left @ (Schema::Int | Schema::BigInt | Schema::Float), right] if left == right => {
                left.clone()
            }
            _ => {
                return Err(self.error(
                    ErrorCode::Type,
                    span(range),
                    "the bounds of a range need one numeric type",
                ));
            }
        };
        if schema == Schema::Int {
            let kind = self.int(lower, upper, exclusive, adjustment)?;
            return Ok((kind, Schema::Int));
        }
        if let Some(adjustment) = adjustment {
            return Err(self.error(
                ErrorCode::Type,
                span(adjustment),
                "only an int reader can subtract",
            ));
        }
        let kind = if schema == Schema::BigInt {
            ReaderKind::BigInt {
                lower,
                upper,
                exclusive,
            }
        } else {
            ReaderKind::Float {
                lower,
                upper,
                exclusive,
            }
        };
        Ok((kind, schema))
    }
    /// An int reader with resolved int bounds, if any.
    fn int(
        &mut self,
        lower: Option<Expression>,
        upper: Option<Expression>,
        exclusive: bool,
        adjustment: Option<&SyntaxNode>,
    ) -> Result<ReaderKind, Error> {
        for bound in [&lower, &upper].into_iter().flatten() {
            self.require(bound, &Schema::Int)?;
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
    /// `decimal places p`, with an optional comparison or `in` range that
    /// bounds the stored int.
    fn decimal(&mut self, node: &SyntaxNode) -> Result<(ReaderKind, Schema), Error> {
        let places = tokens(node)
            .into_iter()
            .find(|token| token.kind() == K::Integer)
            .expect("decimal places");
        let places = places
            .text()
            .parse::<u8>()
            .ok()
            .filter(|places| *places <= 18)
            .ok_or_else(|| {
                self.error(
                    ErrorCode::Syntax(gecode_iris_syntax::DiagnosticCode::Number),
                    places.text_range(),
                    "a decimal has 0 through 18 places",
                )
            })?;
        let (mut lower, mut upper) = (None, None);
        if let Some(bound) = node.children().find(|child| child.kind() == K::Bound) {
            let operator = tokens(&bound)[0].clone();
            let limit = |resolver: &mut Self, node: &SyntaxNode, exclusive: bool| {
                let value = resolver.expression(node)?;
                resolver.require(&value, &Schema::Int)?;
                Ok::<_, Error>(Some(Limit { value, exclusive }))
            };
            let operand = bound.first_child().expect("decimal bound");
            match operator.text() {
                ">" | ">=" => lower = limit(self, &operand, operator.text() == ">")?,
                "<" | "<=" => upper = limit(self, &operand, operator.text() == "<")?,
                _ => {
                    let exclusive = tokens(&operand)[0].text() == "..<";
                    let mut ends = operand.children();
                    lower = limit(self, &ends.next().expect("lower end"), false)?;
                    upper = limit(self, &ends.next().expect("upper end"), exclusive)?;
                }
            }
        }
        Ok((
            ReaderKind::Decimal {
                places,
                lower,
                upper,
            },
            Schema::Decimal { places },
        ))
    }
    /// `layouts { "WORD" => ORDER, ... }` with distinct words.
    fn layouts(&self, node: &SyntaxNode) -> Result<LayoutTable, Error> {
        let mut entries: Vec<(String, CellOrder)> = Vec::new();
        for packing in node.children().filter(|child| child.kind() == K::Packing) {
            let words = tokens(&packing);
            let word = DecodedString::new(words[0].text()).text;
            if entries.iter().any(|(entry, _)| *entry == word) {
                return Err(self.error(
                    ErrorCode::NameConflict,
                    words[0].text_range(),
                    "this word already names a layout",
                ));
            }
            let has = |text: &str| words.iter().any(|token| token.text() == text);
            let order = if has("full") {
                CellOrder::Full
            } else {
                CellOrder::Packed {
                    triangle: if has("lower") {
                        Triangle::Lower
                    } else {
                        Triangle::Upper
                    },
                    diagonal: has("diagonal"),
                    traversal: if has("rows") {
                        Traversal::Rows
                    } else {
                        Traversal::Columns
                    },
                }
            };
            entries.push((word, order));
        }
        Ok(LayoutTable { entries })
    }
    /// `if CONDITION then READER else READER`, whose readers must give one
    /// schema. Both readers are resolved, though only one runs.
    fn conditional(&mut self, node: &SyntaxNode, context: LineContext) -> Result<Reader, Error> {
        let if_keyword = tokens(node)[0].text_range();
        let mut children = node.children();
        let condition = self.expression(&children.next().expect("condition"))?;
        self.require(&condition, &Schema::Bool)?;
        let mut branch = |resolver: &mut Self, holds: bool| {
            let kept = resolver.scopes.assumptions();
            let tags = resolver.tags(&condition, holds);
            resolver.scopes.assume(tags);
            let reader = resolver.reader(&children.next().expect("conditional reader"), context);
            resolver.scopes.forget(kept);
            reader
        };
        let then = branch(self, true)?;
        let otherwise = branch(self, false)?;
        if then.schema != otherwise.schema {
            return Err(self.error(
                ErrorCode::Type,
                if_keyword,
                "the readers of a conditional give different schemas",
            ));
        }
        Ok(Reader {
            schema: then.schema.clone(),
            kind: ReaderKind::Conditional {
                condition,
                then: Box::new(then),
                otherwise: Box::new(otherwise),
            },
            span: span(node),
        })
    }
    /// `keyed COUNT by KEY from BASE line { KEY: ..., ... }`: rows placed
    /// by an int key that the block reads first.
    fn keyed_rows(&mut self, node: &SyntaxNode, context: LineContext) -> Result<Reader, Error> {
        let words = tokens(node);
        let keyword = words[0].text_range();
        let line = keyword_range(&words, "line");
        self.line_boundary(line, context)?;
        let mut children = node.children();
        let count = self.expression(&children.next().expect("row count"))?;
        self.require(&count, &Schema::Int)?;
        let key = words
            .iter()
            .skip_while(|token| token.text() != "by")
            .nth(1)
            .expect("key name")
            .clone();
        let base = words
            .iter()
            .find(|token| token.kind() == K::Integer)
            .expect("key base");
        let base = base.text().parse::<i64>().map_err(|_| {
            self.error(
                ErrorCode::Syntax(gecode_iris_syntax::DiagnosticCode::Number),
                base.text_range(),
                "integer is outside the signed 64-bit range",
            )
        })?;
        let block_node = children.next().expect("row block");
        let block = self.record(&block_node, LineContext::Bounded)?;
        let reads_key = match block.statements.first() {
            Some(Statement::Read {
                reader,
                target: Some(target),
            }) => {
                target.name == key.text()
                    && target.field == 0
                    && matches!(reader.base().kind, ReaderKind::Int { .. })
            }
            _ => false,
        };
        if !reads_key {
            return Err(self.error(
                ErrorCode::Type,
                key.text_range(),
                "the first field of a keyed row must read this int key",
            ));
        }
        let row = Reader {
            schema: Schema::Record(block.fields.clone()),
            kind: ReaderKind::Record(block),
            span: span(&block_node),
        };
        Ok(Reader {
            schema: Schema::Array(Box::new(row.schema.clone())),
            kind: ReaderKind::Keyed(Box::new(KeyedRows {
                keyword,
                count,
                base,
                line,
                row,
            })),
            span: span(node),
        })
    }
    /// `layout PATH`: a present field whose reader has a layout table.
    fn matrix_layout(&mut self, node: &SyntaxNode) -> Result<MatrixLayout, Error> {
        let keyword = tokens(node)[0].text_range();
        let selector = self.expression(&node.first_child().expect("layout path"))?;
        let ExpressionKind::Binding { level, slot } = selector.kind else {
            return Err(self.deferred(selector.span, "a layout path through fields", "v1-027"));
        };
        if selector.schema != Schema::String {
            return Err(self.error(
                ErrorCode::Type,
                selector.span,
                "a layout needs a present string",
            ));
        }
        let table = self
            .scopes
            .known(level, slot)
            .and_then(|known| known.layouts.clone())
            .ok_or_else(|| {
                self.error(
                    ErrorCode::Type,
                    selector.span,
                    "a layout needs a field read by one layouts reader",
                )
            })?;
        Ok(MatrixLayout {
            keyword,
            selector,
            table,
        })
    }
    /// `one of "a" | "b"`: distinct words read as text, or as the base
    /// plus their zero-based positions.
    fn vocabulary(&self, node: &SyntaxNode) -> Result<(ReaderKind, Schema), Error> {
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
        let base = self.index_base(node, words.len())?;
        let schema = if base.is_some() {
            Schema::Int
        } else {
            Schema::String
        };
        Ok((ReaderKind::OneOf { words, base }, schema))
    }
    /// `chars`, optionally restricted to the distinct scalars of an
    /// alphabet and then optionally read as their indices.
    fn characters(&self, node: &SyntaxNode) -> Result<(ReaderKind, Schema), Error> {
        let Some(string) = tokens(node)
            .into_iter()
            .find(|token| token.kind() == K::String)
        else {
            return Ok((
                ReaderKind::Chars {
                    alphabet: None,
                    base: None,
                },
                Schema::Array(Box::new(Schema::String)),
            ));
        };
        let decoded = DecodedString::new(string.text());
        let mut alphabet: Vec<char> = Vec::new();
        for (at, symbol) in decoded.text.char_indices() {
            if alphabet.contains(&symbol) {
                // The repeated character's spelling inside the string.
                let start = string.text_range().start();
                let boundary =
                    |offset: usize| start + TextSize::from(decoded.raw_boundaries[offset] as u32);
                return Err(self.error(
                    ErrorCode::NameConflict,
                    TextRange::new(boundary(at), boundary(at + symbol.len_utf8())),
                    "this character is already in the alphabet",
                ));
            }
            alphabet.push(symbol);
        }
        if alphabet.is_empty() {
            return Err(self.error(
                ErrorCode::Type,
                string.text_range(),
                "an alphabet needs at least one character",
            ));
        }
        let base = self.index_base(node, alphabet.len())?;
        let element = if base.is_some() {
            Schema::Int
        } else {
            Schema::String
        };
        Ok((
            ReaderKind::Chars {
                alphabet: Some(alphabet),
                base,
            },
            Schema::Array(Box::new(element)),
        ))
    }
    /// The base of `as indices from BASE` in `node`, if any, whose last
    /// index for `symbols` symbols must be an int.
    fn index_base(&self, node: &SyntaxNode, symbols: usize) -> Result<Option<i64>, Error> {
        let Some(token) = tokens(node)
            .into_iter()
            .find(|token| token.kind() == K::Integer)
        else {
            return Ok(None);
        };
        let base = token.text().parse::<i64>().map_err(|_| {
            self.error(
                ErrorCode::Syntax(gecode_iris_syntax::DiagnosticCode::Number),
                token.text_range(),
                "integer is outside the signed 64-bit range",
            )
        })?;
        let last = i64::try_from(symbols - 1)
            .ok()
            .and_then(|offset| base.checked_add(offset));
        if last.is_none() {
            return Err(self.error(
                ErrorCode::Type,
                token.text_range(),
                "the last index is outside the signed 64-bit range",
            ));
        }
        Ok(Some(base))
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
    /// A matrix of int, decimal or float cells, in row order or a packed
    /// layout.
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
        let layout = node
            .children()
            .find(|child| child.kind() == K::Layout)
            .map(|layout| self.matrix_layout(&layout))
            .transpose()?;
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
        if !matches!(
            element.base().kind,
            ReaderKind::Int { .. }
                | ReaderKind::BigInt { .. }
                | ReaderKind::Decimal { .. }
                | ReaderKind::Float { .. }
        ) {
            return Err(self.error(
                ErrorCode::Type,
                element.span,
                "a matrix reads int, bigint, decimal or float cells",
            ));
        }
        Ok(Reader {
            schema: Schema::Matrix(Box::new(element.schema.clone())),
            kind: ReaderKind::Matrix {
                rows,
                columns,
                element: Box::new(element),
                boundary,
                layout,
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
                let count = self.reader(range, context)?;
                if count.schema != Schema::Int {
                    return Err(self.error(ErrorCode::Type, count.span, "a count is an int"));
                }
                Some(Count::Read(Box::new(count)))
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
                if matches!(
                    element.base().kind,
                    ReaderKind::Raw | ReaderKind::Rest | ReaderKind::Chars { .. }
                ) {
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
            (Constant::Int(_), ReaderKind::Int { .. })
                | (Constant::BigInt(_), ReaderKind::BigInt { .. })
                | (Constant::String(_), ReaderKind::Word)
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
    /// An int, bigint or string literal, such as a sentinel or a default.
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
            K::BigInteger => {
                let value = super::expressions::big_integer(token.text());
                Ok(Constant::BigInt(if negative { -value } else { value }))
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
        ReaderKind::Choice(choice) => {
            let Schema::Variant(arms) = &reader.schema else {
                unreachable!("a choice reads a variant")
            };
            Schema::Variant(
                arms.iter()
                    .zip(&choice.branches)
                    .map(|(arm, branch)| VariantArm {
                        tag: arm.tag.clone(),
                        fields: branch.block.public.clone(),
                    })
                    .collect(),
            )
        }
        ReaderKind::Repeat { element, .. } => Schema::Array(Box::new(public(element))),
        ReaderKind::Line { element, .. } => public(element),
        ReaderKind::Named(inner) => public(inner),
        ReaderKind::Keyed(rows) => Schema::Array(Box::new(public(&rows.row))),
        ReaderKind::Conditional {
            then, otherwise, ..
        } => {
            let then = public(then);
            if then == public(otherwise) {
                then
            } else {
                reader.schema.clone()
            }
        }
        _ => reader.schema.clone(),
    }
}
/// The layout table of the words `reader` reads: one table on every
/// branch.
pub(super) fn layout_table(reader: &Reader) -> Option<Arc<LayoutTable>> {
    match &reader.kind {
        ReaderKind::Layouts(table) => Some(table.clone()),
        ReaderKind::Named(inner) => layout_table(inner),
        ReaderKind::Line { element, .. } => layout_table(element),
        ReaderKind::Conditional {
            then, otherwise, ..
        } => {
            let table = layout_table(then)?;
            (layout_table(otherwise)? == table).then_some(table)
        }
        _ => None,
    }
}
/// The span of the first of `words` spelled `text`.
fn keyword_range(words: &[gecode_iris_syntax::SyntaxToken], text: &str) -> TextRange {
    words
        .iter()
        .find(|token| token.text() == text)
        .expect("keyword")
        .text_range()
}
/// Whether `node` has a direct token spelled `text`.
fn keyword_in(node: &SyntaxNode, text: &str) -> bool {
    keyword(node, text).is_some()
}
/// The first input operation of `reader`, if it reads any input.
pub(super) fn start(reader: &Reader) -> Option<InputStart> {
    match &reader.kind {
        ReaderKind::Int { .. }
        | ReaderKind::BigInt { .. }
        | ReaderKind::Float { .. }
        | ReaderKind::Decimal { .. }
        | ReaderKind::Word
        | ReaderKind::OneOf { .. }
        | ReaderKind::Layouts(_)
        | ReaderKind::Rest
        | ReaderKind::Raw
        | ReaderKind::Chars { .. } => Some(InputStart::Token),
        ReaderKind::Choice(choice) => Some(match choice.scope {
            ChoiceScope::Token => InputStart::Token,
            ChoiceScope::Line => InputStart::Line {
                keyword: choice.keyword,
            },
        }),
        ReaderKind::Keyed(rows) => Some(InputStart::Line { keyword: rows.line }),
        ReaderKind::Conditional {
            then, otherwise, ..
        } => {
            let then_start = start(then);
            (then_start == start(otherwise))
                .then_some(then_start)
                .flatten()
        }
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
        ReaderKind::Record(block) => block_start(&block.statements),
        ReaderKind::Named(inner) => start(inner),
    }
}
/// The first input operation of a block's `statements`, if they read any
/// input.
pub(super) fn block_start(statements: &[Statement]) -> Option<InputStart> {
    statements.iter().find_map(|statement| match statement {
        Statement::Read { reader, .. } | Statement::Inline { reader, .. } => start(reader),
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
