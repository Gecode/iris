//! The Java backend: builder programs that call `dev.gecode.iris.build`, and
//! views of handle constants, written as google-java-format writes them.
mod builder;
mod layout;
mod names;
mod view;

pub(crate) use builder::builder_program;
pub(crate) use names::handle_names;
pub(crate) use view::view_class;

use crate::jvm::{self, DEEPEST_PLAIN, HandleType, Purpose};
use crate::program::Value;
use layout::Node;
use std::collections::BTreeSet;

/// A string as a Java literal.
fn quoted(text: &str) -> String {
    jvm::quoted(text, &[])
}

/// The type of one value: its package or enclosing class, and its name.
fn element(handle: HandleType) -> (&'static str, &'static str) {
    match handle.value {
        Value::Int => ("java.lang.", "Long"),
        Value::BigInt => ("", "BigInteger"),
        Value::Float => ("java.lang.", "Double"),
        Value::Bool => ("java.lang.", "Boolean"),
        Value::Str => ("java.lang.", "String"),
        Value::Record if handle.variant => ("Value.", "VariantValue"),
        Value::Record => ("Value.", "RecordValue"),
        Value::Matrix(_) => ("Value.", "MatrixValue"),
        Value::Dyn => ("", "Values"),
    }
}

/// The Java type of a handle. The types of `java.lang` are qualified in a
/// view, whose package may have a class with such a name.
fn java_type(handle: HandleType, purpose: Purpose) -> String {
    let class = handle.class(purpose);
    if handle.value == Value::Dyn && purpose == Purpose::Builder {
        return class.to_owned();
    }
    if handle.value == Value::Dyn || handle.depth > DEEPEST_PLAIN {
        return format!("{class}<Values>");
    }
    let (scope, name) = element(handle);
    let scope = if scope == "java.lang." && purpose == Purpose::Builder {
        ""
    } else {
        scope
    };
    let primitive = match handle.value {
        Value::Int => Some("long[]"),
        Value::Float => Some("double[]"),
        _ => None,
    };
    let (mut text, lists) = match primitive {
        Some(array) if handle.depth > 0 && !handle.nullable_elements() => {
            let array = if handle.wrapped() && handle.depth == 1 {
                array.replace("[]", " @Nullable []")
            } else {
                array.to_owned()
            };
            (array, handle.depth - 1)
        }
        _ if handle.nullable_elements() || handle.wrapped() && handle.depth == 0 => {
            (format!("{scope}@Nullable {name}"), handle.depth)
        }
        _ => (format!("{scope}{name}"), handle.depth),
    };
    for list in 1..=lists {
        let nullable = handle.nullable_elements() || handle.wrapped() && list == lists;
        let nullable = if nullable { "@Nullable " } else { "" };
        text = format!("{nullable}List<{text}>");
    }
    format!("{class}<{text}>")
}

/// The call that makes the handle of `path`.
fn factory(handle: HandleType, path: &[String]) -> Node {
    let (name, depth) = handle.factory();
    let mut arguments = vec![Node::atom(quoted(&path.join(".")))];
    arguments.extend(depth.map(|depth| Node::atom(depth.to_string())));
    let call = Node::call(&name, arguments);
    if handle.wrapped() {
        Node::call("optional", vec![call])
    } else {
        call
    }
}

/// The classes that generated code can name, with their packages.
const CLASSES: &[(&str, &[&str])] = &[
    ("dev.gecode.iris", &["Field", "Value", "Values"]),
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
        ],
    ),
    ("java.math", &["BigInteger"]),
    ("java.util", &["List"]),
    ("org.jspecify.annotations", &["Nullable"]),
];

/// The imports of the classes that `code` names outside its strings, after
/// the static import of the methods that it calls.
fn imports(code: &str, purpose: Purpose) -> String {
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
    let methods = match purpose {
        Purpose::View => "Fields",
        Purpose::Builder => "build.Iris",
    };
    let mut text = format!("import static dev.gecode.iris.{methods}.*;\n\n");
    for (package, classes) in CLASSES {
        for class in classes.iter().filter(|class| words.contains(**class)) {
            text.push_str(&format!("import {package}.{class};\n"));
        }
    }
    text
}
