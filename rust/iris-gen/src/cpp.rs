//! The C++ backend: builder programs that call `<iris/build.hpp>`, and
//! headers of `constexpr` handles for `<iris/handle.hpp>`.
//!
//! The output is what clang-format writes in the LLVM style of
//! `cpp/.clang-format`, without clang-format: every statement is kept to the
//! few layouts whose formatting is plain, a part that would not fit moves
//! into an `auto` first, and a line that still does not fit stands between
//! `// clang-format off` and `// clang-format on`.
mod builder;
mod expr;
mod layout;
mod names;
mod view;

pub(crate) use builder::builder_program;
pub(crate) use names::handle_names;
pub(crate) use view::view_header;

use crate::program::{Cell, Value};
use crate::view::HandleSpec;

/// clang-format's `ColumnLimit` in the LLVM style.
const LINE_WIDTH: usize = 80;
/// One level of indentation.
const TAB: usize = 2;
/// clang-format's `ContinuationIndentWidth` in the LLVM style.
const CONTINUATION: usize = 4;

/// A string as a C++ literal, in ASCII.
///
/// clang-format measures a line in columns, and only ASCII has a width that
/// is its length, so every other byte is a three-digit octal escape, which no
/// following digit can extend. A string with a NUL is a `std::string_view`
/// literal, which keeps it whole.
fn quoted(text: &str) -> String {
    let mut literal = String::with_capacity(text.len() + 4);
    literal.push('"');
    for byte in text.bytes() {
        match byte {
            b'\\' => literal.push_str("\\\\"),
            b'"' => literal.push_str("\\\""),
            b'\n' => literal.push_str("\\n"),
            b'\r' => literal.push_str("\\r"),
            b'\t' => literal.push_str("\\t"),
            b' '..=b'~' => literal.push(char::from(byte)),
            _ => literal.push_str(&format!("\\{byte:03o}")),
        }
    }
    literal.push('"');
    if text.contains('\0') {
        literal.push_str("sv");
    }
    literal
}

/// The value type of a handle, as `iris::build` spells it; `qualified`
/// spells it from outside the namespace, as a view does.
fn value_type(value: Value, qualified: bool) -> String {
    let iris = if qualified { "iris::" } else { "" };
    match value {
        Value::Int => "std::int64_t".into(),
        Value::BigInt => format!("{iris}BigInt"),
        Value::Float => "double".into(),
        Value::Bool => "bool".into(),
        Value::Str => "std::string".into(),
        Value::Record => format!("{iris}Record"),
        Value::Matrix(Cell::Int) => format!("{iris}Matrix<std::int64_t>"),
        Value::Matrix(Cell::Float) => format!("{iris}Matrix<double>"),
        Value::Matrix(Cell::BigInt) => format!("{iris}Matrix<{iris}BigInt>"),
        Value::Dyn => format!("{iris}Dynamic"),
    }
}

/// The depth of a handle as a template argument.
fn depth_argument(depth: Option<usize>, qualified: bool) -> String {
    match depth {
        Some(depth) => depth.to_string(),
        None if qualified => "iris::dynamic_depth".into(),
        None => "dynamic_depth".into(),
    }
}

/// The `Field` type of a handle, leaving out the defaults `0` and
/// `Presence::Required`.
fn handle_type(spec: &HandleSpec, qualified: bool) -> String {
    let iris = if qualified { "iris::" } else { "" };
    let value = value_type(spec.value, qualified);
    let depth = depth_argument(spec.depth, qualified);
    match (spec.depth, spec.maybe) {
        (Some(0), false) => format!("{iris}Field<{value}>"),
        (_, false) => format!("{iris}Field<{value}, {depth}>"),
        (_, true) => format!("{iris}Field<{value}, {depth}, {iris}Presence::Maybe>"),
    }
}

/// The standard headers whose names `text` uses, in clang-format's order.
fn standard_headers(text: &str) -> Vec<&'static str> {
    let mut headers = Vec::new();
    for (header, names) in [
        ("cstdint", &["std::int64_t"][..]),
        ("exception", &["std::exception"]),
        ("iostream", &["std::cout", "std::cerr"]),
        ("string", &["std::string>", "std::string,"]),
        ("string_view", &["\"sv"]),
        ("tuple", &["std::tuple", "std::get<"]),
        ("utility", &["std::pair", "std::move"]),
    ] {
        if names.iter().any(|name| text.contains(name)) {
            headers.push(header);
        }
    }
    headers
}
