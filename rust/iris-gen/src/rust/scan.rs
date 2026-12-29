//! Scans of generated Rust text, outside its strings: the names of the
//! builder API it uses, for its `use`, and the float literals that clippy
//! takes for mathematical constants.
use super::LINE_WIDTH;
use std::collections::BTreeSet;

const TAB: usize = 4;

/// The builder API, which no variable may shadow.
pub(super) const API: &[&str] = &[
    "big",
    "bigint",
    "bigint_range",
    "ceil",
    "chars",
    "chars_of",
    "decimal",
    "discard_capture",
    "distinct",
    "eof",
    "flatten",
    "float",
    "float_range",
    "floor",
    "int",
    "layouts",
    "library",
    "lit",
    "matrix",
    "max",
    "min",
    "name",
    "one_of",
    "over",
    "pattern",
    "present",
    "range",
    "raw",
    "rest",
    "round",
    "size",
    "sum",
    "ty",
    "until",
    "word",
];

/// The types and traits a program may import.
const TYPES: &[&str] = &[
    "BigInt",
    "Bool",
    "D0",
    "D1",
    "D2",
    "D3",
    "D4",
    "D5",
    "D6",
    "D7",
    "D8",
    "Dyn",
    "DynDepth",
    "ExprExt",
    "Field",
    "Float",
    "Int",
    "Matrix",
    "Maybe",
    "Packing",
    "Record",
    "Required",
    "SpecBuilder",
    "Str",
];

/// The `use` of the names of `gecode_iris::{module}` that `code` names,
/// outside its strings: `build` for a builder program, `handle` for a view,
/// which needs only the data API.
pub(super) fn imports(code: &str, module: &str) -> String {
    let mut words = BTreeSet::new();
    let mut word = String::new();
    let mut chars = code.char_indices().peekable();
    let mut method = false;
    // Where the `.` before the current method name is.
    let mut dot = 0;
    while let Some((at, character)) = chars.next() {
        if character == '"' {
            while let Some((_, inner)) = chars.next() {
                match inner {
                    '\\' => {
                        chars.next();
                    }
                    '"' => break,
                    _ => {}
                }
            }
            continue;
        }
        if character.is_ascii_alphanumeric() || character == '_' {
            word.push(character);
            continue;
        }
        if !word.is_empty() {
            if TYPES.contains(&word.as_str()) || !method && character != ':' {
                words.insert(std::mem::take(&mut word));
            } else if method {
                if [
                    "lt", "le", "gt", "ge", "eq", "ne", "is", "get", "member", "at",
                ]
                .contains(&word.as_str())
                    && character == '('
                    && !bounds_a_decimal(&code[..dot])
                {
                    words.insert("ExprExt".to_owned());
                }
                word.clear();
            } else {
                word.clear();
            }
        }
        // A range's `..` or `..=` names no method.
        method = character == '.'
            && !code[..at].ends_with('.')
            && chars.peek().is_none_or(|(_, next)| *next != '.');
        if method {
            dot = at;
        }
    }
    let mut names: Vec<&str> = TYPES
        .iter()
        .chain(API)
        .copied()
        .filter(|name| *name != "pattern" && words.contains(*name))
        .collect();
    // `pattern` is imported for its macro, not for a method of that name.
    if code.contains("pattern!(") {
        names.push("pattern");
    }
    // rustfmt sorts types before functions.
    names.sort_by_key(|name| (!name.starts_with(|c: char| c.is_ascii_uppercase()), *name));
    if let [name] = names.as_slice() {
        return format!("use gecode_iris::{module}::{name};\n");
    }
    let one_line = format!("use gecode_iris::{module}::{{{}}};\n", names.join(", "));
    // rustfmt keeps a use of 98 columns at most on one line.
    if one_line.len() < LINE_WIDTH {
        return one_line;
    }
    let mut text = format!("use gecode_iris::{module}::{{\n");
    let mut line = String::new();
    let last = names.len() - 1;
    for (index, name) in names.into_iter().enumerate() {
        // rustfmt keeps a column free after each line of imports but the last.
        let after = if index == last { 1 } else { 2 };
        if !line.is_empty() && TAB + line.len() + name.len() + after > LINE_WIDTH {
            text.push_str(&format!("    {}\n", line.trim_end()));
            line.clear();
        }
        line.push_str(name);
        line.push_str(", ");
    }
    text.push_str(&format!("    {}\n}};\n", line.trim_end()));
    text
}

/// Whether `receiver` ends with `decimal(PLACES)`, whose comparison methods
/// bound the reader rather than compare expressions.
fn bounds_a_decimal(receiver: &str) -> bool {
    let Some(call) = receiver.trim_end().strip_suffix(')') else {
        return false;
    };
    let Some((before, places)) = call.rsplit_once("decimal(") else {
        return false;
    };
    !places.is_empty()
        && places.chars().all(|character| character.is_ascii_digit())
        && !before
            .ends_with(|character: char| character.is_ascii_alphanumeric() || character == '_')
}

/// Whether `body` writes, outside its strings, a float literal that clippy's
/// `approx_constant` takes for a constant of `std::f64::consts`.
pub(super) fn body_has_math_constant(body: &str) -> bool {
    use std::f64::consts as c;
    const CONSTANTS: &[f64] = &[
        c::E,
        c::FRAC_1_PI,
        c::FRAC_1_SQRT_2,
        c::FRAC_2_PI,
        c::FRAC_2_SQRT_PI,
        c::FRAC_PI_2,
        c::FRAC_PI_3,
        c::FRAC_PI_4,
        c::FRAC_PI_6,
        c::FRAC_PI_8,
        c::LN_2,
        c::LN_10,
        c::LOG2_10,
        c::LOG2_E,
        c::LOG10_2,
        c::LOG10_E,
        c::PI,
        c::SQRT_2,
        c::TAU,
    ];
    let mut chars = body.chars().peekable();
    let mut number = String::new();
    let mut after_word = false;
    let near = |number: &str| {
        number.contains('.')
            && number.parse::<f64>().is_ok_and(|value| {
                CONSTANTS
                    .iter()
                    .any(|constant| (value - constant).abs() < 0.01)
            })
    };
    while let Some(character) = chars.next() {
        if character == '"' {
            while let Some(inner) = chars.next() {
                match inner {
                    '\\' => {
                        chars.next();
                    }
                    '"' => break,
                    _ => {}
                }
            }
            continue;
        }
        let digit = character.is_ascii_digit() && !after_word;
        if digit || !number.is_empty() && (character.is_ascii_digit() || character == '.') {
            number.push(character);
            continue;
        }
        if near(&number) {
            return true;
        }
        number.clear();
        after_word = character.is_ascii_alphanumeric() || character == '_';
    }
    near(&number)
}
