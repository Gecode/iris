//! Blocks and statements: declarations, checks, literals, line statements
//! and the splicing of inline blocks and patterns into the enclosing record.
use super::{
    Block, Expression, ExpressionKind, Field, LineContext, Reader, ReaderKind, Resolver, Schema,
    Settings, Statement, Target, keyword, scope::Entry, settings::Placement, span, tokens,
};
use crate::{Error, ErrorCode};
use gecode_iris_syntax::{DecodedString, SyntaxKind as K, SyntaxNode, SyntaxToken, TextRange};

/// Names that a declaration or `let` may not bind.
const RESERVED_NAMES: &[&str] = &[
    "true",
    "false",
    "until",
    "line",
    "int",
    "float",
    "word",
    "rest",
    "format",
    "comment",
    "stop",
    "ignore",
    "separators",
    "param",
    "instances",
    "let",
    "type",
    "check",
    "expect",
    "skip",
    "sections",
    "if",
    "raw",
    "chars",
    "keyed",
    "matrix",
    "choice",
    "bigint",
    "decimal",
    "one",
    "layouts",
];
/// Where the statements of a scope write their fields.
pub(super) struct Fields<'f> {
    pub fields: &'f mut Vec<Field>,
    /// The scope an inline block or pattern splices its fields into.
    pub enclosing: Option<usize>,
}
impl Resolver<'_> {
    pub(super) fn root(&mut self, node: &SyntaxNode) -> Result<(Settings, Block), Error> {
        self.scopes.push();
        let mut fields = Vec::new();
        let mut statements = Vec::new();
        let mut placement = Placement::default();
        for child in node.children() {
            if super::settings::is_setting(&child) {
                self.setting(&child, &mut placement)?;
                continue;
            }
            placement.statement(&child);
            let mut target = Fields {
                fields: &mut fields,
                enclosing: None,
            };
            statements.extend(self.statement(&child, &mut target, LineContext::Unbounded)?);
        }
        self.scopes.pop();
        Ok((
            std::mem::take(&mut self.settings),
            Block { statements, fields },
        ))
    }
    /// A block read as a record in its own scope.
    pub(super) fn record(
        &mut self,
        node: &SyntaxNode,
        context: LineContext,
    ) -> Result<Block, Error> {
        self.scopes.push();
        let mut fields = Vec::new();
        let statements = self.statements(
            node,
            &mut Fields {
                fields: &mut fields,
                enclosing: None,
            },
            context,
        )?;
        self.scopes.pop();
        Ok(Block { statements, fields })
    }
    fn statements(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
    ) -> Result<Vec<Statement>, Error> {
        let mut statements = Vec::new();
        for child in node.children() {
            statements.extend(self.statement(&child, target, context)?);
        }
        Ok(statements)
    }
    fn statement(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
    ) -> Result<Option<Statement>, Error> {
        let statement = match node.kind() {
            K::Declaration | K::Let => self.declaration(node, target, context)?,
            K::Check => self.check(node)?,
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
            K::Line => self.line_statement(node, target, context)?,
            _ => return Err(self.unsupported(span(node), "this statement")),
        };
        Ok(Some(statement))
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
        if RESERVED_NAMES.contains(&name.text()) || name.text() == "_" {
            return Err(self.error(ErrorCode::Name, name.text_range(), "reserved name"));
        }
        Ok(())
    }
    /// Check that `name` may be declared in the innermost scope.
    pub(super) fn declarable(&self, name: &SyntaxToken, target: &Fields<'_>) -> Result<(), Error> {
        self.bindable(name)?;
        let text = name.text();
        let spliced = target.enclosing.is_some_and(|level| {
            self.scopes.declares_at(level, text) || target.fields.iter().any(|f| f.name == text)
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
    /// Store a read or computed value in a new field and bind it.
    pub(super) fn declare_field(
        &mut self,
        name: &str,
        schema: &Schema,
        target: &mut Fields<'_>,
    ) -> usize {
        target.fields.push(Field {
            name: name.into(),
            schema: schema.clone(),
        });
        self.scopes.bind_value(name, schema.clone());
        target.fields.len() - 1
    }
    /// Resolves a field declaration or a `let` binding.
    fn declaration(
        &mut self,
        node: &SyntaxNode,
        target: &mut Fields<'_>,
        context: LineContext,
    ) -> Result<Statement, Error> {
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
        if reads {
            let reader = self.reader(&value, context)?;
            let target = (!discarded).then(|| Target {
                name: name.text().into(),
                field: self.declare_field(name.text(), &reader.schema, target),
            });
            return Ok(Statement::Read { reader, target });
        }
        let expression = self.expression(&value)?;
        let field = if local {
            self.scopes
                .bind_value(name.text(), expression.schema.clone());
            None
        } else {
            Some(self.declare_field(name.text(), &expression.schema, target))
        };
        Ok(Statement::Compute {
            name: name.text().into(),
            expression,
            field,
        })
    }
    fn check(&mut self, node: &SyntaxNode) -> Result<Statement, Error> {
        let mut children = node.children();
        let condition = children.next().expect("check condition");
        let expression = self.expression(&condition)?;
        self.require(&expression, &Schema::Bool)?;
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
    /// The `at` path of a check, which must name a scalar value.
    fn check_location(&mut self, node: &SyntaxNode) -> Result<Expression, Error> {
        let path = self.expression(node)?;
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
        if matches!(
            path.schema,
            Schema::Array(_) | Schema::Matrix(_) | Schema::Record(_)
        ) {
            // Their effective source, the start of their first element, is
            // not tracked yet.
            return Err(self.unsupported(path.span, "a check location at a collection or record"));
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
        self.expand(index, LineContext::Unknown, name.text_range())?;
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
                let (pattern, exports) = self.splice(target, |resolver, inner| {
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
                let (statements, exports) = self.splice(target, |resolver, inner| {
                    resolver.statements(&block_node, inner, LineContext::Bounded)
                })?;
                let block = Reader {
                    schema: Schema::Record(Vec::new()),
                    span: span(&block_node),
                    kind: ReaderKind::Record(Block {
                        statements,
                        fields: Vec::new(),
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
        resolve: impl FnOnce(&mut Self, &mut Fields<'_>) -> Result<T, Error>,
    ) -> Result<(T, Vec<usize>), Error> {
        let enclosing = self.scopes.level();
        let first = target.fields.len();
        self.scopes.push();
        let resolved = resolve(
            self,
            &mut Fields {
                fields: &mut *target.fields,
                enclosing: Some(enclosing),
            },
        )?;
        let exports = target.fields[first..]
            .iter()
            .map(|field| match self.scopes.lookup(&field.name) {
                Some((_, Entry::Value { slot, .. })) => *slot,
                _ => unreachable!("a spliced field is bound in its own scope"),
            })
            .collect();
        self.scopes.pop();
        for field in &target.fields[first..] {
            self.scopes.bind_value(&field.name, field.schema.clone());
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
