//! Readers: scalars, repetitions, matrices, lines, records and named
//! readers, and the static input start of each.
use super::{
    Adjustment, Block, CellOrder, ChoiceScope, Constant, Count, Expression, ExpressionKind,
    InputStart, KeyedRows, Labels, LayoutTable, Limit, LineContext, MatrixLayout, Member,
    Occurrence, Reader, ReaderKind, Resolver, RowBoundary, Schema, Statement, Traversal, Triangle,
    VariantArm, keyword, scope::Entry, span, tokens,
};
use crate::{
    Error, ErrorCode,
    names::{DefinitionKind, Producer, RecordSources},
};
use gecode_iris_syntax::{
    DecodedString, DiagnosticCode, MAX_NESTING, SyntaxKind as K, SyntaxNode, SyntaxToken,
    TextRange, TextSize,
};
use std::{collections::HashMap, sync::Arc};

// Readers nest through the functions below, `reader` and `nested_reader`
// first, and each level of nesting takes the stack of the functions between
// one `reader` and the next. A reader is large, so these functions pass it in
// a box, and the work before and after the recursion, such as building the
// reader, is done in functions that are not inlined into them.

/// The reader of a record: `block`, which `node` spells.
#[inline(never)]
fn record_reader_of(node: &SyntaxNode, block: Block) -> Box<Reader> {
    Box::new(Reader {
        schema: Schema::Record(block.fields.clone()),
        kind: ReaderKind::Record(block),
        span: span(node),
    })
}

/// What a repetition's element needs from the rest of its repetition.
struct RepeatHead {
    element: SyntaxNode,
    until: Option<SyntaxNode>,
    count: Option<Count>,
    index: bool,
    brackets: TextRange,
}
/// What keyed rows need besides the record of a row.
struct KeyedHead {
    keyword: TextRange,
    count: Expression,
    key: SyntaxToken,
    base: i64,
    line: TextRange,
    block: SyntaxNode,
}
/// What a matrix needs besides its cell reader.
struct MatrixHead {
    rows: Expression,
    columns: Expression,
    layout: Option<MatrixLayout>,
    boundary: RowBoundary,
    element: SyntaxNode,
}

/// The most schema nodes that the uses of named readers may copy: each use
/// copies the schema of its definition, so definitions that use one another
/// twice double it.
const MAX_EXPANDED: usize = 1 << 20;

impl Resolver<'_> {
    /// Resolve the reader of a `Type` node, or a reader node itself.
    pub(super) fn reader(
        &mut self,
        node: &SyntaxNode,
        context: LineContext,
    ) -> Result<Box<Reader>, Error> {
        self.enter(node)?;
        let reader = self.nested_reader(node, context);
        self.leave();
        reader
    }
    /// Resolve the expression of `node`.
    pub(super) fn expression(&mut self, node: &SyntaxNode) -> Result<Expression, Error> {
        self.enter(node)?;
        let expression = self.nested_expression(node);
        self.leave();
        expression
    }
    /// Enter the level of `node`, which [`Self::leave`] leaves again, or stop
    /// at a level that [`MAX_NESTING`] does not admit. The levels are those
    /// that the parser counts, and here they include what each use of a named
    /// reader expands to.
    pub(super) fn enter(&mut self, node: &SyntaxNode) -> Result<(), Error> {
        if self.depth > MAX_NESTING {
            return Err(self.nesting_stop(span(node)));
        }
        self.depth += 1;
        self.deepest = self.deepest.max(self.depth);
        Ok(())
    }
    /// Leave the level entered last.
    pub(super) fn leave(&mut self) {
        self.depth -= 1;
    }
    /// Count the operand `node`, which is resolved as part of its operator.
    pub(super) fn operand_level(&mut self, node: &SyntaxNode) -> Result<(), Error> {
        self.enter(node)?;
        self.leave();
        Ok(())
    }
    /// The stop at a reader or an expression nested too deeply.
    #[cold]
    #[inline(never)]
    pub(super) fn nesting_stop(&self, span: TextRange) -> Error {
        self.error(
            ErrorCode::Syntax(DiagnosticCode::Nesting),
            span,
            "readers and expressions are nested too deeply for this implementation",
        )
    }
    /// The reader of `node`, inside its level.
    fn nested_reader(
        &mut self,
        node: &SyntaxNode,
        context: LineContext,
    ) -> Result<Box<Reader>, Error> {
        let (node, adjustment) = if node.kind() == K::Type {
            let mut children = node.children();
            (
                children.next().expect("reader in a type"),
                children.find(|child| child.kind() == K::Adjustment),
            )
        } else {
            (node.clone(), None)
        };
        match node.kind() {
            K::Conditional => self.conditional(&node, context),
            K::Keyed => self.keyed_rows(&node, context),
            K::TypeName => self.type_name(&node, context),
            K::ArrayReader => self.repeat(&node, context),
            K::Matrix => self.matrix(&node, context),
            K::LineReader => self.line_reader(&node, context),
            K::Choice => self.choice(&node, context),
            K::Block => self.record_reader(&node, context),
            _ => self.scalar_reader(&node, adjustment.as_ref(), context),
        }
    }
    /// A use of a named reader.
    #[inline(never)]
    fn type_name(&mut self, node: &SyntaxNode, context: LineContext) -> Result<Box<Reader>, Error> {
        let (index, use_span) = self.reader_index(node)?;
        self.expand(index, context, use_span)
    }
    /// A record: the fields of a block.
    #[inline(never)]
    fn record_reader(
        &mut self,
        node: &SyntaxNode,
        context: LineContext,
    ) -> Result<Box<Reader>, Error> {
        let block = self.record(node, context);
        block.map(|block| record_reader_of(node, block))
    }
    /// A reader that contains no other reader.
    #[inline(never)]
    fn scalar_reader(
        &mut self,
        node: &SyntaxNode,
        adjustment: Option<&SyntaxNode>,
        context: LineContext,
    ) -> Result<Box<Reader>, Error> {
        let reader_span = span(node);
        let (kind, schema) = match node.kind() {
            K::BaseType => match node.to_string().trim() {
                "int" => (self.int(None, None, false, adjustment)?, Schema::Int),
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
                _ => return Err(self.error(ErrorCode::Name, reader_span, "unknown reader")),
            },
            K::Range => self.range(node, adjustment)?,
            K::Decimal => self.decimal(node)?,
            K::Vocabulary => self.vocabulary(node)?,
            K::Alphabet => {
                self.inside_line(tokens(node)[0].text_range(), context)?;
                self.characters(node)?
            }
            K::Layouts => (
                ReaderKind::Layouts(Arc::new(self.layouts(node)?)),
                Schema::String,
            ),
            _ => {
                return Err(self.error(
                    ErrorCode::Syntax(DiagnosticCode::Syntax),
                    reader_span,
                    "expected a reader",
                ));
            }
        };
        Ok(Box::new(Reader {
            kind,
            schema,
            span: reader_span,
        }))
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
                tokens(adjustment)[0].text_range(),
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
                let keyword = tokens(node)[0].text_range();
                if amount.schema.operand() != &Schema::Int {
                    return Err(self.error(
                        ErrorCode::Type,
                        keyword,
                        "subtract takes an int amount",
                    ));
                }
                Some(Adjustment { amount, keyword })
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
        let mut table = LayoutTable::default();
        for packing in node.children().filter(|child| child.kind() == K::Packing) {
            let words = tokens(&packing);
            let word = DecodedString::new(words[0].text()).text;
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
            if !table.insert(word, order) {
                return Err(self.error(
                    ErrorCode::NameConflict,
                    words[0].text_range(),
                    "this word already names a layout",
                ));
            }
        }
        Ok(table)
    }
    /// `if CONDITION then READER else READER`, whose readers must give one
    /// schema. Both readers are resolved, though only one runs.
    #[inline(never)]
    fn conditional(
        &mut self,
        node: &SyntaxNode,
        context: LineContext,
    ) -> Result<Box<Reader>, Error> {
        self.condition(node)
            .and_then(|condition| self.branches(node, condition, context))
    }
    /// The condition of `if CONDITION then READER else READER`.
    #[inline(never)]
    fn condition(&mut self, node: &SyntaxNode) -> Result<Expression, Error> {
        let condition = self.expression(&node.first_child().expect("condition"))?;
        self.require(&condition, &Schema::Bool)?;
        Ok(condition)
    }
    /// The conditional reader `node` on `condition`.
    fn branches(
        &mut self,
        node: &SyntaxNode,
        condition: Expression,
        context: LineContext,
    ) -> Result<Box<Reader>, Error> {
        let mut branches = node.children().skip(1);
        let then = self.branch(&condition, true, branches.next(), context)?;
        let otherwise = self.branch(&condition, false, branches.next(), context)?;
        self.conditional_reader(node, condition, then, otherwise)
    }
    /// The reader of a branch, resolved where `condition` is known to be
    /// `holds`.
    fn branch(
        &mut self,
        condition: &Expression,
        holds: bool,
        node: Option<SyntaxNode>,
        context: LineContext,
    ) -> Result<Box<Reader>, Error> {
        let kept = self.assume_branch(condition, holds);
        let reader = self.reader(&node.expect("conditional reader"), context);
        self.scopes.forget(kept);
        reader
    }
    /// Assume what `condition` establishes where it is `holds`, and return
    /// the assumptions to restore afterwards.
    #[inline(never)]
    fn assume_branch(&mut self, condition: &Expression, holds: bool) -> usize {
        let kept = self.scopes.assumptions();
        let facts = self.established(condition, holds);
        self.scopes.assume(facts);
        kept
    }
    #[inline(never)]
    fn conditional_reader(
        &self,
        node: &SyntaxNode,
        condition: Expression,
        then: Box<Reader>,
        otherwise: Box<Reader>,
    ) -> Result<Box<Reader>, Error> {
        if then.schema != otherwise.schema {
            return Err(self.error(
                ErrorCode::Type,
                tokens(node)[0].text_range(),
                "the readers of a conditional give different schemas",
            ));
        }
        Ok(Box::new(Reader {
            schema: then.schema.clone(),
            kind: ReaderKind::Conditional {
                condition,
                then,
                otherwise,
            },
            span: span(node),
        }))
    }
    /// `keyed COUNT by KEY from BASE line { KEY: ..., ... }`: rows placed
    /// by an int key that the block reads first.
    #[inline(never)]
    fn keyed_rows(
        &mut self,
        node: &SyntaxNode,
        context: LineContext,
    ) -> Result<Box<Reader>, Error> {
        let head = self.keyed_head(node, context)?;
        self.enter(&head.block)?;
        let block = self.record(&head.block, LineContext::Bounded);
        self.leave();
        block.and_then(|block| self.keyed_reader(node, head, block))
    }
    /// The count, key and base of keyed rows.
    #[inline(never)]
    fn keyed_head(&mut self, node: &SyntaxNode, context: LineContext) -> Result<KeyedHead, Error> {
        let words = tokens(node);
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
        Ok(KeyedHead {
            keyword: words[0].text_range(),
            count,
            key,
            base: super::expressions::integer(base.text()),
            line,
            block: children.next().expect("row block"),
        })
    }
    /// The keyed rows of `head`, each read with `block`.
    #[inline(never)]
    fn keyed_reader(
        &mut self,
        node: &SyntaxNode,
        head: KeyedHead,
        block: Block,
    ) -> Result<Box<Reader>, Error> {
        let key = &head.key;
        self.refer_row_key(key, span(&head.block));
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
        let row = *record_reader_of(&head.block, block);
        Ok(Box::new(Reader {
            schema: Schema::Array(Box::new(row.schema.clone())),
            kind: ReaderKind::Keyed(Box::new(KeyedRows {
                keyword: head.keyword,
                count: head.count,
                base: head.base,
                line: head.line,
                row,
            })),
            span: span(node),
        }))
    }
    /// `layout PATH`: a present field whose reader has a layout table.
    fn matrix_layout(&mut self, node: &SyntaxNode) -> Result<MatrixLayout, Error> {
        let keyword = tokens(node)[0].text_range();
        let selector = self.value_path(&node.first_child().expect("layout path"))?;
        if *selector.schema != Schema::String {
            return Err(self.error(
                ErrorCode::Type,
                selector.span,
                "a layout needs a present string",
            ));
        }
        let table = match self.layout_of(&selector) {
            Some(LayoutTree::Table(table)) => Some(table),
            _ => None,
        }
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
    /// The layout tables that the values of a path carry: a binding, its
    /// fields, its elements and the members of its variants.
    fn layout_of(&self, path: &Expression) -> Option<LayoutTree> {
        match &path.kind {
            ExpressionKind::Binding { level, slot } => {
                self.scopes.known(*level, *slot)?.layouts.clone()
            }
            ExpressionKind::Field { base, slot } => self.layout_of(base)?.field(*slot),
            ExpressionKind::Member { base, member } => self.layout_of(base)?.member(member),
            ExpressionKind::Index { base, .. } => self.layout_of(base)?.elements(),
            _ => None,
        }
    }
    /// `one of "a" | "b"`: distinct words read as text, or as the base
    /// plus their zero-based positions.
    fn vocabulary(&self, node: &SyntaxNode) -> Result<(ReaderKind, Schema), Error> {
        let labels = node
            .children()
            .find(|child| child.kind() == K::Labels)
            .expect("vocabulary words");
        let mut words = Labels::default();
        for token in tokens(&labels)
            .into_iter()
            .filter(|t| t.kind() == K::String)
        {
            if !words.insert(DecodedString::new(token.text()).text) {
                return Err(self.error(
                    ErrorCode::NameConflict,
                    token.text_range(),
                    "this word is already in the vocabulary",
                ));
            }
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
        let mut alphabet = Labels::default();
        for (at, symbol) in decoded.text.char_indices() {
            if !alphabet.insert(symbol) {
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
        let base = super::expressions::integer(&super::spelling(&token));
        let last = i64::try_from(symbols - 1)
            .ok()
            .and_then(|offset| base.checked_add(offset));
        if last.is_none() {
            return Err(self.error(
                ErrorCode::Syntax(gecode_iris_syntax::DiagnosticCode::Number),
                token.text_range(),
                "the last index is outside the signed 64-bit range",
            ));
        }
        Ok(Some(base))
    }
    /// The index of the named reader that the type name `node` uses, and the
    /// span of the use, which it records.
    #[inline(never)]
    fn reader_index(&mut self, node: &SyntaxNode) -> Result<(usize, TextRange), Error> {
        let name = tokens(&node.first_child().expect("type name"))[0].clone();
        let use_span = name.text_range();
        match self.scopes.lookup(name.text()) {
            None => Err(self.error(ErrorCode::Name, use_span, "unknown reader")),
            Some((_, Entry::Value { .. })) => {
                Err(self.error(ErrorCode::Type, use_span, "a value is not a reader"))
            }
            Some((_, Entry::Type(index))) => {
                let index = *index;
                self.refer_reader(use_span, index);
                Ok((index, use_span))
            }
        }
    }
    /// The named reader `index`, expanded for the use at `use_span` in the
    /// view of its definition.
    pub(super) fn expand(
        &mut self,
        index: usize,
        context: LineContext,
        use_span: TextRange,
    ) -> Result<Box<Reader>, Error> {
        let inner = match self.scopes.expansion(index, context) {
            Some((inner, height)) => self.reuse(inner, height, use_span),
            None => self.expand_definition(index, context),
        };
        inner.and_then(|inner| self.named_reader(inner, use_span))
    }
    /// The use of the named reader that expands to `inner`.
    #[inline(never)]
    fn named_reader(
        &mut self,
        inner: Arc<Reader>,
        use_span: TextRange,
    ) -> Result<Box<Reader>, Error> {
        self.expanded += inner.schema.nodes();
        if self.expanded > MAX_EXPANDED {
            return Err(self.error(
                ErrorCode::Syntax(DiagnosticCode::Nesting),
                use_span,
                "named readers expand to too many fields for this implementation",
            ));
        }
        Ok(Box::new(Reader {
            schema: inner.schema.clone(),
            kind: ReaderKind::Named(inner),
            span: use_span,
        }))
    }
    /// Reuse an expansion whose readers and expressions nest `height`
    /// deep, which nests as deeply here as if it were resolved again.
    #[inline(never)]
    fn reuse(
        &mut self,
        inner: Arc<Reader>,
        height: usize,
        use_span: TextRange,
    ) -> Result<Arc<Reader>, Error> {
        // The reader itself may stand inside the maximum number of levels.
        if self.depth + height > MAX_NESTING + 1 {
            return Err(self.nesting_stop(use_span));
        }
        self.deepest = self.deepest.max(self.depth + height);
        Ok(inner)
    }
    /// Resolve the definition of the named reader `index` where it is
    /// used, and remember the result and its height for later uses in the
    /// same scope.
    #[inline(never)]
    fn expand_definition(
        &mut self,
        index: usize,
        context: LineContext,
    ) -> Result<Arc<Reader>, Error> {
        let node = self.scopes.definition(index).node.clone();
        let saved = self.scopes.enter_definition(index);
        let outside = std::mem::replace(&mut self.deepest, self.depth);
        let resolved = self.reader(&node, context);
        let height = self.deepest - self.depth;
        self.deepest = self.deepest.max(outside);
        self.scopes.leave_definition(saved);
        resolved.map(|reader| self.remember(index, context, reader, height))
    }
    #[inline(never)]
    fn remember(
        &mut self,
        index: usize,
        context: LineContext,
        reader: Box<Reader>,
        height: usize,
    ) -> Arc<Reader> {
        let inner: Arc<Reader> = Arc::from(reader);
        self.scopes.remember(index, context, inner.clone(), height);
        inner
    }
    /// A matrix of int, decimal or float cells, in row order or a packed
    /// layout.
    #[inline(never)]
    fn matrix(&mut self, node: &SyntaxNode, context: LineContext) -> Result<Box<Reader>, Error> {
        self.matrix_head(node, context).and_then(|head| {
            let element = self.reader(&head.element, context)?;
            self.matrix_reader(node, head, element)
        })
    }
    /// The dimensions, layout and row boundary of a matrix.
    #[inline(never)]
    fn matrix_head(
        &mut self,
        node: &SyntaxNode,
        context: LineContext,
    ) -> Result<Box<MatrixHead>, Error> {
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
        Ok(Box::new(MatrixHead {
            rows,
            columns,
            layout,
            boundary,
            element: node
                .children()
                .find(|child| child.kind() == K::Type)
                .expect("matrix element"),
        }))
    }
    /// The matrix of `head` with cells that `element` reads.
    // The box keeps the head out of the frames that nested readers repeat. It
    // is small enough for the lint only on a 32-bit target.
    #[allow(clippy::boxed_local)]
    #[inline(never)]
    fn matrix_reader(
        &self,
        node: &SyntaxNode,
        head: Box<MatrixHead>,
        element: Box<Reader>,
    ) -> Result<Box<Reader>, Error> {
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
        Ok(Box::new(Reader {
            schema: Schema::Matrix(Box::new(element.schema.clone())),
            kind: ReaderKind::Matrix {
                rows: head.rows,
                columns: head.columns,
                element,
                boundary: head.boundary,
                layout: head.layout,
            },
            span: span(node),
        }))
    }
    /// `line READER`, or `line PATTERN`.
    #[inline(never)]
    fn line_reader(
        &mut self,
        node: &SyntaxNode,
        context: LineContext,
    ) -> Result<Box<Reader>, Error> {
        let keyword = keyword(node, "line").expect("line keyword");
        self.line_boundary(keyword, context)?;
        let child = node.children().next().expect("line contents");
        if child.kind() == K::Pattern {
            return self.pattern_reader(node, keyword, &child);
        }
        self.reader(&child, LineContext::Bounded)
            .map(|element| line_reader_of(node, keyword, element))
    }
    /// The reader of `line PATTERN`: the record of the captures.
    #[inline(never)]
    fn pattern_reader(
        &mut self,
        node: &SyntaxNode,
        keyword: TextRange,
        pattern: &SyntaxNode,
    ) -> Result<Box<Reader>, Error> {
        self.scopes.push();
        let mut fields = self.new_fields();
        self.produce(span(node), || Producer::Record(fields.record()));
        let pattern = self.pattern(pattern, &mut fields.target())?;
        self.scopes.pop();
        Ok(Box::new(Reader {
            kind: ReaderKind::Pattern { keyword, pattern },
            schema: Schema::Record(fields.into_fields()),
            span: span(node),
        }))
    }
    /// A repetition.
    #[inline(never)]
    fn repeat(&mut self, node: &SyntaxNode, context: LineContext) -> Result<Box<Reader>, Error> {
        self.repeat_head(node, context)
            .and_then(|head| self.repeat_element(node, head, context))
    }
    /// The element of `[COUNT] [as NAME] ELEMENT`, and then the repetition.
    fn repeat_element(
        &mut self,
        node: &SyntaxNode,
        head: Box<RepeatHead>,
        context: LineContext,
    ) -> Result<Box<Reader>, Error> {
        let element = self.reader(&head.element, context);
        if head.index {
            self.scopes.pop();
        }
        element.and_then(|element| self.repeat_reader(node, head, element, context))
    }
    /// The count and index of `[COUNT] [as NAME] ELEMENT`, with the index
    /// bound in a new scope for the element.
    #[inline(never)]
    fn repeat_head(
        &mut self,
        node: &SyntaxNode,
        context: LineContext,
    ) -> Result<Box<RepeatHead>, Error> {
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
                // The range is part of the repetition's level.
                let count = self.nested_reader(range, context)?;
                if count.schema != Schema::Int {
                    return Err(self.error(ErrorCode::Type, count.span, "a count is an int"));
                }
                Some(Count::Read(count))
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
            let slot = self.scopes.bind_value(name.text(), Schema::Int);
            let id = self.define_name(
                name,
                DefinitionKind::Index,
                &Schema::Int,
                RecordSources::default(),
                Some(element_node.text_range()),
            );
            self.bind_name(slot, id);
        }
        Ok(Box::new(RepeatHead {
            element: element_node.clone(),
            until: head
                .first()
                .filter(|until| until.kind() == K::Until)
                .cloned(),
            count,
            index: index.is_some(),
            brackets,
        }))
    }
    /// The repetition of `element` that `head` counts.
    #[inline(never)]
    #[expect(
        clippy::boxed_local,
        reason = "a value would stand in the frame of every level"
    )]
    fn repeat_reader(
        &self,
        node: &SyntaxNode,
        head: Box<RepeatHead>,
        element: Box<Reader>,
        context: LineContext,
    ) -> Result<Box<Reader>, Error> {
        let head = *head;
        let count = match (head.count, head.until) {
            (Some(count), _) => count,
            (None, Some(until)) => self.until(&until, &element, context)?,
            (None, None) => {
                if matches!(
                    element.base().kind,
                    ReaderKind::Raw | ReaderKind::Rest | ReaderKind::Chars { .. }
                ) {
                    // The keyword of the construct: `raw`, `rest` or `chars`.
                    let reader = element.base();
                    let keyword = match reader.kind {
                        ReaderKind::Chars { .. } => {
                            TextRange::at(reader.span.start(), TextSize::from(5))
                        }
                        _ => reader.span,
                    };
                    return Err(self.error(
                        ErrorCode::Context,
                        keyword,
                        "an open repetition cannot read the whole line",
                    ));
                }
                let Some(start) = start(&element) else {
                    return Err(self.error(
                        ErrorCode::Context,
                        head.brackets,
                        "an open repetition needs an element that reads input",
                    ));
                };
                Count::Open {
                    start,
                    brackets: head.brackets,
                }
            }
        };
        Ok(Box::new(Reader {
            schema: Schema::Array(Box::new(element.schema.clone())),
            kind: ReaderKind::Repeat {
                count,
                index: head.index,
                element,
            },
            span: span(node),
        }))
    }
    /// The span of `reader`, or of its definition for a named reader,
    /// without the element that a `line`, a repetition or a matrix reads.
    #[cold]
    fn reader_prefix(&self, reader: &Reader) -> TextRange {
        let reader = reader.base();
        let kind = match reader.kind {
            ReaderKind::Line { keyword, .. } | ReaderKind::Pattern { keyword, .. } => {
                return keyword;
            }
            ReaderKind::Repeat { .. } => K::ArrayReader,
            ReaderKind::Matrix { .. } => K::Matrix,
            _ => return reader.span,
        };
        let start = reader.span.start();
        self.parsed
            .syntax()
            .descendants()
            .find(|node| node.kind() == kind && span(node).start() == start)
            .and_then(|node| {
                let dimension = node.children().find(|child| child.kind() == K::Dimension);
                let head = dimension.unwrap_or(node);
                tokens(&head).into_iter().find(|token| token.text() == "]")
            })
            .map_or(reader.span, |closing| {
                TextRange::new(start, closing.text_range().end())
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
                self.reader_prefix(element),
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
                    format!("-{}", super::spelling(&token))
                } else {
                    super::spelling(&token)
                };
                Ok(Constant::Int(super::expressions::integer(&text)))
            }
            K::BigInteger => {
                let value = super::expressions::big_integer(&super::spelling(&token));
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
/// The reader of `line READER`, whose reader is `element`.
#[inline(never)]
fn line_reader_of(node: &SyntaxNode, keyword: TextRange, element: Box<Reader>) -> Box<Reader> {
    Box::new(Reader {
        schema: element.schema.clone(),
        kind: ReaderKind::Line { keyword, element },
        span: span(node),
    })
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
/// Where the values a reader reads carry the layout table of a `layouts`
/// reader, which a matrix `layout` path can select.
#[derive(Debug, Clone)]
pub(super) enum LayoutTree {
    /// A word read by a `layouts` reader.
    Table(Arc<LayoutTable>),
    /// The fields of a record that carry tables.
    Record(LayoutFields),
    /// The fields that carry tables in each arm of a variant.
    Variant(Vec<LayoutFields>),
    /// Every element of an array.
    Elements(Box<LayoutTree>),
}
/// The fields of a record that carry layout tables, by field index.
type LayoutFields = Vec<(usize, LayoutTree)>;
impl LayoutTree {
    /// The tree of the record field at `index`.
    pub(super) fn field(self, index: usize) -> Option<LayoutTree> {
        match self {
            Self::Record(fields) => fields
                .into_iter()
                .find_map(|(field, tree)| (field == index).then_some(tree)),
            _ => None,
        }
    }
    /// The tree of a member of a variant: what its arms have in common.
    fn member(self, member: &Member) -> Option<LayoutTree> {
        let Self::Variant(mut arms) = self else {
            return None;
        };
        member
            .slots
            .iter()
            .map(|(arm, slot)| Self::Record(std::mem::take(&mut arms[*arm])).field(*slot))
            .reduce(|one, other| one?.common(other?))
            .flatten()
    }
    /// The tables that `self` and `other`, trees of one schema, share.
    fn common(self, other: Self) -> Option<LayoutTree> {
        match (self, other) {
            (Self::Table(one), Self::Table(other)) => (one == other).then_some(Self::Table(one)),
            (Self::Record(one), Self::Record(other)) => {
                Some(Self::Record(common_fields(one, other)))
            }
            (Self::Variant(one), Self::Variant(other)) => Some(Self::Variant(
                one.into_iter()
                    .zip(other)
                    .map(|(one, other)| common_fields(one, other))
                    .collect(),
            )),
            (Self::Elements(one), Self::Elements(other)) => {
                Some(Self::Elements(Box::new(one.common(*other)?)))
            }
            _ => None,
        }
    }
    /// The tree of every element of an array.
    pub(super) fn elements(self) -> Option<LayoutTree> {
        match self {
            Self::Elements(tree) => Some(*tree),
            _ => None,
        }
    }
}
/// The fields whose tables the records `one` and `other` share.
fn common_fields(one: LayoutFields, other: LayoutFields) -> LayoutFields {
    let mut other: HashMap<_, _> = other.into_iter().collect();
    one.into_iter()
        .filter_map(|(field, tree)| Some((field, tree.common(other.remove(&field)?)?)))
        .collect()
}
/// Where the values `reader` reads carry layout tables: one table on every
/// branch of a conditional.
pub(super) fn layout_tree(reader: &Reader) -> Option<LayoutTree> {
    match &reader.kind {
        ReaderKind::Layouts(table) => Some(LayoutTree::Table(table.clone())),
        ReaderKind::Named(inner) => layout_tree(inner),
        ReaderKind::Line { element, .. } => layout_tree(element),
        ReaderKind::Conditional {
            then, otherwise, ..
        } => layout_tree(then)?.common(layout_tree(otherwise)?),
        ReaderKind::Choice(choice) => {
            let arms: Vec<_> = choice
                .branches
                .iter()
                .map(|branch| {
                    let mut fields = Vec::new();
                    if let Some(pattern) = &branch.pattern {
                        pattern_layouts(pattern, &mut fields);
                    }
                    block_layouts(&branch.block.statements, &mut fields);
                    fields
                })
                .collect();
            let any = arms.iter().any(|fields| !fields.is_empty());
            any.then_some(LayoutTree::Variant(arms))
        }
        ReaderKind::Keyed(rows) => Some(LayoutTree::Elements(Box::new(layout_tree(&rows.row)?))),
        ReaderKind::Repeat { element, .. } => {
            Some(LayoutTree::Elements(Box::new(layout_tree(element)?)))
        }
        ReaderKind::Record(block) => {
            let mut fields = Vec::new();
            block_layouts(&block.statements, &mut fields);
            (!fields.is_empty()).then_some(LayoutTree::Record(fields))
        }
        ReaderKind::Pattern { pattern, .. } => {
            let mut fields = Vec::new();
            pattern_layouts(pattern, &mut fields);
            (!fields.is_empty()).then_some(LayoutTree::Record(fields))
        }
        _ => None,
    }
}
/// Where the values of a section arm carry layout tables: `reader` reads
/// each element of an arm that occurs many times.
pub(super) fn arm_layouts(occurrence: &Occurrence, reader: &Reader) -> Option<LayoutTree> {
    let tree = layout_tree(reader)?;
    Some(match occurrence {
        Occurrence::Many | Occurrence::Keyed { .. } => LayoutTree::Elements(Box::new(tree)),
        _ => tree,
    })
}
/// The layout trees of the fields that `statements` write.
fn block_layouts(statements: &[Statement], fields: &mut LayoutFields) {
    fn field(fields: &mut LayoutFields, target: Option<&super::Target>, tree: Option<LayoutTree>) {
        if let (Some(target), Some(tree)) = (target, tree) {
            fields.push((target.field, tree));
        }
    }
    for statement in statements {
        match statement {
            Statement::Read { reader, target } => {
                field(fields, target.as_ref(), layout_tree(reader));
            }
            Statement::Sections(sections) => {
                for arm in &sections.arms {
                    let tree = arm_layouts(&arm.occurrence, &arm.reader);
                    field(fields, arm.target.as_ref(), tree);
                }
                if let super::Terminator::Line { pattern, .. } = &sections.terminator {
                    pattern_layouts(pattern, fields);
                }
            }
            Statement::Inline { reader, .. } => match &reader.kind {
                ReaderKind::Line { element, .. } => {
                    if let ReaderKind::Record(block) = &element.kind {
                        block_layouts(&block.statements, fields);
                    }
                }
                ReaderKind::Pattern { pattern, .. } => pattern_layouts(pattern, fields),
                _ => {}
            },
            _ => {}
        }
    }
}
/// The layout trees of the fields that the captures of `pattern` write.
fn pattern_layouts(pattern: &super::Pattern, fields: &mut LayoutFields) {
    for item in &pattern.items {
        if let super::PatternItem::Capture {
            reader,
            target: Some(target),
        } = item
            && let Some(tree) = layout_tree(reader)
        {
            fields.push((target.field, tree));
        }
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
            // Both must start alike. An error at the start of a line is at the
            // first reader's keyword.
            let then = start(then)?;
            let otherwise = start(otherwise)?;
            (std::mem::discriminant(&then) == std::mem::discriminant(&otherwise)).then_some(then)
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
        Statement::Compute { .. } | Statement::Check { .. } | Statement::Param(_) => None,
    })
}
