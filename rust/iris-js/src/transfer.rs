//! The binary layout that carries a read's root record from WebAssembly into
//! JavaScript.
//!
//! The layout holds the schema, then one column per schema node, both in the
//! schema's pre-order. A column holds the values of its node for every row in
//! document order, as gecode-iris-core stores them, so JavaScript follows
//! fields, indices and projections without building the whole tree.
//!
//! Every number is little-endian. Counts and offsets are `u32`, and each
//! numeric array starts at an 8-byte boundary of the buffer, so JavaScript can
//! view it in place as a `BigInt64Array`, `Float64Array` or `Uint32Array`.
//! Byte strings are padded with zeros to a 4-byte boundary.
//!
//! ```text
//! data    := FORMAT_VERSION schema column*
//! schema  := INT | FLOAT | DECIMAL places | BOOL | STRING | BIGINT
//!          | ARRAY schema | MATRIX schema | OPTIONAL schema
//!          | RECORD fields
//!          | VARIANT arm-count (tag-length tag-bytes fields)*
//! fields  := field-count (name-length name-bytes schema)*
//! column  := count pad8 i64{count}                              int, decimal
//!          | count pad8 f64{count}                              float
//!          | count u8{count} pad4                               bool, 0 or 1
//!          | count pad8 u32{count + 1} string-bytes pad4        string, bigint
//!          | count pad8 u32{count + 1}                          array, optional
//!          | count pad8 u32{count + 1} u32{2 * count}           matrix
//!          | count pad8 u32{count} u32{count}                   variant
//!          |                                                    record
//! ```
//!
//! A decimal holds its value in units of `10^-places`, as a direct read stores
//! it, and a matrix holds int, decimal, float or bigint cells. A bigint is its
//! canonical signed decimal digits, as a string column holds text.
//!
//! The `u32{count + 1}` of a string column are cumulative byte offsets into
//! its UTF-8 bytes. Those of an array column are cumulative offsets into the
//! rows of its element column, and those of a matrix column into the cells of
//! its element column, followed by the rows and columns of each matrix. An
//! optional column has the offsets of an array column whose rows hold no
//! element when absent and one when present, so its element column holds the
//! present values only. A record has no values of its own: row `r` of a
//! record is row `r` of each of its fields. Row `r` of a variant has the arm
//! of index `tags[r]` and is row `rows[r]` of that arm's record column. The
//! record columns of the arms follow the variant's column in arm order.
//!
//! [`encode_schema`] writes a schema alone, after the format version, as
//! `FORMAT_VERSION schema`: the result schema of a spec, the key schema of
//! its instances, and the instance schema of a `readAll` frame.
//!
//! `typescript/src/transfer.ts` decodes the same layout.
use gecode_iris_core::{
    AccessError, BigInt, Data,
    record::{Field, RecordRef, Schema},
};
use std::fmt;

pub const FORMAT_VERSION: u32 = 5;
const INT: u32 = 0;
const BOOL: u32 = 1;
const STRING: u32 = 2;
const ARRAY: u32 = 3;
const MATRIX: u32 = 4;
const RECORD: u32 = 5;
const OPTIONAL: u32 = 6;
const FLOAT: u32 = 7;
const DECIMAL: u32 = 8;
const BIGINT: u32 = 9;
const VARIANT: u32 = 10;

/// Data that cannot be encoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferError {
    /// The data has no root record; only flat 0.1 data lacked one.
    NoRecord,
    /// A count, offset or length does not fit in 32 bits.
    TooLarge,
    /// The stored values disagree with their schema.
    Access(AccessError),
}
impl fmt::Display for TransferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRecord => f.write_str("the data has no root record"),
            Self::TooLarge => f.write_str("data exceeds the 32-bit transfer limits"),
            Self::Access(error) => write!(f, "inconsistent data: {error}"),
        }
    }
}
impl std::error::Error for TransferError {}
impl From<AccessError> for TransferError {
    fn from(error: AccessError) -> Self {
        Self::Access(error)
    }
}

/// Encodes the root record of `data`.
pub fn encode(data: &Data) -> Result<Vec<u8>, TransferError> {
    let record = data.record().ok_or(TransferError::NoRecord)?;
    let mut columns = Vec::new();
    Column::allocate(record.schema(), &mut columns);
    collect(record.root(), 0, &mut columns)?;
    let mut out = Writer::default();
    out.u32(FORMAT_VERSION);
    write_schema(record.schema(), &mut out)?;
    for column in &columns {
        column.values.write(&mut out)?;
    }
    Ok(out.buffer)
}

/// Encodes `schema` alone, after the format version.
pub fn encode_schema(schema: &Schema) -> Result<Vec<u8>, TransferError> {
    let mut out = Writer::default();
    out.u32(FORMAT_VERSION);
    write_schema(schema, &mut out)?;
    Ok(out.buffer)
}

/// The column of one schema node. Its descendants follow it in pre-order, so
/// an array's or a matrix's element column is the next one, and a record's
/// first field column is the next one and each later field starts at the
/// `end` of the one before.
struct Column<'a> {
    values: Values<'a>,
    /// The index after the columns of this node's subtree.
    end: usize,
}

/// The values of one schema node, gathered in document order.
enum Values<'a> {
    Int(Vec<i64>),
    Float(Vec<f64>),
    Bool(Vec<bool>),
    /// Text, or the canonical digits of bigints.
    String(Vec<&'a str>),
    Array {
        offsets: Vec<usize>,
    },
    /// Row `r` is present when `offsets[r + 1] > offsets[r]`, and then it is
    /// row `offsets[r]` of the element column.
    Optional {
        offsets: Vec<usize>,
    },
    Matrix {
        offsets: Vec<usize>,
        shapes: Vec<(usize, usize)>,
    },
    Record,
    /// Row `r` is row `rows[r]` of the record of arm `tags[r]`, and arm `a`
    /// has `counts[a]` rows so far.
    Variant {
        tags: Vec<usize>,
        rows: Vec<usize>,
        counts: Vec<usize>,
    },
}

impl Column<'_> {
    /// Appends the columns of `schema`'s subtree in pre-order.
    fn allocate(schema: &Schema, columns: &mut Vec<Self>) {
        let id = columns.len();
        let values = match schema {
            Schema::Int | Schema::Decimal { .. } => Values::Int(Vec::new()),
            Schema::Float => Values::Float(Vec::new()),
            Schema::Bool => Values::Bool(Vec::new()),
            Schema::String | Schema::BigInt => Values::String(Vec::new()),
            Schema::Array(_) => Values::Array { offsets: vec![0] },
            Schema::Optional(_) => Values::Optional { offsets: vec![0] },
            Schema::Matrix(_) => Values::Matrix {
                offsets: vec![0],
                shapes: Vec::new(),
            },
            Schema::Record(_) => Values::Record,
            Schema::Variant(arms) => Values::Variant {
                tags: Vec::new(),
                rows: Vec::new(),
                counts: vec![0; arms.len()],
            },
        };
        columns.push(Column {
            values,
            end: id + 1,
        });
        match schema {
            Schema::Array(element) | Schema::Matrix(element) | Schema::Optional(element) => {
                Self::allocate(element, columns)
            }
            Schema::Record(fields) => Self::allocate_fields(fields, columns),
            Schema::Variant(arms) => {
                for arm in arms {
                    let record = columns.len();
                    columns.push(Column {
                        values: Values::Record,
                        end: record + 1,
                    });
                    Self::allocate_fields(&arm.fields, columns);
                    columns[record].end = columns.len();
                }
            }
            Schema::Int
            | Schema::BigInt
            | Schema::Float
            | Schema::Decimal { .. }
            | Schema::Bool
            | Schema::String => {}
        }
        columns[id].end = columns.len();
    }
    /// Appends the columns of each of `fields` in order.
    fn allocate_fields(fields: &[Field], columns: &mut Vec<Self>) {
        fields
            .iter()
            .for_each(|field| Self::allocate(&field.schema, columns));
    }
}

impl Values<'_> {
    fn write(&self, out: &mut Writer) -> Result<(), TransferError> {
        match self {
            Self::Int(values) => {
                out.count(values.len())?;
                out.align8();
                values
                    .iter()
                    .for_each(|value| out.raw(&value.to_le_bytes()));
            }
            Self::Float(values) => {
                out.count(values.len())?;
                out.align8();
                values
                    .iter()
                    .for_each(|value| out.raw(&value.to_le_bytes()));
            }
            Self::Bool(values) => {
                out.count(values.len())?;
                values.iter().for_each(|&value| out.raw(&[u8::from(value)]));
                out.align4();
            }
            Self::String(values) => {
                out.count(values.len())?;
                let mut end = 0;
                let ends = values.iter().map(|value| {
                    end += value.len();
                    end
                });
                out.offsets(std::iter::once(0).chain(ends))?;
                values.iter().for_each(|value| out.raw(value.as_bytes()));
                out.align4();
            }
            Self::Array { offsets } | Self::Optional { offsets } => {
                out.count(offsets.len() - 1)?;
                out.offsets(offsets.iter().copied())?;
            }
            Self::Matrix { offsets, shapes } => {
                out.count(shapes.len())?;
                out.offsets(offsets.iter().copied())?;
                for &(rows, columns) in shapes {
                    out.count(rows)?;
                    out.count(columns)?;
                }
            }
            Self::Record => {}
            Self::Variant { tags, rows, .. } => {
                out.count(tags.len())?;
                out.offsets(tags.iter().copied())?;
                rows.iter().try_for_each(|row| out.count(*row))?;
            }
        }
        Ok(())
    }
}

/// Appends `value`, whose schema node owns column `id`, and everything
/// beneath it to their columns. The recursion is as deep as the schema.
fn collect<'a>(
    value: RecordRef<'a>,
    id: usize,
    columns: &mut [Column<'a>],
) -> Result<(), TransferError> {
    match &mut columns[id].values {
        Values::Int(values) => values.push(value.as_int()?),
        Values::Float(values) => values.push(value.as_float()?),
        Values::Bool(values) => values.push(value.as_bool()?),
        Values::String(values) => values.push(match value.schema() {
            Schema::BigInt => value.as_bigint()?.as_str(),
            _ => value.as_str()?,
        }),
        Values::Matrix { .. } => {
            // The cells go to the element column, which follows the matrix's.
            let (shape, count) = match &mut columns[id + 1].values {
                Values::Int(cells) => {
                    let matrix = value.as_int_matrix()?;
                    cells.extend_from_slice(matrix.cells());
                    (matrix.shape(), matrix.cells().len())
                }
                Values::Float(cells) => {
                    let matrix = value.as_float_matrix()?;
                    cells.extend_from_slice(matrix.cells());
                    (matrix.shape(), matrix.cells().len())
                }
                Values::String(cells) => {
                    let matrix = value.as_bigint_matrix()?;
                    cells.extend(matrix.cells().iter().map(BigInt::as_str));
                    (matrix.shape(), matrix.cells().len())
                }
                _ => return Err(AccessError::ExpectedMatrix.into()),
            };
            let Values::Matrix { offsets, shapes } = &mut columns[id].values else {
                unreachable!("matched above")
            };
            offsets.push(offsets[offsets.len() - 1] + count);
            shapes.push(shape);
        }
        Values::Array { offsets } => {
            offsets.push(offsets[offsets.len() - 1] + value.len()?);
            for element in value.iter()? {
                collect(element, id + 1, columns)?;
            }
        }
        Values::Optional { offsets } => {
            let present = value.optional()?;
            offsets.push(offsets[offsets.len() - 1] + usize::from(present.is_some()));
            if let Some(present) = present {
                collect(present, id + 1, columns)?;
            }
        }
        Values::Record => {
            let mut field_id = id + 1;
            for (_, field) in value.fields()? {
                collect(field, field_id, columns)?;
                field_id = columns[field_id].end;
            }
        }
        Values::Variant { tags, rows, counts } => {
            let Schema::Variant(arms) = value.schema() else {
                return Err(AccessError::ExpectedVariant.into());
            };
            let tag = &value.arm()?.tag;
            let arm = arms
                .iter()
                .position(|arm| arm.tag == *tag)
                .ok_or(AccessError::ExpectedVariant)?;
            tags.push(arm);
            rows.push(counts[arm]);
            counts[arm] += 1;
            // The fields of the selected arm go to that arm's record column.
            let mut record = id + 1;
            for _ in 0..arm {
                record = columns[record].end;
            }
            let mut field_id = record + 1;
            for (_, field) in value.fields()? {
                collect(field, field_id, columns)?;
                field_id = columns[field_id].end;
            }
        }
    }
    Ok(())
}

fn write_schema(schema: &Schema, out: &mut Writer) -> Result<(), TransferError> {
    match schema {
        Schema::Int => out.u32(INT),
        Schema::Float => out.u32(FLOAT),
        Schema::Decimal { places } => {
            out.u32(DECIMAL);
            out.u32(u32::from(*places));
        }
        Schema::Bool => out.u32(BOOL),
        Schema::String => out.u32(STRING),
        Schema::Array(element) => {
            out.u32(ARRAY);
            write_schema(element, out)?;
        }
        Schema::Matrix(element) => {
            out.u32(MATRIX);
            write_schema(element, out)?;
        }
        Schema::Optional(element) => {
            out.u32(OPTIONAL);
            write_schema(element, out)?;
        }
        Schema::BigInt => out.u32(BIGINT),
        Schema::Record(fields) => {
            out.u32(RECORD);
            write_fields(fields, out)?;
        }
        Schema::Variant(arms) => {
            out.u32(VARIANT);
            out.count(arms.len())?;
            for arm in arms {
                out.bytes(arm.tag.as_bytes())?;
                write_fields(&arm.fields, out)?;
            }
        }
    }
    Ok(())
}

fn write_fields(fields: &[Field], out: &mut Writer) -> Result<(), TransferError> {
    out.count(fields.len())?;
    for field in fields {
        out.bytes(field.name.as_bytes())?;
        write_schema(&field.schema, out)?;
    }
    Ok(())
}

#[derive(Default)]
struct Writer {
    buffer: Vec<u8>,
}
impl Writer {
    fn raw(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }
    fn u32(&mut self, value: u32) {
        self.raw(&value.to_le_bytes());
    }
    fn count(&mut self, value: usize) -> Result<(), TransferError> {
        self.u32(u32::try_from(value).map_err(|_| TransferError::TooLarge)?);
        Ok(())
    }
    /// Cumulative offsets, starting at an 8-byte boundary.
    fn offsets(&mut self, mut offsets: impl Iterator<Item = usize>) -> Result<(), TransferError> {
        self.align8();
        offsets.try_for_each(|offset| self.count(offset))
    }
    /// A length-prefixed byte string, padded to 4 bytes.
    fn bytes(&mut self, bytes: &[u8]) -> Result<(), TransferError> {
        self.count(bytes.len())?;
        self.raw(bytes);
        self.align4();
        Ok(())
    }
    fn align4(&mut self) {
        self.buffer.resize(self.buffer.len().next_multiple_of(4), 0);
    }
    fn align8(&mut self) {
        self.buffer.resize(self.buffer.len().next_multiple_of(8), 0);
    }
}
