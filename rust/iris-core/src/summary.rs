use crate::Data;
use std::io::{self, Write};

pub fn write_summary(
    out: &mut impl Write,
    path: &str,
    format: Option<&str>,
    data: &Data,
) -> io::Result<()> {
    write!(out, "{path}")?;
    if let Some(name) = format {
        write!(out, " [{name}]")?;
    }
    writeln!(out)?;
    write_record(out, data.record(), usize::MAX)
}

fn write_record(
    out: &mut impl Write,
    record: &crate::record::RecordData,
    limit: usize,
) -> io::Result<()> {
    let fields = record.root().fields().expect("reader root is a record");
    let count = fields.len();
    for (field, value) in fields.take(limit) {
        write!(out, "  {}: ", short_text(&field.name).escape_debug())?;
        write_field(out, &field.schema, value)?;
    }
    if count > limit {
        writeln!(out, "  … ({} fields omitted)", count - limit)?;
    }
    Ok(())
}

fn write_field(
    out: &mut impl Write,
    schema: &gecode_iris_sema::prepare::Schema,
    value: crate::record::RecordRef<'_>,
) -> io::Result<()> {
    use gecode_iris_sema::prepare::Schema;
    match schema {
        Schema::Int => writeln!(out, "int {}", value.as_int().expect("integer schema")),
        Schema::BigInt => writeln!(
            out,
            "bigint {}",
            short_text(value.as_bigint().expect("bigint schema").as_str())
        ),
        Schema::Float => writeln!(out, "float {:?}", value.as_float().expect("float schema")),
        Schema::Decimal { places } => writeln!(
            out,
            "decimal {}",
            decimal_text(value.as_int().expect("decimal schema"), *places)
        ),
        Schema::Bool => writeln!(out, "bool {}", value.as_bool().expect("boolean schema")),
        Schema::String => writeln!(
            out,
            "string {:?}",
            short_text(value.as_str().expect("string schema"))
        ),
        Schema::Array(_) => writeln!(out, "array {}", value.len().expect("array schema")),
        Schema::Matrix(element) => {
            let (rows, columns) = match **element {
                Schema::Float => value.as_float_matrix().expect("float matrix").shape(),
                Schema::BigInt => value.as_bigint_matrix().expect("bigint matrix").shape(),
                _ => value.as_int_matrix().expect("int matrix").shape(),
            };
            writeln!(out, "matrix {rows}x{columns}")
        }
        Schema::Record(_) => writeln!(out, "record"),
        Schema::Variant(_) => writeln!(
            out,
            "variant {}",
            short_text(&value.arm().expect("variant schema").tag)
        ),
        Schema::Optional(element) => match value.optional().expect("optional schema") {
            Some(value) => write_field(out, element, value),
            None => writeln!(out, "absent"),
        },
        _ => unreachable!("a schema that this crate does not know"),
    }
}

/// The exact decimal text of `value` in units of 10 to the power
/// `-places`.
fn decimal_text(value: i64, places: u8) -> String {
    let digits = value.unsigned_abs().to_string();
    let places = usize::from(places);
    let sign = if value < 0 { "-" } else { "" };
    if places == 0 {
        return format!("{sign}{digits}");
    }
    let digits = format!("{digits:0>width$}", width = places + 1);
    let (whole, fraction) = digits.split_at(digits.len() - places);
    format!("{sign}{whole}.{fraction}")
}

/// Fixed editor limits bound the fields, strings and bytes of a preview.
pub const PREVIEW_ENTRIES: usize = 64;
pub const PREVIEW_SCALARS: usize = 160;
pub const PREVIEW_BYTES: usize = 16 * 1024;

/// Limit before quoting/escaping so huge names and strings never enter a buffer.
pub fn short_text(text: &str) -> String {
    let mut chars = text.chars();
    let mut out: String = chars.by_ref().take(PREVIEW_SCALARS).collect();
    if chars.next().is_some() {
        out.pop();
        out.push('…');
    }
    out
}

/// Render a bounded summary for editor caches; reading itself is never truncated.
pub fn preview(label: &str, format: Option<&str>, data: &Data) -> String {
    let mut out = Vec::new();
    write!(out, "{}", short_text(label).escape_debug()).expect("Vec write");
    if let Some(format) = format {
        write!(out, " [{}]", short_text(format).escape_debug()).expect("Vec write");
    }
    writeln!(out).expect("Vec write");
    write_record(&mut out, data.record(), PREVIEW_ENTRIES).expect("Vec write");
    finish_preview(out)
}

fn finish_preview(out: Vec<u8>) -> String {
    let mut text = String::from_utf8(out).expect("summary is UTF-8");
    if text.len() > PREVIEW_BYTES {
        let mut end = PREVIEW_BYTES - "\n… (preview truncated)".len();
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push_str("\n… (preview truncated)");
    }
    text
}
