use crate::{Data, Error, Failure, HostError, ReadOptions, cancellation::Work};
use std::fmt::{Display, Write as _};
use std::io::Write;

mod float;
mod translation;

impl Data {
    /// The dzn document of this data.
    ///
    /// It follows the translation of the Specification's dzn section, chosen
    /// once from the result schema. A schema outside the export subset
    /// fails with `E-EXPORT-SCHEMA` and an unusable or colliding name with
    /// `E-EXPORT-NAME`, at the first such schema path. A string that holds
    /// NUL, which MiniZinc cannot, fails with `E-EXPORT-VALUE` at the first
    /// such value. This renders without a work budget or cancellation; see
    /// [`Data::to_dzn_with_options`].
    pub fn to_dzn(&self) -> Result<String, Error> {
        self.to_dzn_with_options(&ReadOptions::default())
            .map_err(|failure| match failure {
                Failure::Language(error) => error,
                other => unreachable!("rendering without limits cannot stop: {other}"),
            })
    }

    /// [`Data::to_dzn`] within the work budget and cancellation of
    /// `options`. The budget continues from the work that the read of this
    /// data charged, so the read's options bound the whole operation, as a
    /// dzn command performs it. Rendering charges one unit for every value
    /// it reaches and every value it writes; a spent budget fails with
    /// [`HostError::ResourceLimit`] and a cancellation with
    /// [`HostError::Cancelled`], and no partial text is returned.
    pub fn to_dzn_with_options(&self, options: &ReadOptions) -> Result<String, Failure> {
        translation::render(&self.record, &mut Work::resumed(options, self.work))
    }

    /// Write [`Data::to_dzn`] to `out`. Nothing is written when export
    /// fails; an I/O failure is [`HostError::Io`].
    pub fn write_dzn(&self, out: &mut impl Write) -> Result<(), Failure> {
        let document = self.to_dzn()?;
        out.write_all(document.as_bytes())
            .map_err(|error| HostError::Io(error).into())
    }
}

/// Append `text` as a quoted MiniZinc string, with backslash, quote and
/// control escapes.
fn push_quoted(out: &mut String, text: &str) {
    out.push('"');
    if !text.contains(|symbol: char| symbol < ' ' || symbol == '"' || symbol == '\\') {
        out.push_str(text);
        out.push('"');
        return;
    }
    for symbol in text.chars() {
        match symbol {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\0'..='\u{1f}' => push(out, format_args!("\\x{:02x}", u32::from(symbol))),
            _ => out.push(symbol),
        }
    }
    out.push('"');
}

/// Append `value` in decimal.
fn push_int(out: &mut String, value: i64) {
    out.push_str(itoa::Buffer::new().format(value));
}

/// Append `value` as it displays, without a string of its own.
fn push(out: &mut String, value: impl Display) {
    write!(out, "{value}").expect("a string takes any text");
}

// Frozen by appendix B.2, independently of installed MiniZinc versions.
const KEYWORDS: &[&str] = &[
    "ann",
    "annotation",
    "any",
    "array",
    "bool",
    "case",
    "constraint",
    "default",
    "diff",
    "div",
    "else",
    "elseif",
    "endif",
    "enum",
    "false",
    "float",
    "function",
    "if",
    "in",
    "include",
    "int",
    "intersect",
    "let",
    "list",
    "maximize",
    "minimize",
    "mod",
    "not",
    "of",
    "op",
    "opt",
    "output",
    "par",
    "predicate",
    "record",
    "satisfy",
    "set",
    "solve",
    "string",
    "subset",
    "superset",
    "symdiff",
    "test",
    "then",
    "true",
    "tuple",
    "type",
    "union",
    "var",
    "where",
    "xor",
];
