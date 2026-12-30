//! The words that Java identifiers leave free.
use crate::ViewError;
use crate::jvm::names::{self, Words};
use crate::view::HandleSpec;

/// Java's keywords and literals. The contextual keywords, such as `record`
/// and `to`, are free as names of variables.
const KEYWORDS: &[&str] = &[
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "void",
    "volatile",
    "while",
];

/// The names that a view's handles leave free: `spec` and `reader`, which
/// the annotation processor adds beside them, and `java`, which would hide
/// the package of the qualified names in the processor's class. Views and
/// builder programs give a spec the same identifiers.
const VIEW_NAMES: &[&str] = &["java", "reader", "spec"];

/// The simple names of the types that a view names, which its class may not
/// take.
const VIEW_TYPES: &[&str] = &[
    "BigIntField",
    "BigIntMatrixField",
    "BigInteger",
    "BoolField",
    "Boolean",
    "Double",
    "DynField",
    "FloatField",
    "FloatMatrixField",
    "IntField",
    "IntMatrixField",
    "Iris",
    "List",
    "Long",
    "Nullable",
    "RecordField",
    "String",
    "StringField",
    "Value",
    "Values",
];

pub(super) const WORDS: Words = Words {
    keywords: KEYWORDS,
    handle: |name| VIEW_NAMES.contains(&name),
    // `main` has a parameter of its own.
    variable: |name| name == "args",
    types: VIEW_TYPES,
};

/// The name of each handle.
pub(crate) fn handle_names(specs: &[HandleSpec]) -> Result<Vec<String>, ViewError> {
    names::handle_names(specs, &WORDS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program::Value;

    fn handle_name(name: &str) -> String {
        let spec = HandleSpec {
            name: name.into(),
            path: vec![name.into()],
            value: Value::Int,
            depth: Some(0),
            maybe: false,
            maybe_below: false,
            records: None,
        };
        handle_names(&[spec]).expect("one handle").remove(0)
    }

    #[test]
    fn reserved_handles_get_a_suffix() {
        assert_eq!(handle_name("int"), "intField");
        assert_eq!(handle_name("spec"), "specField");
        assert_eq!(handle_name("record"), "record");
    }

    #[test]
    fn a_view_class_is_the_file_name() {
        for (origin, class) in [
            ("formats/jobshop/jobshop.iris", "Jobshop"),
            ("C:\\specs\\dimacs-cnf.iris", "DimacsCnf"),
            ("spec", "Spec"),
            ("3d.iris", "Spec3d"),
            ("list.iris", "List2"),
            ("-", "Spec"),
        ] {
            assert_eq!(names::view_class(origin, &WORDS), class);
        }
    }
}
