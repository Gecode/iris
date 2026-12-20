//! Expressions: literals, names, paths, operators and array functions.
use super::{
    ArithmeticOperator, BinaryOperator, ComparisonOperator, Expression, ExpressionKind, Function,
    Layer, LogicalOperator, Member, Quantifier, Resolver, Rounding, Schema, UnaryOperator,
    VariantArm, scope::Entry, span, tokens,
};
use crate::{BigInt, Error, ErrorCode, LibraryValue, names::DefinitionKind};
use gecode_iris_syntax::{
    DecodedString, DiagnosticCode, SyntaxKind as K, SyntaxNode, SyntaxToken, TextRange,
};
use std::sync::Arc;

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
    /// The schema of the result on operands of `operand`, or `None` when
    /// the operator does not take that type.
    fn result_schema(self, operand: &Schema) -> Option<Schema> {
        let takes = match self {
            Self::Logical(_) => *operand == Schema::Bool,
            Self::Comparison(ComparisonOperator::Equal | ComparisonOperator::NotEqual) => matches!(
                operand,
                Schema::Int | Schema::BigInt | Schema::Float | Schema::Bool | Schema::String
            ),
            Self::Comparison(_) => matches!(
                operand,
                Schema::Int | Schema::BigInt | Schema::Float | Schema::String
            ),
            Self::Arithmetic(ArithmeticOperator::Remainder) => *operand == Schema::Int,
            Self::Arithmetic(ArithmeticOperator::Add | ArithmeticOperator::Subtract) => {
                matches!(operand, Schema::Int | Schema::BigInt | Schema::Float)
            }
            Self::Arithmetic(_) => matches!(operand, Schema::Int | Schema::Float),
        };
        takes.then(|| match self {
            Self::Logical(_) | Self::Comparison(_) => Schema::Bool,
            Self::Arithmetic(_) => operand.clone(),
        })
    }
}
impl Resolver<'_> {
    /// Fail unless `expression` has `schema`, or is an optional `schema`
    /// that its use demands at run time.
    pub(super) fn require(&self, expression: &Expression, schema: &Schema) -> Result<(), Error> {
        if expression.schema.operand() == schema {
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
                    K::BigInteger => (
                        ExpressionKind::BigInt(big_integer(token.text())),
                        Schema::BigInt,
                    ),
                    // The lexer accepts only finite float literals.
                    K::Float => (
                        ExpressionKind::Float(token.text().parse().expect("a float literal")),
                        Schema::Float,
                    ),
                    _ => {
                        return Err(self.error(
                            ErrorCode::Syntax(DiagnosticCode::Syntax),
                            span(node),
                            "expected a literal",
                        ));
                    }
                }
            }
            K::Name => {
                let name = self.name(tokens[0].text(), span(node))?;
                self.refer_value(tokens[0].text_range(), &name);
                return Ok(name);
            }
            K::Field => {
                if let Some(constant) = self.qualified_constant(node)? {
                    self.refer_constant(&children[0], tokens.last().expect("member name"));
                    return Ok(constant);
                }
                let base = self.expression(&children[0])?;
                let name = tokens.last().expect("field name");
                let known = self.known_tag(&base);
                let (selector, schema) = self.select(&base.schema, name, known.as_deref())?;
                let base = Box::new(base);
                let kind = match selector {
                    Selector::Field(slot) => ExpressionKind::Field { base, slot },
                    Selector::Member(member) => ExpressionKind::Member {
                        base,
                        member: Arc::new(member),
                    },
                };
                self.refer_field(name, &kind);
                (kind, schema)
            }
            K::TagTest => {
                let operand = self.expression(&children[0])?;
                let tag = tokens.last().expect("tag name");
                let Schema::Variant(arms) = operand.schema.required() else {
                    return Err(self.error(
                        ErrorCode::Type,
                        operand.span,
                        "a tag test needs a variant",
                    ));
                };
                let arm = arms
                    .iter()
                    .position(|arm| arm.tag == tag.text())
                    .ok_or_else(|| {
                        self.error(ErrorCode::Name, tag.text_range(), "unknown variant tag")
                    })?;
                self.refer_tag(tag, &operand, arm);
                (
                    ExpressionKind::TagTest {
                        operand: Box::new(operand),
                        arm,
                    },
                    Schema::Bool,
                )
            }
            K::IndexExpression => {
                let base = self.expression(&children[0])?;
                let index = self.expression(&children[1])?;
                // Both kinds of misuse select the complete bracketed subscript.
                let subscript = TextRange::new(
                    tokens[0].text_range().start(),
                    tokens.last().expect("closing bracket").text_range().end(),
                );
                if index.schema.operand() != &Schema::Int {
                    return Err(self.error(ErrorCode::Type, subscript, "an index is an int"));
                }
                let schema = match base.schema.required() {
                    Schema::Array(element) => (**element).clone(),
                    // A row of a matrix is an array of its cells.
                    Schema::Matrix(cell) => Schema::Array(cell.clone()),
                    _ => {
                        return Err(self.error(ErrorCode::Type, subscript, "index needs an array"));
                    }
                };
                (
                    ExpressionKind::Index {
                        subscript,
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
                    let operand = self.expression(&children[0])?;
                    let (operator, schema) = match tokens[0].text() {
                        "!" => (UnaryOperator::Not, Schema::Bool),
                        _ => match operand.schema.operand() {
                            schema @ (Schema::Float | Schema::BigInt) => {
                                (UnaryOperator::Negate, schema.clone())
                            }
                            _ => (UnaryOperator::Negate, Schema::Int),
                        },
                    };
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
                let operator_token = tokens
                    .iter()
                    .find(|t| t.kind() == K::Punct)
                    .expect("binary operator");
                let operator =
                    BinaryOperator::from_token(operator_token.text()).ok_or_else(|| {
                        self.error(
                            ErrorCode::Syntax(DiagnosticCode::Syntax),
                            operator_token.text_range(),
                            "unknown operator",
                        )
                    })?;
                let left = self.expression(&children[0])?;
                // `b` in `a && b` runs only where `a` holds, and in `a || b`
                // only where it fails.
                let kept = self.scopes.assumptions();
                if let BinaryOperator::Logical(logical) = operator {
                    let facts = self.established(&left, logical == LogicalOperator::And);
                    self.scopes.assume(facts);
                }
                let right = self.expression(&children[1]);
                self.scopes.forget(kept);
                let right = right?;
                let operand = left.schema.operand();
                let result = (operand == right.schema.operand())
                    .then(|| operator.result_schema(operand))
                    .flatten()
                    .ok_or_else(|| {
                        self.error(
                            ErrorCode::Type,
                            operator_token.text_range(),
                            "operands have the wrong type",
                        )
                    })?;
                (
                    ExpressionKind::Binary {
                        operator_span: operator_token.text_range(),
                        operator,
                        left: Box::new(left),
                        right: Box::new(right),
                    },
                    result,
                )
            }
            K::Call => return self.call(node, &children),
            K::Comprehension => return self.comprehension(node),
            K::Power => {
                let operator = tokens
                    .iter()
                    .find(|token| token.text() == "^")
                    .map_or_else(|| span(node), SyntaxToken::text_range);
                return Err(self.error(
                    ErrorCode::Syntax(DiagnosticCode::Syntax),
                    operator,
                    "'^' is not an Iris 1.0 operator",
                ));
            }
            _ => {
                return Err(self.error(
                    ErrorCode::Syntax(DiagnosticCode::Syntax),
                    span(node),
                    "expected an expression",
                ));
            }
        };
        Ok(Expression {
            kind,
            schema,
            span: span(node),
        })
    }
    /// The field `name` of values of `schema`, projected through arrays, or
    /// the member of a variant. A variant with the `known` tag has that arm
    /// alone.
    fn select(
        &self,
        schema: &Schema,
        name: &SyntaxToken,
        known: Option<&str>,
    ) -> Result<(Selector, Schema), Error> {
        let unknown = || self.error(ErrorCode::Name, name.text_range(), "unknown record field");
        match schema {
            Schema::Record(fields) => fields
                .iter()
                .position(|field| field.name == name.text())
                .map(|slot| (Selector::Field(slot), fields[slot].schema.clone()))
                .ok_or_else(unknown),
            Schema::Array(element) => {
                let (selector, schema) = self.select(element, name, None)?;
                Ok((selector, Schema::Array(Box::new(schema))))
            }
            Schema::Optional(inner) => {
                let (selector, schema) = self.select(inner, name, known)?;
                Ok((selector, schema.optional()))
            }
            Schema::Variant(arms) => self.member(arms, name, known),
            _ => Err(self.error(
                ErrorCode::Type,
                name.text_range(),
                "only a record has fields",
            )),
        }
    }
    /// The member `name` of a variant with `arms`, or of the arm with the
    /// `known` tag. It is required when every arm has it required, and
    /// optional otherwise. Its arms must agree on its underlying schema.
    fn member(
        &self,
        arms: &[VariantArm],
        name: &SyntaxToken,
        known: Option<&str>,
    ) -> Result<(Selector, Schema), Error> {
        let mut slots = vec![None; arms.len()];
        let mut underlying: Option<&Schema> = None;
        let mut required = true;
        for (index, arm) in arms.iter().enumerate() {
            if known.is_some_and(|tag| tag != arm.tag) {
                continue;
            }
            let Some(slot) = arm.fields.iter().position(|f| f.name == name.text()) else {
                required = false;
                continue;
            };
            let schema = &arm.fields[slot].schema;
            if underlying.is_some_and(|underlying| underlying != schema.required()) {
                return Err(self.error(
                    ErrorCode::Type,
                    name.text_range(),
                    "the arms give this field different types; test the tag first",
                ));
            }
            underlying = Some(schema.required());
            required &= !matches!(schema, Schema::Optional(_));
            slots[index] = Some(slot);
        }
        let schema = underlying
            .ok_or_else(|| self.error(ErrorCode::Name, name.text_range(), "no arm has this field"))?
            .clone();
        let member = Member {
            name: name.text().into(),
            slots,
        };
        let schema = if required { schema } else { schema.optional() };
        Ok((Selector::Member(member), schema))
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
                None if name == "iris"
                    || self
                        .libraries
                        .iter()
                        .any(|library| library.namespace() == name) =>
                {
                    return Err(self.error(
                        ErrorCode::Type,
                        name_span,
                        "a library namespace is not a value; name one of its constants",
                    ));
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
    /// A qualified name `NAMESPACE.member` whose namespace is not a lexical
    /// name: a constant of the intrinsic `iris` namespace or of a library.
    /// A lexical name shadows a namespace, so its field access never falls
    /// back to a library.
    fn qualified_constant(&self, node: &SyntaxNode) -> Result<Option<Expression>, Error> {
        let Some(base) = node.first_child().filter(|base| base.kind() == K::Name) else {
            return Ok(None);
        };
        let namespace = tokens(&base)[0].clone();
        if self.scopes.lookup(namespace.text()).is_some() {
            return Ok(None);
        }
        let member = tokens(node).last().expect("member name").clone();
        let value = if namespace.text() == "iris" {
            intrinsic(member.text())
        } else {
            let library = self
                .libraries
                .iter()
                .find(|library| library.namespace() == namespace.text())
                .ok_or_else(|| {
                    self.error(
                        ErrorCode::Library,
                        namespace.text_range(),
                        "no binding or library has this name",
                    )
                })?;
            library.get(member.text()).cloned()
        };
        let value = value.ok_or_else(|| {
            self.error(
                ErrorCode::Library,
                member.text_range(),
                "the library has no constant of this name",
            )
        })?;
        let (kind, schema) = match value {
            LibraryValue::Int(value) => (ExpressionKind::Int(value), Schema::Int),
            LibraryValue::BigInt(value) => (ExpressionKind::BigInt(value), Schema::BigInt),
            LibraryValue::Float(value) => (ExpressionKind::Float(value), Schema::Float),
            LibraryValue::String(text) => (ExpressionKind::String(text), Schema::String),
            LibraryValue::Bool(value) => (ExpressionKind::Bool(value), Schema::Bool),
        };
        Ok(Some(Expression {
            kind,
            schema,
            span: span(node),
        }))
    }
    fn call(&mut self, node: &SyntaxNode, arguments: &[SyntaxNode]) -> Result<Expression, Error> {
        let name = tokens(node)[0].clone();
        let name_span = name.text_range();
        if matches!(name.text(), "all" | "any") {
            return Err(self.error(
                ErrorCode::Type,
                name_span,
                &format!("'{0}' needs the form {0}(x in a: e)", name.text()),
            ));
        }
        if !ARRAY_FUNCTIONS.contains(&name.text()) {
            return Err(unknown_function(self, &name));
        }
        let [argument] = arguments else {
            return Err(self.error(
                ErrorCode::Type,
                name_span,
                &format!("'{}' takes one argument", name.text()),
            ));
        };
        let argument = Box::new(self.expression(argument)?);
        let rounding = match name.text() {
            "floor" => Some(Rounding::Floor),
            "ceil" => Some(Rounding::Ceil),
            "round" => Some(Rounding::Nearest),
            _ => None,
        };
        if let Some(rounding) = rounding {
            self.require(&argument, &Schema::Float)?;
            return Ok(Expression {
                kind: ExpressionKind::Round {
                    rounding,
                    name_span,
                    argument,
                },
                schema: Schema::Int,
                span: span(node),
            });
        }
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
            // A matrix is its rows: `size` counts them and `flatten`
            // concatenates them in row order.
            Schema::Matrix(cell) if name.text() == "flatten" => {
                let rows = Schema::Array(cell.clone());
                return self.flatten(node, name_span, argument, &rows);
            }
            Schema::Matrix(_) | Schema::String if name.text() == "size" => {
                return Ok(Expression {
                    kind: ExpressionKind::Call {
                        function: Function::Size,
                        name_span,
                        argument,
                    },
                    schema: Schema::Int,
                    span: span(node),
                });
            }
            _ => return Err(self.error(ErrorCode::Type, name_span, "expected an array")),
        };
        let element_type = element.operand();
        let scalar = matches!(
            element_type,
            Schema::Int | Schema::BigInt | Schema::Float | Schema::String | Schema::Bool
        );
        let ordered = scalar && *element_type != Schema::Bool;
        let summable = ordered && *element_type != Schema::String;
        let (function, schema) = match name.text() {
            "flatten" => {
                let element = (**element).clone();
                return self.flatten(node, name_span, argument, &element);
            }
            "size" => (Function::Size, Schema::Int),
            "distinct" if scalar => (Function::Distinct, Schema::Bool),
            "sum" if summable => (Function::Sum, element_type.clone()),
            "min" if ordered => (Function::Min, element_type.clone()),
            "max" if ordered => (Function::Max, element_type.clone()),
            "distinct" => {
                return Err(self.error(
                    ErrorCode::Type,
                    name_span,
                    "distinct needs an array of scalars",
                ));
            }
            "sum" => {
                return Err(self.error(
                    ErrorCode::Type,
                    name_span,
                    "sum needs an array of numbers",
                ));
            }
            _ => {
                return Err(self.error(
                    ErrorCode::Type,
                    name_span,
                    "this function needs an array of numbers or strings",
                ));
            }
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
    /// `flatten(xs)`, which drops one layer of the elements `element` of
    /// `xs`: absent optional values or the inner arrays.
    fn flatten(
        &self,
        node: &SyntaxNode,
        name_span: TextRange,
        argument: Box<Expression>,
        element: &Schema,
    ) -> Result<Expression, Error> {
        let (layer, schema) = match element {
            Schema::Optional(inner) => (Layer::Optional, Schema::Array(inner.clone())),
            Schema::Array(inner) => (Layer::Array, Schema::Array(inner.clone())),
            _ => {
                return Err(self.error(
                    ErrorCode::Type,
                    name_span,
                    "flatten needs a matrix, or an array of optional values or of arrays",
                ));
            }
        };
        Ok(Expression {
            kind: ExpressionKind::Flatten {
                name_span,
                argument,
                layer,
            },
            schema,
            span: span(node),
        })
    }
    /// `all(x in xs [where filter]: body)`, the same with `any`, or a sum
    /// over the same, binding `x` to each element in a scope of its own.
    /// The body sees the tag and literal facts of the filter.
    fn comprehension(&mut self, node: &SyntaxNode) -> Result<Expression, Error> {
        let words = tokens(node);
        let name_span = words[0].text_range();
        let quantifier = match words[0].text() {
            "all" => Some(Quantifier::All),
            "any" => Some(Quantifier::Any),
            "sum" => None,
            name if ARRAY_FUNCTIONS.contains(&name) => {
                return Err(self.error(
                    ErrorCode::Type,
                    name_span,
                    &format!("'{name}' takes a value, not a binder"),
                ));
            }
            _ => return Err(unknown_function(self, &words[0])),
        };
        // The name, the opening parenthesis, then the binder.
        let binder = words[2].clone();
        self.bindable(&binder)?;
        let mut children = node.children();
        let source = self.expression(&children.next().expect("comprehension source"))?;
        let element = match source.schema.required() {
            Schema::Array(element) => (**element).clone(),
            // The binder ranges over the rows, each an array of cells.
            Schema::Matrix(cell) => Schema::Array(cell.clone()),
            _ => return Err(self.error(ErrorCode::Type, name_span, "expected an array")),
        };
        self.scopes.push();
        let level = self.scopes.level();
        let sources = self.expression_sources(&source);
        let visible = TextRange::new(source.span.end(), node.text_range().end());
        let id = self.define_name(
            &binder,
            DefinitionKind::Binder,
            &element,
            sources,
            Some(visible),
        );
        let slot = self.scopes.bind_value(binder.text(), element);
        self.bind_name(slot, id);
        let parts = (|| -> Result<_, Error> {
            let mut filter = None;
            let mut body = None;
            for child in children {
                if child.kind() == K::Filter {
                    let condition = child.first_child().expect("filter condition");
                    let condition = self.expression(&condition)?;
                    self.require(&condition, &Schema::Bool)?;
                    let facts = self.established(&condition, true);
                    self.scopes.assume(facts);
                    filter = Some(Box::new(condition));
                } else {
                    let value = self.expression(&child)?;
                    // The function name requires the schema of its body.
                    match quantifier {
                        Some(_) if value.schema.operand() == &Schema::Bool => {}
                        Some(_) => {
                            return Err(self.error(
                                ErrorCode::Type,
                                name_span,
                                "a quantifier needs a boolean body",
                            ));
                        }
                        None if matches!(
                            value.schema.operand(),
                            Schema::Int | Schema::BigInt | Schema::Float
                        ) => {}
                        None => {
                            return Err(self.error(
                                ErrorCode::Type,
                                name_span,
                                "a sum needs a number",
                            ));
                        }
                    }
                    body = Some(Box::new(value));
                }
            }
            Ok((filter, body.expect("comprehension body")))
        })();
        self.scopes.pop();
        let (filter, body) = parts?;
        let source = Box::new(source);
        let (kind, schema) = match quantifier {
            Some(quantifier) => (
                ExpressionKind::Comprehension {
                    quantifier,
                    name_span,
                    level,
                    source,
                    filter,
                    body,
                },
                Schema::Bool,
            ),
            None => {
                let schema = body.schema.operand().clone();
                (
                    ExpressionKind::Summation {
                        name_span,
                        level,
                        source,
                        filter,
                        body,
                    },
                    schema,
                )
            }
        };
        Ok(Expression {
            kind,
            schema,
            span: span(node),
        })
    }
}
/// The constants of the intrinsic `iris` namespace: the signed 64-bit
/// limits and the most negative and most positive finite floats.
pub(crate) const INTRINSICS: [(&str, LibraryValue); 4] = [
    ("min_int", LibraryValue::Int(i64::MIN)),
    ("max_int", LibraryValue::Int(i64::MAX)),
    ("min_float", LibraryValue::Float(f64::MIN)),
    ("max_float", LibraryValue::Float(f64::MAX)),
];
/// The constant `member` of the intrinsic `iris` namespace.
fn intrinsic(member: &str) -> Option<LibraryValue> {
    INTRINSICS
        .iter()
        .find(|(name, _)| *name == member)
        .map(|(_, value)| value.clone())
}
/// The digits of an int literal directly under a minus sign.
fn negative_literal(operand: &SyntaxNode) -> Option<String> {
    if operand.kind() != K::Literal {
        return None;
    }
    let token = tokens(operand).into_iter().next()?;
    (token.kind() == K::Integer).then(|| token.text().to_owned())
}
/// How a field expression selects its value.
enum Selector {
    /// A slot of a record.
    Field(usize),
    /// A member of the arms of a variant.
    Member(Member),
}
/// The value of a bigint literal token such as `12n`.
pub(super) fn big_integer(text: &str) -> BigInt {
    text.strip_suffix('n')
        .expect("a bigint literal ends in n")
        .parse()
        .expect("the lexer accepts only digits before n")
}
/// The functions that take one value. `all`, `any` and `sum` also bind an
/// element in a comprehension.
const ARRAY_FUNCTIONS: [&str; 10] = [
    "ceil", "distinct", "flatten", "floor", "max", "min", "present", "round", "size", "sum",
];
/// The failure of a call to a function that Iris 1.0 does not have.
fn unknown_function(resolver: &Resolver<'_>, name: &SyntaxToken) -> Error {
    resolver.error(
        ErrorCode::Name,
        name.text_range(),
        &format!("unknown function '{}'", name.text()),
    )
}
