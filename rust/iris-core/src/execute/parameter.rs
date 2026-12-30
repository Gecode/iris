//! Parameters: a caller's textual argument converted as one token, or else
//! the default, then checked against the declared bounds.
use super::{
    Evaluated, Execution, PathPart,
    scalar::{Scalar, digits, float_spelling},
};
use crate::Failure;
use gecode_iris_sema::prepare::{Parameter, Reader, ReaderKind as R};

impl<'a> Execution<'a> {
    /// The value of `parameter`: the caller's argument, or else its default
    /// evaluated now, within the reader's bounds and vocabulary.
    pub(super) fn parameter(&mut self, parameter: &'a Parameter) -> Result<Evaluated, Failure> {
        self.path.push(PathPart::Field(&parameter.name));
        let value = self.parameter_value(parameter);
        self.path.pop();
        value
    }
    fn parameter_value(&mut self, parameter: &'a Parameter) -> Result<Evaluated, Failure> {
        let reader = parameter.reader.base();
        let value = match (self.params.get(&parameter.name), &parameter.default) {
            (Some(text), _) => self.argument(reader, text).ok_or_else(|| {
                self.parameter_error(parameter, "the argument does not fit the parameter")
            })?,
            (None, Some(default)) => self.eval_scalar(default)?,
            (None, None) => {
                return Err(self.parameter_error(parameter, "the parameter needs an argument"));
            }
        };
        if let (R::OneOf { words, .. }, Scalar::String(word)) = (&reader.kind, &value)
            && !words.contains(word.as_str())
        {
            return Err(
                self.parameter_error(parameter, "the value is not in the declared vocabulary")
            );
        }
        if !self.limits(reader)?.admits(&value) {
            return Err(self.parameter_error(parameter, "the value is outside the declared range"));
        }
        Ok(match value {
            Scalar::Int(value) => Evaluated::Int(value),
            Scalar::BigInt(value) => Evaluated::BigInt(value.into()),
            Scalar::Float(value) => Evaluated::Float(value),
            Scalar::String(value) => Evaluated::String(value.into()),
            Scalar::Bool(_) => unreachable!("a parameter reads no bool"),
        })
    }
    /// The scalar that `text` spells as one complete token for the token
    /// scalar `reader`, before bounds.
    fn argument(&self, reader: &Reader, text: &str) -> Option<Scalar> {
        let separators = &self.cursor.settings.separators;
        let token = !text.is_empty()
            && !text
                .chars()
                .any(|c| matches!(c, ' ' | '\t' | '\n') || separators.contains(&c));
        if !token {
            return None;
        }
        let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
        match &reader.kind {
            R::Int { .. } if digits(unsigned) => text.parse().ok().map(Scalar::Int),
            R::BigInt { .. } if digits(unsigned) => text.parse().ok().map(Scalar::BigInt),
            R::Float { .. } if float_spelling(unsigned) => text
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
                .map(Scalar::Float),
            R::Word | R::OneOf { base: None, .. } => Some(Scalar::String(text.into())),
            _ => None,
        }
    }
    /// A caller's failure at the parameter's declared name, with no path.
    fn parameter_error(&self, parameter: &Parameter, message: &str) -> Failure {
        let mut error = self.located(
            "E-CALL-PARAMETER",
            message,
            Some(parameter.name_span),
            None,
            None,
        );
        error.details.path = None;
        error.into()
    }
}
