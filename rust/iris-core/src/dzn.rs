use crate::{
    Data, Error, ErrorCode, Failure, HostError, PathElement, ReadOptions, Value,
    cancellation::Work, value::LeafStorage,
};
use std::{
    io::{self, Write},
    ops::Range,
};

mod float;
#[cfg(test)]
mod tests;
mod translation;

impl Data {
    /// The dzn document of this data.
    ///
    /// Read data follows the translation of the Specification's dzn section,
    /// chosen once from the result schema. A schema outside the export subset
    /// fails with `E-EXPORT-SCHEMA` and an unusable or colliding name with
    /// `E-EXPORT-NAME`, at the first such schema path. A string that holds
    /// NUL, which MiniZinc cannot, fails with `E-EXPORT-VALUE` at the first
    /// such value. This renders without a work budget or cancellation; see
    /// [`Data::to_dzn_with_options`].
    ///
    /// Data that a host built from flat entries renders as the 0.1 appendix
    /// B did: entries in definition order, a name that is not an identifier
    /// `[A-Za-z][A-Za-z0-9_]*` quoted, and one that MiniZinc cannot quote
    /// (empty, or with an apostrophe, line feed, carriage return or NUL)
    /// failing with `E-EXPORT-NAME`.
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
    /// [`HostError::Cancelled`], and no partial text is returned. Data built
    /// from entries is checked once before it renders.
    pub fn to_dzn_with_options(&self, options: &ReadOptions) -> Result<String, Failure> {
        let mut work = Work::resumed(options, self.work);
        if let Some(record) = &self.record {
            return translation::render(record, &mut work);
        }
        work.charge()?;
        if let Some(entry) = self.entries.iter().find(|entry| !is_quotable(&entry.name)) {
            return Err(unquotable_name(&entry.name).into());
        }
        let mut out = Vec::new();
        Writer::new(&mut out)
            .write_data(self)
            .expect("writing to a vector cannot fail");
        Ok(String::from_utf8(out).expect("dzn of UTF-8 names and strings is UTF-8"))
    }

    /// Write [`Data::to_dzn`] to `out`. Nothing is written when export
    /// fails; an I/O failure is [`HostError::Io`].
    pub fn write_dzn(&self, out: &mut impl Write) -> Result<(), Failure> {
        let document = self.to_dzn()?;
        out.write_all(document.as_bytes())
            .map_err(|error| HostError::Io(error).into())
    }
}

/// Whether `name` is a MiniZinc identifier that needs no quotes (§B.2).
fn is_plain(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        && !KEYWORDS.contains(&name)
}

/// Whether MiniZinc accepts `name` between single quotes.
fn is_quotable(name: &str) -> bool {
    !name.is_empty()
        && !name
            .bytes()
            .any(|byte| matches!(byte, b'\'' | b'\n' | b'\r' | 0))
}

/// The error for an entry name that dzn cannot spell, showing the name as a
/// dzn string.
fn unquotable_name(name: &str) -> Error {
    let mut error = Error::new(
        ErrorCode::Registered("E-EXPORT-NAME"),
        format!(
            "entry name {} has no dzn form: a quoted name must be nonempty and contain no \
             apostrophe, line feed, carriage return, or NUL",
            quoted(name)
        ),
    );
    error.details.path = Some(vec![PathElement::Field(name.into())]);
    error
}

/// `text` as a quoted MiniZinc string, with backslash, quote and control
/// escapes.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for symbol in text.chars() {
        match symbol {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\0'..='\u{1f}' => out.push_str(&format!("\\x{:02x}", u32::from(symbol))),
            _ => out.push(symbol),
        }
    }
    out.push('"');
    out
}

struct Writer<'a, W> {
    out: &'a mut W,
    #[cfg(test)]
    work: usize,
}
impl<'a, W: Write> Writer<'a, W> {
    fn new(out: &'a mut W) -> Self {
        Self {
            out,
            #[cfg(test)]
            work: 0,
        }
    }
    fn write_data(&mut self, data: &Data) -> io::Result<()> {
        for entry in &data.entries {
            let value = &entry.value;
            let shape = self.rectangular_shape(value);
            if shape.is_none() {
                self.write_type_comment(&entry.name, value)?;
            }
            self.write_name(&entry.name)?;
            self.write_bytes(b" = ")?;
            match shape {
                Some(shape) => self.write_rectangular(value, &shape)?,
                None => self.write_nested(value)?,
            }
            self.write_bytes(b";\n")?;
        }
        Ok(())
    }
    fn count_work(&mut self, _units: usize) {
        #[cfg(test)]
        {
            self.work += _units;
        }
    }
    fn write_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.count_work(bytes.len());
        self.out.write_all(bytes)
    }
    fn write_name(&mut self, name: &str) -> io::Result<()> {
        let plain = is_plain(name);
        if !plain {
            self.write_bytes(b"'")?;
        }
        self.write_bytes(name.as_bytes())?;
        if !plain {
            self.write_bytes(b"'")?;
        }
        Ok(())
    }
    // At most six levels need shape inspection. All rows at a level share one
    // offset table, so this includes rows under different parents.
    fn rectangular_shape(&mut self, value: &Value) -> Option<Vec<usize>> {
        if value.depth() > 6 {
            return None;
        }
        let mut shape = Vec::with_capacity(value.depth());
        for level in &value.levels {
            self.count_work(1);
            let extent = level.offsets.get(1).copied().unwrap_or(0);
            for row in level.offsets.windows(2) {
                self.count_work(1);
                if row[1] - row[0] != extent {
                    return None;
                }
            }
            shape.push(extent);
        }
        Some(shape)
    }
    fn write_type_comment(&mut self, name: &str, value: &Value) -> io::Result<()> {
        self.write_bytes(b"% ")?;
        self.write_bytes(name.as_bytes())?;
        self.write_bytes(b": ")?;
        for _ in 1..value.depth() {
            self.write_bytes(b"array[int] of tuple(")?;
        }
        self.write_bytes(b"array[int] of ")?;
        self.write_bytes(value.value_type().as_bytes())?;
        for _ in 1..value.depth() {
            self.write_bytes(b")")?;
        }
        self.write_bytes(b"\n")
    }
    fn write_rectangular(&mut self, value: &Value, shape: &[usize]) -> io::Result<()> {
        match shape {
            [] => self.write_leaf(value, 0),
            [_] => self.write_leaves(value),
            [rows, columns] if *rows > 0 && *columns > 0 => {
                self.write_bytes(b"[| ")?;
                for index in 0..value.leaf_count() {
                    if index > 0 {
                        self.write_bytes(if index % columns == 0 {
                            b"\n  | "
                        } else {
                            b", "
                        })?;
                    }
                    self.write_leaf(value, index)?;
                }
                self.write_bytes(b" |]")
            }
            _ => {
                self.write_bytes(format!("array{}d(", shape.len()).as_bytes())?;
                for extent in shape {
                    self.write_bytes(format!("1..{extent}, ").as_bytes())?;
                }
                self.write_leaves(value)?;
                self.write_bytes(b")")
            }
        }
    }
    fn write_leaves(&mut self, value: &Value) -> io::Result<()> {
        self.write_bytes(b"[")?;
        for index in 0..value.leaf_count() {
            if index > 0 {
                self.write_bytes(b", ")?;
            }
            self.write_leaf(value, index)?;
        }
        self.write_bytes(b"]")
    }
    fn write_nested(&mut self, value: &Value) -> io::Result<()> {
        struct Array {
            rows: Range<usize>,
            started: bool,
        }
        self.write_bytes(b"[")?;
        let mut open = vec![Array {
            rows: 0..value.levels[0].offsets[1],
            started: false,
        }];
        while let Some(array) = open.last_mut() {
            self.count_work(1);
            if let Some(row) = array.rows.next() {
                if std::mem::replace(&mut array.started, true) {
                    self.write_bytes(b", ")?;
                }
                let level = open.len();
                if level == value.depth() {
                    self.write_leaf(value, row)?;
                } else {
                    self.write_bytes(b"([")?;
                    let offsets = &value.levels[level].offsets;
                    open.push(Array {
                        rows: offsets[row]..offsets[row + 1],
                        started: false,
                    });
                }
            } else {
                open.pop();
                self.write_bytes(if open.is_empty() { b"]" } else { b"],)" })?;
            }
        }
        Ok(())
    }
    fn write_leaf(&mut self, value: &Value, index: usize) -> io::Result<()> {
        self.count_work(1);
        match &value.leaves {
            LeafStorage::Int(values) => self.write_bytes(values[index].to_string().as_bytes()),
            LeafStorage::Float(values) => {
                let (text, attempts) = float::format(values[index]);
                self.count_work(attempts);
                self.write_bytes(text.as_bytes())
            }
            LeafStorage::String(values) => self.write_string(&values[index]),
        }
    }
    fn write_string(&mut self, text: &str) -> io::Result<()> {
        self.write_bytes(quoted(text).as_bytes())
    }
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
