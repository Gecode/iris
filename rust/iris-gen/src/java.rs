//! The Java backend: builder programs that call `dev.gecode.iris.build`, and
//! views of handle constants, written as google-java-format writes them.
mod builder;
mod expr;
mod layout;
mod names;
mod view;

pub(crate) use builder::builder_program;
pub(crate) use names::handle_names;
pub(crate) use view::view_class;

use crate::program::{Cell, Value};
use crate::view::{HandleSpec, Records};
use layout::Node;
use std::collections::BTreeSet;

/// The deepest handle whose values are Java lists and arrays; deeper ones
/// read `Values`.
const DEEPEST_PLAIN: usize = 3;

/// A string as a Java literal, in ASCII.
///
/// google-java-format measures a line in characters, so everything outside
/// printable ASCII is a `\u` escape of its UTF-16 units. Java reads those
/// escapes before it reads literals, so a line break, a quote and a backslash
/// have the escapes of their own.
fn quoted(text: &str) -> String {
    let mut literal = String::with_capacity(text.len() + 2);
    literal.push('"');
    for character in text.chars() {
        match character {
            '\\' => literal.push_str("\\\\"),
            '"' => literal.push_str("\\\""),
            '\n' => literal.push_str("\\n"),
            '\r' => literal.push_str("\\r"),
            '\t' => literal.push_str("\\t"),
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

/// The type of a handle, as its factory gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct HandleType {
    value: Value,
    /// Whether a record value is a variant.
    variant: bool,
    /// The arrays above the value; 0 for a dynamic handle.
    depth: usize,
    optional: bool,
}

impl HandleType {
    const DYNAMIC: Self = Self {
        value: Value::Dyn,
        variant: false,
        depth: 0,
        optional: false,
    };

    /// The type of a handle of the result. Java types records and variants
    /// apart, so a field that is either is dynamic.
    fn of(spec: &HandleSpec) -> Self {
        match (spec.value, spec.depth, spec.records) {
            (Value::Dyn, ..) | (_, None, _) | (_, _, Some(Records::Either)) => Self::DYNAMIC,
            (value, Some(depth), records) => Self {
                value,
                variant: records == Some(Records::Variant),
                depth,
                optional: spec.maybe,
            },
        }
    }

    /// The name that a factory of the value type starts with, and the class
    /// of its handles.
    fn names(self) -> (&'static str, &'static str) {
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

    /// The type of one value: its package or enclosing class, and its name.
    fn element(self) -> (&'static str, &'static str) {
        match self.value {
            Value::Int => ("java.lang.", "Long"),
            Value::BigInt => ("", "BigInteger"),
            Value::Float => ("java.lang.", "Double"),
            Value::Bool => ("java.lang.", "Boolean"),
            Value::Str => ("java.lang.", "String"),
            Value::Record if self.variant => ("Value.", "VariantValue"),
            Value::Record => ("Value.", "RecordValue"),
            Value::Matrix(_) => ("Value.", "MatrixValue"),
            Value::Dyn => ("", "Values"),
        }
    }

    /// The Java type of the handle. The types of `java.lang` are qualified in
    /// a view, whose package may have a class with such a name.
    fn java_type(self, qualified: bool) -> String {
        let (_, class) = self.names();
        if self.value == Value::Dyn {
            return class.to_owned();
        }
        if self.depth > DEEPEST_PLAIN {
            return format!("{class}<Values>");
        }
        let (scope, name) = self.element();
        let scope = if scope == "java.lang." && !qualified {
            ""
        } else {
            scope
        };
        let primitive = match self.value {
            Value::Int => Some("long[]"),
            Value::Float => Some("double[]"),
            _ => None,
        };
        let (mut text, lists) = match primitive {
            Some(array) if self.depth > 0 && !self.optional => (array.to_owned(), self.depth - 1),
            _ if self.optional => (format!("{scope}@Nullable {name}"), self.depth),
            _ => (format!("{scope}{name}"), self.depth),
        };
        for _ in 0..lists {
            let nullable = if self.optional { "@Nullable " } else { "" };
            text = format!("{nullable}List<{text}>");
        }
        format!("{class}<{text}>")
    }

    /// The call that makes the handle of `path`.
    fn factory(self, path: &[String]) -> Node {
        let (name, _) = self.names();
        let mut arguments = vec![Node::atom(quoted(&path.join(".")))];
        let factory = if self.value == Value::Dyn {
            name.to_owned()
        } else if self.depth > DEEPEST_PLAIN {
            arguments.push(Node::atom(self.depth.to_string()));
            format!("{name}N")
        } else if self.optional {
            format!(
                "optional{}{}{}",
                name[..1].to_ascii_uppercase(),
                &name[1..],
                self.depth
            )
        } else {
            format!("{name}{}", self.depth)
        };
        Node::call(&factory, arguments)
    }
}

/// The classes that generated code can name, with their packages.
const CLASSES: &[(&str, &[&str])] = &[
    ("dev.gecode.iris", &["Value"]),
    (
        "dev.gecode.iris.build",
        &[
            "BigIntExpr",
            "BigIntField",
            "BigIntMatrixField",
            "BigIntParam",
            "BoolExpr",
            "BoolField",
            "Builder",
            "DynExpr",
            "DynField",
            "FloatExpr",
            "FloatField",
            "FloatMatrixField",
            "FloatParam",
            "IntExpr",
            "IntField",
            "IntMatrixField",
            "IntParam",
            "Layout",
            "Reader",
            "RecordExpr",
            "RecordField",
            "Scalar",
            "StringExpr",
            "StringField",
            "StringParam",
            "ValueKind",
            "Values",
        ],
    ),
    ("java.math", &["BigInteger"]),
    ("java.util", &["List"]),
    ("org.jspecify.annotations", &["Nullable"]),
];

/// The imports of the classes that `code` names outside its strings, after
/// the static import of the builder's methods.
fn imports(code: &str) -> String {
    let mut words = BTreeSet::new();
    let bytes = code.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let start = at;
        if bytes[at] == b'"' {
            at += 1;
            while bytes[at] != b'"' {
                at += if bytes[at] == b'\\' { 2 } else { 1 };
            }
            at += 1;
        } else if bytes[at].is_ascii_alphabetic() {
            while at < bytes.len() && bytes[at].is_ascii_alphanumeric() {
                at += 1;
            }
            if start == 0 || bytes[start - 1] != b'.' {
                words.insert(&code[start..at]);
            }
        } else {
            at += 1;
        }
    }
    let mut text = String::from("import static dev.gecode.iris.build.Iris.*;\n\n");
    for (package, classes) in CLASSES {
        for class in classes.iter().filter(|class| words.contains(**class)) {
            text.push_str(&format!("import {package}.{class};\n"));
        }
    }
    text
}
