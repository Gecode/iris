//! WebAssembly boundary of the `gecode-iris` npm package.
//!
//! A [`SpecHandle`] parses a reader spec once and reads many inputs. A read
//! returns its root record in the binary layout of [`transfer`], which
//! JavaScript decodes into its own storage, so the result outlives the
//! WebAssembly instance and every later read. `readAll` returns every
//! instance as `count schema-length schema-json (length transfer)*`, with
//! `u32` little-endian counts and lengths, the canonical JSON of the
//! instance schema and one transfer per instance. `catalog` returns a JSON
//! document `{"document":D,"entries":[{"index":I,"key":K,"rejection":R}]}`,
//! where `D` is the canonical catalog document as text, `K` is `null`,
//! `{"int":"DIGITS"}` or `{"string":S}`, and `R` is `null` or the language
//! envelope below.
//!
//! Every failure is a JSON envelope in the `Err` string, which JavaScript
//! receives as a thrown string:
//!
//! - `{"kind":"language","document":D,"diagnostic":T,"statement":S,
//!   "spec_origin":O,"input_origin":I}`, where `D` is the canonical error
//!   document as text, `T` the error's display text, `S` the byte offset of
//!   the statement that owns the error
//!   ([`Error::owner`](gecode_iris_core::Error::owner), else the start of the
//!   spec span) or `null`, which the spec builder maps to its call site, and
//!   `O` and `I` the origins of the spec and the input, or `null` when the
//!   error has no span there. The canonical document leaves its origins
//!   `null`, so these give the spans their files;
//! - `{"kind":"host","category":C,"message":M}`, where `C` is `size`,
//!   `unsupported` (a feature that a later task implements) or `internal`.
//!
//! The API is ordinary Rust on native targets, so it is tested without a
//! JavaScript engine.
//!
//! The wasm32 export `instance_memory` is internal to the package and absent
//! from its published declarations: it gives the instance's memory, which the
//! package measures after each call. With the off-by-default `fault-injection`
//! feature, the internal export `armTrap` lets the package's tests force the
//! trap that a bug would cause; the published module never has it.
pub mod transfer;

use gecode_iris_core::{
    Data, Error, Failure, HostError, InstanceKey, Params, ReadOptions, Selector, Spec,
    record::schema_json,
};
use serde_json::json;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;

/// The one language version this package reads.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = languageVersion))]
pub fn language_version() -> String {
    gecode_iris_core::LanguageVersion::SUPPORTED.as_str().into()
}

/// A parsed reader spec, read any number of times.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct SpecHandle {
    spec: Spec,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl SpecHandle {
    pub fn parse(source: &[u8], origin: &str) -> Result<SpecHandle, String> {
        trap_if_armed();
        Spec::parse(source, origin)
            .map(|spec| Self { spec })
            .map_err(failure_envelope)
    }

    /// Reads one instance. `params` holds name/value pairs, flattened in
    /// caller order. `selector` is `{"index":N}`, `{"key_int":N}` or
    /// `{"key_string":S}`, or absent to require exactly one instance.
    pub fn read(
        &self,
        input: &[u8],
        origin: &str,
        params: Vec<String>,
        selector: Option<String>,
    ) -> Result<Vec<u8>, String> {
        trap_if_armed();
        let params = to_params(params)?;
        let data = match selector {
            Some(text) => self.spec.read_instance(
                input,
                origin,
                &params,
                &to_selector(&text)?,
                &ReadOptions::default(),
            ),
            None => self.spec.read(input, origin, &params),
        };
        encode(&data.map_err(failure_envelope)?)
    }

    /// Reads every instance of an input, with the same arguments as `read`
    /// apart from the selector.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = readAll))]
    pub fn read_all(
        &self,
        input: &[u8],
        origin: &str,
        params: Vec<String>,
    ) -> Result<Vec<u8>, String> {
        trap_if_armed();
        let instances = self
            .spec
            .read_all(input, origin, &to_params(params)?)
            .map_err(failure_envelope)?;
        let schema = schema_json(instances.schema()).to_string();
        let mut out = Vec::new();
        push_length(&mut out, instances.len())?;
        push_length(&mut out, schema.len())?;
        out.extend_from_slice(schema.as_bytes());
        for data in &instances {
            let transfer = encode(data)?;
            push_length(&mut out, transfer.len())?;
            out.extend_from_slice(&transfer);
        }
        Ok(out)
    }

    /// Lists the instances of an input, with the same arguments as `read_all`.
    pub fn catalog(
        &self,
        input: &[u8],
        origin: &str,
        params: Vec<String>,
    ) -> Result<String, String> {
        trap_if_armed();
        let catalog = self
            .spec
            .catalog(input, origin, &to_params(params)?)
            .map_err(failure_envelope)?;
        let document = catalog.to_json().map_err(internal)?;
        let entries: Vec<_> = catalog
            .entries()
            .iter()
            .map(|entry| {
                let key = entry.key().map(|key| match key {
                    InstanceKey::Int(value) => json!({"int": value.to_string()}),
                    InstanceKey::String(value) => json!({"string": value}),
                });
                let rejection = entry.rejection().map(language_envelope).transpose()?;
                Ok(json!({"index": entry.index(), "key": key, "rejection": rejection}))
            })
            .collect::<Result<_, String>>()?;
        Ok(json!({
            "document": String::from_utf8_lossy(&document),
            "entries": entries,
        })
        .to_string())
    }
}

/// Internal: the instance's `WebAssembly.Memory`.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = instanceMemory)]
pub fn instance_memory() -> wasm_bindgen::JsValue {
    wasm_bindgen::memory()
}

#[cfg(all(target_arch = "wasm32", feature = "fault-injection"))]
static TRAP_ARMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Internal, for the package's tests: the next `parse`, `read` or `catalog`
/// traps with `unreachable`, as a panic does under `panic = "abort"`.
#[cfg(all(target_arch = "wasm32", feature = "fault-injection"))]
#[wasm_bindgen(js_name = armTrap)]
pub fn arm_trap() {
    TRAP_ARMED.store(true, std::sync::atomic::Ordering::Relaxed);
}

fn trap_if_armed() {
    #[cfg(all(target_arch = "wasm32", feature = "fault-injection"))]
    if TRAP_ARMED.swap(false, std::sync::atomic::Ordering::Relaxed) {
        core::arch::wasm32::unreachable();
    }
}

fn to_params(flattened: Vec<String>) -> Result<Params, String> {
    if !flattened.len().is_multiple_of(2) {
        return Err(host("internal", "parameters must be name/value pairs"));
    }
    let mut params = Params::new();
    let mut pairs = flattened.into_iter();
    while let (Some(name), Some(value)) = (pairs.next(), pairs.next()) {
        params.set(name, value);
    }
    Ok(params)
}

/// Decodes the selector JSON of `read`; a malformed one is a bug in the package.
fn to_selector(text: &str) -> Result<Selector, String> {
    let malformed = || host("internal", &format!("malformed selector {text}"));
    let value: serde_json::Value = serde_json::from_str(text).map_err(|_| malformed())?;
    let object = value
        .as_object()
        .filter(|o| o.len() == 1)
        .ok_or_else(malformed)?;
    let (name, value) = object.iter().next().ok_or_else(malformed)?;
    match name.as_str() {
        "index" => value.as_u64().map(Selector::Index),
        "key_int" => value
            .as_i64()
            .map(|key| Selector::Key(InstanceKey::Int(key))),
        "key_string" => value
            .as_str()
            .map(|key| Selector::Key(InstanceKey::String(key.into()))),
        _ => None,
    }
    .ok_or_else(malformed)
}

fn push_length(out: &mut Vec<u8>, length: usize) -> Result<(), String> {
    let length = u32::try_from(length)
        .map_err(|_| host("size", &transfer::TransferError::TooLarge.to_string()))?;
    out.extend_from_slice(&length.to_le_bytes());
    Ok(())
}

fn encode(data: &Data) -> Result<Vec<u8>, String> {
    transfer::encode(data).map_err(|error| match error {
        transfer::TransferError::TooLarge => host("size", &error.to_string()),
        other => internal(other),
    })
}

fn failure_envelope(failure: Failure) -> String {
    match failure {
        Failure::Language(error) => match language_envelope(&error) {
            Ok(envelope) => envelope.to_string(),
            Err(error) => error,
        },
        Failure::Host(error @ HostError::SourceTooLarge { .. }) => host("size", &error.to_string()),
        Failure::Unsupported(feature) => host("unsupported", &feature.to_string()),
        other => internal(other),
    }
}

fn language_envelope(error: &Error) -> Result<serde_json::Value, String> {
    let document = error.to_json().map_err(internal)?;
    Ok(json!({
        "kind": "language",
        "document": String::from_utf8_lossy(&document),
        "diagnostic": error.to_string(),
        "statement": error
            .owner()
            .or_else(|| error.spec_span().map(|span| span.start()))
            .map(u32::from),
        "spec_origin": error.spec_location().and_then(|l| l.origin.as_deref()),
        "input_origin": error.input_location().and_then(|l| l.origin.as_deref()),
    }))
}

fn internal(error: impl std::fmt::Display) -> String {
    host("internal", &error.to_string())
}

fn host(category: &str, message: &str) -> String {
    json!({"kind": "host", "category": category, "message": message}).to_string()
}
