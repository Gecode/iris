//! The Kotlin backend: builder programs that call
//! `dev.gecode.iris.kotlin.build`, and views of handle properties, written as
//! ktfmt's kotlinlang style writes them.
mod builder;
mod layout;
mod names;
mod view;

pub(crate) use builder::builder_program;
pub(crate) use names::handle_names;
pub(crate) use view::view_object;

use crate::jvm::{self, DEEPEST_PLAIN, HandleType};
use crate::program::Value;
use layout::{Node, Type};
use std::collections::BTreeSet;

/// The package of the builder's functions.
const FUNCTIONS: &str = "dev.gecode.iris.kotlin.build";
/// The package of the builder's classes.
const CLASSES: &str = "dev.gecode.iris.build";

/// The declarations that a file names, in the order in which ktfmt sorts
/// their imports. detekt refuses a wildcard, and ktfmt removes an import that
/// the file does not use.
#[derive(Debug, Default)]
struct Imports(BTreeSet<String>);

impl Imports {
    fn function(&mut self, name: &str) {
        self.0.insert(format!("{FUNCTIONS}.{name}"));
    }

    fn class(&mut self, name: &str) {
        self.0.insert(format!("{CLASSES}.{name}"));
    }

    fn add(&mut self, name: &str) {
        self.0.insert(name.to_owned());
    }

    fn lines(&self) -> String {
        self.0
            .iter()
            .map(|name| format!("import {name}\n"))
            .collect()
    }
}

/// A string as a Kotlin literal, in which `$` would start a template.
fn quoted(text: &str) -> String {
    jvm::quoted(text, &['$'])
}

/// The class of one value, and its package or enclosing class.
fn element(handle: HandleType) -> (&'static str, &'static str) {
    match handle.value {
        Value::Int => ("kotlin", "Long"),
        Value::BigInt => ("java.math", "BigInteger"),
        Value::Float => ("kotlin", "Double"),
        Value::Bool => ("kotlin", "Boolean"),
        Value::Str => ("kotlin", "String"),
        Value::Record if handle.variant => ("dev.gecode.iris.Value", "VariantValue"),
        Value::Record => ("dev.gecode.iris.Value", "RecordValue"),
        Value::Matrix(_) => ("dev.gecode.iris.Value", "MatrixValue"),
        Value::Dyn => (CLASSES, "Values"),
    }
}

/// The type of a handle, with its classes in `imports`: those of the standard
/// library too, since a class of the same name in the package of the view
/// would take the place of a default import but not of an explicit one.
fn handle_type(handle: HandleType, imports: &mut Imports) -> Type {
    let (_, class) = handle.names();
    imports.class(class);
    if handle.value == Value::Dyn {
        return Type::of(class);
    }
    if handle.depth > DEEPEST_PLAIN {
        imports.class("Values");
        return Type::with(class, Type::of("Values"));
    }
    let array = match handle.value {
        Value::Int => Some("LongArray"),
        Value::Float => Some("DoubleArray"),
        _ => None,
    };
    let (package, name, lists) = match array {
        Some(array) if handle.depth > 0 && !handle.nullable_elements() => {
            ("kotlin", array, handle.depth - 1)
        }
        _ => {
            let (package, name) = element(handle);
            (package, name, handle.depth)
        }
    };
    imports.add(&format!("{package}.{name}"));
    // Whether what is below `lists` lists is nullable.
    let nullable = |lists: usize| handle.nullable_elements() || handle.wrapped() && lists == 0;
    let mut value = Type {
        nullable: nullable(lists),
        ..Type::of(name)
    };
    if lists > 0 {
        imports.add("kotlin.collections.List");
    }
    for list in (0..lists).rev() {
        value = Type {
            nullable: nullable(list),
            ..Type::with("List", value)
        };
    }
    Type::with(class, value)
}

/// The call that makes the handle of `path`.
fn factory(handle: HandleType, path: &[String], imports: &mut Imports) -> Node {
    let (name, depth) = handle.factory();
    imports.function(&name);
    let mut arguments = vec![Node::Atom(quoted(&path.join(".")))];
    arguments.extend(depth.map(|depth| Node::Atom(depth.to_string())));
    let call = Node::call(&name, arguments);
    if handle.wrapped() {
        imports.function("optional");
        Node::call("optional", vec![call])
    } else {
        call
    }
}
