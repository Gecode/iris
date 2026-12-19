//! Host libraries (ADR 0024): typed tables that gecode-iris-core builds, and
//! portable declarations that it parses, described to JavaScript as JSON.
//!
//! Both exports return the description
//! `{"namespace":N,"origin":O,"declaration":D,"constants":[[NAME,VALUE]...]}`
//! with the constants in declaration order. A value is `{"type":T,"value":V}`
//! with `T` one of `int`, `bigint`, `float`, `string` and `bool`; an int or a
//! bigint has its decimal digits as a string, and a float is a JSON number,
//! which keeps the sign of zero. The package passes `O` and `D` back to
//! [`SpecHandle::parse`](crate::SpecHandle::parse) in its library frame,
//! which parses them as the same library, since a typed table is the parse of
//! its own declaration.
//!
//! An invalid namespace, name or value is a language envelope, and a
//! malformed request from the package an `internal` one.
use crate::{failure_envelope, internal};
use gecode_iris_core::{BigInt, Error, Library, LibraryValue};
use serde_json::{Value, json};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;

/// Parses the portable declaration `text`, whose failures name `origin`.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = parseLibrary))]
pub fn parse_library(text: &[u8], origin: &str) -> Result<String, String> {
    Library::parse(text, origin)
        .map(|library| describe(&library))
        .map_err(|error| failure_envelope(Error::from_spec(&error).into()))
}

/// Builds the typed table `namespace` from `constants`, JSON text of
/// `[[NAME,VALUE]...]` in declaration order. A value is as in the
/// description, except that a float is `{"type":"float","bits":"DIGITS"}`,
/// the decimal digits of its binary64 bit pattern, so that a non-finite
/// float reaches the core, which rejects it.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = libraryFromConstants))]
pub fn library_from_constants(namespace: &str, constants: &str) -> Result<String, String> {
    let constants = to_constants(constants)?;
    Library::new(namespace, constants)
        .map(|library| describe(&library))
        .map_err(|error| failure_envelope(Error::from_spec(&error).into()))
}

/// The JSON description of `library`.
fn describe(library: &Library) -> String {
    let constants: Vec<Value> = library
        .constants()
        .map(|(name, value)| json!([name, described_value(value)]))
        .collect();
    json!({
        "namespace": library.namespace(),
        "origin": library.origin(),
        "declaration": library.declaration(),
        "constants": constants,
    })
    .to_string()
}

fn described_value(value: &LibraryValue) -> Value {
    match value {
        LibraryValue::Int(value) => json!({"type": "int", "value": value.to_string()}),
        LibraryValue::BigInt(value) => json!({"type": "bigint", "value": value.as_str()}),
        LibraryValue::Float(value) => json!({"type": "float", "value": value}),
        LibraryValue::String(value) => json!({"type": "string", "value": value}),
        LibraryValue::Bool(value) => json!({"type": "bool", "value": value}),
    }
}

/// Decodes the constants of `library_from_constants`.
fn to_constants(text: &str) -> Result<Vec<(String, LibraryValue)>, String> {
    let malformed = || internal(format!("malformed library constants {text}"));
    let pairs: Vec<(String, Value)> = serde_json::from_str(text).map_err(|_| malformed())?;
    pairs
        .into_iter()
        .map(|(name, value)| to_value(&value).map(|value| (name, value)))
        .collect::<Option<_>>()
        .ok_or_else(malformed)
}

fn to_value(value: &Value) -> Option<LibraryValue> {
    let text = || value.get("value")?.as_str();
    Some(match value.get("type")?.as_str()? {
        "int" => LibraryValue::Int(text()?.parse().ok()?),
        "bigint" => LibraryValue::BigInt(text()?.parse::<BigInt>().ok()?),
        "float" => LibraryValue::Float(f64::from_bits(value.get("bits")?.as_str()?.parse().ok()?)),
        "string" => LibraryValue::String(text()?.to_owned()),
        "bool" => LibraryValue::Bool(value.get("value")?.as_bool()?),
        _ => return None,
    })
}
