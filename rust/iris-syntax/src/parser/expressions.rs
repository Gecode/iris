use super::{C, Check, K, PResult, Parser};
use crate::shown_text;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ExpressionForm {
    Name,
    Other,
}

/// The precedence of a tag test `v is tag`, that of the order comparisons.
const TAG_TEST: u8 = 4;

impl Parser<'_> {
    pub(super) fn expression(&mut self) -> PResult<ExpressionForm> {
        self.binary(1)
    }
    /// An expression without comparisons or logical operators.
    pub(super) fn sum(&mut self) -> PResult<ExpressionForm> {
        self.binary(5)
    }

    fn binary(&mut self, minimum: u8) -> PResult<ExpressionForm> {
        self.trivia();
        let checkpoint = self.builder.checkpoint();
        let depth = self.expression_depth;
        let result = (|| {
            let mut form = self.unary()?;
            loop {
                if minimum <= TAG_TEST && self.option("is") {
                    self.enter_expression()?;
                    self.builder.start_node_at(checkpoint, K::TagTest.into());
                    self.bump();
                    let tag = self.require_kind(K::Ident);
                    self.finish();
                    tag?;
                    form = ExpressionForm::Other;
                    continue;
                }
                let Some(level) = self.binary_precedence() else {
                    break;
                };
                if level < minimum {
                    break;
                }
                self.enter_expression()?;
                self.builder.start_node_at(checkpoint, K::Binary.into());
                self.bump();
                let rhs = self.binary(level + 1);
                self.finish();
                rhs?;
                form = ExpressionForm::Other;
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
            "==" | "!=" => Some(3),
            "<" | ">" | "<=" | ">=" => Some(4),
            "+" | "-" => Some(5),
            "*" | "/" | "%" => Some(6),
            _ => None,
        }
    }
    fn enter_expression(&mut self) -> PResult {
        if self.expression_depth == 256 {
            self.fail(C::Nesting, "expressions are nested too deeply")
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
            self.power()
        };
        self.expression_depth -= 1;
        result
    }
    fn power(&mut self) -> PResult<ExpressionForm> {
        self.trivia();
        let checkpoint = self.builder.checkpoint();
        let form = self.postfix()?;
        if !self.at("^") {
            return Ok(form);
        }
        self.builder.start_node_at(checkpoint, K::Power.into());
        self.bump();
        let result = self.unary();
        self.finish();
        result.map(|_| ExpressionForm::Other)
    }
    /// An atom: a literal, name, call or parenthesized expression, with any
    /// field and index suffixes.
    pub(super) fn postfix(&mut self) -> PResult<ExpressionForm> {
        self.trivia();
        let checkpoint = self.builder.checkpoint();
        let depth = self.expression_depth;
        let result = (|| {
            let mut form = self.primary()?;
            while self.at("[") || self.at(".") {
                let field = self.at(".");
                self.builder.start_node_at(
                    checkpoint,
                    if field { K::Field } else { K::IndexExpression }.into(),
                );
                self.bump();
                let result = (|| {
                    self.enter_expression()?;
                    if field {
                        self.require_kind(K::Ident)
                    } else {
                        self.expression()?;
                        self.require("]")
                    }
                })();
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
        let call = self.token_at(self.stream.significant(self.position() + 1), "(");
        if self.kind() != Some(K::Ident) || call {
            return self.fail(C::Syntax, "expected a path");
        }
        self.postfix().map(|_| ())
    }
    fn primary(&mut self) -> PResult<ExpressionForm> {
        self.trivia();
        match self.kind() {
            Some(K::Integer | K::BigInteger | K::Float | K::String) => {
                self.start(K::Literal);
                self.bump();
                self.finish();
                Ok(ExpressionForm::Other)
            }
            Some(K::Punct) if self.at("(") => {
                self.start(K::Parenthesized);
                self.bump();
                let result = self.expression().and_then(|form| {
                    self.require(")")?;
                    Ok(form)
                });
                self.finish();
                result
            }
            Some(K::Ident) => self.name_expression(),
            _ => self.fail(C::Syntax, "expected an expression"),
        }
    }
    fn name_expression(&mut self) -> PResult<ExpressionForm> {
        let token = self.token().expect("identifier token").clone();
        let name = self.text().to_owned();
        if name.starts_with("gecode.") {
            self.start(K::HostConstant);
            self.bump();
            let result = if matches!(name.as_str(), "gecode.int_min" | "gecode.int_max") {
                Ok(ExpressionForm::Other)
            } else {
                self.diagnostic_at(
                    C::Constant,
                    format!(
                        "unknown Gecode constant '{}' (known: gecode.int_max, gecode.int_min)",
                        shown_text(&name)
                    ),
                    &token,
                );
                Err(())
            };
            self.finish();
            return result;
        }
        let checkpoint = self.builder.checkpoint();
        self.bump();
        if !self.at("(") {
            self.builder.start_node_at(checkpoint, K::Name.into());
            self.finish();
            return Ok(ExpressionForm::Name);
        }
        self.bump();
        let comprehension = matches!(name.as_str(), "all" | "any" | "sum" | "count")
            && self.kind() == Some(K::Ident)
            && self.token_at(self.stream.significant(self.position() + 1), "in");
        self.builder.start_node_at(
            checkpoint,
            if comprehension {
                K::Comprehension
            } else {
                K::Call
            }
            .into(),
        );
        let result = if comprehension {
            self.comprehension(crate::TextSize::new(
                self.stream.raw_offset(token.range.start) as u32,
            ))
        } else {
            self.arguments(&name, &token)
        };
        self.finish();
        result.map(|_| ExpressionForm::Other)
    }
    fn comprehension(&mut self, target: crate::TextSize) -> PResult {
        let binding = self.raw_position();
        let name = self.name(true)?;
        if name == "_" {
            return self.fail(C::Name, "'_' cannot be bound");
        }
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
    fn arguments(&mut self, name: &str, callee: &crate::lexer::Token) -> PResult {
        let mut arguments = 0;
        if !self.at(")") {
            loop {
                self.expression()?;
                arguments += 1;
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.require(")")?;
        let valid = match name {
            "present" | "flatten" | "count" | "size" | "floor" | "ceil" | "round" => arguments == 1,
            "min" | "max" | "sum" | "distinct" => arguments >= 1,
            _ => false,
        };
        if valid {
            Ok(())
        } else {
            self.diagnostic_at(
                C::Function,
                match name {
                    "all" | "any" => format!("'{name}' needs the form {name}(x in a: e)"),
                    "present" | "flatten" | "count" | "size" | "min" | "max" | "sum"
                    | "distinct" | "floor" | "ceil" | "round" => {
                        format!("wrong arguments for function '{name}'")
                    }
                    _ => unknown_function(name),
                },
                callee,
            );
            Err(())
        }
    }
}

/// The functions a call can name.
const FUNCTIONS: [&str; 13] = [
    "all", "any", "ceil", "count", "distinct", "flatten", "floor", "max", "min", "present",
    "round", "size", "sum",
];
fn unknown_function(name: &str) -> String {
    let message = format!("unknown function '{}'", shown_text(name));
    match crate::closest_name(name, FUNCTIONS) {
        Some(function) => format!("{message} (did you mean '{function}'?)"),
        None => message,
    }
}
