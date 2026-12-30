use crate::render::{Order, Sequence};
use crate::{ContextWitness, Data, Error, InputSpan, Location, PathElement};
use serde::Serialize;
use std::io::Write;
impl Data {
    pub fn to_json(&self) -> Result<Vec<u8>, serde_json::Error> {
        let mut out = Vec::new();
        self.write_json(&mut out)?;
        Ok(out)
    }
    /// Write the canonical schema and data document, followed by a newline.
    pub fn write_json(&self, out: &mut impl Write) -> Result<(), serde_json::Error> {
        let order = Order::new(self.record().schema());
        serde_json::to_writer(&mut *out, &self.record().document(&order))?;
        out.write_all(b"\n").map_err(serde_json::Error::io)
    }
}
impl Error {
    /// The error document, without a final newline.
    pub fn to_json(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(&self.document())
    }
    /// The error document, which borrows from this error.
    pub(crate) fn document(&self) -> impl Serialize + '_ {
        let details = &*self.details;
        ErrorDocument {
            class: class(self.code.as_str()),
            code: self.code.as_str(),
            context: Sequence(|| details.witnesses.iter().map(witness)),
            input_span: input_span(details.input_span.as_ref(), details.input_location.as_ref()),
            instance: details.instance,
            iris: "1.0",
            message: &details.message,
            path: details.path.as_deref(),
            spec_span: details.spec_span.map(|range| {
                span(
                    range.start().into(),
                    range.end().into(),
                    details.spec_location.as_ref(),
                )
            }),
        }
    }
}
/// The members of the documents below are in the order of their names.
#[derive(Serialize)]
struct ErrorDocument<'a, C> {
    class: &'static str,
    code: &'static str,
    context: C,
    input_span: Option<SpanDocument<'a>>,
    instance: Option<u64>,
    iris: &'static str,
    message: &'a str,
    path: Option<&'a [PathElement]>,
    spec_span: Option<SpanDocument<'a>>,
}
#[derive(Serialize)]
struct WitnessDocument<'a> {
    input_span: Option<SpanDocument<'a>>,
    path: &'a [PathElement],
}
#[derive(Serialize)]
struct SpanDocument<'a> {
    column: Option<usize>,
    end: usize,
    line: Option<usize>,
    origin: Option<&'a str>,
    start: usize,
}
/// The class of the errors with `code`.
fn class(code: &str) -> &'static str {
    if code.starts_with("E-SOURCE-") || code.starts_with("E-LIBRARY-") || code == "E-SPEC-UTF8" {
        "source"
    } else if code.starts_with("E-EXPORT-") {
        "export"
    } else if code.starts_with("E-INPUT-") || code == "E-TRAILING-INPUT" {
        "input"
    } else if code.starts_with("E-STRUCTURE-") || code == "E-NO-PROGRESS" {
        "structure"
    } else if code.starts_with("E-CHECK-") {
        "check"
    } else if code.starts_with("E-CALL-") {
        "caller"
    } else {
        "evaluation"
    }
}
fn witness(witness: &ContextWitness) -> WitnessDocument<'_> {
    WitnessDocument {
        input_span: input_span(witness.input_span.as_ref(), witness.input_location.as_ref()),
        path: &witness.path,
    }
}
/// The input span at `location`.
fn input_span<'a>(
    bytes: Option<&InputSpan>,
    location: Option<&'a Location>,
) -> Option<SpanDocument<'a>> {
    bytes.map(|InputSpan { bytes }| span(bytes.start, bytes.end, location))
}
fn span(start: usize, end: usize, location: Option<&Location>) -> SpanDocument<'_> {
    SpanDocument {
        column: location.and_then(|location| location.column),
        end,
        line: location.and_then(|location| location.line),
        origin: location.and_then(|location| location.origin.as_deref()),
        start,
    }
}
