use crate::{Data, Error, InputSpan, Location};
use std::io::Write;
impl Data {
    pub fn to_json(&self) -> Result<Vec<u8>, serde_json::Error> {
        let mut out = Vec::new();
        self.write_json(&mut out)?;
        Ok(out)
    }
    /// Write the canonical schema and data document, followed by a newline.
    pub fn write_json(&self, out: &mut impl Write) -> Result<(), serde_json::Error> {
        let record = self.record().ok_or_else(|| {
            serde_json::Error::io(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "data built with `Data::from_entries` has no JSON form in Iris 1.0",
            ))
        })?;
        serde_json::to_writer(&mut *out, &record.canonical())?;
        out.write_all(b"\n").map_err(serde_json::Error::io)
    }
}
impl Error {
    /// The error document, without a final newline.
    pub fn to_json(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(&self.document())
    }
    /// The error document as a JSON value.
    pub(crate) fn document(&self) -> serde_json::Value {
        let code = self.code.as_str();
        let class = if code.starts_with("E-SOURCE-")
            || code.starts_with("E-LIBRARY-")
            || code == "E-SPEC-UTF8"
        {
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
        };
        let spec_location = self.details.spec_location.as_ref();
        let spec_span = self.details.spec_span.map(|range| {
            serde_json::json!({
                "origin": spec_location.and_then(|l| l.origin.as_deref()),
                "start": usize::from(range.start()),
                "end": usize::from(range.end()),
                "line": spec_location.and_then(|l| l.line),
                "column": spec_location.and_then(|l| l.column),
            })
        });
        let input = input_span(
            self.details.input_span.as_ref(),
            self.details.input_location.as_ref(),
        );
        let context: Vec<_> = self
            .details
            .witnesses
            .iter()
            .map(|witness| {
                serde_json::json!({
                    "path": witness.path,
                    "input_span": input_span(
                        witness.input_span.as_ref(),
                        witness.input_location.as_ref(),
                    ),
                })
            })
            .collect();
        serde_json::json!({
            "iris": "1.0",
            "code": code,
            "class": class,
            "message": self.details.message,
            "spec_span": spec_span,
            "input_span": input,
            "path": self.details.path,
            "instance": self.details.instance,
            "context": context,
        })
    }
}
/// The JSON of an input span at `location`.
fn input_span(span: Option<&InputSpan>, location: Option<&Location>) -> Option<serde_json::Value> {
    span.map(|span| {
        serde_json::json!({
            "origin": location.and_then(|l| l.origin.as_deref()),
            "start": span.bytes.start,
            "end": span.bytes.end,
            "line": location.and_then(|l| l.line),
            "column": location.and_then(|l| l.column),
        })
    })
}
