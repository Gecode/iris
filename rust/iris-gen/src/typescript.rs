//! The TypeScript backend: builder programs that call `gecode-iris/build`,
//! and views of `Handle` object literals, written as oxfmt writes them.
mod builder;
mod expr;
mod names;
mod view;

pub(crate) use builder::builder_program;
pub(crate) use view::view_module;

use crate::ViewError;
use crate::program::{Cell, Value};
use crate::view::HandleSpec;
use std::collections::HashMap;

/// A string as a TypeScript literal, in ASCII.
///
/// oxfmt uses double quotes unless the text has more of them than single
/// quotes, and keeps escapes otherwise as written, so everything outside
/// printable ASCII is a `\u` escape of its UTF-16 units.
fn quoted(text: &str) -> String {
    let doubles = text.matches('"').count();
    let singles = text.matches('\'').count();
    let quote = if doubles > singles { '\'' } else { '"' };
    let mut literal = String::with_capacity(text.len() + 2);
    literal.push(quote);
    for character in text.chars() {
        match character {
            '\\' => literal.push_str("\\\\"),
            '\n' => literal.push_str("\\n"),
            '\r' => literal.push_str("\\r"),
            '\t' => literal.push_str("\\t"),
            character if character == quote => {
                literal.push('\\');
                literal.push(character);
            }
            ' '..='~' => literal.push(character),
            _ => push_units(&mut literal, character),
        }
    }
    literal.push(quote);
    literal
}

/// `\uXXXX` escapes of the UTF-16 units of `character`.
fn push_units(literal: &mut String, character: char) {
    let mut units = [0; 2];
    for unit in character.encode_utf16(&mut units) {
        literal.push_str(&format!("\\u{unit:04x}"));
    }
}

/// The value type that a `Handle` names.
fn value_type(value: Value) -> &'static str {
    match value {
        Value::Int => "int",
        Value::BigInt => "bigint",
        Value::Float => "float",
        Value::Bool => "bool",
        Value::Str => "string",
        Value::Record => "record",
        Value::Matrix(Cell::Int) => "intMatrix",
        Value::Matrix(Cell::Float) => "floatMatrix",
        Value::Matrix(Cell::BigInt) => "bigintMatrix",
        Value::Dyn => "dyn",
    }
}

/// The value type, depth and presence of a handle, as TypeScript writes
/// them: a depth that is not static is `null`.
fn handle_parts(spec: &HandleSpec) -> (&'static str, String, &'static str) {
    let depth = spec
        .depth
        .map_or_else(|| "null".to_owned(), |depth| depth.to_string());
    let presence = if spec.maybe { "maybe" } else { "required" };
    (value_type(spec.value), depth, presence)
}

/// The type arguments of a handle's type, one per line at `indent` as oxfmt
/// breaks them, without a trailing comma.
fn type_argument_lines(spec: &HandleSpec, indent: &str) -> String {
    let (value, depth, presence) = handle_parts(spec);
    let arguments = [quoted(value), depth, quoted(presence)];
    let lines: Vec<String> = arguments
        .iter()
        .map(|argument| format!("{indent}{argument}"))
        .collect();
    lines.join(",\n")
}

/// The name that a module namespace must not export: a namespace with
/// `then` looks like a promise to `await import(...)`.
const RESERVED_HANDLES: &[&str] = &["then"];

/// The name of each handle: its result path joined with `_`, as the spec
/// spells it. Two paths with one name, or a reserved name, are an error
/// that names both, rather than a suffix that would depend on the order of
/// declaration.
pub(crate) fn handle_names(specs: &[HandleSpec]) -> Result<Vec<String>, ViewError> {
    let mut owners: HashMap<&str, &HandleSpec> = HashMap::new();
    let mut names = Vec::with_capacity(specs.len());
    for spec in specs {
        let clash = |other: Option<&HandleSpec>| ViewError::HandleName {
            identifier: spec.name.clone(),
            path: spec.path.join("."),
            other: other.map(|other| other.path.join(".")),
        };
        if RESERVED_HANDLES.contains(&spec.name.as_str()) {
            return Err(clash(None));
        }
        if let Some(other) = owners.get(spec.name.as_str()) {
            return Err(clash(Some(other)));
        }
        owners.insert(&spec.name, spec);
        names.push(spec.name.clone());
    }
    Ok(names)
}
