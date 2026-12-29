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

/// The precedence of the comparisons, the tag test `v is tag` included.
/// A comparison does not chain: its operands are sums.
const COMPARISON: u8 = 3;
/// The precedence of a sum, the operand of a comparison.
const SUM: u8 = 5;

impl Parser<'_> {
    pub(super) fn expression(&mut self) -> PResult<ExpressionForm> {
        self.binary(1)
    }
    /// An expression without comparisons or logical operators.
    pub(super) fn sum(&mut self) -> PResult<ExpressionForm> {
        self.binary(SUM)
    }

    fn binary(&mut self, minimum: u8) -> PResult<ExpressionForm> {
        self.trivia();
        let checkpoint = self.builder.checkpoint();
        let depth = self.expression_depth;
        let result = (|| {
            let mut form = self.unary()?;
            let mut compared = false;
            loop {
                let tag_test = minimum <= COMPARISON && self.at("is");
                let level = if tag_test {
                    COMPARISON
                } else {
                    match self.binary_precedence() {
                        Some(level) if level >= minimum => level,
                        _ => break,
                    }
                };
                if level == COMPARISON {
                    if compared {
                        return self.fail(C::Syntax, "comparisons do not chain");
                    }
                    compared = true;
                }
                self.enter_expression()?;
                form = if level <= COMPARISON {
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
                    continue;
                }
                self.builder.start_node_at(checkpoint, K::Binary.into());
                self.bump();
                self.pass_break();
                let rhs = self.binary(if level == COMPARISON { SUM } else { level + 1 });
                self.finish();
                rhs?;
            }
            Ok(form)
        })();
        // Operator entries accumulate through this invocation, including chains.
        self.expression_depth = depth;
        result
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
    fn enter_expression(&mut self) -> PResult {
        if self.expression_depth == super::MAX_EXPRESSION_DEPTH {
            self.stop("expressions are nested too deeply")
        } else {
            self.expression_depth += 1;
            Ok(())
        }
    }
    fn unary(&mut self) -> PResult<ExpressionForm> {
        self.enter_expression()?;
        let result = if self.at("-") || self.at("!") {
            self.trivia();
            self.start(K::Unary);
            self.bump();
            let result = self.unary().map(|_| ExpressionForm::Other);
            self.finish();
            result
        } else {
            self.postfix()
        };
        self.expression_depth -= 1;
        result
    }
    /// Whether the next token is `true` or `false`. Where an expression can
    /// start these are literals; where only a name can, as in a path, they
    /// are names, which preparation rejects.
    fn at_boolean(&self) -> bool {
        self.at("true") || self.at("false")
    }
    /// An atom: a literal, call or parenthesized expression, or a path,
    /// which is a name with any field and index suffixes.
    pub(super) fn postfix(&mut self) -> PResult<ExpressionForm> {
        self.suffixed(Self::primary)
    }
    /// What `head` reads, with field and index suffixes when it is a name.
    fn suffixed(
        &mut self,
        head: impl FnOnce(&mut Self) -> PResult<ExpressionForm>,
    ) -> PResult<ExpressionForm> {
        self.trivia();
        let checkpoint = self.builder.checkpoint();
        let depth = self.expression_depth;
        let result = (|| {
            let mut form = head(self)?;
            if form != ExpressionForm::Name {
                return Ok(form);
            }
            while self.at("[") || self.at(".") {
                let field = self.at(".");
                self.builder.start_node_at(
                    checkpoint,
                    if field { K::Field } else { K::IndexExpression }.into(),
                );
                let result = if field {
                    self.bump();
                    self.enter_expression()
                        .and_then(|()| self.require_kind(K::Ident))
                } else {
                    self.bracketed(|parser| {
                        parser.enter_expression()?;
                        parser.expression()?;
                        parser.require("]")
                    })
                };
                self.finish();
                result?;
                form = ExpressionForm::Other;
            }
            Ok(form)
        })();
        self.expression_depth = depth;
        result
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
    fn primary(&mut self) -> PResult<ExpressionForm> {
        self.trivia();
        match self.kind() {
            Some(kind @ (K::Integer | K::BigInteger | K::Float | K::String)) => {
                self.start(K::Literal);
                self.bump();
                self.finish();
                Ok(if kind == K::String {
                    ExpressionForm::String
                } else {
                    ExpressionForm::Other
                })
            }
            Some(K::Punct) if self.at("(") => {
                self.start(K::Parenthesized);
                // A parenthesized expression is no path, whatever it holds.
                let result = self.bracketed(|parser| {
                    parser.expression()?;
                    parser.require(")")?;
                    Ok(ExpressionForm::Other)
                });
                self.finish();
                result
            }
            // A boolean literal, which nothing can call, index or select from
            Some(K::Ident) if self.at_boolean() => {
                self.start(K::Name);
                self.bump();
                self.finish();
                Ok(ExpressionForm::Other)
            }
            Some(K::Ident) => self.name_expression(),
            _ => self.fail(C::Syntax, "expected an expression"),
        }
    }
    /// A name, or a call: the binder form `NAME(x in e: e)`, with an
    /// optional `where` filter, or arguments. Which functions there are, and
    /// which form each takes, is for preparation to check.
    fn name_expression(&mut self) -> PResult<ExpressionForm> {
        let token = self.token().expect("identifier token").clone();
        let checkpoint = self.builder.checkpoint();
        self.bump();
        if !self.at("(") {
            self.builder.start_node_at(checkpoint, K::Name.into());
            self.finish();
            return Ok(ExpressionForm::Name);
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
            result.map(|_| ExpressionForm::Other)
        })
    }
    fn comprehension(&mut self, target: crate::TextSize) -> PResult {
        let binding = self.raw_position();
        self.name()?;
        self.checkpoint(Check::BindingName, binding);
        self.require("in")?;
        self.expression()?;
        if self.at("where") {
            self.trivia();
            self.start(K::Filter);
            self.bump();
            let filter = self.expression();
            self.finish();
            filter?;
        }
        self.require(":")?;
        self.expression()?;
        self.require(")")?;
        self.checkpoint(Check::ComprehensionComplete, target);
        Ok(())
    }
    fn arguments(&mut self) -> PResult {
        // The grammar requires an argument. The number and form of the
        // arguments of a built-in function are a type question for
        // preparation, in source order with the other declarations.
        if self.at(")") {
            return self.fail(C::Syntax, "expected an argument");
        }
        loop {
            self.expression()?;
            if !self.eat(",") {
                break;
            }
        }
        self.require(")")
    }
}
