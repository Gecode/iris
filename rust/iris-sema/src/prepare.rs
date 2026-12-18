//! Resolve the supported readers and their result shapes before input exists.
use crate::{Error, ErrorCode};
use gecode_iris_syntax::{
    DecodedString, Parse, SourceLocation, SyntaxKind as K, SyntaxNode, SyntaxToken, TextRange,
};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Schema {
    Int,
    Bool,
    String,
    Array(Box<Schema>),
    Record(Vec<Field>),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub schema: Schema,
}
#[derive(Debug, Clone)]
pub struct Prepared {
    pub body: Block,
    pub schema: Schema,
}
#[derive(Debug, Clone)]
pub struct Block {
    pub statements: Vec<Statement>,
    pub fields: Vec<Field>,
}
#[derive(Debug, Clone)]
pub enum Statement {
    Read {
        reader: Reader,
        field: Option<usize>,
    },
    Compute {
        name: String,
        expression: Expression,
        field: Option<usize>,
    },
    Check {
        expression: Expression,
        message: String,
        span: TextRange,
    },
}
#[derive(Debug, Clone)]
pub struct Reader {
    pub kind: ReaderKind,
    pub schema: Schema,
    pub span: TextRange,
}
#[derive(Debug, Clone)]
pub enum ReaderKind {
    Int {
        lower: Option<Expression>,
        upper: Option<Expression>,
        exclusive: bool,
    },
    Word,
    Array {
        count: Expression,
        element: Box<Reader>,
    },
    Line(Box<Reader>),
    Record(Block),
}
#[derive(Debug, Clone)]
pub struct Expression {
    pub kind: ExpressionKind,
    pub schema: Schema,
    pub span: TextRange,
}
#[derive(Debug, Clone)]
pub enum ExpressionKind {
    Int(i64),
    Bool(bool),
    Binding {
        depth: usize,
        slot: usize,
    },
    Field {
        base: Box<Expression>,
        slot: usize,
    },
    Index {
        subscript: TextRange,
        base: Box<Expression>,
        index: Box<Expression>,
    },
    Unary {
        operator_span: TextRange,
        operator: UnaryOperator,
        operand: Box<Expression>,
    },
    Binary {
        operator_span: TextRange,
        operator: BinaryOperator,
        left: Box<Expression>,
        right: Box<Expression>,
    },
    Call {
        function: Function,
        argument: Box<Expression>,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOperator {
    /// `-`, on an int.
    Negate,
    /// `!`, on a bool.
    Not,
}
/// A binary operator, grouped by the types of its operands and result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOperator {
    /// Short-circuiting, from bools to a bool.
    Logical(LogicalOperator),
    /// From ints to a bool.
    Comparison(ComparisonOperator),
    /// Checked, from ints to an int.
    Arithmetic(ArithmeticOperator),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogicalOperator {
    And,
    Or,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparisonOperator {
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArithmeticOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}
/// A function of one array.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Function {
    /// The number of elements.
    Size,
    /// Whether no two int elements are equal.
    Distinct,
}
impl BinaryOperator {
    fn from_token(text: &str) -> Option<Self> {
        use {ArithmeticOperator as A, ComparisonOperator as C, LogicalOperator as L};
        Some(match text {
            "&&" => Self::Logical(L::And),
            "||" => Self::Logical(L::Or),
            "==" => Self::Comparison(C::Equal),
            "!=" => Self::Comparison(C::NotEqual),
            "<" => Self::Comparison(C::Less),
            "<=" => Self::Comparison(C::LessOrEqual),
            ">" => Self::Comparison(C::Greater),
            ">=" => Self::Comparison(C::GreaterOrEqual),
            "+" => Self::Arithmetic(A::Add),
            "-" => Self::Arithmetic(A::Subtract),
            "*" => Self::Arithmetic(A::Multiply),
            "/" => Self::Arithmetic(A::Divide),
            "%" => Self::Arithmetic(A::Remainder),
            _ => return None,
        })
    }
    fn operand_schema(self) -> Schema {
        match self {
            Self::Logical(_) => Schema::Bool,
            Self::Comparison(_) | Self::Arithmetic(_) => Schema::Int,
        }
    }
    fn result_schema(self) -> Schema {
        match self {
            Self::Logical(_) | Self::Comparison(_) => Schema::Bool,
            Self::Arithmetic(_) => Schema::Int,
        }
    }
}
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
struct Binding {
    slot: usize,
    schema: Schema,
}
struct Resolver<'a> {
    parsed: &'a Parse,
    source: String,
    scopes: Vec<HashMap<String, Binding>>,
}

pub fn prepare(parsed: &Parse) -> Result<Prepared, Error> {
    if let Some(diagnostic) = parsed.diagnostics().first() {
        return Err(diagnostic.into());
    }
    let mut resolver = Resolver {
        parsed,
        source: parsed.syntax().to_string(),
        scopes: Vec::new(),
    };
    let body = resolver.block(&parsed.syntax(), false)?;
    Ok(Prepared {
        schema: Schema::Record(body.fields.clone()),
        body,
    })
}
impl Resolver<'_> {
    fn error(&self, code: ErrorCode, span: TextRange, message: &str) -> Error {
        let prefix = &self.source[..usize::from(span.start())];
        Error {
            code,
            message: message.into(),
            range: span,
            owner: None,
            location: SourceLocation {
                origin: self.parsed.origin().into(),
                line: prefix.bytes().filter(|b| *b == b'\n').count() + 1,
                column: Some(prefix.rsplit('\n').next().unwrap_or("").len() + 1),
            },
        }
    }
    fn block(&mut self, node: &SyntaxNode, bounded: bool) -> Result<Block, Error> {
        self.scopes.push(HashMap::new());
        let mut statements = Vec::new();
        let mut fields = Vec::new();
        for statement in node.children() {
            let operation = match statement.kind() {
                K::Declaration | K::Let => self.declaration(&statement, bounded, &mut fields)?,
                K::Check => self.check(&statement)?,
                _ => {
                    return Err(self.error(
                        ErrorCode::Syntax(gecode_iris_syntax::DiagnosticCode::Syntax),
                        span(&statement),
                        "reader construct is not implemented yet",
                    ));
                }
            };
            statements.push(operation);
        }
        self.scopes.pop();
        Ok(Block { statements, fields })
    }
    /// Resolves a field declaration or a `let` binding. A declared field is
    /// appended to `fields`, and every name but `_` is bound in the innermost
    /// scope.
    fn declaration(
        &mut self,
        statement: &SyntaxNode,
        bounded: bool,
        fields: &mut Vec<Field>,
    ) -> Result<Statement, Error> {
        let local = statement.kind() == K::Let;
        let name = &tokens(statement)[usize::from(local)];
        let name_text = name.text();
        let discarded = name_text == "_";
        if self.scopes.last().unwrap().contains_key(name_text) {
            return Err(self.error(
                ErrorCode::NameConflict,
                name.text_range(),
                "name already defined in this block",
            ));
        }
        if RESERVED_NAMES.contains(&name_text) || (local && discarded) {
            return Err(self.error(ErrorCode::Name, name.text_range(), "reserved name"));
        }
        let field = (!local && !discarded).then_some(fields.len());
        let value = statement
            .children()
            .next()
            .ok_or_else(|| self.error(ErrorCode::Type, span(statement), "missing value"))?;
        let (operation, schema) = if value.kind() == K::Type {
            let reader = self.reader(&value, bounded)?;
            let schema = reader.schema.clone();
            (Statement::Read { reader, field }, schema)
        } else {
            if discarded {
                return Err(self.error(
                    ErrorCode::Name,
                    name.text_range(),
                    "only a read can discard its result",
                ));
            }
            let expression = self.expression(&value)?;
            let schema = expression.schema.clone();
            (
                Statement::Compute {
                    name: name_text.into(),
                    expression,
                    field,
                },
                schema,
            )
        };
        if field.is_some() {
            fields.push(Field {
                name: name_text.into(),
                schema: schema.clone(),
            });
        }
        if !discarded {
            let scope = self.scopes.last_mut().unwrap();
            let slot = scope.len();
            scope.insert(name_text.into(), Binding { slot, schema });
        }
        Ok(operation)
    }
    fn check(&mut self, statement: &SyntaxNode) -> Result<Statement, Error> {
        let condition = statement.children().next().unwrap();
        let expression = self.expression(&condition)?;
        self.require(&expression, &Schema::Bool)?;
        let tokens = tokens(statement);
        let message = tokens
            .iter()
            .find(|t| t.kind() == K::String)
            .map(|t| DecodedString::new(t.text()).text)
            .unwrap_or_default();
        Ok(Statement::Check {
            expression,
            message,
            span: tokens[0].text_range(),
        })
    }
    fn reader(&mut self, node: &SyntaxNode, bounded: bool) -> Result<Reader, Error> {
        let node = if node.kind() == K::Type {
            node.children().next().unwrap()
        } else {
            node.clone()
        };
        let children: Vec<_> = node.children().collect();
        let (kind, schema) = match node.kind() {
            K::BaseType if node.to_string() == "int" => (
                ReaderKind::Int {
                    lower: None,
                    upper: None,
                    exclusive: false,
                },
                Schema::Int,
            ),
            K::BaseType if node.to_string() == "word" => (ReaderKind::Word, Schema::String),
            K::Range => {
                let expressions = children
                    .iter()
                    .map(|n| self.expression(n))
                    .collect::<Result<Vec<_>, _>>()?;
                for expression in &expressions {
                    self.require(expression, &Schema::Int)?;
                }
                let operator = tokens(&node)[0].text_range().start();
                let has_lower = children
                    .first()
                    .is_some_and(|child| span(child).start() < operator);
                let (lower, upper) = if !has_lower {
                    (None, expressions.first().cloned())
                } else {
                    (expressions.first().cloned(), expressions.get(1).cloned())
                };
                let exclusive = tokens(&node).iter().any(|t| t.text() == "..<");
                (
                    ReaderKind::Int {
                        lower,
                        upper,
                        exclusive,
                    },
                    Schema::Int,
                )
            }
            K::ArrayReader => {
                let count = self.expression(&children[0])?;
                self.require(&count, &Schema::Int)?;
                let element = self.reader(&children[1], bounded)?;
                let schema = Schema::Array(Box::new(element.schema.clone()));
                (
                    ReaderKind::Array {
                        count,
                        element: Box::new(element),
                    },
                    schema,
                )
            }
            K::LineReader => {
                if bounded {
                    return Err(self.error(
                        ErrorCode::Context,
                        tokens(&node)[0].text_range(),
                        "line reader inside a bounded line",
                    ));
                }
                let element = self.reader(&children[0], true)?;
                let schema = element.schema.clone();
                (ReaderKind::Line(Box::new(element)), schema)
            }
            K::Block => {
                let block = self.block(&node, bounded)?;
                let schema = Schema::Record(block.fields.clone());
                (ReaderKind::Record(block), schema)
            }
            _ => {
                return Err(self.error(
                    ErrorCode::Type,
                    span(&node),
                    "reader is not implemented yet",
                ));
            }
        };
        Ok(Reader {
            kind,
            schema,
            span: span(&node),
        })
    }
    fn require(&self, expression: &Expression, schema: &Schema) -> Result<(), Error> {
        if expression.schema == *schema {
            Ok(())
        } else {
            Err(self.error(
                ErrorCode::Type,
                expression.span,
                "expression has the wrong type",
            ))
        }
    }
    fn expression(&mut self, node: &SyntaxNode) -> Result<Expression, Error> {
        let children: Vec<_> = node.children().collect();
        let tokens = tokens(node);
        let (kind, schema) = match node.kind() {
            K::Literal => {
                let value = tokens[0].text().parse().map_err(|_| {
                    self.error(
                        ErrorCode::Syntax(gecode_iris_syntax::DiagnosticCode::Number),
                        span(node),
                        "integer is outside the signed 64-bit range",
                    )
                })?;
                (ExpressionKind::Int(value), Schema::Int)
            }
            K::Name => {
                let name = tokens[0].text();
                if name == "true" || name == "false" {
                    (ExpressionKind::Bool(name == "true"), Schema::Bool)
                } else {
                    let (depth, binding) = self
                        .scopes
                        .iter()
                        .rev()
                        .enumerate()
                        .find_map(|(depth, scope)| scope.get(name).map(|binding| (depth, binding)))
                        .ok_or_else(|| self.error(ErrorCode::Name, span(node), "unknown name"))?;
                    (
                        ExpressionKind::Binding {
                            depth,
                            slot: binding.slot,
                        },
                        binding.schema.clone(),
                    )
                }
            }
            K::Field => {
                let base = self.expression(&children[0])?;
                let name = tokens.last().unwrap().text();
                let (slot, schema) = field_schema(&base.schema, name).ok_or_else(|| {
                    self.error(
                        ErrorCode::Name,
                        tokens.last().unwrap().text_range(),
                        "unknown record field",
                    )
                })?;
                (
                    ExpressionKind::Field {
                        base: Box::new(base),
                        slot,
                    },
                    schema,
                )
            }
            K::IndexExpression => {
                let base = self.expression(&children[0])?;
                let index = self.expression(&children[1])?;
                self.require(&index, &Schema::Int)?;
                let Schema::Array(element) = &base.schema else {
                    return Err(self.error(ErrorCode::Type, span(node), "index needs an array"));
                };
                let schema = *element.clone();
                (
                    ExpressionKind::Index {
                        subscript: TextRange::new(
                            tokens[0].text_range().start(),
                            tokens.last().unwrap().text_range().end(),
                        ),
                        base: Box::new(base),
                        index: Box::new(index),
                    },
                    schema,
                )
            }
            K::Parenthesized => return self.expression(&children[0]),
            K::Unary => {
                let (operator, schema) = match tokens[0].text() {
                    "!" => (UnaryOperator::Not, Schema::Bool),
                    _ => (UnaryOperator::Negate, Schema::Int),
                };
                let operand = self.expression(&children[0])?;
                self.require(&operand, &schema)?;
                (
                    ExpressionKind::Unary {
                        operator_span: tokens[0].text_range(),
                        operator,
                        operand: Box::new(operand),
                    },
                    schema,
                )
            }
            K::Binary => {
                let left = self.expression(&children[0])?;
                let right = self.expression(&children[1])?;
                let operator_token = tokens.iter().find(|t| t.kind() == K::Punct).unwrap();
                let operator =
                    BinaryOperator::from_token(operator_token.text()).ok_or_else(|| {
                        self.error(
                            ErrorCode::Type,
                            operator_token.text_range(),
                            "operator is not implemented yet",
                        )
                    })?;
                self.require(&left, &operator.operand_schema())?;
                self.require(&right, &left.schema)?;
                (
                    ExpressionKind::Binary {
                        operator_span: operator_token.text_range(),
                        operator,
                        left: Box::new(left),
                        right: Box::new(right),
                    },
                    operator.result_schema(),
                )
            }
            K::Call => {
                if children.len() != 1 {
                    return Err(self.error(
                        ErrorCode::Type,
                        span(node),
                        "expected one array argument",
                    ));
                }
                let argument = self.expression(&children[0])?;
                let Schema::Array(element) = &argument.schema else {
                    return Err(self.error(ErrorCode::Type, argument.span, "expected an array"));
                };
                let (function, schema) = match tokens[0].text() {
                    "distinct" if **element == Schema::Int => (Function::Distinct, Schema::Bool),
                    "size" => (Function::Size, Schema::Int),
                    _ => {
                        return Err(self.error(
                            ErrorCode::Type,
                            span(node),
                            "function is not implemented for this type",
                        ));
                    }
                };
                (
                    ExpressionKind::Call {
                        function,
                        argument: Box::new(argument),
                    },
                    schema,
                )
            }
            _ => {
                return Err(self.error(
                    ErrorCode::Type,
                    span(node),
                    "expression is not implemented yet",
                ));
            }
        };
        Ok(Expression {
            kind,
            schema,
            span: span(node),
        })
    }
}
fn field_schema(schema: &Schema, name: &str) -> Option<(usize, Schema)> {
    match schema {
        Schema::Record(fields) => fields
            .iter()
            .enumerate()
            .find(|(_, field)| field.name == name)
            .map(|(slot, field)| (slot, field.schema.clone())),
        Schema::Array(element) => {
            let (slot, schema) = field_schema(element, name)?;
            Some((slot, Schema::Array(Box::new(schema))))
        }
        _ => None,
    }
}
fn tokens(node: &SyntaxNode) -> Vec<SyntaxToken> {
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !matches!(t.kind(), K::Whitespace | K::Comment))
        .collect()
}
fn span(node: &SyntaxNode) -> TextRange {
    let tokens: Vec<_> = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !matches!(t.kind(), K::Whitespace | K::Comment))
        .collect();
    TextRange::new(
        tokens.first().unwrap().text_range().start(),
        tokens.last().unwrap().text_range().end(),
    )
}
