//! Scalar readers: one token or line remainder, converted, bounded and
//! adjusted.
use super::{Execution, Origin, cursor::Cursor};
use crate::{Failure, record::Column};
use gecode_iris_sema::prepare::{Constant, DefaultValue, Reader, ReaderKind as R};
use gecode_iris_syntax::TextRange;
use std::ops::Range;

/// The evaluated bounds and adjustment of an int reader.
#[derive(Default)]
pub(super) struct Limits {
    lower: Option<i64>,
    upper: Option<i64>,
    exclusive: bool,
    adjustment: Option<(i64, TextRange)>,
}
/// A converted or copied scalar.
#[derive(Debug, Clone)]
pub(super) enum Scalar {
    Int(i64),
    String(String),
    Bool(bool),
}
impl<'a> Execution<'a> {
    /// Evaluate the bounds and adjustment of `reader`, an int reader or
    /// another scalar reader without any.
    pub(super) fn limits(&mut self, reader: &Reader) -> Result<Limits, Failure> {
        let R::Int {
            lower,
            upper,
            exclusive,
            adjustment,
        } = &reader.kind
        else {
            return Ok(Limits::default());
        };
        Ok(Limits {
            lower: lower.as_ref().map(|e| self.eval_int(e)).transpose()?,
            upper: upper.as_ref().map(|e| self.eval_int(e)).transpose()?,
            exclusive: *exclusive,
            adjustment: match adjustment {
                Some(adjustment) => Some((self.eval_int(&adjustment.amount)?, adjustment.keyword)),
                None => None,
            },
        })
    }
    /// Read the scalar `reader` at the cursor into `column`.
    pub(super) fn scalar(&mut self, reader: &'a Reader, column: usize) -> Result<(), Failure> {
        let limits = self.limits(reader)?;
        let bytes = match reader.kind {
            R::Raw => self.cursor.rest_of_line(),
            R::Rest => self.cursor.trimmed_rest(),
            _ => self.token(reader)?,
        };
        let value = self.convert(reader, &limits, bytes.clone())?;
        self.cursor.offset = match reader.kind {
            R::Raw | R::Rest => self.cursor.rest_of_line().end,
            _ => bytes.end,
        };
        self.store(column, value, bytes);
        Ok(())
    }
    /// The next token for the scalar `reader`, or a missing-item failure at
    /// its span.
    fn token(&mut self, reader: &Reader) -> Result<Range<usize>, Failure> {
        let expected = match reader.kind {
            R::Int { .. } => "expected an integer",
            R::OneOf(_) => "expected a listed word",
            _ => "expected a word",
        };
        match self.cursor.next_token()? {
            Some(token) => Ok(token),
            None => Err(self.cursor_error("E-INPUT-MISSING", expected, reader.span)),
        }
    }
    /// Read a count token with the int reader `reader`.
    pub(super) fn read_count(&mut self, reader: &Reader) -> Result<usize, Failure> {
        let limits = self.limits(reader)?;
        let bytes = self.token(reader)?;
        let value = self.parse_int(reader.span, bytes.clone())?;
        let value = self.check_int(&limits, value, reader.span, bytes.clone())?;
        self.cursor.offset = bytes.end;
        usize::try_from(value).map_err(|_| {
            self.input_error(
                "E-INPUT-BOUNDS",
                "a count cannot be negative",
                reader.span,
                bytes,
            )
        })
    }
    /// Convert `bytes` with the scalar reader `reader`.
    pub(super) fn convert(
        &self,
        reader: &Reader,
        limits: &Limits,
        bytes: Range<usize>,
    ) -> Result<Scalar, Failure> {
        Ok(match reader.kind {
            R::Int { .. } => {
                let value = self.parse_int(reader.span, bytes.clone())?;
                Scalar::Int(self.check_int(limits, value, reader.span, bytes)?)
            }
            R::OneOf(ref words) => {
                let word = text(&self.cursor, bytes.clone());
                if !words.contains(&word) {
                    return Err(self.input_error(
                        "E-INPUT-SYMBOL",
                        "the word is not in the vocabulary",
                        reader.span,
                        bytes,
                    ));
                }
                Scalar::String(word)
            }
            _ => Scalar::String(text(&self.cursor, bytes)),
        })
    }
    /// The int spelled by the token at `bytes`.
    pub(super) fn parse_int(&self, span: TextRange, bytes: Range<usize>) -> Result<i64, Failure> {
        // Lines are checked for UTF-8 before their tokens are read.
        let text = std::str::from_utf8(&self.cursor.bytes[bytes.clone()]).unwrap_or_default();
        text.parse::<i64>().map_err(|_| {
            // A long prefix may overflow before the parser reaches a non-digit.
            let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                self.input_error(
                    "E-INPUT-OVERFLOW",
                    "integer outside the signed 64-bit range",
                    span,
                    bytes,
                )
            } else {
                self.input_error("E-INPUT-TOKEN", "expected an integer", span, bytes)
            }
        })
    }
    /// Check `value` against the bounds, then adjust it.
    pub(super) fn check_int(
        &self,
        limits: &Limits,
        value: i64,
        span: TextRange,
        bytes: Range<usize>,
    ) -> Result<i64, Failure> {
        let above = |upper: i64| {
            if limits.exclusive {
                value >= upper
            } else {
                value > upper
            }
        };
        if limits.lower.is_some_and(|lower| value < lower) || limits.upper.is_some_and(above) {
            return Err(self.input_error(
                "E-INPUT-BOUNDS",
                "integer outside the declared range",
                span,
                bytes,
            ));
        }
        match limits.adjustment {
            Some((amount, keyword)) => value.checked_sub(amount).ok_or_else(|| {
                self.evaluation_error("E-EVAL-OVERFLOW", "integer overflow", keyword)
            }),
            None => Ok(value),
        }
    }
    /// Append a converted scalar read from `bytes` to `column`.
    pub(super) fn store(&mut self, column: usize, value: Scalar, bytes: Range<usize>) {
        self.push_scalar(column, value, Origin::Token(bytes));
    }
    /// Append a scalar that came from `origin` to `column`.
    pub(super) fn push_scalar(&mut self, column: usize, value: Scalar, origin: Origin) {
        match (&mut self.columns[column], value) {
            (Column::Int(values), Scalar::Int(value)) => values.push(value),
            (Column::String(values), Scalar::String(value)) => values.push(value),
            (Column::Bool(values), Scalar::Bool(value)) => values.push(value),
            _ => unreachable!("prepared scalar column"),
        }
        self.origins[column].push(origin);
    }
    /// The default of a section arm whose scalar reader is `reader`,
    /// checked against the reader's bounds and adjusted like input.
    pub(super) fn default_scalar(
        &mut self,
        reader: &Reader,
        default: &DefaultValue,
    ) -> Result<Scalar, Failure> {
        let value = match &default.value {
            Constant::String(text) => return Ok(Scalar::String(text.clone())),
            Constant::Int(value) => *value,
        };
        let reader = reader.base();
        let limits = self.limits(reader)?;
        let above = |upper: i64| {
            if limits.exclusive {
                value >= upper
            } else {
                value > upper
            }
        };
        if limits.lower.is_some_and(|lower| value < lower) || limits.upper.is_some_and(above) {
            return Err(self.evaluation_error(
                "E-INPUT-BOUNDS",
                "the default is outside the declared range",
                default.span,
            ));
        }
        match limits.adjustment {
            Some((amount, keyword)) => {
                value.checked_sub(amount).map(Scalar::Int).ok_or_else(|| {
                    self.evaluation_error("E-EVAL-OVERFLOW", "integer overflow", keyword)
                })
            }
            None => Ok(Scalar::Int(value)),
        }
    }
}
/// The text of input bytes inside a line already checked for UTF-8.
pub(super) fn text(cursor: &Cursor<'_>, bytes: Range<usize>) -> String {
    String::from_utf8_lossy(&cursor.bytes[bytes]).into_owned()
}
