//! Blocks and statements: declarations, checks, literals, line statements
//! and the splicing of inline blocks and patterns into the enclosing record.
use super::{
    Block, Expression, ExpressionKind, Field, Instances, LineContext, Parameter, Reader,
    ReaderKind, Resolver, Schema, Settings, Statement, Target, keyword,
    readers::{LayoutTree, block_start, layout_tree, public},
    scope::{Entry, Known},
    settings::Placement,
    span, tokens,
};
use crate::{
    Error, ErrorCode,
    names::{DefinitionKind, Producer, RecordSources},
};
use gecode_iris_syntax::{
    DecodedString, DiagnosticCode, SyntaxKind as K, SyntaxNode, SyntaxToken, TextRange, TextSize,
    is_reserved_name,
};

/// Where the statements of a scope write their fields.
pub(super) struct Fields<'f> {
    pub fields: &'f mut Vec<Field>,
    /// The public schema of each field, which checks narrow.
    pub public: &'f mut Vec<Schema>,
    /// The number of the record the fields belong to.
    pub record: usize,
    /// The scope an inline block or pattern splices its fields into.
    pub enclosing: Option<usize>,
    /// Whether the spliced block is a fresh scope, as an instance body is,
    /// whose names shadow the enclosing scope's and collide only with the
    /// record's fields.
    pub fresh: bool,
}
/// The fields of a new record, before they become a block's.
#[derive(Default)]
pub(super) struct NewFields {
    fields: Vec<Field>,
    public: Vec<Schema>,
    record: usize,
}
impl NewFields {
    pub fn target(&mut self) -> Fields<'_> {
        Fields {
            fields: &mut self.fields,
            public: &mut self.public,
            record: self.record,
            enclosing: None,
            fresh: false,
        }
    }
    pub fn block(self, statements: Vec<Statement>) -> Block {
        let public = self
            .fields
            .iter()
            .zip(self.public)
            .map(|(field, schema)| Field {
                name: field.name.clone(),
                schema,
            })
            .collect();
        Block {
            statements,
            fields: self.fields,
            public,
        }
    }
    pub fn into_fields(self) -> Vec<Field> {
        self.fields
    }
    /// The number of the record.
    pub fn record(&self) -> usize {
        self.record
    }
}
impl Resolver<'_> {
    /// Start the fields of a new record.
    pub(super) fn new_fields(&mut self) -> NewFields {
        self.records += 1;
        NewFields {
            record: self.records,
            ..NewFields::default()
        }
    }
    pub(super) fn root(
        &mut self,
        node: &SyntaxNode,
    ) -> Result<(Settings, Block, Option<Instances>), Error> {
        self.scopes.push();
        let mut fields = self.new_fields();
        let mut statements = Vec::new();
        let mut instances = None;
        let mut placement = Placement::default();
        for child in node.children() {
            self.reach(span(&child).start());
            if super::settings::is_setting(&child) {
                self.setting(&child, &mut placement)?;
                continue;
            }
            if child.kind() == K::Param {
                if placement.started() {
                    return Err(self.error(
                        ErrorCode::Context,
                        tokens(&child)[0].text_range(),
                        "parameters come before the first executable statement",
                    ));
                }
                placement.statement(&child);
                statements.push(self.parameter(&child, &fields.target())?);
                continue;
            }
            placement.statement(&child);
            if child.kind() == K::Instances {
                // Only a misplaced format, which says where it belongs, may
                // follow. This error is at the keyword, so it comes before
                // every error in the statement.
                let mut following =
                    std::iter::successors(child.next_sibling(), SyntaxNode::next_sibling);
                if following.any(|statement| statement.kind() != K::Format) {
                    return Err(self.error(
                        ErrorCode::Context,
                        tokens(&child)[0].text_range(),
                        "'instances' must be the last statement of the spec",
                    ));
                }
                instances = Some(self.instances(&child, &mut fields.target())?);
                continue;
            }
            statements.extend(self.statement(
                &child,
                &mut fields.target(),
                LineContext::Unbounded,
            )?);
        }
        self.scopes.pop();
        Ok((
            std::mem::take(&mut self.settings),
            fields.block(statements),
            instances,
        ))
    }
    /// `instances [COUNT] [key PATH] { ... }`, whose body writes the root
    /// record's fields after the prefix in a scope inside the prefix's.
    fn instances(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
    ) -> Result<Instances, Error> {
        let keyword = tokens(node)[0].text_range();
        let key_keyword = super::keyword(node, "key");
        let (mut count, mut key, mut body) = (None, None, None);
        for child in node.children() {
            if child.kind() == K::Block {
                body = Some(child);
            } else if key_keyword.is_some_and(|key| span(&child).start() > key.start()) {
                key = Some(child);
            } else {
                count = Some(child);
            }
        }
        let count = count
            .map(|node| {
                let count = self.expression(&node)?;
                self.require(&count, &Schema::Int)?;
                Ok::<_, Error>(count)
            })
            .transpose()?;
        let body = body.expect("instances body");
        let first_field = target.fields.len();
        let kept = self.scopes.assumptions();
        let ((statements, key), _) = self.splice(target, true, |resolver, inner| {
            let statements = resolver.statements(&body, inner, LineContext::Unbounded)?;
            // A rejected instance still yields its key, so the key relies on
            // no tag that the body's checks establish.
            resolver.scopes.forget(kept);
            // The key belongs to the completed record.
            resolver.reach(span(&body).end());
            let key = key.map(|node| resolver.instance_key(&node)).transpose()?;
            Ok((statements, key))
        })?;
        let start = match count {
            Some(_) => None,
            None => Some(block_start(&statements).ok_or_else(|| {
                self.error(
                    ErrorCode::Context,
                    keyword,
                    "instances without a count need a body that reads input",
                )
            })?),
        };
        Ok(Instances {
            keyword,
            count,
            start,
            statements,
            first_field,
            key,
        })
    }
    /// Note that preparation has come to `position`.
    fn reach(&mut self, position: TextSize) {
        self.reached = self.reached.max(position);
    }
    /// The value at a path, which the literals `true` and `false` are not.
    pub(super) fn value_path(&mut self, node: &SyntaxNode) -> Result<Expression, Error> {
        let path = self.expression(node)?;
        if node.kind() == K::Name && matches!(path.kind, ExpressionKind::Bool(_)) {
            return Err(self.error(
                ErrorCode::Name,
                path.span,
                "a path starts with the name of a value",
            ));
        }
        Ok(path)
    }
    /// The key path of `instances`: an int or a string, possibly absent. An
    /// exact decimal is an int in units, and its key has no places.
    fn instance_key(&mut self, node: &SyntaxNode) -> Result<Expression, Error> {
        let mut key = self.value_path(node)?;
        key.schema = key.schema.unscaled().into();
        if !matches!(key.schema.required(), Schema::Int | Schema::String) {
            return Err(self.error(
                ErrorCode::Type,
                key.span,
                "an instance key is an int or a string",
            ));
        }
        Ok(key)
    }
    /// A block read as a record in its own scope.
    pub(super) fn record(
        &mut self,
        node: &SyntaxNode,
        context: LineContext,
    ) -> Result<Block, Error> {
        self.scopes.push();
        let mut fields = self.new_fields();
        self.produce(span(node), || Producer::Record(fields.record()));
        self.statements(node, &mut fields.target(), context)
            .map(|statements| {
                self.scopes.pop();
                fields.block(statements)
            })
    }
    pub(super) fn statements(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
    ) -> Result<Vec<Statement>, Error> {
        let mut statements = Vec::new();
        for child in node.children() {
            self.reach(span(&child).start());
            self.statement(&child, target, context)
                .map(|statement| statements.extend(statement))?;
        }
        Ok(statements)
    }
    // Blocks nest through this function, so it only dispatches the
    // statements that can contain readers.
    fn statement(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
    ) -> Result<Option<Statement>, Error> {
        match node.kind() {
            K::Declaration | K::Let => self.declaration(node, target, context),
            K::Sections => self.sections_statement(node, target, context),
            K::Line => self.line(node, target, context),
            _ => self.flat_statement(node, target, context),
        }
    }
    /// A `sections` statement.
    fn sections_statement(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
    ) -> Result<Option<Statement>, Error> {
        self.sections(node, target, context).map(Some)
    }
    /// A `line` statement.
    fn line(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
    ) -> Result<Option<Statement>, Error> {
        self.line_statement(node, target, context).map(Some)
    }
    /// A statement that contains no reader.
    #[inline(never)]
    fn flat_statement(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
    ) -> Result<Option<Statement>, Error> {
        let statement = match node.kind() {
            K::Check => self.check(node, target)?,
            K::TypeDefinition => {
                self.type_definition(node, target)?;
                return Ok(None);
            }
            K::Expect => {
                let string = string_token(node);
                Statement::Expect {
                    text: DecodedString::new(string.text()).text,
                    span: string.text_range(),
                }
            }
            K::Skip => {
                let keyword = keyword(node, "skip").expect("skip keyword");
                self.line_boundary(keyword, context)?;
                Statement::SkipBlankLines { keyword }
            }
            K::Param => {
                return Err(self.error(
                    ErrorCode::Context,
                    tokens(node)[0].text_range(),
                    "parameters belong at the top level",
                ));
            }
            K::Format | K::Setting | K::Instances => {
                return Err(self.error(
                    ErrorCode::Context,
                    tokens(node)[0].text_range(),
                    "settings and instances belong at the top level",
                ));
            }
            _ => {
                return Err(self.error(
                    ErrorCode::Syntax(DiagnosticCode::Syntax),
                    span(node),
                    "expected a statement",
                ));
            }
        };
        Ok(Some(statement))
    }
    /// `param NAME: SCALAR [= DEFAULT]`, bound in the top-level scope
    /// without a field. The default sees earlier parameters and library
    /// constants, but not the parameter itself.
    fn parameter(&mut self, node: &SyntaxNode, target: &Fields<'_>) -> Result<Statement, Error> {
        let name = tokens(node)[1].clone();
        self.declarable(&name, target)?;
        let mut children = node.children();
        let declared = children.next().expect("parameter reader");
        let reader = self.reader(&declared, LineContext::Unbounded)?;
        self.parameter_reader(&reader, &declared)?;
        let default = children
            .next()
            .map(|node| {
                let default = self.expression(&node)?;
                self.require(&default, &reader.schema)?;
                Ok::<_, Error>(default)
            })
            .transpose()?;
        let slot = self.scopes.bind_value(name.text(), reader.schema.clone());
        self.scopes.know(
            slot,
            Known {
                field: None,
                alias: None,
                layouts: None,
            },
        );
        let id = self.define_name(
            &name,
            DefinitionKind::Parameter,
            &reader.schema,
            RecordSources::default(),
            None,
        );
        self.bind_name(slot, id);
        Ok(Statement::Param(Box::new(Parameter {
            name: name.text().into(),
            name_span: name.text_range(),
            reader,
            default,
        })))
    }
    /// Fail unless a parameter's reader converts one token to a fixed
    /// type, so that a textual and a typed argument agree. An adjustment,
    /// exact decimal or index mapping fails at its keyword when the
    /// parameter spells it, and otherwise at the reader's name.
    fn parameter_reader(&self, reader: &Reader, declared: &SyntaxNode) -> Result<(), Error> {
        let keyword = match &reader.base().kind {
            ReaderKind::Int {
                adjustment: Some(adjustment),
                ..
            } => return Err(self.parameter_context(adjustment.keyword)),
            ReaderKind::Int { .. }
            | ReaderKind::BigInt { .. }
            | ReaderKind::Float { .. }
            | ReaderKind::Word
            | ReaderKind::OneOf { base: None, .. } => return Ok(()),
            ReaderKind::Decimal { .. } => "decimal",
            ReaderKind::OneOf { base: Some(_), .. } => "as",
            _ => {
                return Err(self.error(
                    ErrorCode::Type,
                    reader.span,
                    "a parameter reads one token scalar",
                ));
            }
        };
        let at = declared
            .descendants_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.text() == keyword)
            .map_or(reader.span, |token| token.text_range());
        Err(self.parameter_context(at))
    }
    fn parameter_context(&self, at: TextRange) -> Error {
        self.error(
            ErrorCode::Context,
            at,
            "a parameter has no adjustment, exact decimal or index mapping",
        )
    }
    /// Fail when an operation that starts a physical line is inside a
    /// bounded line.
    pub(super) fn line_boundary(
        &self,
        keyword: TextRange,
        context: LineContext,
    ) -> Result<(), Error> {
        if context == LineContext::Bounded {
            return Err(self.error(
                ErrorCode::Context,
                keyword,
                "this starts a new line inside a bounded line",
            ));
        }
        Ok(())
    }
    /// Fail when `name` is reserved or the discard name.
    pub(super) fn bindable(&self, name: &SyntaxToken) -> Result<(), Error> {
        if is_reserved_name(name.text()) || name.text() == "_" {
            return Err(self.error(ErrorCode::Name, name.text_range(), "reserved name"));
        }
        Ok(())
    }
    /// Check that `name` may be declared in the innermost scope.
    pub(super) fn declarable(&self, name: &SyntaxToken, target: &Fields<'_>) -> Result<(), Error> {
        self.bindable(name)?;
        let text = name.text();
        let spliced = target.enclosing.is_some_and(|level| {
            (!target.fresh && self.scopes.declares_at(level, text))
                || self.scopes.names_field(target.record, text)
        });
        if self.scopes.declares(text) || spliced {
            return Err(self.error(
                ErrorCode::NameConflict,
                name.text_range(),
                "name already defined in this block",
            ));
        }
        Ok(())
    }
    /// Store a read or computed value in a new field and bind it. `public`
    /// is the field's schema after a successful read, `layouts` the layout
    /// table of a value read by a `layouts` reader, and `sources` the records
    /// of the value.
    pub(super) fn declare_field(
        &mut self,
        name: &SyntaxToken,
        schema: &Schema,
        public: Schema,
        layouts: Option<LayoutTree>,
        sources: RecordSources,
        target: &mut Fields<'_>,
    ) -> usize {
        target.fields.push(Field {
            name: name.text().into(),
            schema: schema.clone(),
        });
        target.public.push(public);
        let field = target.fields.len() - 1;
        let slot = self.scopes.bind_value(name.text(), schema.clone());
        self.scopes.know(
            slot,
            Known {
                field: Some((target.record, field)),
                alias: None,
                layouts,
            },
        );
        self.name_field(name, schema, sources, slot, (target.record, field));
        field
    }
    /// Resolves a field declaration or a `let` binding.
    fn declaration(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
    ) -> Result<Option<Statement>, Error> {
        self.declared(node, target).and_then(|declared| {
            if declared.reads {
                self.read_declaration(&declared.name, &declared.value, target, context)
            } else {
                self.computed_declaration(declared.local, &declared.name, &declared.value, target)
                    .map(Some)
            }
        })
    }
    /// The name and value of a declaration, which must be declarable.
    #[inline(never)]
    fn declared(&self, node: &SyntaxNode, target: &Fields<'_>) -> Result<Declared, Error> {
        let local = node.kind() == K::Let;
        let name = tokens(node)[usize::from(local)].clone();
        let value = node.children().next().expect("declared value");
        let reads = value.kind() == K::Type;
        let discarded = name.text() == "_";
        if discarded && (local || !reads) {
            return Err(self.error(
                ErrorCode::Name,
                name.text_range(),
                "only a read can discard its result",
            ));
        }
        if !discarded {
            self.declarable(&name, target)?;
        }
        Ok(Declared {
            local,
            name,
            value,
            reads,
        })
    }
    /// `NAME: READER`, or `_: READER`, which discards the result.
    fn read_declaration(
        &mut self,
        name: &SyntaxToken,
        value: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
    ) -> Result<Option<Statement>, Error> {
        self.reader(value, context)
            .map(|reader| Some(self.read_statement(name, reader, target)))
    }
    /// The statement that reads with `reader` into the field `name`.
    #[inline(never)]
    fn read_statement(
        &mut self,
        name: &SyntaxToken,
        reader: Reader,
        target: &mut Fields<'_>,
    ) -> Statement {
        let sources = self.reader_sources(&reader);
        let target = (name.text() != "_").then(|| Target {
            name: name.text().into(),
            field: self.declare_field(
                name,
                &reader.schema,
                public(&reader),
                layout_tree(&reader),
                sources,
                target,
            ),
        });
        Statement::Read { reader, target }
    }
    /// `NAME = EXPRESSION`, or `let NAME = EXPRESSION` when `local`.
    #[inline(never)]
    fn computed_declaration(
        &mut self,
        local: bool,
        name: &SyntaxToken,
        value: &SyntaxNode,
        target: &mut Fields<'_>,
    ) -> Result<Statement, Error> {
        let expression = self.expression(value)?;
        let alias = self.alias(&expression);
        let sources = self.expression_sources(&expression);
        let field = if local {
            let slot = self
                .scopes
                .bind_value(name.text(), expression.schema.clone());
            let id = self.define_name(
                name,
                DefinitionKind::Local,
                &expression.schema,
                sources,
                None,
            );
            self.bind_name(slot, id);
            None
        } else {
            // A computed value has no inferred decimal scale.
            let schema = expression.schema.unscaled();
            Some(self.declare_field(name, &schema, schema.clone(), None, sources, target))
        };
        let slot = self.scopes.next_slot() - 1;
        let record = field.map(|field| (target.record, field));
        self.scopes.know(
            slot,
            Known {
                field: record,
                alias,
                layouts: None,
            },
        );
        Ok(Statement::Compute {
            name: name.text().into(),
            expression,
            field,
        })
    }
    fn check(&mut self, node: &SyntaxNode, target: &mut Fields<'_>) -> Result<Statement, Error> {
        let mut children = node.children();
        let condition = children.next().expect("check condition");
        let expression = self.expression(&condition)?;
        self.require(&expression, &Schema::Bool)?;
        self.narrow(&expression, target);
        // Reading ends where the check fails, so its facts hold afterwards.
        let facts = self.established(&expression, true);
        self.scopes.assume(facts);
        let at = children
            .next()
            .map(|path| self.check_location(&path))
            .transpose()?;
        let message = DecodedString::new(string_token(node).text()).text;
        Ok(Statement::Check {
            expression,
            at,
            message,
            span: tokens(node)[0].text_range(),
        })
    }
    /// The `at` path of a check, which names a value: a scalar locates a
    /// failure at its token, and a collection or record at the zero-width
    /// start of its input.
    fn check_location(&mut self, node: &SyntaxNode) -> Result<Expression, Error> {
        let path = self.value_path(node)?;
        if !matches!(
            path.kind,
            ExpressionKind::Binding { .. }
                | ExpressionKind::Field { .. }
                | ExpressionKind::Index { .. }
        ) {
            return Err(self.error(
                ErrorCode::Type,
                path.span,
                "a check location must name a value",
            ));
        }
        Ok(path)
    }
    /// Define a named reader, checked where it is defined without knowing
    /// whether its uses are inside a bounded line.
    fn type_definition(&mut self, node: &SyntaxNode, target: &Fields<'_>) -> Result<(), Error> {
        let name = tokens(node)[1].clone();
        self.declarable(&name, target)?;
        let body = node.children().next().expect("defined reader");
        self.scopes.define(name.text(), body);
        let Some((_, Entry::Type(index))) = self.scopes.lookup(name.text()) else {
            unreachable!("defined reader is visible")
        };
        let index = *index;
        let reader = self.expand(index, LineContext::Unknown, name.text_range())?;
        self.name_reader(&name, index, &reader);
        Ok(())
    }
    fn line_statement(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
    ) -> Result<Statement, Error> {
        let keyword = keyword(node, "line").expect("line keyword");
        self.line_boundary(keyword, context)?;
        let child = node.children().next();
        match child.as_ref().map(SyntaxNode::kind) {
            Some(K::Pattern) => {
                let pattern_node = child.expect("pattern");
                let (pattern, exports) = self.splice(target, false, |resolver, inner| {
                    resolver.pattern(&pattern_node, inner)
                })?;
                Ok(Statement::Inline {
                    reader: Reader {
                        schema: Schema::Record(Vec::new()),
                        span: span(&pattern_node),
                        kind: ReaderKind::Pattern { keyword, pattern },
                    },
                    exports,
                })
            }
            Some(K::Block) => {
                let block_node = child.expect("block");
                let (statements, exports) = self.splice(target, false, |resolver, inner| {
                    resolver.statements(&block_node, inner, LineContext::Bounded)
                })?;
                let block = Reader {
                    schema: Schema::Record(Vec::new()),
                    span: span(&block_node),
                    kind: ReaderKind::Record(Block {
                        statements,
                        fields: Vec::new(),
                        public: Vec::new(),
                    }),
                };
                Ok(Statement::Inline {
                    reader: Reader {
                        schema: block.schema.clone(),
                        span: span(node),
                        kind: ReaderKind::Line {
                            keyword,
                            element: Box::new(block),
                        },
                    },
                    exports,
                })
            }
            _ => {
                let string = string_token(node);
                let text = DecodedString::new(string.text()).text;
                let mut symbols = text.chars();
                let (Some(symbol), None) = (symbols.next(), symbols.next()) else {
                    return Err(self.error(
                        ErrorCode::Syntax(gecode_iris_syntax::DiagnosticCode::Pattern),
                        string.text_range(),
                        "'line of' needs exactly one character",
                    ));
                };
                if matches!(symbol, ' ' | '\t') {
                    return Err(self.error(
                        ErrorCode::Syntax(gecode_iris_syntax::DiagnosticCode::Pattern),
                        string.text_range(),
                        "'line of' needs a character other than space or tab",
                    ));
                }
                Ok(Statement::LineOf {
                    keyword,
                    symbol,
                    span: string.text_range(),
                })
            }
        }
    }
    /// Resolve an inline block or pattern in its own scope, writing the
    /// enclosing record's fields. Returns the slots of the spliced fields,
    /// which are then bound in the enclosing scope in order.
    fn splice<T>(
        &mut self,
        target: &mut Fields<'_>,
        fresh: bool,
        resolve: impl FnOnce(&mut Self, &mut Fields<'_>) -> Result<T, Error>,
    ) -> Result<(T, Vec<usize>), Error> {
        let enclosing = self.scopes.level();
        let first = target.fields.len();
        self.scopes.push();
        let resolved = resolve(
            self,
            &mut Fields {
                fields: &mut *target.fields,
                public: &mut *target.public,
                record: target.record,
                enclosing: Some(enclosing),
                fresh,
            },
        )?;
        let exports: Vec<usize> = target.fields[first..]
            .iter()
            .map(|field| match self.scopes.lookup(&field.name) {
                Some((_, Entry::Value { slot, .. })) => *slot,
                _ => unreachable!("a spliced field is bound in its own scope"),
            })
            .collect();
        let level = self.scopes.level();
        let tables: Vec<_> = exports
            .iter()
            .map(|slot| {
                let layouts = self
                    .scopes
                    .known(level, *slot)
                    .and_then(|known| known.layouts.clone());
                (layouts, self.named_binding(level, *slot))
            })
            .collect();
        self.scopes.pop();
        for ((index, field), (layouts, id)) in
            target.fields.iter().enumerate().skip(first).zip(tables)
        {
            let slot = self.scopes.bind_value(&field.name, field.schema.clone());
            self.scopes.know(
                slot,
                Known {
                    field: Some((target.record, index)),
                    alias: None,
                    layouts,
                },
            );
            // The enclosing scope binds the same definition.
            self.bind_name(slot, id);
        }
        Ok((resolved, exports))
    }
}
/// The string token directly inside `node`.
fn string_token(node: &SyntaxNode) -> SyntaxToken {
    tokens(node)
        .into_iter()
        .find(|token| token.kind() == K::String)
        .expect("string token")
}
/// The parts of a declaration: whether it is a `let` binding, its name, its
/// value and whether the value is a reader.
struct Declared {
    local: bool,
    name: SyntaxToken,
    value: SyntaxNode,
    reads: bool,
}
