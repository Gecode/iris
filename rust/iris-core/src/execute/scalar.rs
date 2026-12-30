//! Scalar readers: one token or line remainder, converted, bounded and
//! adjusted.
use super::{Execution, Origin, cursor::Cursor};
use crate::{Failure, record::Column};
use gecode_iris_sema::{
    BigInt, DecimalError, decimal_units, is_decimal_spelling,
    prepare::{Adjustment, Constant, DefaultValue, Expression, Labels, Reader, ReaderKind as R},
};
use gecode_iris_syntax::TextRange;
use std::{cmp::Ordering, ops::Range};

/// The evaluated bounds and adjustment of a scalar reader.
pub(super) enum Limits {
    Int(IntLimits),
    /// The lower and upper bounds of another reader, if any.
    Other(Option<Limit>, Option<Limit>),
}
/// The least and the greatest int that an int reader accepts, of which the
/// least is the greater one when it accepts none, and its adjustment.
#[derive(Clone, Copy)]
pub(super) struct IntLimits {
    least: i64,
    greatest: i64,
    adjustment: Option<(i64, TextRange)>,
}
/// One end of a numeric range.
pub(super) struct Limit {
    value: Scalar,
    exclusive: bool,
}
impl IntLimits {
    fn admits(&self, value: i64) -> bool {
        self.least <= value && value <= self.greatest
    }
}
impl Limits {
    /// Whether `value`, of the bounds' type, lies within them.
    pub(super) fn admits(&self, value: &Scalar) -> bool {
        match (self, value) {
            (Self::Int(limits), Scalar::Int(value)) => limits.admits(*value),
            (Self::Other(lower, upper), _) => {
                let within = |limit: &Option<Limit>, side| {
                    limit.as_ref().is_none_or(|limit| {
                        let order = value.order(&limit.value);
                        order == side || order.is_eq() && !limit.exclusive
                    })
                };
                within(lower, Ordering::Greater) && within(upper, Ordering::Less)
            }
            _ => unreachable!("a value of the reader's type"),
        }
    }
}
/// A converted or copied scalar.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Scalar {
    Int(i64),
    BigInt(BigInt),
    /// A finite float.
    Float(f64),
    String(String),
    Bool(bool),
}
/// A present scalar with its text borrowed, as expressions compare and
/// combine it.
#[derive(Debug, Clone, Copy)]
pub(super) enum ScalarRef<'v> {
    Int(i64),
    BigInt(&'v BigInt),
    /// A finite float.
    Float(f64),
    String(&'v str),
    Bool(bool),
}
impl ScalarRef<'_> {
    /// The order of two scalars of one type. Floats are finite, and their
    /// zeros are equal.
    pub(super) fn order(self, other: ScalarRef<'_>) -> Ordering {
        match (self, other) {
            (Self::Int(a), ScalarRef::Int(b)) => a.cmp(&b),
            (Self::BigInt(a), ScalarRef::BigInt(b)) => a.cmp(b),
            (Self::Float(a), ScalarRef::Float(b)) => a.partial_cmp(&b).expect("finite floats"),
            (Self::String(a), ScalarRef::String(b)) => a.cmp(b),
            (Self::Bool(a), ScalarRef::Bool(b)) => a.cmp(&b),
            _ => unreachable!("prepared operands of one type"),
        }
    }
    /// The bytes of a string's text or a bigint's digits, and zero for any
    /// other scalar.
    pub(super) fn text_len(self) -> usize {
        match self {
            Self::BigInt(value) => value.as_str().len(),
            Self::String(text) => text.len(),
            _ => 0,
        }
    }
    /// The most bytes that ordering this scalar and `other` examines: those
    /// of the shorter text, since a comparison stops at the first
    /// difference.
    pub(super) fn compared_len(self, other: ScalarRef<'_>) -> usize {
        self.text_len().min(other.text_len())
    }
    /// The scalar with its text copied.
    pub(super) fn to_scalar(self) -> Scalar {
        match self {
            Self::Int(value) => Scalar::Int(value),
            Self::BigInt(value) => Scalar::BigInt(value.clone()),
            Self::Float(value) => Scalar::Float(value),
            Self::String(text) => Scalar::String(text.to_owned()),
            Self::Bool(value) => Scalar::Bool(value),
        }
    }
}
impl Scalar {
    /// The order of two scalars of one type. Floats are finite, and their
    /// zeros are equal.
    pub(super) fn order(&self, other: &Scalar) -> Ordering {
        match (self, other) {
            (Self::Int(a), Self::Int(b)) => a.cmp(b),
            (Self::BigInt(a), Self::BigInt(b)) => a.cmp(b),
            (Self::Float(a), Self::Float(b)) => a.partial_cmp(b).expect("finite floats"),
            (Self::String(a), Self::String(b)) => a.cmp(b),
            (Self::Bool(a), Self::Bool(b)) => a.cmp(b),
            _ => unreachable!("prepared operands of one type"),
        }
    }
}
impl<'a> Execution<'a> {
    /// Evaluate the bounds, from left to right, and the adjustment of the
    /// scalar `reader`.
    pub(super) fn limits(&mut self, reader: &Reader) -> Result<Limits, Failure> {
        let (lower, upper) = match &reader.kind {
            R::Int {
                lower,
                upper,
                exclusive,
                adjustment,
            } => {
                let limits =
                    self.int_limits(lower.as_ref(), upper.as_ref(), *exclusive, adjustment)?;
                return Ok(Limits::Int(limits));
            }
            R::BigInt {
                lower,
                upper,
                exclusive,
            }
            | R::Float {
                lower,
                upper,
                exclusive,
            } => (
                self.limit(lower.as_ref(), false)?,
                self.limit(upper.as_ref(), *exclusive)?,
            ),
            R::Decimal { lower, upper, .. } => (
                match lower {
                    Some(end) => self.limit(Some(&end.value), end.exclusive)?,
                    None => None,
                },
                match upper {
                    Some(end) => self.limit(Some(&end.value), end.exclusive)?,
                    None => None,
                },
            ),
            _ => (None, None),
        };
        Ok(Limits::Other(lower, upper))
    }
    fn int_limits(
        &mut self,
        lower: Option<&Expression>,
        upper: Option<&Expression>,
        exclusive: bool,
        adjustment: &Option<Adjustment>,
    ) -> Result<IntLimits, Failure> {
        let mut limits = IntLimits {
            least: i64::MIN,
            greatest: i64::MAX,
            adjustment: None,
        };
        if let Some(lower) = lower {
            limits.least = self.eval_int(lower)?;
        }
        if let Some(upper) = upper {
            let upper = self.eval_int(upper)?;
            if !exclusive {
                limits.greatest = upper;
            } else if let Some(greatest) = upper.checked_sub(1) {
                limits.greatest = greatest;
            } else {
                // No int is below the least one.
                (limits.least, limits.greatest) = (i64::MAX, i64::MIN);
            }
        }
        if let Some(adjustment) = adjustment {
            limits.adjustment = Some((self.eval_int(&adjustment.amount)?, adjustment.keyword));
        }
        Ok(limits)
    }
    fn limit(
        &mut self,
        bound: Option<&Expression>,
        exclusive: bool,
    ) -> Result<Option<Limit>, Failure> {
        bound
            .map(|bound| {
                Ok(Limit {
                    value: self.eval_scalar(bound)?,
                    exclusive,
                })
            })
            .transpose()
    }
    /// Read the scalar `reader` at the cursor into `column`.
    pub(super) fn scalar(&mut self, reader: &'a Reader, column: usize) -> Result<(), Failure> {
        self.repeated_scalar(reader, &mut None, column)
    }
    /// Read the scalar `reader` at the cursor into `column` within `limits`,
    /// which the first of several reads evaluates for all of them, when
    /// nothing that its bounds name changes in between.
    #[inline]
    pub(super) fn repeated_scalar(
        &mut self,
        reader: &'a Reader,
        limits: &mut Option<Limits>,
        column: usize,
    ) -> Result<(), Failure> {
        let limits = match limits {
            Some(limits) => limits,
            None => limits.insert(self.limits(reader)?),
        };
        let bytes = match reader.kind {
            R::Raw => self.cursor.rest_of_line(),
            R::Rest => self.cursor.trimmed_rest(),
            _ => self.token(reader)?,
        };
        if let Limits::Int(limits) = limits {
            let value = self.int_within(limits, reader.span, bytes.clone())?;
            self.cursor.offset = bytes.end;
            self.store_int(column, value, bytes);
            return Ok(());
        }
        let value = self.convert(reader, limits, bytes.clone())?;
        self.cursor.offset = match reader.kind {
            R::Raw | R::Rest => self.cursor.rest_of_line().end,
            _ => bytes.end,
        };
        self.store(column, value, bytes);
        Ok(())
    }
    /// Read `chars` at `span` over the rest of the bounded line into the
    /// array `column`: each Unicode scalar as a one-scalar string, checked
    /// against the alphabet when there is one, or as the base plus its
    /// position in the alphabet.
    pub(super) fn characters(
        &mut self,
        span: TextRange,
        alphabet: Option<&Labels<char>>,
        base: Option<i64>,
        column: usize,
    ) -> Result<(), Failure> {
        let Column::Array { element, .. } = self.columns[column] else {
            unreachable!("array column")
        };
        let entry = self.cursor.offset;
        let line = self.cursor.rest_of_line();
        // Lines are checked for UTF-8 before they are read.
        let text = std::str::from_utf8(&self.cursor.bytes[line.clone()])
            .unwrap_or_default()
            .to_owned();
        for (at, (offset, symbol)) in text.char_indices().enumerate() {
            self.charge()?;
            let start = line.start + offset;
            let bytes = start..start + symbol.len_utf8();
            let value = match alphabet.map(|alphabet| alphabet.position(&symbol)) {
                Some(None) => {
                    self.path.push(super::PathPart::Index(at));
                    return Err(self.input_error(
                        "E-INPUT-SYMBOL",
                        "the character is not in the alphabet",
                        span,
                        bytes,
                    ));
                }
                Some(Some(position)) if base.is_some() => {
                    let position = i64::try_from(position).expect("an alphabet position");
                    Scalar::Int(base.expect("an index base") + position)
                }
                _ => Scalar::String(symbol.to_string()),
            };
            self.store(element, value, bytes);
        }
        self.cursor.offset = line.end;
        let end = self.columns[element].len();
        let Column::Array { offsets, .. } = &mut self.columns[column] else {
            unreachable!("array column")
        };
        offsets.push(end);
        self.finish_collection(column, entry);
        Ok(())
    }
    /// The next token for the scalar `reader`, or a missing-item failure at
    /// its span.
    fn token(&mut self, reader: &Reader) -> Result<Range<usize>, Failure> {
        let expected = match reader.kind {
            R::Int { .. } | R::BigInt { .. } => "expected an integer",
            R::Float { .. } | R::Decimal { .. } => "expected a number",
            R::Layouts(_) => "expected a layout word",
            R::OneOf { .. } => "expected a listed word",
            _ => "expected a word",
        };
        match self.cursor.next_token()? {
            Some(token) => Ok(token),
            None => Err(self.cursor_error("E-INPUT-MISSING", expected, reader.span)),
        }
    }
    /// Read a count token with the int reader `reader`.
    pub(super) fn read_count(&mut self, reader: &Reader) -> Result<usize, Failure> {
        let Limits::Int(limits) = self.limits(reader)? else {
            unreachable!("a count is an int")
        };
        let bytes = self.token(reader)?;
        let value = self.int_within(&limits, reader.span, bytes.clone())?;
        self.cursor.offset = bytes.end;
        self.note_read(bytes.start);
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
                let Limits::Int(limits) = limits else {
                    unreachable!("the limits of an int reader")
                };
                Scalar::Int(self.int_within(limits, reader.span, bytes)?)
            }
            R::BigInt { .. } => {
                let value = Scalar::BigInt(self.parse_bigint(reader.span, bytes.clone())?);
                self.check_bounds(limits, &value, reader.span, bytes)?;
                value
            }
            R::Float { .. } => {
                let value = Scalar::Float(self.parse_float(reader.span, bytes.clone())?);
                self.check_bounds(limits, &value, reader.span, bytes)?;
                value
            }
            R::Decimal { places, .. } => {
                let value = Scalar::Int(self.parse_decimal(places, reader.span, bytes.clone())?);
                self.check_bounds(limits, &value, reader.span, bytes)?;
                value
            }
            R::Layouts(ref table) => {
                let word = text(&self.cursor, bytes.clone());
                if table.order(&word).is_none() {
                    return Err(self.input_error(
                        "E-INPUT-SYMBOL",
                        "the word names no layout",
                        reader.span,
                        bytes,
                    ));
                }
                Scalar::String(word)
            }
            R::OneOf {
                ref words, base, ..
            } => {
                let word = text(&self.cursor, bytes.clone());
                let Some(position) = words.position(word.as_str()) else {
                    return Err(self.input_error(
                        "E-INPUT-SYMBOL",
                        "the word is not in the vocabulary",
                        reader.span,
                        bytes,
                    ));
                };
                match base {
                    Some(base) => {
                        Scalar::Int(base + i64::try_from(position).expect("a vocabulary position"))
                    }
                    None => Scalar::String(word),
                }
            }
            _ => Scalar::String(text(&self.cursor, bytes)),
        })
    }
    /// Whether `bytes` has the spelling the scalar `reader` recognizes,
    /// ignoring its range, precision and machine limits: signed digits for
    /// an integer, numeric syntax for a decimal or float, a listed word for
    /// a vocabulary and any text otherwise.
    pub(super) fn spells(&self, reader: &Reader, bytes: Range<usize>) -> bool {
        let text = text(&self.cursor, bytes);
        let unsigned = text.strip_prefix(['+', '-']).unwrap_or(&text);
        match &reader.kind {
            R::Int { .. } | R::BigInt { .. } => digits(unsigned),
            R::Decimal { .. } => is_decimal_spelling(unsigned),
            R::Float { .. } => float_spelling(unsigned),
            R::OneOf { words, .. } => words.contains(text.as_str()),
            R::Layouts(table) => table.order(&text).is_some(),
            _ => true,
        }
    }
    /// The int spelled by the token at `bytes`.
    #[inline]
    pub(super) fn parse_int(&self, span: TextRange, bytes: Range<usize>) -> Result<i64, Failure> {
        match short_int(&self.cursor.bytes[bytes.clone()]) {
            Some(value) => Ok(value),
            None => self.parse_long_int(span, bytes),
        }
    }
    #[inline(never)]
    fn parse_long_int(&self, span: TextRange, bytes: Range<usize>) -> Result<i64, Failure> {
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
    /// The exact integer spelled by the token at `bytes`: an optional sign
    /// and digits. The work grows with the token's length, which the input
    /// budget already paid for.
    pub(super) fn parse_bigint(
        &self,
        span: TextRange,
        bytes: Range<usize>,
    ) -> Result<BigInt, Failure> {
        let text = std::str::from_utf8(&self.cursor.bytes[bytes.clone()]).unwrap_or_default();
        text.parse()
            .map_err(|_| self.input_error("E-INPUT-TOKEN", "expected an integer", span, bytes))
    }
    /// The finite float spelled by the token at `bytes`: an optional sign,
    /// digits, optionally a point and digits, then optionally an exponent.
    /// The conversion rounds to nearest, ties to even.
    fn parse_float(&self, span: TextRange, bytes: Range<usize>) -> Result<f64, Failure> {
        let text = std::str::from_utf8(&self.cursor.bytes[bytes.clone()]).unwrap_or_default();
        if !float_spelling(text.strip_prefix(['+', '-']).unwrap_or(text)) {
            return Err(self.input_error("E-INPUT-TOKEN", "expected a number", span, bytes));
        }
        let value: f64 = text.parse().expect("a validated float spelling");
        if !value.is_finite() {
            return Err(self.input_error(
                "E-INPUT-OVERFLOW",
                "the number is too large for a float",
                span,
                bytes,
            ));
        }
        Ok(value)
    }
    /// The int in units of 10 to the power `-places` that the token at
    /// `bytes` spells exactly.
    fn parse_decimal(
        &self,
        places: u8,
        span: TextRange,
        bytes: Range<usize>,
    ) -> Result<i64, Failure> {
        let text = std::str::from_utf8(&self.cursor.bytes[bytes.clone()]).unwrap_or_default();
        decimal_units(text, places).map_err(|error| match error {
            DecimalError::Spelling => {
                self.input_error("E-INPUT-TOKEN", "expected a number", span, bytes)
            }
            DecimalError::Places => self.input_error(
                "E-INPUT-OVERFLOW",
                "the decimal has more places than the reader",
                span,
                bytes,
            ),
            DecimalError::Range => self.input_error(
                "E-INPUT-OVERFLOW",
                "the decimal is outside the signed 64-bit range",
                span,
                bytes,
            ),
        })
    }
    /// Fail unless `value` lies within the bounds.
    pub(super) fn check_bounds(
        &self,
        limits: &Limits,
        value: &Scalar,
        span: TextRange,
        bytes: Range<usize>,
    ) -> Result<(), Failure> {
        if limits.admits(value) {
            Ok(())
        } else {
            Err(self.input_error(
                "E-INPUT-BOUNDS",
                "the number is outside the declared range",
                span,
                bytes,
            ))
        }
    }
    /// The int spelled by the token at `bytes`, checked against `limits` and
    /// then adjusted.
    #[inline]
    fn int_within(
        &self,
        limits: &IntLimits,
        span: TextRange,
        bytes: Range<usize>,
    ) -> Result<i64, Failure> {
        let value = self.parse_int(span, bytes.clone())?;
        self.check_int(limits, value, span, bytes)
    }
    /// Check `value` against the bounds, then adjust it.
    #[inline]
    pub(super) fn check_int(
        &self,
        limits: &IntLimits,
        value: i64,
        span: TextRange,
        bytes: Range<usize>,
    ) -> Result<i64, Failure> {
        if !limits.admits(value) {
            return Err(self.input_error(
                "E-INPUT-BOUNDS",
                "integer outside the declared range",
                span,
                bytes,
            ));
        }
        self.adjusted(limits, value)
    }
    /// `value` less the amount of the adjustment, if any.
    #[inline]
    fn adjusted(&self, limits: &IntLimits, value: i64) -> Result<i64, Failure> {
        match limits.adjustment {
            Some((amount, keyword)) => value.checked_sub(amount).ok_or_else(|| {
                self.evaluation_error("E-EVAL-OVERFLOW", "integer overflow", keyword)
            }),
            None => Ok(value),
        }
    }
    /// Append a converted scalar read from `bytes` to `column`.
    pub(super) fn store(&mut self, column: usize, value: Scalar, bytes: Range<usize>) {
        self.note_read(bytes.start);
        self.push_scalar(column, value, Origin::Token(bytes));
    }
    /// Append an int read from `bytes` to `column`.
    #[inline]
    pub(super) fn store_int(&mut self, column: usize, value: i64, bytes: Range<usize>) {
        self.note_read(bytes.start);
        let Column::Int(values) = &mut self.columns[column] else {
            unreachable!("prepared int column")
        };
        values.push(value);
        self.origins[column].push(Origin::Token(bytes));
    }
    /// Append a scalar that came from `origin` to `column`.
    pub(super) fn push_scalar(&mut self, column: usize, value: Scalar, origin: Origin) {
        match (&mut self.columns[column], value) {
            (Column::Int(values), Scalar::Int(value)) => values.push(value),
            (Column::BigInt(values), Scalar::BigInt(value)) => values.push(value),
            (Column::Float(values), Scalar::Float(value)) => values.push(value),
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
        let reader = reader.base();
        let value = match &default.value {
            Constant::String(text) => return Ok(Scalar::String(text.clone())),
            Constant::BigInt(_) | Constant::Float(_) => {
                let value = match &default.value {
                    Constant::BigInt(value) => Scalar::BigInt(value.clone()),
                    Constant::Float(value) => Scalar::Float(*value),
                    _ => unreachable!("a bigint or float default"),
                };
                if !self.limits(reader)?.admits(&value) {
                    return Err(self.default_bounds(default.span));
                }
                return Ok(value);
            }
            Constant::Int(value) => *value,
        };
        let limits = self.limits(reader)?;
        if !limits.admits(&Scalar::Int(value)) {
            return Err(self.default_bounds(default.span));
        }
        // Only an int reader adjusts, and not the decimal one.
        let value = match limits {
            Limits::Int(limits) => self.adjusted(&limits, value)?,
            Limits::Other(..) => value,
        };
        Ok(Scalar::Int(value))
    }
    /// The failure of a default at `span` outside its reader's bounds.
    fn default_bounds(&self, span: TextRange) -> Failure {
        self.evaluation_error(
            "E-INPUT-BOUNDS",
            "the default is outside the declared range",
            span,
        )
    }
}
/// The int that `text`, an optional sign and at most 18 digits, spells: too
/// few digits to overflow.
#[inline]
fn short_int(text: &[u8]) -> Option<i64> {
    let (negative, digits) = match text {
        [b'-', digits @ ..] => (true, digits),
        [b'+', digits @ ..] => (false, digits),
        digits => (false, digits),
    };
    if digits.is_empty() || digits.len() > 18 {
        return None;
    }
    let mut value = 0;
    for digit in digits {
        let digit = digit.wrapping_sub(b'0');
        if digit > 9 {
            return None;
        }
        value = value * 10 + i64::from(digit);
    }
    Some(if negative { -value } else { value })
}
/// Whether `text` is one or more ASCII digits.
pub(super) fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}
/// Whether the unsigned `text` is a decimal spelling, optionally followed
/// by an exponent.
pub(super) fn float_spelling(text: &str) -> bool {
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (text, None),
    };
    is_decimal_spelling(mantissa)
        && exponent
            .is_none_or(|exponent| digits(exponent.strip_prefix(['+', '-']).unwrap_or(exponent)))
}
/// The text of input bytes inside a line already checked for UTF-8.
pub(super) fn text(cursor: &Cursor<'_>, bytes: Range<usize>) -> String {
    String::from_utf8_lossy(&cursor.bytes[bytes]).into_owned()
}
