use super::{C, Check, K, PResult, Parser};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ExpressionForm {
    Name,
    /// A string literal alone.
    String,
    /// A comparison, a tag test or a logical operation at the top, which a
    /// range bound cannot be.
    Condition,
    Other,
}

/// A parsed expression: its form, and its height, which is one for a leaf and
/// one more for each level around it.
pub(super) struct Expression {
    pub(super) form: ExpressionForm,
    height: usize,
}

impl Expression {
    /// What `form` is, around an expression of `height`.
    fn around(height: usize, form: ExpressionForm) -> Self {
        let height = height + 1;
        Self { form, height }
    }
    fn leaf(form: ExpressionForm) -> Self {
        Self::around(0, form)
    }
}

/// The precedence of the comparisons, the tag test `v is tag` included.
/// A comparison does not chain: its operands are sums.
const COMPARISON: u8 = 3;
/// The precedence of a sum, the operand of a comparison.
const SUM: u8 = 5;

impl Parser<'_> {
    pub(super) fn expression(&mut self) -> PResult<Expression> {
        self.binary(1)
    }
    /// An expression without comparisons or logical operators.
    pub(super) fn sum(&mut self) -> PResult<Expression> {
        self.binary(SUM)
    }

    fn binary(&mut self, minimum: u8) -> PResult<Expression> {
        self.trivia();
        let checkpoint = self.builder.checkpoint();
        let mut left = self.unary()?;
        let mut compared = false;
        // An operator cannot bind tighter than the one before it, whose right
        // operand has taken every such operator, unless that is a tag.
        let mut maximum = u8::MAX;
        loop {
            // After a comparison `is` is no operator, and can be the name of
            // the section arm that a condition of presence stands before.
            let tag_test = !compared && (minimum..=maximum).contains(&COMPARISON) && self.at("is");
            let level = if tag_test {
                COMPARISON
            } else {
                match self.binary_precedence() {
                    Some(level) if (minimum..=maximum).contains(&level) => level,
                    _ => break,
                }
            };
            if level == COMPARISON {
                if compared {
                    return self.fail(C::Syntax, "comparisons do not chain");
                }
                compared = true;
            }
            maximum = level;
            // The operator is a level around all that came before it.
            self.bound_nesting(left.height + 1)?;
            let form = if level <= COMPARISON {
                ExpressionForm::Condition
            } else {
                ExpressionForm::Other
            };
            if tag_test {
                self.builder.start_node_at(checkpoint, K::TagTest.into());
                self.bump();
                self.pass_break();
                let tag = self.require_kind(K::Ident);
                self.finish();
                tag?;
                left = Expression::around(left.height, form);
                continue;
            }
            self.builder.start_node_at(checkpoint, K::Binary.into());
            self.bump();
            self.pass_break();
            let tighter = if level == COMPARISON { SUM } else { level + 1 };
            let right = self.nested(|parser| parser.binary(tighter));
            self.finish();
            left = Expression::around(left.height.max(right?.height), form);
        }
        Ok(left)
    }
    fn binary_precedence(&self) -> Option<u8> {
        if self.kind() != Some(K::Punct) {
            return None;
        }
        match self.text() {
            "||" => Some(1),
            "&&" => Some(2),
            "==" | "!=" | "<" | ">" | "<=" | ">=" => Some(COMPARISON),
            "+" | "-" => Some(SUM),
            "*" | "/" | "%" => Some(SUM + 1),
            _ => None,
        }
    }
    fn unary(&mut self) -> PResult<Expression> {
        if !self.at("-") && !self.at("!") {
            return self.postfix();
        }
        self.trivia();
        self.start(K::Unary);
        self.bump();
        let operand = self.nested(Self::unary);
        self.finish();
        operand.map(|operand| Expression::around(operand.height, ExpressionForm::Other))
    }
    /// Whether the next token is `true` or `false`. Where an expression can
    /// start these are literals; where only a name can, as in a path, they
    /// are names, which preparation rejects.
    fn at_boolean(&self) -> bool {
        self.at("true") || self.at("false")
    }
    /// An atom: a literal, call or parenthesized expression, or a path,
    /// which is a name with any field and index suffixes.
    pub(super) fn postfix(&mut self) -> PResult<Expression> {
        self.bound_nesting(1)?;
        self.suffixed(Self::primary)
    }
    /// What `head` reads, with field and index suffixes when it is a name.
    fn suffixed(
        &mut self,
        head: impl FnOnce(&mut Self) -> PResult<Expression>,
    ) -> PResult<Expression> {
        self.trivia();
        let checkpoint = self.builder.checkpoint();
        let mut path = head(self)?;
        if path.form != ExpressionForm::Name {
            return Ok(path);
        }
        while self.at("[") || self.at(".") {
            // The suffix is a level around all that came before it.
            self.bound_nesting(path.height + 1)?;
            let field = self.at(".");
            self.builder.start_node_at(
                checkpoint,
                if field { K::Field } else { K::IndexExpression }.into(),
            );
            let subscript = if field {
                self.bump();
                self.require_kind(K::Ident).map(|()| 0)
            } else {
                self.bracketed(|parser| {
                    let height = parser.part()?;
                    parser.require("]")?;
                    Ok(height)
                })
            };
            self.finish();
            path = Expression::around(path.height.max(subscript?), ExpressionForm::Other);
        }
        Ok(path)
    }
    /// An argument or another part of a call, or a subscript, which is a
    /// level around it. Return its height.
    fn part(&mut self) -> PResult<usize> {
        self.nested(Self::expression).map(|part| part.height)
    }
    /// A path: a name with field and index suffixes, but not a call.
    pub(super) fn path(&mut self) -> PResult {
        self.trivia();
        if self.kind() != Some(K::Ident) {
            return self.fail(C::Syntax, "expected a path");
        }
        if self.next_is("(") {
            self.start(K::Name);
            self.bump();
            self.finish();
            self.trivia();
            return self.fail(C::Syntax, "a path cannot call a function");
        }
        self.suffixed(Self::name_expression).map(|_| ())
    }
    fn primary(&mut self) -> PResult<Expression> {
        self.trivia();
        match self.kind() {
            Some(kind @ (K::Integer | K::BigInteger | K::Float | K::String)) => {
                self.start(K::Literal);
                self.bump();
                self.finish();
                Ok(Expression::leaf(if kind == K::String {
                    ExpressionForm::String
                } else {
                    ExpressionForm::Other
                }))
            }
            Some(K::Punct) if self.at("(") => {
                self.start(K::Parenthesized);
                // A parenthesized expression is no path, whatever it holds.
                let result = self.bracketed(|parser| {
                    let height = parser.part()?;
                    parser.require(")")?;
                    Ok(Expression::around(height, ExpressionForm::Other))
                });
                self.finish();
                result
            }
            // A boolean literal, which nothing can call, index or select from
            Some(K::Ident) if self.at_boolean() => {
                self.start(K::Name);
                self.bump();
                self.finish();
                Ok(Expression::leaf(ExpressionForm::Other))
            }
            Some(K::Ident) => self.name_expression(),
            _ => self.fail(C::Syntax, "expected an expression"),
        }
    }
    /// A name, or a call: the binder form `NAME(x in e: e)`, with an
    /// optional `where` filter, or arguments. Which functions there are, and
    /// which form each takes, is for preparation to check.
    fn name_expression(&mut self) -> PResult<Expression> {
        let token = self.token().expect("identifier token").clone();
        let checkpoint = self.builder.checkpoint();
        self.bump();
        if !self.at("(") {
            self.builder.start_node_at(checkpoint, K::Name.into());
            self.finish();
            return Ok(Expression::leaf(ExpressionForm::Name));
        }
        self.bracketed(|parser| {
            let comprehension =
                parser.kind() == Some(K::Ident) && !parser.at_boolean() && parser.next_is("in");
            parser.builder.start_node_at(
                checkpoint,
                if comprehension {
                    K::Comprehension
                } else {
                    K::Call
                }
                .into(),
            );
            let result = if comprehension {
                parser.comprehension(crate::TextSize::new(
                    parser.stream.raw_offset(token.range.start) as u32,
                ))
            } else {
                parser.arguments()
            };
            parser.finish();
            result.map(|height| Expression::around(height, ExpressionForm::Other))
        })
    }
    /// The binder form of a call. Return the height of its highest part.
    fn comprehension(&mut self, target: crate::TextSize) -> PResult<usize> {
        let binding = self.raw_position();
        self.name()?;
        self.checkpoint(Check::BindingName, binding);
        self.require("in")?;
        let mut height = self.part()?;
        if self.at("where") {
            self.trivia();
            self.start(K::Filter);
            self.bump();
            let filter = self.part();
            self.finish();
            height = height.max(filter?);
        }
        self.require(":")?;
        height = height.max(self.part()?);
        self.require(")")?;
        self.checkpoint(Check::ComprehensionComplete, target);
        Ok(height)
    }
    /// The arguments of a call. Return the height of the highest.
    fn arguments(&mut self) -> PResult<usize> {
        // The grammar requires an argument. The number and form of the
        // arguments of a built-in function are a type question for
        // preparation, in source order with the other declarations.
        if self.at(")") {
            return self.fail(C::Syntax, "expected an argument");
        }
        let mut height = 0;
        loop {
            height = height.max(self.part()?);
            if !self.eat(",") {
                break;
            }
        }
        self.require(")")?;
        Ok(height)
    }
}
