//! Expressions: literals, names, paths, operators and array functions.
use super::{
    BinaryOperator, Expression, ExpressionKind, Function, Layer, Quantifier, Resolver, Schema,
    UnaryOperator, scope::Entry, span, tokens,
};
use crate::{Error, ErrorCode};
use gecode_iris_syntax::{DecodedString, DiagnosticCode, SyntaxKind as K, SyntaxNode, TextRange};

impl BinaryOperator {
    fn from_token(text: &str) -> Option<Self> {
        use super::{ArithmeticOperator as A, ComparisonOperator as C, LogicalOperator as L};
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
impl Resolver<'_> {
    /// Fail unless `expression` has `schema`, or is an optional `schema`
    /// that its use demands at run time.
    pub(super) fn require(&self, expression: &Expression, schema: &Schema) -> Result<(), Error> {
        if expression.schema.required() == schema {
            Ok(())
        } else {
            Err(self.error(
                ErrorCode::Type,
                expression.span,
                "expression has the wrong type",
            ))
        }
    }
    pub(super) fn expression(&mut self, node: &SyntaxNode) -> Result<Expression, Error> {
        let children: Vec<_> = node.children().collect();
        let tokens = tokens(node);
        let (kind, schema) = match node.kind() {
            K::Literal => {
                let token = &tokens[0];
                match token.kind() {
                    K::String => (
                        ExpressionKind::String(DecodedString::new(token.text()).text),
                        Schema::String,
                    ),
                    K::Integer => (
                        ExpressionKind::Int(self.integer(token.text(), span(node))?),
                        Schema::Int,
                    ),
                    _ => return Err(self.unsupported(span(node), "this literal")),
                }
            }
            K::Name => return self.name(tokens[0].text(), span(node)),
            K::Field => {
                if let Some(constant) = self.host_constant(node)? {
                    return Ok(constant);
                }
                let base = self.expression(&children[0])?;
                let name = tokens.last().expect("field name");
                let (slot, schema) = field_schema(&base.schema, name.text()).ok_or_else(|| {
                    self.error(ErrorCode::Name, name.text_range(), "unknown record field")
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
                let element = match base.schema.required() {
                    Schema::Array(element) => element,
                    Schema::Matrix(_) => {
                        return Err(self.unsupported(span(node), "indexing a matrix"));
                    }
                    _ => {
                        return Err(self.error(
                            ErrorCode::Type,
                            span(node),
                            "index needs an array",
                        ));
                    }
                };
                let schema = *element.clone();
                (
                    ExpressionKind::Index {
                        subscript: TextRange::new(
                            tokens[0].text_range().start(),
                            tokens.last().expect("closing bracket").text_range().end(),
                        ),
                        base: Box::new(base),
                        index: Box::new(index),
                    },
                    schema,
                )
            }
            K::Parenthesized => return self.expression(&children[0]),
            K::Unary => {
                let operator_span = tokens[0].text_range();
                if tokens[0].text() == "-"
                    && let Some(literal) = negative_literal(&children[0])
                {
                    let value = self.integer(&format!("-{literal}"), span(node))?;
                    (ExpressionKind::Int(value), Schema::Int)
                } else {
                    let (operator, schema) = match tokens[0].text() {
                        "!" => (UnaryOperator::Not, Schema::Bool),
                        _ => (UnaryOperator::Negate, Schema::Int),
                    };
                    let operand = self.expression(&children[0])?;
                    self.require(&operand, &schema)?;
                    (
                        ExpressionKind::Unary {
                            operator_span,
                            operator,
                            operand: Box::new(operand),
                        },
                        schema,
                    )
                }
            }
            K::Binary => {
                let left = self.expression(&children[0])?;
                let right = self.expression(&children[1])?;
                let operator_token = tokens
                    .iter()
                    .find(|t| t.kind() == K::Punct)
                    .expect("binary operator");
                let operator =
                    BinaryOperator::from_token(operator_token.text()).ok_or_else(|| {
                        self.unsupported(operator_token.text_range(), "this operator")
                    })?;
                let operand = operator.operand_schema();
                if *left.schema.required() != operand || *right.schema.required() != operand {
                    return Err(self.error(
                        ErrorCode::Type,
                        operator_token.text_range(),
                        "operands have the wrong type",
                    ));
                }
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
            K::Call => return self.call(node, &children),
            K::Comprehension => return self.comprehension(node),
            _ => return Err(self.unsupported(span(node), "this expression")),
        };
        Ok(Expression {
            kind,
            schema,
            span: span(node),
        })
    }
    /// An int literal, failing at `span` when it is unrepresentable.
    fn integer(&self, text: &str, span: TextRange) -> Result<i64, Error> {
        text.parse().map_err(|_| {
            self.error(
                ErrorCode::Syntax(DiagnosticCode::Number),
                span,
                "integer is outside the signed 64-bit range",
            )
        })
    }
    fn name(&self, name: &str, name_span: TextRange) -> Result<Expression, Error> {
        let (kind, schema) = match name {
            "true" | "false" => (ExpressionKind::Bool(name == "true"), Schema::Bool),
            _ => match self.scopes.lookup(name) {
                Some((level, Entry::Value { slot, schema })) => (
                    ExpressionKind::Binding { level, slot: *slot },
                    schema.clone(),
                ),
                Some((_, Entry::Type(_))) => {
                    return Err(self.error(ErrorCode::Type, name_span, "a reader is not a value"));
                }
                None => return Err(self.error(ErrorCode::Name, name_span, "unknown name")),
            },
        };
        Ok(Expression {
            kind,
            schema,
            span: name_span,
        })
    }
    /// `iris.min_int` or `iris.max_int`, when `iris` is not a lexical name.
    fn host_constant(&self, node: &SyntaxNode) -> Result<Option<Expression>, Error> {
        let Some(base) = node.first_child().filter(|base| base.kind() == K::Name) else {
            return Ok(None);
        };
        if base.to_string().trim() != "iris" || self.scopes.lookup("iris").is_some() {
            return Ok(None);
        }
        let member = tokens(node).last().expect("member name").clone();
        let value = match member.text() {
            "min_int" => i64::MIN,
            "max_int" => i64::MAX,
            _ => {
                return Err(self.error(
                    ErrorCode::Syntax(DiagnosticCode::Constant),
                    member.text_range(),
                    "unknown iris constant (known: iris.min_int, iris.max_int)",
                ));
            }
        };
        Ok(Some(Expression {
            kind: ExpressionKind::Int(value),
            schema: Schema::Int,
            span: span(node),
        }))
    }
    fn call(&mut self, node: &SyntaxNode, arguments: &[SyntaxNode]) -> Result<Expression, Error> {
        let name = tokens(node)[0].clone();
        let name_span = name.text_range();
        let [argument] = arguments else {
            return Err(self.unsupported(span(node), "a call with several arguments"));
        };
        let argument = Box::new(self.expression(argument)?);
        if name.text() == "present" {
            return Ok(Expression {
                kind: ExpressionKind::Present {
                    name_span,
                    argument,
                },
                schema: Schema::Bool,
                span: span(node),
            });
        }
        let element = match argument.schema.required() {
            Schema::Array(element) => element,
            Schema::Matrix(_) if name.text() == "flatten" => {
                return Err(self.deferred(name_span, "flattening matrices", "v1-027"));
            }
            Schema::Matrix(_) => {
                return Err(self.unsupported(name_span, "a function of a matrix"));
            }
            _ => return Err(self.error(ErrorCode::Type, name_span, "expected an array")),
        };
        let ints = *element.required() == Schema::Int;
        let (function, schema) = match name.text() {
            "flatten" => {
                let (layer, schema) = match &**element {
                    Schema::Optional(inner) => (Layer::Optional, Schema::Array(inner.clone())),
                    Schema::Array(inner) => (Layer::Array, Schema::Array(inner.clone())),
                    Schema::Matrix(_) => {
                        return Err(self.deferred(name_span, "flattening matrices", "v1-027"));
                    }
                    _ => {
                        return Err(self.error(
                            ErrorCode::Type,
                            name_span,
                            "flatten needs an array of optional values or of arrays",
                        ));
                    }
                };
                return Ok(Expression {
                    kind: ExpressionKind::Flatten {
                        name_span,
                        argument,
                        layer,
                    },
                    schema,
                    span: span(node),
                });
            }
            "size" => (Function::Size, Schema::Int),
            "distinct" if ints => (Function::Distinct, Schema::Bool),
            "sum" if ints => (Function::Sum, Schema::Int),
            "min" if ints => (Function::Min, Schema::Int),
            "max" if ints => (Function::Max, Schema::Int),
            "distinct" | "sum" | "min" | "max" => {
                return Err(self.error(
                    ErrorCode::Type,
                    name_span,
                    "this function needs an array of ints",
                ));
            }
            _ => return Err(self.unsupported(name_span, "this function")),
        };
        Ok(Expression {
            kind: ExpressionKind::Call {
                function,
                name_span,
                argument,
            },
            schema,
            span: span(node),
        })
    }
    /// `all(x in xs [where filter]: body)` or the same with `any`, binding
    /// `x` to each element in a scope of its own.
    fn comprehension(&mut self, node: &SyntaxNode) -> Result<Expression, Error> {
        let words = tokens(node);
        let name_span = words[0].text_range();
        let quantifier = match words[0].text() {
            "all" => Quantifier::All,
            "any" => Quantifier::Any,
            _ => return Err(self.deferred(name_span, "this comprehension", "v1-025")),
        };
        // The name, the opening parenthesis, then the binder.
        let binder = words[2].clone();
        self.bindable(&binder)?;
        let mut children = node.children();
        let source = self.expression(&children.next().expect("comprehension source"))?;
        let element = match source.schema.required() {
            Schema::Array(element) => (**element).clone(),
            Schema::Matrix(_) => {
                return Err(self.deferred(name_span, "a binder over matrix rows", "v1-027"));
            }
            _ => return Err(self.error(ErrorCode::Type, name_span, "expected an array")),
        };
        self.scopes.push();
        let level = self.scopes.level();
        self.scopes.bind_value(binder.text(), element);
        let parts = (|| -> Result<_, Error> {
            let mut filter = None;
            let mut body = None;
            for child in children {
                if child.kind() == K::Filter {
                    let condition = child.first_child().expect("filter condition");
                    let condition = self.expression(&condition)?;
                    self.require(&condition, &Schema::Bool)?;
                    filter = Some(Box::new(condition));
                } else {
                    let condition = self.expression(&child)?;
                    self.require(&condition, &Schema::Bool)?;
                    body = Some(Box::new(condition));
                }
            }
            Ok((filter, body.expect("comprehension body")))
        })();
        self.scopes.pop();
        let (filter, body) = parts?;
        Ok(Expression {
            kind: ExpressionKind::Comprehension {
                quantifier,
                name_span,
                level,
                source: Box::new(source),
                filter,
                body,
            },
            schema: Schema::Bool,
            span: span(node),
        })
    }
}
/// The digits of an int literal directly under a minus sign.
fn negative_literal(operand: &SyntaxNode) -> Option<String> {
    if operand.kind() != K::Literal {
        return None;
    }
    let token = tokens(operand).into_iter().next()?;
    (token.kind() == K::Integer).then(|| token.text().to_owned())
}
/// The slot and schema of field `name` of a record, projected through
/// arrays. A field of an optional record is optional.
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
        Schema::Optional(inner) => {
            let (slot, schema) = field_schema(inner, name)?;
            Some((slot, schema.optional()))
        }
        _ => None,
    }
}
