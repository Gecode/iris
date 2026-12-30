//! The words that Kotlin identifiers leave free.
use crate::ViewError;
use crate::jvm::names::{self, Words};
use crate::view::HandleSpec;

/// Kotlin's hard keywords. The soft and modifier keywords are free as names.
const KEYWORDS: &[&str] = &[
    "as",
    "break",
    "class",
    "continue",
    "do",
    "else",
    "false",
    "for",
    "fun",
    "if",
    "in",
    "interface",
    "is",
    "null",
    "object",
    "package",
    "return",
    "super",
    "this",
    "throw",
    "true",
    "try",
    "typealias",
    "typeof",
    "val",
    "var",
    "when",
    "while",
];

/// What the names of the factories of handles start with.
const FACTORIES: &[&str] = &[
    "bigint",
    "bigintMatrix",
    "bool",
    "float",
    "floatMatrix",
    "int",
    "intMatrix",
    "record",
    "string",
    "variant",
];

/// The simple names of the types that a view names, which its object may not
/// take.
const VIEW_TYPES: &[&str] = &[
    "BigIntField",
    "BigIntMatrixField",
    "BigInteger",
    "BoolField",
    "Boolean",
    "Double",
    "DoubleArray",
    "DynField",
    "FloatField",
    "FloatMatrixField",
    "IntField",
    "IntMatrixField",
    "List",
    "Long",
    "LongArray",
    "MatrixValue",
    "RecordField",
    "RecordValue",
    "String",
    "StringField",
    "Values",
    "VariantValue",
];

pub(super) const WORDS: Words = Words {
    keywords: KEYWORDS,
    handle: is_factory,
    variable: is_factory,
    types: VIEW_TYPES,
};

/// Whether `name` is a function that makes a handle, such as `int2` or
/// `intField`. A
/// property of that name would call itself in `val int2 = int2("int2")`.
fn is_factory(name: &str) -> bool {
    if matches!(name, "dynamic" | "optional") {
        return true;
    }
    if let Some(value) = name.strip_suffix("Field") {
        return FACTORIES.contains(&value);
    }
    if let Some(value) = name.strip_suffix("Param") {
        return matches!(value, "bigint" | "float" | "int" | "string");
    }
    let Some(base) = name.strip_suffix(['1', '2', '3', 'N']) else {
        return false;
    };
    let base = match base.strip_prefix("optional") {
        Some(rest) if rest.starts_with(|first: char| first.is_ascii_uppercase()) => {
            rest[..1].to_ascii_lowercase() + &rest[1..]
        }
        _ => base.to_owned(),
    };
    FACTORIES.contains(&base.as_str())
}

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
    fn keywords_and_factories_get_a_suffix() {
        for (name, identifier) in [
            ("int", "int"),
            ("val", "valField"),
            ("in", "inField"),
            ("int2", "int2Field"),
            ("int_matrix1", "intMatrix1Field"),
            ("optional_bool1", "optionalBool1Field"),
            ("optional_bool0", "optionalBool0"),
            ("optional", "optionalField"),
            ("int_field", "intFieldField"),
            ("int0", "int0"),
            ("dynamic", "dynamicField"),
            ("int_param", "intParamField"),
            ("int4", "int4"),
            ("option0", "option0"),
            ("array", "array"),
            ("spec", "spec"),
        ] {
            assert_eq!(handle_name(name), identifier);
        }
    }

    #[test]
    fn a_view_object_is_the_file_name() {
        for (origin, object) in [
            ("formats/jobshop/jobshop.iris", "Jobshop"),
            ("long-array.iris", "LongArray2"),
            ("value.iris", "Value"),
            ("-", "Spec"),
        ] {
            assert_eq!(names::view_class(origin, &WORDS), object);
        }
    }
}
