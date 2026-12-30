use std::fmt::{self, Write as _};

/// Append the shortest decimal that reads back as `value`: the first
/// precision, from the digits before the point or one, at which the exact
/// binary64 value rounded to nearest, ties to even, does. Neither formatting
/// nor parsing uses the locale or the host floating point rounding mode. The
/// Specification requires a decimal point and a digit after it, so `1e+300`
/// becomes `1.0e+300`.
pub(super) fn push(out: &mut String, value: f64) {
    if value.is_sign_negative() {
        out.push('-');
    }
    if value == 0.0 {
        out.push_str("0.0");
        return;
    }
    let magnitude = value.abs();
    let mut initial = 1;
    if (1.0..1e17).contains(&magnitude) {
        // These powers of ten are exactly representable as binary64. Counting
        // comparisons avoids log10's rounding error just below a power of ten.
        let mut boundary = 10.0;
        while magnitude >= boundary {
            initial += 1;
            boundary *= 10.0;
        }
    }
    // No decimal shorter than Rust's reads back as `value`. Below a power of
    // two, its digits can be other than those of the rounded value, which
    // then needs one more.
    let shortest = Decimal::of(format_args!("{magnitude:e}")).precision();
    for precision in initial.max(shortest)..=17 {
        let rounded = Decimal::of(format_args!("{:.*e}", precision - 1, magnitude));
        if precision == 17
            || rounded
                .text()
                .parse::<f64>()
                .expect("formatted finite decimal")
                == magnitude
        {
            notation(out, rounded.text(), precision);
            return;
        }
    }
    unreachable!("precision search always selects its 17-digit decimal")
}

/// A formatted decimal of at most 17 digits, such as `1.25e-300`.
struct Decimal {
    bytes: [u8; 32],
    len: usize,
}
impl Decimal {
    fn of(decimal: fmt::Arguments<'_>) -> Self {
        let mut text = Self {
            bytes: [0; 32],
            len: 0,
        };
        text.write_fmt(decimal).expect("a decimal fits");
        text
    }
    fn text(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).expect("a decimal is ASCII")
    }
    /// The number of its digits before the exponent.
    fn precision(&self) -> usize {
        self.text()
            .bytes()
            .take_while(|byte| *byte != b'e')
            .filter(u8::is_ascii_digit)
            .count()
    }
}
impl fmt::Write for Decimal {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.len + text.len();
        self.bytes
            .get_mut(self.len..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

fn notation(out: &mut String, rounded: &str, precision: usize) {
    let (mantissa, exponent) = rounded.split_once('e').expect("scientific formatting");
    let exponent: i32 = exponent.parse().expect("formatted exponent");
    // The first digit, and those after the point without their last zeros.
    let (first, rest) = mantissa.split_at(1);
    let rest = rest.trim_start_matches('.').trim_end_matches('0');
    if exponent < -4 || exponent >= precision as i32 {
        out.push_str(first);
        out.push('.');
        out.push_str(if rest.is_empty() { "0" } else { rest });
        super::push(out, format_args!("e{exponent:+03}"));
    } else if exponent < 0 {
        out.push_str("0.");
        zeros(out, (-exponent) as usize - 1);
        out.push_str(first);
        out.push_str(rest);
    } else {
        let exponent = exponent as usize;
        out.push_str(first);
        if exponent >= rest.len() {
            out.push_str(rest);
            zeros(out, exponent - rest.len());
            out.push_str(".0");
        } else {
            out.push_str(&rest[..exponent]);
            out.push('.');
            out.push_str(&rest[exponent..]);
        }
    }
}
fn zeros(out: &mut String, count: usize) {
    out.extend(std::iter::repeat_n('0', count));
}

#[cfg(test)]
mod tests {
    fn shortest(value: f64) -> String {
        let mut text = String::new();
        super::push(&mut text, value);
        text
    }

    /// The search over every precision, which the shortest digits start late.
    fn searched(value: f64) -> String {
        let magnitude = value.abs();
        let initial = match magnitude {
            1.0..1e17 => (magnitude as u64).to_string().len(),
            _ => 1,
        };
        let rounded = (initial..=17)
            .map(|precision| format!("{:.*e}", precision - 1, magnitude))
            .find(|text| text.parse() == Ok(magnitude))
            .unwrap();
        let precision = super::Decimal::of(format_args!("{rounded}")).precision();
        let mut text = String::from(if value < 0.0 { "-" } else { "" });
        super::notation(&mut text, &rounded, precision);
        text
    }

    #[test]
    fn starts_at_the_first_precision_that_reads_back() {
        let powers = (0..64 * 32).map(|at| f64::from_bits(at << 52));
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        let random = std::iter::repeat_with(|| {
            state = state.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(1);
            f64::from_bits(state ^ state >> 31)
        });
        let short = (1..2000).map(|at| f64::from(at) * 0.01);
        for value in powers.chain(random.take(20_000)).chain(short) {
            if value != 0.0 && value.is_finite() {
                assert_eq!(shortest(value), searched(value), "{value:e}");
            }
        }
    }

    #[test]
    fn float_precision_gap_and_boundaries() {
        // All 25 positive values and their negatives in appendix C.4.
        for magnitude in (99_999_999_999_999_600u64..100_000_000_000_000_000).step_by(16) {
            for negative in [false, true] {
                let value = magnitude as f64 * if negative { -1.0 } else { 1.0 };
                assert_eq!(
                    shortest(value),
                    format!("{}{magnitude}.0", if negative { "-" } else { "" })
                );
            }
        }
        for (value, expected) in [
            (-0.0, "-0.0"),
            (0.0, "0.0"),
            (20.0, "20.0"),
            (1e16, "10000000000000000.0"),
            (1e17, "1.0e+17"),
            (1e-4, "0.0001"),
            (1e-5, "1.0e-05"),
            (-1.5e300, "-1.5e+300"),
            (2.5, "2.5"),
            (f64::from_bits(1), "5.0e-324"),
            (f64::from_bits(2), "1.0e-323"),
            (f64::MAX, "1.7976931348623157e+308"),
            (f64::MIN_POSITIVE, "2.2250738585072014e-308"),
        ] {
            assert_eq!(shortest(value), expected);
        }
    }
}
