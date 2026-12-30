//! What the Java and Kotlin backends share: the lowering of a program to the
//! calls of the builder API, the types of handles, identifiers, and the
//! layout engine of google-java-format, which ktfmt uses as well.
pub(crate) mod doc;
mod expr;
mod lowering;
pub(crate) mod names;
pub(crate) mod tree;

pub(crate) use lowering::lower;

use crate::program::{Cell, Packing, Value};
use crate::view::{HandleSpec, Records};

/// The deepest handle whose values are lists and arrays; deeper ones read
/// `Values`.
pub(crate) const DEEPEST_PLAIN: usize = 3;

/// What a program's handles are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Reading data: handles of the class `Field`, made by `Fields`.
    View,
    /// Building a reader spec: the handle classes of the builder, which are
    /// expressions too.
    Builder,
}

/// Where a successful read can leave a field absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Presence {
    Always,
    /// Absent as a whole or not at all.
    Whole,
    /// At any position, the elements of its arrays included.
    Anywhere,
}

/// The type of a handle, as its factory gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct HandleType {
    pub(crate) value: Value,
    /// Whether a record value is a variant.
    pub(crate) variant: bool,
    /// The arrays above the value; 0 for a dynamic handle.
    pub(crate) depth: usize,
    pub(crate) presence: Presence,
}

impl HandleType {
    pub(crate) const DYNAMIC: Self = Self {
        value: Value::Dyn,
        variant: false,
        depth: 0,
        presence: Presence::Always,
    };

    /// The type of a handle of the result. The builder types records and
    /// variants apart, so a field that is either is dynamic.
    pub(crate) fn of(spec: &HandleSpec) -> Self {
        match (spec.value, spec.depth, spec.records) {
            (Value::Dyn, ..) | (_, None, _) | (_, _, Some(Records::Either)) => Self::DYNAMIC,
            (value, Some(depth), records) => Self {
                value,
                variant: records == Some(Records::Variant),
                depth,
                presence: match (spec.maybe, spec.maybe_below) {
                    (_, true) => Presence::Anywhere,
                    (true, false) => Presence::Whole,
                    (false, false) => Presence::Always,
                },
            },
        }
    }

    /// The type of a handle that is not of the result, of which only is known
    /// whether it can be absent.
    pub(crate) fn detached(value: Value, variant: bool, depth: usize, maybe: bool) -> Self {
        Self {
            value,
            variant,
            depth,
            presence: match (maybe, depth) {
                (false, _) => Presence::Always,
                (true, 0) => Presence::Whole,
                (true, _) => Presence::Anywhere,
            },
        }
    }

    /// Whether the elements of the handle's arrays are nullable.
    pub(crate) fn nullable_elements(self) -> bool {
        self.presence == Presence::Anywhere
    }

    /// Whether the handle is the argument of `optional`.
    pub(crate) fn wrapped(self) -> bool {
        self.presence == Presence::Whole && self.value != Value::Dyn && self.depth <= DEEPEST_PLAIN
    }

    /// The class of the handle in a program for `purpose`.
    pub(crate) fn class(self, purpose: Purpose) -> &'static str {
        match purpose {
            Purpose::View => "Field",
            Purpose::Builder => self.names().1,
        }
    }

    /// The name that a factory of the value type starts with, and the class
    /// of the builder's handles.
    pub(crate) fn names(self) -> (&'static str, &'static str) {
        match self.value {
            Value::Int => ("int", "IntField"),
            Value::BigInt => ("bigint", "BigIntField"),
            Value::Float => ("float", "FloatField"),
            Value::Bool => ("bool", "BoolField"),
            Value::Str => ("string", "StringField"),
            Value::Record if self.variant => ("variant", "RecordField"),
            Value::Record => ("record", "RecordField"),
            Value::Matrix(Cell::Int) => ("intMatrix", "IntMatrixField"),
            Value::Matrix(Cell::Float) => ("floatMatrix", "FloatMatrixField"),
            Value::Matrix(Cell::BigInt) => ("bigintMatrix", "BigIntMatrixField"),
            Value::Dyn => ("dynamic", "DynField"),
        }
    }

    /// The factory that makes the handle, without `optional` around it, and
    /// the depth where it takes one.
    pub(crate) fn factory(self) -> (String, Option<usize>) {
        let (name, _) = self.names();
        if self.value == Value::Dyn {
            (name.to_owned(), None)
        } else if self.depth > DEEPEST_PLAIN {
            (format!("{name}N"), Some(self.depth))
        } else if self.depth == 0 {
            (format!("{name}Field"), None)
        } else if self.nullable_elements() {
            let (first, rest) = name.split_at(1);
            let first = first.to_ascii_uppercase();
            (format!("optional{first}{rest}{}", self.depth), None)
        } else {
            (format!("{name}{}", self.depth), None)
        }
    }
}

/// The factory of a parameter's handle, and the class of the handle.
pub(crate) fn param_names(value: Value) -> (&'static str, &'static str) {
    match value {
        Value::BigInt => ("bigintParam", "BigIntParam"),
        Value::Float => ("floatParam", "FloatParam"),
        Value::Str => ("stringParam", "StringParam"),
        _ => ("intParam", "IntParam"),
    }
}

/// The class of the expressions of a type.
pub(crate) fn expression_class(value: Value) -> &'static str {
    match value {
        Value::Int => "IntExpr",
        Value::BigInt => "BigIntExpr",
        Value::Float => "FloatExpr",
        Value::Bool => "BoolExpr",
        Value::Str => "StringExpr",
        Value::Record => "RecordExpr",
        Value::Dyn | Value::Matrix(_) => "DynExpr",
    }
}

/// The class in `ValueKind` of a reader's values, or `None` where it is
/// open.
pub(crate) fn value_kind(value: Value) -> Option<&'static str> {
    Some(match value {
        Value::Int => "Int",
        Value::BigInt => "BigInt",
        Value::Float => "Float",
        Value::Bool => "Bool",
        Value::Str => "Text",
        Value::Record => "Record",
        Value::Matrix(Cell::Int) => "IntMatrix",
        Value::Matrix(Cell::BigInt) => "BigIntMatrix",
        Value::Matrix(Cell::Float) => "FloatMatrix",
        Value::Dyn => return None,
    })
}

/// The constant of `Layout.Packing`.
pub(crate) fn packing_name(packing: Packing) -> String {
    let (side, diagonal, by_rows) = match packing {
        Packing::Full => return "FULL".into(),
        Packing::Lower { diagonal, by_rows } => ("LOWER", diagonal, by_rows),
        Packing::Upper { diagonal, by_rows } => ("UPPER", diagonal, by_rows),
    };
    let diagonal = if diagonal { "_DIAGONAL" } else { "" };
    let order = if by_rows { "ROWS" } else { "COLUMNS" };
    format!("{side}{diagonal}_BY_{order}")
}

/// The decimal of a float that `Double.toString` gives: the shortest one that
/// reads back as the same float, except that a single digit gives way to two
/// digits closer to it. Error Prone rejects another literal of a subnormal
/// number.
pub(crate) fn float_literal(value: f64) -> String {
    let shortest = format!("{value:?}");
    let digits = shortest.split('e').next().unwrap_or_default();
    if digits.trim_start_matches('-').len() == 1 {
        let closer = format!("{value:.1e}");
        if !closer.contains(".0e") && closer.parse() == Ok(value) {
            return closer;
        }
    }
    shortest
}

/// A string as a literal in ASCII, with `escaped` as the escapes of further
/// characters.
///
/// The formatters measure a line in characters, so everything outside
/// printable ASCII is a `\u` escape of its UTF-16 units. Java reads those
/// escapes before it reads literals, so a line break, a quote and a backslash
/// have the escapes of their own.
pub(crate) fn quoted(text: &str, escaped: &[char]) -> String {
    let mut literal = String::with_capacity(text.len() + 2);
    literal.push('"');
    for character in text.chars() {
        match character {
            '\\' => literal.push_str("\\\\"),
            '"' => literal.push_str("\\\""),
            '\n' => literal.push_str("\\n"),
            '\r' => literal.push_str("\\r"),
            '\t' => literal.push_str("\\t"),
            _ if escaped.contains(&character) => literal.extend(['\\', character]),
            ' '..='~' => literal.push(character),
            _ => {
                let mut units = [0; 2];
                for unit in character.encode_utf16(&mut units) {
                    literal.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    literal.push('"');
    literal
}
