//! Blocks and statements: declarations, checks, literals, line statements
//! and the splicing of inline blocks and patterns into the enclosing record.
use super::{
    Block, Expression, ExpressionKind, Field, Instances, LineContext, Parameter, Reader,
    ReaderKind, Resolver, Schema, Settings, Statement, Target, keyword,
    readers::{LayoutTree, block_start, layout_tree, public},
    scope::{Entry, Known, Trust},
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
    /// The public schema of each field, before the facts of the record
    /// narrow it, and the number of its value.
    pub public: &'f mut Vec<(Schema, usize)>,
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
    public: Vec<(Schema, usize)>,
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
    /// The block of these fields and `statements`.
    #[inline(never)]
    pub fn block(self, statements: Vec<Statement>) -> Block {
        let public = self
            .fields
            .iter()
            .zip(self.public)
            .map(|(field, (schema, _))| Field {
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
    /// The public schema of each field, to be narrowed, with the number of
    /// its value.
    pub fn settled(&mut self) -> impl Iterator<Item = (&mut Schema, usize)> {
        self.public
            .iter_mut()
            .map(|(schema, value)| (schema, *value))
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
            self.statement(
                &child,
                &mut fields.target(),
                LineContext::Unbounded,
                &mut statements,
            )?;
        }
        self.settle(&mut fields);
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
        self.scopes.in_instance = true;
        let ((statements, key), _) = self.splice(target, true, |resolver, inner| {
            resolver.enter(&body)?;
            let statements = resolver.statements(&body, inner, LineContext::Unbounded);
            resolver.leave();
            let statements = statements?;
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
                self.settle(&mut fields);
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
            self.statement(&child, target, context, &mut statements)?;
        }
        Ok(statements)
    }
    /// Resolve the statement `node` into `statements`. Blocks nest through
    /// this function and those of the statements that contain readers, which
    /// keep the statement itself, a large value, out of their frames.
    fn statement(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
        statements: &mut Vec<Statement>,
    ) -> Result<(), Error> {
        match node.kind() {
            K::Declaration | K::Let => self.declaration(node, target, context, statements),
            K::Sections => self.sections(node, target, context, statements),
            K::Line => self.line_statement(node, target, context, statements),
            K::TypeDefinition => self.type_definition(node, target),
            _ => self.push_flat_statement(node, target, context, statements),
        }
    }
    /// Add the statement `node`, which contains no reader.
    #[inline(never)]
    fn push_flat_statement(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
        statements: &mut Vec<Statement>,
    ) -> Result<(), Error> {
        statements.push(self.flat_statement(node, target, context)?);
        Ok(())
    }
    fn flat_statement(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
    ) -> Result<Statement, Error> {
        let statement = match node.kind() {
            K::Check => self.check(node, target)?,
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
        Ok(statement)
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
        self.scopes.know(slot, Known::default());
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
            reader: *reader,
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
        let field = target.fields.len() - 1;
        let slot = self.scopes.bind_value(name.text(), schema.clone());
        if public != *schema {
            self.scopes.deliver(public.clone());
        }
        target.public.push((public, self.scopes.last_value()));
        self.scopes.know(
            slot,
            Known {
                field: Some((target.record, field)),
                layouts,
                ..Known::default()
            },
        );
        self.name_field(name, schema, sources, slot, (target.record, field));
        field
    }
    /// Resolves a field declaration or a `let` binding.
    #[inline(never)]
    fn declaration(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
        statements: &mut Vec<Statement>,
    ) -> Result<(), Error> {
        let declared = self.declared(node, target)?;
        if declared.reads {
            // `NAME: READER`, or `_: READER`, which discards the result.
            self.reader(&declared.value, context)
                .map(|reader| self.read_statement(&declared.name, reader, target, statements))
        } else {
            self.computed_declaration(&declared, target, statements)
        }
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
    /// Add the statement that reads with `reader` into the field `name`.
    #[inline(never)]
    fn read_statement(
        &mut self,
        name: &SyntaxToken,
        reader: Box<Reader>,
        target: &mut Fields<'_>,
        statements: &mut Vec<Statement>,
    ) {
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
        statements.push(Statement::Read {
            reader: *reader,
            target,
        });
    }
    /// `NAME = EXPRESSION`, or `let NAME = EXPRESSION` when `local`.
    #[inline(never)]
    fn computed_declaration(
        &mut self,
        declared: &Declared,
        target: &mut Fields<'_>,
        statements: &mut Vec<Statement>,
    ) -> Result<(), Error> {
        let Declared { local, name, .. } = declared;
        let expression = self.expression(&declared.value)?;
        let alias = self.alias(&expression);
        let origin = self.place(&expression);
        let sources = self.expression_sources(&expression);
        let field = if *local {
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
        if let Some(path) = origin {
            self.scopes.repeats(path);
        }
        self.scopes.know(
            slot,
            Known {
                field: record,
                alias,
                ..Known::default()
            },
        );
        statements.push(Statement::Compute {
            name: name.text().into(),
            expression,
            field,
        });
        Ok(())
    }
    fn check(&mut self, node: &SyntaxNode, target: &Fields<'_>) -> Result<Statement, Error> {
        self.trust = Trust::Accepted;
        let mut children = node.children();
        let condition = children.next().expect("check condition");
        let expression = self.expression(&condition)?;
        self.require(&expression, &Schema::Bool)?;
        // The path locates a false condition, so its facts do not hold there.
        let at = children
            .next()
            .map(|path| self.check_location(&path))
            .transpose()?;
        self.establish(&expression, target.record);
        self.trust = Trust::Always;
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
                | ExpressionKind::Member { .. }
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
    #[inline(never)]
    fn type_definition(&mut self, node: &SyntaxNode, target: &Fields<'_>) -> Result<(), Error> {
        let (name, index) = self.defined_reader(node, target)?;
        self.expand(index, LineContext::Unknown, name.text_range())
            .map(|reader| self.name_reader(&name, index, &reader))
    }
    /// Bind the name of the type definition `node`, and return it with the
    /// index of the named reader.
    #[inline(never)]
    fn defined_reader(
        &mut self,
        node: &SyntaxNode,
        target: &Fields<'_>,
    ) -> Result<(SyntaxToken, usize), Error> {
        let name = tokens(node)[1].clone();
        self.declarable(&name, target)?;
        let body = node.children().next().expect("defined reader");
        self.scopes.define(name.text(), body);
        let Some((_, Entry::Type(index))) = self.scopes.lookup(name.text()) else {
            unreachable!("defined reader is visible")
        };
        let index = *index;
        Ok((name, index))
    }
    /// `line { ... }`, `line PATTERN` or `line of "CHARACTER"`.
    #[inline(never)]
    fn line_statement(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
        statements: &mut Vec<Statement>,
    ) -> Result<(), Error> {
        let keyword = keyword(node, "line").expect("line keyword");
        self.line_boundary(keyword, context)?;
        let Some(contents) = node.children().next() else {
            return self.line_of(node, keyword, statements);
        };
        if contents.kind() == K::Pattern {
            return self.line_pattern(&contents, keyword, target, statements);
        }
        self.enter(&contents)?;
        let spliced = self.splice(target, false, |resolver, inner| {
            resolver.statements(&contents, inner, LineContext::Bounded)
        });
        self.leave();
        let (inner, exports) = spliced?;
        push_line_block(node, keyword, &contents, inner, exports, statements);
        Ok(())
    }
    #[inline(never)]
    fn line_pattern(
        &mut self,
        node: &SyntaxNode,
        keyword: TextRange,
        target: &mut Fields<'_>,
        statements: &mut Vec<Statement>,
    ) -> Result<(), Error> {
        let (pattern, exports) = self.splice(target, false, |resolver, inner| {
            resolver.pattern(node, inner)
        })?;
        statements.push(Statement::Inline {
            reader: Reader {
                schema: Schema::Record(Vec::new()),
                span: span(node),
                kind: ReaderKind::Pattern { keyword, pattern },
            },
            exports,
        });
        Ok(())
    }
    #[inline(never)]
    fn line_of(
        &self,
        node: &SyntaxNode,
        keyword: TextRange,
        statements: &mut Vec<Statement>,
    ) -> Result<(), Error> {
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
        statements.push(Statement::LineOf {
            keyword,
            symbol,
            span: string.text_range(),
        });
        Ok(())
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
        Ok((resolved, self.export(target, first)))
    }
    /// Bind the fields of `target` from `first` on, which the innermost scope
    /// reads, in the enclosing scope, and return their slots in the scope,
    /// which ends.
    #[inline(never)]
    fn export(&mut self, target: &Fields<'_>, first: usize) -> Vec<usize> {
        let exports: Vec<usize> = target.fields[first..]
            .iter()
            .map(|field| match self.scopes.lookup(&field.name) {
                Some((_, Entry::Value { slot, .. })) => *slot,
                _ => unreachable!("a spliced field is bound in its own scope"),
            })
            .collect();
        let level = self.scopes.level();
        let known: Vec<_> = exports
            .iter()
            .map(|slot| {
                let known = self.scopes.known(level, *slot);
                let known = known.expect("a spliced field is known").clone();
                (known, self.named_binding(level, *slot))
            })
            .collect();
        self.scopes.pop_into_enclosing();
        for (field, (known, id)) in target.fields.iter().skip(first).zip(known) {
            let slot = self.scopes.bind_value(&field.name, field.schema.clone());
            self.scopes.keep(slot, known);
            // The enclosing scope binds the same definition.
            self.bind_name(slot, id);
        }
        exports
    }
}
/// Add the statement `node`, which reads the statements `inner` of `block`
/// from one line into the enclosing record.
#[inline(never)]
fn push_line_block(
    node: &SyntaxNode,
    keyword: TextRange,
    block: &SyntaxNode,
    inner: Vec<Statement>,
    exports: Vec<usize>,
    statements: &mut Vec<Statement>,
) {
    let block = Reader {
        schema: Schema::Record(Vec::new()),
        span: span(block),
        kind: ReaderKind::Record(Block {
            statements: inner,
            fields: Vec::new(),
            public: Vec::new(),
        }),
    };
    statements.push(Statement::Inline {
        reader: Reader {
            schema: block.schema.clone(),
            span: span(node),
            kind: ReaderKind::Line {
                keyword,
                element: Box::new(block),
            },
        },
        exports,
    });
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
