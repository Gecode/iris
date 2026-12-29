/// The shortest decimal that reads back as `value`, found by a precision
/// search. Rust's precision formatting rounds the exact binary64 value to nearest,
/// ties to even; parsing does the same in the opposite direction. Neither uses
/// the locale or the host floating point rounding mode. Each attempt handles
/// at most 17 digits, and there are at most 17 attempts.
pub(super) fn format(value: f64) -> String {
    if value == 0.0 {
        return (if value.is_sign_negative() {
            "-0.0"
        } else {
            "0.0"
        })
        .into();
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
    for precision in initial..=17 {
        let rounded = format!("{:.*e}", precision - 1, magnitude);
        if precision == 17 || rounded.parse::<f64>().expect("formatted finite decimal") == magnitude
        {
            return notation(&rounded, precision, value.is_sign_negative());
        }
    }
    unreachable!("precision search always selects its 17-digit decimal")
}

fn notation(rounded: &str, precision: usize, negative: bool) -> String {
    let (mantissa, exponent) = rounded.split_once('e').expect("scientific formatting");
    let exponent: i32 = exponent.parse().expect("formatted exponent");
    let mut digits: String = mantissa.chars().filter(|&c| c != '.').collect();
    while digits.ends_with('0') {
        digits.pop();
    }
    let mut text = String::with_capacity(25);
    if negative {
        text.push('-');
    }
    if exponent < -4 || exponent >= precision as i32 {
        text.push_str(&digits[..1]);
        if digits.len() > 1 {
            text.push('.');
            text.push_str(&digits[1..]);
        }
        text.push_str(&format!("e{exponent:+03}"));
    } else {
        let point = exponent + 1;
        if point <= 0 {
            text.push_str("0.");
            text.extend(std::iter::repeat_n('0', (-point) as usize));
            text.push_str(&digits);
        } else if point as usize >= digits.len() {
            text.push_str(&digits);
            text.extend(std::iter::repeat_n('0', point as usize - digits.len()));
            text.push_str(".0");
        } else {
            text.push_str(&digits[..point as usize]);
            text.push('.');
            text.push_str(&digits[point as usize..]);
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::format as shortest;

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
            (1e17, "1e+17"),
            (1e-4, "0.0001"),
            (1e-5, "1e-05"),
            (f64::from_bits(1), "5e-324"),
            (f64::from_bits(2), "1e-323"),
            (f64::MAX, "1.7976931348623157e+308"),
            (f64::MIN_POSITIVE, "2.2250738585072014e-308"),
        ] {
            assert_eq!(shortest(value), expected);
        }
    }
}
