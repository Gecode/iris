//! WebAssembly boundary of the `gecode-iris` npm package.
//!
//! A [`SpecHandle`] parses a reader spec once and reads many inputs. A read
//! returns its root record in the binary layout of [`transfer`], which
//! JavaScript decodes into its own storage, so the result outlives the
//! WebAssembly instance and every later read. `schema` and `keySchema` give
//! the result schema and the instance key's schema in the schema layout of
//! [`transfer::encode_schema`]. `readAll` returns every instance as
//! `count schema-length schema (length transfer)*`, with `u32` little-endian
//! counts and lengths, the instance schema as `schema` gives it and one
//! transfer per instance. `catalog` returns a JSON document
//! `{"document":D,"entries":[{"index":I,"key":K,"rejection":R}]}`, where `D`
//! is the canonical catalog document as text, `K` is `null`,
//! `{"int":"DIGITS"}` or `{"string":S}`, and `R` is `null` or the language
//! envelope below. `dzn` reads one instance as `read` does and returns the
//! dzn text of the Specification's export; rendering continues the work
//! budget of the read. `parse` takes the host libraries as a frame of
//! `(origin-length origin text-length text)*`, with `u32` little-endian
//! lengths, registered in frame order. [`library`] builds and parses the
//! libraries themselves.
//!
//! `read`, `dzn`, `readAll` and `catalog` take an optional work budget,
//! `max_work`, which gecode-iris-core charges as it reads. The package
//! cannot cancel a call that is running, since a synchronous WebAssembly call
//! sees no JavaScript event, so it checks its cancellation signal before the
//! call.
//!
//! Every failure is a JSON envelope in the `Err` string, which JavaScript
//! receives as a thrown string:
//!
//! - `{"kind":"language","document":D,"diagnostic":T,"statement":S}`, where
//!   `D` is the canonical error document as text, `T` the error's display
//!   text, and `S` the byte offset of the statement that owns the error
//!   ([`Error::owner`](gecode_iris_core::Error::owner), else the start of the
//!   spec span) or `null`, which the spec builder maps to its call site;
//! - `{"kind":"stop","reason":R,"message":M}`, a resource stop, where `R` is
//!   `work` for a spent work budget, `cancelled` for a cancellation, or
//!   `size` for a source, input or result beyond what the reader or the
//!   transfer's 32-bit counts can hold. A stop leaves no partial result;
//! - `{"kind":"host","category":"internal","message":M}`, a bug in the
//!   package or this crate.
//!
//! The API is ordinary Rust on native targets, so it is tested without a
//! JavaScript engine.
//!
//! The wasm32 export `instance_memory` is internal to the package and absent
//! from its published declarations: it gives the instance's memory, which the
//! package measures after each call. With the off-by-default `fault-injection`
//! feature, the internal exports `armTrap` and `armStackOverflow` let the
//! package's tests force the trap that a bug would cause and the `RangeError`
//! of an exhausted engine stack; the published module never has them.
//!
//! The module is linked with an 8 MiB stack (`build.rs`) in place of the
//! target's 1 MiB, so that specs at the language's nesting limits fit.
pub mod library;
pub mod transfer;

use gecode_iris_core::{
    Data, Error, Failure, HostError, InstanceKey, Library, Params, ReadOptions, Selector, Spec,
};
use serde::Serialize;
use serde_json::json;
use std::borrow::Cow;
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
    /// Parses a reader spec after the libraries of the `libraries` frame,
    /// each of which may fail first with its own language envelope.
    pub fn parse(source: &[u8], origin: &str, libraries: &[u8]) -> Result<SpecHandle, String> {
        trap_if_armed();
        let libraries = to_libraries(libraries)?;
        Spec::parse_with_libraries(source, origin, &libraries)
            .map(|spec| Self { spec })
            .map_err(failure_envelope)
    }

    /// Reads one instance. `params` holds name/value pairs, flattened in
    /// caller order. `selector` is `{"index":N}`, `{"key_int":N}` or
    /// `{"key_string":S}`, or absent to require exactly one instance.
    /// `max_work` bounds the work of the read, or is absent for no bound.
    pub fn read(
        &self,
        input: &[u8],
        origin: &str,
        params: Vec<String>,
        selector: Option<String>,
        max_work: Option<u64>,
    ) -> Result<Vec<u8>, String> {
        trap_if_armed();
        let options = read_options(max_work);
        encode(&self.select(input, origin, params, selector, &options)?)
    }

    /// Reads one instance, with the same arguments as `read`, and renders
    /// it as dzn text. Rendering continues the read's work budget.
    pub fn dzn(
        &self,
        input: &[u8],
        origin: &str,
        params: Vec<String>,
        selector: Option<String>,
        max_work: Option<u64>,
    ) -> Result<String, String> {
        trap_if_armed();
        let options = read_options(max_work);
        self.select(input, origin, params, selector, &options)?
            .to_dzn_with_options(&options)
            .map_err(failure_envelope)
    }

    /// Reads every instance of an input, with the same arguments as `read`
    /// apart from the selector.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = readAll))]
    pub fn read_all(
        &self,
        input: &[u8],
        origin: &str,
        params: Vec<String>,
        max_work: Option<u64>,
    ) -> Result<Vec<u8>, String> {
        trap_if_armed();
        let instances = self
            .spec
            .read_all_with_options(input, origin, &to_params(params)?, &read_options(max_work))
            .map_err(failure_envelope)?;
        let schema = transfer::encode_schema(instances.schema()).map_err(transfer_failure)?;
        let mut out = Vec::new();
        push_length(&mut out, instances.len())?;
        push_length(&mut out, schema.len())?;
        out.extend_from_slice(&schema);
        for data in &instances {
            let transfer = encode(data)?;
            push_length(&mut out, transfer.len())?;
            out.extend_from_slice(&transfer);
        }
        Ok(out)
    }

    /// Lists the instances of an input, with the same arguments as `read_all`.
    /// Discarded instances count towards the work budget.
    pub fn catalog(
        &self,
        input: &[u8],
        origin: &str,
        params: Vec<String>,
        max_work: Option<u64>,
    ) -> Result<String, String> {
        trap_if_armed();
        let catalog = self
            .spec
            .catalog_with_options(input, origin, &to_params(params)?, &read_options(max_work))
            .map_err(failure_envelope)?;
        let document = catalog.to_json().map_err(internal)?;
        let entries = catalog
            .entries()
            .iter()
            .map(|entry| {
                Ok(Entry {
                    index: entry.index(),
                    key: entry.key().map(|key| match key {
                        InstanceKey::Int(value) => Key::Int(value.to_string()),
                        InstanceKey::String(value) => Key::String(value),
                    }),
                    rejection: entry.rejection().map(Envelope::new).transpose()?,
                })
            })
            .collect::<Result<_, String>>()?;
        serde_json::to_string(&Entries {
            document: String::from_utf8_lossy(&document),
            entries,
        })
        .map_err(internal)
    }

    /// The schema of the record that a read returns, in the layout of
    /// [`transfer::encode_schema`].
    pub fn schema(&self) -> Result<Vec<u8>, String> {
        transfer::encode_schema(self.spec.schema()).map_err(transfer_failure)
    }

    /// The schema of the instance key, an int or a string that may be
    /// optional, or absent when instances have no key.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = keySchema))]
    pub fn key_schema(&self) -> Result<Option<Vec<u8>>, String> {
        self.spec
            .key_schema()
            .map(transfer::encode_schema)
            .transpose()
            .map_err(transfer_failure)
    }
}

impl SpecHandle {
    /// The instance that `selector` selects, or the only one.
    fn select(
        &self,
        input: &[u8],
        origin: &str,
        params: Vec<String>,
        selector: Option<String>,
        options: &ReadOptions,
    ) -> Result<Data, String> {
        let params = to_params(params)?;
        match selector {
            Some(text) => {
                self.spec
                    .read_instance(input, origin, &params, &to_selector(&text)?, options)
            }
            None => self.spec.read_with_options(input, origin, &params, options),
        }
        .map_err(failure_envelope)
    }
}

/// The options of an operation with the work budget `max_work`. The package
/// checks cancellation before the call, so the reader gets no token.
fn read_options(max_work: Option<u64>) -> ReadOptions {
    let mut options = ReadOptions::default();
    options.max_work = max_work;
    options
}

/// Internal: the instance's `WebAssembly.Memory`.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = instanceMemory)]
pub fn instance_memory() -> wasm_bindgen::JsValue {
    wasm_bindgen::memory()
}

#[cfg(all(target_arch = "wasm32", feature = "fault-injection"))]
static TRAP_ARMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Internal, for the package's tests: the next `parse`, `read`, `readAll`,
/// `catalog` or `dzn` traps with `unreachable`, as a panic does under `panic = "abort"`.
#[cfg(all(target_arch = "wasm32", feature = "fault-injection"))]
#[wasm_bindgen(js_name = armTrap)]
pub fn arm_trap() {
    TRAP_ARMED.store(true, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(all(target_arch = "wasm32", feature = "fault-injection"))]
static OVERFLOW_ARMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Internal, for the package's tests: the next `parse`, `read`, `readAll`,
/// `catalog` or `dzn` recurses until the engine's stack runs out, which the
/// engine reports as a `RangeError` rather than a trap.
#[cfg(all(target_arch = "wasm32", feature = "fault-injection"))]
#[wasm_bindgen(js_name = armStackOverflow)]
pub fn arm_stack_overflow() {
    OVERFLOW_ARMED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// One more call for each level, until the engine's stack runs out first.
#[cfg(all(target_arch = "wasm32", feature = "fault-injection"))]
fn recurse(depth: u64) -> u64 {
    if depth == u64::MAX {
        return depth;
    }
    std::hint::black_box(recurse(std::hint::black_box(depth + 1))).wrapping_add(1)
}

fn trap_if_armed() {
    #[cfg(all(target_arch = "wasm32", feature = "fault-injection"))]
    if TRAP_ARMED.swap(false, std::sync::atomic::Ordering::Relaxed) {
        core::arch::wasm32::unreachable();
    }
    #[cfg(all(target_arch = "wasm32", feature = "fault-injection"))]
    if OVERFLOW_ARMED.swap(false, std::sync::atomic::Ordering::Relaxed) {
        std::hint::black_box(recurse(0));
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

/// Decodes and parses the library frame of `parse`, in order. A malformed
/// frame is a bug in the package; a library that fails to parse is a
/// language envelope.
fn to_libraries(frame: &[u8]) -> Result<Vec<Library>, String> {
    let malformed = || host("internal", "malformed library frame");
    let mut rest = frame;
    let mut libraries = Vec::new();
    while !rest.is_empty() {
        let origin = take_chunk(&mut rest).ok_or_else(malformed)?;
        let origin = std::str::from_utf8(origin).map_err(|_| malformed())?;
        let text = take_chunk(&mut rest).ok_or_else(malformed)?;
        let library =
            Library::parse(text, origin).map_err(|error| failure_envelope(error.into()))?;
        libraries.push(library);
    }
    Ok(libraries)
}

/// Splits a `u32` little-endian length and that many bytes off `rest`.
fn take_chunk<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (length, tail) = rest.split_first_chunk::<4>()?;
    let length = usize::try_from(u32::from_le_bytes(*length)).ok()?;
    let (chunk, tail) = tail.split_at_checked(length)?;
    *rest = tail;
    Some(chunk)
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
    let length =
        u32::try_from(length).map_err(|_| transfer_failure(transfer::TransferError::TooLarge))?;
    out.extend_from_slice(&length.to_le_bytes());
    Ok(())
}

fn encode(data: &Data) -> Result<Vec<u8>, String> {
    transfer::encode(data).map_err(transfer_failure)
}

/// A result beyond the transfer's 32-bit counts is a resource stop; other
/// transfer errors are bugs.
fn transfer_failure(error: transfer::TransferError) -> String {
    match error {
        transfer::TransferError::TooLarge => stop("size", &error.to_string()),
        other => internal(other),
    }
}

/// The envelope of a failure of gecode-iris-core.
pub(crate) fn failure_envelope(failure: Failure) -> String {
    match failure {
        Failure::Language(error) => Envelope::new(&error)
            .and_then(|envelope| serde_json::to_string(&envelope).map_err(internal))
            .unwrap_or_else(|failure| failure),
        Failure::Host(error @ HostError::ResourceLimit) => stop("work", &error.to_string()),
        Failure::Host(error @ HostError::Nesting(_)) => stop("nesting", &error.to_string()),
        Failure::Host(error @ HostError::Cancelled) => stop("cancelled", &error.to_string()),
        Failure::Host(error @ HostError::SourceTooLarge { .. }) => stop("size", &error.to_string()),
        other => internal(other),
    }
}

/// The JSON of [`SpecHandle::catalog`].
#[derive(Serialize)]
struct Entries<'a> {
    document: Cow<'a, str>,
    entries: Vec<Entry<'a>>,
}

#[derive(Serialize)]
struct Entry<'a> {
    index: u64,
    key: Option<Key<'a>>,
    rejection: Option<Envelope>,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum Key<'a> {
    Int(String),
    String(&'a str),
}

/// The language envelope of an error.
#[derive(Serialize)]
struct Envelope {
    kind: &'static str,
    document: String,
    diagnostic: String,
    statement: Option<usize>,
}

impl Envelope {
    fn new(error: &Error) -> Result<Self, String> {
        let document = error.to_json().map_err(internal)?;
        Ok(Self {
            kind: "language",
            document: String::from_utf8(document).map_err(internal)?,
            diagnostic: error.to_string(),
            statement: error
                .owner()
                .or_else(|| error.spec_span().map(|span| span.start)),
        })
    }
}

pub(crate) fn internal(error: impl std::fmt::Display) -> String {
    host("internal", &error.to_string())
}

fn host(category: &str, message: &str) -> String {
    json!({"kind": "host", "category": category, "message": message}).to_string()
}

fn stop(reason: &str, message: &str) -> String {
    json!({"kind": "stop", "reason": reason, "message": message}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn envelope(failure: &str) -> serde_json::Value {
        serde_json::from_str(failure).unwrap()
    }

    #[test]
    fn sizes_beyond_the_reader_or_the_transfer_are_size_stops() {
        let Some(len) = usize::try_from(u32::MAX).unwrap().checked_add(1) else {
            return;
        };
        let source = envelope(&failure_envelope(HostError::SourceTooLarge { len }.into()));
        let frame = envelope(&push_length(&mut Vec::new(), len).unwrap_err());
        let transfer = envelope(&transfer_failure(transfer::TransferError::TooLarge));
        for stop in [source, frame, transfer] {
            assert_eq!(stop["kind"], "stop");
            assert_eq!(stop["reason"], "size");
        }
    }

    #[test]
    fn cancellation_is_a_cancelled_stop() {
        let stop = envelope(&failure_envelope(HostError::Cancelled.into()));
        assert_eq!(
            (&stop["kind"], &stop["reason"]),
            (&"stop".into(), &"cancelled".into())
        );
    }
}
