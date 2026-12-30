//! The 1.0 document boundary. This validates declared shapes, never Iris programs.
use std::collections::HashSet;

use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};

pub(crate) const REGISTRY: &str = include_str!("../../embedded/1.0/error-codes.txt");

/// Decode without silently replacing duplicate object members, at any depth.
pub(crate) fn decode_json(bytes: &[u8]) -> Result<Value, String> {
    struct Unique(Value);
    impl<'de> Deserialize<'de> for Unique {
        fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
            struct UniqueVisitor;
            impl<'de> Visitor<'de> for UniqueVisitor {
                type Value = Unique;
                fn expecting(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    out.write_str("JSON with unique object members")
                }
                fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Unique, M::Error> {
                    let mut fields = serde_json::Map::new();
                    while let Some((name, Unique(value))) = map.next_entry::<String, Unique>()? {
                        if fields.insert(name, value).is_some() {
                            return Err(de::Error::custom("duplicate object member"));
                        }
                    }
                    Ok(Unique(Value::Object(fields)))
                }
                fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Unique, S::Error> {
                    let mut values = Vec::new();
                    while let Some(Unique(value)) = seq.next_element()? {
                        values.push(value);
                    }
                    Ok(Unique(Value::Array(values)))
                }
                fn visit_str<E: de::Error>(self, value: &str) -> Result<Unique, E> {
                    Ok(Unique(json!(value)))
                }
                fn visit_bool<E: de::Error>(self, value: bool) -> Result<Unique, E> {
                    Ok(Unique(json!(value)))
                }
                fn visit_i64<E: de::Error>(self, value: i64) -> Result<Unique, E> {
                    Ok(Unique(json!(value)))
                }
                fn visit_u64<E: de::Error>(self, value: u64) -> Result<Unique, E> {
                    Ok(Unique(json!(value)))
                }
                fn visit_f64<E: de::Error>(self, value: f64) -> Result<Unique, E> {
                    serde_json::Number::from_f64(value)
                        .map(|v| Unique(Value::Number(v)))
                        .ok_or_else(|| de::Error::custom("nonfinite number"))
                }
                fn visit_unit<E: de::Error>(self) -> Result<Unique, E> {
                    Ok(Unique(Value::Null))
                }
            }
            decoder.deserialize_any(UniqueVisitor)
        }
    }
    super::decode_json::<Unique>(bytes).map(|v| v.0)
}

fn require(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn validate_members(value: &Value, required: &[&str], optional: &[&str]) -> Result<(), String> {
    let fields = value.as_object().ok_or("expected object")?;
    require(
        required.iter().all(|key| fields.contains_key(*key))
            && fields
                .keys()
                .all(|key| required.contains(&key.as_str()) || optional.contains(&key.as_str())),
        "missing or unknown object member",
    )
}

fn integer(value: &Value, minimum: i64) -> Result<i64, String> {
    value
        .as_i64()
        .filter(|n| *n >= minimum)
        .ok_or_else(|| "expected signed 64-bit integer in range".into())
}

fn name(value: &Value) -> Result<&str, String> {
    let name = value.as_str().ok_or("expected name")?;
    let mut chars = name.bytes();
    require(
        name != "_"
            && chars
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == b'_'),
        "invalid schema name",
    )?;
    Ok(name)
}

/// The tag of a choice arm: a name, or `_`, which every reader accepts until
/// question 11 of docs/1.0-open-questions.md is decided.
fn tag(value: &Value) -> Result<&str, String> {
    if value == "_" { Ok("_") } else { name(value) }
}

pub(crate) fn decode_data(bytes: &[u8]) -> Result<Value, String> {
    let mut document = decode_json(bytes)?;
    require(document["iris"] == "1.0", "expected Iris 1.0")?;
    if document.get("catalog").is_some() {
        validate_members(&document, &["iris", "catalog"], &[])?;
        let entries = document["catalog"]
            .as_array_mut()
            .ok_or("expected catalog array")?;
        for (index, entry) in entries.iter_mut().enumerate() {
            validate_members(entry, &["index", "rejection"], &["key"])?;
            require(
                integer(&entry["index"], 0)? as usize == index,
                "catalog indices must be consecutive",
            )?;
            if let Some(key) = entry.get("key") {
                validate_members(key, &["type", "value"], &[])?;
                match key["type"].as_str() {
                    Some("int") => {
                        integer(&key["value"], i64::MIN)?;
                    }
                    Some("string") => {
                        require(key["value"].is_string(), "expected string key")?;
                    }
                    _ => return Err("invalid key type".into()),
                }
            }
            if !entry["rejection"].is_null() {
                require(
                    entry["rejection"]["instance"].as_u64() == Some(index as u64),
                    "rejection instance differs from catalog index",
                )?;
                normalize_error(&mut entry["rejection"])?;
                require(
                    entry["rejection"]["class"] == "check",
                    "only checks reject instances",
                )?;
            }
        }
    } else {
        validate_members(&document, &["iris", "schema", "data"], &[])?;
        let schema = document["schema"].clone();
        validate_schema(&schema)?;
        require(
            schema.get("record").is_some()
                || schema.get("array").and_then(|s| s.get("record")).is_some(),
            "operation result must be a record or array of records",
        )?;
        normalize_value(&schema, &mut document["data"])?;
    }
    Ok(document)
}

fn pairs(schema: &Value) -> Result<Vec<(&str, &Value)>, String> {
    named_schemas(schema, name)
}

/// The arms of a variant, with their tags.
fn arms(schema: &Value) -> Result<Vec<(&str, &Value)>, String> {
    named_schemas(schema, tag)
}

fn named_schemas(
    schema: &Value,
    name: fn(&Value) -> Result<&str, String>,
) -> Result<Vec<(&str, &Value)>, String> {
    let mut names = HashSet::new();
    schema
        .as_array()
        .ok_or("expected ordered schema pairs")?
        .iter()
        .map(|pair| {
            let pair = pair
                .as_array()
                .filter(|p| p.len() == 2)
                .ok_or("expected name/schema pair")?;
            let key = name(&pair[0])?;
            require(names.insert(key), "duplicate schema name")?;
            validate_schema(&pair[1])?;
            Ok((key, &pair[1]))
        })
        .collect()
}

fn validate_schema(schema: &Value) -> Result<(), String> {
    if let Some(scalar) = schema.as_str() {
        return require(
            ["int", "bigint", "float", "bool", "string"].contains(&scalar),
            "unknown scalar schema",
        );
    }
    if schema.get("type").is_some() {
        validate_members(schema, &["type", "places"], &[])?;
        require(
            schema["type"] == "int" && (0..=18).contains(&integer(&schema["places"], 0)?),
            "invalid decimal schema",
        )?;
        return Ok(());
    }
    let object = schema
        .as_object()
        .filter(|o| o.len() == 1)
        .ok_or("expected one schema constructor")?;
    let (kind, element) = object.iter().next().unwrap();
    match kind.as_str() {
        "array" => validate_schema(element),
        "optional" => {
            require(element.get("optional").is_none(), "nested optional")?;
            validate_schema(element)
        }
        "matrix" => {
            validate_schema(element)?;
            require(
                matches!(element.as_str(), Some("int" | "bigint" | "float"))
                    || element.get("places").is_some(),
                "nonnumeric matrix",
            )
        }
        "record" => pairs(element).map(|_| ()),
        "variant" => {
            let arms = arms(element)?;
            require(
                !arms.is_empty() && arms.iter().all(|(_, s)| s.get("record").is_some()),
                "variant needs record arms",
            )
        }
        _ => Err("unknown schema constructor".into()),
    }
}

fn normalize_value(schema: &Value, value: &mut Value) -> Result<(), String> {
    if let Some(inner) = schema.get("optional") {
        return if value.is_null() {
            Ok(())
        } else {
            normalize_value(inner, value)
        };
    }
    if let Some(fields) = schema.get("record") {
        return normalize_record(fields, value, false);
    }
    if let Some(arms) = schema.get("variant") {
        let tag = value["$tag"].as_str().ok_or("missing variant tag")?;
        let arms = self::arms(arms)?;
        let arm = arms
            .iter()
            .find(|(t, _)| *t == tag)
            .ok_or("unknown variant tag")?
            .1;
        return normalize_record(&arm["record"], value, true);
    }
    if let Some(element) = schema.get("array") {
        for value in value.as_array_mut().ok_or("expected array")? {
            normalize_value(element, value)?;
        }
        return Ok(());
    }
    if let Some(element) = schema.get("matrix") {
        validate_members(value, &["shape", "rows"], &[])?;
        let shape = value["shape"]
            .as_array()
            .filter(|s| s.len() == 2)
            .ok_or("expected two dimensions")?;
        let rows = integer(&shape[0], 0)?;
        let columns = integer(&shape[1], 0)?;
        let values = value["rows"].as_array_mut().ok_or("expected matrix rows")?;
        require(values.len() as i64 == rows, "wrong matrix row count")?;
        for row in values {
            let row = row.as_array_mut().ok_or("expected matrix row")?;
            require(row.len() as i64 == columns, "wrong matrix width")?;
            for cell in row {
                normalize_value(element, cell)?;
            }
        }
        return Ok(());
    }
    match schema.as_str().unwrap_or("int") {
        "int" => {
            integer(value, i64::MIN)?;
        }
        "float" => {
            let number = value
                .as_f64()
                .filter(|n| n.is_finite())
                .ok_or("expected finite float")?;
            // Bit strings compare equivalent spellings and distinguish the sign of zero.
            *value = json!(format!("{:016x}", number.to_bits()));
        }
        "bigint" => {
            let digits = value.as_str().ok_or("expected bigint string")?;
            let absolute = digits.strip_prefix('-').unwrap_or(digits);
            require(
                digits == "0"
                    || (!absolute.is_empty()
                        && !absolute.starts_with('0')
                        && absolute.bytes().all(|b| b.is_ascii_digit())),
                "noncanonical bigint",
            )?;
        }
        "bool" => require(value.is_boolean(), "expected bool")?,
        "string" => require(value.is_string(), "expected string")?,
        _ => unreachable!("schema validated before values"),
    }
    Ok(())
}

fn normalize_record(fields: &Value, value: &mut Value, variant: bool) -> Result<(), String> {
    let fields = pairs(fields)?;
    let record = value.as_object_mut().ok_or("expected record object")?;
    require(
        record
            .keys()
            .all(|key| (variant && key == "$tag") || fields.iter().any(|(n, _)| *n == key)),
        "undeclared field",
    )?;
    for (name, schema) in fields {
        match record.get_mut(name) {
            Some(value) => {
                require(!value.is_null(), "omit absent optional record fields")?;
                normalize_value(schema, value)?;
            }
            None => require(schema.get("optional").is_some(), "missing required field")?,
        }
    }
    Ok(())
}

pub(crate) fn decode_error(bytes: &[u8]) -> Result<Value, String> {
    let mut document = decode_json(bytes)?;
    normalize_error(&mut document)?;
    Ok(document)
}

fn normalize_error(document: &mut Value) -> Result<(), String> {
    validate_members(
        document,
        &[
            "iris",
            "code",
            "class",
            "message",
            "spec_span",
            "input_span",
            "path",
            "instance",
            "context",
        ],
        &[],
    )?;
    require(
        document["iris"] == "1.0" && document["message"].is_string(),
        "invalid error envelope",
    )?;
    let code = document["code"].as_str().ok_or("expected error code")?;
    let class = REGISTRY
        .lines()
        .find_map(|line| {
            line.split_once(' ')
                .filter(|(c, _)| *c == code)
                .map(|(_, class)| class)
        })
        .ok_or("unregistered 1.0 error code")?;
    require(document["class"] == class, "incorrect error class")?;
    validate_path(&document["path"])?;
    if !document["instance"].is_null() {
        integer(&document["instance"], 0)?;
    }
    normalize_span(&mut document["spec_span"])?;
    normalize_span(&mut document["input_span"])?;
    for witness in document["context"]
        .as_array_mut()
        .ok_or("expected context array")?
    {
        validate_members(witness, &["path", "input_span"], &[])?;
        validate_path(&witness["path"])?;
        normalize_span(&mut witness["input_span"])?;
    }
    // The message of a failed check is the reader spec's own text; every
    // other message is the implementation's wording.
    if class != "check" {
        document["message"] = json!("");
    }
    Ok(())
}

/// Validate the document that a JSON tool writes for a resource stop or an
/// I/O failure, and return its kind and message. The host may add members.
pub(crate) fn decode_stop(bytes: &[u8]) -> Result<(String, String), String> {
    let document = decode_json(bytes)?;
    require(document["iris"] == "1.0", "expected Iris 1.0")?;
    let stop = document["stop"]
        .as_object()
        .ok_or("expected a stop object")?;
    let kind = stop
        .get("kind")
        .and_then(Value::as_str)
        .filter(|kind| matches!(*kind, "resource" | "io"))
        .ok_or("expected stop kind \"resource\" or \"io\"")?;
    let message = stop
        .get("message")
        .and_then(Value::as_str)
        .ok_or("expected a stop message")?;
    for member in ["code", "schema", "data", "catalog", "parsed"] {
        require(
            document.get(member).is_none(),
            "a stop is neither a success nor a language error",
        )?;
    }
    Ok((kind.into(), message.into()))
}

fn validate_path(value: &Value) -> Result<(), String> {
    if value.is_null() {
        return Ok(());
    }
    for component in value.as_array().ok_or("expected path array or null")? {
        if component.is_string() {
            name(component)?;
        } else {
            integer(component, 0)?;
        }
    }
    Ok(())
}

fn normalize_span(value: &mut Value) -> Result<(), String> {
    if value.is_null() {
        return Ok(());
    }
    validate_members(value, &["origin", "start", "end", "line", "column"], &[])?;
    require(
        value["origin"].is_null() || value["origin"].is_string(),
        "invalid span origin",
    )?;
    require(
        integer(&value["start"], 0)? <= integer(&value["end"], 0)?,
        "reversed span",
    )?;
    integer(&value["line"], 1)?;
    integer(&value["column"], 1)?;
    value["origin"] = Value::Null;
    Ok(())
}
