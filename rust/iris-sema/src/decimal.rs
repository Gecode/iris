//! Exact decimal text as an int in units of 10 to the power `-places`, as
//! a `decimal places p` reader converts input and its default.

/// Why decimal text has no value in a reader's units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimalError {
    /// Not an optional sign, digits, and optionally a point and digits.
    Spelling,
    /// A nonzero digit beyond the reader's places.
    Places,
    /// Outside the signed 64-bit range in the reader's units.
    Range,
}

/// The int in units of 10 to the power `-places` that `text` spells exactly:
/// an optional sign, digits, and optionally a point and digits. Only
/// trailing zeros may exceed the places.
pub fn decimal_units(text: &str, places: u8) -> Result<i64, DecimalError> {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if !is_decimal_spelling(unsigned) {
        return Err(DecimalError::Spelling);
    }
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let places = usize::from(places);
    let (kept, dropped) = fraction.split_at(fraction.len().min(places));
    if dropped.bytes().any(|digit| digit != b'0') {
        return Err(DecimalError::Places);
    }
    let mut magnitude: i128 = 0;
    let padding = std::iter::repeat_n(b'0', places - kept.len());
    for digit in whole.bytes().chain(kept.bytes()).chain(padding) {
        magnitude = magnitude * 10 + i128::from(digit - b'0');
        if magnitude > i128::from(i64::MAX) + 1 {
            return Err(DecimalError::Range);
        }
    }
    let value = if text.starts_with('-') {
        -magnitude
    } else {
        magnitude
    };
    i64::try_from(value).map_err(|_| DecimalError::Range)
}

/// Whether the unsigned `text` is digits, optionally followed by a point and
/// digits.
pub fn is_decimal_spelling(text: &str) -> bool {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    match text.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(text),
    }
}

#[cfg(test)]
mod tests {
    use super::{DecimalError, decimal_units};

    #[test]
    fn converts_exactly_in_the_reader_units() {
        assert_eq!(decimal_units("36.6", 1), Ok(366));
        assert_eq!(decimal_units("36.60", 1), Ok(366));
        assert_eq!(decimal_units("36", 1), Ok(360));
        assert_eq!(decimal_units("-0.5", 2), Ok(-50));
        assert_eq!(decimal_units("36.65", 1), Err(DecimalError::Places));
        assert_eq!(decimal_units("1e3", 0), Err(DecimalError::Spelling));
        assert_eq!(decimal_units("-9223372036854775808", 0), Ok(i64::MIN));
        assert_eq!(
            decimal_units("9223372036854775808", 0),
            Err(DecimalError::Range)
        );
    }
}
