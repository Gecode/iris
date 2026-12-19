//! Print borrowed accessors for the prepared record schema.
use super::names::Identifiers;
use super::quoted;
use gecode_iris_sema::prepare::{Field, Schema, VariantArm};

fn indent(text: &str) -> String {
    format!("    {}", text.replace('\n', "\n    "))
}

// Keep short chains together, including the first line of a block closure.
fn chain(field: Option<&str>, calls: &[&str]) -> String {
    let (base, mut parts) = match field {
        Some(lookup) => ("self.0", vec![lookup, ".unwrap()"]),
        None => ("value", Vec::new()),
    };
    parts.extend_from_slice(calls);
    let line = format!("{base}{}", parts.concat());
    if line.lines().next().unwrap().len() <= 60 {
        line
    } else {
        format!("{base}\n{}", indent(&parts.join("\n")))
    }
}

// rustfmt reserves space for the result type separately from the opening
// brace. Nested iterator bounds can also break before the lifetime.
fn iterator_type(item: &str, level: usize) -> String {
    let pad = "    ".repeat(level + 1);
    let ty = format!("impl ExactSizeIterator<Item = {item}>");
    if item.contains('\n') || pad.len() + ty.len() > 97 {
        format!("impl ExactSizeIterator<\n{pad}    Item = {item},\n{pad}> + 'a")
    } else if level > 0 && pad.len() + ty.len() + " + 'a".len() > 97 {
        format!("{ty}\n{pad}       + 'a")
    } else {
        format!("{ty} + 'a")
    }
}

/// Borrowed record accessors derived from the prepared schema.
pub(crate) fn record_views(schema: &Schema) -> String {
    fn name(path: &str) -> String {
        path.split('_')
            .filter(|p| !p.is_empty())
            .map(|part| {
                let mut chars = part.chars();
                chars.next().unwrap().to_uppercase().collect::<String>() + chars.as_str()
            })
            .collect()
    }
    fn value(
        schema: &Schema,
        path: &str,
        field: Option<&str>,
        level: usize,
        declarations: &mut Vec<String>,
        types: &mut std::collections::HashSet<String>,
    ) -> (String, String) {
        match schema {
            // A decimal is its int in the decimal's units.
            Schema::Int | Schema::Decimal { .. } => {
                ("i64".into(), chain(field, &[".as_int()", ".unwrap()"]))
            }
            Schema::BigInt => (
                "&'a gecode_iris::BigInt".into(),
                chain(field, &[".as_bigint()", ".unwrap()"]),
            ),
            Schema::Float => ("f64".into(), chain(field, &[".as_float()", ".unwrap()"])),
            Schema::Bool => ("bool".into(), chain(field, &[".as_bool()", ".unwrap()"])),
            Schema::String => ("&'a str".into(), chain(field, &[".as_str()", ".unwrap()"])),
            Schema::Array(element) => {
                let (ty, body) = value(element, path, None, level + 1, declarations, types);
                let mapper = if let Some(constructor) = constructor(element, &ty) {
                    constructor
                } else if body.contains('\n')
                    || 8 + 4 * (level + 2) + ".map(|value| )".len() + body.len() > 100
                {
                    format!("|value| {{\n{}\n}}", indent(&body))
                } else {
                    format!("|value| {body}")
                };
                (
                    iterator_type(&ty, level),
                    chain(field, &[".iter()", ".unwrap()", &format!(".map({mapper})")]),
                )
            }
            Schema::Optional(element) => {
                let (ty, body) = value(element, path, None, level, declarations, types);
                let mapper = if let Some(constructor) = constructor(element, &ty) {
                    constructor
                } else if body.contains('\n')
                    || 8 + 4 * (level + 2) + ".map(|value| )".len() + body.len() > 100
                {
                    format!("|value| {{\n{}\n}}", indent(&body))
                } else {
                    format!("|value| {body}")
                };
                (
                    format!("Option<{ty}>"),
                    chain(
                        field,
                        &[".optional()", ".unwrap()", &format!(".map({mapper})")],
                    ),
                )
            }
            Schema::Matrix(element) => match **element {
                Schema::Int | Schema::Decimal { .. } => (
                    "gecode_iris::record::IntMatrix<'a>".into(),
                    chain(field, &[".as_int_matrix()", ".unwrap()"]),
                ),
                Schema::Float => (
                    "gecode_iris::record::FloatMatrix<'a>".into(),
                    chain(field, &[".as_float_matrix()", ".unwrap()"]),
                ),
                Schema::BigInt => (
                    "gecode_iris::record::BigIntMatrix<'a>".into(),
                    chain(field, &[".as_bigint_matrix()", ".unwrap()"]),
                ),
                _ => unreachable!("a prepared matrix has numeric cells"),
            },
            Schema::Record(fields) => {
                let ty = record(fields, path, declarations, types);
                (format!("{ty}<'a>"), format!("{ty}({})", chain(field, &[])))
            }
            Schema::Variant(arms) => {
                let ty = variant(arms, path, declarations, types);
                (
                    format!("{ty}<'a>"),
                    format!("{ty}::new({})", chain(field, &[])),
                )
            }
        }
    }
    /// The function that makes a view of `element`, whose view type is
    /// `ty`, from its record reference, if it is a record or variant.
    fn constructor(element: &Schema, ty: &str) -> Option<String> {
        let ty = ty.strip_suffix("<'a>");
        match element {
            Schema::Record(_) => Some(ty.expect("record type").to_owned()),
            Schema::Variant(_) => Some(format!("{}::new", ty.expect("variant type"))),
            _ => None,
        }
    }
    /// A type name for the value at `path` that no other type has.
    fn type_name(path: &str, types: &mut std::collections::HashSet<String>) -> String {
        let mut base = name(path);
        base.truncate(60);
        let mut ty = base.clone();
        let mut suffix = 2;
        while !types.insert(ty.clone()) {
            ty = format!("{base}{suffix}");
            suffix += 1;
        }
        ty
    }
    /// Declare an enum for the variant at `path`, with one payload view of
    /// each arm's fields, and return its name.
    fn variant(
        arms: &[VariantArm],
        path: &str,
        declarations: &mut Vec<String>,
        types: &mut std::collections::HashSet<String>,
    ) -> String {
        let ty = type_name(path, types);
        // Each arm is an enum variant named after its tag.
        let mut names = std::collections::HashSet::from(["Self".to_owned()]);
        let arms: Vec<(String, String, &VariantArm)> = arms
            .iter()
            .map(|arm| {
                let mut base = name(&arm.tag);
                base.truncate(40);
                let mut variant = base.clone();
                let mut suffix = 2;
                while !names.insert(variant.clone()) {
                    variant = format!("{base}{suffix}");
                    suffix += 1;
                }
                let payload = record(
                    &arm.fields,
                    &format!("{path}_{}", arm.tag),
                    declarations,
                    types,
                );
                (variant, payload, arm)
            })
            .collect();
        let mut declaration =
            format!("#[allow(dead_code)]\n#[derive(Clone, Copy)]\npub enum {ty}<'a> {{\n");
        for (variant, payload, _) in &arms {
            declaration.push_str(&format!("    {variant}({payload}<'a>),\n"));
        }
        declaration.push_str(&format!("}}\n#[allow(dead_code)]\nimpl<'a> {ty}<'a> {{\n    fn new(value: gecode_iris::record::RecordRef<'a>) -> Self {{\n"));
        if let [(variant, payload, _)] = &arms[..] {
            declaration.push_str(&format!("        Self::{variant}({payload}(value))\n"));
        } else {
            declaration.push_str("        match value.arm().unwrap().tag.as_str() {\n");
            for (at, (variant, payload, arm)) in arms.iter().enumerate() {
                let pattern = if at + 1 == arms.len() {
                    "_".to_owned()
                } else {
                    quoted(&arm.tag)
                };
                let body = format!("Self::{variant}({payload}(value))");
                let line = format!("            {pattern} => {body},");
                if line.len() <= 100 {
                    declaration.push_str(&format!("{line}\n"));
                } else {
                    declaration.push_str(&format!(
                        "            {pattern} => {{\n                {body}\n            }}\n"
                    ));
                }
            }
            declaration.push_str("        }\n");
        }
        declaration.push_str("    }\n    pub fn tag(self) -> &'a str {\n        match self {\n");
        for (variant, _, arm) in &arms {
            declaration.push_str(&format!(
                "            Self::{variant}(_) => {},\n",
                quoted(&arm.tag)
            ));
        }
        declaration.push_str("        }\n    }\n}\n");
        declarations.push(declaration);
        ty
    }
    /// Declare a view of a record of `fields` at `path` and return its
    /// name.
    fn record(
        fields: &[Field],
        path: &str,
        declarations: &mut Vec<String>,
        types: &mut std::collections::HashSet<String>,
    ) -> String {
        let ty = type_name(path, types);
        let mut declaration = format!(
            "#[allow(dead_code)]\n#[derive(Clone, Copy)]\npub struct {ty}<'a>(gecode_iris::record::RecordRef<'a>);\n#[allow(dead_code)]\nimpl<'a> {ty}<'a> {{"
        );
        // rustfmt closes an empty block on the opening line.
        if !fields.is_empty() {
            declaration.push('\n');
        }
        let mut names = Identifiers::default();
        for field in fields {
            let method = names.named(&field.name);
            let lookup = format!(".field({})", quoted(&field.name));
            let (field_type, body) = value(
                &field.schema,
                &format!("{path}_{method}"),
                Some(&lookup),
                0,
                declarations,
                types,
            );
            let body = indent(&indent(&body));
            let signature = format!("    pub fn {method}(self) -> {field_type} {{");
            let signature = if !field_type.contains('\n') && signature.len() <= 100 {
                signature
            } else {
                let brace = if !field_type.contains('\n') && field_type.len() > 85 {
                    "\n    {"
                } else {
                    " {"
                };
                format!("    pub fn {method}(\n        self,\n    ) -> {field_type}{brace}")
            };
            declaration.push_str(&format!("{signature}\n{body}\n    }}\n"));
        }
        declaration.push_str("}\n");
        declarations.push(declaration);
        ty
    }
    let mut declarations = Vec::new();
    value(
        schema,
        "root",
        None,
        0,
        &mut declarations,
        &mut std::collections::HashSet::new(),
    );
    let mut text = String::from("// Borrowed views generated from the prepared reader schema.\n");
    text.push_str("#[allow(dead_code)]\npub fn root(data: &gecode_iris::Data) -> Root<'_> {\n    Root(data.record().expect(\"record data\").root())\n}\n");
    for declaration in declarations {
        text.push_str(&declaration);
    }
    text
}
