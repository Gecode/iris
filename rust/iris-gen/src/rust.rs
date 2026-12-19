mod builder;
mod expr;
mod names;
mod scan;
pub(crate) mod view;

pub(crate) use builder::builder_program;

use crate::ViewError;
use crate::program::{Cell, Value};
use crate::view::HandleSpec;
use std::collections::HashMap;

fn quoted(text: &str) -> String {
    let mut literal = String::with_capacity(text.len() + 2);
    for character in format!("{text:?}").chars() {
        if character.is_ascii() {
            literal.push(character);
        } else {
            literal.extend(character.escape_unicode());
        }
    }
    literal
}

/// The marker type of a value.
fn value_type(value: Value) -> &'static str {
    match value {
        Value::Int => "Int",
        Value::BigInt => "BigInt",
        Value::Float => "Float",
        Value::Bool => "Bool",
        Value::Str => "Str",
        Value::Record => "Record",
        Value::Matrix(Cell::Int) => "Matrix<Int>",
        Value::Matrix(Cell::Float) => "Matrix<Float>",
        Value::Matrix(Cell::BigInt) => "Matrix<BigInt>",
        Value::Dyn => "Dyn",
    }
}

/// The `Field` type of a handle, leaving out the defaults `D0` and
/// `Required`.
fn handle_type(spec: &HandleSpec) -> String {
    let value = value_type(spec.value);
    let depth = match spec.depth {
        Some(depth) => format!("D{depth}"),
        None => "DynDepth".into(),
    };
    match (depth.as_str(), spec.maybe) {
        ("D0", false) => format!("Field<{value}>"),
        (_, false) => format!("Field<{value}, {depth}>"),
        (_, true) => format!("Field<{value}, {depth}, Maybe>"),
    }
}

/// The names `iris!` gives its own members.
const RESERVED_HANDLES: &[&str] = &["spec", "root"];

/// The identifier of each handle: its result path joined with `_`, in snake
/// case, raw where it is a keyword. Two paths with one identifier, or a path
/// whose identifier is reserved, are an error that names both, rather than a
/// suffix that would depend on the order of declaration.
pub(crate) fn handle_names(specs: &[HandleSpec]) -> Result<Vec<String>, ViewError> {
    let mut owners: HashMap<String, &HandleSpec> = HashMap::new();
    let mut identifiers = Vec::with_capacity(specs.len());
    for spec in specs {
        let identifier = names::handle_identifier(&spec.name);
        let clash = |other: Option<&HandleSpec>| ViewError::HandleName {
            identifier: identifier.clone(),
            path: spec.path.join("."),
            other: other.map(|other| other.path.join(".")),
        };
        if RESERVED_HANDLES.contains(&identifier.as_str()) {
            return Err(clash(None));
        }
        if let Some(other) = owners.get(&identifier) {
            return Err(clash(Some(other)));
        }
        owners.insert(identifier.clone(), spec);
        identifiers.push(identifier);
    }
    Ok(identifiers)
}

/// rustfmt's `max_width`.
const LINE_WIDTH: usize = 100;
/// rustfmt's `array_width`: the widest items of an array kept on one line.
const ARRAY_WIDTH: usize = 60;
/// rustfmt's `short_array_element_width_threshold`.
const SHORT_ITEM: usize = 10;

/// `HEAD Field::declared(&[PATH]);` at `indent`, where `HEAD` ends with
/// `=`, as rustfmt lays it out: lines and their indents.
fn declared(head: &str, path: &[String], indent: usize) -> Vec<(usize, String)> {
    let width = |level: usize| LINE_WIDTH - 4 * level;
    let items: Vec<String> = path.iter().map(|part| quoted(part)).collect();
    let array = format!("[{}]", items.join(", "));
    let call = format!("Field::declared(&{array});");
    // rustfmt keeps one item on its line, and more while they fit in
    // `array_width` between the brackets.
    let flat = items.len() == 1 || array.len() - 2 <= ARRAY_WIDTH;
    if flat && head.len() + 1 + call.len() <= width(indent) {
        return vec![(indent, format!("{head} {call}"))];
    }
    if flat && call.len() <= width(indent + 1) {
        return vec![(indent, head.to_owned()), (indent + 1, call)];
    }
    let mut lines = Vec::new();
    let inner = if head.len() + " Field::declared(&[".len() <= width(indent) {
        lines.push((indent, format!("{head} Field::declared(&[")));
        indent + 1
    } else {
        lines.push((indent, head.to_owned()));
        lines.push((indent + 1, "Field::declared(&[".to_owned()));
        indent + 2
    };
    if items.iter().all(|item| item.len() <= SHORT_ITEM) {
        let mut line = String::new();
        for item in &items {
            if !line.is_empty() && line.len() + item.len() + 1 > width(inner) {
                lines.push((inner, line.trim_end().to_owned()));
                line.clear();
            }
            line.push_str(item);
            line.push_str(", ");
        }
        lines.push((inner, line.trim_end().to_owned()));
    } else {
        lines.extend(items.iter().map(|item| (inner, format!("{item},"))));
    }
    lines.push((inner - 1, "]);".to_owned()));
    lines
}
