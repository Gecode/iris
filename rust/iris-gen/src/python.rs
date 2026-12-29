//! The Python backend: builder programs that call `gecode_iris.build`, and
//! view modules of typed handles.
//!
//! The output is what `ruff format` writes, without ruff: a statement keeps
//! to one line of at most [`LINE_WIDTH`] columns, with wide parts moved into
//! variables first, and the few constructs that must break, such as long
//! handle types, are laid out by [`Doc`] as ruff lays them out.
mod builder;
mod expr;
mod names;
pub(crate) mod view;

pub(crate) use builder::builder_program;

use crate::ViewError;
use crate::program::{Cell, Value};
use crate::view::HandleSpec;
use std::collections::HashMap;

/// ruff's default `line-length`.
const LINE_WIDTH: usize = 88;
/// The columns of one indentation level.
const TAB: usize = 4;

/// A Python string literal of `text`, with ruff's choice of quotes and only
/// ASCII characters.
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
            _ if character == quote => {
                literal.push('\\');
                literal.push(character);
            }
            ' '..='~' => literal.push(character),
            _ => {
                let code = u32::from(character);
                let escape = if code < 0x100 {
                    format!("\\x{code:02x}")
                } else if code < 0x1_0000 {
                    format!("\\u{code:04x}")
                } else {
                    format!("\\U{code:08x}")
                };
                literal.push_str(&escape);
            }
        }
    }
    literal.push(quote);
    literal
}

/// The names that the generated code keeps for itself: the module aliases of
/// `gecode_iris.build` and `gecode_iris`, which a builder program's and a
/// view module's handles sit beside. Both outputs keep both, so a spec's
/// handles have the same names in each.
const RESERVED_HANDLES: &[&str] = &["ib", "iris"];

/// The identifier of each handle: its result path joined with `_`, in snake
/// case, with a `_` after a name that Python has. Two paths with one
/// identifier, or a path whose identifier is reserved, are an error that
/// names both, rather than a suffix that would depend on the order of
/// declaration.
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

/// The module whose handle classes a handle type names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Handles {
    /// `gecode_iris.build`, as `ib`: handles that are also expressions, for
    /// builder programs.
    Builder,
    /// `gecode_iris`, as `iris`: the data API's handles, for views and the
    /// fields that a builder program declares by their paths.
    Data,
}

impl Handles {
    /// The module alias.
    fn alias(self) -> &'static str {
        match self {
            Handles::Builder => "ib",
            Handles::Data => "iris",
        }
    }
}

/// The handle class of `value`, without its module alias, and for a record
/// or a matrix the view class that one value reads as, which the alias
/// prefixes too; a scalar reads as the plain type of `scalar_type`.
fn handle_class(value: Value) -> (&'static str, Option<&'static str>) {
    match value {
        Value::Int => ("IntField", None),
        Value::BigInt => ("BigIntField", None),
        Value::Float => ("FloatField", None),
        Value::Bool => ("BoolField", None),
        Value::Str => ("StrField", None),
        Value::Record => ("RecordField", Some("Record")),
        Value::Matrix(Cell::Float) => ("MatrixField", Some("Matrix[float]")),
        Value::Matrix(_) => ("MatrixField", Some("Matrix[int]")),
        Value::Dyn => ("DynField", None),
    }
}

/// The Python type of one value of a scalar handle class.
fn scalar_type(value: Value) -> &'static str {
    match value {
        Value::Float => "float",
        Value::Bool => "bool",
        Value::Str => "str",
        _ => "int",
    }
}

/// The handle type of a value at `depth` arrays, `None` when the depth is
/// not static, with the classes of `handles`:
/// `iris.IntField[list[int | None] | None]` for a possibly absent int below
/// one array, and `iris.DynField` for a value of no static type.
fn handle_type(value: Value, depth: Option<usize>, maybe: bool, handles: Handles) -> Doc {
    let alias = handles.alias();
    let (class, view) = handle_class(value);
    let Some(depth) = depth.filter(|_| value != Value::Dyn) else {
        return Doc::Atom(format!("{alias}.DynField"));
    };
    let leaf = view.map_or_else(
        || scalar_type(value).to_owned(),
        |view| format!("{alias}.{view}"),
    );
    let wrap = |doc: Doc| {
        if maybe {
            Doc::Union(vec![doc, Doc::Atom("None".into())])
        } else {
            doc
        }
    };
    let mut doc = wrap(Doc::Atom(leaf));
    for _ in 0..depth {
        doc = wrap(Doc::Subscript("list".into(), Box::new(doc)));
    }
    Doc::Subscript(format!("{alias}.{class}"), Box::new(doc))
}

/// The class of an expression of `value` in `gecode_iris.build`. A matrix is
/// an expression whose type is left to the reader spec.
fn expr_type(value: Value) -> Doc {
    let class = match value {
        Value::Int => "IntExpr",
        Value::BigInt => "BigIntExpr",
        Value::Float => "FloatExpr",
        Value::Bool => "BoolExpr",
        Value::Str => "StrExpr",
        Value::Record => "RecordExpr",
        Value::Matrix(_) | Value::Dyn => "DynExpr",
    };
    Doc::Atom(format!("ib.{class}"))
}

/// The class of a named reader of `value` that adds `arrays` arrays:
/// `ib.DynReader` for more than two arrays or a value that no reader class
/// names.
fn reader_type(value: Value, arrays: usize) -> Doc {
    let reader = match value {
        Value::Int => "ib.IntReader",
        Value::BigInt => "ib.BigIntReader",
        Value::Float => "ib.FloatReader",
        Value::Str => "ib.StrReader",
        Value::Record => "ib.RecordReader",
        Value::Matrix(Cell::Float) => "ib.MatrixReader[float]",
        Value::Matrix(_) => "ib.MatrixReader[int]",
        Value::Bool | Value::Dyn => return Doc::Atom("ib.DynReader".into()),
    };
    Doc::Atom(match arrays {
        0 => reader.into(),
        1 | 2 => format!("ib.Array{arrays}[{reader}]"),
        _ => "ib.DynReader".into(),
    })
}

/// The handle type of `spec`, with the classes of `handles`.
fn spec_type(spec: &HandleSpec, handles: Handles) -> Doc {
    handle_type(spec.value, spec.depth, spec.maybe, handles)
}

/// `iris.declared(("a", "b"), T)` for the handle of `spec`: a handle of the
/// data API, which no builder made.
fn declared(spec: &HandleSpec) -> Doc {
    let path = spec
        .path
        .iter()
        .map(|part| Doc::Atom(quoted(part)))
        .collect();
    Doc::Call(
        "iris.declared".into(),
        vec![Doc::Tuple(path), spec_type(spec, Handles::Data)],
    )
}

/// A Python expression as ruff breaks it over lines.
#[derive(Debug, Clone)]
enum Doc {
    /// Text that never breaks.
    Atom(String),
    /// `callee(arguments)`.
    Call(String, Vec<Doc>),
    /// A tuple display, with the comma of one item.
    Tuple(Vec<Doc>),
    /// A dict display of keys and values.
    Dict(Vec<(Doc, Doc)>),
    /// `head[inner]`.
    Subscript(String, Box<Doc>),
    /// `tuple[items]`, the type of several values.
    Types(Vec<Doc>),
    /// `a | b`, only inside brackets.
    Union(Vec<Doc>),
    /// `name=value`, a keyword argument.
    Keyword(String, Box<Doc>),
}

impl Doc {
    /// The text on one line.
    fn flat(&self) -> String {
        match self {
            Doc::Atom(text) => text.clone(),
            Doc::Call(callee, arguments) => format!("{callee}({})", joined(arguments)),
            Doc::Tuple(items) if items.len() == 1 => format!("({},)", items[0].flat()),
            Doc::Tuple(items) => format!("({})", joined(items)),
            Doc::Dict(items) => {
                let items: Vec<String> = items
                    .iter()
                    .map(|(key, value)| format!("{}: {}", key.flat(), value.flat()))
                    .collect();
                format!("{{{}}}", items.join(", "))
            }
            Doc::Subscript(head, inner) => format!("{head}[{}]", inner.flat()),
            Doc::Types(items) => format!("tuple[{}]", joined(items)),
            Doc::Union(items) => items.iter().map(Doc::flat).collect::<Vec<_>>().join(" | "),
            Doc::Keyword(name, value) if name.is_empty() || name.ends_with(' ') => {
                format!("{name}{}", value.flat())
            }
            Doc::Keyword(name, value) => format!("{name}={}", value.flat()),
        }
    }

    /// The lines of `head`, the doc and `tail` at `indent`, as ruff lays
    /// them out: on one line when that fits, and otherwise split at the
    /// doc's outer brackets, its items on one line when they fit there and
    /// one to a line, each with a comma, when they do not.
    fn lines(&self, indent: usize, head: &str, tail: &str) -> Vec<(usize, String)> {
        let flat = format!("{head}{}{tail}", self.flat());
        if indent * TAB + flat.len() <= LINE_WIDTH {
            return vec![(indent, flat)];
        }
        let bracketed = |open: &str, items: Vec<Doc>, body: bool, close: &str| {
            let mut lines = vec![(indent, format!("{head}{open}"))];
            let inner = indent + 1;
            if items.len() == 1 && body {
                lines.extend(items[0].lines(inner, "", ""));
            } else if body && inner * TAB + joined(&items).len() <= LINE_WIDTH {
                lines.push((inner, joined(&items)));
            } else {
                for item in &items {
                    lines.extend(item.lines(inner, "", ","));
                }
            }
            lines.push((indent, format!("{close}{tail}")));
            lines
        };
        match self {
            Doc::Atom(_) => vec![(indent, flat)],
            Doc::Call(callee, arguments) => {
                bracketed(&format!("{callee}("), arguments.clone(), true, ")")
            }
            Doc::Tuple(items) => bracketed("(", items.clone(), false, ")"),
            Doc::Dict(items) => {
                let items = items
                    .iter()
                    .map(|(key, value)| {
                        Doc::Keyword(format!("{}: ", key.flat()), Box::new(value.clone()))
                    })
                    .collect();
                bracketed("{", items, false, "}")
            }
            Doc::Subscript(name, inner) => {
                bracketed(&format!("{name}["), vec![(**inner).clone()], true, "]")
            }
            // The comma after the last item keeps the items one to a line.
            Doc::Types(items) => bracketed("tuple[", items.clone(), false, "]"),
            Doc::Union(items) => {
                let mut lines = items[0].lines(indent, head, "");
                for (index, item) in items.iter().enumerate().skip(1) {
                    let tail = if index + 1 == items.len() { tail } else { "" };
                    lines.extend(item.lines(indent, "| ", tail));
                }
                lines
            }
            Doc::Keyword(name, value) if name.ends_with(' ') => {
                value.statement_lines(indent, &format!("{head}{name}"), tail)
            }
            Doc::Keyword(name, value) => {
                let separator = if name.is_empty() { "" } else { "=" };
                value.lines(indent, &format!("{head}{name}{separator}"), tail)
            }
        }
    }
}

impl Doc {
    /// The lines of the value of a statement whose text before it is
    /// `head`, such as `x = ` or `x: `, as ruff lays them out: split at the
    /// value's own brackets, unless the line with the opening bracket is too
    /// wide and the value fits in parentheses of its own.
    fn statement_lines(&self, indent: usize, head: &str, tail: &str) -> Vec<(usize, String)> {
        let own = self.lines(indent, head, tail);
        let fits = |(level, text): &(usize, String)| level * TAB + text.len() <= LINE_WIDTH;
        if matches!(self, Doc::Atom(_) | Doc::Union(_)) || fits(&own[0]) {
            return own;
        }
        let mut parenthesized = vec![(indent, format!("{head}("))];
        parenthesized.extend(self.lines(indent + 1, "", ""));
        parenthesized.push((indent, format!("){tail}")));
        // ruff measures a line that ends with a tuple of one item, such as
        // `("a",),`, one column wider than it prints.
        let fits_inside = |(level, text): &(usize, String)| {
            let single = text.trim_end_matches(',').ends_with(",)");
            level * TAB + text.len() + usize::from(single) <= LINE_WIDTH
        };
        if parenthesized.iter().all(fits_inside) {
            parenthesized
        } else {
            own
        }
    }
}

fn joined(items: &[Doc]) -> String {
    items.iter().map(Doc::flat).collect::<Vec<_>>().join(", ")
}

/// `lines` as text, with four spaces to a level.
fn indented(lines: &[(usize, String)]) -> String {
    let mut text = String::new();
    for (indent, line) in lines {
        if !line.is_empty() {
            text.push_str(&" ".repeat(indent * TAB));
            text.push_str(line);
        }
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_as_ruff_does() {
        assert_eq!(quoted("a\"b"), "'a\"b'");
        assert_eq!(quoted("a'b"), "\"a'b\"");
        assert_eq!(quoted("é\\"), "\"\\xe9\\\\\"");
    }

    #[test]
    fn handle_types_nest_lists_and_absence() {
        let doc = handle_type(Value::Int, Some(1), true, Handles::Builder);
        assert_eq!(doc.flat(), "ib.IntField[list[int | None] | None]");
        assert_eq!(
            handle_type(Value::Dyn, Some(1), true, Handles::Builder).flat(),
            "ib.DynField"
        );
        assert_eq!(
            handle_type(
                Value::Matrix(Cell::BigInt),
                Some(0),
                false,
                Handles::Builder
            )
            .flat(),
            "ib.MatrixField[ib.Matrix[int]]"
        );
    }

    #[test]
    fn data_handle_types_name_the_data_api() {
        let doc = handle_type(Value::Record, Some(1), false, Handles::Data);
        assert_eq!(doc.flat(), "iris.RecordField[list[iris.Record]]");
        assert_eq!(
            handle_type(Value::Matrix(Cell::Float), Some(0), true, Handles::Data).flat(),
            "iris.MatrixField[iris.Matrix[float] | None]"
        );
        assert_eq!(
            handle_type(Value::Bool, None, false, Handles::Data).flat(),
            "iris.DynField"
        );
    }
}
