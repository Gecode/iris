//! Exact signed decimal integers, the values of `bigint`.
use std::{
    cmp::Ordering,
    fmt,
    ops::{Add, Neg, Sub},
    str::FromStr,
};

/// An exact signed integer of any size, the value of a `bigint`.
///
/// It keeps its canonical decimal text: an optional `-` and digits without
/// leading zeros, so zero is `0` and never `-0`. Addition, subtraction,
/// negation and comparison are exact. The text, which
/// [`as_str`](Self::as_str) borrows, is the form hosts and JSON exchange.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BigInt {
    text: Box<str>,
}
/// Text that is not an optionally signed run of ASCII digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseBigIntError;
impl fmt::Display for ParseBigIntError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("expected an optionally signed run of decimal digits")
    }
}
impl std::error::Error for ParseBigIntError {}
/// A `bigint` outside the range of the target integer type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TryFromBigIntError;
impl fmt::Display for TryFromBigIntError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the bigint is outside the target integer range")
    }
}
impl std::error::Error for TryFromBigIntError {}
impl BigInt {
    /// Zero.
    pub fn zero() -> Self {
        Self { text: "0".into() }
    }
    /// The canonical decimal text, such as `-12` or `0`.
    pub fn as_str(&self) -> &str {
        &self.text
    }
    pub fn is_negative(&self) -> bool {
        self.text.starts_with('-')
    }
    /// The decimal digits of the absolute value, without leading zeros.
    pub fn magnitude(&self) -> &str {
        self.text.strip_prefix('-').unwrap_or(&self.text)
    }
    /// The value with `negative` sign and the decimal digits `magnitude`,
    /// which may have leading zeros.
    fn from_parts(negative: bool, magnitude: &str) -> Self {
        let digits = magnitude.trim_start_matches('0');
        if digits.is_empty() {
            return Self::zero();
        }
        let text = if negative {
            format!("-{digits}")
        } else {
            digits.to_owned()
        };
        Self { text: text.into() }
    }
}
impl Add for &BigInt {
    type Output = BigInt;
    /// The exact sum.
    fn add(self, other: Self) -> BigInt {
        match (self.is_negative(), other.is_negative()) {
            (left, right) if left == right => {
                BigInt::from_parts(left, &add_magnitudes(self.magnitude(), other.magnitude()))
            }
            _ => match compare_magnitudes(self.magnitude(), other.magnitude()) {
                Ordering::Equal => BigInt::zero(),
                Ordering::Greater => BigInt::from_parts(
                    self.is_negative(),
                    &subtract_magnitudes(self.magnitude(), other.magnitude()),
                ),
                Ordering::Less => BigInt::from_parts(
                    other.is_negative(),
                    &subtract_magnitudes(other.magnitude(), self.magnitude()),
                ),
            },
        }
    }
}
impl Sub for &BigInt {
    type Output = BigInt;
    /// The exact difference.
    fn sub(self, other: Self) -> BigInt {
        self + &-other
    }
}
/// The digits of `a + b` for digit strings `a` and `b`.
fn add_magnitudes(a: &str, b: &str) -> String {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut digits = Vec::with_capacity(a.len().max(b.len()) + 1);
    let mut carry = 0;
    for position in 0..a.len().max(b.len()) {
        let digit = |bytes: &[u8]| {
            bytes
                .len()
                .checked_sub(position + 1)
                .map_or(0, |index| bytes[index] - b'0')
        };
        let sum = digit(a) + digit(b) + carry;
        digits.push(b'0' + sum % 10);
        carry = sum / 10;
    }
    if carry > 0 {
        digits.push(b'0' + carry);
    }
    digits.reverse();
    String::from_utf8(digits).expect("ASCII digits")
}
/// The digits of `a - b` for digit strings with `a` at least `b`.
fn subtract_magnitudes(a: &str, b: &str) -> String {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut digits = Vec::with_capacity(a.len());
    let mut borrow = 0;
    for position in 0..a.len() {
        let top = a[a.len() - 1 - position] - b'0';
        let bottom = b
            .len()
            .checked_sub(position + 1)
            .map_or(0, |index| b[index] - b'0')
            + borrow;
        let (digit, next) = if top >= bottom {
            (top - bottom, 0)
        } else {
            (top + 10 - bottom, 1)
        };
        digits.push(b'0' + digit);
        borrow = next;
    }
    debug_assert_eq!(borrow, 0, "the minuend is at least the subtrahend");
    digits.reverse();
    String::from_utf8(digits).expect("ASCII digits")
}
/// The order of two digit strings without leading zeros.
fn compare_magnitudes(a: &str, b: &str) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}
impl FromStr for BigInt {
    type Err = ParseBigIntError;
    /// Parse an optional `+` or `-` and one or more ASCII digits.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (negative, digits) = match text.as_bytes().first() {
            Some(b'-') => (true, &text[1..]),
            Some(b'+') => (false, &text[1..]),
            _ => (false, text),
        };
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(ParseBigIntError);
        }
        Ok(Self::from_parts(negative, digits))
    }
}
impl Ord for BigInt {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.is_negative(), other.is_negative()) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => compare_magnitudes(self.magnitude(), other.magnitude()),
            (true, true) => compare_magnitudes(other.magnitude(), self.magnitude()),
        }
    }
}
impl PartialOrd for BigInt {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Neg for &BigInt {
    type Output = BigInt;
    fn neg(self) -> BigInt {
        BigInt::from_parts(!self.is_negative(), self.magnitude())
    }
}
impl Neg for BigInt {
    type Output = BigInt;
    fn neg(self) -> BigInt {
        -&self
    }
}
impl fmt::Display for BigInt {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(&self.text)
    }
}
impl fmt::Debug for BigInt {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}n", self.text)
    }
}
impl From<i64> for BigInt {
    fn from(value: i64) -> Self {
        Self {
            text: value.to_string().into(),
        }
    }
}
impl From<u64> for BigInt {
    fn from(value: u64) -> Self {
        Self {
            text: value.to_string().into(),
        }
    }
}
impl TryFrom<&BigInt> for i64 {
    type Error = TryFromBigIntError;
    fn try_from(value: &BigInt) -> Result<Self, Self::Error> {
        value.text.parse().map_err(|_| TryFromBigIntError)
    }
}
impl TryFrom<BigInt> for i64 {
    type Error = TryFromBigIntError;
    fn try_from(value: BigInt) -> Result<Self, Self::Error> {
        i64::try_from(&value)
    }
}

#[cfg(test)]
mod tests {
    use super::BigInt;

    fn big(text: &str) -> BigInt {
        text.parse().unwrap()
    }

    #[test]
    fn parsing_is_canonical() {
        for (text, canonical) in [
            ("0", "0"),
            ("-0", "0"),
            ("+000", "0"),
            ("+007", "7"),
            ("-007", "-7"),
            ("18446744073709551615", "18446744073709551615"),
        ] {
            assert_eq!(big(text).as_str(), canonical, "{text}");
        }
        for text in ["", "+", "-", "1n", "1.0", " 1", "--1", "١"] {
            assert!(text.parse::<BigInt>().is_err(), "{text}");
        }
    }

    #[test]
    fn arithmetic_is_exact() {
        let cases = [
            (
                "9223372036854775807",
                "9223372036854775807",
                "18446744073709551614",
            ),
            ("-1", "1", "0"),
            ("-5", "3", "-2"),
            ("5", "-3", "2"),
            ("-999", "-1", "-1000"),
            ("1000", "-1", "999"),
            ("0", "0", "0"),
        ];
        for (a, b, sum) in cases {
            assert_eq!(&big(a) + &big(b), big(sum), "{a} + {b}");
            assert_eq!(&big(sum) - &big(b), big(a), "{sum} - {b}");
        }
        assert_eq!(-big("0"), big("0"));
        assert_eq!((-big("12")).as_str(), "-12");
    }

    #[test]
    fn order_and_conversion() {
        let mut values: Vec<BigInt> = ["10", "-2", "0", "-10", "9", "100"]
            .into_iter()
            .map(big)
            .collect();
        values.sort();
        let sorted: Vec<_> = values.iter().map(BigInt::as_str).collect();
        assert_eq!(sorted, ["-10", "-2", "0", "9", "10", "100"]);
        assert_eq!(i64::try_from(&big("-9223372036854775808")), Ok(i64::MIN));
        assert!(i64::try_from(&big("9223372036854775808")).is_err());
        assert_eq!(BigInt::from(i64::MIN).as_str(), "-9223372036854775808");
        assert_eq!(format!("{:?}", big("-3")), "-3n");
    }
}
