//! The JSON Schemas in `spec/schema` and a validator for them, shared by the
//! tests of the runner, the CLI and the driver, which include this file.
//!
//! The validator knows the keywords these schemas use and panics on any other,
//! so a new constraint in a schema cannot pass unchecked.
#![allow(dead_code)]

use serde_json::Value;
use std::cmp::Ordering;
use std::fs;
use std::path::Path;

/// The case, data and error schemas.
pub struct Schemas {
    case: Value,
    data: Value,
    error: Value,
}

impl Schemas {
    pub fn load_version(version: &str) -> Self {
        let load = |name: &str| -> Value {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../spec/schema")
                .join(if version == "0.1" { "" } else { "1.0" })
                .join(name);
            serde_json::from_slice(&fs::read(&path).unwrap())
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        };
        Self {
            case: load("case.schema.json"),
            data: load("data.schema.json"),
            error: load("error.schema.json"),
        }
    }

    pub fn load() -> Self {
        Self::load_version("0.1")
    }

    pub fn metadata(&self, value: &Value) -> Result<(), String> {
        validate(value, &self.case, &self.case)
    }

    pub fn params(&self, value: &Value) -> Result<(), String> {
        validate(value, &self.case["$defs"]["params"], &self.case)
    }

    /// Checks a JSON expectation of an outcome kind: `data`, `parse` or
    /// `error`, as `known_failure.outcome` names them.
    pub fn expectation(&self, kind: &str, value: &Value) -> Result<(), String> {
        match kind {
            "data" => validate(value, &self.data, &self.data),
            "parse" => validate(value, &self.case["$defs"]["parseSuccess"], &self.case),
            "error" => validate(value, &self.error, &self.error),
            other => panic!("no JSON schema for outcome {other}"),
        }
    }
}

/// Checks `value` against the JSON Schema `schema`, resolving `$ref` in `root`.
pub fn validate(value: &Value, schema: &Value, root: &Value) -> Result<(), String> {
    let schema = schema.as_object().expect("a schema is an object");
    for (keyword, argument) in schema {
        match keyword.as_str() {
            "$schema" | "title" | "description" | "$defs" => {}
            // `then` and `else` are applied with their `if`.
            "then" | "else" => assert!(schema.contains_key("if"), "{keyword} without if"),
            "$ref" => {
                let name = argument
                    .as_str()
                    .and_then(|reference| reference.strip_prefix("#/$defs/"))
                    .expect("a local definition");
                validate(value, &root["$defs"][name], root)?;
            }
            "type" => {
                let names: Vec<&str> = match argument {
                    Value::String(name) => vec![name],
                    Value::Array(names) => names.iter().map(|n| n.as_str().unwrap()).collect(),
                    _ => panic!("unexpected type {argument}"),
                };
                if !names.iter().any(|&name| has_type(value, name)) {
                    return Err(format!("{value} is not of type {argument}"));
                }
            }
            "const" => {
                if value != argument {
                    return Err(format!("{value} is not {argument}"));
                }
            }
            "enum" => {
                if !argument.as_array().unwrap().contains(value) {
                    return Err(format!("{value} is not one of {argument}"));
                }
            }
            "required" => {
                for name in argument.as_array().unwrap() {
                    let name = name.as_str().unwrap();
                    if value.as_object().is_some_and(|o| !o.contains_key(name)) {
                        return Err(format!("missing property {name}"));
                    }
                }
            }
            "properties" => {
                for (name, property) in properties(value) {
                    if let Some(property_schema) = argument.get(name) {
                        validate(property, property_schema, root)
                            .map_err(|problem| format!("{name}: {problem}"))?;
                    }
                }
            }
            "additionalProperties" => {
                let declared = schema.get("properties").and_then(Value::as_object);
                for (name, property) in properties(value) {
                    if declared.is_some_and(|declared| declared.contains_key(name)) {
                        continue;
                    }
                    match argument {
                        Value::Bool(false) => return Err(format!("unexpected property {name}")),
                        Value::Object(_) => validate(property, argument, root)
                            .map_err(|problem| format!("{name}: {problem}"))?,
                        _ => panic!("unexpected additionalProperties {argument}"),
                    }
                }
            }
            "items" => {
                for (index, item) in value.as_array().into_iter().flatten().enumerate() {
                    validate(item, argument, root)
                        .map_err(|problem| format!("[{index}]: {problem}"))?;
                }
            }
            "prefixItems" => {
                for (value, schema) in value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .zip(argument.as_array().unwrap())
                {
                    validate(value, schema, root)?;
                }
            }
            "minItems" | "maxItems" => {
                if let Some(items) = value.as_array() {
                    let bound = argument.as_u64().unwrap() as usize;
                    if (keyword == "minItems" && items.len() < bound)
                        || (keyword == "maxItems" && items.len() > bound)
                    {
                        return Err("incorrect array length".into());
                    }
                }
            }
            "minimum" => {
                if compare(value, argument).is_some_and(Ordering::is_lt) {
                    return Err(format!("{value} is below {argument}"));
                }
            }
            "maximum" => {
                if compare(value, argument).is_some_and(Ordering::is_gt) {
                    return Err(format!("{value} is above {argument}"));
                }
            }
            "pattern" => {
                if let Some(string) = value.as_str()
                    && !matches_pattern(argument.as_str().unwrap(), string)
                {
                    return Err(format!("{value} does not match {argument}"));
                }
            }
            "not" => {
                if validate(value, argument, root).is_ok() {
                    return Err(format!("{value} matches the forbidden {argument}"));
                }
            }
            "anyOf" => {
                let options = argument.as_array().unwrap();
                if !options
                    .iter()
                    .any(|option| validate(value, option, root).is_ok())
                {
                    return Err(format!("{value} matches no option of anyOf"));
                }
            }
            "allOf" => {
                for part in argument.as_array().unwrap() {
                    validate(value, part, root)?;
                }
            }
            "if" => {
                let branch = if validate(value, argument, root).is_ok() {
                    schema.get("then")
                } else {
                    schema.get("else")
                };
                if let Some(branch) = branch {
                    validate(value, branch, root)?;
                }
            }
            other => panic!("the schema check does not know the keyword {other}"),
        }
    }
    Ok(())
}

fn has_type(value: &Value, name: &str) -> bool {
    match name {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "number" => value.is_number(),
        "integer" => value.is_i64() || value.is_u64(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        other => panic!("the schema check does not know the type {other}"),
    }
}

/// Compares two JSON numbers, exactly when both are integers; `None` when
/// `value` is not a number.
fn compare(value: &Value, bound: &Value) -> Option<Ordering> {
    let integer = |number: &Value| {
        number
            .as_i64()
            .map(i128::from)
            .or_else(|| number.as_u64().map(i128::from))
    };
    match (integer(value), integer(bound)) {
        (Some(value), Some(bound)) => Some(value.cmp(&bound)),
        _ => value.as_f64()?.partial_cmp(&bound.as_f64().unwrap()),
    }
}

fn properties(value: &Value) -> impl Iterator<Item = (&String, &Value)> {
    value.as_object().into_iter().flatten()
}

/// Matches an ECMA-262 `pattern`, which is not anchored, with the `regex`
/// crate. The error schema ends its code pattern with `(?![\s\S])`, the end of
/// the string, which the `regex` crate spells `\z`. Every other construct must
/// mean the same in both dialects, so this panics on lookaround and on the
/// classes whose meaning differs: `\s` and `\S` (ECMA-262 adds U+FEFF and
/// leaves out U+0085), `\w`, `\W`, `\d`, `\D`, `\b` and `\B` (Unicode-aware in
/// the `regex` crate), and `.` outside a class (ECMA-262 also excludes `\r`,
/// U+2028 and U+2029). The schemas spell such classes out instead.
pub fn matches_pattern(pattern: &str, string: &str) -> bool {
    let translated = pattern.replace(r"(?![\s\S])", r"\z");
    assert_engine_neutral(&translated, pattern);
    regex::Regex::new(&translated).unwrap().is_match(string)
}

fn assert_engine_neutral(translated: &str, pattern: &str) {
    assert!(
        !translated.contains("(?=") && !translated.contains("(?!") && !translated.contains("(?<"),
        "unsupported lookaround in {pattern}"
    );
    let mut characters = translated.chars();
    let mut in_class = false;
    while let Some(character) = characters.next() {
        match character {
            '\\' => {
                let escaped = characters.next().expect("a complete escape");
                assert!(
                    !"sSwWdDbB".contains(escaped),
                    "\\{escaped} differs between ECMA-262 and the regex crate in {pattern}"
                );
            }
            '[' => in_class = true,
            ']' => in_class = false,
            '.' if !in_class => {
                panic!(". differs between ECMA-262 and the regex crate in {pattern}")
            }
            _ => {}
        }
    }
}
